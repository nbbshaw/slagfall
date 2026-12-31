//! The numbers in `game/data/walls.json`.

use serde::{Deserialize, Serialize};

use crate::MAP_SIZE;
use crate::rules::{MOST, in_range};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WallRules {
    pub health: u32,
    /// How far from the middle of the pad walls stand, on each of the eight sides.
    pub distance: i32,
    /// The strength of a blast from beyond a wall. The wall takes off as much as it has health,
    /// and that share of the harm is gone for all that stands behind it.
    pub damage_per_size: u32,
    pub metal_per_second: u32,
    /// What a crew adds to a wall for each metal from the store.
    pub health_per_metal: u32,
    /// The same for metal straight out of cold slag, which it uses if any lies on that side.
    pub health_per_slag_metal: u32,
    /// How far from the middle of the pad that slag may lie.
    pub slag_reach: i32,
    /// Two walls that face each other across the pad trap a blast between them. Each such pair
    /// makes slag that lands inside the ring hit as if it were this many sizes larger.
    pub trapped_sizes: u32,
    /// Only walls with at least this much health do so, so what is left of an old one does not.
    pub traps_from_health: u32,
    /// What every wall loses as each calm begins, or once the wave of that calm is beaten.
    pub crumbles: u32,
    /// As each calm begins, tells the player which side the next fall leans to.
    pub tells_side: bool,
}

impl WallRules {
    pub(crate) fn check(&self) -> Result<(), String> {
        in_range("wall health", self.health, 1, MOST)?;
        in_range("wall distance", self.distance, 1, MAP_SIZE / 4)?;
        in_range("wall damage_per_size", self.damage_per_size, 0, MOST)?;
        in_range("health_per_metal", self.health_per_metal, 1, MOST)?;
        in_range("metal_per_second", self.metal_per_second, 1, MOST)?;
        in_range("health_per_slag_metal", self.health_per_slag_metal, 1, MOST)?;
        in_range("slag_reach", self.slag_reach, 0, MAP_SIZE)?;
        in_range("crumbles", self.crumbles, 0, MOST)?;
        in_range("traps_from_health", self.traps_from_health, 1, MOST)?;
        in_range("trapped_sizes", self.trapped_sizes, 0, 10)
    }
}
