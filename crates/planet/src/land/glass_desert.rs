//! Glass deserts: wide, open land that old falls melted smooth.
//!
//! There is no natural cover, on purpose. Falls are about as likely everywhere, and nothing blocks
//! the view, so shelter is something players must bring.

use super::{Land, Spot};
use crate::Ground;
use crate::region::TileShape;

pub struct GlassDesert;

impl Land for GlassDesert {
    fn height(&self, spot: &Spot) -> i64 {
        // Long, low swells. Glass flowed into every dip, so few of the shared bumps are left.
        spot.hills / 4 + spot.bumps / 3
    }

    fn ground(&self, shape: TileShape) -> Ground {
        shape.ground(Ground::Glass)
    }
}
