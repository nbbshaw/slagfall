//! The numbers in `game/data/roads.json`.

use serde::{Deserialize, Serialize};

use crate::MAP_SIZE;
use crate::rules::{MOST, in_range};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoadRules {
    pub metal_per_tile: u32,
    /// How fast crews are on a road, where 100 is as fast as on open ground.
    pub speed_percent: u32,
    /// Slag cuts the road on every tile whose middle is this near to where it lands.
    pub cut_radius_per_size: i32,
    /// A crew mends one tile a second.
    pub repair_metal_per_tile: u32,
}

impl RoadRules {
    pub(crate) fn check(&self) -> Result<(), String> {
        // A free road would let one order after another cover the map.
        in_range("metal_per_tile", self.metal_per_tile, 1, MOST)?;
        in_range("speed_percent", self.speed_percent, 100, 1000)?;
        in_range("cut_radius_per_size", self.cut_radius_per_size, 0, MAP_SIZE)?;
        in_range("repair_metal_per_tile", self.repair_metal_per_tile, 0, MOST)
    }
}
