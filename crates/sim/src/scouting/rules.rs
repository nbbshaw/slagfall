//! The numbers in `game/data/scouting.json`.

use serde::{Deserialize, Serialize};
use slagfall_planet::{REGION_SIZE, RegionKind};

use crate::rules::in_range;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScoutingRules {
    /// How many tiles far the ground around the pad is seen from the start.
    pub pad_sight: u32,
    pub crew_sight: CrewSight,
    /// How many tiles far a building keeps known ground in view, from its middle.
    pub building_sight: u32,
    /// The region is scouted once this share of it has been seen.
    pub goal_percent: u32,
    /// A crew stops before slag that nobody knew of when it set off.
    pub stops_for_slag: bool,
}

/// How many tiles far a crew sees as it walks, for each type of region. Every bend of a canyon
/// hides something, while a glass desert is open for miles.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CrewSight {
    pub glass_desert: u32,
    pub slag_sea: u32,
    pub fungus_forest: u32,
    pub polar_ice: u32,
    pub canyon: u32,
    pub megastructure: u32,
    pub caves: u32,
}

impl CrewSight {
    pub(crate) fn on(&self, kind: RegionKind) -> u32 {
        match kind {
            RegionKind::GlassDesert => self.glass_desert,
            RegionKind::SlagSea => self.slag_sea,
            RegionKind::FungusForest => self.fungus_forest,
            RegionKind::PolarIce => self.polar_ice,
            RegionKind::Canyon => self.canyon,
            RegionKind::Megastructure => self.megastructure,
            RegionKind::Caves => self.caves,
        }
    }
}

impl ScoutingRules {
    pub(crate) fn check(&self) -> Result<(), String> {
        let sight = &self.crew_sight;
        for (name, tiles) in [
            ("pad_sight", self.pad_sight),
            ("crew_sight glass_desert", sight.glass_desert),
            ("crew_sight slag_sea", sight.slag_sea),
            ("crew_sight fungus_forest", sight.fungus_forest),
            ("crew_sight polar_ice", sight.polar_ice),
            ("crew_sight canyon", sight.canyon),
            ("crew_sight megastructure", sight.megastructure),
            ("crew_sight caves", sight.caves),
        ] {
            in_range(name, tiles, 1, REGION_SIZE as u32)?;
        }
        // Lower than the others, because there can be thousands of buildings.
        in_range("building_sight", self.building_sight, 1, 16)?;
        in_range("goal_percent", self.goal_percent, 1, 100)
    }
}
