//! The numbers in `game/data/carry.json`.

use serde::{Deserialize, Serialize};

use crate::rules::{MOST, in_range};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CarryRules {
    /// Metal counts at once until the calm before this fall. 1 is from the start.
    pub from_fall: u32,
    /// The most metal of both kinds together that a crew can carry on foot.
    pub load: u32,
    /// How fast a crew on foot walks with a full load, against one with none. Part of a load
    /// slows a crew by the same part.
    pub loaded_speed_percent: u32,
    /// The most a crew that drives a truck can carry. It is as fast as without a load.
    pub truck_load: u32,
    /// Whether a truck that has emptied its pile goes on to others close by until it is full.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub trucks_fill_up: bool,
}

impl CarryRules {
    pub(crate) fn check(&self) -> Result<(), String> {
        in_range("from_fall", self.from_fall, 1, MOST)?;
        in_range("load", self.load, 1, MOST)?;
        in_range("loaded_speed_percent", self.loaded_speed_percent, 1, 100)?;
        in_range("truck_load", self.truck_load, self.load, MOST)
    }
}
