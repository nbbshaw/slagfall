//! The numbers in `game/data/machines.json`.

use serde::{Deserialize, Serialize};

use crate::MAP_SIZE;
use crate::rules::{MOST, in_range};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MachineRules {
    /// How long a crew takes to break a site, in one visit.
    pub break_seconds: u32,
    /// How long each of the two visits takes that turn a site to the player's side.
    pub turn_seconds: u32,
    /// Slag that comes down this near to a site hits it.
    pub hit_radius: i32,
    /// A depot, a guard post or a repair bay.
    pub small_site: SiteRules,
    pub factory: SiteRules,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SiteRules {
    pub health: u32,
    pub damage_per_size: u32,
    /// What a crew brings back from breaking it. Slag that breaks it gives nothing.
    pub metal: u32,
    pub rare_metal: u32,
}

impl MachineRules {
    pub(crate) fn check(&self) -> Result<(), String> {
        in_range("break_seconds", self.break_seconds, 1, 3600)?;
        in_range("turn_seconds", self.turn_seconds, 1, 3600)?;
        in_range("hit_radius", self.hit_radius, 0, 2 * MAP_SIZE)?;
        for (name, site) in [("small_site", &self.small_site), ("factory", &self.factory)] {
            site.check().map_err(|why| format!("{name}: {why}"))?;
        }
        Ok(())
    }
}

impl SiteRules {
    fn check(&self) -> Result<(), String> {
        in_range("health", self.health, 1, MOST)?;
        in_range("damage_per_size", self.damage_per_size, 0, MOST)?;
        in_range("metal", self.metal, 0, MOST)?;
        in_range("rare_metal", self.rare_metal, 0, MOST)
    }
}
