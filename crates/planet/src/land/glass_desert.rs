//! Glass deserts: wide, open land with little cover.
//!
//! This is only a first shape, to tell the kinds apart.

use super::{Land, Spot};
use crate::Ground;
use crate::region::TileShape;

pub struct GlassDesert;

impl Land for GlassDesert {
    fn height(&self, spot: &Spot) -> i64 {
        spot.hills / 2 + spot.bumps
    }

    fn ground(&self, shape: TileShape) -> Ground {
        shape.ground(Ground::Glass)
    }
}
