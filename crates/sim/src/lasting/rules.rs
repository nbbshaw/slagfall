//! The numbers in `game/data/lasting.json`.

use serde::{Deserialize, Serialize};

use super::LastingUpgrade;
use crate::rules::{MOST, in_range};

/// Each upgrade has a list with one entry for each version of it, so the length of the list says
/// how often it can be picked. An upgrade with an empty list is never offered.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LastingRules {
    /// A run that is lost before this fall gives no pick.
    pub losses_count_from_fall: u32,
    /// Nor does a run that the player gives up before this one.
    pub giving_up_counts_from_fall: u32,
    /// How many upgrades a pick offers, while there are enough left.
    pub most_choices: u32,
    /// After this many wins in a row the game suggests one step of danger more.
    pub wins_before_harder: u32,
    pub causes: CauseRules,
    pub grace_period: Vec<GraceRules>,
    pub longer_form: Vec<LongerFormRules>,
    pub lost_property: Vec<PropertyRules>,
}

/// When something counts as what cost the run.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CauseRules {
    /// This many crews down at the end.
    pub crews_down: u32,
    /// The pad was damaged for this long, with too little metal to repair it.
    pub no_metal_seconds: u32,
    /// The last hit was slag at least this large.
    pub big_hit_size: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GraceRules {
    /// What the pad is left with, of its full health.
    pub health_percent: u32,
    /// For how long nothing harms it afterwards.
    pub spared_seconds: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LongerFormRules {
    /// Added to the choices on a training card.
    pub more_choices: u32,
}

/// Never any rare metal, because that is the score.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PropertyRules {
    pub metal: u32,
    /// How far from the pad it lies. Closer only on land where no crew can get that far.
    pub least_tiles_away: u32,
    /// What is left of it goes away as the salvage of this fall ends.
    pub gone_after_fall: u32,
}

impl LastingRules {
    pub(crate) fn check(&self) -> Result<(), String> {
        in_range(
            "losses_count_from_fall",
            self.losses_count_from_fall,
            1,
            100,
        )?;
        in_range(
            "giving_up_counts_from_fall",
            self.giving_up_counts_from_fall,
            1,
            100,
        )?;
        in_range("most_choices", self.most_choices, 1, 10)?;
        in_range("wins_before_harder", self.wins_before_harder, 1, 100)?;
        in_range("crews_down", self.causes.crews_down, 1, 100)?;
        in_range("no_metal_seconds", self.causes.no_metal_seconds, 1, 3600)?;
        in_range("big_hit_size", self.causes.big_hit_size, 1, 100)?;
        for upgrade in LastingUpgrade::ALL {
            in_range("the versions of an upgrade", self.versions(upgrade), 0, 10)?;
        }
        for grace in &self.grace_period {
            in_range("health_percent", grace.health_percent, 1, 100)?;
            in_range("spared_seconds", grace.spared_seconds, 1, 3600)?;
        }
        for form in &self.longer_form {
            in_range("more_choices", form.more_choices, 1, 10)?;
        }
        for property in &self.lost_property {
            in_range("lost property metal", property.metal, 1, MOST)?;
            in_range("least_tiles_away", property.least_tiles_away, 0, 64)?;
            in_range("gone_after_fall", property.gone_after_fall, 1, 100)?;
        }
        Ok(())
    }

    /// How many versions of this upgrade there are.
    pub(super) fn versions(&self, upgrade: LastingUpgrade) -> u32 {
        let versions = match upgrade {
            LastingUpgrade::GracePeriod => self.grace_period.len(),
            LastingUpgrade::LongerForm => self.longer_form.len(),
            LastingUpgrade::LostProperty => self.lost_property.len(),
        };
        versions as u32
    }
}
