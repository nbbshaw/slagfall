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
    ShelterCrew { crew: u32 },
    Gather { crew: u32, pile: u32 },
    RepairPad { crew: u32 },
    RepairShield { crew: u32, shield: u32 },
    BuildShield { x: i32, y: i32 },
    MoveShield { shield: u32, x: i32, y: i32 },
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
        pile: u32,
        x: i32,
        y: i32,
        size: u32,
    },
    SlagCooled {
        pile: u32,
        x: i32,
        y: i32,
    },
    ShieldPlaced {
        shield: u32,
        x: i32,
        y: i32,
        ready_at_step: u32,
    },
    ShieldReady {
        shield: u32,
        x: i32,
        y: i32,
    },
    ShieldHeld {
        shield: u32,
        zone: u32,
        x: i32,
        y: i32,
        size: u32,
        damage: u32,
        health: u32,
    },
    ShieldFailed {
        shield: u32,
        zone: u32,
        x: i32,
        y: i32,
        size: u32,
        damage: u32,
    },
    ShieldRepaired {
        shield: u32,
        crew: u32,
        x: i32,
        y: i32,
        health: u32,
    },
    PadDamaged {
        zone: u32,
        x: i32,
        y: i32,
        size: u32,
        damage: u32,
        health: u32,
        shield: Cover,
    },
    PadRepaired {
        crew: u32,
        x: i32,
        y: i32,
        health: u32,
    },
    CrewOrdered {
        crew: u32,
        task: TaskKind,
        x: i32,
        y: i32,
    },
    CrewArrived {
        crew: u32,
        task: TaskKind,
        x: i32,
        y: i32,
    },
    CrewFinished {
        crew: u32,
        reason: FinishedReason,
        x: i32,
        y: i32,
    },
    CrewHurt {
        crew: u32,
        zone: u32,
        x: i32,
        y: i32,
        size: u32,
        damage: u32,
        health: u32,
        shield: Cover,
    },
    CrewRecovered {
        crew: u32,
        x: i32,
        y: i32,
    },
    MetalGathered {
        crew: u32,
        pile: u32,
        x: i32,
        y: i32,
        metal: u32,
        rare_metal: u32,
    },
    OrderRefused {
        reason: RefusedReason,
    },
    RunEnded {
        outcome: Outcome,
        fall: u32,
        rare_metal: u32,
    },
}

/// Why a shield did not save something.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Cover {
    /// No shield reached that far.
    None,
    /// A shield was there, but was already broken or still being set up.
    Down,
    /// This piece of slag broke through.
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FinishedReason {
    PileEmpty,
    Repaired,
    NoMetal,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Survived,
    PadLost,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RefusedReason {
    NotUnderstood,
    WrongStep,
    RunOver,
    OutsideMap,
    NoSuchCrew,
    NoSuchPile,
    NoSuchShield,
    CrewDown,
    NothingToRepair,
    NotEnoughMetal,
    NotEnoughRareMetal,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Calm,
    Warning,
    Fall,
    Salvage,
}

/// What a crew is doing, or on its way to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskKind {
    Idle,
    Move,
    Shelter,
    Gather,
    RepairPad,
    RepairShield,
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
    pub last_fall: u32,
    pub phase_ends_at_step: u32,
    pub outcome: Option<Outcome>,
    pub metal: u32,
    pub rare_metal: u32,
    pub shield_metal_cost: u32,
    pub shield_rare_metal_cost: u32,
    pub pad: PadView,
    pub shields: Vec<ShieldView>,
    pub crews: Vec<CrewView>,
    pub zones: Vec<ZoneView>,
    pub piles: Vec<PileView>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PadView {
    pub x: i32,
    pub y: i32,
    pub radius: i32,
    pub health: u32,
    pub max_health: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ShieldView {
    pub id: u32,
    pub x: i32,
    pub y: i32,
    pub radius: i32,
    pub health: u32,
    pub max_health: u32,
    pub ready_at_step: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CrewView {
    pub id: u32,
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub target_x: i32,
    pub target_y: i32,
    pub task: TaskKind,
    pub health: u32,
    pub max_health: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ZoneView {
    pub zone: u32,
    pub x: i32,
    pub y: i32,
    pub radius: i32,
    pub likely_size: u32,
    /// How far from where it lands slag of the likely size does harm.
    pub blast_radius: i32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PileView {
    pub id: u32,
    pub x: i32,
    pub y: i32,
    pub size: u32,
    pub metal: u32,
    pub rare_metal: u32,
    pub heat_percent: u32,
}
