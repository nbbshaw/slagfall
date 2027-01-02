//! The numbers in `game/data/fighters.json`.

use serde::{Deserialize, Serialize};

use crate::MAP_SIZE;
use crate::rules::{MOST, in_range};

/// Few enough that one glance counts them.
const MOST_FIGHTERS: u32 = 20;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FighterRules {
    /// How many stand at the outpost as a run starts, for free.
    pub at_start: u32,
    /// What the first and the second one cost.
    pub metal_cost: u32,
    /// How much more each one after the second costs.
    pub metal_cost_rise: u32,
    /// From paying for one until it is there.
    pub ready_seconds: u32,
    /// The most there can be at each level of the command center, those on order and the free
    /// ones included. The last one counts for every level after it, and while levels are off.
    pub most_by_level: Vec<u32>,
    pub health: u32,
    pub speed_per_second: u32,
    /// How far away it can hit an enemy.
    pub reach: i32,
    pub damage_per_second: u32,
    /// What slag of size 1 takes off it, anywhere in the blast.
    pub damage_per_size: u32,
    /// What it gets back while it stands at the outpost.
    pub mends_per_second: u32,
    /// Once it has less health than this, it drives home.
    pub goes_home_under: u32,
    /// The metal in the wreck of a fighter.
    pub wreck_metal: u32,
    /// The metal in the wreck of each machine of a wave.
    pub enemy_wreck_metal: u32,
    /// What an enemy loses to a crew, instead of the number in `waves.json`.
    pub crew_hits_for_per_second: u32,
}

impl FighterRules {
    /// `first_level` is the level a run starts at, or `None` while levels are off.
    pub(crate) fn check(&self, first_level: Option<u32>) -> Result<(), String> {
        in_range(
            "the length of most_by_level",
            self.most_by_level.len(),
            1,
            10,
        )?;
        for &most in &self.most_by_level {
            in_range("most_by_level", most, 1, MOST_FIGHTERS)?;
        }
        if !self.most_by_level.is_sorted() {
            return Err("most_by_level gets smaller with a level".to_owned());
        }
        in_range("at_start", self.at_start, 0, self.most(first_level))?;
        in_range("metal_cost", self.metal_cost, 1, MOST)?;
        in_range("metal_cost_rise", self.metal_cost_rise, 0, MOST)?;
        in_range("ready_seconds", self.ready_seconds, 1, 3600)?;
        in_range("health", self.health, 1, MOST)?;
        in_range("speed_per_second", self.speed_per_second, 10, MOST)?;
        in_range("reach", self.reach, 0, MAP_SIZE)?;
        in_range("damage_per_second", self.damage_per_second, 0, MOST)?;
        in_range("damage_per_size", self.damage_per_size, 0, MOST)?;
        // With 0, one that went home to mend would never come out again by itself.
        in_range("mends_per_second", self.mends_per_second, 1, MOST)?;
        in_range("goes_home_under", self.goes_home_under, 0, self.health)?;
        in_range("wreck_metal", self.wreck_metal, 0, MOST)?;
        in_range("enemy_wreck_metal", self.enemy_wreck_metal, 0, MOST)?;
        let hits_for = self.crew_hits_for_per_second;
        in_range("crew_hits_for_per_second", hits_for, 0, MOST)
    }

    /// The metal for one more, with this many there or on order. Free ones count, wrecks don't.
    pub(crate) fn price_with(&self, count: usize) -> u32 {
        let more = u32::try_from(count.saturating_sub(1)).unwrap_or(u32::MAX);
        (self.metal_cost_rise.saturating_mul(more)).saturating_add(self.metal_cost)
    }

    /// `level` is that of the command center, or `None` while levels are off.
    pub(super) fn most(&self, level: Option<u32>) -> u32 {
        let of_level = level.and_then(|level| self.most_by_level.get(level as usize - 1));
        let most = of_level.or(self.most_by_level.last());
        most.copied().unwrap_or(0)
    }
}
