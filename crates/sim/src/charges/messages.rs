//! What goes in and out about charges. `FORMATS.md` explains it.

use serde::{Deserialize, Serialize};

use crate::MissedView;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ChargeOrder {
    FetchCharge {
        crew: u32,
        /// `None` is the landing pad. It must be given, so that a forgotten field is noticed.
        #[serde(deserialize_with = "Option::deserialize")]
        building: Option<u32>,
    },
}

/// `x` and `y` are the crew.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ChargeEvent {
    ChargeTaken {
        crew: u32,
        /// `None` is the landing pad.
        building: Option<u32>,
        x: i32,
        y: i32,
    },
    ChargeUsed {
        crew: u32,
        pile: u32,
        x: i32,
        y: i32,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ChargesView {
    pub goods: String,
    pub goods_each: u32,
    pub gather_times: u32,
    pub least_rare_metal: u32,
    /// What guns will take from the landing pad for the next wave, also if it holds less.
    pub guns_need: u32,
    /// The places from which mortars would miss these goods. `None` while mortars are off.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mortars_need: Option<Vec<MissedView>>,
    /// How much of the goods can still be made from the deposits that have a drill. `None` if none
    /// has one.
    pub in_ground: Option<u32>,
    /// The crews that have a charge with them.
    pub crews: Vec<u32>,
}
