//! The numbers in `game/data/masts.json`.

use serde::{Deserialize, Serialize};

use crate::buildings::BuildingKind;
use crate::falls::RoughRules;
use crate::rules::in_range;
use crate::{MAP_SIZE, STEPS_PER_SECOND};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MastRules {
    /// The player can build them like the kinds in `buildings.json`.
    pub masts: Vec<MastKind>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MastKind {
    pub building: BuildingKind,
    /// From its middle to the middle of a rough area.
    pub reach: i32,
    /// How long before its slag lands a zone in reach shows exactly. Takes the place of the
    /// number of the same name in `falls.json`, which is for all other zones.
    pub exact_seconds: u32,
    /// Whether it then also tells the very spot where the slag comes down.
    pub shows_spot: bool,
    /// Whether it then also tells the real size of the slag.
    pub shows_size: bool,
}

impl MastKind {
    pub(crate) fn exact_steps(&self) -> u32 {
        self.exact_seconds * STEPS_PER_SECOND
    }
}

impl MastRules {
    /// `others` are the names of all other kinds of building, or `None` while buildings are off.
    pub(crate) fn check(
        &self,
        others: Option<Vec<&str>>,
        rough: Option<&RoughRules>,
    ) -> Result<(), String> {
        let mut names = others.ok_or("buildings.json must be on too")?;
        let rough = rough.ok_or("rough in falls.json must be on too, or every zone is exact")?;
        in_range("the number of masts", self.masts.len(), 1, 100)?;
        for kind in &self.masts {
            let name = kind.building.name.as_str();
            let named = |why: String| format!("{name}: {why}");
            kind.building.check().map_err(named)?;
            in_range("reach", kind.reach, 1, MAP_SIZE).map_err(named)?;
            // The falls may be out of range themselves, as in an edited save.
            let sooner = rough.exact_seconds.saturating_add(1);
            in_range("exact_seconds", kind.exact_seconds, sooner, 1001).map_err(named)?;
            if names.contains(&name) {
                return Err(format!("the kind {name} is given twice"));
            }
            names.push(name);
        }
        Ok(())
    }
}
