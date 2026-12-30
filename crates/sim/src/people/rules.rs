//! The numbers in `game/data/people.json`.

use serde::{Deserialize, Serialize};

use crate::rules::in_range;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PeopleRules {
    pub crew_size: u32,
    /// How many moments a person keeps.
    pub most_moments: usize,
    // How long each list of words in `game/text/people.csv` is. A list may grow at its end, but
    // never changes order, because people are kept as numbers in it.
    pub given_names: u32,
    pub family_names: u32,
    pub jobs: u32,
    pub reasons: u32,
    pub habits: u32,
}

impl PeopleRules {
    pub(crate) fn check(&self) -> Result<(), String> {
        in_range("crew_size", self.crew_size, 1, 10)?;
        in_range("most_moments", self.most_moments, 1, 10)?;
        for (name, length) in [
            ("given_names", self.given_names),
            ("family_names", self.family_names),
            ("jobs", self.jobs),
            ("reasons", self.reasons),
            ("habits", self.habits),
        ] {
            in_range(name, length, 1, 1000)?;
        }
        Ok(())
    }
}
