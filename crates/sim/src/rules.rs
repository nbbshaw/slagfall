//! The numbers that shape the game, read from content files in `game/data/`. Each feature has
//! its own file, and its own `rules.rs` that says what the numbers mean.
//!
//! Distances are in position units. "Per size" numbers are multiplied by the size of the slag.

use std::fmt::Display;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::clock::PhaseRules;
use crate::crews::CrewRules;
use crate::falls::FallRules;
use crate::pad::PadRules;
use crate::salvage::SalvageRules;
use crate::shields::ShieldRules;

/// Each field is the content file of the same name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rules {
    pub phases: PhaseRules,
    pub falls: FallRules,
    pub pad: PadRules,
    pub shields: ShieldRules,
    pub crews: CrewRules,
    pub salvage: SalvageRules,
}

/// Large enough for any sensible rule. With the tighter limits below, no sum can overflow:
/// even gathering everything from the heaviest falls gives about 1.1 billion metal.
pub(crate) const MOST: u32 = 10_000;

impl Rules {
    /// The content files, without `.json`.
    pub const FILES: [&str; 6] = ["phases", "falls", "pad", "shields", "crews", "salvage"];

    /// Puts the rules together from the content files. `read` gives the text of the file with
    /// this name. A file with `"on": false` is left out, which switches off a feature that the
    /// game can do without.
    pub fn from_files(read: impl Fn(&str) -> String) -> Result<Self, String> {
        let mut files = Map::new();
        for name in Self::FILES {
            let mut content: Map<String, Value> = serde_json::from_str(&read(name))
                .map_err(|error| format!("{name}.json: {error}"))?;
            match content.remove("on") {
                None | Some(Value::Bool(true)) => {
                    files.insert(name.to_owned(), content.into());
                }
                Some(Value::Bool(false)) => {}
                Some(_) => return Err(format!("{name}.json: on must be true or false")),
            }
        }
        Self::from_value(Value::Object(files))
    }

    /// Reads all the rules from one text, as a recording holds them.
    pub fn from_json(text: &str) -> Result<Self, String> {
        Self::from_value(serde_json::from_str(text).map_err(|error| error.to_string())?)
    }

    fn from_value(value: Value) -> Result<Self, String> {
        let rules: Self = serde_json::from_value(value).map_err(|error| error.to_string())?;
        rules.check()?;
        Ok(rules)
    }

    pub(crate) fn check(&self) -> Result<(), String> {
        self.phases.check()?;
        self.falls.check()?;
        self.pad.check()?;
        self.shields.check()?;
        self.crews.check()?;
        self.salvage.check()
    }
}

pub(crate) fn in_range<T: PartialOrd + Display>(
    name: &str,
    value: T,
    low: T,
    high: T,
) -> Result<(), String> {
    if value < low || value > high {
        return Err(format!(
            "{name} is {value}, but must be from {low} to {high}"
        ));
    }
    Ok(())
}
