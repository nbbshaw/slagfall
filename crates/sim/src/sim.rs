//! The state of a run, the player's orders, and the clock of calm, warning, fall and salvage.

use serde::{Deserialize, Serialize};
use slagfall_planet::Region;

use crate::checksum::checksum;
use crate::crews::{Crew, Task};
use crate::fall::{Zone, forecast, place_by_risk};
use crate::point::Point;
use crate::random::Random;
use crate::{
    Command, CrewView, DamageView, Event, EventKind, MAP_SIZE, Order, Outcome, PadView, Phase,
    PileView, RefusedReason, Rules, STEPS_PER_SECOND, ShieldView, Snapshot, UNITS_PER_TILE,
    ZoneView,
};

/// Every field here is part of the checksum, apart from the two marked `skip`. `Eq` keeps
/// decimal fields out.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sim {
    pub(crate) rules: Rules,
    /// Never changes, so `region_checksum` stands in for it.
    #[serde(skip, default = "Region::flat")]
    pub(crate) region: Region,
    pub(crate) region_checksum: u64,
    seed: u64,
    pub(crate) step: u32,
    pub(crate) phase: Phase,
    pub(crate) phase_ends: u32,
    /// The fall being waited for or cleaned up after, counted from 1.
    pub(crate) fall: u32,
    pub(crate) outcome: Option<Outcome>,
    pub(crate) metal: u32,
    pub(crate) rare_metal: u32,
    /// Since the start, spent or not.
    pub(crate) rare_metal_gathered: u32,
    pub(crate) pad: Point,
    pub(crate) pad_health: u32,
    pub(crate) shields: Vec<Shield>,
    pub(crate) crews: Vec<Crew>,
    pub(crate) zones: Vec<Zone>,
    pub(crate) piles: Vec<Pile>,
    pub(crate) last_pile: u32,
    /// What has happened since the last call. Always empty between calls.
    #[serde(skip)]
    events: Vec<Event>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Shield {
    pub(crate) id: u32,
    pub(crate) at: Point,
    pub(crate) health: u32,
    pub(crate) ready_on_step: u32,
}

impl Shield {
    pub(crate) fn protects(&self, step: u32, radius: i32, at: Point) -> bool {
        self.health > 0 && step >= self.ready_on_step && self.at.within(radius, at)
    }
}

/// Metal on the ground, from old falls or new ones.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Pile {
    pub(crate) id: u32,
    pub(crate) at: Point,
    /// The size of the slag, or 0 for metal that was here before the player.
    pub(crate) size: u32,
    pub(crate) metal: u32,
    pub(crate) rare_metal: u32,
    pub(crate) landed_on_step: u32,
}

impl Sim {
    pub fn new(seed: u64, rules: Rules, region: Region) -> Result<Self, String> {
        rules.check()?;
        let pad = pad_of(&region);
        let from_pad = |x: i32, y: i32| {
            Point {
                x: pad.x + x,
                y: pad.y + y,
            }
            .kept_inside(MAP_SIZE, 0)
        };
        let shields = (1..)
            .zip(&rules.shields.start)
            .map(|(id, start)| Shield {
                id,
                at: from_pad(start.x, start.y),
                health: rules.shields.health,
                ready_on_step: 0,
            })
            .collect();
        let crews = (1..)
            .zip(&rules.crews.start)
            .map(|(id, start)| Crew::new(id, from_pad(start.x, start.y), rules.crews.health))
            .collect();
        let mut sim = Self {
            region_checksum: region.checksum(),
            region,
            seed,
            step: 0,
            phase: Phase::Calm,
            phase_ends: rules.phases.calm_seconds * STEPS_PER_SECOND,
            fall: 1,
            outcome: None,
            metal: 0,
            rare_metal: 0,
            rare_metal_gathered: 0,
            pad,
            pad_health: rules.pad.health,
            shields,
            crews,
            zones: Vec::new(),
            piles: Vec::new(),
            last_pile: 0,
            events: Vec::new(),
            rules,
        };
        // Falls count from 1, so 0 is free for what is already on the ground.
        let mut random = Random::for_fall(seed, 0);
        for _ in 0..sim.rules.salvage.old_piles {
            let at = place_by_risk(&sim.region, &mut random, |_| true);
            let metal = sim.rules.salvage.old_pile_metal;
            sim.add_pile(Pile {
                id: 0,
                at,
                size: 0,
                metal,
                rare_metal: 0,
                landed_on_step: 0,
            });
        }
        Ok(sim)
    }

    pub fn step(&self) -> u32 {
        self.step
    }

    /// Carries out one player action at once, without moving time on, so that orders given
    /// while paused are answered. Always returns at least one event.
    pub fn command(&mut self, command: &Command) -> Vec<Event> {
        let result = if self.outcome.is_some() {
            Err(RefusedReason::RunOver)
        } else if command.step != self.step {
            Err(RefusedReason::WrongStep)
        } else {
            self.carry_out(&command.order)
        };
        if let Err(reason) = result {
            self.say(EventKind::OrderRefused { reason });
        }
        std::mem::take(&mut self.events)
    }

    /// The same as [`Sim::command`], for a command that arrives as JSON.
    pub fn command_json(&mut self, text: &str) -> Vec<Event> {
        match serde_json::from_str(text) {
            Ok(command) => self.command(&command),
            Err(_) => {
                self.say(EventKind::OrderRefused {
                    reason: RefusedReason::NotUnderstood,
                });
                std::mem::take(&mut self.events)
            }
        }
    }

    /// Checks everything before changing anything, so a refused order leaves no trace.
    fn carry_out(&mut self, order: &Order) -> Result<(), RefusedReason> {
        match *order {
            Order::MoveCrew { crew, x, y } => self.order_crew(crew, Task::Move, on_map(x, y)?),
            Order::ShelterCrew { crew } => self.order_crew(crew, Task::Shelter, self.pad),
            Order::TreatCrew { crew } => self.treat(crew),
            Order::Gather { crew, pile } => {
                let found = self.piles.iter().find(|other| other.id == pile);
                let at = found.ok_or(RefusedReason::NoSuchPile)?.at;
                self.order_crew(crew, Task::Gather { pile }, at)
            }
            Order::RepairPad { crew } => {
                if self.pad_health == self.rules.pad.health {
                    return Err(RefusedReason::NothingToRepair);
                }
                self.order_crew(crew, Task::RepairPad, self.pad)
            }
            Order::RepairShield { crew, shield } => {
                let found = self.shields.iter().find(|other| other.id == shield);
                let found = found.ok_or(RefusedReason::NoSuchShield)?;
                if found.health == self.rules.shields.health {
                    return Err(RefusedReason::NothingToRepair);
                }
                self.order_crew(crew, Task::RepairShield { shield }, found.at)
            }
            Order::BuildShield { x, y } => {
                let at = on_map(x, y)?;
                let (metal, rare_metal) = self.shield_cost();
                if self.metal < metal {
                    return Err(RefusedReason::NotEnoughMetal);
                }
                if self.rare_metal < rare_metal {
                    return Err(RefusedReason::NotEnoughRareMetal);
                }
                self.metal -= metal;
                self.rare_metal -= rare_metal;
                let id = self.shields.len() as u32 + 1;
                let health = self.rules.shields.health;
                self.shields.push(Shield {
                    id,
                    at,
                    health,
                    ready_on_step: 0,
                });
                self.set_up_shield(id);
                // The player may have just spent what a treatment would have cost.
                self.rescue_if_stuck();
                Ok(())
            }
            Order::MoveShield { shield, x, y } => {
                let at = on_map(x, y)?;
                let found = self.shields.iter_mut().find(|other| other.id == shield);
                let found = found.ok_or(RefusedReason::NoSuchShield)?;
                // The same order again must not start the setup again.
                if found.at == at {
                    let ready_at_step = found.ready_on_step;
                    self.say(EventKind::ShieldPlaced {
                        shield,
                        x,
                        y,
                        ready_at_step,
                    });
                } else {
                    found.at = at;
                    self.set_up_shield(shield);
                    self.follow_shield(shield, at);
                }
                Ok(())
            }
        }
    }

    /// Each shield costs more than the last, so there is never enough shield for everything.
    fn shield_cost(&self) -> (u32, u32) {
        let costs = &self.rules.shields;
        let built = (self.shields.len() - costs.start.len()) as u32;
        (
            costs.metal_cost + costs.metal_cost_rise * built,
            costs.rare_metal_cost + costs.rare_metal_cost_rise * built,
        )
    }

    fn set_up_shield(&mut self, id: u32) {
        let ready_on_step = self.step + self.rules.shields.setup_seconds * STEPS_PER_SECOND;
        let shield = &mut self.shields[id as usize - 1];
        shield.ready_on_step = ready_on_step;
        let Point { x, y } = shield.at;
        self.say(EventKind::ShieldPlaced {
            shield: id,
            x,
            y,
            ready_at_step: ready_on_step,
        });
    }

    /// How the run ended, or `None` while it goes on.
    pub fn outcome(&self) -> Option<Outcome> {
        self.outcome
    }

    /// Moves time on by one step. Once the run has ended, nothing changes, not even the step.
    pub fn advance(&mut self) -> Vec<Event> {
        if self.outcome.is_some() {
            return Vec::new();
        }
        self.step += 1;
        self.move_crews();
        self.shields_ready();
        // Before anything lands, because losing the pad ends the step there.
        self.cool_slag();
        self.land_slag();
        if self.outcome.is_none() {
            self.work();
            if self.step == self.phase_ends {
                self.next_phase();
            }
        }
        std::mem::take(&mut self.events)
    }

    fn shields_ready(&mut self) {
        for index in 0..self.shields.len() {
            let shield = &self.shields[index];
            if shield.ready_on_step == self.step {
                self.say(EventKind::ShieldReady {
                    shield: shield.id,
                    x: shield.at.x,
                    y: shield.at.y,
                });
            }
        }
    }

    /// Slag loses rare metal in steps, so that players can see each drop coming.
    fn cool_slag(&mut self) {
        let mut cooled = Vec::new();
        for pile in &mut self.piles {
            let (heat, changed) = heat(pile, self.step, &self.rules);
            if !changed {
                continue;
            }
            let left = pile
                .rare_metal
                .min(most_rare_metal(pile, heat, &self.rules));
            let rare_metal_lost = pile.rare_metal - left;
            pile.rare_metal = left;
            cooled.push(EventKind::SlagCooled {
                pile: pile.id,
                x: pile.at.x,
                y: pile.at.y,
                heat,
                rare_metal: pile.rare_metal,
                rare_metal_lost,
            });
        }
        for event in cooled {
            self.say(event);
        }
    }

    fn next_phase(&mut self) {
        let phases = &self.rules.phases;
        let (phase, seconds) = match self.phase {
            Phase::Calm => (Phase::Warning, phases.warning_seconds),
            Phase::Warning => (Phase::Fall, phases.fall_seconds),
            Phase::Fall => (Phase::Salvage, phases.salvage_seconds),
            Phase::Salvage if self.fall == self.rules.falls.count => {
                self.end(Outcome::Survived);
                return;
            }
            Phase::Salvage => (Phase::Calm, phases.calm_seconds),
        };
        if phase == Phase::Calm {
            self.fall += 1;
        }
        self.phase = phase;
        self.phase_ends = self.step + seconds * STEPS_PER_SECOND;
        self.say(EventKind::PhaseStarted {
            phase,
            fall: self.fall,
            ends_at_step: self.phase_ends,
        });
        if phase == Phase::Calm {
            self.care_for_crews();
        }
        if phase == Phase::Warning {
            self.zones = forecast(
                self.seed,
                self.fall,
                self.phase_ends,
                &self.rules,
                &self.region,
                self.pad,
            );
            for index in 0..self.zones.len() {
                self.say(EventKind::ZoneForecast(self.zone_view(&self.zones[index])));
            }
        }
    }

    pub(crate) fn end(&mut self, outcome: Outcome) {
        self.outcome = Some(outcome);
        self.say(EventKind::RunEnded {
            outcome,
            fall: self.fall,
            rare_metal: self.rare_metal,
            rare_metal_gathered: self.rare_metal_gathered,
        });
    }

    pub(crate) fn add_pile(&mut self, pile: Pile) -> u32 {
        self.last_pile += 1;
        self.piles.push(Pile {
            id: self.last_pile,
            ..pile
        });
        self.last_pile
    }

    pub(crate) fn say(&mut self, kind: EventKind) {
        self.events.push(Event {
            step: self.step,
            kind,
        });
    }

    pub fn snapshot(&self) -> Snapshot {
        let rules = &self.rules;
        let (shield_metal_cost, shield_rare_metal_cost) = self.shield_cost();
        Snapshot {
            seed: self.seed.cast_signed().to_string(),
            step: self.step,
            map_size: MAP_SIZE,
            phase: self.phase,
            fall: self.fall,
            last_fall: rules.falls.count,
            phase_ends_at_step: self.phase_ends,
            outcome: self.outcome,
            metal: self.metal,
            rare_metal: self.rare_metal,
            shield_metal_cost,
            rare_metal_gathered: self.rare_metal_gathered,
            shield_rare_metal_cost,
            treatment_cost: rules.crews.treatment_cost,
            repair_metal_per_second: rules.crews.repair_metal_per_second,
            repair_health_per_second: rules.crews.repair_per_second,
            damage_per_size: DamageView {
                pad: rules.pad.damage_per_size,
                shield: rules.shields.damage_per_size,
                crew: rules.crews.damage_per_size,
            },
            pad: PadView {
                x: self.pad.x,
                y: self.pad.y,
                radius: rules.pad.radius,
                health: self.pad_health,
                max_health: rules.pad.health,
            },
            shields: self
                .shields
                .iter()
                .map(|shield| ShieldView {
                    id: shield.id,
                    x: shield.at.x,
                    y: shield.at.y,
                    radius: rules.shields.radius,
                    health: shield.health,
                    max_health: rules.shields.health,
                    ready_at_step: shield.ready_on_step,
                })
                .collect(),
            crews: self
                .crews
                .iter()
                .zip(&rules.crews.start)
                .map(|(crew, start)| CrewView {
                    id: crew.id,
                    name: start.name.clone(),
                    x: crew.at.x,
                    y: crew.at.y,
                    target_x: crew.target.x,
                    target_y: crew.target.y,
                    task: crew.task.kind(),
                    can_be_treated: crew.health == 0 && self.phase == Phase::Calm,
                    health: crew.health,
                    max_health: rules.crews.health,
                })
                .collect(),
            zones: self.zones.iter().map(|zone| self.zone_view(zone)).collect(),
            piles: self.piles.iter().map(|pile| self.pile_view(pile)).collect(),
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
            radius: self.rules.falls.zone_radius,
            likely_size: zone.likely_size,
            blast_radius: zone.likely_size as i32 * self.rules.falls.blast_radius_per_size,
        }
    }

    fn pile_view(&self, pile: &Pile) -> PileView {
        let salvage = &self.rules.salvage;
        let (heat, _) = heat(pile, self.step, &self.rules);
        let steps = salvage.rare_metal_per_size.len() as u32;
        let length = salvage.cooling_step_seconds * STEPS_PER_SECOND;
        let will_cool = heat > 0 && self.outcome.is_none();
        let cooling = steps * length;
        let heat_percent = if heat == 0 {
            0
        } else {
            ((cooling - (self.step - pile.landed_on_step)) * 100).div_ceil(cooling)
        };
        PileView {
            id: pile.id,
            x: pile.at.x,
            y: pile.at.y,
            size: pile.size,
            metal: pile.metal,
            rare_metal: pile.rare_metal,
            heat,
            heat_percent,
            cools_at_step: will_cool.then(|| pile.landed_on_step + (steps - heat + 1) * length),
            rare_metal_after_cooling: if will_cool {
                let most = most_rare_metal(pile, heat - 1, &self.rules);
                pile.rare_metal.min(most)
            } else {
                pile.rare_metal
            },
        }
    }
}

/// How many cooling steps a pile has left, and whether it dropped on this very step.
fn heat(pile: &Pile, step: u32, rules: &Rules) -> (u32, bool) {
    if pile.size == 0 {
        return (0, false);
    }
    let steps = rules.salvage.rare_metal_per_size.len() as u32;
    let length = rules.salvage.cooling_step_seconds * STEPS_PER_SECOND;
    let age = step - pile.landed_on_step;
    let passed = age / length;
    let changed = age > 0 && age.is_multiple_of(length) && passed <= steps;
    (steps.saturating_sub(passed), changed)
}

/// The most rare metal a pile of slag can hold with this many cooling steps left.
fn most_rare_metal(pile: &Pile, heat: u32, rules: &Rules) -> u32 {
    let steps = &rules.salvage.rare_metal_per_size;
    match heat {
        0 => 0,
        left => pile.size * steps[steps.len() - left as usize],
    }
}

/// The middle of the landing site.
pub(crate) fn pad_of(region: &Region) -> Point {
    let site = region.landing_site();
    Point {
        x: site.x as i32 * UNITS_PER_TILE + UNITS_PER_TILE / 2,
        y: site.y as i32 * UNITS_PER_TILE + UNITS_PER_TILE / 2,
    }
}

fn on_map(x: i32, y: i32) -> Result<Point, RefusedReason> {
    let map = 0..MAP_SIZE;
    if map.contains(&x) && map.contains(&y) {
        Ok(Point { x, y })
    } else {
        Err(RefusedReason::OutsideMap)
    }
}
