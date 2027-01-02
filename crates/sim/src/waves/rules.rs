//! The numbers in `game/data/waves.json`.

use serde::{Deserialize, Serialize};

use super::WaveTiming;
use crate::MAP_SIZE;
use crate::rules::{MOST, MOST_FROM_DANGER, in_range, is_zero, more_by};

/// More at once than this has never been timed on a phone.
const MOST_ENEMIES: u32 = 40;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WaveRules {
    /// The fall of the first wave. Never the very first, which nothing could announce.
    pub first_fall: u32,
    /// How many falls after one with a wave have none, apart from the last stand. At least one, so
    /// that there is a quiet calm to build in.
    pub falls_between: u32,
    /// Of this many waves, the last marches through the fall, and the others come in the calm
    /// before it. With 1 they all march through a fall, and with 0 none does.
    pub through_a_fall_every: u32,
    pub first_count: u32,
    /// Each wave has this many more than the one before. With other kinds in
    /// `enemies.json`, this is what a wave is worth in marchers, and so is `first_count`.
    pub extra_count: u32,
    /// The last stand always comes with a wave, which has this many more on top.
    pub last_stand_extra: u32,
    pub most_enemies: u32,
    /// Counted from the start of the calm, for a wave that comes in it.
    pub sets_off_after_seconds: u32,
    /// Between one enemy and the next.
    pub gap_seconds: u32,
    /// When the enemy that leads a wave through a fall gets to the pad, if the way is not too long
    /// for that. 0 is the start of the fall and 100 its end. A faster kind can get there before it.
    pub reaches_pad_at_fall_percent: u32,
    /// The least that is left of a calm once its wave is beaten.
    pub rest_seconds: u32,
    /// How long calm, or the end of the run, waits for a wave to be beaten.
    pub longest_wait_seconds: u32,
    /// What an enemy loses to a crew that fights it.
    pub crew_hits_for_per_second: u32,
    /// Whether crews at the pad with nothing to do go to fight enemies there, in calm and salvage.
    pub idle_crews_defend: bool,
    /// Those with less health than this wait for the player instead.
    pub defends_from_health: u32,
    pub marcher: EnemyRules,
    /// How much more every wave is worth, from the danger that the player chose. A run sets it,
    /// never a file.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub danger_percent: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnemyRules {
    pub health: u32,
    pub speed_per_second: u32,
    /// How far away it can hit a crew, and a crew can hit it.
    pub reach: i32,
    pub pad_damage_per_second: u32,
    pub crew_damage_per_second: u32,
    /// What a wall that holds it up loses.
    pub wall_damage_per_second: u32,
    /// What a building in reach loses while no crew is.
    pub building_damage_per_second: u32,
    /// What slag of size 1 takes off it, anywhere in the blast.
    pub damage_per_size: u32,
}

impl WaveRules {
    pub(crate) fn check(&self) -> Result<(), String> {
        in_range("first_fall", self.first_fall, 2, 100)?;
        in_range("falls_between", self.falls_between, 1, 100)?;
        in_range("through_a_fall_every", self.through_a_fall_every, 0, 100)?;
        in_range("most_enemies", self.most_enemies, 1, MOST_ENEMIES)?;
        in_range("first_count", self.first_count, 1, self.most_enemies)?;
        in_range("extra_count", self.extra_count, 0, MOST_ENEMIES)?;
        in_range("last_stand_extra", self.last_stand_extra, 0, MOST_ENEMIES)?;
        let after = self.sets_off_after_seconds;
        in_range("sets_off_after_seconds", after, 1, 3600)?;
        in_range("gap_seconds", self.gap_seconds, 1, 60)?;
        let percent = self.reaches_pad_at_fall_percent;
        in_range("reaches_pad_at_fall_percent", percent, 0, 100)?;
        in_range("rest_seconds", self.rest_seconds, 0, 3600)?;
        in_range("longest_wait_seconds", self.longest_wait_seconds, 0, 3600)?;
        let hits_for = self.crew_hits_for_per_second;
        in_range("crew_hits_for_per_second", hits_for, 0, MOST)?;
        in_range("defends_from_health", self.defends_from_health, 1, MOST)?;
        in_range("danger_percent", self.danger_percent, 0, MOST_FROM_DANGER)?;
        self.marcher
            .check()
            .map_err(|why| format!("marcher: {why}"))
    }

    /// Which wave comes with this fall, counted from 0. The last fall has one of its own.
    fn number(&self, fall: u32) -> Option<u32> {
        let since = fall.checked_sub(self.first_fall)?;
        let every = self.falls_between + 1;
        since.is_multiple_of(every).then_some(since / every)
    }

    /// How many ordinary waves come with falls before this one.
    pub(super) fn waves_before(&self, fall: u32) -> u32 {
        let since = fall.saturating_sub(self.first_fall);
        since.div_ceil(self.falls_between + 1)
    }

    /// The size of the wave of a last stand with this fall. It always marches through the fall.
    pub(super) fn last_stand(&self, fall: u32) -> u32 {
        self.stronger(self.plain_count(self.waves_before(fall)) + self.last_stand_extra)
    }

    /// When the wave of an ordinary fall comes and how large it is, from the rules alone.
    pub(super) fn wave(&self, fall: u32) -> Option<(WaveTiming, u32)> {
        let number = self.number(fall)?;
        Some((self.timing(number), self.count(number)))
    }

    pub(super) fn timing(&self, number: u32) -> WaveTiming {
        let every = self.through_a_fall_every;
        if every > 0 && (number + 1).is_multiple_of(every) {
            WaveTiming::ThroughTheFall
        } else {
            WaveTiming::InCalm
        }
    }

    /// Whether a wave marches through this fall, if the last stand comes with the last fall. Says
    /// nothing of a last stand that the player calls earlier.
    pub(crate) fn march_through(&self, fall: u32, last_fall: u32) -> bool {
        let through = |(timing, _)| timing == WaveTiming::ThroughTheFall;
        fall == last_fall || self.wave(fall).is_some_and(through)
    }

    pub(super) fn count(&self, number: u32) -> u32 {
        self.stronger(self.plain_count(number))
    }

    fn plain_count(&self, number: u32) -> u32 {
        (self.first_count + self.extra_count * number).min(self.most_enemies)
    }

    /// With what the danger of the run adds.
    fn stronger(&self, count: u32) -> u32 {
        more_by(self.danger_percent, count).min(self.most_enemies)
    }
}

impl EnemyRules {
    pub(super) fn check(&self) -> Result<(), String> {
        in_range("health", self.health, 1, MOST)?;
        in_range("speed_per_second", self.speed_per_second, 10, MOST)?;
        in_range("reach", self.reach, 0, MAP_SIZE)?;
        let pad = self.pad_damage_per_second;
        in_range("pad_damage_per_second", pad, 1, MOST)?;
        let crew = self.crew_damage_per_second;
        in_range("crew_damage_per_second", crew, 0, MOST)?;
        // With 0, a wall would hold up a wave for ever.
        let wall = self.wall_damage_per_second;
        in_range("wall_damage_per_second", wall, 1, MOST)?;
        let building = self.building_damage_per_second;
        in_range("building_damage_per_second", building, 0, MOST)?;
        in_range("damage_per_size", self.damage_per_size, 0, MOST)
    }
}
