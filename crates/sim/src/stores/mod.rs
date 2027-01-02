//! Storehouses: a belt can end at one, and guns and crews nearby take from its shelves.
//!
//! What lies on the shelves is part of the flows in [`crate::chains`]. This folder says who takes
//! from them, and what happens when one is broken: everything in it is lost, and powder blows up.

mod messages;
mod rules;
#[cfg(test)]
mod tests;

pub use messages::{LostGoods, StoreEvent, StoreKindView, StoreView};
pub use rules::{ExplosionRules, StoreKind, StoreRules};

use crate::point::Point;
use crate::sim::Sim;
use crate::waves::By;
use crate::{EventKind, Phase, RefusedReason};

/// Raise this when `StoreRules` changes shape or meaning. The goods are saved with the chains.
pub(crate) const VERSION: u32 = 2;

const KNOWN: &str = "a storehouse stands while its goods are known";

/// What the storehouses in use have of one kind of goods. Whoever is to take some asks here which
/// of them it gets it from.
pub(crate) struct Shelves(Vec<Shelf>);

struct Shelf {
    building: u32,
    at: Point,
    reach: i32,
    left: u32,
}

impl Shelves {
    /// Takes this much from the nearest storehouse that reaches this place and has enough. Of two
    /// equally near, the older.
    pub(crate) fn take_near(&mut self, at: Point, count: u32) -> Option<u32> {
        let near = self.0.iter_mut();
        let near = near.filter(|shelf| shelf.left >= count && shelf.at.within(shelf.reach, at));
        let shelf = near.min_by_key(|shelf| (shelf.at.squared_distance(at), shelf.building))?;
        shelf.left -= count;
        Some(shelf.building)
    }
}

impl Sim {
    pub(crate) fn store_kind(&self, name: &str) -> Option<&StoreKind> {
        let mut kinds = self.rules.stores.iter().flat_map(|all| &all.kinds);
        kinds.find(|kind| kind.building.name == name)
    }

    /// `None` for a building that is no storehouse.
    pub(crate) fn storehouse(&self, building: u32) -> Result<Option<&StoreKind>, RefusedReason> {
        Ok(self.store_kind(&self.kind_of_building(building)?.name))
    }

    pub(crate) fn shelves(&self, goods: &str) -> Shelves {
        let stores = self.store_ids().into_iter();
        let shelves = stores.filter(|&id| self.is_in_use(id)).filter_map(|id| {
            Some(Shelf {
                building: id,
                at: self.building_middle(id).ok()?,
                reach: self.storehouse(id).ok()??.reach,
                left: self.goods_in_store(id, goods),
            })
        });
        Shelves(shelves.collect())
    }

    /// Empties every storehouse that is in ruins. What can blow up does.
    pub(crate) fn broken_stores_explode(&mut self) {
        for building in self.store_ids() {
            if self.building_health(building).0 == 0 {
                self.lose_store(building);
            }
        }
    }

    /// Whether a storehouse with something in it that explodes is in reach of slag that lands here.
    pub(crate) fn may_set_off_store(&self, lands_at: Point, blast: i32) -> bool {
        let Some(stores) = &self.rules.stores else {
            return false;
        };
        self.store_ids().into_iter().any(|id| {
            self.goods_in_store(id, &stores.explosion.goods) > 0
                && self.blast_reaches_building(id, lands_at, blast)
        })
    }

    fn lose_store(&mut self, building: u32) {
        let Ok(Some(kind)) = self.storehouse(building) else {
            return;
        };
        let names = kind.goods.clone();
        let mut lost = Vec::new();
        for goods in names {
            let count = self.goods_in_store(building, &goods);
            if count > 0 {
                self.spend_store(building, &goods, count);
                lost.push(LostGoods { goods, count });
            }
        }
        if lost.is_empty() {
            return;
        }
        let at = self.building_middle(building).expect(KNOWN);
        let blast = self.rules.stores.as_ref().expect(KNOWN).explosion.clone();
        let explodes = lost.iter().find(|all| all.goods == blast.goods);
        let count = explodes.map_or(0, |all| all.count);
        let Point { x, y } = at;
        self.tell_store(StoreEvent::StoreLost {
            building,
            x,
            y,
            goods: lost,
        });
        let damage = count * blast.damage_each;
        if damage == 0 {
            return;
        }
        self.tell_store(StoreEvent::StoreExploded {
            building,
            x,
            y,
            goods: blast.goods,
            count,
            radius: blast.radius,
            damage,
        });
        let stood: Vec<bool> = self.crews.iter().map(|crew| crew.health > 0).collect();
        self.explosion_hurts_crews(building, at, blast.radius, damage);
        self.explosion_hurts_fighters(building, at, blast.radius, damage);
        for (enemy, place) in self.enemies_at() {
            if place.within(blast.radius, at) {
                self.hurt_enemy(enemy, damage, By::Building(building));
            }
        }
        self.explosion_hurts_buildings(building, at, blast.radius, damage);
        self.explosion_hurts_shields(building, at, blast.radius, damage);
        for (belt, Point { x, y }) in self.cut_belts_around(at, blast.radius) {
            self.tell_store(StoreEvent::ExplosionCutBelt {
                building,
                belt,
                x,
                y,
            });
        }
        // An enemy can break it in the calm.
        if self.clock.phase == Phase::Calm {
            self.care_for_downed(&stood);
        }
    }

    fn explosion_hurts_crews(&mut self, building: u32, from: Point, radius: i32, most: u32) {
        for index in 0..self.crews.len() {
            let crew = &self.crews[index];
            if crew.health == 0
                || crew.is_sheltered()
                || self.site_around(crew).is_some()
                || !crew.at.within(radius, from)
            {
                continue;
            }
            let task = crew.task;
            let crew = &mut self.crews[index];
            let damage = most.min(crew.health);
            crew.health -= damage;
            if crew.health == 0 {
                crew.stop(self.clock.step);
            }
            let (id, at, health) = (crew.id, crew.at, crew.health);
            self.tell_store(StoreEvent::ExplosionHurtCrew {
                building,
                crew: id,
                x: at.x,
                y: at.y,
                damage,
                health,
            });
            if health == 0 {
                self.put_down(id, task);
                self.drop_load(index);
                self.get_out(id);
            }
        }
    }

    fn explosion_hurts_shields(&mut self, building: u32, from: Point, radius: i32, most: u32) {
        for index in 0..self.shields.len() {
            let shield = &mut self.shields[index];
            if shield.health == 0 || !shield.at.within(radius, from) {
                continue;
            }
            let damage = most.min(shield.health);
            shield.health -= damage;
            let (id, Point { x, y }, health) = (shield.id, shield.at, shield.health);
            self.tell_store(StoreEvent::ExplosionHurtShield {
                building,
                shield: id,
                x,
                y,
                damage,
                health,
            });
        }
    }

    fn explosion_hurts_buildings(&mut self, building: u32, from: Point, radius: i32, most: u32) {
        let stores = self.store_ids();
        let others = self.building_ids().filter(|&other| {
            !stores.contains(&other) && self.blast_reaches_building(other, from, radius)
        });
        for other in others.collect::<Vec<_>>() {
            let (damage, health) = self.hit_building(other, most);
            let Point { x, y } = self.building_middle(other).expect("it was just hit");
            self.tell_store(StoreEvent::ExplosionHurtBuilding {
                building,
                other,
                x,
                y,
                damage,
                health,
            });
        }
    }

    fn tell_store(&mut self, event: StoreEvent) {
        self.say(EventKind::Stores(event));
    }

    pub(crate) fn store_kind_view(&self, name: &str) -> Option<StoreKindView> {
        let kind = self.store_kind(name)?;
        let explosion = &self.rules.stores.as_ref()?.explosion;
        Some(StoreKindView {
            goods: kind.goods.clone(),
            holds: kind.holds,
            reach: kind.reach,
            explodes: explosion.goods.clone(),
            explosion_radius: explosion.radius,
            damage_each: explosion.damage_each,
            only_leftovers: kind.only_leftovers,
        })
    }

    /// `None` while storehouses are off.
    pub(crate) fn store_views(&self) -> Option<Vec<StoreView>> {
        self.rules.stores.as_ref()?;
        let views = self.store_ids().into_iter().map(|building| StoreView {
            building,
            stocks: self.stocks_in_store(building),
        });
        Some(views.collect())
    }
}
