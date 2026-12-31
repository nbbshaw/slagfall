//! The numbers in `game/data/loss.json`.

use serde::{Deserialize, Serialize};

use crate::rules::{MOST, in_range};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LossRules {
    /// Paid as the player gives a memorial its place.
    pub memorial_metal: u32,
    /// How long one crew works on it.
    pub memorial_seconds: u32,
    /// The length of each side.
    pub memorial_tiles: i32,
}

impl LossRules {
    pub(crate) fn check(&self) -> Result<(), String> {
        in_range("memorial_metal", self.memorial_metal, 0, MOST)?;
        in_range("memorial_seconds", self.memorial_seconds, 1, 3600)?;
        in_range("memorial_tiles", self.memorial_tiles, 1, 8)
    }
}
