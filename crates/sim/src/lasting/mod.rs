//! Tally's upgrades, which the player picks after a run and keeps for every later one, and the
//! danger they choose before a run.
//!
//! What is kept between runs is in `record.rs`, apart from any run. A run is started with a
//! [`Carried`], as it is with a seed, and knows nothing of the record.

mod checked;
mod face;
mod messages;
mod property;
mod record;
mod rules;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub use face::Face;
pub use messages::{
    Choice, DangerView, FaceView, LastingEvent, LastingView, Offer, PickRefused, PropertyView,
    RecordView,
};
pub use record::Record;
pub use rules::{
    CauseRules, CheckedRules, DangerRules, FaceRules, GraceRules, HandoverRules, LastingRules,
    LongerFormRules, PropertyRules,
};

pub use checked::CheckSight;
use property::Property;

use crate::save::ensure;
use crate::sim::Sim;
use crate::trainings::{Training, TrainingRules};
use crate::{EventKind, Outcome, Rules, STEPS_PER_SECOND};

/// Raise this when what a save holds of this feature changes shape or meaning.
pub(crate) const VERSION: u32 = 7;

/// The names are also those in the player's record, so they must never change.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LastingUpgrade {
    CheckedTwice,
    FamiliarFace,
    GracePeriod,
    HandoverNotes,
    LongerForm,
    LostProperty,
}

impl LastingUpgrade {
    pub const ALL: [Self; 6] = [
        Self::CheckedTwice,
        Self::FamiliarFace,
        Self::GracePeriod,
        Self::HandoverNotes,
        Self::LongerForm,
        Self::LostProperty,
    ];
}

/// How a run ended, as far as it matters for the pick that follows. The names are also those in
/// the player's record, so they must never change.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Cause {
    /// Nothing cost it.
    Won,
    /// The player ended it.
    GivenUp,
    NotSecured,
    /// The rest is for a pad that was lost.
    Machines,
    CrewsDown,
    NoMetal,
    BigHit,
    NoCover,
}

impl Cause {
    /// The upgrade that helps against it. Longer form helps against none.
    fn fits(self) -> Option<LastingUpgrade> {
        match self {
            Self::Machines => Some(LastingUpgrade::HandoverNotes),
            Self::CrewsDown => Some(LastingUpgrade::FamiliarFace),
            Self::NoMetal => Some(LastingUpgrade::LostProperty),
            Self::BigHit => Some(LastingUpgrade::GracePeriod),
            Self::NoCover => Some(LastingUpgrade::CheckedTwice),
            _ => None,
        }
    }
}

/// What a run is started with from the runs before it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Carried {
    /// The place of this run among those that gave a pick. A run without one never gives any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<u32>,
    /// The version of each upgrade, from 1. Those the player does not have are left out.
    pub upgrades: BTreeMap<LastingUpgrade, u32>,
    pub danger: u32,
    /// What Handover notes pass on from the last run. It is there from the start.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub trainings: Vec<Training>,
    /// Who comes back from the last run with Familiar face.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub face: Option<Face>,
}

impl Carried {
    /// The highest danger the player may choose: one step for every pick they have made.
    fn most_danger(&self) -> u32 {
        self.upgrades.values().sum()
    }

    fn check(&self, all: &Rules, rules: &LastingRules) -> Result<(), String> {
        for (&upgrade, &version) in &self.upgrades {
            if version == 0 || version > rules.versions(upgrade) {
                return Err(format!("there is no version {version} of {upgrade:?}"));
            }
        }
        if self.danger > self.most_danger() {
            return Err("the danger is higher than the upgrades allow".to_owned());
        }
        let passed_on = &self.trainings;
        let notes = version_of(&rules.handover_notes, LastingUpgrade::HandoverNotes, self);
        let places = all.trainings.as_ref().map_or(0, TrainingRules::most);
        let most = notes.map_or(0, |notes| places.min(notes.trainings as usize));
        let fits = |(index, one): (usize, &Training)| {
            one.can_be_had(all) && !passed_on[..index].contains(one)
        };
        if passed_on.len() > most || !passed_on.iter().enumerate().all(fits) {
            return Err("these trainings cannot be passed on".to_owned());
        }
        let can_come = version_of(&rules.familiar_face, LastingUpgrade::FamiliarFace, self);
        if (self.face).is_some_and(|face| can_come.is_none() || !face.can_come(all)) {
            return Err("this person cannot come back".to_owned());
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Lasting {
    carried: Carried,
    /// Once Grace period has been used: until when nothing harms the pad.
    spared_until: Option<u32>,
    property: Option<Property>,
    /// What harmed the pad in this fall and the one before, the older first.
    troubles: Vec<Trouble>,
    lost_to: Option<Cause>,
    /// The zone that Tally has checked in this fall.
    checked: Option<u32>,
    /// What each upgrade of this run has done, for a line at its end. One number each, with a
    /// meaning of its own.
    did: BTreeMap<LastingUpgrade, u32>,
}

/// What harmed the pad from one calm to the next.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Trouble {
    fall: u32,
    by_slag: u32,
    by_machines: u32,
    /// How long it was damaged while there was too little metal to repair it.
    steps_without_metal: u32,
}

/// What took the last of the pad's health.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Blow {
    Slag { size: u32 },
    Machine,
}

impl Lasting {
    pub(crate) fn danger(&self) -> u32 {
        self.carried.danger
    }

    /// The trainings that the run begins with.
    pub(crate) fn trainings(&self) -> &[Training] {
        &self.carried.trainings
    }

    /// Who takes the first place in the first crew.
    pub(crate) fn face(&self) -> Option<Face> {
        self.carried.face
    }

    /// `None` while the feature is off. Then nothing is carried into a run.
    pub(crate) fn new(rules: &Rules, carried: Carried) -> Result<Option<Self>, String> {
        let Some(own) = &rules.lasting else {
            return Ok(None);
        };
        carried.check(rules, own)?;
        let mut did: BTreeMap<_, _> = carried.upgrades.keys().map(|&one| (one, 0)).collect();
        if let Some(count) = did.get_mut(&LastingUpgrade::HandoverNotes) {
            *count = carried.trainings.len() as u32;
        }
        Ok(Some(Self {
            carried,
            did,
            spared_until: None,
            property: None,
            troubles: Vec::new(),
            lost_to: None,
            checked: None,
        }))
    }
}

/// The numbers of the version that this run has.
fn version_of<'a, T>(of: &'a [T], upgrade: LastingUpgrade, carried: &Carried) -> Option<&'a T> {
    let version = *carried.upgrades.get(&upgrade)?;
    // A damaged save may say 0, and is read this far before that is refused.
    of.get((version as usize).checked_sub(1)?)
}

impl Sim {
    fn grace(&self) -> Option<&GraceRules> {
        let (rules, state) = (self.rules.lasting.as_ref()?, self.lasting.as_ref()?);
        version_of(
            &rules.grace_period,
            LastingUpgrade::GracePeriod,
            &state.carried,
        )
    }

    fn longer_form(&self) -> Option<&LongerFormRules> {
        let (rules, state) = (self.rules.lasting.as_ref()?, self.lasting.as_ref()?);
        version_of(
            &rules.longer_form,
            LastingUpgrade::LongerForm,
            &state.carried,
        )
    }

    /// How many choices to add to a training card.
    pub(crate) fn more_training_choices(&self) -> u32 {
        self.longer_form().map_or(0, |form| form.more_choices)
    }

    /// Whether the next training costs nothing, because the player has bought none yet.
    pub(crate) fn is_training_free(&self) -> bool {
        let passed_on = self.lasting.as_ref().map_or(0, |all| all.trainings().len());
        self.longer_form().is_some_and(|form| form.first_free)
            && self.trainings_taken().len() == passed_on
    }

    /// Whether nothing harms the pad for the moment.
    pub(crate) fn is_pad_spared(&self) -> bool {
        let until = self.lasting.as_ref().and_then(|state| state.spared_until);
        until.is_some_and(|until| self.clock.step <= until)
    }

    /// The pad has just lost this much health, and the player has been told. Ends the run if none
    /// is left, unless Grace period saves it.
    pub(crate) fn pad_was_hit(&mut self, damage: u32, blow: Blow) {
        let trouble = self.trouble();
        if let Some(trouble) = trouble {
            match blow {
                Blow::Slag { .. } => trouble.by_slag += damage,
                Blow::Machine => trouble.by_machines += damage,
            }
        }
        if self.pad.health > 0 || self.spare_pad() {
            return;
        }
        let cause = self.what_cost_the_run(blow);
        if let Some(state) = &mut self.lasting {
            state.lost_to = Some(cause);
        }
        self.end(Outcome::PadLost);
    }

    /// Counts what an upgrade did. Nothing if the run does not have it.
    pub(crate) fn count_for(&mut self, upgrade: LastingUpgrade, more: u32) {
        let state = self.lasting.as_mut();
        if let Some(count) = state.and_then(|state| state.did.get_mut(&upgrade)) {
            *count = count.saturating_add(more);
        }
    }

    fn spare_pad(&mut self) -> bool {
        let Some(grace) = self.grace() else {
            return false;
        };
        let health = (self.rules.pad.health * grace.health_percent).div_ceil(100);
        let until_step = self.clock.step + grace.spared_seconds * STEPS_PER_SECOND;
        let Some(state) = &mut self.lasting else {
            return false;
        };
        if state.spared_until.is_some() {
            return false;
        }
        state.spared_until = Some(until_step);
        self.pad.health = health;
        self.count_for(LastingUpgrade::GracePeriod, 1);
        self.say(EventKind::Lasting(LastingEvent::OutpostSpared {
            x: self.pad.at.x,
            y: self.pad.at.y,
            health,
            until_step,
        }));
        true
    }

    /// Counts the time in which the pad cannot be repaired. At the end of every step.
    pub(crate) fn watch_pad(&mut self) {
        let damaged = self.pad.health < self.rules.pad.health;
        if !damaged || self.salvage.metal >= self.rules.crews.repair_metal_per_second {
            return;
        }
        if let Some(trouble) = self.trouble() {
            trouble.steps_without_metal += 1;
        }
    }

    /// The entry for this fall. Only the one before it is kept too.
    fn trouble(&mut self) -> Option<&mut Trouble> {
        let fall = self.clock.fall;
        let state = self.lasting.as_mut()?;
        if state.troubles.last().is_none_or(|last| last.fall != fall) {
            state.troubles.push(Trouble {
                fall,
                ..Trouble::default()
            });
        }
        state.troubles.retain(|trouble| trouble.fall + 1 >= fall);
        state.troubles.last_mut()
    }

    /// The first that is true.
    fn what_cost_the_run(&self, blow: Blow) -> Cause {
        let (Some(rules), Some(state)) = (&self.rules.lasting, &self.lasting) else {
            return Cause::NoCover;
        };
        let sum = |of: fn(&Trouble) -> u32| -> u32 { state.troubles.iter().map(of).sum() };
        let down = self.crews.iter().filter(|crew| crew.health == 0);
        let down = down.filter(|crew| !self.is_relief(crew.id)).count() as u32;
        let without_metal = sum(|trouble| trouble.steps_without_metal);
        if sum(|trouble| trouble.by_machines) >= sum(|trouble| trouble.by_slag) {
            Cause::Machines
        } else if down >= rules.causes.crews_down {
            Cause::CrewsDown
        } else if without_metal >= rules.causes.no_metal_seconds * STEPS_PER_SECOND {
            Cause::NoMetal
        } else if matches!(blow, Blow::Slag { size } if size >= rules.causes.big_hit_size) {
            Cause::BigHit
        } else {
            Cause::NoCover
        }
    }

    /// The danger that the player chose for this run.
    pub(crate) fn danger(&self) -> u32 {
        self.lasting.as_ref().map_or(0, Lasting::danger)
    }

    pub(crate) fn lost_to(&self) -> Option<Cause> {
        self.lasting.as_ref().and_then(|state| state.lost_to)
    }

    /// For the record, if the run were over now. `None` if it gives no pick.
    fn run_that_counts(&self) -> Option<(u32, Cause)> {
        let (rules, state) = (self.rules.lasting.as_ref()?, self.lasting.as_ref()?);
        let run = state.carried.run?;
        let (cause, from_fall) = match self.clock.outcome {
            Some(Outcome::Survived) => (Cause::Won, 0),
            Some(Outcome::PadLost) => (
                state.lost_to.unwrap_or(Cause::NoCover),
                rules.losses_count_from_fall,
            ),
            Some(Outcome::NotSecured) => (Cause::NotSecured, rules.losses_count_from_fall),
            None => (Cause::GivenUp, rules.giving_up_counts_from_fall),
        };
        (self.clock.fall >= from_fall).then_some((run, cause))
    }

    pub(crate) fn lasting_view(&self) -> Option<LastingView> {
        let (rules, state) = (self.rules.lasting.as_ref()?, self.lasting.as_ref()?);
        Some(LastingView {
            upgrades: state.carried.upgrades.clone(),
            danger: state.carried.danger,
            passed_on: state.carried.trainings.clone(),
            danger_adds: rules.danger.adds(state.carried.danger),
            can_spare_outpost: self.grace().is_some() && state.spared_until.is_none(),
            spared_until_step: state.spared_until.filter(|_| self.is_pad_spared()),
            more_training_choices: self.more_training_choices(),
            familiar_face: self.face_view(),
            lost_property: self.property_view(),
            did: state.did.clone(),
        })
    }

    pub(crate) fn check_saved_lasting(&self) -> Result<(), String> {
        let (rules, state) = match (&self.rules.lasting, &self.lasting) {
            (None, None) => return Ok(()),
            (Some(rules), Some(state)) => (rules, state),
            _ => return ensure(false, "lasting upgrades without their rules"),
        };
        state.carried.check(&self.rules, rules)?;
        ensure(
            self.trainings_taken().starts_with(state.trainings()),
            "the trainings that were passed on",
        )?;
        let grace = self.grace();
        let longest = grace.map_or(0, |grace| grace.spared_seconds * STEPS_PER_SECOND);
        ensure(
            state.spared_until.is_none_or(|until| {
                grace.is_some()
                    && until > longest
                    && until.saturating_sub(longest) <= self.clock.step
            }),
            "when the outpost was spared",
        )?;
        self.check_saved_property()?;
        ensure(
            state.did.keys().eq(state.carried.upgrades.keys()),
            "what the upgrades did",
        )?;
        self.check_saved_check()?;
        self.check_saved_face()?;
        let falls = 1..=self.clock.fall;
        // More than any rules can do, and few enough to add up.
        let most = 1_000_000_000;
        ensure(
            state.troubles.len() <= 2
                && state
                    .troubles
                    .is_sorted_by(|one, next| one.fall < next.fall)
                && state.troubles.iter().all(|trouble| {
                    falls.contains(&trouble.fall)
                        && trouble.by_slag <= most
                        && trouble.by_machines <= most
                        && trouble.steps_without_metal <= self.clock.step
                }),
            "what harmed the pad",
        )?;
        ensure(
            (self.clock.outcome == Some(Outcome::PadLost)) == state.lost_to.is_some(),
            "what cost the run",
        )
    }
}
