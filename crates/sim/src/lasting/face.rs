//! Familiar face: somebody from the last run is there again, in the first crew.

use serde::{Deserialize, Serialize};

use super::{FaceRules, FaceView, LastingUpgrade, version_of};
use crate::people::{PeopleRules, Person};
use crate::random::Random;
use crate::rules::in_range;
use crate::save::ensure;
use crate::sim::Sim;
use crate::{Rules, UpgradeTarget};

/// Whoever comes back is the first of all, in the first crew. The dead keep their numbers, and so
/// do crews.
const PERSON: u32 = 1;
const CREW: u32 = 1;

/// Who somebody is. What happened to them stays with their run. Each number counts from 1 in its
/// list of words. Those lists never change their order, so this stays the same person in the
/// player's record.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Face {
    pub given_name: u32,
    pub family_name: u32,
    pub job: u32,
    pub reason: u32,
    pub habit: u32,
}

impl Face {
    fn of(person: &Person) -> Self {
        Self {
            given_name: person.given_name,
            family_name: person.family_name,
            job: person.job,
            reason: person.reason,
            habit: person.habit,
        }
    }

    /// Whether the run knows all these words.
    pub(super) fn can_come(&self, rules: &Rules) -> bool {
        let Some(words) = &rules.people else {
            return false;
        };
        let PeopleRules {
            given_names,
            family_names,
            jobs,
            reasons,
            habits,
            ..
        } = *words;
        [
            (self.given_name, given_names),
            (self.family_name, family_names),
            (self.job, jobs),
            (self.reason, reasons),
            (self.habit, habits),
        ]
        .into_iter()
        .all(|(word, length)| (1..=length).contains(&word))
    }
}

impl FaceRules {
    /// A name that no part has would silently bring nothing.
    pub(super) fn check(&self, all: &Rules) -> Result<(), String> {
        in_range("work_percent", self.work_percent, 100, 1000)?;
        let Some(upgrades) = &all.upgrades else {
            return Ok(());
        };
        match upgrades.first_step_for(UpgradeTarget::Crew, &self.part) {
            Some(_) => Ok(()),
            None => Err(format!("{} is no first step for crews", self.part)),
        }
    }
}

impl Sim {
    /// Somebody who is alive now, and `None` if nobody in this run has a name.
    pub(super) fn survivor(&self) -> Option<Face> {
        // Those who died are no longer among them.
        let people = self.people.as_ref().filter(|people| !people.is_empty())?;
        let place = Random::for_familiar_face(self.seed).below(people.len() as u32);
        Some(Face::of(&people[place as usize]))
    }

    /// As a run starts: the crew of whoever came back has its part already.
    pub(crate) fn fit_familiar_part(&mut self) {
        let Some(part) = self.familiar_part() else {
            return;
        };
        self.begin_with_part(UpgradeTarget::Crew, CREW, &part);
    }

    /// `None` if nobody came back.
    fn face_rules(&self) -> Option<&FaceRules> {
        let (rules, state) = (self.rules.lasting.as_ref()?, self.lasting.as_ref()?);
        state.face()?;
        version_of(
            &rules.familiar_face,
            LastingUpgrade::FamiliarFace,
            &state.carried,
        )
    }

    /// Counts the metal and rare metal that their crew gathers.
    pub(crate) fn count_for_face(&mut self, crew: u32, gathered: u32) {
        if crew == CREW && self.face_rules().is_some() {
            self.count_for(LastingUpgrade::FamiliarFace, gathered);
        }
    }

    /// How fast this crew gathers, builds and repairs, before what a specialist does better.
    pub(crate) fn familiar_percent(&self, crew: u32) -> u32 {
        let rules = self.face_rules().filter(|_| crew == CREW);
        rules.map_or(100, |rules| rules.work_percent)
    }

    /// The part that the crew begins with, if this run has it at all.
    fn familiar_part(&self) -> Option<String> {
        let rules = self.face_rules()?;
        let upgrades = self.rules.upgrades.as_ref()?;
        let place = upgrades.first_step_for(UpgradeTarget::Crew, &rules.part)?;
        upgrades.parts[place].on.then(|| rules.part.clone())
    }

    pub(super) fn check_saved_face(&self) -> Result<(), String> {
        let face = self.lasting.as_ref().and_then(|state| state.face());
        let first = self
            .people
            .iter()
            .flatten()
            .find(|person| person.id == PERSON);
        ensure(
            face.zip(first)
                .is_none_or(|(face, person)| face == Face::of(person)),
            "who came back",
        )
    }

    pub(super) fn face_view(&self) -> Option<FaceView> {
        let work_percent = self.face_rules()?.work_percent;
        Some(FaceView {
            person: PERSON,
            crew: CREW,
            work_percent,
            upgrade: self.familiar_part(),
        })
    }
}
