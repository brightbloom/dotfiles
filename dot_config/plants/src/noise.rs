//! Smooth value noise for the sun texture and the clouds.

/// Value noise on a unit lattice, with corner values hashed from a key
pub struct Noise {
    key: u64,
}

impl Noise {
    pub fn new(key: u64) -> Noise {
        Noise { key }
    }

    /// Noise in [0, 1] at (x, y), lattice units
    pub fn value(&self, x: f64, y: f64) -> f64 {
        let (x0, y0) = (x.floor(), y.floor());
        let (sx, sy) = (Self::smoothstep(0.0, 1.0, x - x0), Self::smoothstep(0.0, 1.0, y - y0));
        let corner = |i: f64, j: f64| {
            // 64-bit mixing constants (golden ratio, xxHash PRIME64_2)
            let key = ((x0 + i) as i64 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
                ^ ((y0 + j) as i64 as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
            fastrand::Rng::with_seed(self.key ^ key).f64()
        };
        let top = corner(0.0, 0.0) + (corner(1.0, 0.0) - corner(0.0, 0.0)) * sx;
        let bottom = corner(0.0, 1.0) + (corner(1.0, 1.0) - corner(0.0, 1.0)) * sx;
        top + (bottom - top) * sy
    }

    /// Octaves of noise at doubling frequency and halving weight, in [0, 1]
    pub fn fbm(&self, x: f64, y: f64, octaves: u32) -> f64 {
        let (mut sum, mut weight, mut total, mut f) = (0.0, 1.0, 0.0, 1.0);
        for octave in 0..octaves {
            // Offset per octave so the octaves do not share lattice points
            let shift = 5.3 * f64::from(octave);
            sum += weight * self.value(x * f + shift, y * f + 1.7 * shift);
            total += weight;
            weight *= 0.5;
            f *= 2.0;
        }
        sum / total
    }

    pub fn smoothstep(lo: f64, hi: f64, x: f64) -> f64 {
        let t = ((x - lo) / (hi - lo)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }
}
