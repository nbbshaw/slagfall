//! The numbers in `game/data/trucks.json`.

use serde::{Deserialize, Serialize};

use crate::rules::{MOST, in_range, is_zero};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TruckRules {
    pub metal_cost: u32,
    /// How much more each one costs than the one before.
    pub metal_cost_rise: u32,
    /// The same for each one.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub rare_metal_cost: u32,
    /// How fast a crew drives on a road, where 100 is as fast as on foot on open ground.
    pub road_speed_percent: u32,
    /// The same off the road. Never more than on one.
    pub open_speed_percent: u32,
    pub health: u32,
    pub damage_per_size: u32,
}

impl TruckRules {
    pub(crate) fn check(&self) -> Result<(), String> {
        in_range("metal_cost", self.metal_cost, 0, MOST)?;
        // Nothing else limits how many there are.
        let least = u32::from(self.metal_cost == 0);
        in_range("metal_cost_rise", self.metal_cost_rise, least, MOST)?;
        in_range("rare_metal_cost", self.rare_metal_cost, 0, MOST)?;
        in_range("road_speed_percent", self.road_speed_percent, 100, 1000)?;
        let most = self.road_speed_percent;
        in_range("open_speed_percent", self.open_speed_percent, 100, most)?;
        in_range("health", self.health, 1, MOST)?;
        in_range("damage_per_size", self.damage_per_size, 0, MOST)
    }
}
