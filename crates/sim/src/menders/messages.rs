//! What goes in and out about menders. `FORMATS.md` explains it.

use serde::{Deserialize, Serialize};

use crate::{Cover, SavedReason};

/// The one kind of thing that a mender looks after.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MenderJob {
    Belts,
    Guns,
    Walls,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum MenderOrder {
    BuyMender {
        job: MenderJob,
    },
    /// `None` calls it home, where it stays in the shelter.
    SetMenderJob {
        mender: u32,
        job: Option<MenderJob>,
    },
    /// For one that lies on the ground.
    RepairMender {
        crew: u32,
        mender: u32,
    },
}

/// What a mender mends, or is on its way to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    content = "id",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum Mends {
    Belt(u32),
    Building(u32),
    /// The side of a wall.
    Wall(u32),
}

/// `x` and `y` are the mender, unless something else is said.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum MenderEvent {
    MenderBought {
        metal: u32,
        job: MenderJob,
        x: i32,
        y: i32,
        ready_at_step: u32,
    },
    MenderReady {
        mender: u32,
        job: MenderJob,
        x: i32,
        y: i32,
    },
    MenderJobSet {
        mender: u32,
        job: Option<MenderJob>,
        x: i32,
        y: i32,
    },
    /// By itself. `x` and `y` are where it goes.
    MenderSetsOff {
        mender: u32,
        mends: Mends,
        x: i32,
        y: i32,
    },
    /// By itself. `x` and `y` are the pad.
    MenderGoesHome {
        mender: u32,
        reason: MenderHomeReason,
        x: i32,
        y: i32,
    },
    /// One turn of work, or a whole cut in a belt.
    MenderMended {
        mender: u32,
        mends: Mends,
        x: i32,
        y: i32,
        /// What it took out of the store, or out of `pile`.
        metal: u32,
        /// The slag that a wall was mended with, or `None` for metal from the store.
        pile: Option<u32>,
        /// What the building or the wall has now. `None` for a belt.
        health: Option<u32>,
    },
    /// Mending would leave less than the floor in the store. It waits where it is. Said once, until it mends again.
    MenderLacksMetal { mender: u32, x: i32, y: i32 },
    /// By slag. With no health left it falls, and lies there until a crew repairs it.
    MenderHurt {
        mender: u32,
        zone: u32,
        x: i32,
        y: i32,
        size: u32,
        damage: u32,
        health: u32,
        cover: Cover,
        shield: Option<u32>,
    },
    MenderSaved {
        mender: u32,
        reason: SavedReason,
        shield: Option<u32>,
        zone: u32,
        x: i32,
        y: i32,
        size: u32,
    },
    /// Once a second while a crew repairs it. With all its health it flies again.
    MenderRepaired {
        mender: u32,
        crew: u32,
        x: i32,
        y: i32,
        health: u32,
    },
}

/// Why a mender flies home.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MenderHomeReason {
    /// The player gave it no job.
    NoJob,
    /// Slag is coming. It goes out again once the fall is over.
    Slag,
    /// Nothing of its kind is damaged, apart from what somebody else mends already.
    NothingToMend,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct MendersView {
    pub metal_cost: u32,
    pub ready_seconds: u32,
    /// How many there can be, those on order included.
    pub most: u32,
    pub max_health: u32,
    pub damage_per_size: u32,
    pub metal_floor: u32,
    pub seconds_per_crew_second: u32,
    /// Only those that there is something to do for in this game.
    pub jobs: Vec<MenderJob>,
    /// The oldest first.
    pub on_order: Vec<OrderedMender>,
    pub all: Vec<MenderView>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OrderedMender {
    pub job: MenderJob,
    pub ready_at_step: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct MenderView {
    pub id: u32,
    pub x: i32,
    pub y: i32,
    pub health: u32,
    /// It flies there in a straight line.
    pub target_x: i32,
    pub target_y: i32,
    pub job: Option<MenderJob>,
    /// What it mends or is on its way to. `None` at home, on its way there and while it is down.
    pub mends: Option<Mends>,
    pub lacks_metal: bool,
    /// Slag does nothing to it in the shelter.
    pub sheltered: bool,
    pub down: bool,
}
