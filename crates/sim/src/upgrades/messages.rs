//! What goes in and out about upgrades. `FORMATS.md` explains it.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum UpgradeOrder {
    /// `id` is the crew, the shield or the building, or 0 for what the outpost sells for every
    /// beacon or fighter. The part decides which of them it is.
    FitUpgrade { upgrade: String, id: u32 },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum UpgradeEvent {
    UpgradeFitted {
        upgrade: String,
        on: UpgradeTarget,
        id: u32,
        x: i32,
        y: i32,
        metal: u32,
        rare_metal: u32,
        /// When it can be used again.
        ready_at_step: u32,
    },
}

/// What kind of thing a part is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UpgradeTarget {
    Crew,
    Shield,
    /// A gun too.
    Building,
    Fighter,
    /// Every beacon, standing or not. Bought once, at the outpost or a building.
    Beacon,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct UpgradesView {
    /// How fast a crew with no part walks, to compare the parts with.
    pub crew_speed_per_second: i32,
    pub parts: Vec<PartView>,
    pub fitted: Vec<FittedView>,
}

/// A part the player can buy, and the numbers of what it is for once it is fitted.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PartView {
    pub upgrade: String,
    pub on: UpgradeTarget,
    /// What must be fitted first, or `None` for a first step.
    pub needs: Option<String>,
    /// The kind of building it is for. For a beacon, the kind that it is bought at, or
    /// `None` if the outpost sells it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    pub metal: u32,
    pub rare_metal: u32,
    /// Only for a crew.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub speed_per_second: Option<i32>,
    /// Only for a crew: how fast it gathers from slag that is still hot. 100 is as usual.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hot_gather_percent: Option<u32>,
    /// Only for a shield.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub radius: Option<i32>,
    /// Only for a building: how fast it makes goods. 100 is as usual.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub work_percent: Option<u32>,
    /// Only for a building: how much it uses for the same goods. 100 is as usual.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub takes_percent: Option<u32>,
    /// Only for a beacon, a gun and a fighter.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reach: Option<i32>,
    /// Only for a beacon: the total forecast size it then holds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hold: Option<u32>,
    /// Only for a gun and a fighter.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_health: Option<u32>,
    /// Only for a gun: what it does without powder.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub damage_per_second: Option<u32>,
    /// Only for a crew, a shield, and a building that makes goods.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub damage_per_size: Option<u32>,
    /// Only for a shield: what it loses when it keeps a blast from what it covers. 0 while it
    /// does so for free.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blast_damage_per_size: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct FittedView {
    pub on: UpgradeTarget,
    /// 0 for the beacon and the fighters.
    pub id: u32,
    pub upgrade: String,
}
