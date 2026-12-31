//! What goes in and out about death, goodbye and memorials. `FORMATS.md` explains it.

use serde::{Deserialize, Serialize};

use crate::Cover;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum LossOrder {
    PlaceMemorial { memorial: u32, x: i32, y: i32 },
    BuildMemorial { crew: u32, memorial: u32 },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum LossEvent {
    PersonDied {
        person: u32,
        crew: u32,
        given_name: u32,
        family_name: u32,
        zone: u32,
        x: i32,
        y: i32,
        size: u32,
        /// Why no shield saved them, and the one that should have.
        cover: Cover,
        shield: Option<u32>,
    },
    PersonJoined {
        person: u32,
        crew: u32,
        x: i32,
        y: i32,
    },
    CrewGrieves {
        crew: u32,
        /// The one they lost.
        person: u32,
        reason: GriefReason,
        x: i32,
        y: i32,
    },
    MemorialPlaced {
        memorial: u32,
        x: i32,
        y: i32,
        metal: u32,
    },
    MemorialBuilt {
        memorial: u32,
        crew: u32,
        x: i32,
        y: i32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum GriefReason {
    /// The crew heads for shelter by itself.
    Shelters,
    /// The player sends it out all the same.
    SentOut,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct MemorialView {
    pub id: u32,
    /// The fall it remembers.
    pub fall: u32,
    /// Everyone who died in that fall, the first to die first.
    pub people: Vec<NameView>,
    pub metal_cost: u32,
    /// The length of each side.
    pub tiles: i32,
    /// `None` until the player gives it one. Nobody has to.
    pub place: Option<PlaceView>,
    pub built_percent: u32,
    pub built: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct PlaceView {
    /// The middle.
    pub x: i32,
    pub y: i32,
    /// The first tile.
    pub tile_x: i32,
    pub tile_y: i32,
}

/// Numbers from 1 in the lists of words.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct NameView {
    pub given_name: u32,
    pub family_name: u32,
}
