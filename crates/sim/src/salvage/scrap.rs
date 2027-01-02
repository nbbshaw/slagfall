//! Scrap: what is left of slag that a shield stops. It lies in one cold heap just outside the shield,
//! so that there is one thing to gather and not many crumbs.

use serde::{Deserialize, Serialize};

use super::Pile;
use crate::buildings::Tiles;
use crate::paths::tile_of;
use crate::point::Point;
use crate::save::is_on_map;
use crate::sim::Sim;
use crate::{EventKind, UNITS_PER_TILE};

/// From the edge of the shield to the heap.
const GAP: i32 = UNITS_PER_TILE / 2;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ScrapEvent {
    /// Follows `shield_held`.
    ScrapLeft {
        shield: u32,
        /// The heap. It may have been there before.
        pile: u32,
        x: i32,
        y: i32,
        /// What this piece added to it.
        metal: u32,
    },
}

impl Sim {
    /// After this shield has stopped slag of this size.
    pub(crate) fn leave_scrap(&mut self, shield: usize, size: u32) {
        let salvage = &self.rules.salvage;
        let metal = size * salvage.metal_per_size * salvage.scrap_percent / 100;
        if metal == 0 {
            return;
        }
        let (shield, middle) = (self.shields[shield].id, self.shields[shield].at);
        let at = self.place_for_scrap(shield, middle);
        self.watch_landing(at);
        let is_heap = |pile: &&mut Pile| pile.is_scrap && pile.at == at;
        let pile = if let Some(heap) = self.salvage.piles.iter_mut().find(is_heap) {
            heap.metal += metal;
            heap.id
        } else {
            self.salvage.add_pile(Pile {
                id: 0,
                at,
                size: 0,
                metal,
                rare_metal: 0,
                landed_on_step: self.clock.step,
                is_scrap: true,
                is_uncovered: false,
            })
        };
        self.say(EventKind::Scrap(ScrapEvent::ScrapLeft {
            shield,
            pile,
            x: at.x,
            y: at.y,
            metal,
        }));
    }

    /// On the side towards the middle of the outpost, or else on the first of the other sides where
    /// a crew can get to it. If there is none, under the shield.
    fn place_for_scrap(&self, shield: u32, middle: Point) -> Point {
        let out = self.shield_radius(shield) + GAP;
        let towards = |from: i32, to: i32| if from > to { -out } else { out };
        let (x, y) = (
            towards(middle.x, self.pad.at.x),
            towards(middle.y, self.pad.at.y),
        );
        let sides = [(x, 0), (0, y), (-x, 0), (0, -y)].map(|(x, y)| Point {
            x: middle.x + x,
            y: middle.y + y,
        });
        let home = self.home_ways.as_ref().map(|home| home.on_foot());
        let is_good = |at: &Point| {
            is_on_map(*at)
                && home.is_none_or(|home| home.distance(tile_of(*at)).is_some())
                && !self.something_stands_on(Tiles::one(*at))
        };
        sides.into_iter().find(is_good).unwrap_or(middle)
    }

    /// The most scrap that can lie in one heap, if every piece so far went into it.
    pub(super) fn most_scrap(&self) -> u32 {
        let salvage = &self.rules.salvage;
        let in_fall = |fall| {
            self.rules.falls.slag_in(fall) * salvage.metal_per_size * salvage.scrap_percent / 100
        };
        // Each fall by itself, because all of them times a hundred would be too much.
        (1..=self.clock.fall).map(in_fall).sum()
    }
}
