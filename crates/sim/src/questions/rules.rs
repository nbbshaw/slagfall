//! The numbers in `game/data/questions.json`.

use serde::{Deserialize, Serialize};

use crate::Rules;
use crate::questions::NEITHER;
use crate::rules::{MOST, in_range};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QuestionRules {
    pub house_vote: VoteRules,
    pub audit: AuditRules,
}

/// Two crews each propose a rule for the rest of the run.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VoteRules {
    /// Asked in the calm before this fall.
    pub fall: u32,
    pub rules: [HouseRule; 2],
}

/// What one crew proposes. These prices take the place of those in `shields.json` and
/// `crews.json`. How much more each further shield costs stays the same.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HouseRule {
    /// What the answer is called in messages.
    pub name: String,
    /// The id of the crew that proposes it.
    pub crew: u32,
    pub shield_metal_cost: u32,
    pub shield_rare_metal_cost: u32,
    pub treatment_cost: u32,
    /// For a crew that was home before calm began. Counts only while fetching is on.
    pub fetched_treatment_cost: u32,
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
}

impl QuestionRules {
    /// `all` holds the other files, because the falls and crews named here must exist.
    pub(crate) fn check(&self, all: &Rules) -> Result<(), String> {
        let (vote, audit) = (&self.house_vote, &self.audit);
        let falls = all.falls.count;
        // The run starts in the calm before fall 1, too soon for a question.
        in_range("house_vote fall", vote.fall, 2, falls)?;
        for rule in &vote.rules {
            let crews = all.crews.start.len() as u32;
            in_range("house_vote crew", rule.crew, 1, crews)?;
            // A shield that costs nothing would let one order after another fill the map.
            in_range("shield_metal_cost", rule.shield_metal_cost, 1, MOST)?;
            let rare_metal = rule.shield_rare_metal_cost;
            in_range("shield_rare_metal_cost", rare_metal, 0, MOST)?;
            in_range("treatment_cost", rule.treatment_cost, 0, MOST)?;
            let (fetched, usual) = (rule.fetched_treatment_cost, rule.treatment_cost);
            in_range("fetched_treatment_cost", fetched, 0, usual)?;
        }
        let [first, second] = &vote.rules;
        if first.name == second.name || vote.rules.iter().any(|rule| rule.name == NEITHER) {
            return Err(format!(
                "the two rules need names of their own, and not {NEITHER}"
            ));
        }
        in_range("audit fall", audit.fall, 2, falls)?;
        if audit.fall == vote.fall {
            return Err("the house_vote and the audit need a calm each".into());
        }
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
