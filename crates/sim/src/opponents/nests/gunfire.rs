//! Guns that stand near a nest. They shoot at it by themselves while no enemy is in
//! reach that they can hit.

use super::{Breaker, HUNDREDTHS, HiveEvent, Nest};
use crate::opponents::harm::Tactic;
use crate::point::Point;
use crate::sim::Sim;
use crate::{EventKind, GunEvent, STEPS_PER_SECOND};

impl Sim {
    /// The nest that this gun shoots at now: the nearest one in reach that the player knows of,
    /// because a shot at any other would give it away. Enemies come first.
    pub(crate) fn nest_shot_by(&self, building: u32) -> Option<u32> {
        let hold = self.hive.as_ref()?;
        let (from, reach) = self.covers(building)?;
        if self.rules.hive.as_ref()?.gun_percent == 0 || self.target_of(building).is_some() {
            return None;
        }
        let in_reach = |nest: &&Nest| nest.found && from.within(reach, nest.at);
        let nests = hold.standing().filter(in_reach);
        let nearest = nests.min_by_key(|nest| (from.squared_distance(nest.at), nest.id));
        nearest.map(|nest| nest.id)
    }

    /// Every gun that has not shot at an enemy in this step shoots at a nest, once a second.
    pub(crate) fn guns_hurt_nests(&mut self) {
        if self.hive.is_none() || !self.clock.step.is_multiple_of(STEPS_PER_SECOND) {
            return;
        }
        for building in self.gun_ids() {
            let has_fired = self.events.iter().any(|event| {
                matches!(event.kind, EventKind::Guns(GunEvent::GunFired { building: fired, .. })
                    if fired == building)
            });
            if let Some(nest) = self.nest_shot_by(building).filter(|_| !has_fired) {
                self.shoot_nest(building, nest);
            }
        }
    }

    fn shoot_nest(&mut self, building: u32, id: u32) {
        let (Some((from, _)), Some(damage)) = (self.covers(building), self.gun_damage(building))
        else {
            return;
        };
        let Some((hold, rules)) = self.hive_and_rules() else {
            return;
        };
        let harm = u64::from(damage) * u64::from(HUNDREDTHS) * u64::from(rules.gun_percent) / 100;
        let harm = hold
            .mind
            .harm_done(Tactic::Guns, harm as u32, &rules.learning);
        let health = self.hurt_nest(id, harm, Some(Tactic::Guns));
        let at = self.nest_mut(id).at;
        let Point { x, y } = from;
        self.tell_of_hive(HiveEvent::NestShot {
            nest: id,
            building,
            x,
            y,
            nest_x: at.x,
            nest_y: at.y,
            health,
        });
        if health == 0 {
            self.break_nest(id, Breaker::Gun(building));
        }
    }
}
