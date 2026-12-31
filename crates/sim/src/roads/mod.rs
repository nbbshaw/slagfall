//! Roads: laying them, what slag does to them, and mending them.
//!
//! A road is a set of tiles, laid and paid for at once. Crews choose it by themselves where it is
//! quicker, which `paths/roads.rs` works out. A road never blocks anything, and nor does a cut in
//! it: crews just walk over the cut tiles as over open ground.

mod messages;
mod rules;
#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};
use slagfall_planet::Ground;

pub use messages::{RoadEvent, RoadOrder, RoadPlan, RoadsView};
pub use rules::RoadRules;

use crate::crews::Task;
use crate::falls::Zone;
use crate::paths::{TILES, Turns, centre_of, index_of, is_cut_by, tile_of};
use crate::point::Point;
use crate::save::ensure;
use crate::sim::{Sim, on_map};
use crate::{EventKind, FinishedReason, RefusedReason, Rules};

/// Raise this when what a save holds of this feature changes shape.
pub(crate) const VERSION: u32 = 1;

/// `None` in [`Sim`] while the feature is off.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Roads {
    /// In order, each once.
    tiles: Vec<RoadTile>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RoadTile {
    tile: usize,
    is_cut: bool,
}

impl Roads {
    pub(crate) fn new(rules: &Rules) -> Option<Self> {
        rules.roads.as_ref().map(|_| Self::default())
    }

    fn find(&self, tile: usize) -> Result<usize, usize> {
        self.tiles.binary_search_by_key(&tile, |road| road.tile)
    }

    /// Whether the road here is cut. `None` if there is no road.
    fn is_cut(&self, tile: usize) -> Option<bool> {
        self.find(tile).ok().map(|index| self.tiles[index].is_cut)
    }

    fn lay(&mut self, tile: usize) {
        if let Err(index) = self.find(tile) {
            let is_cut = false;
            self.tiles.insert(index, RoadTile { tile, is_cut });
        }
    }

    fn where_cut(&self, is_cut: bool) -> impl Iterator<Item = usize> {
        self.tiles
            .iter()
            .filter(move |road| road.is_cut == is_cut)
            .map(|road| road.tile)
    }

    /// For every tile of the land, whether crews are fast there. `None` if they are nowhere.
    pub(crate) fn fast_tiles(&self) -> Option<Vec<bool>> {
        let mut fast = vec![false; TILES];
        let mut any = false;
        for tile in self.where_cut(false) {
            fast[tile] = true;
            any = true;
        }
        any.then_some(fast)
    }
}

impl Sim {
    pub(crate) fn order_road(&mut self, order: RoadOrder) -> Result<(), RefusedReason> {
        let Some(roads) = &self.roads else {
            return Err(RefusedReason::NotUnderstood);
        };
        match order {
            RoadOrder::LayRoad {
                x,
                y,
                to_x,
                to_y,
                bend_x,
                bend_y,
            } => {
                let bend = match (bend_x, bend_y) {
                    (None, None) => None,
                    (Some(x), Some(y)) => Some((x, y)),
                    _ => return Err(RefusedReason::NotUnderstood),
                };
                self.lay_road((x, y), (to_x, to_y), bend)
            }
            RoadOrder::RepairRoad { crew, x, y } => {
                let tile = index_of(on_map(x, y)?);
                if !roads.is_cut(tile).ok_or(RefusedReason::NoSuchRoad)? {
                    return Err(RefusedReason::NothingToRepair);
                }
                self.order_crew(crew, Task::RepairRoad { tile }, centre_of(tile))
            }
        }
    }

    /// The road that an order from one place to the other, by way of the bend, would lay now.
    /// `None` while roads are off.
    pub fn road_plan(
        &self,
        from: (i32, i32),
        to: (i32, i32),
        bend: Option<(i32, i32)>,
    ) -> Option<RoadPlan> {
        let price = self.rules.roads.as_ref()?.metal_per_tile;
        let tiles = self.new_road_tiles([Some(from), bend, Some(to)]);
        let refused = tiles.as_ref().err().copied();
        let tiles = tiles.unwrap_or_default();
        let metal = tiles.len() as u32 * price;
        let refused = if self.clock.outcome.is_some() {
            Some(RefusedReason::RunOver)
        } else if refused.is_none() && self.salvage.metal < metal {
            Some(RefusedReason::NotEnoughMetal)
        } else {
            refused
        };
        Some(RoadPlan {
            tiles,
            metal,
            refused,
        })
    }

    /// The tiles on the shortest way through these places that have no road yet. The pad needs none.
    /// The way keeps to seen ground, so that it gives nothing away.
    fn new_road_tiles(&self, places: [Option<(i32, i32)>; 3]) -> Result<Vec<usize>, RefusedReason> {
        let places = places.into_iter().flatten().map(|(x, y)| on_map(x, y));
        let places = places.collect::<Result<Vec<_>, _>>()?;
        if !places.iter().all(|&at| self.is_seen(at)) {
            return Err(RefusedReason::NotSeen);
        }
        // A road of one tile takes no step, so finding a way would not notice.
        let ground = |at: Point| self.region.ground()[index_of(at)];
        if places.iter().any(|&at| ground(at) == Ground::MoltenSlag) {
            return Err(RefusedReason::MoltenSlag);
        }
        let (Some(roads), Some(ways)) = (&self.roads, &self.ways) else {
            return Err(RefusedReason::NotUnderstood);
        };
        let mut tiles = ways
            .lay(
                &places,
                |tile| !self.is_seen(centre_of(tile)),
                Turns::AnyWay,
            )
            .ok_or(RefusedReason::NoWayThere)?;
        tiles.retain(|&tile| {
            let is_on_pad = self.pad.at.within(self.rules.pad.radius, centre_of(tile));
            !is_on_pad && roads.is_cut(tile).is_none()
        });
        if tiles.is_empty() {
            return Err(RefusedReason::NothingToLay);
        }
        Ok(tiles)
    }

    fn lay_road(
        &mut self,
        from: (i32, i32),
        to: (i32, i32),
        bend: Option<(i32, i32)>,
    ) -> Result<(), RefusedReason> {
        let plan = self.road_plan(from, to, bend);
        let RoadPlan {
            tiles,
            metal,
            refused,
        } = plan.ok_or(RefusedReason::NotUnderstood)?;
        if let Some(reason) = refused {
            return Err(reason);
        }
        if let Some(roads) = &mut self.roads {
            for &tile in &tiles {
                roads.lay(tile);
            }
        }
        self.salvage.metal -= metal;
        self.tell_road(RoadEvent::RoadLaid {
            x: from.0,
            y: from.1,
            to_x: to.0,
            to_y: to.1,
            tiles,
            metal,
        });
        self.set_off_again();
        self.show_zones();
        Ok(())
    }

    /// Only slag that reaches the ground cuts a road, so a shield over it helps.
    pub(crate) fn cut_roads(&mut self, zone: &Zone) {
        let (Some(roads), Some(rules)) = (&mut self.roads, &self.rules.roads) else {
            return;
        };
        let reach = zone.size as i32 * rules.cut_radius_per_size;
        let mut tiles = Vec::new();
        for road in &mut roads.tiles {
            if !road.is_cut && is_cut_by(road.tile, zone.lands_at, reach) {
                road.is_cut = true;
                tiles.push(road.tile);
            }
        }
        if tiles.is_empty() {
            return;
        }
        self.tell_road(RoadEvent::RoadCut {
            zone: zone.id,
            x: zone.lands_at.x,
            y: zone.lands_at.y,
            size: zone.size,
            tiles,
        });
        self.set_off_again();
    }

    /// Whether slag of this size could cut a road, if it lands within `radius` of this place.
    pub(crate) fn could_cut_road(&self, at: Point, radius: i32, size: u32) -> bool {
        let (Some(roads), Some(rules)) = (&self.roads, &self.rules.roads) else {
            return false;
        };
        let reach = radius + size as i32 * rules.cut_radius_per_size;
        let mut tiles = roads.tiles.iter();
        tiles.any(|road| is_cut_by(road.tile, at, reach))
    }

    pub(crate) fn is_road_cut(&self, tile: usize) -> bool {
        let roads = self.roads.as_ref();
        roads.and_then(|roads| roads.is_cut(tile)) == Some(true)
    }

    /// Mends the tile that this crew stands on, and sends it on to the rest of the same gap.
    pub(crate) fn mend_road(&mut self, index: usize, tile: usize) {
        let (Some(roads), Some(rules)) = (&mut self.roads, &self.rules.roads) else {
            return;
        };
        let metal = rules.repair_metal_per_tile;
        if self.salvage.metal < metal {
            self.finish(index, FinishedReason::NoMetal);
            return;
        }
        if let Ok(found) = roads.find(tile) {
            roads.tiles[found].is_cut = false;
        }
        self.salvage.metal -= metal;
        let Point { x, y } = centre_of(tile);
        self.tell_road(RoadEvent::RoadRepaired {
            crew: self.crews[index].id,
            x,
            y,
            tile,
            metal,
        });
        self.set_off_again();
        self.next_road_repair(index);
    }

    /// The closest cut tile that the same piece of slag could have made, so that one order mends
    /// one gap and never sends a crew far away.
    pub(crate) fn next_road_repair(&mut self, index: usize) {
        let next = self.closest_cut(self.crews[index].at);
        match next {
            Some(tile) => {
                let task = Task::RepairRoad { tile };
                if !self.send_crew(index, task, centre_of(tile)) {
                    self.finish(index, FinishedReason::NoWayThere);
                }
            }
            None => self.finish(index, FinishedReason::Repaired),
        }
    }

    fn closest_cut(&self, at: Point) -> Option<usize> {
        let (roads, ways) = (self.roads.as_ref()?, self.ways.as_ref()?);
        let radius = self.rules.roads.as_ref()?.cut_radius_per_size;
        let widest = 2 * i64::from(radius) * i64::from(self.rules.falls.largest_size);
        let mut cuts = roads
            .where_cut(true)
            .filter(|&tile| at.distance(centre_of(tile)) <= widest)
            .peekable();
        // Searching the land takes a while, so not for nothing.
        cuts.peek()?;
        let map = ways.map_to(tile_of(at));
        cuts.filter_map(|tile| Some((map.distance_from(tile)?, tile)))
            .filter(|&(distance, _)| i64::from(distance) <= widest)
            .min()
            .map(|(_, tile)| tile)
    }

    fn tell_road(&mut self, event: RoadEvent) {
        self.say(EventKind::Roads(event));
    }

    pub(crate) fn roads_view(&self) -> Option<RoadsView> {
        let (roads, rules) = (self.roads.as_ref()?, self.rules.roads.as_ref()?);
        Some(RoadsView {
            metal_per_tile: rules.metal_per_tile,
            repair_metal_per_tile: rules.repair_metal_per_tile,
            speed_percent: rules.speed_percent,
            open: roads.where_cut(false).collect(),
            cut: roads.where_cut(true).collect(),
        })
    }

    /// Whether a crew mending this tile goes to this place.
    pub(crate) fn has_road_at(&self, tile: usize, at: Point) -> bool {
        let roads = self.roads.as_ref();
        roads.is_some_and(|roads| roads.find(tile).is_ok()) && centre_of(tile) == at
    }

    pub(crate) fn check_saved_roads(&self) -> Result<(), String> {
        ensure(
            self.rules.roads.is_some() == self.roads.is_some(),
            "roads are both on and off",
        )?;
        let tiles = self.roads.as_ref().map_or(&[][..], |roads| &roads.tiles);
        ensure(
            tiles.is_sorted_by(|a, b| a.tile < b.tile)
                && tiles.last().is_none_or(|last| last.tile < TILES),
            "where a road lies",
        )
    }
}
