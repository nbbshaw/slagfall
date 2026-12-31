//! What goes in and out about machine sites. `FORMATS.md` explains it.

use serde::{Deserialize, Serialize};

use crate::TaskKind;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum MachineOrder {
    BreakSite { crew: u32, site: u32 },
    TurnSite { crew: u32, site: u32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MachineSiteKind {
    Depot,
    GuardPost,
    RepairBay,
    Factory,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SiteState {
    Working,
    Broken,
    /// On the player's side.
    Turned,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum MachineEvent {
    SiteFound {
        site: u32,
        kind: MachineSiteKind,
        x: i32,
        y: i32,
    },
    SiteWorked {
        site: u32,
        crew: u32,
        x: i32,
        y: i32,
        task: TaskKind,
        seconds_left: u32,
    },
    /// The first of the two visits is done.
    SiteHalfTurned {
        site: u32,
        kind: MachineSiteKind,
        crew: u32,
        x: i32,
        y: i32,
    },
    SiteTurned {
        site: u32,
        kind: MachineSiteKind,
        crew: u32,
        x: i32,
        y: i32,
    },
    /// By a crew or by slag, so one of `crew` and `zone` is `None`.
    SiteBroken {
        site: u32,
        kind: MachineSiteKind,
        crew: Option<u32>,
        zone: Option<u32>,
        x: i32,
        y: i32,
        metal: u32,
        rare_metal: u32,
    },
    /// Slag hit it, and may have broken it.
    SiteDamaged {
        site: u32,
        zone: u32,
        x: i32,
        y: i32,
        size: u32,
        damage: u32,
        health: u32,
    },
}

/// A site the player has found.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SiteView {
    pub id: u32,
    pub x: i32,
    pub y: i32,
    pub kind: MachineSiteKind,
    pub state: SiteState,
    pub health: u32,
    pub max_health: u32,
    pub half_turned: bool,
    /// Whether an order to turn it would be allowed now.
    pub can_turn_now: bool,
    /// How long the work takes a crew that is there. Turning takes two visits of this length.
    pub break_seconds: u32,
    pub turn_seconds: u32,
}
