//! Polar ice, the only source of water: a wide, open sheet broken into plates.
//!
//! Where plates pull apart there is a narrow crevasse, and where they push together a low ridge.
//! The ice is out in the open. Crevasses shelter from the falls, but hold only rock and old slag.

use super::scatter::{Scatter, square};
use super::{Land, Spot, layer, ramp};
use crate::noise::{NOISE_MAX, SphereNoise, UNITS_PER_TILE};
use crate::region::TileShape;
use crate::{Ground, RegionKind};

/// How far a crevasse reaches to each side of the crack, in units of the globe.
const CRACK: i64 = 9 * UNITS_PER_TILE / 4;
const DEEPEST: i64 = 750;

const RIDGE: i64 = 3 * UNITS_PER_TILE;
const HIGHEST: i64 = 260;

pub struct PolarIce {
    plates: Scatter,
    /// Whether plates pull apart, above 0, or push together.
    pull: SphereNoise,
}

impl PolarIce {
    pub fn new(seed: u64) -> Self {
        Self {
            plates: Scatter::new(seed, RegionKind::PolarIce, 0, 24),
            pull: layer(seed, RegionKind::PolarIce, 1, 16),
        }
    }

    /// How far a place is from the nearest crack between two plates, up to [`RIDGE`].
    fn crack_distance(&self, point: [i64; 3]) -> i64 {
        let ways = self.plates.around(point);
        let own = ways
            .into_iter()
            .min_by_key(|&way| square(way))
            .expect("there are always points around");
        let mut nearest = RIDGE;
        for way in ways {
            let further = square(way) - square(own);
            let between = square([0, 1, 2].map(|axis| way[axis] - own[axis]));
            // The crack is `further / (2 * sqrt(between))` away. Roots are slow, so first leave
            // out the cracks that are too far to matter, which are nearly all.
            if between > 0 && further * further < 4 * RIDGE * RIDGE * between {
                nearest = nearest.min(further / (2 * (between as u64).isqrt() as i64));
            }
        }
        nearest
    }
}

impl Land for PolarIce {
    fn height(&self, spot: &Spot) -> i64 {
        let sheet = 300 + spot.hills / 3 + spot.bumps / 2;
        let pull = self.pull.at(spot.point);
        let depth = ramp(pull, NOISE_MAX / 9, NOISE_MAX / 3, DEEPEST);
        let rise = ramp(-pull, 0, NOISE_MAX / 6, HIGHEST);
        if depth == 0 && rise == 0 {
            return sheet;
        }
        let away = self.crack_distance(spot.point);
        sheet - depth + ramp(away, CRACK / 5, CRACK, depth) + rise - ramp(away, 0, RIDGE, rise)
    }

    fn ground(&self, shape: TileShape) -> Ground {
        shape.ground(Ground::Ice)
    }
}
