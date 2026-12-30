//! Smooth seeded noise in whole numbers.

/// Noise values lie in `-NOISE_MAX..=NOISE_MAX`.
pub const NOISE_MAX: i64 = 1 << 15;

const ONE: i64 = 1 << 16;

/// The mixing step of SplitMix64.
fn mix(mut z: u64) -> u64 {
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
