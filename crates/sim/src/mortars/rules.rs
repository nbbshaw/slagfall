//! The numbers in `game/data/mortars.json`.

use serde::{Deserialize, Serialize};

use crate::MAP_SIZE;
use crate::buildings::BuildingKind;
use crate::chains::ChainRules;
use crate::rules::{MOST, in_range};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MortarRules {
    /// The player can build it like the kinds in `buildings.json`.
    pub building: BuildingKind,
    /// How long a crew works before it shoots, and to pack it up again.
    pub setup_seconds: u32,
    /// It aims at nothing closer to its middle than this.
    pub nearest: i32,
    /// From its middle.
    pub reach: i32,
    pub shot_every_seconds: u32,
    /// From the shot until the shell lands.
    pub flight_seconds: u32,
    /// What a shell takes off every enemy in its blast.
    pub damage: u32,
    pub blast_radius: i32,
    pub goods: String,
    /// How much of it one shell takes.
    pub goods_each: u32,
    /// How much of it fits into the mortar. Only a belt that ends there fills it.
    pub holds: u32,
}

impl MortarRules {
    /// `others` are the names of all other kinds of building, or `None` while buildings are off.
    pub(crate) fn check(
        &self,
        others: Option<Vec<&str>>,
        has_waves: bool,
        chains: Option<&ChainRules>,
    ) -> Result<(), String> {
        let others = others.ok_or("buildings.json must be on too")?;
        if !has_waves {
            return Err("waves.json must be on too, or there is nothing to shoot at".into());
        }
        let chains = chains.ok_or("chains.json must be on too")?;
        let goods = &self.goods;
        if chains
            .kinds
            .iter()
            .all(|kind| kind.work.makes.goods != *goods)
        {
            return Err(format!("no building makes {goods}"));
        }
        self.building.check()?;
        let name = self.building.name.as_str();
        if others.contains(&name) {
            return Err(format!("the kind {name} is given twice"));
        }
        in_range("setup_seconds", self.setup_seconds, 1, 3600)?;
        in_range("reach", self.reach, 1, MAP_SIZE)?;
        in_range("nearest", self.nearest, 0, self.reach)?;
        in_range("shot_every_seconds", self.shot_every_seconds, 1, 3600)?;
        in_range("flight_seconds", self.flight_seconds, 1, 60)?;
        in_range("damage", self.damage, 1, MOST)?;
        in_range("blast_radius", self.blast_radius, 1, MAP_SIZE)?;
        in_range("holds", self.holds, 1, MOST)?;
        in_range("goods_each", self.goods_each, 1, self.holds)
    }
}
