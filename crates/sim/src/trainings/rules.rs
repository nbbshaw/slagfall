//! The numbers in `game/data/trainings.json`.

use serde::{Deserialize, Serialize};

use super::Training;
use crate::Rules;
use crate::chains::ChainRules;
use crate::falls::RoughRules;
use crate::rules::{MOST, in_range};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrainingRules {
    /// The calm before this fall brings the first card, and each later calm another.
    pub first_card_fall: u32,
    /// How many trainings are on a card, as long as there are that many left.
    pub choices: u32,
    /// The ordinary metal for each training.
    pub metal: u32,
    /// The rare metal for the first training, the second and so on. There are no more trainings
    /// in a run than prices here.
    pub rare_metal: Vec<u32>,
    /// Goods on the pad that can pay instead of the ordinary metal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instead_of_metal: Option<GoodsPrice>,
    /// Each training is never on a card if its numbers are left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rally: Option<RallyRules>,
    /// Never on a card either while landing zones are not rough at first. Without that, nobody is
    /// told when a piece lands.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evacuation_drill: Option<DrillRules>,
    /// Needs levels, whose rules say what a specialist can do.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub foreman_school: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_aid_course: Option<AidRules>,
    /// Needs guns, and lobbers, which are what guns usually can't reach. Without them it would not
    /// be worth its price.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub focus_fire: Option<FocusRules>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GoodsPrice {
    pub goods: String,
    pub count: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RallyRules {
    /// How fast crews walk during it, against their usual speed.
    pub speed_percent: u32,
    pub seconds: u32,
    /// How long they cannot walk after it.
    pub rest_seconds: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DrillRules {
    /// A crew leaves as late as it can and still be out this long before the piece lands.
    pub spare_seconds: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AidRules {
    /// What a crew has of its full health when it gets up.
    pub health_percent: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FocusRules {
    /// From how far ground guns hit the marked enemy, against their usual reach.
    pub reach_percent: u32,
}

impl TrainingRules {
    pub(crate) fn check(
        &self,
        chains: Option<&ChainRules>,
        rough: Option<&RoughRules>,
    ) -> Result<(), String> {
        // The first calm has no beginning that an event could tell.
        in_range("first_card_fall", self.first_card_fall, 2, 1000)?;
        in_range("choices", self.choices, 1, 10)?;
        in_range("metal", self.metal, 0, MOST)?;
        in_range("the length of rare_metal", self.rare_metal.len(), 1, 10)?;
        for &price in &self.rare_metal {
            in_range("rare_metal", price, 0, MOST)?;
        }
        if let Some(GoodsPrice { goods, count }) = &self.instead_of_metal {
            in_range("the count of instead_of_metal", *count, 1, MOST)?;
            if let Some(chains) = chains {
                if !chains.pad.goods.contains(goods) {
                    return Err(format!("the pad does not keep {goods}"));
                }
                in_range("the count of instead_of_metal", *count, 1, chains.pad.holds)?;
            }
        }
        if let Some(rally) = &self.rally {
            in_range("rally speed_percent", rally.speed_percent, 100, 1000)?;
            in_range("rally seconds", rally.seconds, 1, 3600)?;
            in_range("rally rest_seconds", rally.rest_seconds, 0, 3600)?;
        }
        if let Some(drill) = &self.evacuation_drill {
            let most = rough.map_or(1000, |rough| rough.exact_seconds);
            in_range("drill spare_seconds", drill.spare_seconds, 0, most)?;
        }
        if let Some(aid) = &self.first_aid_course {
            in_range("first aid health_percent", aid.health_percent, 1, 100)?;
        }
        if let Some(focus) = &self.focus_fire {
            in_range("focus reach_percent", focus.reach_percent, 100, 1000)?;
        }
        Ok(())
    }

    /// The most trainings in one run.
    pub(crate) fn most(&self) -> usize {
        self.rare_metal.len()
    }

    /// Whether it can be on a card in a run with these rules.
    pub(super) fn has(&self, training: Training, rules: &Rules) -> bool {
        match training {
            Training::Rally => self.rally.is_some(),
            Training::EvacuationDrill => {
                self.evacuation_drill.is_some() && rules.falls.rough.is_some()
            }
            Training::FirstAidCourse => self.first_aid_course.is_some(),
            Training::ForemanSchool => self.foreman_school && rules.levels.is_some(),
            Training::FocusFire => {
                self.focus_fire.is_some() && rules.guns.is_some() && rules.lobbers.is_some()
            }
        }
    }
}
