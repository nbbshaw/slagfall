//! The numbers in `game/data/rams.json`.

use serde::{Deserialize, Serialize};

use crate::MAP_SIZE;
use crate::rules::{MOST, in_range};

/// Everything else about a ram is as `fighters.json` says.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RamRules {
    pub metal_cost: u32,
    pub health: u32,
    /// How far away it can shove an enemy.
    pub reach: i32,
    /// How far it shoves one, if nothing is in the way.
    pub shove: i32,
    /// From one shove of a ram to its next.
    pub shove_every_seconds: u32,
    /// How long no ram can shove the same enemy again.
    pub again_after_seconds: u32,
    /// What a shove takes off an enemy.
    pub damage: u32,
    /// It shoves an enemy towards a landing zone that is this near to it, and otherwise back.
    pub zone_within: i32,
}

impl RamRules {
    /// `goes_home_under` is the number in `fighters.json`.
    pub(crate) fn check(&self, goes_home_under: u32) -> Result<(), String> {
        in_range("metal_cost", self.metal_cost, 1, MOST)?;
        in_range("health", self.health, goes_home_under.max(1), MOST)?;
        in_range("reach", self.reach, 0, MAP_SIZE)?;
        in_range("shove", self.shove, 1, MAP_SIZE)?;
        in_range("shove_every_seconds", self.shove_every_seconds, 1, 3600)?;
        in_range("again_after_seconds", self.again_after_seconds, 1, 3600)?;
        in_range("damage", self.damage, 0, MOST)?;
        in_range("zone_within", self.zone_within, 0, MAP_SIZE)
    }
}
