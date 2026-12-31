//! The numbers in `game/data/crews.json`.

use serde::{Deserialize, Serialize};

use crate::MAP_SIZE;
use crate::rules::{MOST, in_range};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CrewRules {
    pub health: u32,
    pub speed_per_second: i32,
    pub damage_per_size: u32,
    pub heal_per_second: u32,
    /// The price in rare metal of having a crew that is down back. Only calm is quiet enough.
    pub treatment_cost: u32,
    pub gather_per_second: u32,
    pub repair_per_second: u32,
    pub repair_metal_per_second: u32,
    /// Whether crews with no work go to the shelter by themselves as a warning begins, and as soon
    /// as they finish during a warning or a fall, until the
    /// player says otherwise. They wait where they are if this is left out.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub shelter_after_work: bool,
    /// Whether crews go round cliffs and molten slag. Off while it is left out: they then walk
    /// straight over everything.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub walk_around: bool,
    pub start: Vec<CrewStart>,
}

/// Where a crew starts, counted from the middle of the pad.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CrewStart {
    pub name: String,
    pub x: i32,
    pub y: i32,
}

impl CrewRules {
    pub(crate) fn check(&self) -> Result<(), String> {
        in_range("crew health", self.health, 1, MOST)?;
        in_range("speed_per_second", self.speed_per_second, 1, MAP_SIZE)?;
        in_range("crew damage_per_size", self.damage_per_size, 0, MOST)?;
        in_range("heal_per_second", self.heal_per_second, 1, MOST)?;
        in_range("treatment_cost", self.treatment_cost, 0, MOST)?;
        in_range("gather_per_second", self.gather_per_second, 1, MOST)?;
        in_range("repair_per_second", self.repair_per_second, 1, MOST)?;
        in_range(
            "repair_metal_per_second",
            self.repair_metal_per_second,
            0,
            MOST,
        )?;
        in_range("the number of crews", self.start.len(), 1, 100)?;
        for crew in &self.start {
            in_range("crew start x", crew.x, -MAP_SIZE, MAP_SIZE)?;
            in_range("crew start y", crew.y, -MAP_SIZE, MAP_SIZE)?;
        }
        Ok(())
    }
}
