//! Metal-eating fungus forests.
//!
//! This is only a first shape, to tell the kinds apart.

use super::{Land, Spot};
use crate::Ground;
use crate::region::TileShape;

pub struct FungusForest;

impl Land for FungusForest {
    fn height(&self, spot: &Spot) -> i64 {
        spot.hills + spot.bumps
    }

    fn ground(&self, shape: TileShape) -> Ground {
        shape.ground(Ground::Fungus)
    }
}
