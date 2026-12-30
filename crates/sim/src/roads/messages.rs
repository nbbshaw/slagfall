//! What goes in and out about roads. `FORMATS.md` explains it.

use serde::{Deserialize, Serialize};

use crate::RefusedReason;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum RoadOrder {
    LayRoad {
        x: i32,
        y: i32,
        to_x: i32,
        to_y: i32,
        /// Where the player pulled the middle to. Both or neither.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bend_x: Option<i32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bend_y: Option<i32>,
    },
    /// `x` and `y` are anywhere on a tile where the road is cut.
    RepairRoad { crew: u32, x: i32, y: i32 },
}

/// Tiles are given as in the lists of the land: `y * 64 + x`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum RoadEvent {
    RoadLaid {
        x: i32,
        y: i32,
        to_x: i32,
        to_y: i32,
        /// The new ones, from one end to the other.
        tiles: Vec<usize>,
        metal: u32,
    },
    RoadCut {
        zone: u32,
        /// Where the slag landed.
        x: i32,
        y: i32,
        size: u32,
        tiles: Vec<usize>,
    },
    RoadRepaired {
        crew: u32,
        x: i32,
        y: i32,
        tile: usize,
        metal: u32,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct RoadsView {
    pub metal_per_tile: u32,
    pub repair_metal_per_tile: u32,
    pub speed_percent: u32,
    /// In order, like the next list.
    pub open: Vec<usize>,
    pub cut: Vec<usize>,
}

/// Where a road would go, for a preview under the player's finger.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct RoadPlan {
    /// The new tiles, from one end to the other.
    pub tiles: Vec<usize>,
    pub metal: u32,
    /// Why an order to lay this road now would be refused, or `None` if it would not.
    pub refused: Option<RefusedReason>,
}
