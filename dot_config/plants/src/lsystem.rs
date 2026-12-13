//! Bracketed OL-systems from ABOP Figure 1.24 and their turtle interpretation.

use std::f64::consts::FRAC_PI_2;

/// Bracketed OL-system (ABOP Section 1.6).
pub struct LSystem {
    /// ABOP figure label, e.g. `1.24a`
    pub figure: &'static str,
    axiom: &'static [u8],
    /// Productions as (predecessor, successor). Other symbols rewrite to themselves.
    rules: &'static [(u8, &'static [u8])],
    /// Turn per `+` or `-`, degrees
    angle: f64,
    /// Maximum iteration count, same as the notebook figure
    max_iterations: usize,
}

/// ABOP Figure 1.24 (a) to (f), same productions and angles as the notebook
pub static PLANTS: [LSystem; 6] = [
    LSystem::new("1.24a", b"F", &[(b'F', b"F[+F]F[-F]F")], 25.7, 5),
    LSystem::new("1.24b", b"F", &[(b'F', b"F[+F]F[-F][F]")], 20.0, 5),
    LSystem::new("1.24c", b"F", &[(b'F', b"FF-[-F+F+F]+[+F-F-F]")], 22.5, 4),
    LSystem::new("1.24d", b"X", &[(b'X', b"F[+X]F[-X]+X"), (b'F', b"FF")], 20.0, 7),
    LSystem::new("1.24e", b"X", &[(b'X', b"F[+X][-X]FX"), (b'F', b"FF")], 25.7, 7),
    LSystem::new("1.24f", b"X", &[(b'X', b"F-[[X]+X]+F[+FX]-X"), (b'F', b"FF")], 22.5, 5),
];

impl LSystem {
    const fn new(
        figure: &'static str,
        axiom: &'static [u8],
        rules: &'static [(u8, &'static [u8])],
        angle: f64,
        max_iterations: usize,
    ) -> Self {
        LSystem { figure, axiom, rules, angle, max_iterations }
    }

    /// Plant for an ABOP figure label, e.g. `1.24d`
    pub fn parse(figure: &str) -> Result<&'static LSystem, String> {
        PLANTS.iter().find(|p| p.figure == figure).ok_or_else(|| {
            let figures: Vec<_> = PLANTS.iter().map(|p| p.figure).collect();
            format!("expected one of {}", figures.join(", "))
        })
    }

    /// Segments at the highest iteration, up to `max_iterations`, for which `fits` returns true.
    /// Iteration 1 is the minimum.
    pub fn grow(&self, mut fits: impl FnMut(&[Segment]) -> bool) -> Vec<Segment> {
        let turtle = Turtle { angle: self.angle.to_radians() };
        let mut word = self.rewrite(self.axiom);
        let mut best = turtle.walk(&word);
        for _ in 1..self.max_iterations {
            word = self.rewrite(&word);
            let segments = turtle.walk(&word);
            if !fits(&segments) {
                break;
            }
            best = segments;
        }
        best
    }

    fn rewrite(&self, word: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(word.len() * 4);
        for &c in word {
            match self.rules.iter().find(|(predecessor, _)| *predecessor == c) {
                Some((_, successor)) => out.extend_from_slice(successor),
                None => out.push(c),
            }
        }
        out
    }
}

/// One `F` step of the turtle
pub struct Segment {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
    /// Bracket nesting level, 0 for the trunk
    pub depth: usize,
    /// Foliage flag, set when no other step starts at the end point
    pub tip: bool,
}

/// Turtle interpretation of an L-system word, unit step, starting upward
struct Turtle {
    /// Turn per `+` or `-`, radians
    angle: f64,
}

/// Turtle state, saved by `[` and restored by `]`
#[derive(Clone, Copy)]
struct Pose {
    x: f64,
    y: f64,
    /// Radians from the +x axis
    heading: f64,
    /// Index of the segment whose end is (x, y)
    parent: Option<usize>,
}

impl Turtle {
    fn walk(&self, word: &[u8]) -> Vec<Segment> {
        let mut pose = Pose { x: 0.0, y: 0.0, heading: FRAC_PI_2, parent: None };
        let mut stack = Vec::new();
        let mut segments: Vec<Segment> = Vec::new();
        for &c in word {
            match c {
                b'F' | b'f' => {
                    let (x, y) = (pose.x + pose.heading.cos(), pose.y + pose.heading.sin());
                    if c == b'F' {
                        // A step from the end of the parent makes the parent an inner branch
                        if let Some(parent) = pose.parent {
                            segments[parent].tip = false;
                        }
                        pose.parent = Some(segments.len());
                        segments.push(Segment { x0: pose.x, y0: pose.y, x1: x, y1: y, depth: stack.len(), tip: true });
                    } else {
                        pose.parent = None;
                    }
                    pose.x = x;
                    pose.y = y;
                }
                b'+' => pose.heading += self.angle,
                b'-' => pose.heading -= self.angle,
                b'[' => stack.push(pose),
                b']' => pose = stack.pop().unwrap_or(pose),
                _ => {}
            }
        }
        segments
    }
}
