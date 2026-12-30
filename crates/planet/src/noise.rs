//! Smooth seeded noise in whole numbers.

/// Noise values lie in `-NOISE_MAX..=NOISE_MAX`.
pub const NOISE_MAX: i64 = 1 << 15;

const ONE: i64 = 1 << 16;

/// Wider cells would overflow in [`ease`].
const WIDEST_CELL: i64 = 50_000;

/// The mixing step of SplitMix64.
pub fn mix(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// The random value at one corner of the noise grid.
fn corner(seed: u64, layer: u64, x: i64, y: i64) -> i64 {
    let hash = mix(mix(mix(mix(seed) ^ layer) ^ x as u64) ^ y as u64);
    (hash % (2 * NOISE_MAX as u64 + 1)) as i64 - NOISE_MAX
}

/// Eases `offset / cell` from 0 to `ONE` with no sudden change at either end.
fn ease(offset: i64, cell: i64) -> i64 {
    offset * offset * (3 * cell - 2 * offset) * ONE / (cell * cell * cell)
}

fn blend(a: i64, b: i64, amount: i64) -> i64 {
    a + (b - a) * amount / ONE
}

/// Noise at a point, with features about `cell` tiles across. Each `layer` is independent.
///
/// The land flattens out along the grid lines, so the seed also shifts each layer's grid.
/// Otherwise every planet would be flat in the same places.
pub fn noise(seed: u64, layer: u64, cell: i64, x: i64, y: i64) -> i64 {
    assert!((1..=WIDEST_CELL).contains(&cell), "noise cell of {cell}");
    let shift = mix(mix(seed) ^ !layer);
    let x = x + (shift as u32 as i64).rem_euclid(cell);
    let y = y + ((shift >> 32) as i64).rem_euclid(cell);
    let (left, top) = (x.div_euclid(cell), y.div_euclid(cell));
    let across = ease(x.rem_euclid(cell), cell);
    let down = ease(y.rem_euclid(cell), cell);
    let upper = blend(
        corner(seed, layer, left, top),
        corner(seed, layer, left + 1, top),
        across,
    );
    let lower = blend(
        corner(seed, layer, left, top + 1),
        corner(seed, layer, left + 1, top + 1),
        across,
    );
    blend(upper, lower, down)
}

/// Places on the globe are counted in this many units to a tile.
pub const UNITS_PER_TILE: i64 = 256;

/// Sines and cosines are counted in this many steps to 1.
const TRIG_ONE: i64 = 1 << 30;

/// A quarter turn in radians, counted in [`TRIG_ONE`].
const QUARTER_TURN: i64 = 1_686_629_713;

/// The sine of an angle from 0 to a quarter turn. This is a Taylor series, good to about 1e-7.
fn sin_small(angle: i64) -> i64 {
    let square = (angle * angle) >> 30;
    let mut sum = TRIG_ONE;
    for n in [10 * 11, 8 * 9, 6 * 7, 4 * 5, 2 * 3] {
        sum = TRIG_ONE - ((square * sum) >> 30) / n;
    }
    (angle * sum) >> 30
}

/// Sine and cosine of a quarter turn times `part / whole`, for parts from `-whole` to `whole`.
pub fn sin_cos_quarter(part: i64, whole: i64) -> (i64, i64) {
    // Shifts round down, so work on the positive side to keep both sides of a face alike.
    let angle = part.abs() * QUARTER_TURN / whole;
    let sin = sin_small(angle) * part.signum();
    (sin, sin_small(QUARTER_TURN - angle))
}

/// One layer of smooth noise through space, read at points on the globe.
#[derive(Clone, Debug)]
pub struct SphereNoise {
    key: u64,
    cell: i64,
    shift: [i64; 3],
}

impl SphereNoise {
    /// Features are about `cell` tiles across, at most 195. Each `layer` is independent.
    pub fn new(seed: u64, layer: u64, cell: i64) -> Self {
        let cell = cell * UNITS_PER_TILE;
        assert!((1..=WIDEST_CELL).contains(&cell), "noise cell of {cell}");
        let key = mix(mix(seed) ^ layer);
        let shift = [1, 2, 3].map(|axis| i64::from(mix(key ^ axis) as u32).rem_euclid(cell));
        Self { key, cell, shift }
    }

    fn corner(&self, x: i64, y: i64, z: i64) -> i64 {
        let at = (x as u64).wrapping_mul(0x8da6_b343_9b1f_2c55)
            ^ (y as u64).wrapping_mul(0xd816_3841_6a09_e667)
            ^ (z as u64).wrapping_mul(0xcb1a_b31f_bb67_ae85);
        (mix(self.key ^ at) >> 48) as i64 - NOISE_MAX
    }

    /// The noise at a point, in `-NOISE_MAX..=NOISE_MAX`.
    pub fn at(&self, point: [i64; 3]) -> i64 {
        let place = [0, 1, 2].map(|i| point[i] + self.shift[i]);
        let [x, y, z] = place.map(|part| part.div_euclid(self.cell));
        let [across, down, deep] = place.map(|part| ease(part.rem_euclid(self.cell), self.cell));
        let row = |y, z| blend(self.corner(x, y, z), self.corner(x + 1, y, z), across);
        let sheet = |z| blend(row(y, z), row(y + 1, z), down);
        blend(sheet(z), sheet(z + 1), deep)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The easing multiplies the largest numbers here. Debug builds stop if one overflows.
    #[test]
    fn the_widest_cells_do_not_overflow() {
        let sphere = SphereNoise::new(1, 1, WIDEST_CELL / UNITS_PER_TILE);
        for step in 0..=100 {
            let place = step * WIDEST_CELL / 100;
            assert!(noise(1, 1, WIDEST_CELL, place, place).abs() <= NOISE_MAX);
            assert!(sphere.at([place; 3]).abs() <= NOISE_MAX);
        }
        assert_eq!(ease(WIDEST_CELL, WIDEST_CELL), ONE);
    }
}
