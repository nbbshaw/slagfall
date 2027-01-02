//! Levels of the command center. Each one that the player buys brings a crew, and the player
//! picks what that crew is good at. These crews are not hired, so they eat nothing.

mod messages;
mod rules;
#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

pub use messages::{
    LevelEvent, LevelGoodsView, LevelOrder, LevelPriceView, LevelsView, Specialist, SpecialistView,
};
pub use rules::{GoodsDiscount, LevelPrice, LevelRules, SpecialistRules};

use crate::crews::Task;
use crate::point::Point;
use crate::save::ensure;
use crate::sim::Sim;
use crate::{EventKind, GoodsPrice, Pay, Phase, RefusedReason, Rules};

/// Raise this when what a save holds of this feature changes shape.
pub(crate) const VERSION: u32 = 1;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Levels {
    /// One for each level after the first, in order.
    crews: Vec<LevelCrew>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct LevelCrew {
    crew: u32,
    specialist: Specialist,
}

impl Levels {
    /// `None` while the feature is off.
    pub(crate) fn new(rules: &Rules) -> Option<Self> {
        rules.levels.as_ref().map(|_| Self::default())
    }

    /// How many crews came with a level.
    pub(crate) fn crews(&self) -> usize {
        self.crews.len()
    }

    fn level(&self) -> u32 {
        self.crews.len() as u32 + 1
    }
}

impl Sim {
    /// The level of the command center, from 1. `None` while levels are off.
    pub(crate) fn command_level(&self) -> Option<u32> {
        self.levels.as_ref().map(Levels::level)
    }

    /// `None` for a crew that is as good at everything.
    pub(crate) fn specialist(&self, crew: u32) -> Option<Specialist> {
        let crews = &self.levels.as_ref()?.crews;
        let found = crews.iter().find(|one| one.crew == crew);
        let found = found.map(|one| one.specialist);
        found.or_else(|| self.schooled_as(crew))
    }

    fn specialist_rules(&self, crew: u32) -> Option<SpecialistRules> {
        Some(self.rules.levels.as_ref()?.of(self.specialist(crew)?))
    }

    /// How much this crew gathers in a second, against a crew of the start.
    pub(crate) fn gather_percent(&self, crew: u32) -> u32 {
        let rules = self.specialist_rules(crew);
        rules.map_or(100, |rules| rules.gather_percent) * self.familiar_percent(crew) / 100
    }

    /// How fast this crew does a task that counts as building, and 100 for any other.
    pub(crate) fn build_percent(&self, crew: u32, task: Task) -> u32 {
        if !task.is_building() {
            return 100;
        }
        let rules = self.specialist_rules(crew);
        rules.map_or(100, |rules| rules.build_percent) * self.familiar_percent(crew) / 100
    }

    fn price_of_level(&self) -> Option<LevelPrice> {
        let (rules, levels) = (self.rules.levels.as_ref()?, self.levels.as_ref()?);
        rules.prices.get(levels.crews.len()).copied()
    }

    fn goods_discount(&self) -> Option<&GoodsDiscount> {
        self.rules.levels.as_ref()?.goods_discount.as_ref()
    }

    pub(crate) fn order_level(&mut self, order: &LevelOrder) -> Result<(), RefusedReason> {
        let LevelOrder::BuyLevel { specialist, pay } = *order;
        if self.levels.is_none() {
            return Err(RefusedReason::SwitchedOff);
        }
        // Before the phase, because waiting for the next calm would not help.
        let LevelPrice {
            mut metal,
            rare_metal,
        } = self.price_of_level().ok_or(RefusedReason::TopLevel)?;
        let mut paid_goods = None;
        if pay == Pay::Goods {
            let discount = self.goods_discount().ok_or(RefusedReason::WrongGoods)?;
            metal -= discount.metal;
            paid_goods = Some(GoodsPrice {
                goods: discount.goods.clone(),
                count: discount.count,
            });
        }
        if self.clock.phase != Phase::Calm {
            return Err(RefusedReason::NotCalm);
        }
        if self.salvage.metal < metal {
            return Err(RefusedReason::NotEnoughMetal);
        }
        if self.salvage.rare_metal < rare_metal {
            return Err(RefusedReason::NotEnoughRareMetal);
        }
        // Last, because it takes the goods if there are enough.
        if let Some(GoodsPrice { goods, count }) = &paid_goods
            && !self.take_goods(None, goods, *count)
        {
            return Err(RefusedReason::NotEnoughGoods);
        }
        self.salvage.metal -= metal;
        self.salvage.rare_metal -= rare_metal;
        let crew = self.add_crew();
        if let Some(levels) = &mut self.levels {
            levels.crews.push(LevelCrew { crew, specialist });
            let level = levels.level();
            let Point { x, y } = self.pad.at;
            self.say(EventKind::Levels(LevelEvent::LevelBought {
                level,
                crew,
                name: self.crew_name(crew),
                specialist,
                x,
                y,
                metal,
                rare_metal,
                goods: paid_goods,
            }));
        }
        Ok(())
    }

    pub(crate) fn levels_view(&self) -> Option<LevelsView> {
        let rules = self.rules.levels.as_ref()?;
        Some(LevelsView {
            level: self.command_level()?,
            top_level: rules.prices.len() as u32 + 1,
            next: self.price_of_level().map(|price| LevelPriceView {
                metal_cost: price.metal,
                rare_metal_cost: price.rare_metal,
                with_goods: self.goods_discount().map(|discount| LevelGoodsView {
                    metal_cost: price.metal - discount.metal,
                    goods: discount.goods.clone(),
                    goods_cost: discount.count,
                }),
            }),
            specialists: Specialist::ALL
                .map(|specialist| {
                    let SpecialistRules {
                        gather_percent,
                        build_percent,
                    } = rules.of(specialist);
                    SpecialistView {
                        specialist,
                        gather_percent,
                        build_percent,
                    }
                })
                .into(),
        })
    }

    pub(crate) fn check_saved_levels(&self) -> Result<(), String> {
        let on = self.rules.levels.is_some();
        ensure(on == self.levels.is_some(), "levels without rules")?;
        let (Some(rules), Some(levels)) = (&self.rules.levels, &self.levels) else {
            return Ok(());
        };
        let crews = &levels.crews;
        ensure(crews.len() <= rules.prices.len(), "the level")?;
        // With the number of crews, this leaves every later crew with one way it came.
        let start = self.rules.crews.start.len() as u32;
        let known = |one: &LevelCrew| {
            one.crew > start
                && self.crews.iter().any(|crew| crew.id == one.crew)
                && !self.is_hired(one.crew)
        };
        ensure(
            crews.iter().all(known) && crews.is_sorted_by(|a, b| a.crew < b.crew),
            "which crews came with a level",
        )
    }
}
