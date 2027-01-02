//! What is kept between runs, in a file of its own.
//!
//! It holds only what the player has earned, by name, and nothing of what it does. So neither a
//! change to the rules nor a new build ever voids it. `Record::save` has the same form as the
//! save of a run.

use std::collections::BTreeMap;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::{
    Carried, Cause, Choice, Face, LastingRules, LastingUpgrade, Offer, PickRefused, RecordView,
};
use crate::random::Random;
use crate::save::{ensure, nothing_left, read, sections, with_header, write};
use crate::trainings::{Training, TrainingRules};
use crate::{LoadError, Rules, Sim};

const FORMAT: &str = "slagfall-progress";

/// The form of the file around the record: the header and the section. Its own number, so that
/// raising the one of run saves does not void what the player has.
const FILE_VERSION: u32 = 1;

/// Raise this when the record changes shape or meaning, and then add a step that reads the one
/// before. A new upgrade does not need it, but a new field does, or a build without it would take
/// the file for a damaged one. Only until the first build that has lasting upgrades on may fields
/// still be added to version 1, because no player has such a file before that.
const VERSION: u32 = 1;

/// More than anyone can earn, and few enough to add up.
const MOST: u32 = 1_000_000;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Record {
    /// The version of each upgrade the player has picked. A name that this build does not know,
    /// or a version that it does not have, stays here for one that does.
    upgrades: BTreeMap<String, u32>,
    /// The number of the last run that gave a pick.
    runs: u32,
    /// How many of the last runs that counted were won, back to the last that was not.
    wins_in_a_row: u32,
    /// How many of the runs that counted were not won.
    #[serde(default)]
    losses: u32,
    /// The danger of the last run that counted.
    danger: u32,
    /// The names of the trainings of that run, in the order in which Handover notes pass them on.
    /// One that this build does not know stays here.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    trainings: Vec<String>,
    /// Somebody who was alive at the end of that run, for Familiar face.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    face: Option<Face>,
    /// Runs whose pick the player has not made yet, the oldest first.
    owed: Vec<Owed>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Owed {
    run: u32,
    seed: u64,
    /// The name of a `Cause`. One that this build does not know stays here, and fits nothing.
    cause: String,
    /// Whether it had a training. Without one, Handover notes are not offered.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    trained: bool,
    /// Whether anybody with a name was alive at its end. Otherwise Familiar face is not offered.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    named: bool,
    /// Whether the player had lost often enough by then. Otherwise Grace period is not offered.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    lost_often: bool,
}

/// What decides what can be offered after a run.
#[derive(Clone, Copy, Debug)]
struct Had {
    trained: bool,
    named: bool,
    lost_often: bool,
}

impl Had {
    /// Whether `other` had all of this too.
    fn within(self, other: Self) -> bool {
        self.trained <= other.trained
            && self.named <= other.named
            && self.lost_often <= other.lost_often
    }
}

impl Owed {
    fn had(&self) -> Had {
        Had {
            trained: self.trained,
            named: self.named,
            lost_often: self.lost_often,
        }
    }
}

impl Record {
    /// As text, for a file. `build` names the build of the game, for a log.
    pub fn save(&self, build: &str) -> String {
        let mut out = Map::new();
        write(&mut out, "progress", VERSION, &(), self);
        with_header(FORMAT, FILE_VERSION, &Value::Object(out).to_string(), build)
    }

    pub fn load(text: &str) -> Result<Self, LoadError> {
        let (build, mut saved) = sections(FORMAT, FILE_VERSION, text)?;
        let result = read::<(), Self>(&mut saved, "progress", VERSION);
        let ((), record) = result.map_err(|why| why.naming_build(&build))?;
        nothing_left(&saved).map_err(|why| why.naming_build(&build))?;
        record.check().map_err(LoadError::Damaged)?;
        Ok(record)
    }

    fn check(&self) -> Result<(), String> {
        let versions = self.upgrades.values();
        ensure(
            versions.clone().all(|version| (1..=MOST).contains(version))
                && self.upgrades.len() <= 1000
                && self.runs <= MOST,
            "the upgrades",
        )?;
        ensure(
            self.wins_in_a_row <= self.runs
                && self.losses <= self.runs - self.wins_in_a_row
                && self.danger <= MOST
                && self.trainings.len() <= 1000,
            "the last runs",
        )?;
        ensure(
            self.owed.is_sorted_by(|one, next| one.run < next.run)
                && (self.owed.iter()).all(|owed| (1..=self.runs).contains(&owed.run))
                && self.owed.len() <= 1000,
            "the picks that wait",
        )
    }

    /// The version of each upgrade that counts in this build.
    fn upgrades(&self, rules: &LastingRules) -> BTreeMap<LastingUpgrade, u32> {
        let all = LastingUpgrade::ALL.into_iter();
        all.filter_map(|upgrade| {
            let version = self.version(upgrade).min(rules.versions(upgrade));
            (version > 0).then_some((upgrade, version))
        })
        .collect()
    }

    /// 0 if the player does not have it.
    fn version(&self, upgrade: LastingUpgrade) -> u32 {
        self.upgrades.get(&name(upgrade)).copied().unwrap_or(0)
    }

    /// What the next run starts with. Says what is wrong if the player may not choose this danger.
    /// Nothing while lasting upgrades are off.
    pub fn carry(&self, rules: &Rules, danger: u32) -> Result<Carried, String> {
        let Some(own) = &rules.lasting else {
            return Ok(Carried::default());
        };
        let carried = Carried {
            run: Some(self.runs + 1),
            upgrades: self.upgrades(own),
            danger,
            trainings: self.to_pass_on(rules),
            face: self.to_come_back(rules),
        };
        carried.check(rules, own)?;
        Ok(carried)
    }

    /// The trainings that the next run begins with. Those that it could not have are passed over.
    fn to_pass_on(&self, rules: &Rules) -> Vec<Training> {
        let notes = rules.lasting.as_ref().and_then(|own| {
            let version = self.upgrades(own).get(&LastingUpgrade::HandoverNotes)? - 1;
            own.handover_notes.get(version as usize)
        });
        let places = rules.trainings.as_ref().map_or(0, TrainingRules::most);
        let most = notes.map_or(0, |notes| places.min(notes.trainings as usize));
        let known = self.trainings.iter().filter_map(|name| known(name));
        let mut all: Vec<Training> = Vec::new();
        for one in known.filter(|one: &Training| one.can_be_had(rules)) {
            if !all.contains(&one) {
                all.push(one);
            }
        }
        all.truncate(most);
        all
    }

    /// Who is there again in the next run. Nobody if that one could not name them.
    fn to_come_back(&self, rules: &Rules) -> Option<Face> {
        let own = rules.lasting.as_ref()?;
        self.upgrades(own).get(&LastingUpgrade::FamiliarFace)?;
        self.face.filter(|face| face.can_come(rules))
    }

    /// Counts a run that is over, or one that the player gives up now, and returns whether that
    /// changed anything. The same run never counts twice, also when it is played again from a
    /// save. `rules` are those of the game now, because an update may have brought something new to
    /// pick since the run began.
    pub fn count(&mut self, rules: &Rules, sim: &Sim) -> bool {
        let Some((run, cause)) = sim.run_that_counts() else {
            return false;
        };
        if run <= self.runs || run > MOST {
            return false;
        }
        self.runs = run;
        self.danger = sim.danger();
        let mut trainings = sim.trainings_taken().to_vec();
        Random::for_handover(sim.seed).shuffle(&mut trainings);
        self.trainings = trainings.into_iter().map(name).collect();
        self.face = sim.survivor();
        if cause == Cause::Won {
            self.wins_in_a_row += 1;
        } else {
            self.wins_in_a_row = 0;
            self.losses += 1;
        }
        let enough = rules.lasting.as_ref().map(|own| own.grace_from_loss);
        let had = Had {
            trained: !self.trainings.is_empty(),
            named: self.face.is_some(),
            lost_often: enough.is_some_and(|enough| self.losses >= enough),
        };
        // A pick that could never offer anything would wait for good.
        if self.has_room(rules, had) {
            self.owed.push(Owed {
                run,
                seed: sim.seed,
                cause: name(cause),
                trained: had.trained,
                named: had.named,
                lost_often: had.lost_often,
            });
        }
        true
    }

    /// Whether enough is left to pick for one more run, after all that wait already. Some of those
    /// may only take what every run offers, so there must be enough for each kind of run alone.
    fn has_room(&self, rules: &Rules, had: Had) -> bool {
        let kinds = (0..8).map(|kind| Had {
            trained: kind & 1 > 0,
            named: kind & 2 > 0,
            lost_often: kind & 4 > 0,
        });
        kinds.filter(|&kind| had.within(kind)).all(|kind| {
            let open = self.open(rules, kind).into_iter();
            let left = open.map(|upgrade| versions(rules, upgrade) - self.version(upgrade));
            let waiting = self.waiting(rules).filter(|owed| owed.had().within(kind));
            waiting.count() < left.sum::<u32>() as usize
        })
    }

    /// The upgrades that have a version the player does not have yet, and that can be offered after
    /// a run that had this. Familiar face only helps while people have names.
    fn open(&self, rules: &Rules, had: Had) -> Vec<LastingUpgrade> {
        let all = LastingUpgrade::ALL.into_iter();
        let helps = |upgrade: &LastingUpgrade| match upgrade {
            LastingUpgrade::GracePeriod => had.lost_often,
            LastingUpgrade::HandoverNotes => had.trained,
            LastingUpgrade::FamiliarFace => had.named && rules.people.is_some(),
            _ => true,
        };
        all.filter(helps)
            .filter(|&upgrade| self.version(upgrade) < versions(rules, upgrade))
            .collect()
    }

    /// The picks that have something to offer. One without is passed over, so that it does not keep
    /// those after it from the player.
    fn waiting(&self, rules: &Rules) -> impl Iterator<Item = &Owed> {
        let all = self.owed.iter();
        all.filter(|owed| !self.open(rules, owed.had()).is_empty())
    }

    /// The pick that waits for the player. It stays the same until they make it.
    fn offer(&self, rules: &Rules) -> Option<Offer> {
        let owed = self.waiting(rules).next()?;
        let mut open = self.open(rules, owed.had());
        let picked = self.upgrades.values().sum();
        Random::for_pick(owed.seed, picked).shuffle(&mut open);
        let cause: Option<Cause> = known(&owed.cause);
        let fits = |upgrade: LastingUpgrade| cause.and_then(Cause::fits) == Some(upgrade);
        // Keeps the order of the others.
        open.sort_by_key(|&upgrade| !fits(upgrade));
        open.truncate(rules.lasting.as_ref()?.most_choices as usize);
        let choice = |upgrade| Choice {
            upgrade,
            version: self.version(upgrade) + 1,
            fits: fits(upgrade),
        };
        Some(Offer {
            cause,
            choices: open.into_iter().map(choice).collect(),
        })
    }

    /// Takes one of the upgrades on offer, for every later run.
    pub fn pick(&mut self, rules: &Rules, upgrade: LastingUpgrade) -> Result<(), PickRefused> {
        let offer = self.offer(rules).ok_or(PickRefused::NoPickWaiting)?;
        let mut choices = offer.choices.iter();
        let choice = choices.find(|choice| choice.upgrade == upgrade);
        let choice = choice.ok_or(PickRefused::NotOffered)?;
        let version = choice.version;
        let run = self.waiting(rules).next().map_or(0, |owed| owed.run);
        self.upgrades.insert(name(upgrade), version);
        self.owed.retain(|owed| owed.run != run);
        Ok(())
    }

    /// `None` while lasting upgrades are off.
    pub fn view(&self, rules: &Rules) -> Option<RecordView> {
        let to_pass_on = self.to_pass_on(rules);
        let familiar_face = self.to_come_back(rules);
        let offer = self.offer(rules);
        let picks_waiting = self.waiting(rules).count() as u32;
        let rules = rules.lasting.as_ref()?;
        let upgrades = self.upgrades(rules);
        let most_danger = upgrades.values().sum();
        let harder = self.danger + 1;
        let suggested = self.wins_in_a_row >= rules.wins_before_harder && harder <= most_danger;
        Some(RecordView {
            most_danger,
            danger_steps: (1..=most_danger)
                .map(|danger| rules.danger.adds(danger))
                .collect(),
            suggested_danger: suggested.then_some(harder),
            upgrades,
            to_pass_on,
            familiar_face,
            picks_waiting,
            offer,
        })
    }
}

/// How many versions of an upgrade there are. None while lasting upgrades are off.
fn versions(rules: &Rules, upgrade: LastingUpgrade) -> u32 {
    let rules = rules.lasting.as_ref();
    rules.map_or(0, |rules| rules.versions(upgrade))
}

/// An upgrade, a cause or a training, as it stands in the file.
fn name(of: impl Serialize) -> String {
    let name = serde_json::to_value(of).expect("a name always serialises");
    name.as_str().expect("a name is a word").to_owned()
}

/// `None` if this build has no such thing.
fn known<T: DeserializeOwned>(name: &str) -> Option<T> {
    serde_json::from_value(name.into()).ok()
}
