//! What goes in and out about buildings. `FORMATS.md` explains it.

use serde::{Deserialize, Serialize};

use super::rules::Price;
use crate::point::Point;
use crate::{
    Cover, GunKindView, GunView, MastKindView, MortarKindView, MortarView, RefusedReason,
    StoreKindView,
};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum BuildingOrder {
    /// `x` and `y` are where its middle should be. It goes on the nearest whole tiles.
    PlaceBuilding {
        kind: String,
        x: i32,
        y: i32,
    },
    RemoveBuilding {
        building: u32,
    },
    RepairBuilding {
        crew: u32,
        building: u32,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum BuildingEvent {
    BuildingPlaced {
        building: u32,
        kind: String,
        x: i32,
        y: i32,
        ready_at_step: u32,
    },
    BuildingReady {
        building: u32,
        x: i32,
        y: i32,
    },
    /// It is broken if `health` is 0.
    BuildingDamaged {
        building: u32,
        zone: u32,
        x: i32,
        y: i32,
        size: u32,
        damage: u32,
        health: u32,
        cover: Cover,
        shield: Option<u32>,
    },
    BuildingSaved {
        building: u32,
        shield: u32,
        zone: u32,
        x: i32,
        y: i32,
        size: u32,
    },
    BuildingRepaired {
        building: u32,
        crew: u32,
        x: i32,
        y: i32,
        health: u32,
    },
    BuildingRemoved {
        building: u32,
        x: i32,
        y: i32,
        /// What the player got back.
        metal: u32,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct BuildingsView {
    pub kinds: Vec<KindView>,
    pub placed: Vec<BuildingView>,
}

/// Something the player can build.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct KindView {
    pub kind: String,
    pub width: i32,
    pub depth: i32,
    /// What one more costs now.
    pub price: Price,
    /// The metal that every later one costs, while `price` is that of the first one in this run.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub usual_metal: Option<u32>,
    pub build_seconds: u32,
    pub max_health: u32,
    pub damage_per_size: u32,
    /// The goods it makes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub makes: Option<String>,
    /// Whether it must stand on a deposit of them.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub on_deposit: bool,
    /// How many shields one of them keeps working.
    #[serde(skip_serializing_if = "is_none")]
    pub powers: u32,
    /// Only for a gun.
    #[serde(flatten)]
    pub gun: Option<GunKindView>,
    /// Only for a mortar.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mortar: Option<MortarKindView>,
    /// Only for a storehouse.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub store: Option<StoreKindView>,
    /// Only for a mast.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mast: Option<MastKindView>,
}

fn is_none(number: &u32) -> bool {
    *number == 0
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct BuildingView {
    pub id: u32,
    pub kind: String,
    /// The middle.
    pub x: i32,
    pub y: i32,
    /// The tile nearest to the corner of the map where x and y are 0.
    pub tile_x: i32,
    pub tile_y: i32,
    pub width: i32,
    pub depth: i32,
    pub health: u32,
    pub max_health: u32,
    pub ready_at_step: u32,
    /// The metal that removing it would give back now, without that of its belts.
    pub refund: u32,
    /// Only for a gun.
    #[serde(flatten)]
    pub gun: Option<GunView>,
    /// Only for a mortar.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mortar: Option<MortarView>,
}

/// Where a building would go, for a preview under the player's finger.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct BuildingSpot {
    pub x: i32,
    pub y: i32,
    pub tile_x: i32,
    pub tile_y: i32,
    pub width: i32,
    pub depth: i32,
    /// Why an order to build here now would be refused, or `None` if it would not.
    pub refused: Option<RefusedReason>,
}

impl BuildingSpot {
    pub(crate) fn middle(&self) -> Point {
        Point {
            x: self.x,
            y: self.y,
        }
    }

    /// For something that is not a building.
    pub(crate) fn nowhere(why: RefusedReason) -> Self {
        Self {
            x: 0,
            y: 0,
            tile_x: 0,
            tile_y: 0,
            width: 0,
            depth: 0,
            refused: Some(why),
        }
    }
}
