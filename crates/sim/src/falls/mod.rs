//! Forecasting a fall, and slag coming down.

mod rough;
mod rules;
mod shapes;

use serde::{Deserialize, Serialize};
use slagfall_planet::{REGION_SIZE, Region};

pub(crate) use rough::Area;
pub use rough::{NarrowRules, RoughEvent, RoughRules};
pub use rules::{FallRules, HeavySlag};
pub use shapes::{FallKind, FallNews, ShapeEvent, ShapeRules};

use crate::point::Point;
use crate::random::Random;
use crate::salvage::Pile;
use crate::save::{ensure, is_on_map};
use crate::scouting::ScoutingEvent;
use crate::shields::Toll;
use crate::sim::Sim;
use crate::{
    Corner, EventKind, MAP_SIZE, Phase, Rules, STEPS_PER_SECOND, UNITS_PER_TILE, ZoneView,
};

/// Raise this when what a save holds of this feature changes shape or meaning.
pub(crate) const VERSION: u32 = 1;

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

impl Zone {
    /// Where the slag comes down, for what may tell the player. A gale has carried it already when
    /// the forecast was made.
    pub(crate) fn real_spot(&self) -> Corner {
        let Point { x, y } = self.lands_at;
        Corner { x, y }
    }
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
    let pieces = rules.pieces(seed, region, fall);
    let count = pieces.count;
    let near_pad = (count * falls.near_pad_percent).div_ceil(100);
    let likely_sizes = pieces.sizes(falls.slag_in(fall), &mut random);
    // The large piece of a shower that hides it is surprise enough.
    let (likely_sizes, sizes) = if pieces.kind == FallKind::Shower {
        (vec![1; count as usize], likely_sizes)
    } else {
        let percent = falls.surprise_percent;
        let sizes = surprise(&likely_sizes, pieces.largest, percent, &mut random);
        (likely_sizes, sizes)
    };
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
fn surprise(likely: &[u32], largest: u32, percent: u32, random: &mut Random) -> Vec<u32> {
    let mut order: Vec<usize> = (0..likely.len()).collect();
    random.shuffle(&mut order);
    let mut sizes = likely.to_vec();
    for &[larger, smaller] in order.as_chunks::<2>().0 {
        let surprised = random.below(100) < percent;
        if surprised && sizes[larger] < largest && sizes[smaller] > 1 {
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
    place_by_risk_if_any(region, random, allowed).expect("somewhere is allowed")
}

/// The same, or `None` if nowhere is allowed.
pub(crate) fn place_by_risk_if_any(
    region: &Region,
    random: &mut Random,
    allowed: impl Fn(Point) -> bool,
) -> Option<Point> {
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
    if total == 0 {
        return None;
    }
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
    Some(Point {
        x: x + random.between(0, UNITS_PER_TILE - 1),
        y: y + random.between(0, UNITS_PER_TILE - 1),
    })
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
        let step = self.clock.step;
        // One at a time, because each can bring the zones still waiting into view.
        while let Some(next) = self
            .zones
            .iter()
            .position(|zone| zone.lands_on_step == step)
        {
            let zone = self.zones.remove(next);
            if self.clock.outcome.is_none() {
                let called = self.is_called(zone.id);
                self.destroy_beacon_under(zone.id);
                self.land(&zone, called);
            }
        }
    }

    /// `called` says whether a beacon brought it here.
    pub(crate) fn land(&mut self, zone: &Zone, called: bool) {
        let Point { x, y } = zone.lands_at;
        let (id, size) = (zone.id, zone.size);

        // A shield that would be left with nothing breaks and lets the slag through.
        let mut toll = Toll::of(size);
        let hits_as_size = self.size_with_echo(zone);
        if let Some(index) = self.shield_to_hit(zone.lands_at, hits_as_size) {
            let damage = self.shield_hit_damage(self.shields[index].id, hits_as_size);
            let shield = &mut self.shields[index];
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
                self.leave_scrap(index, size);
                return;
            }
            let damage = shield.health;
            shield.health = 0;
            toll.broken.push((number, at));
            self.say(EventKind::ShieldFailed {
                shield: number,
                zone: id,
                x,
                y,
                size,
                damage,
            });
        }

        // A trapped blast is larger, but what the piece itself hits is not.
        let blast = &Zone {
            size: hits_as_size,
            ..zone.clone()
        };
        // An enemy or a mine that is hit shows the player where the slag came down.
        let shown = self.is_shown(zone) || self.hits_an_enemy(blast) || self.hits_a_mine(zone);
        if shown {
            self.watch_landing(zone.lands_at);
        }
        let pile = self.salvage.add_pile(Pile {
            id: 0,
            at: zone.lands_at,
            size,
            metal: size * self.rules.salvage.metal_per_size,
            rare_metal: self.rules.salvage.rare_metal_in(size, 0),
            landed_on_step: self.clock.step,
            is_scrap: false,
            is_uncovered: false,
        });
        self.weather_meets_slag(pile);
        self.say(if shown {
            EventKind::SlagLanded {
                zone: id,
                pile,
                x,
                y,
                size,
            }
        } else {
            EventKind::Scouting(ScoutingEvent::SlagLandedUnseen { zone: id })
        });
        self.cut_roads(zone);
        self.hurt_crews(blast, &mut toll);
        self.hurt_fighters(blast, &mut toll);
        self.hurt_menders(blast, &mut toll);
        self.hurt_enemies(blast);
        self.slag_sets_off_mines(zone);
        self.destroy_lost_property(blast, &mut toll);
        // Before the pad, because losing it ends the run.
        self.damage_sites(zone);
        self.damage_nests(zone, called, pile);
        self.damage_buildings(blast, &mut toll);
        self.broken_stores_explode();
        self.cut_belts(blast, &mut toll);
        self.damage_trucks(blast, &mut toll);
        self.damage_pad(blast, &mut toll);
    }

    pub(crate) fn forecast_fall(&mut self) {
        self.zones = forecast(
            self.seed,
            self.clock.fall,
            self.clock.phase_ends,
            &self.rules,
            &self.region,
            self.pad.at,
        );
        // The real sizes are kept, and everything told to the player follows the worst case.
        if self.hides_sizes(self.clock.fall) {
            for zone in &mut self.zones {
                zone.likely_size = self.rules.falls.largest_size;
            }
        }
        self.flare_sharpens_forecast();
        self.gale_carries_slag();
        self.masts_see_forecast();
        self.tell_forecast();
        self.check_largest_zone();
    }

    pub(crate) fn zone_view(&self, zone: &Zone) -> ZoneView {
        let area = self.known_area(zone);
        let furthest = self.furthest_downwind(&area);
        ZoneView {
            zone: zone.id,
            x: area.centre.x,
            y: area.centre.y,
            radius: area.radius,
            likely_size: zone.likely_size,
            blast_radius: self.blast_radius(zone.likely_size),
            size_unknown: self.hides_sizes(self.clock.fall) && !self.is_called(zone.id),
            drifts_to: furthest.map(|Point { x, y }| Corner { x, y }),
            rough: area.is_rough,
            lands_at_step: self.known_landing(zone),
            by_mast: self.mast_sight(zone),
            by_check: self.check_sight(zone),
        }
    }

    pub(crate) fn blast_radius(&self, size: u32) -> i32 {
        size as i32 * self.rules.falls.blast_radius_per_size
    }

    pub(crate) fn check_saved_falls(&self) -> Result<(), String> {
        let clock = &self.clock;
        let pieces = self.rules.pieces(self.seed, &self.region, clock.fall);
        ensure(
            self.zones.is_empty() || matches!(clock.phase, Phase::Warning | Phase::Fall),
            "slag is coming down in a quiet phase",
        )?;
        ensure(
            self.zones.len() <= pieces.count as usize,
            "the number of landing zones",
        )?;
        let fall_ends = match clock.phase {
            Phase::Warning => clock.phase_ends + self.rules.phases.fall_seconds * STEPS_PER_SECOND,
            _ => clock.phase_ends,
        };
        for zone in &self.zones {
            let largest = if self.is_called(zone.id) {
                self.largest_slag()
            } else {
                pieces.largest
            };
            let sizes = 1..=largest;
            ensure(
                is_on_map(zone.centre)
                    && is_on_map(zone.lands_at)
                    && sizes.contains(&zone.likely_size)
                    && (zone.likely_size == largest
                        || self.is_called(zone.id)
                        || !self.hides_sizes(clock.fall))
                    && sizes.contains(&zone.size)
                    && zone.lands_on_step > clock.step
                    && zone.lands_on_step <= fall_ends,
                "a landing zone",
            )?;
        }
        Ok(())
    }
}
