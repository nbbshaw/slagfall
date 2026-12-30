//! The numbers in `game/data/buildings.json`.

use serde::{Deserialize, Serialize};

use crate::rules::{MOST, in_range};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BuildingRules {
    /// How much of its ordinary metal an unharmed building gives back when it is removed. Rare
    /// metal never comes back, because what is left of it is the score.
    pub refund_percent: u32,
    /// The most that heights may differ under one building.
    pub steepest: i32,
    /// What the player can build. A kind that only stands there needs nothing but its numbers.
    pub kinds: Vec<BuildingKind>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BuildingKind {
    /// What orders and the snapshot call it, such as `watch_post`. Players never see it.
    pub name: String,
    /// In tiles, along x and along y.
    pub width: i32,
    pub depth: i32,
    pub price: Price,
    /// It is of no use for this long after it is placed.
    pub build_seconds: u32,
    pub health: u32,
    pub damage_per_size: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Price {
    pub metal: u32,
    pub rare_metal: u32,
}

impl BuildingRules {
    pub(crate) fn check(&self) -> Result<(), String> {
        in_range("refund_percent", self.refund_percent, 0, 100)?;
        in_range("steepest", self.steepest, 0, 65_535)?;
        in_range("the number of kinds", self.kinds.len(), 0, 100)?;
        for (index, kind) in self.kinds.iter().enumerate() {
            kind.check()
                .map_err(|why| format!("{}: {why}", kind.name))?;
            if self.kinds[..index]
                .iter()
                .any(|other| other.name == kind.name)
            {
                return Err(format!("the kind {} is given twice", kind.name));
            }
        }
        Ok(())
    }
}

impl BuildingKind {
    pub(crate) fn check(&self) -> Result<(), String> {
        let plain = |letter: char| letter.is_ascii_lowercase() || letter == '_';
        if self.name.is_empty() || !self.name.chars().all(plain) {
            return Err("the name of a kind must be small letters and _".into());
        }
        in_range("width", self.width, 1, 8)?;
        in_range("depth", self.depth, 1, 8)?;
        // A free building would let one order after another fill the map.
        in_range("price metal", self.price.metal, 1, MOST)?;
        in_range("price rare_metal", self.price.rare_metal, 0, MOST)?;
        in_range("build_seconds", self.build_seconds, 1, 3600)?;
        in_range("health", self.health, 1, MOST)?;
        in_range("damage_per_size", self.damage_per_size, 0, MOST)
    }
}
