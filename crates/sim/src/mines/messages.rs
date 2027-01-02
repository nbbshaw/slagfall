//! What goes in and out about mines. `FORMATS.md` explains it.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum MineOrder {
    /// The mine goes to the nearest place on the way of an announced wave.
    LayMine {
        crew: u32,
        x: i32,
        y: i32,
    },
    DigUpMine {
        crew: u32,
        mine: u32,
    },
}

/// `x` and `y` are the mine.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum MineEvent {
    MineLaid {
        mine: u32,
        crew: u32,
        x: i32,
        y: i32,
        /// What it took.
        metal: u32,
        count: u32,
        /// How many lie ready now, with this one.
        ready: u32,
    },
    MineDugUp {
        mine: u32,
        crew: u32,
        x: i32,
        y: i32,
        /// What came back. Goods for which the pad has no room are lost.
        metal: u32,
        count: u32,
    },
    /// It is gone. Either an enemy came to it or slag landed near it, and the other is `None`.
    MineSetOff {
        mine: u32,
        enemy: Option<u32>,
        zone: Option<u32>,
        x: i32,
        y: i32,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct MinesView {
    /// Those that lie ready, oldest first.
    pub laid: Vec<MineView>,
    pub most: u32,
    pub metal: u32,
    pub goods: String,
    pub goods_each: u32,
    pub bury_seconds: u32,
    pub damage: u32,
    pub hurts_most: u32,
    pub blast_radius: i32,
    pub slag_reach: i32,
    pub path_reach: i32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct MineView {
    pub id: u32,
    pub x: i32,
    pub y: i32,
}
