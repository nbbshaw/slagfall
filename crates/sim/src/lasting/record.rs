//! What is kept between runs, in a file of its own.
//!
//! It holds only what the player has earned, by name, and nothing of what it does. So neither a
//! change to the rules nor a new build ever voids it. `Record::save` has the same form as the
//! save of a run.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::{Carried, Cause, Choice, LastingRules, LastingUpgrade, Offer, PickRefused, RecordView};
use crate::random::Random;
use crate::save::{ensure, nothing_left, read, sections, with_header, write};
use crate::{LoadError, Rules, Sim};

const FORMAT: &str = "slagfall-progress";

/// The form of the file around the record: the header and the section. Its own number, so that
/// raising the one of run saves does not void what the player has.
const FILE_VERSION: u32 = 1;

/// Raise this when the record changes shape or meaning, and then add a step that reads the one
/// before. A new upgrade does not need it.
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
    /// The danger of the last run that counted.
    danger: u32,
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
            self.wins_in_a_row <= self.runs && self.danger <= MOST,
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
        let Some(rules) = &rules.lasting else {
            return Ok(Carried::default());
        };
        let carried = Carried {
            run: Some(self.runs + 1),
            upgrades: self.upgrades(rules),
            danger,
        };
        carried.check(rules)?;
        Ok(carried)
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
        self.wins_in_a_row = match cause {
            Cause::Won => self.wins_in_a_row + 1,
            _ => 0,
        };
        let left = rules.lasting.as_ref().map_or(0, |rules| {
            let all = self.open(rules).into_iter();
            all.map(|upgrade| rules.versions(upgrade) - self.version(upgrade))
                .sum()
        });
        // A pick that could never offer anything would wait for good.
        if self.owed.len() < left as usize {
            self.owed.push(Owed {
                run,
                seed: sim.seed,
                cause: name(cause),
            });
        }
        true
    }

    /// The upgrades that have a version the player does not have yet.
    fn open(&self, rules: &LastingRules) -> Vec<LastingUpgrade> {
        let all = LastingUpgrade::ALL.into_iter();
        all.filter(|&upgrade| self.version(upgrade) < rules.versions(upgrade))
            .collect()
    }

    /// The pick that waits for the player. It stays the same until they make it.
    fn offer(&self, rules: &LastingRules) -> Option<Offer> {
        let owed = self.owed.first()?;
        let mut open = self.open(rules);
        let picked = self.upgrades.values().sum();
        Random::for_pick(owed.seed, picked).shuffle(&mut open);
        let cause: Option<Cause> = serde_json::from_value(owed.cause.as_str().into()).ok();
        let fits = |upgrade: LastingUpgrade| cause.and_then(Cause::fits) == Some(upgrade);
        // Keeps the order of the others.
        open.sort_by_key(|&upgrade| !fits(upgrade));
        open.truncate(rules.most_choices as usize);
        let choice = |upgrade| Choice {
            upgrade,
            version: self.version(upgrade) + 1,
            fits: fits(upgrade),
        };
        (!open.is_empty()).then(|| Offer {
            cause,
            choices: open.into_iter().map(choice).collect(),
        })
    }

    /// Takes one of the upgrades on offer, for every later run.
    pub fn pick(&mut self, rules: &Rules, upgrade: LastingUpgrade) -> Result<(), PickRefused> {
        let rules = rules.lasting.as_ref();
        let offer = rules.and_then(|rules| self.offer(rules));
        let offer = offer.ok_or(PickRefused::NoPickWaiting)?;
        let mut choices = offer.choices.iter();
        let choice = choices.find(|choice| choice.upgrade == upgrade);
        let choice = choice.ok_or(PickRefused::NotOffered)?;
        self.upgrades.insert(name(upgrade), choice.version);
        self.owed.remove(0);
        Ok(())
    }

    /// `None` while lasting upgrades are off.
    pub fn view(&self, rules: &Rules) -> Option<RecordView> {
        let rules = rules.lasting.as_ref()?;
        let upgrades = self.upgrades(rules);
        let offer = self.offer(rules);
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
            picks_waiting: offer.as_ref().map_or(0, |_| self.owed.len() as u32),
            offer,
        })
    }
}

/// An upgrade or a cause, as it stands in the file.
fn name(of: impl Serialize) -> String {
    let name = serde_json::to_value(of).expect("a name always serialises");
    name.as_str().expect("a name is a word").to_owned()
}
