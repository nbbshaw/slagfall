//! The numbers in `game/data/settled.json`.

use serde::{Deserialize, Serialize};

use crate::rules::{MOST, in_range};

/// What the administrator cares about most.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Priority {
    /// Sends more goods, and mends with less.
    Supply,
    /// Uses up part of its goods to grow.
    Grow,
    /// Saves metal for a bad fall. The safe one, for a player who never chooses.
    #[default]
    Fortify,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SettledRules {
    /// How long after the end of a fall the first belt is mended.
    pub mending_waits_seconds: u32,
    pub seconds_between_belts: u32,
    /// What may leave the pad as each fall begins, all kinds of goods added up. The priority
    /// sends some percentage of it.
    pub goods_sent_a_fall: u32,
    /// How fast a drill goes on once its deposit is empty, so that a colony never stops.
    pub empty_deposit_percent: u32,
    pub goods_a_growth_point: u32,
    /// A colony gets no more points than this from goods.
    pub most_growth_points: u32,
    pub supply: PriorityRules,
    pub grow: PriorityRules,
    pub fortify: PriorityRules,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PriorityRules {
    /// Of `goods_sent_a_fall`.
    pub goods_sent_percent: u32,
    /// The same, for goods that are used up to grow. They come out of what sending leaves.
    pub goods_grown_percent: u32,
    /// What the administrator can spend on mending after each fall.
    pub metal_a_fall: u32,
    /// Metal that is left as the next fall begins is saved until there is this much.
    pub metal_saved: u32,
}

impl SettledRules {
    pub(crate) fn of(&self, priority: Priority) -> &PriorityRules {
        match priority {
            Priority::Supply => &self.supply,
            Priority::Grow => &self.grow,
            Priority::Fortify => &self.fortify,
        }
    }

    /// The most metal that any priority saves.
    pub(crate) fn most_saved(&self) -> u32 {
        let all = [&self.supply, &self.grow, &self.fortify];
        all.map(|rules| rules.metal_saved)
            .into_iter()
            .max()
            .unwrap_or(0)
    }

    /// The goods that growing can use up in all.
    pub(crate) fn most_grown(&self) -> u32 {
        self.goods_a_growth_point * self.most_growth_points
    }

    pub(crate) fn check(&self) -> Result<(), String> {
        in_range("mending_waits_seconds", self.mending_waits_seconds, 0, 3600)?;
        in_range("seconds_between_belts", self.seconds_between_belts, 1, 3600)?;
        in_range("goods_sent_a_fall", self.goods_sent_a_fall, 0, MOST)?;
        in_range("empty_deposit_percent", self.empty_deposit_percent, 0, 100)?;
        in_range("goods_a_growth_point", self.goods_a_growth_point, 1, MOST)?;
        in_range("most_growth_points", self.most_growth_points, 0, MOST)?;
        for rules in [&self.supply, &self.grow, &self.fortify] {
            in_range("goods_sent_percent", rules.goods_sent_percent, 0, 1000)?;
            in_range("goods_grown_percent", rules.goods_grown_percent, 0, 1000)?;
            in_range("metal_a_fall", rules.metal_a_fall, 0, MOST)?;
            in_range("metal_saved", rules.metal_saved, 0, MOST)?;
        }
        Ok(())
    }
}
