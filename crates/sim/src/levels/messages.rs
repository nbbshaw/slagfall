//! What goes in and out about the levels of the command center. `FORMATS.md` explains it.

use serde::{Deserialize, Serialize};

use crate::{GoodsPrice, Pay};

/// What the crew of a level is good at. The crews of the start are good at everything.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Specialist {
    Gatherer,
    Builder,
}

impl Specialist {
    pub const ALL: [Self; 2] = [Self::Gatherer, Self::Builder];
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum LevelOrder {
    BuyLevel {
        specialist: Specialist,
        /// Goods take the place of some of the metal, if the rules allow it.
        #[serde(default, skip_serializing_if = "Pay::is_metal")]
        pay: Pay,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum LevelEvent {
    LevelBought {
        /// The level from now on.
        level: u32,
        /// The crew that came with it.
        crew: u32,
        name: String,
        specialist: Specialist,
        x: i32,
        y: i32,
        metal: u32,
        rare_metal: u32,
        /// What took the place of some of the metal.
        #[serde(skip_serializing_if = "Option::is_none")]
        goods: Option<GoodsPrice>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct LevelsView {
    pub level: u32,
    pub top_level: u32,
    /// The price of the next level. `None` at the top.
    pub next: Option<LevelPriceView>,
    /// What the player can pick.
    pub specialists: Vec<SpecialistView>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct LevelPriceView {
    pub metal_cost: u32,
    pub rare_metal_cost: u32,
    /// The other way to pay, for as much rare metal. Left out while there is none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub with_goods: Option<LevelGoodsView>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct LevelGoodsView {
    pub metal_cost: u32,
    pub goods: String,
    pub goods_cost: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct SpecialistView {
    pub specialist: Specialist,
    /// How fast it gathers, against a crew of the start.
    pub gather_percent: u32,
    /// The same for building and repairs.
    pub build_percent: u32,
}
