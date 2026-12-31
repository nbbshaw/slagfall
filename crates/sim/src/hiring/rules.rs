//! The numbers in `game/data/hiring.json`.

use serde::{Deserialize, Serialize};

use crate::rules::{MOST, in_range};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HiringRules {
    /// The price of the first crew that is hired.
    pub metal_cost: u32,
    /// Each crew after that costs this much more than the one before.
    pub metal_cost_rise: u32,
    /// The same in rare metal, once metal has to be carried home. That makes a crew bring in less.
    pub rare_metal_cost: u32,
    pub rare_metal_cost_rise: u32,
    /// The same while metal counts as soon as it is gathered. Never lower, so that the price does
    /// not rise when carrying starts.
    pub rare_metal_cost_before_carrying: u32,
    pub rare_metal_cost_rise_before_carrying: u32,
    pub rations_at_start: u32,
    /// These arrive as each calm begins, before anyone eats.
    pub rations_each_calm: u32,
    /// What each hired crew eats as a calm begins. The crews of the start eat nothing.
    pub rations_per_crew: u32,
    /// The price of one ration.
    pub ration_metal_cost: u32,
    /// How fast a hungry crew works, against its usual speed. It walks as fast as ever.
    pub hungry_work_percent: u32,
    /// How many calms in a row a crew can go without food and still work. After that it rests.
    pub hungry_calms: u32,
    /// What hired crews are called, in order. The game never runs out: see `Sim::crew_name`.
    pub names: Vec<String>,
}

impl HiringRules {
    pub(crate) fn check(&self) -> Result<(), String> {
        // A free crew would let one order after another fill the map.
        in_range("metal_cost", self.metal_cost, 1, MOST)?;
        in_range("metal_cost_rise", self.metal_cost_rise, 0, MOST)?;
        in_range("rare_metal_cost", self.rare_metal_cost, 0, MOST)?;
        in_range("rare_metal_cost_rise", self.rare_metal_cost_rise, 0, MOST)?;
        in_range(
            "rare_metal_cost_before_carrying",
            self.rare_metal_cost_before_carrying,
            self.rare_metal_cost,
            MOST,
        )?;
        in_range(
            "rare_metal_cost_rise_before_carrying",
            self.rare_metal_cost_rise_before_carrying,
            self.rare_metal_cost_rise,
            MOST,
        )?;
        in_range("rations_at_start", self.rations_at_start, 0, MOST)?;
        in_range("rations_each_calm", self.rations_each_calm, 0, MOST)?;
        in_range("rations_per_crew", self.rations_per_crew, 0, MOST)?;
        in_range("ration_metal_cost", self.ration_metal_cost, 1, MOST)?;
        in_range("hungry_work_percent", self.hungry_work_percent, 1, 100)?;
        in_range("hungry_calms", self.hungry_calms, 0, MOST)?;
        in_range("the number of names", self.names.len(), 0, 1000)
    }
}
