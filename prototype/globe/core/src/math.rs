//! Fixed-point angles and seeded 3D noise.

pub const NOISE_MAX: i64 = 1 << 15;
/// Sine, cosine and direction parts are counted in this many steps to 1.
pub const ONE30: i64 = 1 << 30;

const HALF_PI30: i64 = 1_686_629_713;

/// Sine for `-pi/2..=pi/2`, both counted in [`ONE30`]. A Taylor series, good to about 1e-7.
fn sin_small(a: i64) -> i64 {
    let sq = (a * a) >> 30;
    let mut sum = ONE30;
    for n in [10 * 11, 8 * 9, 6 * 7, 4 * 5, 2 * 3] {
        sum = ONE30 - ((sq * sum) >> 30) / n;
    }
    (a * sum) >> 30
}

/// Sine and cosine of a quarter turn times `part / whole`, for parts from `-whole` to `whole`.
pub fn sin_cos_quarter(part: i64, whole: i64) -> (i64, i64) {
    let angle = part * HALF_PI30 / whole;
    // Shifts round down, so work on the positive side to keep both sides of a face alike.
    let sin = sin_small(angle.abs()) * angle.signum();
    (sin, sin_small(HALF_PI30 - angle.abs()))
}

/// The mixing step of SplitMix64.
pub fn mix(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// One independent layer of noise, with features about `cell` units across.
#[derive(Clone, Copy, Debug)]
pub struct Layer {
    key: u64,
    cell: i64,
    shift: [i64; 3],
}

impl Layer {
    pub fn new(seed: u64, layer: u64, cell: i64) -> Self {
        let key = mix(mix(seed) ^ layer);
        let shift = [1, 2, 3].map(|axis| (mix(key ^ axis) as u32 as i64).rem_euclid(cell));
        Self { key, cell, shift }
    }

    fn corner(&self, x: i64, y: i64, z: i64) -> i64 {
        let at = (x as u64).wrapping_mul(0x8da6_b343_9b1f_2c55)
            ^ (y as u64).wrapping_mul(0xd816_3841_6a09_e667)
            ^ (z as u64).wrapping_mul(0xcb1a_b31f_bb67_ae85);
        (mix(self.key ^ at) >> 48) as i64 - NOISE_MAX
    }

    /// The random value of the cube of space that holds `p`.
    pub fn block(&self, p: [i64; 3]) -> i64 {
        let [x, y, z] = [0, 1, 2].map(|i| (p[i] + self.shift[i]).div_euclid(self.cell));
        self.corner(x, y, z)
    }

    /// Smooth noise at a point, in `-NOISE_MAX..=NOISE_MAX`.
    pub fn at(&self, p: [i64; 3]) -> i64 {
        let p = [0, 1, 2].map(|i| p[i] + self.shift[i]);
        let [x, y, z] = p.map(|v| v.div_euclid(self.cell));
        let [ex, ey, ez] = p.map(|v| {
            let t = v.rem_euclid(self.cell) * 65536 / self.cell;
            (t * t * (3 * 65536 - 2 * t)) >> 32
        });
        let blend = |a: i64, b: i64, amount: i64| a + (((b - a) * amount) >> 16);
        let row = |y, z| blend(self.corner(x, y, z), self.corner(x + 1, y, z), ex);
        let sheet = |z| blend(row(y, z), row(y + 1, z), ey);
        blend(sheet(z), sheet(z + 1), ez)
    }
}
