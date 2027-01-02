//! What goes in and out about trainings. `FORMATS.md` explains it.

use serde::{Deserialize, Serialize};

use super::GoodsPrice;
use crate::levels::Specialist;

/// Cards list them in this order. The names are also those in the player's record, so they must
/// never change.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Training {
    Rally,
    EvacuationDrill,
    ForemanSchool,
    FirstAidCourse,
    FocusFire,
}

impl Training {
    pub const ALL: [Self; 5] = [
        Self::Rally,
        Self::EvacuationDrill,
        Self::ForemanSchool,
        Self::FirstAidCourse,
        Self::FocusFire,
    ];
}

/// What pays besides the rare metal.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Pay {
    #[default]
    Metal,
    Goods,
}

impl Pay {
    pub(crate) fn is_metal(&self) -> bool {
        *self == Self::Metal
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum TrainingOrder {
    Train {
        training: Training,
        pay: Pay,
    },
    Rally,
    /// Once a run, for a crew of the start.
    SchoolCrew {
        crew: u32,
        specialist: Specialist,
    },
    /// Guns shoot at this enemy first. `None` takes the mark away.
    MarkEnemy {
        // Or an order without it would take the mark away.
        #[serde(deserialize_with = "Option::deserialize")]
        enemy: Option<u32>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum TrainingEvent {
    /// As a calm begins.
    TrainingOffered { card: Vec<Training> },
    /// `x` and `y` are the pad.
    Trained {
        training: Training,
        x: i32,
        y: i32,
        metal: u32,
        rare_metal: u32,
        /// What was paid instead of metal.
        goods: Option<GoodsPrice>,
    },
    /// Crews on foot are fast until `ends_at_step`. `x` and `y` are the pad.
    Rallied {
        x: i32,
        y: i32,
        ends_at_step: u32,
        rested_at_step: u32,
    },
    /// Crews on foot cannot walk until `rested_at_step`.
    RallyOver { rested_at_step: u32 },
    /// They walk as usual again.
    CrewsRested,
    /// The drill makes this crew leave a landing zone. `x` and `y` are where it goes.
    CrewEvacuated {
        crew: u32,
        zone: u32,
        x: i32,
        y: i32,
    },
    /// It went down since the last calm began, and is up again with this much health.
    CrewGotUp {
        crew: u32,
        x: i32,
        y: i32,
        health: u32,
    },
    /// It keeps this for the rest of the run.
    CrewSchooled {
        crew: u32,
        name: String,
        specialist: Specialist,
        x: i32,
        y: i32,
    },
    /// `x` and `y` are where it is now, and `guns` those that can hit it from where it is.
    EnemyMarked {
        enemy: u32,
        x: i32,
        y: i32,
        guns: Vec<u32>,
    },
    /// The player took the mark away or put it on another, or this enemy is gone or out of sight.
    MarkEnded { enemy: u32 },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct TrainingsView {
    /// What the player can choose from in this calm. Empty once they have, and in other phases.
    pub card: Vec<Training>,
    /// In the order they were bought. It stays after the run has ended.
    pub taken: Vec<Training>,
    /// The most there can be in a run.
    pub most: u32,
    pub metal_cost: u32,
    /// Of the next training. `None` once there can be no more.
    pub rare_metal_cost: Option<u32>,
    /// What can pay instead of the metal. `None` while there are no goods in this run.
    pub instead_of_metal: Option<GoodsPrice>,
    /// `None` without that training.
    pub rally: Option<RallyView>,
    /// The crews that the drill has made leave in this fall. It does so once for each. `None`
    /// without that training.
    pub drilled: Option<Vec<u32>>,
    /// `None` without that training.
    pub foreman_school: Option<SchoolView>,
    /// `None` without that training.
    pub first_aid_course: Option<AidView>,
    /// `None` without that training.
    pub focus_fire: Option<FocusView>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct FocusView {
    /// The enemy that is marked.
    pub marked: Option<u32>,
    /// The guns that can hit it now.
    pub guns: Vec<u32>,
    /// From how far guns hit it, against their usual reach.
    pub reach_percent: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct AidView {
    /// Whether a crew has gone down since the last calm began. The next one needs treatment.
    pub used: bool,
    /// The crew that gets up as the next calm begins. `None` if it is up already, or if the run
    /// ends before.
    pub gets_up: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SchoolView {
    /// The crew that went there. Until then, the player can send one.
    pub crew: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct RallyView {
    /// Whether the player can call one now.
    pub ready: bool,
    /// Until when crews are fast, while they are.
    pub ends_at_step: Option<u32>,
    /// When crews can walk as usual again, from the call until then.
    pub rested_at_step: Option<u32>,
}
