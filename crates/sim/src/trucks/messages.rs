//! What goes in and out about trucks. `FORMATS.md` explains it.

use serde::{Deserialize, Serialize};

use crate::Cover;
use crate::rules::is_zero;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum TruckOrder {
    /// A new one stands on the pad.
    BuildTruck {},
    /// The crew walks there and is then its driver.
    TakeTruck {
        crew: u32,
        truck: u32,
    },
    /// The driver gets out where it is.
    LeaveTruck {
        crew: u32,
    },
    RepairTruck {
        crew: u32,
        truck: u32,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum TruckEvent {
    TruckBuilt {
        truck: u32,
        x: i32,
        y: i32,
        metal: u32,
        #[serde(default, skip_serializing_if = "is_zero")]
        rare_metal: u32,
    },
    /// With `back_to_pile`, the crew goes back to work there at once.
    TruckTaken {
        truck: u32,
        crew: u32,
        x: i32,
        y: i32,
        back_to_pile: Option<u32>,
    },
    /// The crew got out, or is down, or the truck is broken.
    TruckLeft {
        truck: u32,
        crew: u32,
        x: i32,
        y: i32,
    },
    /// It is broken if `health` is 0.
    TruckDamaged {
        truck: u32,
        zone: u32,
        x: i32,
        y: i32,
        size: u32,
        damage: u32,
        health: u32,
        cover: Cover,
        shield: Option<u32>,
    },
    TruckSaved {
        truck: u32,
        shield: u32,
        zone: u32,
        x: i32,
        y: i32,
        size: u32,
    },
    TruckRepaired {
        truck: u32,
        crew: u32,
        x: i32,
        y: i32,
        health: u32,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct TrucksView {
    /// The price of the next one.
    pub truck_metal_cost: u32,
    /// Left out where trucks cost none.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub truck_rare_metal_cost: u32,
    pub road_speed_percent: u32,
    pub open_speed_percent: u32,
    pub damage_per_size: u32,
    /// Whether one that is not full goes on to other piles by itself. Left out if not.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub fill_up: bool,
    pub placed: Vec<TruckView>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct TruckView {
    pub id: u32,
    pub x: i32,
    pub y: i32,
    pub health: u32,
    pub max_health: u32,
    /// The crew that drives it.
    pub driver: Option<u32>,
}
