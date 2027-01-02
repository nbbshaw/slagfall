//! Tally's upgrades, which the player picks after a run and keeps for every later one, and the
//! danger they choose before a run.
//!
//! What is kept between runs is in `record.rs`, apart from any run. A run is started with a
//! [`Carried`], as it is with a seed, and knows nothing of the record.

mod checked;
mod face;
mod messages;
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

use crate::falls::{Zone, place_by_risk_if_any};
use crate::paths::{HomeWays, tile_of};
use crate::point::Point;
use crate::random::Random;
use crate::salvage::Pile;
use crate::save::ensure;
use crate::shields::Toll;
use crate::sim::Sim;
use crate::trainings::{Training, TrainingRules};
use crate::{EventKind, Outcome, Rules, STEPS_PER_SECOND, UNITS_PER_TILE};

/// Raise this when what a save holds of this feature changes shape or meaning.
pub(crate) const VERSION: u32 = 5;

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
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Property {
    pile: u32,
    /// Whether a crew has begun to gather it.
    found: bool,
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
        Ok(Some(Self {
            carried,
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

    fn property_rules(&self) -> Option<&PropertyRules> {
        let (rules, state) = (self.rules.lasting.as_ref()?, self.lasting.as_ref()?);
        version_of(
            &rules.lost_property,
            LastingUpgrade::LostProperty,
            &state.carried,
        )
    }

    /// How many choices to add to a training card.
    pub(crate) fn more_training_choices(&self) -> u32 {
        let (Some(rules), Some(state)) = (&self.rules.lasting, &self.lasting) else {
            return 0;
        };
        let form = version_of(
            &rules.longer_form,
            LastingUpgrade::LongerForm,
            &state.carried,
        );
        form.map_or(0, |form| form.more_choices)
    }

    /// Puts what is left of the last outpost on the map, as a run starts.
    pub(crate) fn leave_lost_property(&mut self) {
        let Some(rules) = self.property_rules() else {
            return;
        };
        let (metal, least) = (rules.metal, rules.least_tiles_away as i32);
        let home = self.home_ways.as_ref().map(HomeWays::on_foot);
        let pad = self.pad.at;
        let place = |tiles: i32| {
            let mut random = Random::for_lost_property(self.seed);
            place_by_risk_if_any(&self.region, &mut random, |at| {
                // Its tile counts by the middle, and it may lie a whole tile closer to the pad.
                !pad.within((tiles + 1) * UNITS_PER_TILE, at)
                    && home.is_none_or(|home| home.distance(tile_of(at)).is_some())
            })
        };
        let Some(at) = (0..=least).rev().find_map(place) else {
            return;
        };
        let pile = self.salvage.add_pile(Pile {
            id: 0,
            at,
            size: 0,
            metal,
            rare_metal: 0,
            landed_on_step: 0,
            is_scrap: false,
            is_uncovered: false,
        });
        if let Some(state) = &mut self.lasting {
            state.property = Some(Property { pile, found: false });
        }
    }

    /// How many piles of lost property there have been, and the most metal in one.
    pub(crate) fn property_pile(&self) -> (u32, u32) {
        let property = self.lasting.as_ref().and_then(|all| all.property.as_ref());
        let metal = self.property_rules().map_or(0, |rules| rules.metal);
        property.map_or((0, 0), |_| (1, metal))
    }

    /// As a crew begins to gather from a pile.
    pub(crate) fn find_lost_property(&mut self, crew: u32, pile: u32) {
        let Some(state) = &mut self.lasting else {
            return;
        };
        let property = state.property.as_mut();
        let Some(property) = property.filter(|other| other.pile == pile && !other.found) else {
            return;
        };
        property.found = true;
        let Some(pile) = self.salvage.piles.iter().find(|other| other.id == pile) else {
            return;
        };
        let (id, at) = (pile.id, pile.at);
        self.say(EventKind::Lasting(LastingEvent::LostPropertyFound {
            crew,
            pile: id,
            x: at.x,
            y: at.y,
        }));
    }

    /// Slag destroys it wherever it would hurt a crew outside.
    pub(crate) fn destroy_lost_property(&mut self, blast: &Zone, toll: &mut Toll) {
        let Some(place) = self.lost_property() else {
            return;
        };
        let at = self.salvage.piles[place].at;
        let reach = blast.size as i32 * self.rules.falls.blast_radius_per_size;
        if !at.within(reach, blast.lands_at) || self.stop_blast(blast, at, toll).is_ok() {
            return;
        }
        let pile = self.salvage.piles.remove(place);
        self.say(EventKind::Lasting(LastingEvent::LostPropertyDestroyed {
            zone: blast.id,
            pile: pile.id,
            x: at.x,
            y: at.y,
            metal: pile.metal,
        }));
    }

    /// As calm begins: what still lies there goes away once its last fall is over.
    pub(crate) fn lost_property_expires(&mut self) {
        let last = self.property_rules().map(|rules| rules.gone_after_fall);
        if last.is_none_or(|last| self.clock.fall <= last) {
            return;
        }
        let Some(place) = self.lost_property() else {
            return;
        };
        let pile = self.salvage.piles.remove(place);
        self.say(EventKind::Lasting(LastingEvent::LostPropertyExpired {
            pile: pile.id,
            x: pile.at.x,
            y: pile.at.y,
            metal: pile.metal,
        }));
    }

    /// Where it is among the piles, while there is anything left of it.
    fn lost_property(&self) -> Option<usize> {
        let id = self.lasting.as_ref()?.property.as_ref()?.pile;
        let mut piles = self.salvage.piles.iter();
        piles.position(|pile| pile.id == id)
    }

    pub(crate) fn could_destroy_property(&self, middle: Point, blast: i32) -> bool {
        let place = self.lost_property();
        place.is_some_and(|place| middle.within(blast, self.salvage.piles[place].at))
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
        let pile = self.lost_property().map(|place| &self.salvage.piles[place]);
        let property = pile.zip(self.property_rules());
        Some(LastingView {
            upgrades: state.carried.upgrades.clone(),
            danger: state.carried.danger,
            passed_on: state.carried.trainings.clone(),
            danger_adds: rules.danger.adds(state.carried.danger),
            can_spare_outpost: self.grace().is_some() && state.spared_until.is_none(),
            spared_until_step: state.spared_until.filter(|_| self.is_pad_spared()),
            more_training_choices: self.more_training_choices(),
            familiar_face: self.face_view(),
            lost_property: property.map(|(pile, rules)| PropertyView {
                pile: pile.id,
                x: pile.at.x,
                y: pile.at.y,
                metal: pile.metal,
                gone_after_fall: rules.gone_after_fall,
            }),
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
        ensure(
            state.property.as_ref().is_none_or(|property| {
                // It comes right after the metal that is there from the start.
                self.property_rules().is_some()
                    && property.pile == self.rules.salvage.first_piles() + 1
                    && self.had_pile(property.pile)
            }),
            "the lost property",
        )?;
        ensure(
            self.property_rules()
                .is_none_or(|rules| self.clock.fall <= rules.gone_after_fall)
                || self.lost_property().is_none(),
            "lost property after its time",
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
