//! What goes in and out about fetching a crew that is down. `FORMATS.md` explains it.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum FetchingOrder {
    /// `other` is down, and `crew` brings it home.
    FetchCrew { crew: u32, other: u32 },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum FetchingEvent {
    CrewLifted {
        crew: u32,
        other: u32,
        x: i32,
        y: i32,
    },
    /// The crew that carried got another order, or went down itself.
    CrewPutDown {
        crew: u32,
        other: u32,
        x: i32,
        y: i32,
    },
    CrewBroughtHome {
        crew: u32,
        other: u32,
        x: i32,
        y: i32,
        /// What treating `other` costs now.
        treatment_cost: u32,
    },
}
