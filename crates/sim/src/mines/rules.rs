//! The numbers in `game/data/mines.json`.

use serde::{Deserialize, Serialize};

use crate::chains::ChainRules;
use crate::rules::{MOST, in_range};
use crate::waves::WaveRules;
use crate::{MAP_SIZE, STEPS_PER_SECOND};

/// The price can be goods, metal or both.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MineRules {
    pub metal: u32,
    pub goods: String,
    /// How much of it one mine takes. With 0, mines need no supply line.
    pub goods_each: u32,
    /// How long a crew works to bury one, or to dig one up.
    pub bury_seconds: u32,
    /// How many can lie ready at once.
    pub most: u32,
    /// What each enemy that the blast hurts loses.
    pub damage: u32,
    /// How many enemies one blast hurts, the nearest first. Without a limit, one mine would wreck
    /// all that a wall or a fighter held up, as soon as they walk on.
    pub hurts_most: u32,
    pub blast_radius: i32,
    /// How near an enemy must come to set one off.
    pub trigger_distance: i32,
    /// How near slag must land to set one off, whatever its size.
    pub slag_reach: i32,
    /// How far beside the way of a wave an order may be. The mine goes on the way itself.
    pub path_reach: i32,
}

impl MineRules {
    pub(crate) fn check(
        &self,
        waves: Option<&WaveRules>,
        chains: Option<&ChainRules>,
    ) -> Result<(), String> {
        let waves = waves.ok_or("waves.json must be on too")?;
        if self.goods_each > 0 {
            let chains = chains.ok_or("chains.json must be on too")?;
            let goods = &self.goods;
            if !chains.pad.goods.contains(goods) {
                return Err(format!("the pad does not keep {goods}"));
            }
            in_range("goods_each", self.goods_each, 1, chains.pad.holds)?;
        }
        in_range("metal", self.metal, 0, MOST)?;
        in_range("bury_seconds", self.bury_seconds, 1, 3600)?;
        in_range("most", self.most, 1, 100)?;
        in_range("damage", self.damage, 1, MOST)?;
        in_range("hurts_most", self.hurts_most, 1, MOST)?;
        in_range("blast_radius", self.blast_radius, 1, MAP_SIZE)?;
        // An enemy must not step over one.
        let step = waves.marcher.speed_per_second.div_ceil(STEPS_PER_SECOND) as i32;
        let trigger = self.trigger_distance;
        in_range("trigger_distance", trigger, step, self.blast_radius)?;
        in_range("slag_reach", self.slag_reach, 0, MAP_SIZE)?;
        in_range("path_reach", self.path_reach, 0, MAP_SIZE)
    }
}
