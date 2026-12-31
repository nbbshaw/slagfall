//! The numbers in `game/data/questions.json`.

use serde::{Deserialize, Serialize};

use crate::Rules;
use crate::rules::{MOST, in_range};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QuestionRules {
    pub audit: AuditRules,
}

/// A bet that nothing goes wrong for a few falls. The prize is a shield without rare metal.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AuditRules {
    /// Offered in the calm before this fall, which is the first that counts.
    pub fall: u32,
    /// How many falls in a row count.
    pub falls: u32,
    pub stake_metal: u32,
}

impl AuditRules {
    pub(crate) fn last_fall(&self) -> u32 {
        self.fall + self.falls - 1
    }

    /// Moves it forward in a run that would end too soon, so that a fall is left for the prize.
    pub(crate) fn fit_into(&mut self, falls: u32) {
        self.fall = self.fall.min(falls.saturating_sub(self.falls));
    }
}

impl QuestionRules {
    /// `all` holds the other files, because the falls named here must exist.
    pub(crate) fn check(&self, all: &Rules) -> Result<(), String> {
        let audit = &self.audit;
        let falls = all.last_fall();
        // The run starts in the calm before fall 1, too soon for a question.
        in_range("audit fall", audit.fall, 2, falls)?;
        in_range("audit falls", audit.falls, 1, falls)?;
        // After the last fall the prize would be worth nothing.
        in_range(
            "the last fall of the audit",
            audit.last_fall(),
            2,
            falls - 1,
        )?;
        in_range("stake_metal", audit.stake_metal, 1, MOST)
    }
}
