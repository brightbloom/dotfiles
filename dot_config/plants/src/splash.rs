//! Full-screen plant on the alternate screen until a key press.

use std::fs::{File, OpenOptions};
use std::io::{self, BufWriter, Write};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use crossterm::cursor::{Hide, Show};
use crossterm::style::ResetColor;
use crossterm::terminal::{
    self, BeginSynchronizedUpdate, EndSynchronizedUpdate, EnterAlternateScreen, LeaveAlternateScreen,
};
use crossterm::{execute, queue};
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::io::Errno;
use rustix::termios::{LocalModes, OptionalActions, SpecialCodeIndex, Termios, tcgetattr, tcsetattr};
use signal_hook::consts::SIGWINCH;

use crate::canvas::{Canvas, Frame, Glyphs};
use crate::lsystem::LSystem;

pub struct Splash {
    /// L-system for all trees, random per tree when `None`
    plant: Option<&'static LSystem>,
    glyphs: Glyphs,
    /// Color seed. `show` and `wait` in separate processes draw the same plant from it.
    seed: u64,
    /// Terminal for drawing, which leaves stdout free for passed-through keys
    tty: File,
}

impl Splash {
    /// Leading bytes of a key press that dismiss the splash without passing through
    const SWALLOWED: [u8; 4] = [b'\r', b'\n', b' ', b'\t'];
    /// Lone Esc, passed on as Ctrl+D (end of input) so it closes the shell. Escape sequences
    /// (arrows, Alt+key) start with the same byte but arrive as several bytes together.
    const ESC: &[u8] = b"\x1b";
    const CTRL_D: &[u8] = b"\x04";
    /// Animation frame interval, 10 frames/s
    const FRAME: Timespec = Timespec { tv_sec: 0, tv_nsec: 100_000_000 };
    /// Input gap that ends a multi-byte key (escape sequence)
    const KEY_GAP: Timespec = Timespec { tv_sec: 0, tv_nsec: 20_000_000 };

    pub fn new(plant: Option<&'static LSystem>, glyphs: Glyphs, seed: u64) -> io::Result<Self> {
        let tty = OpenOptions::new().write(true).open("/dev/tty")?;
        Ok(Splash { plant, glyphs, seed, tty })
    }

    /// Draws on the alternate screen and leaves it active for a later `wait`
    pub fn show(&self) -> io::Result<()> {
        execute!(&self.tty, EnterAlternateScreen, Hide)?;
        let canvas = self.canvas(terminal::size()?, None);
        self.present(|out| canvas.write_frame(out, true)).map(drop)
    }

    /// Redraws the `show` screen, waits for a key press, then returns to the main screen.
    /// Keys typed since `show` count as the press. `shown_cols` is the terminal width at
    /// `show`, see `Canvas::keep_layout`.
    ///
    /// Returns the bytes of the press and any input typed ahead with it, minus a leading
    /// Enter, Space or Tab. A lone Esc comes back as Ctrl+D.
    ///
    /// With `handoff`, the terminal comes back with echo and line buffering still off, so
    /// keys typed before the shell line editor starts are not echoed by the terminal driver
    /// and then shown a second time by the line editor. The shell restores its settings
    /// before the first command.
    pub fn wait(&self, shown_cols: Option<usize>, handoff: bool) -> io::Result<Vec<u8>> {
        let resized = Arc::new(AtomicBool::new(false));
        let winch = signal_hook::flag::register(SIGWINCH, Arc::clone(&resized))?;
        let raw = RawMode::enter(&self.tty, handoff)?;
        let mut canvas = self.canvas(terminal::size()?, shown_cols);
        let mut shown = self.present(|out| canvas.write_frame(out, true))?;
        let mut last = Instant::now();
        // Wait only for the rest of the frame interval, so drawing time does not slow the rate
        let frame = std::time::Duration::from_nanos(Self::FRAME.tv_nsec as u64);
        while !Self::readable(&Self::until(last + frame))? {
            if resized.swap(false, Ordering::Relaxed) {
                canvas = self.canvas(terminal::size()?, None);
                shown = self.present(|out| canvas.write_frame(out, true))?;
            }
            let now = Instant::now();
            canvas.tick((now - last).as_secs_f64());
            last = now;
            shown = self.present(|out| canvas.write_changes(&shown, out))?;
        }
        let mut keys = Vec::new();
        let mut buf = [0u8; 256];
        loop {
            let n = rustix::io::read(rustix::stdio::stdin(), &mut buf)?;
            keys.extend_from_slice(&buf[..n]);
            if n == 0 || !Self::readable(&Self::KEY_GAP)? {
                break;
            }
        }
        drop(raw);
        signal_hook::low_level::unregister(winch);
        if keys == Self::ESC {
            return Ok(Self::CTRL_D.to_vec());
        }
        if keys.first().is_some_and(|b| Self::SWALLOWED.contains(b)) {
            keys.remove(0);
        }
        Ok(keys)
    }

    /// Timeout from now until `deadline`, zero if it has passed
    fn until(deadline: Instant) -> Timespec {
        let left = deadline.saturating_duration_since(Instant::now());
        Timespec { tv_sec: left.as_secs() as i64, tv_nsec: i64::from(left.subsec_nanos()) }
    }

    /// Whether stdin has input within `timeout`. A signal counts as no input.
    fn readable(timeout: &Timespec) -> io::Result<bool> {
        let stdin = rustix::stdio::stdin();
        let mut fds = [PollFd::new(&stdin, PollFlags::IN)];
        match poll(&mut fds, Some(timeout)) {
            Ok(n) => Ok(n > 0),
            Err(Errno::INTR) => Ok(false),
            Err(e) => Err(e.into()),
        }
    }

    /// Scene for a `cols` x `rows` terminal at time 0
    fn canvas(&self, (cols, rows): (u16, u16), kept_cols: Option<usize>) -> Canvas {
        let mut canvas = Canvas::new(cols.into(), rows.into(), self.glyphs);
        if let Some(kept_cols) = kept_cols {
            canvas.keep_layout(kept_cols);
        }
        canvas.draw(self.plant, self.seed);
        canvas
    }

    /// Runs `write` inside one synchronized update on the terminal
    fn present(&self, write: impl FnOnce(&mut BufWriter<&File>) -> io::Result<Frame>) -> io::Result<Frame> {
        let mut out = BufWriter::with_capacity(1 << 16, &self.tty);
        queue!(out, BeginSynchronizedUpdate)?;
        let frame = write(&mut out)?;
        queue!(out, EndSynchronizedUpdate)?;
        out.flush()?;
        Ok(frame)
    }
}

/// Raw mode. Drop restores cooked mode and leaves the alternate screen from `show`.
struct RawMode {
    tty: File,
    /// Terminal settings before `enter`
    saved: Termios,
    /// Restore with echo and line buffering off, see `Splash::wait`
    handoff: bool,
}

impl RawMode {
    fn enter(tty: &File, handoff: bool) -> io::Result<Self> {
        let stdin = rustix::stdio::stdin();
        let saved = tcgetattr(stdin)?;
        let mut raw = saved.clone();
        raw.make_raw();
        tcsetattr(stdin, OptionalActions::Now, &raw)?;
        Ok(RawMode { tty: tty.try_clone()?, saved, handoff })
    }

    /// Settings to leave the terminal in
    fn restored(&self) -> Termios {
        let mut termios = self.saved.clone();
        if self.handoff {
            termios.local_modes.remove(LocalModes::ECHO | LocalModes::ICANON);
            termios.special_codes[SpecialCodeIndex::VMIN] = 1;
            termios.special_codes[SpecialCodeIndex::VTIME] = 0;
        }
        termios
    }
}

impl Drop for RawMode {
    fn drop(&mut self) {
        let _ = tcsetattr(rustix::stdio::stdin(), OptionalActions::Now, &self.restored());
        let _ = execute!(self.tty, ResetColor, Show, LeaveAlternateScreen);
    }
}
