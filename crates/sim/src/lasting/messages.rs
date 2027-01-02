//! What goes out about the upgrades that last from one run to the next. `FORMATS.md` explains it.

use std::collections::BTreeMap;

use serde::Serialize;

use super::{Cause, Face, LastingUpgrade};
use crate::ZoneView;
use crate::trainings::Training;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum LastingEvent {
    /// Grace period kept the pad from being lost.
    OutpostSpared {
        x: i32,
        y: i32,
        /// What the pad has left.
        health: u32,
        /// Until then nothing harms it.
        until_step: u32,
    },
    /// A crew has packed the gun up, or set it up where it lies.
    LostPropertyFetched {
        crew: u32,
        building: u32,
        x: i32,
        y: i32,
    },
    /// Slag came down on it.
    LostPropertyDestroyed {
        zone: u32,
        building: u32,
        x: i32,
        y: i32,
    },
    /// Checked twice tells where the largest piece lands. Right after the forecast.
    LargestZoneChecked(ZoneView),
    /// Nobody fetched it in time.
    LostPropertyExpired { building: u32, x: i32, y: i32 },
}

/// What the run was started with, and what is left of it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct LastingView {
    /// Which version of each upgrade this run has. Those it does not have are left out.
    pub upgrades: BTreeMap<LastingUpgrade, u32>,
    pub danger: u32,
    pub danger_adds: DangerView,
    /// The trainings that Handover notes brought. They are among those taken, too.
    pub passed_on: Vec<Training>,
    /// Who came back from the last run.
    pub familiar_face: Option<FaceView>,
    /// Whether Grace period can still save the pad.
    pub can_spare_outpost: bool,
    /// Until when nothing harms the pad.
    pub spared_until_step: Option<u32>,
    /// What Longer form adds to the choices on a training card.
    pub more_training_choices: u32,
    /// Gone once it is fetched or destroyed.
    pub lost_property: Option<PropertyView>,
    /// What each upgrade in `upgrades` has done so far, for a line at the end of the run.
    pub did: BTreeMap<LastingUpgrade, u32>,
}

/// Who they are is in `people`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct FaceView {
    pub person: u32,
    pub crew: u32,
    /// The part that the crew had from the start, or `None` if this run has no such part.
    pub upgrade: Option<String>,
    /// How fast the crew gathers, builds and repairs, against a crew of the start.
    pub work_percent: u32,
}

/// What a danger adds to a run, all its steps together.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct DangerView {
    /// How much more each wave is worth.
    pub waves_percent: u32,
    /// How much more rare metal slag holds.
    pub rare_metal_percent: u32,
    /// Slag on top in every fall.
    pub slag: u32,
}

/// Its place is known from the start, also on ground that nobody has seen.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PropertyView {
    /// The gun.
    pub building: u32,
    pub x: i32,
    pub y: i32,
    /// It goes away as the salvage of this fall ends.
    pub gone_after_fall: u32,
}

/// What the player sees of what is kept between runs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct RecordView {
    /// The version of each upgrade that the next run starts with.
    pub upgrades: BTreeMap<LastingUpgrade, u32>,
    /// The highest danger the player may choose for the next run.
    pub most_danger: u32,
    /// What each danger from 1 to that one adds to a run.
    pub danger_steps: Vec<DangerView>,
    /// One step more than last time, for a player who keeps winning. Only a suggestion.
    pub suggested_danger: Option<u32>,
    /// The trainings that Handover notes would bring into the next run.
    pub to_pass_on: Vec<Training>,
    /// Who would come back in the next run with Familiar face.
    pub familiar_face: Option<Face>,
    /// The pick that waits for the player, for the oldest run that has not had one.
    pub offer: Option<Offer>,
    /// How many picks wait, with this one.
    pub picks_waiting: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Offer {
    /// How the run ended, or `None` if only another build knows.
    pub cause: Option<Cause>,
    pub choices: Vec<Choice>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Choice {
    pub upgrade: LastingUpgrade,
    /// The version that the player would have then.
    pub version: u32,
    /// Whether it helps against what cost the run. One of them at most.
    pub fits: bool,
}

/// Why a pick was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PickRefused {
    NoPickWaiting,
    NotOffered,
}
