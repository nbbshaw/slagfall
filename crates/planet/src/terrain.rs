//! The height field that every region is cut from.
//!
//! Heights depend only on the seed and the tile's place on the planet, never on which region
//! asked. That is what makes neighbouring regions line up.

use crate::noise::{NOISE_MAX, noise};

const HILLS: u64 = 1;
const BUMPS: u64 = 2;
const CANYONS: u64 = 3;

/// How far a canyon floor sits below the land around it.
const CANYON_DEPTH: i64 = 1400;

/// Canyons follow the line where their noise crosses zero, out to this value on each side.
const CANYON_WIDTH: i64 = NOISE_MAX / 5;

/// Height of the land at a tile, counted across the whole planet.
pub fn height(seed: u64, x: i64, y: i64) -> i32 {
    let hills = noise(seed, HILLS, 32, x, y) * 1200 / NOISE_MAX;
    let bumps = noise(seed, BUMPS, 8, x, y) * 160 / NOISE_MAX;

    // 0 on the canyon's centre line and CANYON_WIDTH or more outside it. The floor takes the
    // inner third, and the walls rise over the rest.
    let from_centre = noise(seed, CANYONS, 32, x, y).abs();
    let floor = CANYON_WIDTH / 3;
    let wall = (CANYON_WIDTH - from_centre).clamp(0, CANYON_WIDTH - floor);
    let canyon = wall * CANYON_DEPTH / (CANYON_WIDTH - floor);

    (hills + bumps - canyon) as i32
}
