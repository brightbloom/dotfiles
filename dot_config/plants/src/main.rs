//! Fall-colored L-system plants for the terminal.
//!
//! Port of the bracketed OL-systems (Figure 1.24) from the F# notebook at
//! <https://github.com/bmitc/fsharp-science-and-math-notebooks/blob/main/the-algorithmic-beauty-of-plants.ipynb>.
//! The notebook draws the turtle path with SkiaSharp. This binary rasterizes the path into
//! terminal cells and colors them with 24-bit ANSI escapes.

mod canvas;
mod clouds;
mod lsystem;
mod noise;
mod palette;
mod splash;
mod sun;

use std::io::{self, BufWriter, IsTerminal, Write};
use std::str::FromStr;

use clap::Parser;

use canvas::{Canvas, Glyphs};
use lsystem::LSystem;
use splash::Splash;

/// Fall-colored L-system plants for the terminal
#[derive(Parser)]
struct Args {
    /// Full screen until a key press, same as --show then --wait
    #[arg(long, group = "screen")]
    splash: bool,
    /// Draw on the alternate screen and exit with it still active
    #[arg(long, group = "screen")]
    show: bool,
    /// Redraw the --show plant, wait for a key, then return to the main screen. With stdout
    /// not a terminal, write the key to stdout unless it is Enter, Space or Tab, with Esc
    /// written as Ctrl+D, and leave terminal echo and line buffering off for the shell to
    /// restore.
    #[arg(long, group = "screen")]
    wait: bool,
    /// Canvas size, default is the terminal size
    #[arg(long, value_name = "COLSxROWS")]
    size: Option<Size>,
    /// ABOP figure (1.24a to 1.24f) for all trees, default is random per tree
    #[arg(long, value_name = "FIGURE", value_parser = LSystem::parse)]
    plant: Option<&'static LSystem>,
    /// Terminal width at --show. --wait keeps that layout if the pane grew by up to 2 columns.
    #[arg(long, value_name = "COLS", requires = "wait")]
    shown_cols: Option<usize>,
    /// Character set
    #[arg(long, value_enum, default_value_t = Glyphs::Nerd)]
    glyphs: Glyphs,
    /// Render the printed scene this many seconds into the animation
    #[arg(long, hide = true)]
    time: Option<f64>,
    /// Seed for plant choice and colors
    #[arg(long)]
    seed: Option<u64>,
}

/// Canvas size in terminal cells
#[derive(Clone, Copy)]
struct Size {
    cols: usize,
    rows: usize,
}

impl FromStr for Size {
    type Err = String;

    fn from_str(s: &str) -> Result<Size, String> {
        let parse = || {
            let (cols, rows) = s.split_once(['x', 'X'])?;
            Some(Size { cols: cols.parse().ok()?, rows: rows.parse().ok()? })
        };
        parse().ok_or_else(|| format!("expected COLSxROWS, e.g. 80x24, got '{s}'"))
    }
}

fn main() -> io::Result<()> {
    let args = Args::parse();
    let seed = args.seed.unwrap_or_else(|| fastrand::u64(..));

    if args.splash || args.show || args.wait {
        if io::stdin().is_terminal() {
            let splash = Splash::new(args.plant, args.glyphs, seed)?;
            if !args.wait {
                splash.show()?;
            }
            if !args.show {
                // Keys go to a shell that captures stdout, which also takes over the terminal
                let handoff = !io::stdout().is_terminal();
                let keys = splash.wait(args.shown_cols, handoff)?;
                if handoff {
                    io::stdout().write_all(&keys)?;
                }
            }
        }
        return Ok(());
    }

    let Size { cols, rows } = args.size.unwrap_or_else(|| {
        let (cols, rows) = crossterm::terminal::size().unwrap_or((80, 24));
        Size { cols: cols.into(), rows: usize::from(rows).saturating_sub(1) }
    });
    let mut canvas = Canvas::new(cols, rows, args.glyphs);
    canvas.draw(args.plant, seed);
    if let Some(time) = args.time {
        // 10 frames/s like the splash, so the result matches what it shows at `time`
        for _ in 0..(time * 10.0).round() as usize {
            canvas.tick(0.1);
        }
    }
    let mut out = BufWriter::with_capacity(1 << 16, io::stdout().lock());
    canvas.write_frame(&mut out, false)?;
    out.flush()
}
