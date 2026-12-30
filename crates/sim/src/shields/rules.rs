//! The numbers in `game/data/shields.json`.

use serde::{Deserialize, Serialize};

use crate::MAP_SIZE;
use crate::rules::{MOST, in_range};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShieldRules {
    pub health: u32,
    pub radius: i32,
    pub damage_per_size: u32,
    /// A trial, off if left out. What a shield loses when slag lands beside it, and the blast
    /// would have hurt the pad or a crew that it covers. Without this it stops that for free.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blast_damage_per_size: Option<u32>,
    /// A shield protects nothing for this long after it is built or moved.
    pub setup_seconds: u32,
    /// The price of the first shield built. Each one after that costs the rise more.
    pub metal_cost: u32,
    pub metal_cost_rise: u32,
    pub rare_metal_cost: u32,
    pub rare_metal_cost_rise: u32,
    pub start: Vec<ShieldStart>,
}

/// Where a shield stands at the start, ready, counted from the middle of the pad.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShieldStart {
    pub x: i32,
    pub y: i32,
}

impl ShieldRules {
    pub(crate) fn check(&self) -> Result<(), String> {
        in_range("shield health", self.health, 1, MOST)?;
        in_range("shield radius", self.radius, 0, MAP_SIZE)?;
        in_range("shield damage_per_size", self.damage_per_size, 0, MOST)?;
        let blast = self.blast_damage_per_size.unwrap_or(1);
        in_range("shield blast_damage_per_size", blast, 1, MOST)?;
        in_range("setup_seconds", self.setup_seconds, 1, 3600)?;
        // A shield that costs nothing would let one order after another fill the map.
        in_range("metal_cost", self.metal_cost, 1, MOST)?;
        in_range("metal_cost_rise", self.metal_cost_rise, 0, MOST)?;
        in_range("rare_metal_cost", self.rare_metal_cost, 0, MOST)?;
        in_range("rare_metal_cost_rise", self.rare_metal_cost_rise, 0, MOST)?;
        in_range("the number of shields", self.start.len(), 0, 100)?;
        for shield in &self.start {
            in_range("shield start x", shield.x, -MAP_SIZE, MAP_SIZE)?;
            in_range("shield start y", shield.y, -MAP_SIZE, MAP_SIZE)?;
        }
        Ok(())
    }
}
