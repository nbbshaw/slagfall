//! The numbers in `game/data/hive.json`.

use serde::{Deserialize, Serialize};

use crate::MAP_SIZE;
use crate::opponents::hive::LearningRules;
use crate::rules::{MOST, in_range};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HiveRules {
    /// A nest where the land has a depot, a guard post or a repair bay.
    pub small_nest: NestRules,
    /// The nest where the land has a factory.
    pub first_nest: NestRules,
    /// Every nest that nothing hurt since the last calm gets this much back as calm begins.
    pub heal_each_calm: u32,
    /// What a crew does to a nest or to pods each second, before any answer weakens it.
    pub breaking_per_second: u32,
    /// What a gun does to a nest in its reach, in percent of what it does to an enemy.
    pub gun_percent: u32,
    /// What working there costs the crew each second.
    pub crew_damage_per_second: u32,
    /// The crew stops by itself when it has this much left. The player can send it back.
    pub crew_stops_at: u32,
    pub pod_health: u32,
    /// Slag that comes down this near to a nest hits it.
    pub hit_radius: i32,
    pub slag_damage_per_size: u32,
    /// A beacon as near to a nest as `beacon_within` calls slag from `beacon_reach`, because the nest
    /// pulls too. What it called then hits that nest, though it comes down on the beacon.
    pub beacon_within: i32,
    pub beacon_reach: i32,
    /// How long into the salvage the nests eat.
    pub eats_after_seconds: u32,
    /// How much of a fall all nests eat together. A piece of size 1 always fits.
    pub eats_percent: u32,
    pub watcher: WatcherRules,
    pub learning: LearningRules,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NestRules {
    pub health: u32,
    /// What a crew brings back from breaking it. Slag that breaks it gives nothing.
    pub metal: u32,
    pub rare_metal: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WatcherRules {
    /// How far from the pad it sits, in position units.
    pub nearest: i32,
    pub furthest: i32,
    /// It flies faster if it would not be home in time.
    pub speed_per_second: u32,
    /// It takes off so that it is home this long before the fall, but not before the warning.
    pub home_before_fall_seconds: u32,
    /// A crew this near stops it as it flies home. With 0, nobody can stop it.
    pub stopped_within: i32,
}

impl WatcherRules {
    /// How near a crew has to come to stop it, or `None` if nobody can.
    pub(super) fn stopped_within(&self) -> Option<i32> {
        (self.stopped_within > 0).then_some(self.stopped_within)
    }
}

impl HiveRules {
    pub(crate) fn check(&self) -> Result<(), String> {
        for (name, nest) in [
            ("small_nest", &self.small_nest),
            ("first_nest", &self.first_nest),
        ] {
            nest.check().map_err(|why| format!("{name}: {why}"))?;
        }
        in_range("heal_each_calm", self.heal_each_calm, 0, MOST)?;
        in_range("breaking_per_second", self.breaking_per_second, 1, MOST)?;
        in_range("gun_percent", self.gun_percent, 0, 100)?;
        in_range(
            "crew_damage_per_second",
            self.crew_damage_per_second,
            0,
            MOST,
        )?;
        in_range("crew_stops_at", self.crew_stops_at, 0, MOST)?;
        in_range("pod_health", self.pod_health, 1, MOST)?;
        in_range("hit_radius", self.hit_radius, 0, 2 * MAP_SIZE)?;
        in_range("slag_damage_per_size", self.slag_damage_per_size, 0, MOST)?;
        in_range("beacon_within", self.beacon_within, 0, 2 * MAP_SIZE)?;
        in_range("beacon_reach", self.beacon_reach, 1, 2 * MAP_SIZE)?;
        in_range("eats_after_seconds", self.eats_after_seconds, 1, 3600)?;
        in_range("eats_percent", self.eats_percent, 0, 100)?;
        let watcher = &self.watcher;
        let watcher = watcher.check().map_err(|why| format!("watcher: {why}"));
        watcher?;
        let learning = &self.learning;
        learning.check().map_err(|why| format!("learning: {why}"))
    }
}

impl NestRules {
    fn check(&self) -> Result<(), String> {
        in_range("health", self.health, 1, MOST)?;
        in_range("metal", self.metal, 0, MOST)?;
        in_range("rare_metal", self.rare_metal, 0, MOST)
    }
}

impl WatcherRules {
    fn check(&self) -> Result<(), String> {
        in_range("nearest", self.nearest, 0, MAP_SIZE)?;
        in_range("furthest", self.furthest, self.nearest, 2 * MAP_SIZE)?;
        in_range("speed_per_second", self.speed_per_second, 1, MOST)?;
        let ahead = self.home_before_fall_seconds;
        in_range("home_before_fall_seconds", ahead, 0, 3600)?;
        in_range("stopped_within", self.stopped_within, 0, MAP_SIZE)
    }
}
