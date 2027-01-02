//! Old metal that slag uncovers. The first piles of a map are empty after a few falls, and repairs
//! still cost metal, so some falls bring up more. It lies near where their slag landed.

use serde::{Deserialize, Serialize};

use super::Pile;
use crate::buildings::Tiles;
use crate::falls::place_by_risk_if_any;
use crate::paths::tile_of;
use crate::point::Point;
use crate::random::Random;
use crate::rules::in_range;
use crate::sim::Sim;
use crate::{EventKind, MAP_SIZE, Phase, STEPS_PER_SECOND, UNITS_PER_TILE};

/// In `salvage.json`, as `uncovered`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UncoveredRules {
    /// Piles on the ground at the start, instead of `old_piles`.
    pub first_piles: u32,
    /// How many piles each fall uncovers, from the first fall on. Later falls uncover none. Each
    /// holds `old_pile_metal`.
    pub piles_after_fall: Vec<u32>,
    /// They lie this close to slag that landed in the same fall, if there is room.
    pub distance: i32,
}

impl UncoveredRules {
    pub(super) fn check(&self) -> Result<(), String> {
        in_range("uncovered first_piles", self.first_piles, 0, 1000)?;
        let falls = self.piles_after_fall.len();
        in_range("the length of uncovered piles_after_fall", falls, 1, 100)?;
        for &piles in &self.piles_after_fall {
            in_range("uncovered piles_after_fall", piles, 0, 100)?;
        }
        in_range(
            "uncovered distance",
            self.distance,
            UNITS_PER_TILE,
            MAP_SIZE,
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum UncoveredEvent {
    /// As salvage begins. Slag has brought old metal to light.
    MetalUncovered {
        pile: u32,
        x: i32,
        y: i32,
        metal: u32,
    },
}

impl Sim {
    /// As the salvage of a fall begins.
    pub(crate) fn uncover_metal(&mut self) {
        let fall = self.clock.fall;
        let Some(rules) = &self.rules.salvage.uncovered else {
            return;
        };
        let count = rules.piles_after_fall.get(fall as usize - 1);
        let (count, distance) = (count.copied().unwrap_or(0), rules.distance);
        // Its own sequence, so that the slag of every fall stays the same.
        let mut random = Random::for_uncovered_metal(self.seed, fall);
        for _ in 0..count {
            let Some(at) = self.place_for_old_metal(&mut random, distance) else {
                return;
            };
            self.watch_landing(at);
            let metal = self.rules.salvage.old_pile_metal;
            let pile = self.salvage.add_pile(Pile {
                id: 0,
                at,
                size: 0,
                metal,
                rare_metal: 0,
                landed_on_step: self.clock.step,
                is_scrap: false,
                is_uncovered: true,
            });
            self.say(EventKind::Uncovered(UncoveredEvent::MetalUncovered {
                pile,
                x: at.x,
                y: at.y,
                metal,
            }));
        }
    }

    /// Where a crew can get to it and nothing else is. If all of the fall's slag is gone, or there
    /// is no room near it, anywhere else.
    fn place_for_old_metal(&self, random: &mut Random, distance: i32) -> Option<Point> {
        let home = self.home_ways.as_ref().map(|home| home.on_foot());
        let piles = &self.salvage.piles;
        let is_free = |at: Point| {
            home.is_none_or(|home| home.distance(tile_of(at)).is_some())
                && !self
                    .pad
                    .at
                    .within(self.rules.pad.radius + UNITS_PER_TILE, at)
                && !self.something_stands_on(Tiles::one(at))
                && !piles.iter().any(|pile| tile_of(pile.at) == tile_of(at))
        };
        let fall_steps = self.rules.phases.fall_seconds * STEPS_PER_SECOND;
        let landed: Vec<Point> = piles
            .iter()
            .filter(|pile| pile.size > 0 && self.clock.step - pile.landed_on_step <= fall_steps)
            .map(|pile| pile.at)
            .collect();
        let is_near = |at: Point| landed.iter().any(|slag| slag.within(distance, at));
        place_by_risk_if_any(&self.region, random, |at| is_near(at) && is_free(at))
            .or_else(|| place_by_risk_if_any(&self.region, random, is_free))
    }

    /// The most piles that the falls so far can have uncovered.
    pub(super) fn most_uncovered(&self) -> u32 {
        let Some(rules) = &self.rules.salvage.uncovered else {
            return 0;
        };
        let falls = self.clock.fall - u32::from(self.clock.phase != Phase::Salvage);
        rules.piles_after_fall.iter().take(falls as usize).sum()
    }
}
