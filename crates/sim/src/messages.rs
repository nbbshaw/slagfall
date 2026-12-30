//! What goes into the simulation and what comes out. `FORMATS.md` is the guide for the
//! people who use these; keep the two in step.

use serde::{Deserialize, Serialize};

/// One player action. `step` must be the step the simulation is on now.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Command {
    pub step: u32,
    #[serde(flatten)]
    pub order: Order,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Order {
    MoveCrew { crew: u32, x: i32, y: i32 },
}

/// One thing that happened, for the game to show or play a sound for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Event {
    pub step: u32,
    #[serde(flatten)]
    pub kind: EventKind,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum EventKind {
    PhaseStarted {
        phase: Phase,
        fall: u32,
        ends_at_step: u32,
    },
    ZoneForecast(ZoneView),
    SlagLanded {
        zone: u32,
        x: i32,
        y: i32,
        size: i32,
    },
    CrewOrdered {
        crew: u32,
        x: i32,
        y: i32,
    },
    CrewArrived {
        crew: u32,
        x: i32,
        y: i32,
    },
    OrderRefused {
        reason: RefusedReason,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RefusedReason {
    NotUnderstood,
    WrongStep,
    NoSuchCrew,
    OutsideMap,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Calm,
    Warning,
    Fall,
    Salvage,
}

/// Everything needed to draw the region. It holds only what the player may know.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Snapshot {
    /// Signed, like the engine's own numbers, and text, because some JSON readers round
    /// large numbers.
    pub seed: String,
    pub step: u32,
    pub map_size: i32,
    pub phase: Phase,
    pub fall: u32,
    pub phase_ends_at_step: u32,
    pub crews: Vec<CrewView>,
    pub zones: Vec<ZoneView>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CrewView {
    pub id: u32,
    pub x: i32,
    pub y: i32,
    pub target_x: i32,
    pub target_y: i32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ZoneView {
    pub zone: u32,
    pub x: i32,
    pub y: i32,
    pub radius: i32,
    pub likely_size: i32,
}
