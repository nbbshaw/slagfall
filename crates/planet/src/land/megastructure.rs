//! Ruined megastructures: the floors of huge old buildings.
//!
//! This is only a first shape, to tell the kinds apart.

use super::{Land, Spot};
use crate::Ground;
use crate::region::TileShape;

pub struct Megastructure;

impl Land for Megastructure {
    fn height(&self, spot: &Spot) -> i64 {
        spot.hills / 4 + spot.bumps
    }

    fn ground(&self, shape: TileShape) -> Ground {
        shape.ground(Ground::Ruin)
    }
}
