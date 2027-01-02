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
    pub(crate) fn check(&self, numbers: &EnemyRules, pad_radius: i32) -> Result<(), String> {
        // Further than it walks in a step, so that it can never get to the pad.
        let step = numbers.speed_per_second.div_ceil(STEPS_PER_SECOND) as i32;
        let least = pad_radius + step + 1;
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

    pub(super) fn flight_steps(&self) -> u32 {
        self.flight_seconds * STEPS_PER_SECOND
    }
}
