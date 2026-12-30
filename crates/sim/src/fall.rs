//! Forecasting a fall, and what happens when slag comes down.

use std::cmp::Reverse;

use serde::{Deserialize, Serialize};
use slagfall_planet::{REGION_SIZE, Region};

use crate::point::Point;
use crate::random::Random;
use crate::sim::{Pile, Sim};
use crate::{
    Cover, EventKind, MAP_SIZE, Outcome, Rules, STEPS_PER_SECOND, SavedReason, UNITS_PER_TILE,
};

/// A forecast piece of slag. Where, when and how big it really lands stays out of the
/// snapshot, so that the player has a forecast and not an answer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Zone {
    pub(crate) id: u32,
    pub(crate) centre: Point,
    pub(crate) likely_size: u32,
    pub(crate) lands_at: Point,
    pub(crate) lands_on_step: u32,
    pub(crate) size: u32,
}

/// Works out a whole fall from the seed, the fall number and the land, and nothing the
/// player did.
pub(crate) fn forecast(
    seed: u64,
    fall: u32,
    starts_on_step: u32,
    rules: &Rules,
    region: &Region,
    pad: Point,
) -> Vec<Zone> {
    let falls = &rules.falls;
    let mut random = Random::for_fall(seed, fall);
    let count = falls.zones_in(fall);
    let near_pad = (count * falls.near_pad_percent).div_ceil(100);
    let likely_sizes = split(falls.slag_in(fall), count, falls.largest_size, &mut random);
    let sizes = surprise(&likely_sizes, falls, &mut random);
    let radius = falls.zone_radius;

    (1..=count)
        .zip(likely_sizes.into_iter().zip(sizes))
        .map(|(id, (likely_size, size))| {
            let reach = if id <= near_pad {
                falls.near_pad_distance
            } else {
                2 * MAP_SIZE
            };
            let centre = place_by_risk(region, &mut random, |tile| pad.within(reach, tile))
                .kept_inside(MAP_SIZE, radius);
            let fall_steps = rules.phases.fall_seconds * STEPS_PER_SECOND;
            Zone {
                id,
                centre,
                likely_size,
                lands_at: somewhere_within(centre, radius, &mut random),
                // The first step of the fall is left clear, and all slag is down before it ends.
                lands_on_step: starts_on_step + 1 + random.below(fall_steps - 1),
                size,
            }
        })
        .collect()
}

/// Splits `total` into `count` sizes from 1 to `largest`.
fn split(total: u32, count: u32, largest: u32, random: &mut Random) -> Vec<u32> {
    let mut sizes = vec![1; count as usize];
    for _ in count..total {
        let growing: Vec<usize> = (0..sizes.len())
            .filter(|&index| sizes[index] < largest)
            .collect();
        sizes[growing[random.below(growing.len() as u32) as usize]] += 1;
    }
    sizes
}

/// The sizes that really land. Slag only moves from one piece to another, so the fall is as
/// heavy as forecast.
fn surprise(likely: &[u32], falls: &crate::rules::FallRules, random: &mut Random) -> Vec<u32> {
    let mut order: Vec<usize> = (0..likely.len()).collect();
    for last in (1..order.len()).rev() {
        order.swap(last, random.below(last as u32 + 1) as usize);
    }
    let mut sizes = likely.to_vec();
    for &[larger, smaller] in order.as_chunks::<2>().0 {
        let surprised = random.below(100) < falls.surprise_percent;
        if surprised && sizes[larger] < falls.largest_size && sizes[smaller] > 1 {
            sizes[larger] += 1;
            sizes[smaller] -= 1;
        }
    }
    sizes
}

/// A random point on a tile that `allowed` accepts, given the tile's middle. A tile with twice
/// the fall risk is twice as likely.
pub(crate) fn place_by_risk(
    region: &Region,
    random: &mut Random,
    allowed: impl Fn(Point) -> bool,
) -> Point {
    let corner = |index: usize| Point {
        x: (index % REGION_SIZE) as i32 * UNITS_PER_TILE,
        y: (index / REGION_SIZE) as i32 * UNITS_PER_TILE,
    };
    let weight = |index: usize| {
        let Point { x, y } = corner(index);
        let middle = Point {
            x: x + UNITS_PER_TILE / 2,
            y: y + UNITS_PER_TILE / 2,
        };
        if allowed(middle) {
            u32::from(region.fall_risk()[index])
        } else {
            0
        }
    };
    let tiles = 0..region.fall_risk().len();
    let total: u32 = tiles.clone().map(weight).sum();
    let mut roll = random.below(total);
    let tile = tiles
        .into_iter()
        .find(|&index| {
            let weight = weight(index);
            let found = roll < weight;
            roll = roll.saturating_sub(weight);
            found
        })
        .expect("the roll is below the total weight");
    let Point { x, y } = corner(tile);
    Point {
        x: x + random.between(0, UNITS_PER_TILE - 1),
        y: y + random.between(0, UNITS_PER_TILE - 1),
    }
}

fn somewhere_within(centre: Point, radius: i32, random: &mut Random) -> Point {
    loop {
        let point = Point {
            x: centre.x + random.between(-radius, radius),
            y: centre.y + random.between(-radius, radius),
        };
        if centre.within(radius, point) {
            return point;
        }
    }
}

impl Sim {
    pub(crate) fn land_slag(&mut self) {
        let step = self.step;
        let (landing, waiting) = std::mem::take(&mut self.zones)
            .into_iter()
            .partition(|zone| zone.lands_on_step == step);
        self.zones = waiting;
        for zone in landing {
            if self.outcome.is_none() {
                self.land(&zone);
            }
        }
    }

    fn land(&mut self, zone: &Zone) {
        let Point { x, y } = zone.lands_at;
        let (id, size) = (zone.id, zone.size);

        // A shield that would be left with nothing breaks and lets the slag through.
        let mut broken = None;
        if let Some(index) = self.shield_over(zone.lands_at) {
            let shield = &mut self.shields[index];
            let damage = size * self.rules.shields.damage_per_size;
            let (number, at) = (shield.id, shield.at);
            if shield.health > damage {
                shield.health -= damage;
                let health = shield.health;
                self.say(EventKind::ShieldHeld {
                    shield: number,
                    zone: id,
                    x,
                    y,
                    size,
                    damage,
                    health,
                });
                return;
            }
            let damage = shield.health;
            shield.health = 0;
            broken = Some((number, at));
            self.say(EventKind::ShieldFailed {
                shield: number,
                zone: id,
                x,
                y,
                size,
                damage,
            });
        }

        let pile = self.add_pile(Pile {
            id: 0,
            at: zone.lands_at,
            size,
            metal: size * self.rules.salvage.metal_per_size,
            rare_metal: size * self.rules.salvage.rare_metal_per_size[0],
            landed_on_step: self.step,
        });
        self.say(EventKind::SlagLanded {
            zone: id,
            pile,
            x,
            y,
            size,
        });
        self.hurt_crews(zone, broken);
        self.damage_pad(zone, broken);
    }

    fn hurt_crews(&mut self, zone: &Zone, broken: Option<(u32, Point)>) {
        let blast = zone.size as i32 * self.rules.falls.blast_radius_per_size;
        for index in 0..self.crews.len() {
            let crew = &self.crews[index];
            if crew.health == 0 || !crew.at.within(blast, zone.lands_at) {
                continue;
            }
            let safe = if crew.is_sheltered() {
                Ok((SavedReason::Shelter, None))
            } else {
                self.cover(crew.at, broken)
                    .map(|shield| (SavedReason::Shield, Some(shield)))
            };
            let (cover, shield) = match safe {
                Ok((reason, shield)) => {
                    self.say(EventKind::CrewSaved {
                        crew: crew.id,
                        reason,
                        shield,
                        zone: zone.id,
                        x: crew.at.x,
                        y: crew.at.y,
                        size: zone.size,
                    });
                    continue;
                }
                Err(why) => why,
            };
            let crew = &mut self.crews[index];
            let damage = (zone.size * self.rules.crews.damage_per_size).min(crew.health);
            crew.health -= damage;
            if crew.health == 0 {
                crew.stop(self.step);
            }
            let event = EventKind::CrewHurt {
                crew: crew.id,
                zone: zone.id,
                x: crew.at.x,
                y: crew.at.y,
                size: zone.size,
                damage,
                health: crew.health,
                cover,
                shield,
            };
            self.say(event);
        }
    }

    fn damage_pad(&mut self, zone: &Zone, broken: Option<(u32, Point)>) {
        let blast = zone.size as i32 * self.rules.falls.blast_radius_per_size;
        if !self
            .pad
            .within(blast + self.rules.pad.radius, zone.lands_at)
        {
            return;
        }
        let (cover, shield) = match self.cover(self.pad, broken) {
            Ok(shield) => {
                self.say(EventKind::PadSaved {
                    shield,
                    zone: zone.id,
                    x: self.pad.x,
                    y: self.pad.y,
                    size: zone.size,
                });
                return;
            }
            Err(why) => why,
        };
        let damage = (zone.size * self.rules.pad.damage_per_size).min(self.pad_health);
        self.pad_health -= damage;
        self.say(EventKind::PadDamaged {
            zone: zone.id,
            x: self.pad.x,
            y: self.pad.y,
            size: zone.size,
            damage,
            health: self.pad_health,
            cover,
            shield,
        });
        if self.pad_health == 0 {
            self.end(Outcome::PadLost);
        }
    }

    /// The working shield that protects this place. The strongest does, and the oldest of
    /// those that are equal.
    fn shield_over(&self, at: Point) -> Option<usize> {
        let radius = self.rules.shields.radius;
        (0..self.shields.len())
            .filter(|&index| self.shields[index].protects(self.step, radius, at))
            .min_by_key(|&index| Reverse(self.shields[index].health))
    }

    /// The shield that protects this place, or else why none does and which one should have.
    /// `broken` is a shield that this same slag just broke.
    fn cover(&self, at: Point, broken: Option<(u32, Point)>) -> Result<u32, (Cover, Option<u32>)> {
        if let Some(index) = self.shield_over(at) {
            return Ok(self.shields[index].id);
        }
        let radius = self.rules.shields.radius;
        if let Some((id, middle)) = broken
            && middle.within(radius, at)
        {
            return Err((Cover::Failed, Some(id)));
        }
        let mut here = self
            .shields
            .iter()
            .filter(|shield| shield.at.within(radius, at));
        let Some(first) = here.next() else {
            return Err((Cover::None, None));
        };
        // One still being set up came closest to helping, so it is the better answer.
        match std::iter::once(first)
            .chain(here)
            .find(|shield| shield.health > 0)
        {
            Some(shield) => Err((Cover::SettingUp, Some(shield.id))),
            None => Err((Cover::Broken, Some(first.id))),
        }
    }
}
