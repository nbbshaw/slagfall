//! The numbers in `game/data/fetching.json`.

use serde::{Deserialize, Serialize};

use crate::rules::{MOST, in_range};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FetchingRules {
    /// The price in rare metal of treating a crew that was home before calm began. `crews.json`
    /// has the price for the others.
    pub fetched_treatment_cost: u32,
    /// How fast a crew walks while it carries another, against its usual speed.
    pub carry_speed_percent: u32,
}

impl FetchingRules {
    pub(crate) fn check(&self) -> Result<(), String> {
        in_range(
            "fetched_treatment_cost",
            self.fetched_treatment_cost,
            0,
            MOST,
        )?;
        in_range("carry_speed_percent", self.carry_speed_percent, 1, 100)
    }
}
