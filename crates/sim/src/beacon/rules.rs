//! The numbers in `game/data/beacon.json`.

use serde::{Deserialize, Serialize};

use crate::MAP_SIZE;
use crate::rules::{MOST, in_range};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BeaconRules {
    pub metal_cost: u32,
    /// It calls slag whose landing zone has its middle within this distance.
    pub reach: i32,
    /// The most slag it can call, as forecast sizes added up, because that is all the player can
    /// see. What comes may weigh more.
    pub hold: u32,
}

impl BeaconRules {
    pub(crate) fn check(&self) -> Result<(), String> {
        in_range("metal_cost", self.metal_cost, 1, MOST)?;
        in_range("reach", self.reach, 1, MAP_SIZE)?;
        in_range("hold", self.hold, 1, 20)
    }
}
