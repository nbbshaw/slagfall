//! The numbers in `game/data/levels.json`.

use serde::{Deserialize, Serialize};

use super::Specialist;
use crate::STEPS_PER_SECOND;
use crate::chains::ChainRules;
use crate::rules::{MOST, if_on, in_range};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LevelRules {
    /// The price of each level after the first, in order.
    pub prices: Vec<LevelPrice>,
    /// Goods from the outpost that take the place of some of the metal. `None` while it is off.
    #[serde(
        default,
        deserialize_with = "if_on",
        skip_serializing_if = "Option::is_none"
    )]
    pub goods_discount: Option<GoodsDiscount>,
    pub gatherer: SpecialistRules,
    pub builder: SpecialistRules,
    /// What the crews of the levels are called, before the names of hired ones: see
    /// `Sim::crew_name`.
    pub names: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LevelPrice {
    pub metal: u32,
    pub rare_metal: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GoodsDiscount {
    pub goods: String,
    pub count: u32,
    /// What they take off the metal. Rare metal never gets cheaper.
    pub metal: u32,
}

/// How fast a specialist works, against a crew of the start.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpecialistRules {
    pub gather_percent: u32,
    /// For everything in `Task::is_building`. A second of work takes a whole number of steps, so
    /// only some numbers are kept exactly: 50, 100, 125, 200 and 250 are, and 150 becomes 167.
    pub build_percent: u32,
}

impl LevelRules {
    pub(crate) fn of(&self, specialist: Specialist) -> SpecialistRules {
        match specialist {
            Specialist::Gatherer => self.gatherer,
            Specialist::Builder => self.builder,
        }
    }

    pub(crate) fn check(&self, chains: Option<&ChainRules>) -> Result<(), String> {
        in_range("the number of prices", self.prices.len(), 1, 100)?;
        for price in &self.prices {
            in_range("metal", price.metal, 0, MOST)?;
            in_range("rare_metal", price.rare_metal, 0, MOST)?;
        }
        if let Some(GoodsDiscount {
            goods,
            count,
            metal,
        }) = &self.goods_discount
        {
            let least = self.prices.iter().map(|price| price.metal).min();
            in_range("metal of goods_discount", *metal, 1, least.unwrap_or(0))?;
            let chains = chains.ok_or("goods_discount needs chains.json to be on")?;
            chains.check_price_at_pad("goods_discount", goods, *count)?;
        }
        for rules in [self.gatherer, self.builder] {
            in_range("gather_percent", rules.gather_percent, 1, 1000)?;
            // At the most, every step is a second of work.
            let most = STEPS_PER_SECOND * 100;
            in_range("build_percent", rules.build_percent, 1, most)?;
        }
        in_range("the number of names", self.names.len(), 0, 1000)
    }
}
