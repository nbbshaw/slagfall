//! Slag seas: molten slag with islands of crust.
//!
//! The question here is which island to stand on. Slag that splashed ashore has cooled into rims,
//! which stand above the sea and draw the falls. A small island is all rim. A large one has a
//! hollow behind its rim, which is the only shelter.

use super::{Land, Spot, layer, ramp};
use crate::noise::{NOISE_MAX, SphereNoise, UNITS_PER_TILE, mix};
use crate::region::TileShape;
use crate::{Ground, RegionKind};

/// Molten slag is level at this height everywhere, also where a neighbour's land mixes in.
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
const FLOOR: i64 = 60;

/// There is one island, or none, in each cube of space this wide. The ground cuts through the
/// cubes, so islands come in many sizes.
const SPACING: i64 = 18 * UNITS_PER_TILE;

/// The smallest and largest distance from the centre of an island to its shore.
const RADIUS: [i64; 2] = [5 * UNITS_PER_TILE, 10 * UNITS_PER_TILE];

/// Places further than this from every shore are all alike.
const FAR_OUT: i64 = -5 * UNITS_PER_TILE;

/// An island whose cube is at least this far off makes no difference.
const REACH: i64 = RADIUS[1] - FAR_OUT;

/// Molten slag at least this wide surrounds the island under the landing pad.
const MOAT: i64 = 4 * UNITS_PER_TILE;

/// The island under the landing pad is two rounds of crust run together. The first is always big
/// enough for the pad. These are the smallest and largest distance to the shore of each.
const HOME: [i64; 2] = [9 * UNITS_PER_TILE, 12 * UNITS_PER_TILE];
const ANNEX: [i64; 2] = [6 * UNITS_PER_TILE, 8 * UNITS_PER_TILE];

/// How far the first round may lie from the middle of the region each way, and the second from
/// the first. Both stay well away from the edges.
const ASIDE: i64 = 4 * UNITS_PER_TILE;
const APART: i64 = 5 * UNITS_PER_TILE;

/// A number from `from` up to `to`, picked by a key.
fn pick(key: u64, number: u64, [from, to]: [i64; 2]) -> i64 {
    from + (mix(key ^ number) % (to - from) as u64) as i64
}

/// How far a place is inside a round island, from its distance to the centre each way.
fn inside_round<const N: usize>(radius: i64, away: [i64; N]) -> i64 {
    radius - away.iter().map(|part| part * part).sum::<i64>().isqrt()
}

pub struct SlagSea {
    islands: u64,
    homes: u64,
    bed: SphereNoise,
}

impl SlagSea {
    pub fn new(seed: u64) -> Self {
        // The same numbering as for layers of noise.
        let key = |number| mix(mix(seed) ^ (200 + 10 * RegionKind::SlagSea as u64 + number));
        Self {
            islands: key(0),
            homes: key(2),
            bed: layer(seed, RegionKind::SlagSea, 1, 9),
        }
    }

    /// How far a place is inside the shore of the scattered islands. Less than 0 is out at sea,
    /// and [`FAR_OUT`] is the least it gives.
    fn inside_islands(&self, point: [i64; 3]) -> i64 {
        let home = point.map(|part| part.div_euclid(SPACING));
        // How far the cubes before, around and after the place are from it, along each axis.
        let gaps = [0, 1, 2].map(|i| {
            let before = point[i] - home[i] * SPACING;
            [before, 0, SPACING - before].map(|gap| gap * gap)
        });
        let mut most = FAR_OUT;
        for x in 0..3 {
            let key = mix(self.islands ^ (home[0] + x as i64 - 1) as u64);
            for y in 0..3 {
                let gap = gaps[0][x] + gaps[1][y];
                if gap >= REACH * REACH {
                    continue;
                }
                let key = mix(key ^ (home[1] + y as i64 - 1) as u64);
                for (z, deep) in gaps[2].into_iter().enumerate() {
                    if gap + deep >= REACH * REACH {
                        continue;
                    }
                    let key = mix(key ^ (home[2] + z as i64 - 1) as u64);
                    let cube = [x, y, z];
                    let away = [0, 1, 2].map(|i| {
                        let corner = (home[i] + cube[i] as i64 - 1) * SPACING;
                        point[i] - corner - pick(key, i as u64 + 1, [0, SPACING])
                    });
                    most = most.max(inside_round(pick(key, 4, RADIUS), away));
                }
            }
        }
        most
    }

    /// How far a place is inside the shore of the island under the landing pad.
    fn inside_home(&self, spot: &Spot) -> i64 {
        let key = mix(self.homes ^ spot.region as u64);
        let mut away = spot.from_middle.map(|part| part * UNITS_PER_TILE / 2);
        away[0] -= pick(key, 1, [-ASIDE, ASIDE]);
        away[1] -= pick(key, 2, [-ASIDE, ASIDE]);
        let first = inside_round(pick(key, 3, HOME), away);
        away[0] -= pick(key, 4, [-APART, APART]);
        away[1] -= pick(key, 5, [-APART, APART]);
        first.max(inside_round(pick(key, 6, ANNEX), away))
    }
}

impl Land for SlagSea {
    fn height(&self, spot: &Spot) -> i64 {
        // Doubled, because noise seldom comes near its limits.
        let bed = (2 * self.bed.at(spot.point)).clamp(-NOISE_MAX, NOISE_MAX);
        // Moves every shore by up to two and a half tiles, so that islands are neither round nor square.
        let winding = 5 * UNITS_PER_TILE / 2 * bed / NOISE_MAX;
        let middle = self.inside_home(spot) + winding;
        let crust = if middle > 0 {
            middle
        } else {
            let others = self.inside_islands(spot.point) + winding;
            middle.max(others.min(-MOAT - middle))
        };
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
