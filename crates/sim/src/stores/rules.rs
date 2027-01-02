//! The numbers in `game/data/stores.json`.

use serde::{Deserialize, Serialize};

use crate::buildings::BuildingKind;
use crate::chains::ChainRules;
use crate::charges::ChargeRules;
use crate::rules::{MOST, in_range};
use crate::{MAP_SIZE, Rules};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StoreRules {
    /// The player can build them like the kinds in `buildings.json`.
    pub kinds: Vec<StoreKind>,
    /// What blows up with the building it lies in.
    pub explosion: ExplosionRules,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StoreKind {
    pub building: BuildingKind,
    /// What its shelves take.
    pub goods: Vec<String>,
    /// Of each.
    pub holds: u32,
    /// How far from its middle guns, and crews that shelter, take from it by themselves.
    pub reach: i32,
    /// Whether it gets only what the pad and the other buildings on the same workshop leave over.
    pub only_leftovers: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExplosionRules {
    pub goods: String,
    /// From the middle of the building, however much there was.
    pub radius: i32,
    /// What each piece of these goods takes off every crew and fighter outside a shelter, every enemy
    /// and shield, and every other building but storehouses, so that one never sets off the next.
    /// The pad takes no harm.
    pub damage_each: u32,
}

impl Rules {
    pub(crate) fn check_stores(&self) -> Result<(), String> {
        let Some(stores) = &self.stores else {
            return Ok(());
        };
        let mut names = self
            .building_names()
            .ok_or("buildings.json must be on too")?;
        let generators = self.power.iter().flat_map(|all| &all.generators);
        names.extend(generators.map(|kind| kind.building.name.as_str()));
        let guns = self.guns.iter().flat_map(|all| &all.guns);
        names.extend(guns.map(|kind| kind.building.name.as_str()));
        let chains = self.chains.as_ref().ok_or("chains.json must be on too")?;
        stores.check(names, chains, self.charges.as_ref())?;
        // A gun or a mortar that is whole must outlast an explosion beside it.
        let guns = self.guns.iter().flat_map(|all| &all.guns);
        let guns = guns.map(|gun| (gun.building.health, "gun"));
        let mortar = self.mortars.iter();
        let mortar = mortar.map(|rules| (rules.building.health, "mortar"));
        let weakest = guns.chain(mortar).min();
        let worst = stores.worst_explosion();
        match weakest {
            Some((health, what)) if worst >= health => Err(format!(
                "an explosion takes {worst}, which breaks a {what} with {health} health"
            )),
            _ => Ok(()),
        }
    }
}

impl StoreRules {
    /// What a full one takes off everything around it.
    fn worst_explosion(&self) -> u32 {
        let goods = &self.explosion.goods;
        let kinds = self.kinds.iter().filter(|kind| kind.goods.contains(goods));
        let most = kinds.map(|kind| kind.holds).max().unwrap_or(0);
        most * self.explosion.damage_each
    }

    /// `names` are those of all other kinds of building.
    fn check<'a>(
        &'a self,
        mut names: Vec<&'a str>,
        chains: &ChainRules,
        charges: Option<&ChargeRules>,
    ) -> Result<(), String> {
        in_range("the number of kinds", self.kinds.len(), 1, 100)?;
        for kind in &self.kinds {
            let name = kind.building.name.as_str();
            let named = |why: String| format!("{name}: {why}");
            kind.check(chains, charges).map_err(named)?;
            if names.contains(&name) {
                return Err(format!("the kind {name} is given twice"));
            }
            names.push(name);
        }
        let blast = &self.explosion;
        known(&blast.goods, chains)?;
        in_range("radius", blast.radius, 0, MAP_SIZE)?;
        in_range("damage_each", blast.damage_each, 0, MOST)
    }
}

impl StoreKind {
    fn check(&self, chains: &ChainRules, charges: Option<&ChargeRules>) -> Result<(), String> {
        self.building.check()?;
        in_range("the number of goods", self.goods.len(), 1, 100)?;
        for (index, name) in self.goods.iter().enumerate() {
            known(name, chains)?;
            if self.goods[..index].contains(name) {
                return Err(format!("it keeps {name} twice"));
            }
        }
        // A crew would wait for ever at a place where a whole charge does not fit.
        let charge = charges.filter(|charges| self.goods.contains(&charges.goods));
        let least = charge.map_or(1, |charges| charges.goods_each);
        in_range("holds", self.holds, least, MOST)?;
        in_range("reach", self.reach, 0, MAP_SIZE)
    }
}

fn known(goods: &String, chains: &ChainRules) -> Result<(), String> {
    if chains.goods.contains(goods) {
        Ok(())
    } else {
        Err(format!("there are no goods called {goods}"))
    }
}
