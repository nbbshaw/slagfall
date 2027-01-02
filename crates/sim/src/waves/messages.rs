//! What waves say to the game.

use serde::{Deserialize, Serialize};

use super::roofs::RoofRules;
use crate::Corner;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EnemyKind {
    /// An old machine that walks to the pad.
    #[default]
    Marcher,
    Climber,
    Roofback,
    Lobber,
}

impl EnemyKind {
    pub(super) fn is_marcher(&self) -> bool {
        *self == Self::Marcher
    }
}

/// What an enemy can stop for or hit on its way.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EnemyTarget {
    Wall,
    Fighter,
    Crew,
    Building,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct EnemyCount {
    pub kind: EnemyKind,
    pub count: u32,
}

/// When a wave comes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum WaveTiming {
    /// In the calm before the fall, which then lasts until the wave is beaten.
    InCalm,
    /// It is on its way as slag comes down.
    ThroughTheFall,
}

/// `x` and `y` are the enemy, unless something else is said.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum WaveEvent {
    /// This fall comes with this wave. It takes the place of what was said of the same fall
    /// before. `x` and `y` are where the wave will come from.
    WaveForecast {
        fall: u32,
        last_stand: bool,
        timing: WaveTiming,
        kind: EnemyKind,
        count: u32,
        /// How many of each kind. Left out if they are all marchers.
        #[serde(skip_serializing_if = "Vec::is_empty")]
        kinds: Vec<EnemyCount>,
        x: i32,
        y: i32,
    },
    /// The factory ended before the player found it, so fewer enemies come from now on. Never says
    /// where it was.
    WavesWeakened,
    /// The first enemy appears on the step `sets_off_at_step`.
    WaveStarted {
        fall: u32,
        timing: WaveTiming,
        kind: EnemyKind,
        count: u32,
        /// How many of each kind. Left out if they are all marchers.
        #[serde(skip_serializing_if = "Vec::is_empty")]
        kinds: Vec<EnemyCount>,
        x: i32,
        y: i32,
        sets_off_at_step: u32,
    },
    /// The player sees it for the first time.
    EnemyAppeared {
        enemy: u32,
        kind: EnemyKind,
        x: i32,
        y: i32,
    },
    /// It is close enough to hit the pad, and goes no further.
    EnemyReachedPad { enemy: u32, x: i32, y: i32 },
    /// Comes right after `EnemyReachedPad` for one with a roof. From now on it covers nobody, and
    /// guns hit it like any other.
    RoofDropped { enemy: u32, x: i32, y: i32 },
    /// It gets onto the wall on this side, which it does no harm, and climbs over it.
    EnemyClimbs {
        enemy: u32,
        side: u32,
        x: i32,
        y: i32,
    },
    /// A crew with nothing to do goes to fight this enemy at the pad without an order. `x` and `y`
    /// are where it goes.
    CrewDefends {
        crew: u32,
        enemy: u32,
        x: i32,
        y: i32,
    },
    /// Once a second for each enemy at the pad. For a shell of a lobber, `x` and `y` are where it
    /// lands.
    EnemyHitPad {
        enemy: u32,
        x: i32,
        y: i32,
        damage: u32,
        /// What the pad has left.
        health: u32,
    },
    /// Once a second for each enemy on its way with a crew in reach, and for a shell that hits one.
    EnemyHitCrew {
        enemy: u32,
        crew: u32,
        /// Where the crew is.
        x: i32,
        y: i32,
        damage: u32,
        /// What the crew has left.
        health: u32,
    },
    /// Once a second for each enemy on its way with a building in reach, but no crew, and for a
    /// shell that hits one. The building is broken if `health` is 0.
    EnemyHitBuilding {
        enemy: u32,
        building: u32,
        /// The middle of the building.
        x: i32,
        y: i32,
        damage: u32,
        health: u32,
    },
    /// By a crew, by slag, by a gun, by a fighter or by a mine. Not said of an enemy out of view.
    EnemyHurt {
        enemy: u32,
        crew: Option<u32>,
        zone: Option<u32>,
        building: Option<u32>,
        /// Left out if it was no fighter.
        #[serde(skip_serializing_if = "Option::is_none")]
        fighter: Option<u32>,
        /// Left out unless a mine did it.
        #[serde(skip_serializing_if = "Option::is_none")]
        mine: Option<u32>,
        x: i32,
        y: i32,
        damage: u32,
        health: u32,
    },
    /// A shot of this gun hit the roof of an enemy and did little. Comes before the `EnemyHurt`.
    ShotBounced {
        enemy: u32,
        building: u32,
        x: i32,
        y: i32,
    },
    /// Comes after the `EnemyHurt` that left it with no health.
    EnemyWrecked {
        enemy: u32,
        kind: EnemyKind,
        crew: Option<u32>,
        zone: Option<u32>,
        building: Option<u32>,
        /// Left out if it was no fighter.
        #[serde(skip_serializing_if = "Option::is_none")]
        fighter: Option<u32>,
        /// Left out unless a mine did it.
        #[serde(skip_serializing_if = "Option::is_none")]
        mine: Option<u32>,
        x: i32,
        y: i32,
    },
    /// What was left of a wave goes, because the next one starts or the run is over. Or the last
    /// of a wave is gone, and some walked off the map.
    WaveLeft {
        fall: u32,
        /// How many go, with those that had not appeared yet and those that walked off before.
        left: u32,
    },
    /// The last of a wave is gone, and none is still to come.
    WaveBeaten {
        fall: u32,
        count: u32,
        wrecked_by_slag: u32,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct WavesView {
    /// The next one, from a whole fall ahead until it starts.
    pub coming: Option<WaveView>,
    /// What the coming fall brings instead if the player calls the last stand now. `None` while
    /// they can't.
    pub if_called: Option<WaveView>,
    /// From its start until it is beaten.
    pub here: Option<WaveView>,
    /// This phase goes on until the wave that is here is beaten, or until this step at the latest.
    pub phase_waits_until_step: Option<u32>,
    /// Those the player sees now.
    pub enemies: Vec<EnemyView>,
    pub reach: i32,
    pub pad_damage_per_second: u32,
    pub crew_damage_per_second: u32,
    pub wall_damage_per_second: u32,
    pub building_damage_per_second: u32,
    pub damage_per_size: u32,
    pub crew_hits_for_per_second: u32,
    /// The same numbers for each other kind than the marcher. Left out if there is none.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub kinds: Vec<EnemyKindView>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct EnemyKindView {
    pub kind: EnemyKind,
    /// What it neither stops for nor hits.
    pub ignores: Vec<EnemyTarget>,
    /// How long it stands on a wall that it climbs. Left out if it doesn't climb.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub climb_seconds: Option<u32>,
    /// Left out if it has none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub roof: Option<RoofRules>,
    pub max_health: u32,
    pub speed_per_second: u32,
    pub reach: i32,
    pub pad_damage_per_second: u32,
    pub crew_damage_per_second: u32,
    pub wall_damage_per_second: u32,
    pub building_damage_per_second: u32,
    pub damage_per_size: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct WaveView {
    pub fall: u32,
    /// It comes with the last fall of the run.
    pub last_stand: bool,
    pub timing: WaveTiming,
    pub kind: EnemyKind,
    pub count: u32,
    /// How many of each kind set off in all. Left out if they are all marchers.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub kinds: Vec<EnemyCount>,
    /// How many have not set off yet.
    pub to_come: u32,
    /// All that are not wrecked yet, also those out of view.
    pub left: u32,
    /// The way they walk, from the edge of the map or the factory to the pad, in straight lines.
    pub route: Vec<Corner>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct EnemyView {
    pub id: u32,
    pub kind: EnemyKind,
    pub x: i32,
    pub y: i32,
    pub at_pad: bool,
    /// The side of the wall that holds it up.
    pub at_wall: Option<u32>,
    /// The side of the wall that it stands on while it climbs over it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub on_wall: Option<u32>,
    /// Whether it is under a roof, where ground guns can't hit it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub covered: bool,
    /// Whether it had a roof and has been at the pad, so that its roof is of no use any more.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub roof_dropped: bool,
    /// Whether a solar flare keeps it from walking and hitting now.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub stopped: bool,
    pub health: u32,
    pub max_health: u32,
}
