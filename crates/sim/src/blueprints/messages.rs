//! What goes in and out about blueprints. `FORMATS.md` explains it.

use serde::{Deserialize, Serialize};

use crate::{BeltRoute, BuildingSpot, RefusedReason};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum BlueprintOrder {
    /// `x` and `y` are where the middle of the blueprint should be. It goes on the nearest whole
    /// tiles.
    PlaceBlueprint {
        x: i32,
        y: i32,
        blueprint: Blueprint,
    },
}

/// A group of buildings and the belts between them. All places are counted from its middle.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Blueprint {
    pub buildings: Vec<BlueprintBuilding>,
    #[serde(default)]
    pub belts: Vec<BlueprintBelt>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BlueprintBuilding {
    pub kind: String,
    pub x: i32,
    pub y: i32,
}

/// It finds its own way when it is laid.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BlueprintBelt {
    /// The place in the list of buildings, counted from 0.
    pub from: u32,
    /// The same, or `None` for the landing pad. It must be given, so that a forgotten field is
    /// noticed.
    #[serde(deserialize_with = "Option::deserialize")]
    pub to: Option<u32>,
}

/// Where the parts of a blueprint would go, for a preview under the player's finger.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct BlueprintSpot {
    /// In the order of the blueprint. Each has its own reason if it does not fit, but none is
    /// refused for its price.
    pub buildings: Vec<BuildingSpot>,
    /// A belt has no route while a building at one of its ends does not fit.
    pub belts: Vec<BeltRoute>,
    /// The price of all that fits.
    pub metal: u32,
    pub rare_metal: u32,
    /// Why an order to place it all now would be refused, or `None` if it would not.
    pub refused: Option<RefusedReason>,
}
