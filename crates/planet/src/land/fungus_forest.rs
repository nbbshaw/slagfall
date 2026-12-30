//! Metal-eating fungus forests: round, bare mounds with fungus in the damp hollows between.
//!
//! The hollows are the only cover and it is weak, so sheltering means standing in what eats metal.

use super::scatter::{Scatter, square};
use super::{Land, Spot};
use crate::noise::{UNITS_PER_TILE, mix};
use crate::region::TileShape;
use crate::{Ground, RegionKind};

/// Fungus grows on everything up to this height.
const DAMP: i64 = 0;

/// How far mounds reach from their middle, at most, in units of the globe.
const MOUND: i64 = 11 * UNITS_PER_TILE;
const MOUND_HEIGHT: i64 = 640;

/// The hollows lie about this far below [`DAMP`].
const HOLLOW: i64 = 330;

/// How far the landing mound can be from the middle of the region in each direction. Further out,
/// the ground would cut off too little of the mound for a pad.
const ASIDE: i64 = 4 * UNITS_PER_TILE;

pub struct FungusForest {
    seed: u64,
    mounds: Scatter,
}

impl FungusForest {
    pub fn new(seed: u64) -> Self {
        Self {
            seed,
            mounds: Scatter::new(seed, RegionKind::FungusForest, 0, 16),
        }
    }
}

/// How high a mound stands, from the square of the way to its middle.
fn mound(square: i64) -> i64 {
    (MOUND * MOUND - square).max(0) * MOUND_HEIGHT / (MOUND * MOUND)
}

impl Land for FungusForest {
    fn height(&self, spot: &Spot) -> i64 {
        let nearest = self.mounds.around(spot.point).map(square).into_iter().min();
        let land = spot.hills / 8 + spot.bumps / 2 + mound(nearest.unwrap_or(i64::MAX));
        // One more mound near the middle is always bare, so there is somewhere to land.
        let hash = spot
            .middle
            .iter()
            .fold(self.seed, |hash, &part| mix(hash ^ part as u64));
        let to_landing = [0, 1, 2].map(|axis| {
            let aside = (hash >> (16 * axis)) as i64 & 0xffff;
            spot.middle[axis] + ((aside * 2 * ASIDE) >> 16) - ASIDE - spot.point[axis]
        });
        DAMP - HOLLOW + land.max(mound(square(to_landing)))
    }

    fn ground(&self, shape: TileShape) -> Ground {
        shape.ground(if self.is_firm(shape.height) {
            Ground::Dust
        } else {
            Ground::Fungus
        })
    }

    /// Fungus would eat the pad.
    fn is_firm(&self, height: i32) -> bool {
        i64::from(height) > DAMP
    }
}
