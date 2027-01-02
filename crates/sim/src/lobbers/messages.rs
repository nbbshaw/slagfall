//! What lobbers say to the game.

use serde::Serialize;

/// `x` and `y` are the lobber, unless something else is said.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum LobberEvent {
    /// It stands still from now on, and throws its first shell at this step, or once salvage
    /// begins if it is quiet then.
    LobberStopped {
        enemy: u32,
        x: i32,
        y: i32,
        throws_at_step: u32,
    },
    LobberThrew {
        enemy: u32,
        x: i32,
        y: i32,
        target_x: i32,
        target_y: i32,
        lands_at_step: u32,
        /// How many it has left.
        shells: u32,
    },
    /// What it did is said by the event for that, such as `EnemyHitBuilding`, right after this one.
    LobberShellLanded {
        /// Who threw it. It may be gone by now.
        enemy: u32,
        /// Where it landed.
        x: i32,
        y: i32,
        /// Whether it hit anything.
        hit: bool,
    },
    /// It has no shells left and walks back the way it came.
    LobberTurned { enemy: u32, x: i32, y: i32 },
    /// It walked off the map. It leaves no wreck. Not said of one out of view.
    LobberLeft { enemy: u32, x: i32, y: i32 },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct LobbersView {
    pub stops_within: i32,
    pub throws_every_seconds: u32,
    pub flight_seconds: u32,
    pub damage: u32,
    pub pad_damage: u32,
    pub hits_within: i32,
    /// Those the player sees now. Where they are is in `waves`.
    pub all: Vec<LobberView>,
    /// Those in the air, the next to land first.
    pub shells: Vec<LobberShellView>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct LobberView {
    pub enemy: u32,
    /// How many shells it has left. With none it walks away.
    pub shells: u32,
    /// Whether it stands still to throw.
    pub stands: bool,
    /// When it throws next. `None` while it walks, and in a warning or a fall, when it waits.
    pub throws_at_step: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct LobberShellView {
    pub enemy: u32,
    /// Where it will land.
    pub x: i32,
    pub y: i32,
    pub lands_at_step: u32,
}
