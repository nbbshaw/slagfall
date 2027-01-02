//! Buildings: where they fit on the grid, and what they cost, suffer and give back.
//!
//! A building is paid for at once and needs no crew until it has to be repaired. It never blocks
//! a crew's way. A new kind is an entry in `game/data/buildings.json`.

mod messages;
mod rules;

use serde::{Deserialize, Serialize};
use slagfall_planet::{Ground, TilePos};

pub use messages::{
    BuildingEvent, BuildingOrder, BuildingSpot, BuildingView, BuildingsView, KindView,
};
pub use rules::{BuildingKind, BuildingRules, Price};

use crate::crews::Task;
use crate::falls::Zone;
use crate::point::Point;
use crate::save::ensure;
use crate::shields::Toll;
use crate::sim::{Sim, on_map};
use crate::{
    EventKind, FinishedReason, MAP_SIZE, RefusedReason, Rules, STEPS_PER_SECOND, UNITS_PER_TILE,
};

/// Raise this when what a save holds of this feature changes shape or meaning.
pub(crate) const VERSION: u32 = 1;

/// Far more than anyone can build in a run.
const MOST_IDS: u32 = 1_000_000_000;

/// `None` in [`Sim`] while the feature is off.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Buildings {
    /// Oldest first.
    placed: Vec<Building>,
    /// The highest id given so far. Removed buildings keep theirs, so ids are never used again.
    last: u32,
    /// The places in the list of kinds of those that were bought for their lower first price, in
    /// order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    first_bought: Vec<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Building {
    id: u32,
    /// Its place in the list of kinds.
    kind: usize,
    tiles: Tiles,
    health: u32,
    ready_on_step: u32,
    /// Whether it was the first of its kind, at a lower price.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    at_first_price: bool,
}

/// The rectangle of tiles under a building or a memorial.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Tiles {
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) width: i32,
    pub(crate) depth: i32,
}

impl Tiles {
    /// The whole tiles whose middle is nearest to `at`.
    pub(crate) fn around(at: Point, width: i32, depth: i32) -> Self {
        let first = |middle: i32, length: i32| {
            (middle - length * UNITS_PER_TILE / 2 + UNITS_PER_TILE / 2).div_euclid(UNITS_PER_TILE)
        };
        Self {
            x: first(at.x, width),
            y: first(at.y, depth),
            width,
            depth,
        }
    }

    /// The tile under this point.
    pub(crate) fn one(at: Point) -> Self {
        Self {
            x: at.x.div_euclid(UNITS_PER_TILE),
            y: at.y.div_euclid(UNITS_PER_TILE),
            width: 1,
            depth: 1,
        }
    }

    /// The middle of every tile.
    pub(crate) fn each(self) -> impl Iterator<Item = Point> {
        let row = move |y| (self.x..self.x + self.width).map(move |x| (x, y));
        let tiles = (self.y..self.y + self.depth).flat_map(row);
        tiles.map(|(x, y)| Point {
            x: x * UNITS_PER_TILE + UNITS_PER_TILE / 2,
            y: y * UNITS_PER_TILE + UNITS_PER_TILE / 2,
        })
    }

    pub(crate) fn contain(self, at: Point) -> bool {
        self.overlaps(Self::one(at))
    }

    pub(crate) fn middle(self) -> Point {
        Point {
            x: self.x * UNITS_PER_TILE + self.width * UNITS_PER_TILE / 2,
            y: self.y * UNITS_PER_TILE + self.depth * UNITS_PER_TILE / 2,
        }
    }

    fn on_map(self) -> bool {
        let tiles = MAP_SIZE / UNITS_PER_TILE;
        let fits = |first: i32, length: i32| first >= 0 && first <= tiles - length;
        fits(self.x, self.width) && fits(self.y, self.depth)
    }

    pub(crate) fn overlaps(self, other: Self) -> bool {
        self.x < other.x + other.width
            && other.x < self.x + self.width
            && self.y < other.y + other.depth
            && other.y < self.y + self.depth
    }

    /// The point of the rectangle that is nearest to `to`.
    fn nearest(self, to: Point) -> Point {
        let nearest = |to: i32, first: i32, length: i32| {
            to.clamp(
                first * UNITS_PER_TILE,
                (first + length) * UNITS_PER_TILE - 1,
            )
        };
        Point {
            x: nearest(to.x, self.x, self.width),
            y: nearest(to.y, self.y, self.depth),
        }
    }
}

impl Buildings {
    pub(crate) fn new(rules: &Rules) -> Option<Self> {
        rules.buildings.as_ref().map(|_| Self::default())
    }
}

impl Sim {
    pub(crate) fn order_building(&mut self, order: &BuildingOrder) -> Result<(), RefusedReason> {
        match *order {
            BuildingOrder::PlaceBuilding { ref kind, x, y } => self.place_building(kind, x, y),
            BuildingOrder::RemoveBuilding { building } => self.remove_building(building),
            BuildingOrder::RepairBuilding { crew, building } => {
                let found = &self.placed()[self.find_building(building)?];
                if found.health == self.full_building_health(building) {
                    return Err(RefusedReason::NothingToRepair);
                }
                let at = found.tiles.middle();
                self.order_crew(crew, Task::RepairBuilding { building }, at)
            }
        }
    }

    /// Where a building of this kind would go, and whether an order for it would be allowed now.
    /// `None` if there is no such kind.
    pub fn building_spot(&self, kind: &str, x: i32, y: i32) -> Option<BuildingSpot> {
        let kind = self.building_kind(self.find_kind(kind)?);
        Some(self.spot(x, y, |asked| {
            let around = Tiles::around(asked, kind.width, kind.depth);
            let (tiles, ground) = self.move_onto_deposit(kind, around);
            (tiles, ground.and_then(|()| self.may_build(kind, tiles)))
        }))
    }

    /// The same for a building that stands already and would be moved there.
    pub(crate) fn spot_for_move(&self, id: u32, x: i32, y: i32) -> Option<BuildingSpot> {
        let building = &self.placed()[self.find_building(id).ok()?];
        let kind = self.kind_of(building);
        Some(self.spot(x, y, |asked| {
            let tiles = Tiles::around(asked, kind.width, kind.depth);
            let good = if tiles == building.tiles {
                Err(RefusedReason::TileTaken)
            } else {
                self.may_move(tiles, Some(id))
            };
            (tiles, good)
        }))
    }

    /// Where something would go when asked for here, and what `place` says of it.
    pub(crate) fn spot(
        &self,
        x: i32,
        y: i32,
        place: impl FnOnce(Point) -> (Tiles, Result<(), RefusedReason>),
    ) -> BuildingSpot {
        // Far outside the map, so that a wild number cannot overflow.
        let far = 2 * MAP_SIZE;
        let asked = Point {
            x: x.clamp(-far, far),
            y: y.clamp(-far, far),
        };
        let (tiles, allowed) = place(asked);
        let refused = if self.clock.outcome.is_some() {
            Err(RefusedReason::RunOver)
        } else {
            on_map(x, y).and(allowed)
        };
        let middle = tiles.middle();
        BuildingSpot {
            x: middle.x,
            y: middle.y,
            tile_x: tiles.x,
            tile_y: tiles.y,
            width: tiles.width,
            depth: tiles.depth,
            refused: refused.err(),
        }
    }

    /// Those of features that can be off without the others come last.
    fn building_kinds(&self) -> impl Iterator<Item = &BuildingKind> {
        let plain = self.rules.buildings.iter().flat_map(|all| &all.kinds);
        let works = self.rules.chains.iter().flat_map(|all| &all.kinds);
        let generators = self.rules.power.iter().flat_map(|all| &all.generators);
        let guns = self.rules.guns.iter().flat_map(|all| &all.guns);
        let stores = self.rules.stores.iter().flat_map(|all| &all.kinds);
        let masts = self.rules.masts.iter().flat_map(|all| &all.masts);
        plain
            .chain(works.map(|kind| &kind.building))
            .chain(generators.map(|kind| &kind.building))
            .chain(guns.map(|kind| &kind.building))
            .chain(self.rules.mortars.iter().map(|rules| &rules.building))
            .chain(stores.map(|kind| &kind.building))
            .chain(masts.map(|kind| &kind.building))
    }

    fn building_kind(&self, index: usize) -> &BuildingKind {
        let kind = self.building_kinds().nth(index);
        kind.expect("a building is of a kind in the rules")
    }

    fn placed(&self) -> &[Building] {
        self.buildings.as_ref().map_or(&[], |all| &all.placed)
    }

    fn placed_mut(&mut self) -> &mut [Building] {
        self.buildings
            .as_mut()
            .map_or(&mut [], |all| &mut all.placed)
    }

    fn kind_of(&self, building: &Building) -> &BuildingKind {
        self.building_kind(building.kind)
    }

    /// The metal that the first one of this kind in a run costs, if that is less than usual.
    fn first_metal(&self, kind: &BuildingKind) -> Option<u32> {
        let first = self.rules.chains.as_ref()?.first_price.as_ref()?;
        first.kinds.contains(&kind.name).then_some(first.metal)
    }

    /// The same, but only until the first one is bought.
    fn first_metal_now(&self, kind: &BuildingKind) -> Option<u32> {
        let index = self.find_kind(&kind.name)?;
        let bought = self.buildings.as_ref()?.first_bought.contains(&index);
        self.first_metal(kind).filter(|_| !bought)
    }

    /// What one more of this kind costs now.
    fn price_now(&self, kind: &BuildingKind) -> Price {
        Price {
            metal: self.first_metal_now(kind).unwrap_or(kind.price.metal),
            ..kind.price.clone()
        }
    }

    fn find_kind(&self, name: &str) -> Option<usize> {
        self.building_kinds().position(|kind| kind.name == name)
    }

    pub(crate) fn has_building_kind(&self, name: &str) -> bool {
        self.find_kind(name).is_some()
    }

    /// What slag of size 1 takes off a building of this kind that has no upgrade.
    pub(crate) fn usual_damage_to(&self, name: &str) -> u32 {
        let kind = self.building_kinds().find(|kind| kind.name == name);
        kind.map_or(0, |kind| kind.damage_per_size)
    }

    /// Takes a building out of use for as long as it took to build, and returns when that ends.
    /// Its health and what is in it stay as they are.
    pub(crate) fn rebuild(&mut self, id: u32) -> u32 {
        let index = self.find_building(id).expect("only what stands is rebuilt");
        let seconds = self.kind_of(&self.placed()[index]).build_seconds;
        let ready = self.clock.step + seconds * STEPS_PER_SECOND;
        self.placed_mut()[index].ready_on_step = ready;
        self.work_changed(id);
        ready
    }

    /// What a new part adds to its full health is whole, and nothing has more than its full health.
    pub(crate) fn change_building_health(&mut self, id: u32, before: u32, full: u32) {
        let found = self.placed_mut().iter_mut().find(|other| other.id == id);
        if let Some(building) = found {
            building.health = (building.health + full.saturating_sub(before)).min(full);
        }
    }

    fn find_building(&self, id: u32) -> Result<usize, RefusedReason> {
        let found = self.placed().iter().position(|other| other.id == id);
        found.ok_or(RefusedReason::NoSuchBuilding)
    }

    /// Whether nobody has seen part of this place.
    pub(crate) fn is_unseen(&self, tiles: Tiles) -> bool {
        tiles.on_map() && !tiles.each().all(|middle| self.is_seen(middle))
    }

    /// The place comes before the price, so that a player with too little metal still learns
    /// which places are good.
    fn may_build(&self, kind: &BuildingKind, tiles: Tiles) -> Result<(), RefusedReason> {
        match self.may_stand(tiles) {
            // A drill can't choose its ground, so it holds on to any slope.
            Err(RefusedReason::TooSteep) if self.made_by_kind(&kind.name).1 => {}
            other => other?,
        }
        let price = self.price_now(kind);
        if self.salvage.metal < price.metal {
            return Err(RefusedReason::NotEnoughMetal);
        }
        if self.salvage.rare_metal < price.rare_metal {
            return Err(RefusedReason::NotEnoughRareMetal);
        }
        Ok(())
    }

    /// Whether the place is good for a building or a memorial, whatever it costs.
    pub(crate) fn may_stand(&self, tiles: Tiles) -> Result<(), RefusedReason> {
        self.may_move(tiles, None)
    }

    /// Whether this place is good and free. The building that would move there does not count.
    fn may_move(&self, tiles: Tiles, moving: Option<u32>) -> Result<(), RefusedReason> {
        if !tiles.on_map() {
            return Err(RefusedReason::OutsideMap);
        }
        // Before the rest, which would tell the player about ground nobody has seen.
        if self.is_unseen(tiles) {
            return Err(RefusedReason::NotSeen);
        }
        if self.is_taken(tiles, moving) {
            return Err(RefusedReason::TileTaken);
        }
        self.check_ground(tiles)
    }

    /// Whether something already stands there. The only place that decides it.
    pub(crate) fn is_taken(&self, tiles: Tiles, moving: Option<u32>) -> bool {
        let others = (self.placed().iter()).filter(|other| Some(other.id) != moving);
        let mut others = others.map(|other| other.tiles).chain(self.memorial_tiles());
        self.is_on_pad(tiles)
            || others.any(|other| other.overlaps(tiles))
            || self.belt_lies_on(tiles)
            || self.vent_lies_on(tiles)
    }

    /// Whether a building, a memorial or a vent takes up any of these tiles.
    pub(crate) fn something_stands_on(&self, tiles: Tiles) -> bool {
        let mut taken = self.building_tiles().chain(self.memorial_tiles());
        taken.any(|other| other.overlaps(tiles)) || self.vent_lies_on(tiles)
    }

    pub(crate) fn kind_of_building(&self, id: u32) -> Result<&BuildingKind, RefusedReason> {
        Ok(self.kind_of(&self.placed()[self.find_building(id)?]))
    }

    pub(crate) fn tiles_of(&self, id: u32) -> Option<Tiles> {
        Some(self.placed()[self.find_building(id).ok()?].tiles)
    }

    pub(crate) fn building_ids(&self) -> impl Iterator<Item = u32> {
        self.placed().iter().map(|building| building.id)
    }

    /// Whether it still stands and the blast of slag that lands here would reach it.
    pub(crate) fn blast_reaches_building(&self, id: u32, lands_at: Point, blast: i32) -> bool {
        let mut placed = self.placed().iter();
        placed.any(|other| {
            other.id == id
                && other.health > 0
                && other.tiles.nearest(lands_at).within(blast, lands_at)
        })
    }

    /// Whether it is finished and not broken.
    pub(crate) fn is_in_use(&self, id: u32) -> bool {
        let mut placed = self.placed().iter();
        placed.any(|other| {
            other.id == id && other.health > 0 && other.ready_on_step <= self.clock.step
        })
    }

    /// Makes a building ready now if it would be by this step. Only for buildings that make
    /// nothing, because `chains/` is not told.
    pub(crate) fn finish_building(&mut self, id: u32, by: u32) {
        let step = self.clock.step;
        let mut placed = self.placed_mut().iter_mut();
        if let Some(building) = placed.find(|other| other.id == id)
            && (step..=by).contains(&building.ready_on_step)
        {
            building.ready_on_step = step;
        }
    }

    pub(crate) fn buildings_ready_now(&self) -> Vec<u32> {
        let placed = self.placed().iter();
        let ready = placed.filter(|other| other.ready_on_step == self.clock.step);
        ready.map(|building| building.id).collect()
    }

    /// How much of its metal comes back when the player takes something down.
    pub(crate) fn refund_percent(&self) -> u32 {
        let rules = self.rules.buildings.as_ref();
        rules.map_or(0, |all| all.refund_percent)
    }

    pub(crate) fn is_on_pad(&self, tiles: Tiles) -> bool {
        // One less, so that a building may touch the edge.
        let inside = (self.rules.pad.radius - 1).max(0);
        self.pad.at.within(inside, tiles.nearest(self.pad.at))
    }

    /// Whether the land there could hold something, whatever else stands on it.
    pub(crate) fn could_stand(&self, tiles: Tiles) -> bool {
        tiles.on_map() && !self.is_on_pad(tiles) && self.check_ground(tiles).is_ok()
    }

    /// The tiles under every building.
    pub(crate) fn building_tiles(&self) -> impl Iterator<Item = Tiles> {
        self.placed().iter().map(|building| building.tiles)
    }

    /// The difference in height between these tiles, or `None` if slag lies molten on one of them
    /// or one is off the map.
    pub(crate) fn rise_under(&self, tiles: Tiles) -> Option<i32> {
        let (mut lowest, mut highest) = (i32::MAX, i32::MIN);
        for y in tiles.y..tiles.y + tiles.depth {
            for x in tiles.x..tiles.x + tiles.width {
                let at = TilePos {
                    x: x as _,
                    y: y as _,
                };
                let tile = self.region.tile(at)?;
                if tile.ground == Ground::MoltenSlag {
                    return None;
                }
                lowest = lowest.min(tile.height.into());
                highest = highest.max(tile.height.into());
            }
        }
        Some(highest - lowest)
    }

    /// Whether the land is solid and level enough, or else why not. The tiles must be on the map.
    fn check_ground(&self, tiles: Tiles) -> Result<(), RefusedReason> {
        let steepest = self.rules.buildings.as_ref().map_or(0, |all| all.steepest);
        let rise = self.rise_under(tiles).ok_or(RefusedReason::MoltenSlag)?;
        if rise > steepest {
            return Err(RefusedReason::TooSteep);
        }
        Ok(())
    }

    fn place_building(&mut self, name: &str, x: i32, y: i32) -> Result<(), RefusedReason> {
        let index = self.find_kind(name).ok_or(RefusedReason::NoSuchKind)?;
        let at = on_map(x, y)?;
        let kind = self.building_kind(index);
        let around = Tiles::around(at, kind.width, kind.depth);
        let (tiles, ground) = self.move_onto_deposit(kind, around);
        ground?;
        self.may_build(kind, tiles)?;
        let (price, health) = (self.price_now(kind), kind.health);
        let at_first_price = self.first_metal_now(kind).is_some();
        let ready_on_step = self.clock.step + kind.build_seconds * STEPS_PER_SECOND;

        let id = self.add_building(index, tiles, health, ready_on_step);
        if at_first_price {
            let buildings = self.buildings.as_mut();
            let buildings = buildings.expect("one was just added");
            let building = buildings.placed.last_mut();
            building.expect("it was just added").at_first_price = true;
            let place = buildings.first_bought.partition_point(|&kind| kind < index);
            buildings.first_bought.insert(place, index);
        }
        self.salvage.metal -= price.metal;
        self.salvage.rare_metal -= price.rare_metal;
        let Point { x, y } = tiles.middle();
        self.tell(BuildingEvent::BuildingPlaced {
            building: id,
            kind: name.to_owned(),
            x,
            y,
            ready_at_step: ready_on_step,
        });
        self.all_learn_of(id);
        self.show_zones();
        // The player may have just spent what a treatment would have cost.
        self.rescue_if_stuck();
        Ok(())
    }

    fn add_building(&mut self, kind: usize, tiles: Tiles, health: u32, ready_on_step: u32) -> u32 {
        let buildings = self.buildings.as_mut();
        let buildings = buildings.expect("there are kinds only while buildings are on");
        buildings.last += 1;
        let id = buildings.last;
        buildings.placed.push(Building {
            id,
            kind,
            tiles,
            health,
            ready_on_step,
            at_first_price: false,
        });
        id
    }

    /// The features that keep something for each building of theirs.
    fn all_learn_of(&mut self, id: u32) {
        self.work_placed(id);
        self.gun_placed(id);
        self.mortar_placed(id);
        self.store_placed(id);
    }

    /// Puts up something that is there as the run starts, at no cost. Returns its id. The kind must
    /// be in the rules.
    pub(crate) fn leave_building(&mut self, name: &str, tiles: Tiles) -> u32 {
        let index = self.find_kind(name).expect("the rules have this kind");
        let health = self.building_kind(index).health;
        let id = self.add_building(index, tiles, health, 0);
        self.all_learn_of(id);
        id
    }

    /// Whether there has ever been a building with this id.
    pub(crate) fn had_building(&self, id: u32) -> bool {
        let last = self.buildings.as_ref().map_or(0, |all| all.last);
        (1..=last).contains(&id)
    }

    /// The metal that taking it down would give back now, without that of its belts.
    fn refund_for(&self, building: &Building) -> u32 {
        if self.is_lost_property(building.id) {
            return 0;
        }
        let kind = self.kind_of(building);
        let percent = u64::from(self.refund_percent());
        // Half of what was paid, not of what the next one costs.
        let first = self.first_metal(kind).filter(|_| building.at_first_price);
        let paid = first.unwrap_or(kind.price.metal);
        let worth = u64::from(paid) * percent * u64::from(building.health);
        (worth / (100 * u64::from(self.full_building_health(building.id)))) as u32
    }

    pub(crate) fn remove_building(&mut self, id: u32) -> Result<(), RefusedReason> {
        let index = self.find_building(id)?;
        self.work_removed(id);
        let building = &self.placed()[index];
        let metal = self.refund_for(building);
        let Point { x, y } = building.tiles.middle();
        if let Some(buildings) = &mut self.buildings {
            buildings.placed.remove(index);
        }
        self.salvage.metal += metal;
        self.tell(BuildingEvent::BuildingRemoved {
            building: id,
            x,
            y,
            metal,
        });
        // At once, so that no crew is ever on its way to a building that is gone.
        for task in [
            Task::RepairBuilding { building: id },
            Task::FetchCharge { building: Some(id) },
        ] {
            self.end_tasks(task, FinishedReason::BuildingRemoved);
        }
        self.gun_removed(id);
        self.upgrade_removed(id);
        Ok(())
    }

    pub(crate) fn buildings_ready(&mut self) {
        for index in 0..self.placed().len() {
            let building = &self.placed()[index];
            if building.ready_on_step == self.clock.step && building.health > 0 {
                let Point { x, y } = building.tiles.middle();
                self.tell(BuildingEvent::BuildingReady {
                    building: building.id,
                    x,
                    y,
                });
            }
        }
    }

    /// A blast reaches a building if it reaches any part of it. A shield protects a building if
    /// it covers the middle, as with the pad.
    pub(crate) fn damage_buildings(&mut self, zone: &Zone, toll: &mut Toll) {
        let blast = zone.size as i32 * self.rules.falls.blast_radius_per_size;
        for index in 0..self.placed().len() {
            let building = &self.placed()[index];
            let nearest = building.tiles.nearest(zone.lands_at);
            if building.health == 0 || !nearest.within(blast, zone.lands_at) {
                continue;
            }
            let (id, at) = (building.id, building.tiles.middle());
            let usual = self.kind_of(building).damage_per_size;
            let damage = zone.size * self.building_damage_per_size(id, usual);
            let Point { x, y } = at;
            let rest = self.past_wall(zone, at, toll);
            if rest.is_nothing() {
                continue;
            }
            let (cover, shield) = match self.stop_blast(zone, at, toll) {
                Ok(shield) => {
                    self.tell(BuildingEvent::BuildingSaved {
                        building: id,
                        shield,
                        zone: zone.id,
                        x,
                        y,
                        size: toll.size,
                    });
                    continue;
                }
                Err(why) => why,
            };
            let building = &mut self.placed_mut()[index];
            let damage = rest.of(damage).min(building.health);
            building.health -= damage;
            let health = building.health;
            self.tell(BuildingEvent::BuildingDamaged {
                building: id,
                zone: zone.id,
                x,
                y,
                size: toll.size,
                damage,
                health,
                cover,
                shield,
            });
            self.work_changed(id);
        }
    }

    /// Whether slag that does harm this far could hurt a building.
    pub(crate) fn could_hurt_building(&self, at: Point, blast: i32) -> bool {
        self.placed()
            .iter()
            .any(|building| building.health > 0 && building.tiles.nearest(at).within(blast, at))
    }

    /// The middle of each building that is not in ruins.
    pub(crate) fn standing_buildings(&self) -> impl Iterator<Item = Point> {
        let placed = self.placed().iter();
        placed
            .filter(|building| building.health > 0)
            .map(|building| building.tiles.middle())
    }

    /// Its health now and at most. A crew's task never names a building that is gone.
    pub(crate) fn building_health(&self, id: u32) -> (u32, u32) {
        let index = self.find_building(id);
        let building = &self.placed()[index.expect("removing a building ends its repairs")];
        (building.health, self.full_building_health(id))
    }

    pub(crate) fn building_repaired(&mut self, id: u32, crew: u32, health: u32) {
        let Point { x, y } = self.set_building_health(id, health);
        self.tell(BuildingEvent::BuildingRepaired {
            building: id,
            crew,
            x,
            y,
            health,
        });
    }

    /// For repairs. Returns where its middle is.
    pub(crate) fn set_building_health(&mut self, id: u32, health: u32) -> Point {
        let found = self.placed_mut().iter_mut().find(|other| other.id == id);
        let building = found.expect("removing a building ends its repairs");
        building.health = health;
        let middle = building.tiles.middle();
        self.work_changed(id);
        middle
    }

    pub(crate) fn building_middle(&self, id: u32) -> Result<Point, RefusedReason> {
        Ok(self.placed()[self.find_building(id)?].tiles.middle())
    }

    /// Moves it to a place that is good and free, and says where its middle was.
    pub(crate) fn stand_building_at(&mut self, id: u32, to: Point) -> Point {
        let index = self.find_building(id).expect("only what stands is moved");
        let building = &self.placed()[index];
        let from = building.tiles.middle();
        let kind = self.kind_of(building);
        let tiles = Tiles::around(to, kind.width, kind.depth);
        self.placed_mut()[index].tiles = tiles;
        from
    }

    /// The unbroken building nearest to this place, if any part of it is within reach. Of two
    /// equally near, the older.
    pub(crate) fn building_within(&self, reach: i32, at: Point) -> Option<u32> {
        let standing = self.placed().iter().filter(|building| building.health > 0);
        let near = standing.map(|building| (building.tiles.nearest(at), building.id));
        let near = near.filter(|(nearest, _)| at.within(reach, *nearest));
        near.min_by_key(|(nearest, id)| (at.squared_distance(*nearest), *id))
            .map(|(_, id)| id)
    }

    /// The middle of a building that is not broken.
    pub(crate) fn standing_building(&self, id: u32) -> Option<Point> {
        let mut placed = self.placed().iter();
        let building = placed.find(|building| building.id == id && building.health > 0);
        building.map(|building| building.tiles.middle())
    }

    /// Takes this off a building, and says how much it was and what is left.
    pub(crate) fn hit_building(&mut self, id: u32, most: u32) -> (u32, u32) {
        let index = self.find_building(id).expect("only what stands is hit");
        let building = &mut self.placed_mut()[index];
        let damage = most.min(building.health);
        building.health -= damage;
        let health = building.health;
        self.work_changed(id);
        (damage, health)
    }

    /// Whether a repair of this building goes to this place.
    pub(crate) fn building_stands_at(&self, id: u32, at: Point) -> bool {
        self.placed()
            .iter()
            .any(|other| other.id == id && other.tiles.middle() == at)
    }

    fn tell(&mut self, event: BuildingEvent) {
        self.say(EventKind::Buildings(event));
    }

    pub(crate) fn buildings_view(&self) -> Option<BuildingsView> {
        self.buildings.as_ref()?;
        let kind_view = |kind: &BuildingKind| {
            let (makes, on_deposit) = self.made_by_kind(&kind.name);
            KindView {
                makes,
                on_deposit,
                powers: self.powered_by_kind(&kind.name),
                kind: kind.name.clone(),
                width: kind.width,
                depth: kind.depth,
                price: self.price_now(kind),
                usual_metal: self.first_metal_now(kind).map(|_| kind.price.metal),
                build_seconds: kind.build_seconds,
                max_health: kind.health,
                damage_per_size: kind.damage_per_size,
                gun: self.gun_kind_view(&kind.name),
                mortar: self.mortar_kind_view(&kind.name),
                store: self.store_kind_view(&kind.name),
                mast: self.mast_kind_view(&kind.name),
            }
        };
        let view = |building: &Building| {
            let kind = self.kind_of(building);
            let tiles = building.tiles;
            let middle = tiles.middle();
            BuildingView {
                id: building.id,
                kind: kind.name.clone(),
                x: middle.x,
                y: middle.y,
                tile_x: tiles.x,
                tile_y: tiles.y,
                width: tiles.width,
                depth: tiles.depth,
                health: building.health,
                max_health: self.full_building_health(building.id),
                ready_at_step: building.ready_on_step,
                refund: self.refund_for(building),
                gun: self.gun_view(building.id),
                mortar: self.mortar_view(building.id),
            }
        };
        Some(BuildingsView {
            kinds: self.building_kinds().map(kind_view).collect(),
            placed: self.placed().iter().map(view).collect(),
        })
    }

    pub(crate) fn check_saved_buildings(&self) -> Result<(), String> {
        ensure(
            self.rules.buildings.is_some() == self.buildings.is_some(),
            "buildings are both on and off",
        )?;
        let Some(buildings) = &self.buildings else {
            return Ok(());
        };
        ensure(buildings.last <= MOST_IDS, "the number of buildings")?;
        let may_be_first = |&index: &usize| {
            let kind = self.building_kinds().nth(index);
            kind.is_some_and(|kind| self.first_metal(kind).is_some())
        };
        let first = &buildings.first_bought;
        ensure(
            first.is_sorted_by(|a, b| a < b) && first.iter().all(may_be_first),
            "which first buildings were bought",
        )?;
        let mut last = 0;
        for (index, building) in buildings.placed.iter().enumerate() {
            let tiles = building.tiles;
            let kind = self.building_kinds().nth(building.kind);
            // The size comes first, because the other checks count on it.
            ensure(
                kind.is_some_and(|kind| {
                    tiles.width == kind.width
                        && tiles.depth == kind.depth
                        && building.health <= self.full_building_health(building.id)
                        && building.ready_on_step
                            <= self.clock.step + kind.build_seconds * STEPS_PER_SECOND
                }),
                "a building",
            )?;
            let drills = kind.is_some_and(|kind| self.made_by_kind(&kind.name).1);
            let holds = drills
                && tiles.on_map()
                && !self.is_on_pad(tiles)
                && self.rise_under(tiles).is_some();
            ensure(holds || self.could_stand(tiles), "where a building stands")?;
            ensure(
                building.id > last && building.id <= buildings.last,
                "the id of a building",
            )?;
            last = building.id;
            let mut older = buildings.placed[..index].iter();
            // The first one came before all others of its kind.
            ensure(
                !building.at_first_price
                    || first.contains(&building.kind)
                        && older.clone().all(|other| other.kind != building.kind),
                "the price of a building",
            )?;
            ensure(
                !older.any(|other| other.tiles.overlaps(tiles)),
                "two buildings on one tile",
            )?;
        }
        Ok(())
    }
}
