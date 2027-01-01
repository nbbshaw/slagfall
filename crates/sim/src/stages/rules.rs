//! The numbers in `game/data/stages.json`.

use serde::{Deserialize, Serialize};

use crate::rules::in_range;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StageRules {
    /// How many falls the player can choose from once the region is ready to be secured. The
    /// last of them is the proving fall if they have not called it before.
    /// As many as `last_fall` or more means that it never comes by itself before that one.
    pub falls_to_call: u32,
    /// A region that is not secured by this fall is not taken. It takes the place of `count` in
    /// `falls.json`.
    pub last_fall: u32,
    /// Where no factory holds the region, the player can call the proving fall once this many
    /// waves are over, or all that come before the last fall, if those are fewer.
    pub waves_to_call: u32,
    /// Off for a player's first region: the proving fall then comes by itself.
    pub player_calls: bool,
}

impl StageRules {
    pub(crate) fn check(&self) -> Result<(), String> {
        in_range("falls_to_call", self.falls_to_call, 1, 100)?;
        in_range("last_fall", self.last_fall, 1, 100)?;
        in_range("waves_to_call", self.waves_to_call, 0, 100)
    }

    /// The last fall the player can choose if `first` is the first.
    pub(crate) fn prove_by(&self, first: u32) -> u32 {
        (first + self.falls_to_call - 1).min(self.last_fall)
    }
}
