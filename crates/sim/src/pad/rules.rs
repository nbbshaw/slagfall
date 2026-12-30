//! The numbers in `game/data/pad.json`.

use serde::{Deserialize, Serialize};

use crate::MAP_SIZE;
use crate::rules::{MOST, in_range};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PadRules {
    pub health: u32,
    pub radius: i32,
    pub damage_per_size: u32,
}

impl PadRules {
    pub(crate) fn check(&self) -> Result<(), String> {
        in_range("pad health", self.health, 1, MOST)?;
        in_range("pad radius", self.radius, 0, MAP_SIZE)?;
        in_range("pad damage_per_size", self.damage_per_size, 0, MOST)?;
        Ok(())
    }
}
