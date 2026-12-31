//! The numbers in `game/data/settled.json`.

use serde::{Deserialize, Serialize};

use crate::rules::{MOST, in_range};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SettledRules {
    /// What the administrator can spend on mending after each fall. The rest is not kept.
    pub metal_a_fall: u32,
    /// How long after the end of a fall the first belt is mended.
    pub mending_waits_seconds: u32,
    pub seconds_between_belts: u32,
    /// The most that leaves the pad as each fall begins, all kinds of goods added up.
    pub goods_sent_a_fall: u32,
}

impl SettledRules {
    pub(crate) fn check(&self) -> Result<(), String> {
        in_range("metal_a_fall", self.metal_a_fall, 0, MOST)?;
        in_range("mending_waits_seconds", self.mending_waits_seconds, 0, 3600)?;
        in_range("seconds_between_belts", self.seconds_between_belts, 1, 3600)?;
        in_range("goods_sent_a_fall", self.goods_sent_a_fall, 0, MOST)
    }
}
