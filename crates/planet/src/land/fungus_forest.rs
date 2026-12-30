//! Metal-eating fungus forests: round, bare mounds with fungus in the damp hollows between.
//!
//! The hollows are the only cover and it is weak, so sheltering means standing in what eats metal.

use super::scatter::{Scatter, square};
use super::{Land, Spot, ramp};
use crate::noise::UNITS_PER_TILE;
use crate::region::TileShape;
use crate::{Ground, RegionKind};

/// Fungus grows on everything up to this height.
const DAMP: i64 = 0;

/// How far mounds reach from their middle, at most, in tiles.
const MOUND: i64 = 11;
const MOUND_HEIGHT: i64 = 640;

/// The hollows lie about this far below [`DAMP`].
const HOLLOW: i64 = 330;

pub struct FungusForest {
    mounds: Scatter,
}

impl FungusForest {
    pub fn new(seed: u64) -> Self {
        Self {
            mounds: Scatter::new(seed, RegionKind::FungusForest, 0, 16),
        }
    }
}

impl Land for FungusForest {
    fn height(&self, spot: &Spot) -> i64 {
        let reach = MOUND * UNITS_PER_TILE;
        let nearest = self.mounds.around(spot.point).map(square).into_iter().min();
        let near = (reach * reach - nearest.unwrap_or(i64::MAX)).max(0);
        let mound = near * MOUND_HEIGHT / (reach * reach);
        let land = DAMP - HOLLOW + spot.hills / 8 + spot.bumps / 2 + mound;
        // The middle is always bare, so there is somewhere to land. The bumps hide its straight
        // edges.
        let middle = 16 * spot.inside + spot.bumps.abs() / 2;
        land.max(DAMP - HOLLOW + ramp(middle, 16 * 13, 16 * 20, HOLLOW + 40))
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
