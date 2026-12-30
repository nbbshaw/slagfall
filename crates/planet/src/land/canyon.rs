//! Sheltered canyons: deep ravines through hilly land.

use super::{Land, Spot, layer, ramp};
use crate::noise::{NOISE_MAX, SphereNoise};
use crate::region::TileShape;
use crate::{Ground, RegionKind};

/// How far a canyon floor sits below the land around it.
const DEPTH: i64 = 1400;

/// Canyons follow the line where their noise crosses zero, out to this value on each side.
const WIDTH: i64 = NOISE_MAX / 5;

pub struct Canyon {
    ravines: SphereNoise,
}

impl Canyon {
    pub fn new(seed: u64) -> Self {
        Self {
            ravines: layer(seed, RegionKind::Canyon, 0, 32),
        }
    }
}

impl Land for Canyon {
    fn height(&self, spot: &Spot) -> i64 {
        // The floor takes the inner third, and the walls rise over the rest.
        let from_centre = self.ravines.at(spot.point).abs();
        let below_rim = DEPTH - ramp(from_centre, WIDTH / 3, WIDTH, DEPTH);
        spot.hills + spot.bumps - below_rim
    }

    fn ground(&self, shape: TileShape) -> Ground {
        shape.ground(Ground::Dust)
    }
}
