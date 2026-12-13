//! Fall colors for bark and leaves.

use std::f64::consts::TAU;

use crossterm::style::Color;

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::Rgb { r, g, b }
}

/// Fall colors for bark and leaves. Leaf color depends on a smooth random field over the
/// canvas, so nearby leaves share a hue.
pub struct FallPalette {
    /// Plane waves as (kx, ky, phase), period 15 to 40 cells
    waves: [(f64, f64, f64); 3],
    /// Hash key for per-cell color jitter
    jitter_key: u64,
}

impl FallPalette {
    /// Warm light color for leaves in a sun ray, and the blend toward it at full ray brightness
    const SUNLIGHT: Color = rgb(0xFF, 0xF0, 0xC8);
    const LIGHT_GAIN: f64 = 0.65;
    /// Gain on all bark and leaf colors. Channels saturate at 255.
    const BRIGHTNESS: f64 = 1.08;
    /// Trunk to twig
    const BARK: [Color; 3] = [rgb(0x9A, 0x66, 0x3A), rgb(0xB0, 0x7A, 0x48), rgb(0xC4, 0x8E, 0x58)];
    const LEAVES: [Color; 7] = [
        rgb(0x8E, 0x1B, 0x1B), // oxblood
        rgb(0xB2, 0x22, 0x22), // crimson
        rgb(0xC8, 0x45, 0x0E), // rust
        rgb(0xE2, 0x5C, 0x22), // flame
        rgb(0xF0, 0x8A, 0x24), // pumpkin
        rgb(0xF5, 0xB0, 0x3A), // amber
        rgb(0xF7, 0xD0, 0x5E), // gold
    ];

    pub fn new(rng: &mut fastrand::Rng) -> Self {
        let waves = std::array::from_fn(|_| {
            let theta = rng.f64() * TAU;
            let k = TAU / (15.0 + 25.0 * rng.f64());
            (k * theta.cos(), k * theta.sin(), rng.f64() * TAU)
        });
        FallPalette { waves, jitter_key: rng.u64(..) }
    }

    /// `color` with each channel times `factor`, saturating at 255
    pub fn shade(color: Color, factor: f64) -> Color {
        match color {
            Color::Rgb { r, g, b } => {
                let scale = |c: u8| (f64::from(c) * factor).round() as u8;
                rgb(scale(r), scale(g), scale(b))
            }
            other => other,
        }
    }

    /// `color` blended toward warm sunlight by `light` (0 to 1) times LIGHT_GAIN
    pub fn lit(color: Color, light: f64) -> Color {
        match (color, Self::SUNLIGHT) {
            (Color::Rgb { r, g, b }, Color::Rgb { r: lr, g: lg, b: lb }) => {
                let f = Self::LIGHT_GAIN * light.clamp(0.0, 1.0);
                let blend = |c: u8, l: u8| (f64::from(c) + (f64::from(l) - f64::from(c)) * f).round() as u8;
                rgb(blend(r, lr), blend(g, lg), blend(b, lb))
            }
            (other, _) => other,
        }
    }

    pub fn bark(&self, depth_ratio: f64) -> Color {
        let i = (depth_ratio * Self::BARK.len() as f64) as usize;
        Self::shade(Self::BARK[i.min(Self::BARK.len() - 1)], Self::BRIGHTNESS)
    }

    /// Leaf color at a cell position, fixed per position across draws
    pub fn leaf(&self, col: isize, row: isize) -> Color {
        let (x, y) = (col as f64, row as f64);
        let field = self.waves.iter().map(|(kx, ky, phase)| (kx * x + ky * y * 2.0 + phase).sin()).sum::<f64>() / 3.0;
        // 64-bit mixing constants (golden ratio, xxHash PRIME64_2)
        let cell = (col as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (row as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
        let jitter = fastrand::Rng::with_seed(self.jitter_key ^ cell).f64() * 2.4 - 1.2;
        let last = (Self::LEAVES.len() - 1) as f64;
        let i = (field + 1.0) / 2.0 * last + jitter;
        Self::shade(Self::LEAVES[i.round().clamp(0.0, last) as usize], Self::BRIGHTNESS)
    }
}
