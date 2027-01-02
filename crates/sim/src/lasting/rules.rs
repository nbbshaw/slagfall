//! The numbers in `game/data/lasting.json`.

use serde::{Deserialize, Serialize};

use super::{DangerView, LastingUpgrade};
use crate::Rules;
use crate::rules::{MOST_FROM_DANGER, in_range};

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
    /// Grace period is offered only from this lost run on.
    pub grace_from_loss: u32,
    /// After this many wins in a row the game suggests one step of danger more.
    pub wins_before_harder: u32,
    pub danger: DangerRules,
    pub causes: CauseRules,
    pub checked_twice: Vec<CheckedRules>,
    pub familiar_face: Vec<FaceRules>,
    pub grace_period: Vec<GraceRules>,
    pub handover_notes: Vec<HandoverRules>,
    pub longer_form: Vec<LongerFormRules>,
    pub lost_property: Vec<PropertyRules>,
}

/// What each step of danger adds.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DangerRules {
    /// To how many enemies come in a wave, or with other kinds, to what it is worth.
    pub waves_percent: u32,
    /// To the rare metal in slag.
    pub rare_metal_percent: u32,
    /// Only every so many steps, each fall has one slag more.
    pub steps_for_slag: u32,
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

/// The player always learns the very spot.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CheckedRules {
    /// Whether they learn the real size too, except in a shower.
    pub shows_size: bool,
}

/// Needs named people.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FaceRules {
    /// The name of a first step for crews, which the crew of whoever comes back has for free.
    pub part: String,
    /// How fast that crew gathers, builds and repairs, against a crew of the start.
    pub work_percent: u32,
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
pub struct HandoverRules {
    /// How many trainings of the last run the next one begins with. They count towards the most
    /// that a run can have.
    pub trainings: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LongerFormRules {
    /// Added to the choices on a training card.
    pub more_choices: u32,
    /// Whether the first training that the player buys in a run costs nothing. One that Handover
    /// notes brought was not bought.
    pub first_free: bool,
}

/// While guns are off it brings nothing.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PropertyRules {
    /// The name of the gun that lies there, packed up.
    pub gun: String,
    /// How far from the pad it lies. Closer only on land where no crew can get that far.
    pub least_tiles_away: u32,
    /// It goes away as the salvage of this fall ends.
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
        in_range("waves_percent", self.danger.waves_percent, 0, 100)?;
        in_range("rare_metal_percent", self.danger.rare_metal_percent, 0, 100)?;
        in_range("steps_for_slag", self.danger.steps_for_slag, 1, 100)?;
        in_range("crews_down", self.causes.crews_down, 1, 100)?;
        in_range("no_metal_seconds", self.causes.no_metal_seconds, 1, 3600)?;
        in_range("big_hit_size", self.causes.big_hit_size, 1, 100)?;
        in_range("grace_from_loss", self.grace_from_loss, 0, 100)?;
        for upgrade in LastingUpgrade::ALL {
            in_range("the versions of an upgrade", self.versions(upgrade), 0, 10)?;
        }
        for grace in &self.grace_period {
            in_range("health_percent", grace.health_percent, 1, 100)?;
            in_range("spared_seconds", grace.spared_seconds, 1, 3600)?;
        }
        for notes in &self.handover_notes {
            in_range("handover trainings", notes.trainings, 1, 10)?;
        }
        for form in &self.longer_form {
            in_range("more_choices", form.more_choices, 1, 10)?;
        }
        for property in &self.lost_property {
            in_range("least_tiles_away", property.least_tiles_away, 0, 64)?;
            in_range("gone_after_fall", property.gone_after_fall, 1, 100)?;
        }
        Ok(())
    }

    /// `all` holds the other files, because a run with the most danger has to fit them too.
    pub(crate) fn check_danger(&self, all: &Rules) -> Result<(), String> {
        for face in &self.familiar_face {
            face.check(all)?;
        }
        for property in &self.lost_property {
            property.check(all)?;
        }
        let most = LastingUpgrade::ALL.map(|upgrade| self.versions(upgrade));
        let adds = self.danger.adds(most.iter().sum());
        let more = adds.waves_percent.max(adds.rare_metal_percent);
        in_range("percent at the most danger", more, 0, MOST_FROM_DANGER)?;
        let mut rules = all.clone();
        rules.lasting = None;
        rules.face(adds);
        rules
            .check()
            .map_err(|why| format!("at the most danger: {why}"))
    }

    /// How many versions of this upgrade there are.
    pub(super) fn versions(&self, upgrade: LastingUpgrade) -> u32 {
        let versions = match upgrade {
            LastingUpgrade::CheckedTwice => self.checked_twice.len(),
            LastingUpgrade::FamiliarFace => self.familiar_face.len(),
            LastingUpgrade::GracePeriod => self.grace_period.len(),
            LastingUpgrade::HandoverNotes => self.handover_notes.len(),
            LastingUpgrade::LongerForm => self.longer_form.len(),
            LastingUpgrade::LostProperty => self.lost_property.len(),
        };
        versions as u32
    }
}

impl DangerRules {
    /// What this many steps add together.
    pub(super) fn adds(&self, steps: u32) -> DangerView {
        DangerView {
            waves_percent: self.waves_percent.saturating_mul(steps),
            rare_metal_percent: self.rare_metal_percent.saturating_mul(steps),
            slag: steps / self.steps_for_slag.max(1),
        }
    }
}

impl Rules {
    /// Puts what this danger adds in the places that the other features look at, so none of them
    /// has to know about it. Doing it again changes nothing.
    pub(crate) fn face_danger(&mut self, danger: u32) {
        let adds = self.lasting.as_ref().map(|rules| rules.danger.adds(danger));
        self.face(adds.unwrap_or_default());
    }

    fn face(&mut self, adds: DangerView) {
        self.falls.danger_slag = adds.slag;
        self.salvage.danger_rare_metal_percent = adds.rare_metal_percent;
        if let Some(waves) = &mut self.waves {
            waves.danger_percent = adds.waves_percent;
        }
    }
}
