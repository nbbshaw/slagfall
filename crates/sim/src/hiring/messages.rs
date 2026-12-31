//! What goes in and out about hired crews and what they eat. `FORMATS.md` explains it.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum HiringOrder {
    HireCrew,
    BuyRations { amount: u32 },
    KeepCrewsFed { on: bool },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum HiringEvent {
    CrewHired {
        crew: u32,
        name: String,
        x: i32,
        y: i32,
        metal: u32,
        rare_metal: u32,
    },
    RationsBought {
        amount: u32,
        metal: u32,
        /// What the outpost has now.
        rations: u32,
    },
    RationsDelivered {
        amount: u32,
        rations: u32,
    },
    CrewsKeptFed {
        on: bool,
    },
    RationsEaten {
        amount: u32,
        rations: u32,
    },
    /// It goes without from now on, or it eats again.
    CrewFoodChanged {
        crew: u32,
        food: Food,
        x: i32,
        y: i32,
    },
    /// The next calm cannot feed it, unless the player buys more.
    FoodRunsOut {
        crew: u32,
        x: i32,
        y: i32,
    },
}

/// How a hired crew is fed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Food {
    Fed,
    /// It works more slowly.
    Hungry,
    /// It stays in the shelter and takes no orders.
    Resting,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct HiringView {
    /// The price of the next crew.
    pub metal_cost: u32,
    pub rare_metal_cost: u32,
    pub rations: u32,
    pub ration_metal_cost: u32,
    /// Whether the outpost buys what is missing as each calm begins.
    pub keeps_fed: bool,
    /// What one more crew would eat each calm.
    pub rations_per_crew: u32,
    /// What all hired crews eat each calm.
    pub eaten_each_calm: u32,
    /// How many calms from the next one on the rations last without any more, and how many
    /// with one more crew.
    /// `None` if they last for good.
    pub calms_left: Option<u32>,
    pub calms_left_with_one_more: Option<u32>,
}
