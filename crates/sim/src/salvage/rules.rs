//! The numbers in `game/data/salvage.json`.

use serde::{Deserialize, Serialize};

use super::UncoveredRules;
use crate::rules::{MOST, if_on, in_range};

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
    /// How much ordinary metal a crew takes beside each rare metal, on top and not instead. With 0
    /// it takes none until the rare metal is gone.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub metal_beside_rare_percent: u32,
    /// How much of the ordinary metal of slag is left as scrap when a shield stops it. With 0
    /// nothing is left of it.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub scrap_percent: u32,
    /// `None` while slag uncovers no old metal.
    #[serde(
        default,
        deserialize_with = "if_on",
        skip_serializing_if = "Option::is_none"
    )]
    pub uncovered: Option<UncoveredRules>,
}

fn is_zero(number: &u32) -> bool {
    *number == 0
}

impl SalvageRules {
    /// How many piles a map starts with.
    pub(crate) fn first_piles(&self) -> u32 {
        let uncovered = self.uncovered.as_ref();
        uncovered.map_or(self.old_piles, |rules| rules.first_piles)
    }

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
        in_range("cooling_step_seconds", self.cooling_step_seconds, 1, 3600)?;
        let beside = self.metal_beside_rare_percent;
        in_range("metal_beside_rare_percent", beside, 0, 1000)?;
        in_range("scrap_percent", self.scrap_percent, 0, 100)?;
        let uncovered = self.uncovered.as_ref();
        uncovered.map_or(Ok(()), UncoveredRules::check)
    }
}
