//! Fighters with a plow instead of a gun. Players know them as ram rigs.
//!
//! A ram hits harder than a guard rig, but only what is close to it. Each hit shoves the enemy back
//! the way it came, or towards slag that is about to land. In all other things it is a fighter: it
//! has an id among them, takes the same orders and counts towards the same limit. So
//! [`crate::fighters`] holds where it is and its health, and this folder only what makes it a ram.

mod messages;
mod rules;
#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

pub use messages::{RamEvent, RamOrder, RamView, RamsView};
pub use rules::RamRules;

use crate::falls::Zone;
use crate::paths::Ways;
use crate::point::Point;
use crate::save::ensure;
use crate::sim::Sim;
use crate::waves::By;
use crate::{EventKind, MAP_SIZE, RefusedReason, STEPS_PER_SECOND};

/// Raise this when what a save holds of this feature changes shape or meaning.
pub(crate) const VERSION: u32 = 1;

/// How finely a shove looks for what is in its way, in position units.
const STRIDE: u32 = 64;

/// `None` in [`Sim`] while the feature is off.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Rams {
    /// By the id of the fighter.
    all: Vec<Ram>,
    /// When each one on order is ready, the oldest first.
    on_order: Vec<u32>,
    /// Enemies that were shoved not long ago.
    shoved: Vec<Shoved>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Ram {
    fighter: u32,
    shoves_from_step: u32,
}

/// Kept until the enemy can be shoved again and is back on its way or at the pad, so that the ram
/// gets the credit for slag that hits it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Shoved {
    enemy: u32,
    fighter: u32,
    again_from_step: u32,
}

/// Where a shove takes an enemy.
struct Shove {
    to: Point,
    /// How much of its way it has to walk again after that, in position units.
    back: u32,
    zone: Option<u32>,
}

/// The distances at which a shove of this length looks for what is in its way.
fn distances(length: u32) -> impl Iterator<Item = u32> {
    (STRIDE..length).step_by(STRIDE as usize).chain([length])
}

impl Sim {
    pub(crate) fn start_rams(&mut self) {
        self.rams = self.rules.rams.as_ref().map(|_| Rams::default());
        self.find_ram_ways();
    }

    /// Enemies go round obstacles, also while crews walk straight over them. Working out where
    /// they can walk is slow, so it is kept for the whole run.
    pub(crate) fn find_ram_ways(&mut self) {
        let needed = self.rams.is_some() && self.ways.is_none();
        self.ram_ways = needed.then(|| Ways::new(&self.region));
    }

    pub(crate) fn order_ram(&mut self, order: &RamOrder) -> Result<(), RefusedReason> {
        let RamOrder::BuyRam = order;
        let rules = self.rules.rams.as_ref().ok_or(RefusedReason::SwitchedOff)?;
        let (metal, ready_at_step) = self.pay_for_fighter(rules.metal_cost)?;
        if let Some(rams) = &mut self.rams {
            rams.on_order.push(ready_at_step);
        }
        let Point { x, y } = self.pad.at;
        self.tell_of_ram(RamEvent::RamBought {
            metal,
            x,
            y,
            ready_at_step,
        });
        Ok(())
    }

    fn tell_of_ram(&mut self, event: RamEvent) {
        self.say(EventKind::Rams(event));
    }

    pub(crate) fn rams_on_order(&self) -> &[u32] {
        self.rams.as_ref().map_or(&[], |rams| &rams.on_order)
    }

    /// The rules for this fighter if it is a ram.
    pub(crate) fn ram_rules(&self, fighter: u32) -> Option<&RamRules> {
        let mut all = self.rams.iter().flat_map(|rams| &rams.all);
        let is_ram = all.any(|ram| ram.fighter == fighter);
        self.rules.rams.as_ref().filter(|_| is_ram)
    }

    pub(crate) fn rams_ready(&mut self) {
        let step = self.clock.step;
        while let Some(rams) = &mut self.rams
            && rams.on_order.first().is_some_and(|&ready| ready <= step)
        {
            rams.on_order.remove(0);
            let health = self.rules.rams.as_ref().map_or(1, |rules| rules.health);
            let Some((fighter, Point { x, y })) = self.add_fighter(health) else {
                return;
            };
            if let Some(rams) = &mut self.rams {
                rams.all.push(Ram {
                    fighter,
                    shoves_from_step: step,
                });
            }
            self.tell_of_ram(RamEvent::RamReady { fighter, x, y });
        }
    }

    pub(crate) fn ram_lost(&mut self, fighter: u32) {
        if let Some(rams) = &mut self.rams {
            rams.all.retain(|ram| ram.fighter != fighter);
        }
    }

    /// Before anything can shove an enemy or hit it in this step.
    pub(crate) fn forget_shoves(&mut self) {
        let Some(rams) = &self.rams else {
            return;
        };
        if rams.shoved.is_empty() {
            return;
        }
        let step = self.clock.step;
        let counts = |one: &&Shoved| {
            let is_aside = self.is_aside(one.enemy);
            is_aside.is_some_and(|is_aside| {
                // At the pad it stays where it is, so it would count for ever.
                let comes_back = is_aside && !self.at_pad(self.enemy_there(one.enemy).0);
                comes_back || step < one.again_from_step
            })
        };
        let shoved = rams.shoved.iter().filter(counts).cloned().collect();
        if let Some(rams) = &mut self.rams {
            rams.shoved = shoved;
        }
    }

    /// Every ram that is ready shoves one enemy, also on its way.
    pub(crate) fn rams_shove(&mut self) {
        let (Some(rules), Some(rams)) = (&self.rules.rams, &self.rams) else {
            return;
        };
        let step = self.clock.step;
        let (every, again) = (rules.shove_every_seconds, rules.again_after_seconds);
        let damage = rules.damage;
        let ready = rams.all.iter().filter(|ram| ram.shoves_from_step <= step);
        let ready: Vec<u32> = ready.map(|ram| ram.fighter).collect();
        for fighter in ready {
            // Asked again for each, because the one before may have shoved the same enemy.
            let Some((enemy, shove)) = self.next_shove(fighter) else {
                continue;
            };
            let Some(Point { x, y }) = self.fighter_at(fighter) else {
                continue;
            };
            let (from, _) = self.enemy_there(enemy);
            let to = shove.to;
            if let Some(rams) = &mut self.rams {
                for ram in &mut rams.all {
                    if ram.fighter == fighter {
                        ram.shoves_from_step = step + every * STEPS_PER_SECOND;
                    }
                }
                rams.shoved.retain(|one| one.enemy != enemy);
                rams.shoved.push(Shoved {
                    enemy,
                    fighter,
                    again_from_step: step + again * STEPS_PER_SECOND,
                });
            }
            self.tell_of_ram(RamEvent::EnemyShoved {
                fighter,
                x,
                y,
                enemy,
                from_x: from.x,
                from_y: from.y,
                to_x: to.x,
                to_y: to.y,
                zone: shove.zone,
            });
            self.put_enemy(enemy, to, shove.back);
            if damage > 0 {
                self.hurt_enemy(enemy, damage, By::Fighter(fighter));
            }
        }
    }

    /// The nearest enemy that this ram can shove, and where to.
    fn next_shove(&self, fighter: u32) -> Option<(u32, Shove)> {
        let (rules, rams) = (self.rules.rams.as_ref()?, self.rams.as_ref()?);
        let step = self.clock.step;
        let was_shoved = |enemy: u32| {
            let mut shoved = rams.shoved.iter();
            shoved.any(|one| one.enemy == enemy && step < one.again_from_step)
        };
        let mut near = self.enemies_in_reach_of(fighter);
        near.retain(|&enemy| !was_shoved(enemy));
        if near.is_empty() {
            return None;
        }
        let ways = self.ways.as_ref().or(self.ram_ways.as_ref())?;
        near.into_iter()
            .find_map(|enemy| Some((enemy, self.shove(rules, ways, enemy)?)))
    }

    /// Towards a landing zone if one is near, and else back along its way. `None` if it would not
    /// move at all.
    fn shove(&self, rules: &RamRules, ways: &Ways, enemy: u32) -> Option<Shove> {
        let (at, _) = self.enemy_there(enemy);
        let length = rules.shove as u32;
        if let Some((zone, aim)) = self.zone_to_shove_to(at, rules.zone_within) {
            let away = at.distance(aim) as u32;
            if away < STRIDE {
                // It is there already, and back would be out of danger.
                return None;
            }
            let back_to = self.on_way(enemy, 0)?;
            let mut places = self.places_towards(ways, at, aim, length.min(away));
            places.retain(|&to| self.can_walk_back(ways, to, back_to));
            if let Some(&to) = places.last() {
                return Some(Shove {
                    to,
                    back: 0,
                    zone: Some(zone),
                });
            }
        }
        if self.is_aside(enemy)? {
            return self.shove_further_back(ways, enemy, at, length);
        }
        // The way itself is always open, so only walls can stop it.
        let mut from = at;
        let mut shove = None;
        for back in distances(length) {
            let Some(to) = self.on_way(enemy, back) else {
                break;
            };
            if self.wall_between_places(from, to) {
                break;
            }
            if to != at {
                shove = Some(Shove {
                    to,
                    back,
                    zone: None,
                });
            }
            from = to;
        }
        shove
    }

    /// Shoves an enemy back that is beside its way. That always leaves it with more to walk than
    /// before, but never with more than the length of the shove on top.
    fn shove_further_back(&self, ways: &Ways, enemy: u32, at: Point, length: u32) -> Option<Shove> {
        let aside = at.distance(self.on_way(enemy, 0)?) as u32;
        let walked = self.walked_by(enemy);
        let aim = self.on_way(enemy, walked.min(aside + length))?;
        let places = self.places_towards(ways, at, aim, length);
        places.into_iter().rev().find_map(|to| {
            let most = aside + at.distance(to) as u32;
            // It comes back to its way as far back as it can.
            let backs = (0..=walked.min(most)).rev().step_by(STRIDE as usize);
            let mut shoves = backs.filter_map(|back| {
                let back_to = self.on_way(enemy, back)?;
                let to_walk = to.distance(back_to) as u32 + back;
                let counts =
                    (aside + 1..=most).contains(&to_walk) && self.can_walk_back(ways, to, back_to);
                counts.then_some(Shove {
                    to,
                    back,
                    zone: None,
                })
            });
            shoves.next()
        })
    }

    /// The places that a shove on a straight line to `aim` can bring an enemy to, the nearest
    /// first. It stops before land that the enemy cannot cross, a wall and the pad.
    fn places_towards(&self, ways: &Ways, at: Point, aim: Point, length: u32) -> Vec<Point> {
        let mut from = at;
        let mut places = Vec::new();
        for far in distances(length) {
            let to = at.towards(aim, far.into());
            if !ways.is_clear(from, to)
                || self.wall_between_places(from, to)
                || (self.at_pad(to) && !self.at_pad(at))
            {
                break;
            }
            if to != at {
                places.push(to);
            }
            from = to;
        }
        places
    }

    fn can_walk_back(&self, ways: &Ways, from: Point, back_to: Point) -> bool {
        ways.is_clear(from, back_to) && !self.wall_between_places(from, back_to)
    }

    /// In either direction, because an enemy that is past a wall is not shoved out through it.
    fn wall_between_places(&self, from: Point, to: Point) -> bool {
        self.wall_ahead(from, to).is_some() || self.wall_ahead(to, from).is_some()
    }

    /// The landing zone nearest to this place, and where slag is most likely to come down in it.
    /// It knows no more than the player does, and takes a rough area only if no zone that is
    /// exact is near enough.
    fn zone_to_shove_to(&self, at: Point, within: i32) -> Option<(u32, Point)> {
        let aims = self.zones.iter().filter(|zone| self.is_shown(zone));
        let aims = aims.filter_map(|zone| {
            let aim = self.likely_landing(zone);
            // A shield there would hold the slag.
            let counts = aim.within(within, at) && self.shield_over(aim).is_none();
            counts.then(|| (self.is_rough(zone), at.distance(aim), zone.id, aim))
        });
        aims.min_by_key(|&(is_rough, distance, id, _)| (is_rough, distance, id))
            .map(|(_, _, id, aim)| (id, aim))
    }

    /// The middle of what the player knows. In a gale that is a strip, which can go past the edge
    /// of the map.
    fn likely_landing(&self, zone: &Zone) -> Point {
        let (middles, _) = self.landing_circles(&self.known_area(zone));
        middles[middles.len() / 2].kept_inside(MAP_SIZE, 0)
    }

    /// Slag has just wrecked an enemy that the player sees.
    pub(crate) fn credit_ram(&mut self, enemy: u32, zone: u32, Point { x, y }: Point) {
        let mut shoved = self.rams.iter().flat_map(|rams| &rams.shoved);
        if let Some(&Shoved { fighter, .. }) = shoved.find(|one| one.enemy == enemy) {
            self.tell_of_ram(RamEvent::ShovedEnemyWrecked {
                fighter,
                enemy,
                zone,
                x,
                y,
            });
        }
    }

    pub(crate) fn rams_view(&self) -> Option<RamsView> {
        let (rules, rams) = (self.rules.rams.as_ref()?, self.rams.as_ref()?);
        let view = |ram: &Ram| RamView {
            fighter: ram.fighter,
            shoves_from_step: ram.shoves_from_step,
        };
        Some(RamsView {
            metal_cost: self.price_of_next_fighter(rules.metal_cost),
            ready_at_steps: rams.on_order.clone(),
            max_health: rules.health,
            reach: rules.reach,
            shove: rules.shove,
            shove_every_seconds: rules.shove_every_seconds,
            again_after_seconds: rules.again_after_seconds,
            damage: rules.damage,
            zone_within: rules.zone_within,
            all: rams.all.iter().map(view).collect(),
        })
    }

    /// Before the fighters are checked, because these say how much health each can have.
    pub(crate) fn check_saved_rams(&self) -> Result<(), String> {
        ensure(
            self.rules.rams.is_some() == self.rams.is_some(),
            "rams are both on and off",
        )?;
        let (Some(rules), Some(rams)) = (&self.rules.rams, &self.rams) else {
            return Ok(());
        };
        let step = self.clock.step;
        let fighters = self.fighter_ids();
        let next = step + rules.shove_every_seconds * STEPS_PER_SECOND;
        ensure(
            rams.all
                .is_sorted_by(|one, next| one.fighter < next.fighter)
                && (rams.all.iter())
                    .all(|ram| fighters.contains(&ram.fighter) && ram.shoves_from_step <= next),
            "a ram",
        )?;
        let again = step + rules.again_after_seconds * STEPS_PER_SECOND;
        ensure(
            rams.shoved.iter().enumerate().all(|(index, one)| {
                (1..=self.enemies_sent()).contains(&one.enemy)
                    && self.was_fighter(one.fighter)
                    && one.again_from_step <= again
                    && (rams.shoved[..index].iter()).all(|other| other.enemy != one.enemy)
            }),
            "an enemy that was shoved",
        )
    }
}
