//! Retro pastel sun behind the trees, with fading rays and a swirling texture.

use std::f64::consts::TAU;

use crossterm::style::Color;

use crate::canvas::{Cell, Glyphs};
use crate::noise::Noise;

/// Part of the sun under one braille dot
enum Part {
    Disc,
    /// Disc dot on a swirl stroke, with the stroke opacity there. Left out when not lit.
    Stroke { lit: bool, opacity: f64 },
    /// Ray, with its brightness there
    Ray(f64),
}

/// One sunbeam, fixed at creation
struct Ray {
    /// Direction, rad counterclockwise from +x, negative below the horizon
    angle: f64,
    /// Mean length, multiples of the radius
    length: f64,
    /// Half-width, columns
    width: f64,
    /// Length pulse and wobble phase, rad
    phase: f64,
}

/// Ray geometry for one animation step, for drawing the rays and lighting leaves
pub struct Beams {
    /// Sun center, (column, row)
    center: (f64, f64),
    /// Distance from the center where rays start, columns
    start: f64,
    /// (direction cosine, direction sine, length columns, half-width columns), y up
    lines: Vec<(f64, f64, f64, f64)>,
}

impl Beams {
    /// Ray brightness at a fraction of its length, decaying early
    fn fade(progress: f64) -> f64 {
        (-Sun::RAY_FADE * progress).exp()
    }

    /// Ray dot at (x, y) from the sun center, with its brightness, or `None` past RAY_MIN
    fn dot(&self, x: f64, y: f64) -> Option<f64> {
        self.hit(x, y, 1.0).map(|(progress, _)| Self::fade(progress)).filter(|&b| b >= Sun::RAY_MIN)
    }

    /// Ray under (x, y) from the sun center, columns, y down, within `spread` half-widths.
    /// Returns (fraction of the ray length, distance from the beam axis in half-widths).
    fn hit(&self, x: f64, y: f64, spread: f64) -> Option<(f64, f64)> {
        let (ux, uy) = (x, -y);
        self.lines.iter().find_map(|&(cos, sin, length, width)| {
            let along = ux * cos + uy * sin;
            let across = (uy * cos - ux * sin).abs() / width;
            (along >= self.start && along <= length && across <= spread)
                .then(|| ((along - self.start) / (length - self.start), across))
        })
    }

    /// Light on the cell at (col, row), 0 to 1. Leaf light decay along the ray, times a
    /// smooth falloff toward the beam edge.
    pub fn light(&self, col: usize, row: usize) -> f64 {
        let (x, y) = (col as f64 + 0.5 - self.center.0, 2.0 * (row as f64 + 0.5 - self.center.1));
        self.hit(x, y, Sun::LIGHT_SPREAD)
            .map_or(0.0, |(progress, across)| (-Sun::LIGHT_FADE * progress).exp() * (1.0 - (across / Sun::LIGHT_SPREAD).powi(2)))
    }
}

/// Point on a swirl stroke, columns from the sun center
struct StrokePoint {
    x: f64,
    y: f64,
    /// Half-width, columns
    width: f64,
    /// Whether disc dots at this point stay lit
    lit: bool,
    /// Stroke opacity here, 0 to 1
    opacity: f64,
}

/// Curling stroke on the disc, drawn as a line of left-out braille dots. The shape is
/// irregular (squashed, wobbling, tapered, with a tail and a break) and turns as a rigid
/// whole, so it moves smoothly frame to frame.
struct Swirl {
    /// Curl center from the sun center, columns
    x: f64,
    y: f64,
    /// Radius at the outer end, columns
    size: f64,
    /// Turns from the outer end inward, signed for the winding direction
    turns: f64,
    /// Rotation of the whole curl at time 0, rad, and its speed, rad/s
    tilt: f64,
    spin: f64,
    /// Minor over major axis of the curl
    squash: f64,
    /// Radius wobble, fraction of the radius
    wobble: f64,
    /// Phases for the winding speed variation, the wobble and the opacity, rad
    phases: [f64; 3],
    /// Stroke position (0 outer, 1 inner) of a short break in the line
    gap: f64,
    /// Peak opacity, 0 to 1
    opacity: f64,
    /// Opacity rises and falls this many times along the stroke
    lobes: f64,
    /// Offset key for the sequence of left-out stroke points
    dither_key: u64,
}

impl Swirl {
    /// Points along the stroke from the outer end to the center
    const POINTS: usize = 64;
    /// Tail points before the outer end, curling outward
    const TAIL: usize = 10;
    /// Radius at the inner end, fraction of `size`
    const INNER: f64 = 0.2;
    /// Half-length of the break, fraction of the stroke
    const GAP: f64 = 0.04;
    /// Lowest opacity along the stroke, fraction of the peak
    const OPACITY_FLOOR: f64 = 0.3;
    /// Fraction of stroke dots left out at opacity 0 and 1. Below about 0.45 a one-dot line
    /// breaks apart, so lower opacity also thins the line instead.
    const HOLES: (f64, f64) = (0.45, 0.8);
    /// Stroke width at opacity 0 and 1, multiples of the base width
    const WIDTH: (f64, f64) = (0.7, 1.6);

    /// Stroke points at time `t`, columns from the sun center. `lit` comes from the point
    /// index and the local opacity, so the left-out dots move with the curl.
    fn points(&self, t: f64, line: f64) -> impl Iterator<Item = StrokePoint> + '_ {
        let (sin, cos) = (self.tilt + self.spin * t).sin_cos();
        (0..=Self::POINTS + Self::TAIL).filter_map(move |i| {
            // s < 0 on the tail
            let s = (i as f64 - Self::TAIL as f64) / Self::POINTS as f64;
            if (s - self.gap).abs() < Self::GAP {
                return None;
            }
            let wind = s + 0.06 * (3.0 * std::f64::consts::PI * s + self.phases[0]).sin();
            let angle = self.turns * TAU * wind;
            let shrink = 1.0 - (1.0 - Self::INNER) * s.max(0.0);
            let flare = 1.0 + 0.6 * (-s).max(0.0) * Self::POINTS as f64 / Self::TAIL as f64;
            let r = self.size * shrink * flare * (1.0 + self.wobble * (5.0 * std::f64::consts::PI * s + self.phases[1]).sin());
            let (u, v) = (r * angle.cos(), r * angle.sin() * self.squash);
            // Rises and falls along the stroke, and fades out at the tail and the inner end
            let wave = 0.5 * (1.0 + (TAU * self.lobes * s + self.phases[2]).sin());
            let tail = -(Self::TAIL as f64) / Self::POINTS as f64;
            let ends = Sun::smoothstep(tail, 0.1, s) * (1.0 - Sun::smoothstep(0.8, 1.0, s));
            let opacity = self.opacity * (Self::OPACITY_FLOOR + (1.0 - Self::OPACITY_FLOOR) * wave) * ends;
            let holes = Self::HOLES.0 + (Self::HOLES.1 - Self::HOLES.0) * opacity;
            // Thicker at the outer end and where the stroke is strong
            let taper = 1.25 - 0.7 * s.clamp(0.0, 1.0);
            let width = line * taper * (Self::WIDTH.0 + (Self::WIDTH.1 - Self::WIDTH.0) * opacity);
            // Golden-ratio sequence spaces the holes evenly, so a partial stroke reads as a
            // dotted line instead of random specks
            let offset = (self.dither_key >> 11) as f64 / (1u64 << 53) as f64;
            let lit = (i as f64 * 0.618_033_988_75 + offset).rem_euclid(1.0) >= holes;
            Some(StrokePoint { x: self.x + u * cos - v * sin, y: self.y + u * sin + v * cos, width, lit, opacity })
        })
    }
}

/// Sun in the sky behind the trees. Geometry is in columns, with one row counted as two
/// columns so the disc is round on screen.
pub struct Sun {
    /// Center, (column, row)
    center: (f64, f64),
    /// Disc radius, columns
    radius: f64,
    rays: Vec<Ray>,
    swirls: Vec<Swirl>,
    /// Texture noise for the rose patches and the mottle
    noise: Noise,
}

impl Sun {
    /// Rays below and above the horizon
    const RAYS_BELOW: usize = 5;
    const RAYS_ABOVE: usize = 2;
    /// Smallest angle between two rays, rad (15 degrees)
    const RAY_GAP: f64 = 0.26;
    /// Mean length ranges below and above the horizon, multiples of the radius
    const LENGTH_BELOW: (f64, f64) = (5.0, 9.0);
    const LENGTH_ABOVE: (f64, f64) = (2.5, 4.0);
    /// Half-width range, columns (about two braille dots across)
    const RAY_WIDTH: (f64, f64) = (0.4, 0.8);
    /// Ray start, multiples of the radius
    const RAY_START: f64 = 1.15;
    /// Length pulse, rad/s, and its amplitude, multiples of the radius
    const RAY_PULSE: f64 = 0.5;
    const RAY_SWING: f64 = 0.25;
    /// Angle wobble amplitude, rad
    const RAY_WOBBLE: f64 = 0.04;
    /// Ray brightness decay along its length, exp(-RAY_FADE * fraction), 0.05 at the tip
    const RAY_FADE: f64 = 3.0;
    /// Ray brightness below which no dots are drawn, since they would be darker than the
    /// background. The ray still lights leaves past it.
    const RAY_MIN: f64 = 0.2;
    /// Leaf light decay along a ray, slower than the drawn ray so lit leaves show further out
    const LIGHT_FADE: f64 = 1.5;
    /// Leaf lighting reach across a beam, multiples of the ray half-width. Wider than the
    /// drawn ray, like a sunbeam through foliage.
    const LIGHT_SPREAD: f64 = 4.0;
    /// Swirl count range
    const SWIRLS: (usize, usize) = (3, 4);
    /// Swirl outer radius range, multiples of the radius
    const SWIRL_SIZE: (f64, f64) = (0.25, 0.5);
    /// Swirl winding range, turns
    const SWIRL_TURNS: (f64, f64) = (1.0, 1.6);
    /// Swirl rotation range, rad/s
    const SWIRL_SPIN: (f64, f64) = (0.08, 0.2);
    /// Stroke half-width for left-out dots (mid-stroke), and the lavender halo reach, columns
    const SWIRL_LINE: f64 = 0.3;
    const SWIRL_HALO: f64 = 1.6;
    /// Noise lattice cells per radius, for the rose patches and the mottle
    const NOISE_CELLS: f64 = 1.4;
    /// Brightness loss at the darkest mottle and at the disc edge (limb darkening)
    const MOTTLE: f64 = 0.05;
    const LIMB: f64 = 0.07;
    /// Ray update interval, s. Swirls update every frame.
    const STEP: f64 = 1.5;
    /// Darkening of a disc cell under a stroke at full opacity
    const STROKE_DIM: f64 = 0.1;
    /// Peak stroke opacity range per swirl
    const SWIRL_OPACITY: (f64, f64) = (0.3, 1.0);
    /// Lavender halo levels, so a slowly turning swirl changes few cell colors per frame
    const HALO_LEVELS: f64 = 6.0;
    /// Disc gradient (top, middle, bottom) as warm gold, coral and rose pink
    const GRADIENT: [(u8, u8, u8); 3] = [(0xFF, 0xE2, 0x8E), (0xFF, 0xAE, 0x84), (0xF2, 0x8E, 0xAE)];
    /// Swirl tints for the two band phases
    const LAVENDER: (u8, u8, u8) = (0xCC, 0xB4, 0xDC);
    const ROSE: (u8, u8, u8) = (0xD8, 0x92, 0x9E);
    const RAY_COLOR: (u8, u8, u8) = (0xF2, 0xC2, 0x96);
    /// Density glyphs for ASCII cells, by dots covered (1 to 8)
    const ASCII_DENSITY: [char; 8] = ['.', ':', '-', '=', '+', '*', '#', '%'];
    /// Braille dot bits by (row, column) within a cell (Unicode 0x2800 block layout)
    const BRAILLE_BITS: [[u8; 2]; 4] = [[0x01, 0x08], [0x02, 0x10], [0x04, 0x20], [0x40, 0x80]];

    pub fn new(center: (f64, f64), radius: f64, rng: &mut fastrand::Rng) -> Sun {
        let mut between = |(lo, hi): (f64, f64)| lo + (hi - lo) * rng.f64();
        let mut rays: Vec<Ray> = Vec::new();
        let below = (-170f64.to_radians(), -10f64.to_radians());
        let above = (15f64.to_radians(), 165f64.to_radians());
        for (count, angles, lengths) in [(Self::RAYS_BELOW, below, Self::LENGTH_BELOW), (Self::RAYS_ABOVE, above, Self::LENGTH_ABOVE)] {
            let mut placed = 0;
            for _ in 0..200 {
                if placed == count {
                    break;
                }
                let angle = between(angles);
                if rays.iter().all(|ray| (ray.angle - angle).abs() >= Self::RAY_GAP) {
                    rays.push(Ray { angle, length: between(lengths), width: between(Self::RAY_WIDTH), phase: between((0.0, TAU)) });
                    placed += 1;
                }
            }
        }
        let count = Self::SWIRLS.0 + (between((0.0, 1.0)) * (Self::SWIRLS.1 - Self::SWIRLS.0 + 1) as f64) as usize;
        let mut swirls: Vec<Swirl> = Vec::new();
        for _ in 0..400 {
            if swirls.len() >= count {
                break;
            }
            let size = radius * between(Self::SWIRL_SIZE);
            // Center uniform over the disc area that keeps the curl inside the disc
            let (r, a) = ((radius - size) * between((0.0, 1.0)).sqrt(), between((0.0, TAU)));
            let (x, y) = (r * a.cos(), r * a.sin());
            // Each curl after the first overlaps at least one other, without sharing its center
            let overlaps = |w: &Swirl| (0.3..=0.9).contains(&((w.x - x).hypot(w.y - y) / (w.size + size)));
            if swirls.is_empty() || swirls.iter().any(overlaps) {
                let sign = if between((0.0, 1.0)) < 0.5 { -1.0 } else { 1.0 };
                swirls.push(Swirl {
                    x,
                    y,
                    size,
                    turns: sign * between(Self::SWIRL_TURNS),
                    tilt: between((0.0, TAU)),
                    spin: sign * between(Self::SWIRL_SPIN),
                    squash: between((0.7, 1.0)),
                    wobble: between((0.1, 0.2)),
                    phases: [between((0.0, TAU)), between((0.0, TAU)), between((0.0, TAU))],
                    gap: between((0.2, 0.8)),
                    opacity: between(Self::SWIRL_OPACITY),
                    lobes: between((1.5, 3.0)),
                    dither_key: 0,
                });
            }
        }
        for swirl in &mut swirls {
            swirl.dither_key = rng.u64(..);
        }
        Sun { center, radius, rays, swirls, noise: Noise::new(rng.u64(..)) }
    }

    /// Radius for a canvas `rows` tall, columns
    pub fn radius_for(rows: usize) -> f64 {
        (rows as f64 * 0.25).clamp(3.0, 12.0)
    }

    /// Outer ray extent, columns
    fn reach(&self) -> f64 {
        let longest = self.rays.iter().map(|ray| ray.length).fold(1.0, f64::max);
        self.radius * (longest + Self::RAY_SWING)
    }

    /// Ray geometry at `time` seconds, stepped every STEP
    pub fn beams(&self, time: f64) -> Beams {
        let t = (time / Self::STEP).floor() * Self::STEP;
        let lines = self
            .rays
            .iter()
            .map(|ray| {
                let wave = Self::RAY_PULSE * t + ray.phase;
                let angle = ray.angle + Self::RAY_WOBBLE * (0.7 * wave).sin();
                (angle.cos(), angle.sin(), self.radius * (ray.length + Self::RAY_SWING * wave.sin()), ray.width)
            })
            .collect();
        Beams { center: self.center, start: self.radius * Self::RAY_START, lines }
    }

    /// Paints the sun at `time` seconds into `frame`, on cells that are blank in `scene`.
    /// `cols` is the row stride, `width` the columns to paint.
    pub fn paint(
        &self,
        time: f64,
        beams: &Beams,
        glyphs: Glyphs,
        (cols, width): (usize, usize),
        scene: &[Option<Cell>],
        frame: &mut [Option<Cell>],
    ) {
        let strokes: Vec<StrokePoint> =
            self.swirls.iter().flat_map(|swirl| swirl.points(time, Self::SWIRL_LINE)).collect();
        let rows = scene.len() / cols.max(1);
        let reach = self.reach();
        let (cx, cy) = self.center;
        let col_span = (cx - reach).floor().max(0.0) as usize..((cx + reach).ceil().max(0.0) as usize).min(width);
        let row_span = (cy - reach / 2.0).floor().max(0.0) as usize..((cy + reach / 2.0).ceil().max(0.0) as usize).min(rows);
        for row in row_span {
            for col in col_span.clone() {
                let idx = row * cols + col;
                if scene[idx].is_some() {
                    continue;
                }
                // Disc dots take precedence over rays. The brightest ray dot sets a ray cell color.
                let (mut bits, mut disc, mut ray, mut stroke) = (0u8, false, 0.0f64, 0.0f64);
                for (dot_row, row_bits) in Self::BRAILLE_BITS.iter().enumerate() {
                    for (dot_col, bit) in row_bits.iter().enumerate() {
                        let x = col as f64 + (dot_col as f64 + 0.5) / 2.0 - cx;
                        let y = 2.0 * (row as f64 + (dot_row as f64 + 0.5) / 4.0 - cy);
                        match self.sample(x, y, beams, &strokes) {
                            Some(Part::Disc) => {
                                bits |= bit;
                                disc = true;
                            }
                            Some(Part::Stroke { lit, opacity }) => {
                                if lit {
                                    bits |= bit;
                                }
                                disc = true;
                                stroke = stroke.max(opacity);
                            }
                            Some(Part::Ray(brightness)) => {
                                bits |= bit;
                                ray = ray.max(brightness);
                            }
                            None => {}
                        }
                    }
                }
                if bits == 0 {
                    continue;
                }
                let (r, g, b) = if disc {
                    let color = self.disc_color(col as f64 + 0.5 - cx, 2.0 * (row as f64 + 0.5 - cy), &strokes);
                    Self::scale(color, 1.0 - Self::STROKE_DIM * stroke)
                } else {
                    Self::scale(Self::RAY_COLOR, ray)
                };
                let glyph = match glyphs {
                    Glyphs::Nerd => char::from_u32(0x2800 + u32::from(bits)).unwrap_or(' '),
                    Glyphs::Ascii => Self::ASCII_DENSITY[bits.count_ones() as usize - 1],
                };
                frame[idx] = Some(Cell { glyph, color: Color::Rgb { r, g, b } });
            }
        }
    }

    /// Part of the sun at (x, y) from the center, columns, y down
    fn sample(&self, x: f64, y: f64, beams: &Beams, strokes: &[StrokePoint]) -> Option<Part> {
        let r = x.hypot(y);
        if r <= self.radius {
            // Nearest stroke point within its width decides whether this dot is on a stroke
            let nearest = strokes
                .iter()
                .map(|p| ((x - p.x).hypot(y - p.y), p))
                .filter(|&(distance, p)| distance <= p.width)
                .min_by(|a, b| a.0.total_cmp(&b.0));
            return Some(nearest.map_or(Part::Disc, |(_, p)| Part::Stroke { lit: p.lit, opacity: p.opacity }));
        }
        beams.dot(x, y).map(Part::Ray)
    }

    /// Distance from (x, y) to the nearest swirl stroke point, columns
    fn stroke_distance(x: f64, y: f64, strokes: &[StrokePoint]) -> f64 {
        strokes.iter().map(|p| (x - p.x).hypot(y - p.y)).fold(f64::INFINITY, f64::min)
    }

    /// Disc color at (x, y) from the center. A vertical gradient with a lavender halo around
    /// the swirls, rose patches from noise, mottled brightness and a darker edge.
    fn disc_color(&self, x: f64, y: f64, strokes: &[StrokePoint]) -> (u8, u8, u8) {
        let v = ((y / self.radius + 1.0) / 2.0).clamp(0.0, 1.0) * 2.0;
        let (lo, hi) = if v < 1.0 { (0, 1) } else { (1, 2) };
        let base = Self::mix(Self::GRADIENT[lo], Self::GRADIENT[hi], v - lo as f64);
        let halo = 1.0 - Self::smoothstep(0.0, Self::SWIRL_HALO, Self::stroke_distance(x, y, strokes));
        let halo = (halo * Self::HALO_LEVELS).round() / Self::HALO_LEVELS;
        let tinted = Self::mix(base, Self::LAVENDER, 0.5 * halo);
        let scale = Self::NOISE_CELLS / self.radius;
        let patch = self.noise.fbm(x * scale + 3.1, y * scale + 7.7, 2);
        let tinted = Self::mix(tinted, Self::ROSE, 0.35 * Self::smoothstep(0.55, 0.8, patch));
        let mottle = 1.0 - Self::MOTTLE * self.noise.fbm(x * scale * 0.9 + 17.0, y * scale * 0.9 + 5.0, 2);
        let edge = 1.0 - (x.hypot(y) / self.radius).min(1.0).powi(2);
        let limb = 1.0 - Self::LIMB * (1.0 - edge.sqrt());
        Self::scale(tinted, mottle * limb)
    }

    fn smoothstep(lo: f64, hi: f64, x: f64) -> f64 {
        Noise::smoothstep(lo, hi, x)
    }

    fn mix(a: (u8, u8, u8), b: (u8, u8, u8), f: f64) -> (u8, u8, u8) {
        let lerp = |a: u8, b: u8| (f64::from(a) + (f64::from(b) - f64::from(a)) * f).round() as u8;
        (lerp(a.0, b.0), lerp(a.1, b.1), lerp(a.2, b.2))
    }

    /// Color scaled toward black, which reads as fading on a dark background
    fn scale(c: (u8, u8, u8), f: f64) -> (u8, u8, u8) {
        Self::mix((0, 0, 0), c, f)
    }
}
