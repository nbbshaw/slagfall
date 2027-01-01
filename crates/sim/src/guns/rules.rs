//! The numbers in `game/data/guns.json`.

use serde::{Deserialize, Serialize};

use crate::MAP_SIZE;
use crate::buildings::BuildingKind;
use crate::rules::{MOST, in_range};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GunRules {
    /// The player can build them like the kinds in `buildings.json`.
    pub guns: Vec<GunKind>,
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
    pub(crate) fn check(&self, others: Option<Vec<&str>>, has_targets: bool) -> Result<(), String> {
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
        Ok(())
    }
}
