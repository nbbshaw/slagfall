//! Slag seas: molten slag with islands of crust.
//!
//! The question here is which island to stand on. Slag that splashed ashore has cooled into rims,
//! which stand above the sea and draw the falls. A small island is all rim. A large one has a
//! hollow behind its rim, which is the only shelter.

use super::{Land, Spot, layer, ramp};
use crate::noise::{NOISE_MAX, SphereNoise, UNITS_PER_TILE, mix};
use crate::region::TileShape;
use crate::{Ground, RegionKind};

/// Molten slag is level, at this height everywhere.
const SEA_LEVEL: i64 = -1100;

/// The sea bed lies between these depths. Near an edge a neighbour's land rises out of it, and
/// the changing depth is what makes the shore wind.
const SHALLOWEST: i64 = 40;
const DEEPEST: i64 = 480;

/// How far the rim of an island stands above the sea.
const RIM: i64 = 440;

/// The rim is highest this far in from the shore, and ends this far in.
const CREST: i64 = 5 * UNITS_PER_TILE / 2;
const HOLLOW: i64 = 5 * UNITS_PER_TILE;

/// How far the hollow behind a rim stands above the sea.
const FLOOR: i64 = 100;

/// There is one island, or none, in each cube of space this wide. The ground cuts through the
/// cubes, so islands come in many sizes.
const SPACING: i64 = 18 * UNITS_PER_TILE;

/// The smallest and largest distance from the centre of an island to its shore.
const RADIUS: [i64; 2] = [5 * UNITS_PER_TILE, 10 * UNITS_PER_TILE];

/// Molten slag at least this wide surrounds the island in the middle of a region.
const MOAT: i64 = 4 * UNITS_PER_TILE;

pub struct SlagSea {
    islands: u64,
    bed: SphereNoise,
}

impl SlagSea {
    pub fn new(seed: u64) -> Self {
        Self {
            islands: mix(mix(seed) ^ (200 + 10 * RegionKind::SlagSea as u64)),
            bed: layer(seed, RegionKind::SlagSea, 1, 9),
        }
    }

    /// How far a place is inside the shore of the scattered islands. Less than 0 is out at sea.
    fn inside_islands(&self, point: [i64; 3]) -> i64 {
        let cube = point.map(|part| part.div_euclid(SPACING));
        let mut most = -SPACING;
        for near in 0..27 {
            let cube = [
                cube[0] + near % 3 - 1,
                cube[1] + near / 3 % 3 - 1,
                cube[2] + near / 9 - 1,
            ];
            let key = cube
                .iter()
                .fold(self.islands, |key, &part| mix(key ^ part as u64));
            let pick = |number: u64, below: i64| (mix(key ^ number) % below as u64) as i64;
            let radius = RADIUS[0] + pick(4, RADIUS[1] - RADIUS[0]);
            let away: i64 = [0, 1, 2]
                .map(|i| point[i] - cube[i] * SPACING - pick(i as u64 + 1, SPACING))
                .iter()
                .map(|part| part * part)
                .sum();
            most = most.max(radius - away.isqrt());
        }
        most
    }
}

impl Land for SlagSea {
    fn height(&self, spot: &Spot) -> i64 {
        // Doubled, because noise seldom comes near its limits.
        let bed = (2 * self.bed.at(spot.point)).clamp(-NOISE_MAX, NOISE_MAX);
        // Moves every shore by up to two and a half tiles, so that islands are neither round nor square.
        let winding = 5 * UNITS_PER_TILE / 2 * bed / NOISE_MAX;
        // The middle always rises above the sea, so there is somewhere to land.
        let middle = (spot.inside - 13) * UNITS_PER_TILE + winding;
        let others = self.inside_islands(spot.point) + winding;
        let crust = middle.max(others.min(-MOAT - middle));
        if crust <= 0 {
            let depth = (SHALLOWEST + DEEPEST + (DEEPEST - SHALLOWEST) * bed / NOISE_MAX) / 2;
            return SEA_LEVEL + crust.max(-depth);
        }
        let rim = ramp(crust, 0, CREST, RIM) - ramp(crust, CREST, HOLLOW, RIM - FLOOR);
        SEA_LEVEL + rim + ramp(crust, 0, CREST, spot.bumps.abs() / 2)
    }

    fn level(&self) -> Option<i64> {
        Some(SEA_LEVEL)
    }

    fn ground(&self, shape: TileShape) -> Ground {
        if self.is_firm(shape.height) {
            shape.ground(Ground::Dust)
        } else {
            Ground::MoltenSlag
        }
    }

    fn is_firm(&self, height: i32) -> bool {
        i64::from(height) > SEA_LEVEL
    }
}
