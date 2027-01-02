//! What goes in and out about fighters. `FORMATS.md` explains it.

use serde::{Deserialize, Serialize};

use crate::{Corner, Cover, SavedReason};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum FighterOrder {
    BuyFighter,
    /// Sends all of these there. They stand a tile apart.
    SendFighters {
        fighters: Vec<u32>,
        x: i32,
        y: i32,
    },
}

/// `x` and `y` are the fighter, unless something else is said.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum FighterEvent {
    FighterBought {
        metal: u32,
        x: i32,
        y: i32,
        ready_at_step: u32,
    },
    FighterReady {
        fighter: u32,
        x: i32,
        y: i32,
    },
    /// One for each fighter of the order. `x` and `y` are where it will stand.
    FighterOrdered {
        fighter: u32,
        x: i32,
        y: i32,
    },
    FighterArrived {
        fighter: u32,
        x: i32,
        y: i32,
        sheltered: bool,
    },
    /// By itself. `x` and `y` are where it goes.
    FighterGoesHome {
        fighter: u32,
        reason: HomeReason,
        x: i32,
        y: i32,
    },
    /// It goes back by itself to where the player sent it last. `x` and `y` are that place.
    FighterReturns {
        fighter: u32,
        x: i32,
        y: i32,
    },
    /// Once a second while an enemy is in reach.
    FighterFired {
        fighter: u32,
        x: i32,
        y: i32,
        enemy: u32,
        enemy_x: i32,
        enemy_y: i32,
        damage: u32,
    },
    /// Once a second for each enemy that a fighter holds up.
    EnemyHitFighter {
        enemy: u32,
        fighter: u32,
        x: i32,
        y: i32,
        damage: u32,
        /// What the fighter has left.
        health: u32,
    },
    /// By slag.
    FighterHurt {
        fighter: u32,
        zone: u32,
        x: i32,
        y: i32,
        size: u32,
        damage: u32,
        health: u32,
        cover: Cover,
        shield: Option<u32>,
    },
    FighterSaved {
        fighter: u32,
        reason: SavedReason,
        shield: Option<u32>,
        zone: u32,
        x: i32,
        y: i32,
        size: u32,
    },
    /// Like [`crate::RoughEvent::CrewInZone`], for a fighter.
    FighterInZone {
        fighter: u32,
        zone: u32,
        x: i32,
        y: i32,
        lands_at_step: u32,
    },
    /// It has all its health again.
    FighterMended {
        fighter: u32,
        x: i32,
        y: i32,
    },
    /// It is gone for good.
    FighterLost {
        fighter: u32,
        x: i32,
        y: i32,
    },
    /// What is left of a fighter or an enemy, as a pile to gather. Not said of ground that nobody
    /// has seen.
    WreckLeft {
        pile: u32,
        x: i32,
        y: i32,
        metal: u32,
    },
}

/// Why a fighter drove home without an order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HomeReason {
    /// Slag is coming. It goes back once the fall is over.
    Slag,
    /// It has little health left. It goes back once it is mended.
    Damage,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct FightersView {
    /// What the next one costs now.
    pub metal_cost: u32,
    pub ready_seconds: u32,
    /// How many there can be, those on order included.
    pub most: u32,
    /// When each one on order is ready.
    pub ready_at_steps: Vec<u32>,
    /// Without a part, and so is `reach`.
    pub max_health: u32,
    pub reach: i32,
    pub damage_per_second: u32,
    pub damage_per_size: u32,
    pub mends_per_second: u32,
    pub goes_home_under: u32,
    pub wreck_metal: u32,
    pub enemy_wreck_metal: u32,
    pub all: Vec<FighterView>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct FighterView {
    pub id: u32,
    pub x: i32,
    pub y: i32,
    pub target_x: i32,
    pub target_y: i32,
    /// The straight lines still ahead, by where each one ends. Left out when it is there.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub route: Vec<Corner>,
    /// Where the player sent it last. It goes back there after it has been home.
    pub post_x: i32,
    pub post_y: i32,
    pub health: u32,
    /// With its part, if it has one, and so is `reach`.
    pub max_health: u32,
    pub reach: i32,
    /// Why it is at home or on its way there without an order.
    pub home: Option<HomeReason>,
    /// Nothing reaches it in the shelter, and it reaches nothing.
    pub sheltered: bool,
    /// The enemy that it shoots at.
    pub enemy: Option<u32>,
}
