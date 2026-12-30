//! The numbers that shape the game, read from a content file in `game/data/`.
//!
//! Distances are in position units. "Per size" numbers are multiplied by the size of the slag.

use std::fmt::Display;

use serde::{Deserialize, Serialize};

use crate::MAP_SIZE;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rules {
    pub phases: PhaseRules,
    pub falls: FallRules,
    pub pad: PadRules,
    pub shields: ShieldRules,
    pub crews: CrewRules,
    pub salvage: SalvageRules,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PhaseRules {
    pub calm_seconds: u32,
    pub warning_seconds: u32,
    pub fall_seconds: u32,
    pub salvage_seconds: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FallRules {
    /// The run is won after this many.
    pub count: u32,
    pub first_zones: u32,
    pub extra_zones: u32,
    /// The sizes of all the slag in the first fall, added up.
    pub first_slag: u32,
    pub extra_slag: u32,
    /// Slag comes in sizes from 1 to this.
    pub largest_size: u32,
    pub zone_radius: i32,
    /// This share of the zones is aimed at land within `near_pad_distance` of the pad.
    pub near_pad_percent: u32,
    pub near_pad_distance: i32,
    /// How often two pieces of slag turn out one size away from the forecast, one larger and
    /// one smaller.
    pub surprise_percent: u32,
    pub blast_radius_per_size: i32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PadRules {
    pub health: u32,
    pub radius: i32,
    pub damage_per_size: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShieldRules {
    pub health: u32,
    pub radius: i32,
    pub damage_per_size: u32,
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

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CrewRules {
    pub health: u32,
    pub speed_per_second: i32,
    pub damage_per_size: u32,
    pub heal_per_second: u32,
    /// The price in rare metal of having a crew that is down back. Only calm is quiet enough.
    pub treatment_cost: u32,
    pub gather_per_second: u32,
    pub repair_per_second: u32,
    pub repair_metal_per_second: u32,
    pub start: Vec<CrewStart>,
}

/// Where a crew starts, counted from the middle of the pad.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CrewStart {
    pub name: String,
    pub x: i32,
    pub y: i32,
}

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

/// Large enough for any sensible rule. With the tighter limits below, no sum can overflow:
/// even gathering everything from the heaviest falls gives about 1.1 billion metal.
const MOST: u32 = 10_000;

impl Rules {
    pub fn from_json(text: &str) -> Result<Self, String> {
        let rules: Self = serde_json::from_str(text).map_err(|error| error.to_string())?;
        rules.check()?;
        Ok(rules)
    }

    pub(crate) fn check(&self) -> Result<(), String> {
        let phases = &self.phases;
        in_range("calm_seconds", phases.calm_seconds, 1, 3600)?;
        in_range("warning_seconds", phases.warning_seconds, 1, 3600)?;
        in_range("fall_seconds", phases.fall_seconds, 1, 3600)?;
        in_range("salvage_seconds", phases.salvage_seconds, 1, 3600)?;

        let falls = &self.falls;
        in_range("count", falls.count, 1, 100)?;
        in_range("first_zones", falls.first_zones, 1, 100)?;
        in_range("extra_zones", falls.extra_zones, 0, 10)?;
        in_range("first_slag", falls.first_slag, 1, MOST)?;
        in_range("extra_slag", falls.extra_slag, 0, MOST)?;
        in_range("largest_size", falls.largest_size, 1, 10)?;
        for fall in 1..=falls.count {
            let zones = falls.zones_in(fall);
            in_range(
                &format!("the total slag in fall {fall}"),
                falls.slag_in(fall),
                zones,
                zones * falls.largest_size,
            )?;
        }
        in_range("zone_radius", falls.zone_radius, 1, MAP_SIZE / 4)?;
        in_range("near_pad_percent", falls.near_pad_percent, 0, 100)?;
        in_range("near_pad_distance", falls.near_pad_distance, 256, MAP_SIZE)?;
        in_range("surprise_percent", falls.surprise_percent, 0, 100)?;
        in_range(
            "blast_radius_per_size",
            falls.blast_radius_per_size,
            0,
            MAP_SIZE,
        )?;

        in_range("pad health", self.pad.health, 1, MOST)?;
        in_range("pad radius", self.pad.radius, 0, MAP_SIZE)?;
        in_range("pad damage_per_size", self.pad.damage_per_size, 0, MOST)?;

        let shields = &self.shields;
        in_range("shield health", shields.health, 1, MOST)?;
        in_range("shield radius", shields.radius, 0, MAP_SIZE)?;
        in_range("shield damage_per_size", shields.damage_per_size, 0, MOST)?;
        in_range("setup_seconds", shields.setup_seconds, 1, 3600)?;
        // A shield that costs nothing would let one order after another fill the map.
        in_range("metal_cost", shields.metal_cost, 1, MOST)?;
        in_range("metal_cost_rise", shields.metal_cost_rise, 0, MOST)?;
        in_range("rare_metal_cost", shields.rare_metal_cost, 0, MOST)?;
        in_range(
            "rare_metal_cost_rise",
            shields.rare_metal_cost_rise,
            0,
            MOST,
        )?;
        in_range("the number of shields", shields.start.len(), 0, 100)?;
        for shield in &shields.start {
            in_range("shield start x", shield.x, -MAP_SIZE, MAP_SIZE)?;
            in_range("shield start y", shield.y, -MAP_SIZE, MAP_SIZE)?;
        }

        let crews = &self.crews;
        in_range("crew health", crews.health, 1, MOST)?;
        in_range("speed_per_second", crews.speed_per_second, 1, MAP_SIZE)?;
        in_range("crew damage_per_size", crews.damage_per_size, 0, MOST)?;
        in_range("heal_per_second", crews.heal_per_second, 1, MOST)?;
        in_range("treatment_cost", crews.treatment_cost, 0, MOST)?;
        in_range("gather_per_second", crews.gather_per_second, 1, MOST)?;
        in_range("repair_per_second", crews.repair_per_second, 1, MOST)?;
        in_range(
            "repair_metal_per_second",
            crews.repair_metal_per_second,
            0,
            MOST,
        )?;
        in_range("the number of crews", crews.start.len(), 1, 100)?;
        for crew in &crews.start {
            in_range("crew start x", crew.x, -MAP_SIZE, MAP_SIZE)?;
            in_range("crew start y", crew.y, -MAP_SIZE, MAP_SIZE)?;
        }

        let salvage = &self.salvage;
        in_range("old_piles", salvage.old_piles, 0, 1000)?;
        in_range("old_pile_metal", salvage.old_pile_metal, 1, MOST)?;
        in_range("metal_per_size", salvage.metal_per_size, 1, 1000)?;
        let rare_metal = &salvage.rare_metal_per_size;
        in_range("the number of cooling steps", rare_metal.len(), 1, 10)?;
        for &most in rare_metal {
            in_range("rare_metal_per_size", most, 1, 1000)?;
        }
        if !rare_metal.is_sorted_by(|earlier, later| earlier > later) {
            return Err("rare_metal_per_size must fall with every cooling step".into());
        }
        in_range(
            "cooling_step_seconds",
            salvage.cooling_step_seconds,
            1,
            3600,
        )
    }
}

impl FallRules {
    pub(crate) fn zones_in(&self, fall: u32) -> u32 {
        self.first_zones + self.extra_zones * (fall - 1)
    }

    pub(crate) fn slag_in(&self, fall: u32) -> u32 {
        self.first_slag + self.extra_slag * (fall - 1)
    }
}

fn in_range<T: PartialOrd + Display>(name: &str, value: T, low: T, high: T) -> Result<(), String> {
    if value < low || value > high {
        return Err(format!(
            "{name} is {value}, but must be from {low} to {high}"
        ));
    }
    Ok(())
}
