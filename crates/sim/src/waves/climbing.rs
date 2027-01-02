//! Climbing over walls. A kind with `climb_seconds` stands on top of a wall that long, and then
//! walks on. It does the wall no harm.

use super::{Enemy, EnemyKind, WaveEvent};
use crate::STEPS_PER_SECOND;
use crate::point::Point;
use crate::sim::Sim;

/// Why an enemy does or doesn't walk in this step.
enum Climb {
    /// No wall is in its way, or it is over it.
    Over,
    /// It gets onto the wall on this side, and stays this many steps.
    Begins {
        side: u32,
        steps: u32,
    },
    Goes {
        steps_left: u32,
    },
}

impl Sim {
    /// How many steps this kind stands on a wall. 0 if it doesn't climb.
    pub(super) fn climb_steps(&self, kind: EnemyKind) -> u32 {
        let seconds = self.kind(kind).and_then(|rules| rules.climb_seconds);
        seconds.unwrap_or(0) * STEPS_PER_SECOND
    }

    /// The side of the wall that this enemy stands on.
    pub(super) fn wall_climbed(&self, enemy: &Enemy, route: &[Point]) -> Option<u32> {
        (enemy.on_wall_steps > 0)
            .then(|| self.wall_before(enemy, route))
            .flatten()
    }

    fn climb(&self, enemy: &Enemy) -> Climb {
        // Also if the wall came down under it.
        let Some(side) = self.wall_before(enemy, self.wave_route()) else {
            return Climb::Over;
        };
        match (enemy.on_wall_steps, self.climb_steps(enemy.kind)) {
            (_, 0) | (1, _) => Climb::Over,
            (0, steps) => Climb::Begins { side, steps },
            (left, _) => Climb::Goes {
                steps_left: left - 1,
            },
        }
    }

    /// How long it still stands on a wall after its next step, if nothing else holds it up. 0 if it
    /// walks on.
    pub(super) fn steps_on_wall(&self, enemy: &Enemy) -> u32 {
        match self.climb(enemy) {
            Climb::Over => 0,
            Climb::Begins { steps, .. } => steps,
            Climb::Goes { steps_left } => steps_left,
        }
    }

    /// A step of climbing for an enemy that nothing else holds up. Returns whether it stays where
    /// it is.
    pub(super) fn climbs(&mut self, id: u32) -> bool {
        match self.climb(self.enemy(id)) {
            Climb::Over => {
                self.enemy_mut(id).on_wall_steps = 0;
                false
            }
            Climb::Begins { side, steps } => {
                self.enemy_mut(id).on_wall_steps = steps;
                self.notice_enemy(id);
                let (Point { x, y }, _) = self.enemy_there(id);
                self.tell_of_wave(WaveEvent::EnemyClimbs {
                    enemy: id,
                    side,
                    x,
                    y,
                });
                true
            }
            Climb::Goes { steps_left } => {
                self.enemy_mut(id).on_wall_steps = steps_left;
                true
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Replay;
    use crate::replay::RECORDINGS;

    /// A mortar counts on it.
    #[test]
    fn it_is_known_where_a_climber_will_be() {
        const AHEAD: u32 = 2 * STEPS_PER_SECOND;
        let (_, text) = RECORDINGS[..]
            .iter()
            .find(|(name, _)| *name == "climbers.json")
            .unwrap();
        let replay: Replay = serde_json::from_str(text).unwrap();
        let mut awaited: Vec<(u32, u32, Point)> = Vec::new();
        let mut on_wall = 0;
        replay
            .watch(|sim, _| {
                let step = sim.clock.step;
                let later = sim.enemies_after(AHEAD);
                let enemies = sim.waves.iter().flat_map(|waves| &waves.enemies);
                for (enemy, later) in enemies.zip(later) {
                    if enemy.kind != EnemyKind::Climber {
                        continue;
                    }
                    let now = (step, enemy.id);
                    if let Some((_, _, place)) = awaited.iter().find(|one| (one.0, one.1) == now) {
                        assert_eq!(enemy.at(sim.wave_route()), *place, "{now:?}");
                        on_wall += u32::from(enemy.on_wall_steps > 0);
                    }
                    awaited.push((step + AHEAD, enemy.id, later.at(sim.wave_route())));
                }
            })
            .unwrap();
        assert!(on_wall > 0);
    }
}
