//! The numbers in `game/data/charges.json`.

use serde::{Deserialize, Serialize};

use crate::chains::ChainRules;
use crate::rules::{MOST, in_range};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChargeRules {
    /// What a charge is made of.
    pub goods: String,
    /// How much of it one charge takes.
    pub goods_each: u32,
    /// How many times as fast a crew empties the pile it has blown open.
    pub gather_times: u32,
    /// A pile with less rare metal than this is not worth a charge, so the crew keeps it.
    pub least_rare_metal: u32,
    /// Whether crews take a charge only when the player sends them, and never by themselves while
    /// they shelter. Left out of saves while it is off, so that older ones still fit.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub only_ordered: bool,
}

impl ChargeRules {
    pub(crate) fn check(&self, chains: Option<&ChainRules>) -> Result<(), String> {
        let chains = chains.ok_or("chains.json must be on too")?;
        let goods = &self.goods;
        if !chains.pad.goods.contains(goods) {
            return Err(format!("the pad does not keep {goods}"));
        }
        // A crew would wait for ever at a place where a whole charge does not fit.
        let makers = chains.kinds.iter().map(|kind| &kind.work);
        let makers = makers.filter(|work| work.makes.goods == *goods);
        let room = makers.map(|work| work.holds).chain([chains.pad.holds]);
        in_range(
            "goods_each",
            self.goods_each,
            1,
            room.min().expect("the pad is there"),
        )?;
        in_range("gather_times", self.gather_times, 1, 100)?;
        in_range("least_rare_metal", self.least_rare_metal, 1, MOST)
    }
}
