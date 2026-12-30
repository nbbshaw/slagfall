//! The simulation itself.

use serde::Serialize;

use crate::checksum::checksum;
use crate::random::Random;
use crate::{
    Command, CrewView, Event, EventKind, Order, Phase, RefusedReason, Rules, STEPS_PER_SECOND,
    Snapshot, ZoneView,
};

/// Every field here is part of the checksum. `Eq` keeps decimal fields out.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Sim {
    rules: Rules,
    seed: u64,
    step: u32,
    phase: Phase,
    phase_ends: u32,
    /// The fall being waited for or cleaned up after, counted from 1.
    fall: u32,
    crews: Vec<Crew>,
    zones: Vec<Zone>,
}

/// The position is worked out from where the crew set off, so rounding never adds up.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
struct Crew {
    id: u32,
    at: Point,
    target: Point,
    set_off_from: Point,
    set_off_on_step: u32,
}

/// A forecast piece of slag. Where, when and how big it really lands stays out of the
/// snapshot, so that the player has a forecast and not an answer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
struct Zone {
    id: u32,
    centre: Point,
    likely_size: i32,
    lands_at: Point,
    lands_on_step: u32,
    size: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
struct Point {
    x: i32,
    y: i32,
}

impl Sim {
    pub fn new(seed: u64, rules: Rules) -> Result<Self, String> {
        rules.check()?;
        let crews = (1..)
            .zip(&rules.crews)
            .map(|(id, start)| {
                let at = Point {
                    x: start.x,
                    y: start.y,
                };
                Crew {
                    id,
                    at,
                    target: at,
                    set_off_from: at,
                    set_off_on_step: 0,
                }
            })
            .collect();
        Ok(Self {
            seed,
            step: 0,
            phase: Phase::Calm,
            phase_ends: rules.calm_seconds * STEPS_PER_SECOND,
            fall: 1,
            crews,
            zones: Vec::new(),
            rules,
        })
    }

    pub fn step(&self) -> u32 {
        self.step
    }

    /// Carries out one player action at once, without moving time on, so that orders given
    /// while paused are answered. Always returns at least one event.
    pub fn command(&mut self, command: &Command) -> Vec<Event> {
        let result = if command.step == self.step {
            self.carry_out(&command.order)
        } else {
            Err(RefusedReason::WrongStep)
        };
        match result {
            Ok(kinds) => kinds.into_iter().map(|kind| self.event(kind)).collect(),
            Err(reason) => self.refuse(reason),
        }
    }

    /// The same as [`Sim::command`], for a command that arrives as JSON.
    pub fn command_json(&mut self, text: &str) -> Vec<Event> {
        match serde_json::from_str(text) {
            Ok(command) => self.command(&command),
            Err(_) => self.refuse(RefusedReason::NotUnderstood),
        }
    }

    fn refuse(&self, reason: RefusedReason) -> Vec<Event> {
        vec![self.event(EventKind::OrderRefused { reason })]
    }

    fn carry_out(&mut self, order: &Order) -> Result<Vec<EventKind>, RefusedReason> {
        match *order {
            Order::MoveCrew { crew: id, x, y } => {
                let crew = self
                    .crews
                    .iter_mut()
                    .find(|crew| crew.id == id)
                    .ok_or(RefusedReason::NoSuchCrew)?;
                if !self.rules.on_map(x, y) {
                    return Err(RefusedReason::OutsideMap);
                }
                crew.target = Point { x, y };
                crew.set_off_from = crew.at;
                crew.set_off_on_step = self.step;
                let mut events = vec![EventKind::CrewOrdered { crew: id, x, y }];
                if crew.at == crew.target {
                    events.push(EventKind::CrewArrived { crew: id, x, y });
                }
                Ok(events)
            }
        }
    }

    /// Moves time on by one step.
    pub fn advance(&mut self) -> Vec<Event> {
        self.step += 1;
        let mut events = Vec::new();
        self.move_crews(&mut events);
        self.land_slag(&mut events);
        if self.step == self.phase_ends {
            self.next_phase(&mut events);
        }
        events
    }

    fn move_crews(&mut self, events: &mut Vec<Event>) {
        let speed = i64::from(self.rules.crew_speed_per_second);
        for crew in &mut self.crews {
            if crew.at == crew.target {
                continue;
            }
            let steps = i64::from(self.step - crew.set_off_on_step);
            let travelled = speed * steps / i64::from(STEPS_PER_SECOND);
            crew.at = crew.set_off_from.towards(crew.target, travelled);
            if crew.at == crew.target {
                events.push(Event {
                    step: self.step,
                    kind: EventKind::CrewArrived {
                        crew: crew.id,
                        x: crew.at.x,
                        y: crew.at.y,
                    },
                });
            }
        }
    }

    fn land_slag(&mut self, events: &mut Vec<Event>) {
        let step = self.step;
        self.zones.retain(|zone| {
            if zone.lands_on_step != step {
                return true;
            }
            events.push(Event {
                step,
                kind: EventKind::SlagLanded {
                    zone: zone.id,
                    x: zone.lands_at.x,
                    y: zone.lands_at.y,
                    size: zone.size,
                },
            });
            false
        });
    }

    fn next_phase(&mut self, events: &mut Vec<Event>) {
        let (phase, seconds) = match self.phase {
            Phase::Calm => (Phase::Warning, self.rules.warning_seconds),
            Phase::Warning => (Phase::Fall, self.rules.fall_seconds),
            Phase::Fall => (Phase::Salvage, self.rules.salvage_seconds),
            Phase::Salvage => {
                self.fall += 1;
                (Phase::Calm, self.rules.calm_seconds)
            }
        };
        self.phase = phase;
        self.phase_ends = self.step + seconds * STEPS_PER_SECOND;
        events.push(self.event(EventKind::PhaseStarted {
            phase,
            fall: self.fall,
            ends_at_step: self.phase_ends,
        }));
        if phase == Phase::Warning {
            self.zones = self.forecast();
            for zone in &self.zones {
                events.push(self.event(EventKind::ZoneForecast(self.zone_view(zone))));
            }
        }
    }

    fn forecast(&self) -> Vec<Zone> {
        let rules = &self.rules;
        let mut random = Random::for_fall(self.seed, self.fall);
        let extra = rules.extra_zones_per_fall.saturating_mul(self.fall - 1);
        let count = rules
            .first_fall_zones
            .saturating_add(extra)
            .min(rules.most_zones);
        let radius = rules.zone_radius;
        let smaller = rules.smaller_than_forecast_percent;
        let larger = rules.larger_than_forecast_percent;
        let fall_steps = rules.fall_seconds * STEPS_PER_SECOND;
        (1..=count)
            .map(|id| {
                let centre = Point {
                    x: random.between(radius, rules.map_size - radius),
                    y: random.between(radius, rules.map_size - radius),
                };
                let likely_size = random.between(1, rules.largest_slag_size);
                let roll = random.below(100);
                let surprise = if roll < smaller {
                    -1
                } else if roll < smaller + larger {
                    1
                } else {
                    0
                };
                Zone {
                    id,
                    centre,
                    likely_size,
                    lands_at: centre.somewhere_within(radius, rules.map_size, &mut random),
                    // The first step of the fall is left clear, and all slag is down before it ends.
                    lands_on_step: self.phase_ends + 1 + random.below(fall_steps - 1),
                    size: (likely_size + surprise).clamp(1, rules.largest_slag_size),
                }
            })
            .collect()
    }

    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            seed: self.seed.cast_signed().to_string(),
            step: self.step,
            map_size: self.rules.map_size,
            phase: self.phase,
            fall: self.fall,
            phase_ends_at_step: self.phase_ends,
            crews: self
                .crews
                .iter()
                .map(|crew| CrewView {
                    id: crew.id,
                    x: crew.at.x,
                    y: crew.at.y,
                    target_x: crew.target.x,
                    target_y: crew.target.y,
                })
                .collect(),
            zones: self.zones.iter().map(|zone| self.zone_view(zone)).collect(),
        }
    }

    /// Two simulations with the same checksum are in the same state.
    pub fn checksum(&self) -> u64 {
        checksum(self)
    }

    fn zone_view(&self, zone: &Zone) -> ZoneView {
        ZoneView {
            zone: zone.id,
            x: zone.centre.x,
            y: zone.centre.y,
            radius: self.rules.zone_radius,
            likely_size: zone.likely_size,
        }
    }

    fn event(&self, kind: EventKind) -> Event {
        Event {
            step: self.step,
            kind,
        }
    }
}

impl Point {
    /// The point `travelled` units along the straight line to `target`, or `target` itself
    /// once that far.
    fn towards(self, target: Self, travelled: i64) -> Self {
        let dx = i64::from(target.x - self.x);
        let dy = i64::from(target.y - self.y);
        let distance = (dx * dx + dy * dy).isqrt();
        if distance <= travelled {
            return target;
        }
        Self {
            x: self.x + (dx * travelled / distance) as i32,
            y: self.y + (dy * travelled / distance) as i32,
        }
    }

    fn somewhere_within(self, radius: i32, map_size: i32, random: &mut Random) -> Self {
        loop {
            let dx = random.between(-radius, radius);
            let dy = random.between(-radius, radius);
            let inside = i64::from(dx).pow(2) + i64::from(dy).pow(2) <= i64::from(radius).pow(2);
            if inside {
                return Self {
                    x: (self.x + dx).min(map_size - 1),
                    y: (self.y + dy).min(map_size - 1),
                };
            }
        }
    }
}
