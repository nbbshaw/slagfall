//! The numbers in `game/data/power.json`.

use serde::{Deserialize, Serialize};

use crate::buildings::BuildingKind;
use crate::rules::{MOST, in_range};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PowerRules {
    /// How many shields work without any generator.
    pub outpost_powers: u32,
    /// What shields lose while power is short, against what they lose otherwise.
    pub short_damage_percent: u32,
    /// The player can build them like the kinds in `buildings.json`.
    pub generators: Vec<GeneratorKind>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratorKind {
    pub building: BuildingKind,
    /// How many shields one of them keeps working.
    pub powers: u32,
}

impl PowerRules {
    /// `others` are the names of all other kinds of building, or `None` while buildings are off.
    pub(crate) fn check(&self, others: Option<Vec<&str>>) -> Result<(), String> {
        let mut names = others.ok_or("buildings.json must be on too")?;
        in_range("outpost_powers", self.outpost_powers, 0, MOST)?;
        in_range("short_damage_percent", self.short_damage_percent, 100, 1000)?;
        in_range("the number of generators", self.generators.len(), 0, 100)?;
        for kind in &self.generators {
            let name = kind.building.name.as_str();
            let named = |why: String| format!("{name}: {why}");
            kind.building.check().map_err(named)?;
            in_range("powers", kind.powers, 1, MOST).map_err(named)?;
            if names.contains(&name) {
                return Err(format!("the kind {name} is given twice"));
            }
            names.push(name);
        }
        Ok(())
    }
}
