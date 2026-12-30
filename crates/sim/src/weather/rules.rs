//! The numbers in `game/data/weather.json`.

use serde::{Deserialize, Serialize};

use crate::rules::{MOST, in_range};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WeatherRules {
    /// The first fall that can have weather. Never the very first, which nothing could announce.
    pub first_fall: u32,
    /// How many falls after one with weather have none. At least one, so that there is only ever
    /// one weather to tell the player about.
    pub falls_between: u32,
    /// How often a fall that may have weather does.
    pub chance_percent: u32,
    pub acid_fog: FogRules,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FogRules {
    /// What a crew loses while it is outside and no working shield covers it.
    pub crew_damage_per_second: u32,
    /// The player is warned when a crew outside has this long left, or less.
    pub crew_warned_at_seconds: u32,
}

impl WeatherRules {
    pub(crate) fn check(&self) -> Result<(), String> {
        in_range("first_fall", self.first_fall, 2, 100)?;
        in_range("falls_between", self.falls_between, 1, 100)?;
        in_range("chance_percent", self.chance_percent, 0, 100)?;
        let damage = self.acid_fog.crew_damage_per_second;
        in_range("fog crew_damage_per_second", damage, 1, MOST)?;
        let warned_at = self.acid_fog.crew_warned_at_seconds;
        in_range("fog crew_warned_at_seconds", warned_at, 1, 100)
    }
}
