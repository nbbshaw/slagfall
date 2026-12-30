//! Shields: what they cost, where they stand, and what they save.

mod rules;

use std::cmp::Reverse;

use serde::{Deserialize, Serialize};

pub use rules::{ShieldRules, ShieldStart};

use crate::pad::Pad;
use crate::point::Point;
use crate::save::{ensure, is_on_map};
use crate::sim::{Sim, on_map};
use crate::{Cover, EventKind, RefusedReason, Rules, STEPS_PER_SECOND, ShieldView};

/// Raise this when what a save holds of this feature changes shape.
pub(crate) const VERSION: u32 = 1;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Shield {
    pub(crate) id: u32,
    pub(crate) at: Point,
    pub(crate) health: u32,
    ready_on_step: u32,
}

impl Shield {
    pub(crate) fn protects(&self, step: u32, radius: i32, at: Point) -> bool {
        self.health > 0 && step >= self.ready_on_step && self.at.within(radius, at)
    }
}

/// The shields that stand from the start, ready.
pub(crate) fn starting_shields(rules: &Rules, pad: &Pad) -> Vec<Shield> {
    (1..)
        .zip(&rules.shields.start)
        .map(|(id, start)| Shield {
            id,
            at: pad.offset(start.x, start.y),
            health: rules.shields.health,
            ready_on_step: 0,
        })
        .collect()
}

impl Sim {
    pub(crate) fn build_shield(&mut self, x: i32, y: i32) -> Result<(), RefusedReason> {
        let at = on_map(x, y)?;
        let (metal, rare_metal) = self.shield_cost();
        if self.salvage.metal < metal {
            return Err(RefusedReason::NotEnoughMetal);
        }
        if self.salvage.rare_metal < rare_metal {
            return Err(RefusedReason::NotEnoughRareMetal);
        }
        self.salvage.metal -= metal;
        self.salvage.rare_metal -= rare_metal;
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

    pub(crate) fn move_shield(&mut self, shield: u32, x: i32, y: i32) -> Result<(), RefusedReason> {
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

    /// Each shield costs more than the last, so there is never enough shield for everything.
    pub(crate) fn shield_cost(&self) -> (u32, u32) {
        let costs = &self.rules.shields;
        let built = (self.shields.len() - costs.start.len()) as u32;
        (
            costs.metal_cost + costs.metal_cost_rise * built,
            costs.rare_metal_cost + costs.rare_metal_cost_rise * built,
        )
    }

    fn set_up_shield(&mut self, id: u32) {
        let ready_on_step = self.clock.step + self.rules.shields.setup_seconds * STEPS_PER_SECOND;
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

    pub(crate) fn shields_ready(&mut self) {
        for index in 0..self.shields.len() {
            let shield = &self.shields[index];
            if shield.ready_on_step == self.clock.step && shield.health > 0 {
                self.say(EventKind::ShieldReady {
                    shield: shield.id,
                    x: shield.at.x,
                    y: shield.at.y,
                });
            }
        }
    }

    /// The working shield that protects this place. The strongest does, and the oldest of
    /// those that are equal.
    pub(crate) fn shield_over(&self, at: Point) -> Option<usize> {
        let radius = self.rules.shields.radius;
        (0..self.shields.len())
            .filter(|&index| self.shields[index].protects(self.clock.step, radius, at))
            .min_by_key(|&index| Reverse(self.shields[index].health))
    }

    /// The shield that protects this place, or else why none does and which one should have.
    /// `broken` is a shield that this same slag just broke.
    pub(crate) fn cover(
        &self,
        at: Point,
        broken: Option<(u32, Point)>,
    ) -> Result<u32, (Cover, Option<u32>)> {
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

    pub(crate) fn shield_views(&self) -> Vec<ShieldView> {
        let view = |shield: &Shield| ShieldView {
            id: shield.id,
            x: shield.at.x,
            y: shield.at.y,
            radius: self.rules.shields.radius,
            health: shield.health,
            max_health: self.rules.shields.health,
            ready_at_step: shield.ready_on_step,
        };
        self.shields.iter().map(view).collect()
    }

    pub(crate) fn check_saved_shields(&self) -> Result<(), String> {
        let rules = &self.rules.shields;
        // Far more than anyone can build, and few enough that the next price cannot overflow.
        let most = rules.start.len() + 10_000;
        ensure(
            (rules.start.len()..=most).contains(&self.shields.len()),
            "the number of shields",
        )?;
        let setup = rules.setup_seconds * STEPS_PER_SECOND;
        // Ids must run in order, because set_up_shield() finds a shield by its place.
        for (id, shield) in (1..).zip(&self.shields) {
            ensure(
                shield.id == id
                    && is_on_map(shield.at)
                    && shield.health <= rules.health
                    && shield.ready_on_step <= self.clock.step + setup,
                "a shield",
            )?;
        }
        Ok(())
    }
}
