//! The numbers in `game/data/salvage.json`.

use serde::{Deserialize, Serialize};

use crate::rules::{MOST, in_range};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SalvageRules {
    /// Piles of ordinary metal on the ground at the start.
    pub old_piles: u32,
    pub old_pile_metal: u32,
    pub metal_per_size: u32,
    /// The most rare metal slag can still hold, for its size, in each step of cooling. After
    /// the last step it holds none.
    pub rare_metal_per_size: Vec<u32>,
    pub cooling_step_seconds: u32,
}

impl SalvageRules {
    pub(crate) fn check(&self) -> Result<(), String> {
        in_range("old_piles", self.old_piles, 0, 1000)?;
        in_range("old_pile_metal", self.old_pile_metal, 1, MOST)?;
        in_range("metal_per_size", self.metal_per_size, 1, 1000)?;
        let rare_metal = &self.rare_metal_per_size;
        in_range("the number of cooling steps", rare_metal.len(), 1, 10)?;
        for &most in rare_metal {
            in_range("rare_metal_per_size", most, 1, 1000)?;
        }
        if !rare_metal.is_sorted_by(|earlier, later| earlier > later) {
            return Err("rare_metal_per_size must fall with every cooling step".into());
        }
        in_range("cooling_step_seconds", self.cooling_step_seconds, 1, 3600)
    }
}
