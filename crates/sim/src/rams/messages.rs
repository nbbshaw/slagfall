//! What goes in and out about rams. `FORMATS.md` explains it.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum RamOrder {
    BuyRam,
}

/// `fighter` is the ram, which has an id among the fighters. All else that happens to one is told
/// as for any fighter.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum RamEvent {
    /// `x` and `y` are the pad.
    RamBought {
        metal: u32,
        x: i32,
        y: i32,
        ready_at_step: u32,
    },
    RamReady {
        fighter: u32,
        x: i32,
        y: i32,
    },
    EnemyShoved {
        fighter: u32,
        x: i32,
        y: i32,
        enemy: u32,
        from_x: i32,
        from_y: i32,
        to_x: i32,
        to_y: i32,
        /// The landing zone it was shoved towards, or `None` if it was shoved back.
        zone: Option<u32>,
    },
    /// Slag wrecked an enemy that a ram had just shoved. Comes after `EnemyWrecked`, and `x` and
    /// `y` are the enemy.
    ShovedEnemyWrecked {
        fighter: u32,
        enemy: u32,
        zone: u32,
        x: i32,
        y: i32,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct RamsView {
    pub metal_cost: u32,
    /// When each one on order is ready. They count towards the most fighters there can be.
    pub ready_at_steps: Vec<u32>,
    pub max_health: u32,
    pub reach: i32,
    pub shove: i32,
    pub shove_every_seconds: u32,
    pub again_after_seconds: u32,
    pub damage: u32,
    pub zone_within: i32,
    /// Which of the fighters are rams.
    pub all: Vec<RamView>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct RamView {
    pub fighter: u32,
    /// From this step on it can shove again.
    pub shoves_from_step: u32,
}
