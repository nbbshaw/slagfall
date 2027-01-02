//! The numbers in `game/data/trainings.json`.

use serde::{Deserialize, Serialize};

use super::Training;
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
    /// How long before a piece lands crews leave its zone.
    pub seconds_before: u32,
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
            // Earlier, and crews would know more than the player.
            let most = rough.map_or(1000, |rough| rough.exact_seconds);
            in_range("drill seconds_before", drill.seconds_before, 1, most)?;
        }
        Ok(())
    }

    /// The most trainings in one run.
    pub(super) fn most(&self) -> usize {
        self.rare_metal.len()
    }

    pub(super) fn has(&self, training: Training, rough: Option<&RoughRules>) -> bool {
        match training {
            Training::Rally => self.rally.is_some(),
            Training::EvacuationDrill => self.evacuation_drill.is_some() && rough.is_some(),
        }
    }
}
