//! Crews: where they walk and what they do when they get there.

mod rules;

use serde::{Deserialize, Serialize};

pub use rules::{CrewRules, CrewStart};

use crate::falls::Zone;
use crate::pad::Pad;
use crate::point::Point;
use crate::save::{ensure, is_on_map};
use crate::shields::Toll;
use crate::sim::Sim;
use crate::{
    CrewView, EventKind, FinishedReason, Phase, RefusedReason, Rules, STEPS_PER_SECOND,
    SavedReason, TaskKind,
};

/// Raise this when what a save holds of this feature changes shape.
pub(crate) const VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) enum Task {
    Idle,
    Move,
    Shelter,
    Gather {
        pile: u32,
    },
    RepairPad,
    RepairShield {
        shield: u32,
    },
    RepairBuilding {
        building: u32,
    },
    /// On the way to a crew that is down.
    Fetch {
        crew: u32,
    },
    /// Bringing that crew home.
    Carry {
        crew: u32,
    },
}

/// The position is worked out from where the crew set off, so rounding never adds up.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Crew {
    pub(crate) id: u32,
    pub(crate) at: Point,
    /// A crew with none left is down: it does nothing until it is treated.
    pub(crate) health: u32,
    pub(crate) task: Task,
    pub(crate) target: Point,
    pub(crate) set_off_from: Point,
    pub(crate) set_off_on_step: u32,
    /// Set once the crew is where its task is.
    pub(crate) arrived_on_step: Option<u32>,
}

impl Crew {
    pub(crate) fn new(id: u32, at: Point, health: u32) -> Self {
        Self {
            id,
            at,
            health,
            task: Task::Idle,
            target: at,
            set_off_from: at,
            set_off_on_step: 0,
            arrived_on_step: Some(0),
        }
    }

    pub(crate) fn is_sheltered(&self) -> bool {
        self.task == Task::Shelter && self.arrived_on_step.is_some()
    }

    pub(crate) fn set_off(&mut self, task: Task, target: Point, step: u32) {
        self.task = task;
        self.target = target;
        self.set_off_from = self.at;
        self.set_off_on_step = step;
        self.arrived_on_step = None;
    }

    pub(crate) fn stop(&mut self, step: u32) {
        self.task = Task::Idle;
        self.target = self.at;
        self.arrived_on_step = Some(step);
    }
}

pub(crate) fn starting_crews(rules: &Rules, pad: &Pad) -> Vec<Crew> {
    (1..)
        .zip(&rules.crews.start)
        .map(|(id, start)| Crew::new(id, pad.offset(start.x, start.y), rules.crews.health))
        .collect()
}

impl Task {
    pub(crate) fn kind(self) -> TaskKind {
        match self {
            Self::Idle => TaskKind::Idle,
            Self::Move => TaskKind::Move,
            Self::Shelter => TaskKind::Shelter,
            Self::Gather { .. } => TaskKind::Gather,
            Self::RepairPad => TaskKind::RepairPad,
            Self::RepairShield { .. } => TaskKind::RepairShield,
            Self::RepairBuilding { .. } => TaskKind::RepairBuilding,
            Self::Fetch { .. } => TaskKind::Fetch,
            Self::Carry { .. } => TaskKind::Carry,
        }
    }
}

impl Sim {
    pub(crate) fn order_crew(
        &mut self,
        id: u32,
        task: Task,
        target: Point,
    ) -> Result<(), RefusedReason> {
        let step = self.clock.step;
        let crew = self
            .crews
            .iter_mut()
            .find(|crew| crew.id == id)
            .ok_or(RefusedReason::NoSuchCrew)?;
        if crew.health == 0 {
            return Err(RefusedReason::CrewDown);
        }
        let before = crew.task;
        // The same order again must not restart the walk or the work.
        if crew.task != task || crew.target != target {
            crew.set_off(task, target, step);
        }
        let Point { x, y } = target;
        self.say(EventKind::CrewOrdered {
            crew: id,
            task: task.kind(),
            x,
            y,
        });
        if before != task {
            self.put_down(id, before);
        }
        if let Some(crew) = self.crews.iter().find(|crew| crew.id == id)
            && crew.arrived_on_step.is_some()
        {
            self.say(EventKind::CrewArrived {
                crew: id,
                task: task.kind(),
                x,
                y,
            });
        }
        self.arrivals();
        Ok(())
    }

    pub(crate) fn move_crews(&mut self) {
        for index in 0..self.crews.len() {
            let speed = self.walking_speed(self.crews[index].task);
            let crew = &mut self.crews[index];
            if crew.arrived_on_step.is_none() {
                let steps = i64::from(self.clock.step - crew.set_off_on_step);
                let travelled = speed * steps / i64::from(STEPS_PER_SECOND);
                crew.at = crew.set_off_from.towards(crew.target, travelled);
            }
        }
        self.arrivals();
    }

    fn arrivals(&mut self) {
        for index in 0..self.crews.len() {
            let crew = &mut self.crews[index];
            if crew.arrived_on_step.is_some() || crew.at != crew.target {
                continue;
            }
            crew.arrived_on_step = Some(self.clock.step);
            let event = EventKind::CrewArrived {
                crew: crew.id,
                task: crew.task.kind(),
                x: crew.at.x,
                y: crew.at.y,
            };
            if crew.task == Task::Move {
                crew.task = Task::Idle;
            }
            self.say(event);
        }
    }

    /// Crews work once a second, counted from when each one arrived.
    pub(crate) fn work(&mut self) {
        for index in 0..self.crews.len() {
            let crew = &self.crews[index];
            let task = crew.task;
            if let Task::Gather { pile } = task
                && !self.salvage.piles.iter().any(|other| other.id == pile)
            {
                self.finish(index, FinishedReason::PileEmpty);
                continue;
            }
            let second_passed = crew.arrived_on_step.is_some_and(|arrived| {
                self.clock.step > arrived
                    && (self.clock.step - arrived).is_multiple_of(STEPS_PER_SECOND)
            });
            if !second_passed {
                continue;
            }
            match task {
                Task::Idle | Task::Move | Task::Fetch { .. } | Task::Carry { .. } => {}
                Task::Shelter => self.heal(index),
                Task::Gather { pile } => self.gather(index, pile),
                Task::RepairPad | Task::RepairShield { .. } | Task::RepairBuilding { .. } => {
                    self.repair(index, task);
                }
            }
        }
    }

    fn heal(&mut self, index: usize) {
        let full = self.rules.crews.health;
        let crew = &mut self.crews[index];
        if crew.health == full {
            return;
        }
        crew.health = (crew.health + self.rules.crews.heal_per_second).min(full);
        if crew.health == full {
            let event = EventKind::CrewRecovered {
                crew: crew.id,
                x: crew.at.x,
                y: crew.at.y,
                rare_metal_paid: 0,
            };
            self.say(event);
        }
    }

    fn repair(&mut self, index: usize, task: Task) {
        let rate = self.rules.crews.repair_per_second;
        let crew = self.crews[index].id;
        let find = |shield: u32| self.shields.iter().position(|other| other.id == shield);
        let shield = match task {
            Task::RepairShield { shield } => find(shield),
            _ => None,
        };
        let (health, full) = match (task, shield) {
            (Task::RepairBuilding { building }, _) => self.building_health(building),
            (_, Some(shield)) => (self.shields[shield].health, self.rules.shields.health),
            (_, None) => (self.pad.health, self.rules.pad.health),
        };
        if health == full {
            self.finish(index, FinishedReason::Repaired);
            return;
        }
        let price = self.rules.crews.repair_metal_per_second;
        if self.salvage.metal < price {
            self.finish(index, FinishedReason::NoMetal);
            return;
        }
        self.salvage.metal -= price;
        let health = (health + rate).min(full);
        if let Task::RepairBuilding { building } = task {
            self.building_repaired(building, crew, health);
        } else if let Some(shield) = shield {
            let shield = &mut self.shields[shield];
            shield.health = health;
            let event = EventKind::ShieldRepaired {
                shield: shield.id,
                crew,
                x: shield.at.x,
                y: shield.at.y,
                health,
            };
            self.say(event);
        } else {
            self.pad.health = health;
            self.say(EventKind::PadRepaired {
                crew,
                x: self.pad.at.x,
                y: self.pad.at.y,
                health,
            });
        }
        if health == full {
            self.finish(index, FinishedReason::Repaired);
        }
    }

    pub(crate) fn finish(&mut self, index: usize, reason: FinishedReason) {
        let crew = &mut self.crews[index];
        crew.stop(self.clock.step);
        let event = EventKind::CrewFinished {
            crew: crew.id,
            reason,
            x: crew.at.x,
            y: crew.at.y,
        };
        self.say(event);
    }

    /// If every crew is down and there is not enough to treat even one, the first comes back
    /// free, so there is always a way out. Only during calm, like treatment.
    pub(crate) fn rescue_if_stuck(&mut self) {
        if self.clock.phase == Phase::Calm
            && self.crews.iter().all(|crew| {
                crew.health == 0 && self.salvage.rare_metal < self.treatment_price(crew.id)
            })
        {
            self.bring_back(0, 0);
        }
    }

    /// As calm begins, crews that are down wait for treatment.
    pub(crate) fn care_for_crews(&mut self) {
        self.calm_finds_home();
        self.rescue_if_stuck();
        for index in 0..self.crews.len() {
            let crew = &self.crews[index];
            if crew.health > 0 {
                continue;
            }
            let event = EventKind::CrewAwaitsTreatment {
                crew: crew.id,
                x: crew.at.x,
                y: crew.at.y,
                rare_metal_cost: self.treatment_price(crew.id),
            };
            self.say(event);
        }
    }

    pub(crate) fn treat(&mut self, id: u32) -> Result<(), RefusedReason> {
        let index = self.crews.iter().position(|crew| crew.id == id);
        let index = index.ok_or(RefusedReason::NoSuchCrew)?;
        if self.crews[index].health > 0 {
            return Err(RefusedReason::CrewNotDown);
        }
        if self.clock.phase != Phase::Calm {
            return Err(RefusedReason::NotCalm);
        }
        let price = self.treatment_price(id);
        if self.salvage.rare_metal < price {
            return Err(RefusedReason::NotEnoughRareMetal);
        }
        self.salvage.rare_metal -= price;
        self.bring_back(index, price);
        Ok(())
    }

    fn bring_back(&mut self, index: usize, rare_metal_paid: u32) {
        let crew = &mut self.crews[index];
        crew.health = self.rules.crews.health;
        crew.at = self.pad.at;
        crew.stop(self.clock.step);
        let event = EventKind::CrewRecovered {
            crew: crew.id,
            x: self.pad.at.x,
            y: self.pad.at.y,
            rare_metal_paid,
        };
        let id = crew.id;
        self.say(event);
        self.no_longer_down(id);
    }

    /// Crews on their way to a shield that has moved follow it.
    pub(crate) fn follow_shield(&mut self, id: u32, to: Point) {
        for crew in &mut self.crews {
            if crew.task == (Task::RepairShield { shield: id }) {
                crew.target = to;
                crew.set_off_from = crew.at;
                crew.set_off_on_step = self.clock.step;
                crew.arrived_on_step = None;
            }
        }
    }

    pub(crate) fn hurt_crews(&mut self, zone: &Zone, toll: &mut Toll) {
        let blast = zone.size as i32 * self.rules.falls.blast_radius_per_size;
        for index in 0..self.crews.len() {
            let crew = &self.crews[index];
            if crew.health == 0 || !crew.at.within(blast, zone.lands_at) {
                continue;
            }
            let (id, at) = (crew.id, crew.at);
            let safe = if crew.is_sheltered() {
                Ok((SavedReason::Shelter, None))
            } else {
                self.stop_blast(zone, at, toll)
                    .map(|shield| (SavedReason::Shield, Some(shield)))
            };
            let (cover, shield) = match safe {
                Ok((reason, shield)) => {
                    self.say(EventKind::CrewSaved {
                        crew: id,
                        reason,
                        shield,
                        zone: zone.id,
                        x: at.x,
                        y: at.y,
                        size: zone.size,
                    });
                    continue;
                }
                Err(why) => why,
            };
            let crew = &mut self.crews[index];
            let damage = (zone.size * self.rules.crews.damage_per_size).min(crew.health);
            crew.health -= damage;
            let task = crew.task;
            let down = crew.health == 0;
            if crew.health == 0 {
                crew.stop(self.clock.step);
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
            if down {
                self.put_down(id, task);
            }
        }
    }

    pub(crate) fn crew_views(&self) -> Vec<CrewView> {
        let view = |(crew, start): (&Crew, &CrewStart)| CrewView {
            id: crew.id,
            name: start.name.clone(),
            x: crew.at.x,
            y: crew.at.y,
            target_x: crew.target.x,
            target_y: crew.target.y,
            task: crew.task.kind(),
            can_be_treated: crew.health == 0 && self.clock.phase == Phase::Calm,
            health: crew.health,
            max_health: self.rules.crews.health,
            home: self.fetching.as_ref().map(|_| self.is_home(crew.id)),
            treatment_cost: self
                .fetching
                .as_ref()
                .map(|_| self.treatment_price(crew.id)),
        };
        self.crews
            .iter()
            .zip(&self.rules.crews.start)
            .map(view)
            .collect()
    }

    pub(crate) fn check_saved_crews(&self) -> Result<(), String> {
        let rules = &self.rules.crews;
        ensure(self.crews.len() == rules.start.len(), "the number of crews")?;
        for (id, crew) in (1..).zip(&self.crews) {
            let task_fits = match crew.task {
                Task::Idle => crew.arrived_on_step.is_some(),
                Task::Move => crew.arrived_on_step.is_none(),
                Task::Shelter | Task::RepairPad => crew.target == self.pad.at,
                // Another crew may have just emptied the pile. This one notices a step later.
                Task::Gather { pile } => self.had_pile(pile),
                Task::RepairShield { shield } => self
                    .shields
                    .iter()
                    .any(|other| other.id == shield && other.at == crew.target),
                Task::RepairBuilding { building } => self.building_stands_at(building, crew.target),
                // Fetching checks these itself.
                Task::Fetch { .. } => true,
                Task::Carry { .. } => crew.target == self.pad.at,
            };
            let there = crew
                .arrived_on_step
                .is_none_or(|step| step <= self.clock.step && crew.at == crew.target);
            ensure(
                crew.id == id
                    && is_on_map(crew.at)
                    && is_on_map(crew.target)
                    && is_on_map(crew.set_off_from)
                    && crew.health <= rules.health
                    && (crew.health > 0 || crew.task == Task::Idle)
                    && crew.set_off_on_step <= self.clock.step
                    && there
                    && task_fits,
                "a crew",
            )?;
        }
        Ok(())
    }
}
