//! Shields: what they cost, where they stand, and what they save.

mod rules;

use std::cmp::Reverse;

use serde::{Deserialize, Serialize};

pub use rules::{ShieldRules, ShieldStart};

use crate::falls::Zone;
use crate::pad::Pad;
use crate::point::Point;
use crate::save::{ensure, is_on_map};
use crate::sim::{Sim, on_map};
use crate::walls::Rest;
use crate::{Cover, EventKind, Phase, RefusedReason, Rules, STEPS_PER_SECOND, ShieldView};

/// Raise this when what a save holds of this feature changes shape or meaning.
pub(crate) const VERSION: u32 = 2;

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

/// One piece of slag, and what it has done to shields and walls so far.
#[derive(Default)]
pub(crate) struct Toll {
    /// How large it really is, also when walls make its blast count as more.
    pub(crate) size: u32,
    /// The shields it broke, and where they stand.
    pub(crate) broken: Vec<(u32, Point)>,
    /// The shields that took its blast.
    paid: Vec<u32>,
    /// What a wall left of its blast, once it has reached one.
    pub(crate) past_wall: Option<Rest>,
}

impl Toll {
    pub(crate) fn of(size: u32) -> Self {
        Self {
            size,
            ..Self::default()
        }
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
        if !self.is_seen(at) {
            return Err(RefusedReason::NotSeen);
        }
        let (metal, rare_metal) = self.shield_cost();
        if self.salvage.metal < metal {
            return Err(RefusedReason::NotEnoughMetal);
        }
        if self.salvage.rare_metal < rare_metal {
            return Err(RefusedReason::NotEnoughRareMetal);
        }
        self.salvage.metal -= metal;
        self.salvage.rare_metal -= rare_metal;
        self.spend_audit_prize();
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
        let seen = self.is_seen(at);
        let found = self.shields.iter_mut().find(|other| other.id == shield);
        let found = found.ok_or(RefusedReason::NoSuchShield)?;
        if !seen {
            return Err(RefusedReason::NotSeen);
        }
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
        let rare_metal = if self.has_audit_prize() {
            0
        } else {
            costs.rare_metal_cost + costs.rare_metal_cost_rise * built
        };
        (costs.metal_cost + costs.metal_cost_rise * built, rare_metal)
    }

    /// The shield protects nothing until the step that this returns.
    pub(crate) fn start_setup(&mut self, id: u32) -> u32 {
        let ready_on_step = self.clock.step + self.rules.shields.setup_seconds * STEPS_PER_SECOND;
        self.shields[id as usize - 1].ready_on_step = ready_on_step;
        ready_on_step
    }

    fn set_up_shield(&mut self, id: u32) {
        let ready_on_step = self.start_setup(id);
        let Point { x, y } = self.shields[id as usize - 1].at;
        self.say(EventKind::ShieldPlaced {
            shield: id,
            x,
            y,
            ready_at_step: ready_on_step,
        });
        self.show_zones();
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

    fn is_protected_by(&self, shield: &Shield, at: Point) -> bool {
        shield.protects(self.clock.step, self.shield_radius(shield.id), at)
    }

    /// The strongest working shield over this place, and the oldest of those that are equal.
    pub(crate) fn shield_over(&self, at: Point) -> Option<usize> {
        self.best_shield_over(at, |shield| i64::from(shield.health))
    }

    /// The working shield that takes slag of this size which lands here. It is the one that has
    /// the most left afterwards, because a part can make a hit cost one shield less than another.
    pub(crate) fn shield_to_hit(&self, at: Point, size: u32) -> Option<usize> {
        self.best_shield_over(at, |shield| self.health_after_hit(shield, size))
    }

    /// The working shield that keeps this blast from this place, chosen in the same way.
    fn shield_to_stop(&self, at: Point, size: u32, rest: Rest) -> Option<usize> {
        self.best_shield_over(at, |shield| {
            let cost = self.shield_blast_damage(shield.id, size).unwrap_or(0);
            i64::from(shield.health) - i64::from(rest.of(cost))
        })
    }

    /// What slag of this size would leave of it. Nothing or less breaks it.
    fn health_after_hit(&self, shield: &Shield, size: u32) -> i64 {
        i64::from(shield.health) - i64::from(self.shield_hit_damage(shield.id, size))
    }

    fn best_shield_over(&self, at: Point, worth: impl Fn(&Shield) -> i64) -> Option<usize> {
        (0..self.shields.len())
            .filter(|&index| self.is_protected_by(&self.shields[index], at))
            .min_by_key(|&index| Reverse(worth(&self.shields[index])))
    }

    /// What slag of this size costs the shield it lands on now.
    pub(crate) fn shield_hit_damage(&self, id: u32, size: u32) -> u32 {
        self.strained(size * self.shield_damage_per_size(id))
    }

    /// What this shield loses now when it keeps a blast of this size from something. `None`
    /// while that costs shields nothing.
    pub(crate) fn shield_blast_damage(&self, id: u32, size: u32) -> Option<u32> {
        let cost = self.shield_blast_damage_per_size(id)?;
        Some(self.strained(size * cost))
    }

    /// The shield that keeps the blast of this slag from this place, or else why none does and
    /// which one should have. In the trial, a shield pays for that once for each piece, and then
    /// saves everything it covers from that piece before another shield has to pay. One left
    /// with nothing breaks, and then the next shield there has to stop it.
    pub(crate) fn stop_blast(
        &mut self,
        zone: &Zone,
        at: Point,
        rest: Rest,
        toll: &mut Toll,
    ) -> Result<u32, (Cover, Option<u32>)> {
        let has_paid =
            |shield: &&Shield| toll.paid.contains(&shield.id) && self.is_protected_by(shield, at);
        if let Some(shield) = self.shields.iter().find(has_paid) {
            return Ok(shield.id);
        }
        while let Some(index) = self.shield_to_stop(at, zone.size, rest) {
            let id = self.shields[index].id;
            let Some(cost) = self.shield_blast_damage(id, zone.size) else {
                return Ok(id);
            };
            let shield = &mut self.shields[index];
            toll.paid.push(id);
            let damage = rest.of(cost).min(shield.health);
            shield.health -= damage;
            let (health, Point { x, y }) = (shield.health, shield.at);
            if health == 0 {
                toll.broken.push((id, shield.at));
            }
            self.say(EventKind::ShieldTookBlast {
                shield: id,
                zone: zone.id,
                x,
                y,
                size: toll.size,
                damage,
                health,
            });
            if health > 0 {
                return Ok(id);
            }
        }
        let mut broken = toll.broken.iter();
        if let Some((id, _)) =
            broken.find(|(id, middle)| middle.within(self.shield_radius(*id), at))
        {
            return Err((Cover::Failed, Some(*id)));
        }
        let mut here = self
            .shields
            .iter()
            .filter(|shield| shield.at.within(self.shield_radius(shield.id), at));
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

    /// Whether slag of this size, coming down here, would get through to the pad, with the shields
    /// as they are now. It counts those that will be ready when the fall begins. The same rules as
    /// when slag lands, but nothing changes.
    pub(crate) fn would_hurt_pad(&self, at: Point, size: u32) -> bool {
        let (size, rest) = self.walls_would_leave(at, size);
        let step = if self.clock.phase == Phase::Warning {
            self.clock.phase_ends
        } else {
            self.clock.step
        };
        let over = |place: Point| {
            let covers =
                move |shield: &&Shield| shield.protects(step, self.shield_radius(shield.id), place);
            self.shields.iter().filter(covers)
        };
        // The one with the most left takes the hit, and is gone if that is nothing.
        let left = |shield: &Shield| self.health_after_hit(shield, size);
        let hit = over(at).max_by_key(|shield| (left(shield), Reverse(shield.id)));
        if hit.is_some_and(|shield| left(shield) > 0) {
            return false;
        }
        let blast = self.blast_radius(size) + self.rules.pad.radius;
        if size == 0 || rest.is_nothing() || !self.pad.at.within(blast, at) {
            return false;
        }
        // The one with the most left pays first. Each that breaks leaves more power for the rest.
        let mut others: Vec<&Shield> = over(self.pad.at)
            .filter(|shield| Some(shield.id) != hit.map(|hit| hit.id))
            .collect();
        for broken in u32::from(hit.is_some()).. {
            let left = |shield: &Shield| {
                let cost = size * self.shield_blast_damage_per_size(shield.id).unwrap_or(0);
                i64::from(shield.health) - i64::from(rest.of(self.strained_without(broken, cost)))
            };
            let next = (0..others.len())
                .max_by_key(|&index| (left(others[index]), Reverse(others[index].id)));
            match next {
                None => return true,
                Some(index) if left(others[index]) > 0 => return false,
                Some(index) => others.swap_remove(index),
            };
        }
        true
    }

    pub(crate) fn shield_views(&self) -> Vec<ShieldView> {
        let view = |shield: &Shield| ShieldView {
            id: shield.id,
            x: shield.at.x,
            y: shield.at.y,
            radius: self.shield_radius(shield.id),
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
