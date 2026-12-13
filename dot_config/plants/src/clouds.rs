//! Faint drifting clouds in the sky behind the sun and trees, lit where sun rays cross them.

use crossterm::style::Color;

use crate::canvas::{Cell, Glyphs};
use crate::noise::Noise;
use crate::palette::FallPalette;
use crate::sun::Beams;

/// One depth of clouds, with its own noise, speed and wind response
struct Layer {
    noise: Noise,
    /// Base drift to the right, columns/s
    speed: f64,
    /// Fraction of the wind speed this layer moves with
    catch: f64,
    /// Noise scale factor, above 1 for smaller far clouds
    scale: f64,
    /// Opacity factor, below 1 for fainter far clouds
    opacity: f64,
    /// Drift so far, columns
    offset: f64,
}

/// Clouds in three depth layers. Drift is integrated every frame, the cells are recomputed
/// every STEP seconds.
pub struct Clouds {
    layers: Vec<Layer>,
    glyphs: Glyphs,
    /// Row stride, columns to fill, rows
    cols: usize,
    width: usize,
    rows: usize,
    /// Seconds since `new`
    time: f64,
    /// Start time of the current step, s
    step: f64,
    /// Cloud cells for the current step as (index, glyph, density 0 to 1)
    cells: Vec<(usize, char, f64)>,
}

impl Clouds {
    /// Update interval, s
    const STEP: f64 = 0.3;
    /// Layers far to near as (speed columns/s, wind fraction, noise scale, opacity)
    const LAYERS: [(f64, f64, f64, f64); 3] = [(0.5, 0.3, 1.35, 0.6), (0.9, 0.6, 1.0, 0.8), (1.4, 1.0, 0.8, 1.0)];
    /// Random speed factor range per layer
    const SPEED_SPREAD: (f64, f64) = (0.8, 1.2);
    /// Drift of the second noise field, lattice units/s, so the shapes change as they move
    const MORPH: (f64, f64) = (-0.08, 0.05);
    /// Lattice units per column and per row. A row is two columns tall, so 0.03 / (0.12 / 2)
    /// gives clouds about twice as wide as tall.
    const SCALE: (f64, f64) = (0.03, 0.12);
    /// Noise range from no cloud to full density, per layer
    const COVER: (f64, f64) = (0.62, 0.84);
    /// Cloud area as fade-in start and end, then fade-out start and end, fraction of the
    /// canvas height from the top. Covers the lower 3/4 and stops short of the ground row.
    const BAND: [f64; 4] = [0.2, 0.3, 0.92, 1.0];
    /// Opacity range across clouds, from a slow noise field
    const OPACITY: (f64, f64) = (0.6, 1.0);
    /// Lattice units per column and per row for the opacity field
    const OPACITY_SCALE: (f64, f64) = (0.02, 0.08);
    const COLOR: (u8, u8, u8) = (0x80, 0x76, 0x98);
    /// Brightness at the thinnest and thickest cloud, and the number of levels between, so a
    /// drifting cloud changes few cell colors per step
    const SHADE: (f64, f64) = (0.5, 1.0);
    const SHADE_LEVELS: f64 = 5.0;
    /// Braille dot bits by (row, column) within a cell (Unicode 0x2800 block layout)
    const BRAILLE_BITS: [[u8; 2]; 4] = [[0x01, 0x08], [0x02, 0x10], [0x04, 0x20], [0x40, 0x80]];
    /// ASCII glyphs by dots covered (1 to 8)
    const ASCII: [char; 8] = ['.', '.', ':', ':', '~', '~', '=', '='];

    pub fn new(key: u64, glyphs: Glyphs, (cols, width, rows): (usize, usize, usize)) -> Clouds {
        let mut rng = fastrand::Rng::with_seed(key);
        let layers = Self::LAYERS
            .iter()
            .map(|&(speed, catch, scale, opacity)| {
                let (lo, hi) = Self::SPEED_SPREAD;
                let speed = speed * (lo + (hi - lo) * rng.f64());
                Layer { noise: Noise::new(rng.u64(..)), speed, catch, scale, opacity, offset: 0.0 }
            })
            .collect();
        let mut clouds = Clouds { layers, glyphs, cols, width, rows, time: 0.0, step: 0.0, cells: Vec::new() };
        clouds.update();
        clouds
    }

    /// Moves the layers by `dt` seconds at their speed plus their share of `wind` (columns/s),
    /// and recomputes the cells when a new step starts
    pub fn tick(&mut self, dt: f64, wind: f64) {
        self.time += dt;
        for layer in &mut self.layers {
            layer.offset += (layer.speed + layer.catch * wind) * dt;
        }
        let step = (self.time / Self::STEP).floor() * Self::STEP;
        if step != self.step {
            self.step = step;
            self.update();
        }
    }

    fn update(&mut self) {
        self.cells.clear();
        let last_row = ((self.rows as f64 * Self::BAND[3]).ceil() as usize).min(self.rows);
        // Density at cell corners, interpolated to the braille dots. The finest noise octave
        // spans about 4 columns, so corner sampling keeps the shapes at 1/8 of the noise cost.
        let stride = self.width + 1;
        let corners: Vec<(f64, f64)> = (0..=last_row)
            .flat_map(|row| (0..=self.width).map(move |col| (col, row)))
            .map(|(col, row)| self.density(col as f64, row as f64))
            .collect();
        for row in 0..last_row {
            for col in 0..self.width {
                let at = |dc: usize, dr: usize| corners[(row + dr) * stride + col + dc];
                let (top_left, top_right, bottom_left, bottom_right) = (at(0, 0), at(1, 0), at(0, 1), at(1, 1));
                if top_left.0 + top_right.0 + bottom_left.0 + bottom_right.0 == 0.0 {
                    continue;
                }
                let offset = top_left.1;
                let (mut bits, mut total, mut dots) = (0u8, 0.0, 0u32);
                for (dot_row, row_bits) in Self::BRAILLE_BITS.iter().enumerate() {
                    for (dot_col, bit) in row_bits.iter().enumerate() {
                        let (fx, fy) = ((dot_col as f64 + 0.5) / 2.0, (dot_row as f64 + 0.5) / 4.0);
                        let top = top_left.0 + (top_right.0 - top_left.0) * fx;
                        let bottom = bottom_left.0 + (bottom_right.0 - bottom_left.0) * fx;
                        let density = top + (bottom - top) * fy;
                        let (x, y) = (col as f64 + fx, row as f64 + fy);
                        if density > Self::dither(x - offset, y) {
                            bits |= bit;
                            dots += 1;
                        }
                        total += density;
                    }
                }
                if bits == 0 {
                    continue;
                }
                let glyph = match self.glyphs {
                    Glyphs::Nerd => char::from_u32(0x2800 + u32::from(bits)).unwrap_or(' '),
                    Glyphs::Ascii => Self::ASCII[dots as usize - 1],
                };
                self.cells.push((row * self.cols + col, glyph, total / 8.0));
            }
        }
    }

    /// Random dither threshold for the dot at (x columns, y rows) in cloud coordinates, so
    /// the pattern moves with the cloud. Random rather than ordered, so thin cloud reads as
    /// haze instead of a dot grid.
    fn dither(x: f64, y: f64) -> f64 {
        let (dot_x, dot_y) = ((x * 2.0).floor() as i64, (y * 4.0).floor() as i64);
        // 64-bit mixing constants (golden ratio, xxHash PRIME64_2)
        let key = (dot_x as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (dot_y as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
        fastrand::Rng::with_seed(key).f64()
    }

    /// Cloud density at (x columns, y rows), 0 to 1, from the densest layer there, with that
    /// layer offset for the dither
    fn density(&self, x: f64, y: f64) -> (f64, f64) {
        let h = y / self.rows as f64;
        let [rise, top, fall, bottom] = Self::BAND;
        let band = Noise::smoothstep(rise, top, h) * (1.0 - Noise::smoothstep(fall, bottom, h));
        if band == 0.0 {
            return (0.0, 0.0);
        }
        let t = self.time;
        let (mx, my) = Self::MORPH;
        let (ox, oy) = Self::OPACITY_SCALE;
        self.layers
            .iter()
            .map(|layer| {
                let (sx, sy) = (Self::SCALE.0 * layer.scale, Self::SCALE.1 * layer.scale);
                let drifted = x - layer.offset;
                let base = layer.noise.fbm(drifted * sx, y * sy, 4);
                // Clear sky for any morph value, which skips the other two noise fields
                if 0.65 * base + 0.35 < Self::COVER.0 {
                    return (0.0, layer.offset);
                }
                let morph = layer.noise.fbm(drifted * sx + 40.0 + mx * t, y * sy + 13.0 + my * t, 2);
                let cover = Noise::smoothstep(Self::COVER.0, Self::COVER.1, 0.65 * base + 0.35 * morph);
                // Opacity field drifts with the layer, so a cloud keeps its opacity as it moves
                let field = layer.noise.fbm(drifted * ox + 90.0, y * oy + 30.0, 2);
                let opacity = Self::OPACITY.0 + (Self::OPACITY.1 - Self::OPACITY.0) * Noise::smoothstep(0.3, 0.7, field);
                (cover * band * opacity * layer.opacity, layer.offset)
            })
            .fold((0.0, 0.0), |best, d| if d.0 > best.0 { d } else { best })
    }

    /// Paints the clouds into `frame` cells that are still blank, lit by `beams`
    pub fn paint(&self, beams: Option<&Beams>, frame: &mut [Option<Cell>]) {
        let (r, g, b) = Self::COLOR;
        for &(idx, glyph, density) in &self.cells {
            if frame[idx].is_some() {
                continue;
            }
            let level = (density / Self::OPACITY.1 * Self::SHADE_LEVELS).round() / Self::SHADE_LEVELS;
            let shade = Self::SHADE.0 + (Self::SHADE.1 - Self::SHADE.0) * level.min(1.0);
            let mut color = FallPalette::shade(Color::Rgb { r, g, b }, shade);
            if let Some(beams) = beams {
                let light = beams.light(idx % self.cols, idx / self.cols);
                if light > 0.0 {
                    color = FallPalette::lit(color, light);
                }
            }
            frame[idx] = Some(Cell { glyph, color });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Layers drift at different speeds, far to near, and a gust adds each layer's wind share
    #[test]
    fn layers_vary_in_speed_and_follow_wind() {
        let mut clouds = Clouds::new(7, Glyphs::Nerd, (80, 80, 24));
        clouds.tick(1.0, 0.0);
        let calm: Vec<f64> = clouds.layers.iter().map(|l| l.offset).collect();
        assert!(calm.windows(2).all(|w| w[0] < w[1]), "far layers slower: {calm:?}");
        clouds.tick(1.0, 3.0);
        for (layer, before) in clouds.layers.iter().zip(&calm) {
            let moved = layer.offset - before;
            assert!((moved - (layer.speed + layer.catch * 3.0)).abs() < 1e-9);
        }
    }
}
