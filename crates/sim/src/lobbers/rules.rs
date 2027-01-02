//! The numbers in `game/data/lobbers.json`. Its health, speed and price are in `enemies.json`.

use serde::{Deserialize, Serialize};

use crate::rules::{MOST, in_range};
use crate::waves::EnemyRules;
use crate::{MAP_SIZE, STEPS_PER_SECOND};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LobberRules {
    /// It stops as soon as a working gun, or the middle of the pad, is this near in a straight
    /// line. Walls, guns and the pad can be hit from as far away.
    pub stops_within: i32,
    /// How many it throws before it walks away.
    pub shells: u32,
    /// Also how long it stands before the first one.
    pub throws_every_seconds: u32,
    pub flight_seconds: u32,
    /// What a shell takes off a fighter, a crew, a wall or a gun.
    pub damage: u32,
    pub pad_damage: u32,
    /// A shell misses what has moved further than this from the spot where it lands.
    pub hits_within: i32,
}

impl LobberRules {
    pub(crate) fn check(&self, numbers: &EnemyRules, ring: i32) -> Result<(), String> {
        // More than a step outside the walls and the pad, so that it always stops before them.
        let step = numbers.speed_per_second.div_ceil(STEPS_PER_SECOND) as i32;
        let least = ring + step + 1;
        in_range("stops_within", self.stops_within, least, MAP_SIZE)?;
        in_range("shells", self.shells, 1, 100)?;
        in_range("throws_every_seconds", self.throws_every_seconds, 1, 60)?;
        in_range("flight_seconds", self.flight_seconds, 1, 60)?;
        in_range("damage", self.damage, 1, MOST)?;
        in_range("pad_damage", self.pad_damage, 1, MOST)?;
        in_range("hits_within", self.hits_within, 0, MAP_SIZE)
    }

    pub(super) fn throw_steps(&self) -> u32 {
        self.throws_every_seconds * STEPS_PER_SECOND
    }

    /// When one that stops at this step throws first. Enemies do harm only on whole seconds.
    pub(super) fn first_throw_after(&self, step: u32) -> u32 {
        (step + self.throw_steps()).next_multiple_of(STEPS_PER_SECOND)
    }

    pub(super) fn flight_steps(&self) -> u32 {
        self.flight_seconds * STEPS_PER_SECOND
    }
}
