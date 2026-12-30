//! Polar ice, the only source of water.
//!
//! This is only a first shape, to tell the kinds apart.

use super::{Land, Spot};
use crate::Ground;
use crate::region::TileShape;

pub struct PolarIce;

impl Land for PolarIce {
    fn height(&self, spot: &Spot) -> i64 {
        300 + spot.hills / 2 + spot.bumps
    }

    fn ground(&self, shape: TileShape) -> Ground {
        shape.ground(Ground::Ice)
    }
}
