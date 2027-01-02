//! The numbers in `game/data/supply_orders.json`.

use serde::{Deserialize, Serialize};

use crate::chains::ChainRules;
use crate::rules::{MOST, in_range};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SupplyOrderRules {
    /// What every order takes from the outpost, all at once.
    pub goods: String,
    pub count: u32,
    /// What one brings if the player picks metal.
    pub metal: u32,
    /// The first order can be filled in the calm before this fall.
    pub first_fall: u32,
    /// How long before the end of the salvage a relief crew says that it is about to leave.
    pub warn_seconds: u32,
    /// What relief crews are called. No other crew has these names.
    pub names: Vec<String>,
}

impl SupplyOrderRules {
    /// `others` are the names of all crews that stay.
    pub(crate) fn check<'a>(
        &self,
        chains: Option<&ChainRules>,
        mut others: impl Iterator<Item = &'a String>,
    ) -> Result<(), String> {
        let chains = chains.ok_or("chains.json must be on too")?;
        chains.check_price_at_pad("an order", &self.goods, self.count)?;
        in_range("metal", self.metal, 1, MOST)?;
        in_range("first_fall", self.first_fall, 1, 100)?;
        in_range("warn_seconds", self.warn_seconds, 1, 3600)?;
        in_range("the number of names", self.names.len(), 1, 1000)?;
        match others.find(|name| self.names.contains(name)) {
            Some(name) => Err(format!("another crew is called {name} too")),
            None => Ok(()),
        }
    }
}
