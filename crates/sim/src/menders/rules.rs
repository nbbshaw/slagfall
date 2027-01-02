//! The numbers in `game/data/menders.json`.

use serde::{Deserialize, Serialize};

use crate::rules::{MOST, in_range};

/// Few enough that one glance counts them.
const MOST_MENDERS: u32 = 20;

/// What mending costs is not here, because a mender pays what a crew pays.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MenderRules {
    pub metal_cost: u32,
    /// From paying for one until it is there.
    pub ready_seconds: u32,
    /// The most there can be, those on order and those that are down included.
    pub most: u32,
    pub health: u32,
    /// What slag of size 1 takes off it, anywhere in the blast.
    pub damage_per_size: u32,
    /// It flies straight there, whatever the land is like.
    pub speed_per_second: u32,
    /// How long it needs for what a crew mends in a second.
    pub seconds_per_crew_second: u32,
    /// It takes nothing out of the store that would leave less than this.
    pub metal_floor: u32,
    /// Whether it goes to the shelter as a warning begins, and comes out once the fall is over.
    /// Otherwise it goes on working while slag comes down.
    pub shelters_from_slag: bool,
}

impl MenderRules {
    pub(crate) fn check(&self) -> Result<(), String> {
        in_range("metal_cost", self.metal_cost, 1, MOST)?;
        in_range("ready_seconds", self.ready_seconds, 1, 3600)?;
        in_range("most", self.most, 1, MOST_MENDERS)?;
        in_range("health", self.health, 1, MOST)?;
        in_range("damage_per_size", self.damage_per_size, 0, MOST)?;
        in_range("speed_per_second", self.speed_per_second, 10, MOST)?;
        in_range(
            "seconds_per_crew_second",
            self.seconds_per_crew_second,
            1,
            60,
        )?;
        in_range("metal_floor", self.metal_floor, 0, MOST)
    }
}
