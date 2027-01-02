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
    pub(crate) past_wall: Option<crate::walls::Rest>,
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
        self.build_shield_for(x, y, self.shield_cost()).map(|_| ())
    }

    /// Takes this metal and rare metal, and returns the id of the shield. Nothing changes if it is
    /// refused.
    pub(crate) fn build_shield_for(
        &mut self,
        x: i32,
        y: i32,
        (metal, rare_metal): (u32, u32),
    ) -> Result<u32, RefusedReason> {
        let at = on_map(x, y)?;
        if !self.is_seen(at) {
            return Err(RefusedReason::NotSeen);
        }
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
        Ok(id)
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
    fn shield_to_stop(&self, at: Point, size: u32) -> Option<usize> {
        self.best_shield_over(at, |shield| {
            let cost = self.shield_blast_damage(shield.id, size).unwrap_or(0);
            i64::from(shield.health) - i64::from(cost)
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
        size.saturating_mul(self.strained(self.shield_damage_per_size(id)))
    }

    /// What this shield loses now when it keeps a blast of this size from something. `None`
    /// while that costs shields nothing.
    pub(crate) fn shield_blast_damage(&self, id: u32, size: u32) -> Option<u32> {
        let cost = self.shield_blast_damage_per_size(id)?;
        Some(size.saturating_mul(self.strained(cost)))
    }

    /// The shield that keeps the blast of this slag from this place, or else why none does and
    /// which one should have. A shield pays for that once for each piece, and then
    /// saves everything it covers from that piece before another shield has to pay. One left
    /// with nothing breaks, and then the next shield there has to stop it.
    ///
    /// It always pays for the whole piece, also when a wall took part of the blast on the way to
    /// this place. Otherwise the price would depend on who stands where.
    pub(crate) fn stop_blast(
        &mut self,
        zone: &Zone,
        at: Point,
        toll: &mut Toll,
    ) -> Result<u32, (Cover, Option<u32>)> {
        let has_paid =
            |shield: &&Shield| toll.paid.contains(&shield.id) && self.is_protected_by(shield, at);
        if let Some(shield) = self.shields.iter().find(has_paid) {
            return Ok(shield.id);
        }
        while let Some(index) = self.shield_to_stop(at, zone.size) {
            let id = self.shields[index].id;
            let Some(cost) = self.shield_blast_damage(id, zone.size) else {
                return Ok(id);
            };
            let shield = &mut self.shields[index];
            toll.paid.push(id);
            let damage = cost.min(shield.health);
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

    /// Whether slag of this size would get through to the pad from any of these places, with
    /// everything as it is now. It counts the shields and generators that will be ready when the
    /// fall begins. It lets the slag land on a copy, so that the preview can never go by other
    /// rules.
    pub(crate) fn would_hurt_pad(&self, places: impl Iterator<Item = Point>, size: u32) -> bool {
        // Without slag nothing can hurt the pad, and most looks at a beacon find none.
        if size == 0 {
            return false;
        }
        let mut then = self.clone();
        then.events.clear();
        // Time stands still in the copy, so what will be ready by then is made ready now.
        if self.clock.phase == Phase::Warning {
            let (step, by) = (self.clock.step, self.clock.phase_ends);
            for shield in &mut then.shields {
                if (step..=by).contains(&shield.ready_on_step) {
                    shield.ready_on_step = step;
                }
            }
            then.finish_generators(by);
        }
        let mut places = places.filter(|&at| then.may_reach_pad(at, size));
        places.any(|at| then.landing_hurts_pad(at, size))
    }

    fn landing_hurts_pad(&self, at: Point, size: u32) -> bool {
        let mut copy = self.clone();
        copy.land(
            &Zone {
                id: 0,
                centre: at,
                likely_size: size,
                lands_at: at,
                lands_on_step: self.clock.step,
                size,
            },
            true,
        );
        let mut events = copy.events.iter();
        events.any(|event| matches!(event.kind, EventKind::PadDamaged { .. }))
    }

    /// A gale has many places to try, and this is much quicker than a copy. `false` only if slag
    /// that lands here is too far from the pad, is stopped whole by a wall or the shield it lands
    /// on, or sets off no storehouse and leaves another shield over the pad that can take its blast
    /// with the power that is left then.
    fn may_reach_pad(&self, at: Point, size: u32) -> bool {
        let size = self.hits_as_size(at, size);
        let blast = self.blast_radius(size);
        let reach = blast + self.rules.pad.radius;
        if !self.pad.at.within(reach, at) || self.wall_saves_pad(at, size) {
            return false;
        }
        let hit = self.shield_to_hit(at, size);
        if hit.is_some_and(|index| self.health_after_hit(&self.shields[index], size) > 0) {
            return false;
        }
        // That can break generators and the shields over the pad. Only the copy knows which.
        if self.may_set_off_store(at, blast) {
            return true;
        }
        // A part can raise the cost for one shield, so each has a worst of its own.
        let may_be_short = self.may_be_short_after(u32::from(hit.is_some()), at, blast);
        let worst = |id| {
            let cost = self.shield_blast_damage_per_size(id).unwrap_or(0);
            size.saturating_mul(if may_be_short {
                self.strained_if_short(cost)
            } else {
                cost
            })
        };
        let mut others = self.shields.iter().enumerate();
        !others.any(|(index, shield)| {
            Some(index) != hit
                && shield.health > worst(shield.id)
                && self.is_protected_by(shield, self.pad.at)
        })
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

#[cfg(test)]
mod tests {
    use serde_json::{from_value, json};

    use super::*;
    use crate::random::Random;
    use crate::{Event, RECORDINGS, Replay};

    /// The same with a part on every shield. Slag costs the first one more, the next less, and so
    /// on in turn.
    fn with_parts(sim: &Sim) -> Sim {
        let part = |name: &str, radius: i32, damage: u32| {
            let shield = json!({"radius_percent": radius, "damage_percent": damage});
            json!({"name": name, "metal": 0, "rare_metal": 0, "changes": {"shield": shield}})
        };
        let fitted =
            |shield: &Shield| json!({"on": "shield", "id": shield.id, "part": shield.id % 2});
        let fitted: Vec<_> = sim.shields.iter().map(fitted).collect();
        let mut sim = sim.clone();
        let rules = json!({"parts": [part("strong", 130, 60), part("weak", 100, 250)]});
        sim.rules.upgrades = from_value(rules).unwrap();
        sim.upgrades = from_value(json!({"fitted": fitted})).unwrap();
        sim
    }

    /// The quick look may let a place through that is safe, but never leave out one that is not.
    #[test]
    fn no_place_that_hurts_the_pad_is_left_out() {
        for parts in [false, true] {
            let (mut left_out, mut hurt) = (0, 0);
            for (name, text) in RECORDINGS {
                let look = |sim: &Sim, _: &[Event]| {
                    // A beacon calls nothing outside these, and slag never lands there.
                    let slag_is_near = matches!(sim.clock.phase, Phase::Warning | Phase::Fall);
                    if !slag_is_near || !sim.clock.step.is_multiple_of(100) {
                        return;
                    }
                    let sim = if parts { with_parts(sim) } else { sim.clone() };
                    for place in 0..17 * 17 {
                        let at = Point {
                            x: sim.pad.at.x + (place % 17 - 8) * 256,
                            y: sim.pad.at.y + (place / 17 - 8) * 256,
                        };
                        for size in 1..=4 {
                            let hurts = sim.landing_hurts_pad(at, size);
                            hurt += u32::from(hurts);
                            if !sim.may_reach_pad(at, size) {
                                left_out += 1;
                                let step = sim.clock.step;
                                assert!(
                                    !hurts,
                                    "{name}, parts {parts}, step {step}, {at:?}, size {size}"
                                );
                            }
                        }
                    }
                };
                Replay::from_json(text).unwrap().watch(look).unwrap();
            }
            assert!(left_out > 1000 && hurt > 1000, "{left_out} {hurt}");
        }
    }

    /// The same while power decides whether the last shield over the pad holds.
    #[test]
    fn no_harm_is_left_out_while_power_is_short() {
        let (_, text) = RECORDINGS
            .iter()
            .find(|(name, _)| *name == "power.json")
            .unwrap();
        // How often a place was left out with a generator near, and with power short.
        let (mut near_generator, mut while_short) = (0, 0);
        let look = |sim: &Sim, _: &[Event]| {
            let step = sim.clock.step;
            if sim.clock.phase != Phase::Warning || !step.is_multiple_of(10) {
                return;
            }
            for seed in 0..200 {
                let mut random = Random::for_fall(seed, step);
                let mut sim = sim.clone();
                let pad = sim.pad.at;
                sim.rules.shields.blast_damage_per_size = Some(15);
                sim.shields = (1..=2 + random.below(4))
                    .map(|id| Shield {
                        id,
                        at: Point {
                            x: pad.x + random.between(-1500, 1500),
                            y: pad.y + random.between(-1500, 1500),
                        },
                        health: 1 + random.below(150),
                        ready_on_step: 0,
                    })
                    .collect();
                for _ in 0..20 {
                    let at = Point {
                        x: pad.x + random.between(-2048, 2048),
                        y: pad.y + random.between(-2048, 2048),
                    };
                    let size = 1 + random.below(5);
                    if sim.may_reach_pad(at, size) {
                        continue;
                    }
                    let is_short = sim.power_view().unwrap().is_short;
                    while_short += u32::from(is_short);
                    let blast = sim.blast_radius(size);
                    near_generator += u32::from(!is_short && sim.may_be_short_after(0, at, blast));
                    let shields = &sim.shields;
                    assert!(
                        !sim.landing_hurts_pad(at, size),
                        "step {step}, {at:?}, size {size}, {shields:?}"
                    );
                }
            }
        };
        Replay::from_json(text).unwrap().watch(look).unwrap();
        assert!(
            near_generator > 100 && while_short > 100,
            "{near_generator} {while_short}"
        );
    }
}
