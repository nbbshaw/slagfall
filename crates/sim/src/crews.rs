//! Crews: where they walk and what they do when they get there.

use serde::{Deserialize, Serialize};

use crate::point::Point;
use crate::sim::Sim;
use crate::{EventKind, FinishedReason, Phase, RefusedReason, STEPS_PER_SECOND, TaskKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Task {
    Idle,
    Move,
    Shelter,
    Gather { pile: u32 },
    RepairPad,
    RepairShield { shield: u32 },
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

    pub(crate) fn stop(&mut self, step: u32) {
        self.task = Task::Idle;
        self.target = self.at;
        self.arrived_on_step = Some(step);
    }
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
        let step = self.step;
        let crew = self
            .crews
            .iter_mut()
            .find(|crew| crew.id == id)
            .ok_or(RefusedReason::NoSuchCrew)?;
        if crew.health == 0 {
            return Err(RefusedReason::CrewDown);
        }
        // The same order again must not restart the walk or the work.
        if crew.task != task || crew.target != target {
            crew.task = task;
            crew.target = target;
            crew.set_off_from = crew.at;
            crew.set_off_on_step = step;
            crew.arrived_on_step = None;
        }
        let Point { x, y } = target;
        self.say(EventKind::CrewOrdered {
            crew: id,
            task: task.kind(),
            x,
            y,
        });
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
        let speed = i64::from(self.rules.crews.speed_per_second);
        for crew in &mut self.crews {
            if crew.arrived_on_step.is_none() {
                let steps = i64::from(self.step - crew.set_off_on_step);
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
            crew.arrived_on_step = Some(self.step);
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
                && !self.piles.iter().any(|other| other.id == pile)
            {
                self.finish(index, FinishedReason::PileEmpty);
                continue;
            }
            let second_passed = crew.arrived_on_step.is_some_and(|arrived| {
                self.step > arrived && (self.step - arrived).is_multiple_of(STEPS_PER_SECOND)
            });
            if !second_passed {
                continue;
            }
            match task {
                Task::Idle | Task::Move => {}
                Task::Shelter => self.heal(index),
                Task::Gather { pile } => self.gather(index, pile),
                Task::RepairPad | Task::RepairShield { .. } => self.repair(index, task),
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

    /// Rare metal first, because it is the part that will not last.
    fn gather(&mut self, index: usize, pile: u32) {
        let place = self
            .piles
            .iter()
            .position(|other| other.id == pile)
            .expect("work() checks that the pile is there");
        let found = &mut self.piles[place];
        let rate = self.rules.crews.gather_per_second;
        let rare_metal = rate.min(found.rare_metal);
        let metal = (rate - rare_metal).min(found.metal);
        found.rare_metal -= rare_metal;
        found.metal -= metal;
        let empty = found.rare_metal == 0 && found.metal == 0;
        self.metal += metal;
        self.rare_metal += rare_metal;
        self.rare_metal_gathered += rare_metal;

        let crew = &self.crews[index];
        self.say(EventKind::MetalGathered {
            crew: crew.id,
            pile,
            x: crew.at.x,
            y: crew.at.y,
            metal,
            rare_metal,
        });
        if empty {
            self.piles.remove(place);
            self.finish(index, FinishedReason::PileEmpty);
        }
    }

    fn repair(&mut self, index: usize, task: Task) {
        let rate = self.rules.crews.repair_per_second;
        let crew = self.crews[index].id;
        let shield = match task {
            Task::RepairShield { shield } => {
                self.shields.iter_mut().find(|other| other.id == shield)
            }
            _ => None,
        };
        let (health, full) = match &shield {
            Some(shield) => (shield.health, self.rules.shields.health),
            None => (self.pad_health, self.rules.pad.health),
        };
        if health == full {
            self.finish(index, FinishedReason::Repaired);
            return;
        }
        let price = self.rules.crews.repair_metal_per_second;
        if self.metal < price {
            self.finish(index, FinishedReason::NoMetal);
            return;
        }
        self.metal -= price;
        let health = (health + rate).min(full);
        let event = if let Some(shield) = shield {
            shield.health = health;
            EventKind::ShieldRepaired {
                shield: shield.id,
                crew,
                x: shield.at.x,
                y: shield.at.y,
                health,
            }
        } else {
            self.pad_health = health;
            EventKind::PadRepaired {
                crew,
                x: self.pad.x,
                y: self.pad.y,
                health,
            }
        };
        self.say(event);
        if health == full {
            self.finish(index, FinishedReason::Repaired);
        }
    }

    fn finish(&mut self, index: usize, reason: FinishedReason) {
        let crew = &mut self.crews[index];
        crew.stop(self.step);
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
        if self.phase == Phase::Calm
            && self.rare_metal < self.rules.crews.treatment_cost
            && self.crews.iter().all(|crew| crew.health == 0)
        {
            self.bring_back(0, 0);
        }
    }

    /// As calm begins, crews that are down wait for treatment.
    pub(crate) fn care_for_crews(&mut self) {
        self.rescue_if_stuck();
        let cost = self.rules.crews.treatment_cost;
        for index in 0..self.crews.len() {
            let crew = &self.crews[index];
            if crew.health > 0 {
                continue;
            }
            let event = EventKind::CrewAwaitsTreatment {
                crew: crew.id,
                x: crew.at.x,
                y: crew.at.y,
                rare_metal_cost: cost,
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
        if self.phase != Phase::Calm {
            return Err(RefusedReason::NotCalm);
        }
        let price = self.rules.crews.treatment_cost;
        if self.rare_metal < price {
            return Err(RefusedReason::NotEnoughRareMetal);
        }
        self.rare_metal -= price;
        self.bring_back(index, price);
        Ok(())
    }

    fn bring_back(&mut self, index: usize, rare_metal_paid: u32) {
        let crew = &mut self.crews[index];
        crew.health = self.rules.crews.health;
        crew.at = self.pad;
        crew.stop(self.step);
        let event = EventKind::CrewRecovered {
            crew: crew.id,
            x: self.pad.x,
            y: self.pad.y,
            rare_metal_paid,
        };
        self.say(event);
    }

    /// Crews on their way to a shield that has moved follow it.
    pub(crate) fn follow_shield(&mut self, id: u32, to: Point) {
        for crew in &mut self.crews {
            if crew.task == (Task::RepairShield { shield: id }) {
                crew.target = to;
                crew.set_off_from = crew.at;
                crew.set_off_on_step = self.step;
                crew.arrived_on_step = None;
            }
        }
    }
}
