//! What goes out about power. `FORMATS.md` explains it.

use serde::Serialize;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PowerEvent {
    /// Said when power becomes short, and again as a warning begins while it still is.
    PowerShort { supply: u32, needed: u32 },
    /// There is enough again.
    PowerBack { supply: u32, needed: u32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct PowerView {
    /// How many shields there is power for.
    pub supply: u32,
    /// How many shields use it.
    pub needed: u32,
    pub is_short: bool,
    /// What shields lose while power is short, against what they lose otherwise.
    pub short_damage_percent: u32,
    /// Whether a solar flare takes some of the outpost's power now, which `supply` already counts.
    /// It lasts through the calm after its fall. Left out at all other times.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub weakened_by_flare: bool,
}
