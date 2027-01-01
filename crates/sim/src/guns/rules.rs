//! The numbers in `game/data/guns.json`.

use serde::{Deserialize, Deserializer, Serialize, de::Error};

use serde_json::Value;

use crate::MAP_SIZE;
use crate::buildings::BuildingKind;
use crate::chains::ChainRules;
use crate::rules::{MOST, in_range};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GunRules {
    /// The player can build them like the kinds in `buildings.json`.
    pub guns: Vec<GunKind>,
    /// `None` while guns are never loaded with goods.
    #[serde(
        default,
        deserialize_with = "if_on",
        skip_serializing_if = "Option::is_none"
    )]
    pub powder: Option<PowderRules>,
}

/// What every gun can be loaded with for a wave, so that it hits harder.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PowderRules {
    pub goods: String,
    /// How much of it one gun takes for one wave.
    pub goods_each: u32,
    /// What a loaded gun takes off with a shot, in percent of what it does without.
    pub damage_percent: u32,
}

/// Powder has a switch of its own, like a whole file.
fn if_on<'de, D: Deserializer<'de>>(from: D) -> Result<Option<PowderRules>, D::Error> {
    let mut content = Value::deserialize(from)?;
    let on = content.as_object_mut().and_then(|all| all.remove("on"));
    let rules = match on {
        None | Some(Value::Bool(true)) => serde_json::from_value(content),
        Some(Value::Bool(false)) => Ok(None),
        Some(_) => return Err(D::Error::custom("on must be true or false")),
    };
    rules.map_err(D::Error::custom)
}

impl PowderRules {
    fn check(&self, chains: Option<&ChainRules>) -> Result<(), String> {
        let chains = chains.ok_or("chains.json must be on too")?;
        let goods = &self.goods;
        if !chains.pad.goods.contains(goods) {
            return Err(format!("the pad does not keep {goods}"));
        }
        in_range("goods_each", self.goods_each, 1, chains.pad.holds)?;
        in_range("damage_percent", self.damage_percent, 101, 1_000)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GunKind {
    pub building: BuildingKind,
    /// How long a crew works before it shoots, and to pack it up again.
    pub setup_seconds: u32,
    /// From its middle.
    pub reach: i32,
    /// What it takes off the nearest enemy, with one shot each second.
    pub damage_per_second: u32,
}

impl GunRules {
    /// `others` are the names of all other kinds of building, or `None` while buildings are off.
    pub(crate) fn check(
        &self,
        others: Option<Vec<&str>>,
        has_targets: bool,
        chains: Option<&ChainRules>,
    ) -> Result<(), String> {
        let mut names = others.ok_or("buildings.json must be on too")?;
        if !has_targets {
            return Err(
                "waves.json or hive.json must be on too, or there is nothing to shoot at".into(),
            );
        }
        in_range("the number of guns", self.guns.len(), 1, 100)?;
        for kind in &self.guns {
            let name = kind.building.name.as_str();
            let named = |why: String| format!("{name}: {why}");
            kind.building.check().map_err(named)?;
            in_range("setup_seconds", kind.setup_seconds, 1, 3600).map_err(named)?;
            in_range("reach", kind.reach, 1, MAP_SIZE).map_err(named)?;
            in_range("damage_per_second", kind.damage_per_second, 1, MOST).map_err(named)?;
            if names.contains(&name) {
                return Err(format!("the kind {name} is given twice"));
            }
            names.push(name);
        }
        let powder = self.powder.as_ref();
        powder.map_or(Ok(()), |powder| {
            let named = |why: String| format!("powder: {why}");
            powder.check(chains).map_err(named)
        })
    }
}
