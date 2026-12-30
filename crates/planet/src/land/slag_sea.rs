//! Slag seas: molten slag with islands of crust.
//!
//! This is only a first shape, to tell the kinds apart. Its molten part still ends in a straight
//! line 8 tiles from the edge, where the neighbour's height starts to mix in.

use super::{Land, Spot, ramp};
use crate::Ground;
use crate::region::TileShape;

/// Molten slag is level at this height, except within 8 tiles of the edge, where a lower neighbour
/// can pull it down.
const SEA_LEVEL: i64 = -1100;

pub struct SlagSea;

impl Land for SlagSea {
    fn height(&self, spot: &Spot) -> i64 {
        // The middle always rises above the sea, so there is somewhere to land.
        let island = ramp(spot.inside, 8, 20, 700);
        let crust = SEA_LEVEL - 100 + spot.hills / 3 + spot.bumps + island;
        crust.max(SEA_LEVEL)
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
