//! Scouting: which ground the player has seen, and what stays hidden on the rest.
//!
//! Ground stays seen, but is in view only while something of the player's is near. Without this
//! feature, all of it is both.

mod rules;

use serde::{Deserialize, Serialize};
use slagfall_planet::REGION_SIZE;

pub use rules::{CrewSight, ScoutingRules};

use crate::checksum::Fnv;
use crate::crews::Task;
use crate::falls::Zone;
use crate::paths::PathMap;
use crate::point::Point;
use crate::save::ensure;
use crate::shields::Shield;
use crate::sim::Sim;
use crate::{EventKind, FinishedReason, Phase, UNITS_PER_TILE};

/// Raise this when what a save holds of this feature changes shape or meaning.
pub(crate) const VERSION: u32 = 3;

/// Tiles along each side, and the bits in one row.
const SIZE: i32 = REGION_SIZE as i32;
const _: () = assert!(REGION_SIZE == u64::BITS as usize);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Scouting {
    /// One row of tiles each, with a bit for each tile that has been seen.
    rows: Vec<u64>,
    /// The landing zones of the latest forecast that the player has been told about.
    shown_zones: Vec<u32>,
    /// Who stops before which zone, because it came to light while they walked.
    stops: Vec<Stop>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Stop {
    crew: u32,
    zone: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ScoutingEvent {
    /// Slag came down out of sight. It says no more, so that finding it is up to the player.
    SlagLandedUnseen { zone: u32 },
    PileFound {
        pile: u32,
        x: i32,
        y: i32,
        size: u32,
        metal: u32,
        rare_metal: u32,
        heat: u32,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ScoutingView {
    pub seen_tiles: u32,
    /// The share of the ground that crews can walk to from the pad.
    pub seen_percent: u32,
    pub goal_percent: u32,
    /// The sizes of all the slag in this fall, added up. Known from the start of calm. In a dust
    /// storm it is the most there could be.
    pub fall_slag: u32,
    /// Landing zones still to come down that are on ground nobody has seen.
    pub hidden_zones: u32,
    /// Stands for the whole list from `in_view`, and is another number when that changes.
    pub view_number: u32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Tile {
    x: i32,
    y: i32,
}

impl Tile {
    fn under(at: Point) -> Self {
        Self {
            x: at.x / UNITS_PER_TILE,
            y: at.y / UNITS_PER_TILE,
        }
    }

    fn is_in_sight(self, from: Self, sight: u32) -> bool {
        let (dx, dy) = (self.x - from.x, self.y - from.y);
        dx * dx + dy * dy <= (sight * sight) as i32
    }

    /// Whether any part of this tile is within `radius` of `middle`.
    fn touches(self, middle: Point, radius: i32) -> bool {
        let (left, top) = (self.x * UNITS_PER_TILE, self.y * UNITS_PER_TILE);
        let nearest = Point {
            x: middle.x.clamp(left, left + UNITS_PER_TILE - 1),
            y: middle.y.clamp(top, top + UNITS_PER_TILE - 1),
        };
        middle.within(radius, nearest)
    }
}

/// The tiles in a square that reaches `reach` tiles each way, as far as the map goes.
fn tiles_around(middle: Tile, reach: i32) -> impl Iterator<Item = Tile> {
    let span = move |at: i32| (at - reach).max(0)..=(at + reach).min(SIZE - 1);
    span(middle.y).flat_map(move |y| span(middle.x).map(move |x| Tile { x, y }))
}

/// The tiles within a circle of `sight` tiles.
fn tiles_in_sight(from: Tile, sight: u32) -> impl Iterator<Item = Tile> {
    tiles_around(from, sight as i32).filter(move |tile| tile.is_in_sight(from, sight))
}

/// Whether this order can still take a crew into slag that the player did not know of.
fn has_stops(task: Task) -> bool {
    !matches!(task, Task::Idle | Task::Shelter)
}

fn short_checksum(bytes: &[u8]) -> u32 {
    let mut hash = Fnv::new();
    hash.add_bytes(bytes);
    (hash.finish() >> 32) as u32 ^ hash.finish() as u32
}

impl Scouting {
    fn has_seen(&self, tile: Tile) -> bool {
        self.rows[tile.y as usize] >> tile.x & 1 == 1
    }

    fn seen_tiles(&self) -> u32 {
        self.rows.iter().map(|row| row.count_ones()).sum()
    }

    /// How much has been seen of the ground that counts.
    fn seen_percent(&self, to_scout: &[u64]) -> u32 {
        let rows = self.rows.iter().zip(to_scout);
        let seen: u32 = rows
            .map(|(seen, counts)| (seen & counts).count_ones())
            .sum();
        let all: u32 = to_scout.iter().map(|row| row.count_ones()).sum();
        seen * 100 / all.max(1)
    }

    /// Marks all the ground within sight, and returns the tiles that are new.
    fn look(&mut self, from: Tile, sight: u32) -> Vec<Tile> {
        let mut new = Vec::new();
        for tile in tiles_in_sight(from, sight) {
            if !self.has_seen(tile) {
                self.see(tile);
                new.push(tile);
            }
        }
        new
    }

    fn see(&mut self, tile: Tile) {
        self.rows[tile.y as usize] |= 1 << tile.x;
    }
}

/// The ground that counts for the goal, as rows of bits: what a crew can walk to from the pad.
/// The islands of a slag sea are out of reach, and would keep the player from ever being done.
pub(crate) fn ground_to_scout(home: Option<&PathMap>) -> Vec<u64> {
    let counts = |tile: usize| home.is_none_or(|home| home.distance_from(tile).is_some());
    let bit = |tile: usize| u64::from(counts(tile)) << (tile % REGION_SIZE);
    let row = |y: usize| (0..REGION_SIZE).map(|x| bit(y * REGION_SIZE + x)).sum();
    (0..REGION_SIZE).map(row).collect()
}

impl Sim {
    /// What can be seen before the player does anything.
    pub(crate) fn start_scouting(&mut self) {
        let Some(rules) = &self.rules.scouting else {
            return;
        };
        let mut scouting = Scouting {
            rows: vec![0; REGION_SIZE],
            shown_zones: Vec::new(),
            stops: Vec::new(),
        };
        scouting.look(Tile::under(self.pad.at), rules.pad_sight);
        let sight = rules.crew_sight.on(self.region.kind());
        for crew in &self.crews {
            scouting.look(Tile::under(crew.at), sight);
        }
        // Shields stand only on ground that has been seen.
        for shield in &self.shields {
            scouting.see(Tile::under(shield.at));
        }
        self.scouting = Some(scouting);
    }

    /// For a place that the player knows before any crew has been there.
    pub(crate) fn know_from_start(&mut self, at: Point) {
        if let Some(scouting) = &mut self.scouting {
            scouting.see(Tile::under(at));
        }
    }

    /// Whether the player has seen this place, and so may know what is there.
    pub(crate) fn is_seen(&self, at: Point) -> bool {
        self.scouting
            .as_ref()
            .is_none_or(|scouting| scouting.has_seen(Tile::under(at)))
    }

    /// Whether the player knows about this landing zone.
    pub(crate) fn is_shown(&self, zone: &Zone) -> bool {
        self.scouting
            .as_ref()
            .is_none_or(|scouting| scouting.shown_zones.contains(&zone.id))
    }

    /// Crews look around where they are. Goes after they walk and before anything lands, so that
    /// a crew never walks under slag that has not been shown. `before` is where each crew was a
    /// step ago.
    pub(crate) fn look_around(&mut self, before: &[Point]) {
        let (Some(scouting), Some(rules)) = (&mut self.scouting, &self.rules.scouting) else {
            return;
        };
        let sight = rules.crew_sight.on(self.region.kind());
        let mut new = Vec::new();
        for crew in self.crews.iter().filter(|crew| crew.health > 0) {
            new.extend(scouting.look(Tile::under(crew.at), sight));
        }
        self.find_piles(&new);
        // Before the zones, because one that could hit a site or nest the player knows is shown.
        self.find_sites();
        self.find_nests();
        self.show_zones();
        self.stop_before_slag(before);
    }

    fn stops_for_slag(&self) -> bool {
        let rules = self.rules.scouting.as_ref();
        rules.is_some_and(|rules| rules.stops_for_slag)
    }

    /// A crew on its way stops at the edge of each zone that has come to light since the player
    /// sent it, because nobody could answer so short a warning. One that heads for the shelter or
    /// carries a crew home goes on: standing still could be worse.
    fn stop_before_slag(&mut self, before: &[Point]) {
        for (index, &before) in before.iter().enumerate() {
            let crew = &self.crews[index];
            let (id, at) = (crew.id, crew.at);
            let goes_on = matches!(crew.task, Task::Shelter | Task::Carry { .. });
            if crew.health == 0 || at == before || goes_on {
                continue;
            }
            // Only on its way in. One that was there already is better off walking.
            let enters = |zone: &Zone| {
                self.stops_at(id, zone.id)
                    && self.could_hurt_at(zone, at)
                    && !self.could_hurt_at(zone, before)
            };
            if !self.zones.iter().any(enters) {
                continue;
            }
            let known = |zone: &Zone| self.is_shown(zone) && self.could_hurt_at(zone, before);
            let is_safe = !self.zones.iter().any(known);
            self.crews[index].at = before;
            if is_safe {
                self.halt(index, FinishedReason::SlagAhead);
            } else {
                self.finish(index, FinishedReason::SlagAhead);
            }
            self.move_trucks();
        }
        let busy = self.crews.iter().filter(|crew| has_stops(crew.task));
        let busy: Vec<u32> = busy.map(|crew| crew.id).collect();
        if let Some(scouting) = &mut self.scouting {
            let to_come = |id: u32| self.zones.iter().any(|zone| zone.id == id);
            let stops = &mut scouting.stops;
            stops.retain(|stop| busy.contains(&stop.crew) && to_come(stop.zone));
        }
    }

    fn stops_at(&self, crew: u32, zone: u32) -> bool {
        let scouting = self.scouting.as_ref();
        scouting.is_some_and(|scouting| scouting.stops.contains(&Stop { crew, zone }))
    }

    /// The player called these down themselves, and where they land is no surprise.
    pub(crate) fn walk_on_past(&mut self, zones: &[u32]) {
        if let Some(scouting) = &mut self.scouting {
            scouting.stops.retain(|stop| !zones.contains(&stop.zone));
        }
    }

    fn forget_stops(&mut self) {
        if let Some(scouting) = &mut self.scouting {
            scouting.stops.clear();
        }
    }

    /// The player sent this crew knowing every zone that is shown, so it goes on.
    pub(crate) fn walk_on(&mut self, crew: u32) {
        if let Some(scouting) = &mut self.scouting {
            scouting.stops.retain(|stop| stop.crew != crew);
        }
    }

    /// The player watches slag from a zone they know come down, so they see where it lies.
    pub(crate) fn watch_landing(&mut self, at: Point) {
        let tile = Tile::under(at);
        if let Some(scouting) = &mut self.scouting
            && !scouting.has_seen(tile)
        {
            scouting.see(tile);
            self.find_piles(&[tile]);
            self.find_sites();
            self.find_nests();
            self.show_zones();
        }
    }

    fn find_piles(&mut self, new: &[Tile]) {
        if new.is_empty() {
            return;
        }
        for index in 0..self.salvage.piles.len() {
            let pile = &self.salvage.piles[index];
            if new.contains(&Tile::under(pile.at)) {
                let pile = self.pile_view(pile);
                self.say(EventKind::Scouting(ScoutingEvent::PileFound {
                    pile: pile.id,
                    x: pile.x,
                    y: pile.y,
                    size: pile.size,
                    metal: pile.metal,
                    rare_metal: pile.rare_metal,
                    heat: pile.heat,
                }));
            }
        }
    }

    /// Tells the player about a new forecast, as far as they can see it.
    pub(crate) fn tell_forecast(&mut self) {
        if let Some(scouting) = &mut self.scouting {
            // Zone ids start again with each fall.
            scouting.shown_zones.clear();
            self.show_zones();
            // The player has the whole warning to answer these.
            self.forget_stops();
            return;
        }
        for index in 0..self.zones.len() {
            self.say(EventKind::ZoneForecast(self.zone_view(&self.zones[index])));
            self.warn_those_in_zone(index);
        }
    }

    /// Tells the player about each landing zone that has come into view, or that could now harm
    /// something of theirs.
    pub(crate) fn show_zones(&mut self) {
        let stops = self.stops_for_slag();
        let mut new = Vec::new();
        for index in 0..self.zones.len() {
            let zone = &self.zones[index];
            if self.is_shown(zone) || !(self.is_in_view(zone) || self.could_do_harm(zone)) {
                continue;
            }
            new.push(index);
            let id = zone.id;
            if let Some(scouting) = &mut self.scouting {
                scouting.shown_zones.push(id);
                // Also those at work, which may walk on by themselves, and those that arrived in this
                // very step.
                let busy = self.crews.iter().filter(|crew| {
                    stops && (has_stops(crew.task) || crew.arrived_on_step == Some(self.clock.step))
                });
                let stop = busy.map(|crew| Stop {
                    crew: crew.id,
                    zone: id,
                });
                scouting.stops.extend(stop);
            }
        }
        // Only now, because what a beacon may take of one depends on all that the player knows.
        for index in new {
            let view = self.zone_view(&self.zones[index]);
            self.say(EventKind::ZoneForecast(view));
            self.warn_those_in_zone(index);
        }
    }

    /// Any part of the zone will do, so slag never lands on seen ground without a forecast.
    fn is_in_view(&self, zone: &Zone) -> bool {
        let (middles, radius) = self.landing_circles(&self.known_area(zone));
        let reach = radius / UNITS_PER_TILE + 1;
        self.scouting.as_ref().is_none_or(|scouting| {
            middles.into_iter().any(|middle| {
                tiles_around(Tile::under(middle), reach)
                    .any(|tile| scouting.has_seen(tile) && tile.touches(middle, radius))
            })
        })
    }

    /// The size that slag of this zone could have. The forecast can be too low, in a shower by
    /// far. Allowing for that every time means that a zone being shown says nothing about its real
    /// size.
    fn worst_size(&self, zone: &Zone) -> u32 {
        let pieces = self.rules.pieces(self.seed, &self.region, self.clock.fall);
        pieces.at_worst(zone.likely_size).max(zone.size)
    }

    /// Whether slag from this zone could hurt a crew that stands here.
    fn could_hurt_at(&self, zone: &Zone, at: Point) -> bool {
        let falls = &self.rules.falls;
        let (middles, radius) = self.landing_circles(&self.known_area(zone));
        let blast = radius + self.worst_size(zone) as i32 * falls.blast_radius_per_size;
        middles.into_iter().any(|middle| middle.within(blast, at))
    }

    fn could_do_harm(&self, zone: &Zone) -> bool {
        let falls = &self.rules.falls;
        let size = self.worst_size(zone);
        let (middles, radius) = self.landing_circles(&self.known_area(zone));
        let blast = radius + size as i32 * falls.blast_radius_per_size;
        let hit = |shield: &Shield| radius + self.shield_radius(shield.id);
        middles.into_iter().any(|middle| {
            let mut crews = self.crews.iter();
            let mut shields = self.shields.iter();
            middle.within(blast + self.rules.pad.radius, self.pad.at)
                || crews.any(|crew| middle.within(blast, crew.at))
                || shields.any(|shield| middle.within(hit(shield), shield.at))
                || self.could_hurt_building(middle, blast)
                || self.could_hit_found_site(middle, radius)
                || self.could_hit_found_nest(middle, radius)
                || self.could_cut_belt(middle, radius, size)
                || self.could_hurt_truck(middle, blast)
                || self.could_hurt_fighter(middle, blast)
                || self.could_hurt_mender(middle, blast)
                || self.could_cut_road(middle, radius, size)
                || self.could_destroy_property(middle, blast)
        })
    }

    /// One byte for each tile, 1 if it has been seen, in the order of the region's own lists.
    pub fn seen(&self) -> Vec<u8> {
        let tiles = tiles_around(Tile { x: 0, y: 0 }, SIZE);
        let seen = |tile| {
            let scouting = self.scouting.as_ref();
            scouting.is_none_or(|scouting| scouting.has_seen(tile))
        };
        tiles.map(|tile| u8::from(seen(tile))).collect()
    }

    /// One byte for each tile, 1 if the player sees what happens there right now, in the same
    /// order. Such a tile has always been seen. Worked out anew each time, so no save holds it.
    pub fn in_view(&self) -> Vec<u8> {
        let Some(scouting) = &self.scouting else {
            return self.seen();
        };
        let mut in_view = vec![0; REGION_SIZE * REGION_SIZE];
        for (at, sight) in self.watchers() {
            for tile in tiles_in_sight(Tile::under(at), sight) {
                in_view[(tile.y * SIZE + tile.x) as usize] = u8::from(scouting.has_seen(tile));
            }
        }
        in_view
    }

    /// The same for one place, without working out the rest.
    pub(crate) fn is_watched(&self, at: Point) -> bool {
        let tile = Tile::under(at);
        self.scouting.is_none()
            || self.is_seen(at)
                && self
                    .watchers()
                    .any(|(from, sight)| tile.is_in_sight(Tile::under(from), sight))
    }

    /// Where the player sees from, and how many tiles far. Nothing while scouting is off.
    fn watchers(&self) -> impl Iterator<Item = (Point, u32)> {
        let rules = self.rules.scouting.iter();
        rules.flat_map(|rules| {
            let crew_sight = rules.crew_sight.on(self.region.kind());
            let crews = self.crews.iter().filter(|crew| crew.health > 0);
            std::iter::once((self.pad.at, rules.pad_sight))
                .chain(crews.map(move |crew| (crew.at, crew_sight)))
                .chain(
                    self.standing_buildings()
                        .map(move |at| (at, rules.building_sight)),
                )
        })
    }

    pub(crate) fn scouting_view(&self) -> Option<ScoutingView> {
        let (scouting, rules) = (self.scouting.as_ref()?, self.rules.scouting.as_ref()?);
        let falls = &self.rules.falls;
        let hidden = self.zones.iter().filter(|zone| !self.is_shown(zone));
        Some(ScoutingView {
            seen_tiles: scouting.seen_tiles(),
            seen_percent: scouting.seen_percent(&self.to_scout),
            goal_percent: rules.goal_percent,
            fall_slag: if self.hides_sizes(self.clock.fall) {
                falls.zones_in(self.clock.fall) * falls.largest_size
            } else {
                falls.slag_in(self.clock.fall)
            },
            hidden_zones: hidden.count() as u32,
            view_number: short_checksum(&self.in_view()),
        })
    }

    /// Whether enough of the region has been seen.
    pub(crate) fn is_scouted(&self) -> bool {
        let (Some(scouting), Some(rules)) = (&self.scouting, &self.rules.scouting) else {
            return true;
        };
        scouting.seen_percent(&self.to_scout) >= rules.goal_percent
    }

    pub(crate) fn check_saved_scouting(&self) -> Result<(), String> {
        let Some(scouting) = &self.scouting else {
            return Ok(());
        };
        ensure(scouting.rows.len() == REGION_SIZE, "the seen ground")?;
        // Until the next warning, the zones shown are still those of the fall before.
        let calm = u32::from(self.clock.phase == Phase::Calm);
        let fall = (self.clock.fall - calm).max(1);
        let zones = 1..=self.rules.pieces(self.seed, &self.region, fall).count;
        let shown = &scouting.shown_zones;
        ensure(
            (0..shown.len()).all(|index| {
                zones.contains(&shown[index]) && !shown[..index].contains(&shown[index])
            }),
            "the landing zones that have been seen",
        )?;
        let stops = &scouting.stops;
        ensure(
            (0..stops.len()).all(|index| {
                let Stop { crew, zone } = stops[index];
                self.crews.iter().any(|other| other.id == crew)
                    && shown.contains(&zone)
                    && !stops[..index].contains(&stops[index])
            }) && (stops.is_empty() || calm == 0 && self.stops_for_slag()),
            "which crews stop before slag",
        )
    }
}
