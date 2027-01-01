//! What goes in and out about the hive. `FORMATS.md` explains it.

use serde::{Deserialize, Serialize};

use crate::opponents::harm::Tactic;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum HiveOrder {
    BreakNest { crew: u32, nest: u32 },
    BreakPods { crew: u32 },
}

/// How much of the harm since the last lesson one tactic did, in percent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Share {
    pub tactic: Tactic,
    pub percent: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum HiveEvent {
    NestFound {
        nest: u32,
        first: bool,
        x: i32,
        y: i32,
    },
    /// Once a second while a crew breaks a nest.
    NestWorked {
        nest: u32,
        crew: u32,
        x: i32,
        y: i32,
        health: u32,
    },
    NestHitBySlag {
        nest: u32,
        zone: u32,
        x: i32,
        y: i32,
        size: u32,
        /// Whether a beacon called it. The hive learns only from that.
        called: bool,
        health: u32,
    },
    /// Once a second for each gun that shoots at a nest. `x` and `y` are the gun.
    NestShot {
        nest: u32,
        building: u32,
        x: i32,
        y: i32,
        nest_x: i32,
        nest_y: i32,
        health: u32,
    },
    /// By a crew, by slag or by a gun, so two of `crew`, `zone` and `building` are `None`.
    NestBroken {
        nest: u32,
        crew: Option<u32>,
        zone: Option<u32>,
        building: Option<u32>,
        x: i32,
        y: i32,
        /// The pile it leaves, with this much metal. `None` if it leaves nothing.
        pile: Option<u32>,
        metal: u32,
        rare_metal: u32,
    },
    NestHealed {
        nest: u32,
        x: i32,
        y: i32,
        health: u32,
    },
    /// The pile is gone, with all its metal.
    NestAte {
        /// `None` if nobody has found the nest.
        nest: Option<u32>,
        pile: u32,
        x: i32,
        y: i32,
        size: u32,
    },
    HiveHurtCrew {
        crew: u32,
        x: i32,
        y: i32,
        damage: u32,
        health: u32,
    },
    /// A crew does not go to the shelter by itself yet, because the player sent it to where the
    /// watcher will come by.
    HiveCrewWaits {
        crew: u32,
        x: i32,
        y: i32,
        /// Whether it can still reach the pad before the fall after that.
        back_in_time: bool,
    },
    /// A crew caught it on its way home, so what it saw is lost.
    HiveWatcherStopped {
        crew: u32,
        x: i32,
        y: i32,
    },
    HiveLearned {
        shares: Vec<Share>,
    },
    /// The player has not hurt it since the last lesson, so it learns nothing.
    HiveSawNothing,
    /// Pods with the answer to this tactic have begun to grow.
    HiveGrowing {
        tactic: Tactic,
        hatches_after_fall: u32,
    },
    /// This tactic did the most harm, but no pods grow. Either the hive has the answer to it
    /// already, or there is none.
    HiveGrowsNothing {
        tactic: Tactic,
        answered: bool,
    },
    /// Once a second while a crew breaks pods.
    HivePodsWorked {
        crew: u32,
        x: i32,
        y: i32,
        health: u32,
    },
    /// Nothing hatches from them. The next lesson may grow new ones.
    HivePodsBroken {
        crew: u32,
        x: i32,
        y: i32,
    },
    /// The answer to this tactic counts from now on, in place of the one before.
    HiveHatched {
        tactic: Tactic,
    },
}

/// What the player knows of the hive.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct HiveView {
    /// Those that have been found, broken ones included.
    pub nests: Vec<NestView>,
    /// `None` if none grow, or nobody has seen the place.
    pub pods: Option<PodsView>,
    /// `None` between the fall and the next calm, or if it is out of sight.
    pub watcher: Option<WatcherView>,
    /// Each tactic the hive knows something about.
    pub tactics: Vec<TacticView>,
    /// Slag that comes down this near to a nest hits it.
    pub hit_radius: i32,
    /// A beacon this near to a nest calls from further away, and what it called hits the nest.
    pub beacon_within: i32,
    pub crew_damage_per_second: u32,
    pub crew_stops_at: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct NestView {
    pub id: u32,
    pub x: i32,
    pub y: i32,
    pub first: bool,
    pub health: u32,
    pub max_health: u32,
    /// The pile it will eat next, unless a crew cuts it first.
    pub eats_pile: Option<u32>,
    /// When it eats, or `None` if it is not about to.
    pub eats_at_step: Option<u32>,
    /// What it leaves on the ground once it is broken.
    pub metal: u32,
    pub rare_metal: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PodsView {
    pub x: i32,
    pub y: i32,
    pub health: u32,
    pub max_health: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum WatcherState {
    Watching,
    FlyingHome,
    Home,
    Stopped,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct WatcherView {
    pub state: WatcherState,
    pub x: i32,
    pub y: i32,
    /// A crew this near stops it while it flies. With 0, nobody can stop it.
    pub stopped_within: i32,
    /// Where it will fly, or flies now. `None` once it is home or stopped.
    pub flight: Option<FlightView>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct FlightView {
    /// The nest it flies to, or `None` if the player has not found it.
    pub nest: Option<u32>,
    /// That nest, or else only a place one tile further on its way.
    pub x: i32,
    pub y: i32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct TacticView {
    pub tactic: Tactic,
    /// Its part of the last lesson, in percent.
    pub last_share: u32,
    /// Whether the hive has the answer to it now.
    pub answered: bool,
    /// Whether that answer grows in pods.
    pub growing: bool,
    /// Whether this did the most harm in the last fall, and no pods grow because of it.
    pub grows_nothing: bool,
    /// How much of its usual harm this tactic does. More than 100 for breaking while burrowers
    /// hollow out the nests, and for guns while the shells are thick and brittle.
    pub harm_percent: u32,
    /// What `harm_percent` will be once the pods that grow have hatched, or `None` while none do.
    pub percent_once_hatched: Option<u32>,
}
