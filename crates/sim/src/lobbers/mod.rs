//! Lobbers, a kind of enemy that stops out of a gun's reach and throws shells. The player has to
//! go out to one, or hit it from afar.
//!
//! How one walks, and what hurts it, is in `waves/` as for every enemy. Here is what sets it apart:
//! when it stands still, what it throws at, and how it leaves once it has no shells.

mod messages;
mod rules;

use serde::{Deserialize, Serialize};

pub use messages::{LobberEvent, LobberShellView, LobberView, LobbersView};
pub use rules::LobberRules;

use crate::crews::Task;
use crate::point::Point;
use crate::save::{ensure, is_on_map};
use crate::sim::Sim;
use crate::walls::SIDES;
use crate::waves::{EnemyKind, EnemyTarget};
use crate::{EventKind, Phase, Rules, STEPS_PER_SECOND};

/// Raise this when what a save holds of this feature changes shape or meaning.
pub(crate) const VERSION: u32 = 1;

/// `None` in [`Sim`] while the feature is off. Then a lobber walks to the pad like a marcher.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Lobbers {
    /// One for each enemy of this kind, by id.
    all: Vec<Lobber>,
    /// Those in the air, the next to land first.
    shells: Vec<Shell>,
    /// How many of the wave that is here walked off the map.
    got_away: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Lobber {
    enemy: u32,
    /// With none left it walks away.
    shells: u32,
    /// Whether it stands still to throw, and the player was told.
    stands: bool,
    /// It throws nothing before this step.
    throws_on_step: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Shell {
    enemy: u32,
    aimed_at: Target,
    at: Point,
    lands_on_step: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Target {
    Fighter(u32),
    Crew(u32),
    Wall(u32),
    Gun(u32),
    Pad,
}

impl Lobbers {
    pub(crate) fn new(rules: &Rules) -> Option<Self> {
        rules.lobbers.as_ref().map(|_| Self::default())
    }
}

impl Sim {
    /// `None` for any other enemy.
    fn lobber(&self, enemy: u32) -> Option<&Lobber> {
        let mut all = self.lobbers.iter().flat_map(|lobbers| &lobbers.all);
        all.find(|lobber| lobber.enemy == enemy)
    }

    fn lobber_mut(&mut self, enemy: u32) -> Option<&mut Lobber> {
        let mut all = self.lobbers.iter_mut().flat_map(|lobbers| &mut lobbers.all);
        all.find(|lobber| lobber.enemy == enemy)
    }

    /// Whether this enemy only throws, and never hits what is near.
    pub(crate) fn is_lobber(&self, enemy: u32) -> bool {
        self.lobber(enemy).is_some()
    }

    fn tell_of_lobber(&mut self, event: LobberEvent) {
        self.say(EventKind::Lobbers(event));
    }

    /// Call this as an enemy sets off.
    pub(crate) fn lobber_sets_off(&mut self, enemy: u32, kind: EnemyKind) {
        if let (Some(rules), Some(lobbers)) = (&self.rules.lobbers, &mut self.lobbers)
            && kind == EnemyKind::Lobber
        {
            lobbers.all.push(Lobber {
                enemy,
                shells: rules.shells,
                stands: false,
                throws_on_step: 0,
            });
        }
    }

    /// Call this once an enemy is gone. Its shells in the air still land.
    pub(crate) fn lobber_gone(&mut self, enemy: u32) {
        if let Some(lobbers) = &mut self.lobbers {
            lobbers.all.retain(|lobber| lobber.enemy != enemy);
        }
    }

    /// Call this once the wave is over. Says how many walked off the map before that.
    pub(crate) fn lobbers_end_wave(&mut self) -> u32 {
        self.lobbers.as_mut().map_or(0, |lobbers| {
            lobbers.all.clear();
            std::mem::take(&mut lobbers.got_away)
        })
    }

    /// Whether a working gun or the pad is near enough to throw at from here.
    fn is_in_throwing_reach(&self, at: Point) -> bool {
        let reach = self.rules.lobbers.as_ref().map(|rules| rules.stops_within);
        reach.is_some_and(|reach| {
            at.within(reach, self.pad.at)
                || (!self.ignores(EnemyKind::Lobber, EnemyTarget::Building)
                    && self.working_guns().any(|(_, gun)| gun.within(reach, at)))
        })
    }

    /// Whether this is a lobber that could throw from here, which the player always sees.
    pub(crate) fn threatens_from_afar(&self, enemy: u32, at: Point) -> bool {
        self.is_lobber(enemy) && self.is_in_throwing_reach(at)
    }

    /// Whether this is a lobber that goes no nearer, because it throws from here or walks away.
    pub(crate) fn comes_no_nearer(&self, enemy: u32, at: Point) -> bool {
        self.lobber(enemy)
            .is_some_and(|lobber| lobber.shells == 0 || self.is_in_throwing_reach(at))
    }

    /// Whether this is a lobber that has no shells left.
    pub(crate) fn walks_away(&self, enemy: u32) -> bool {
        self.lobber(enemy).is_some_and(|lobber| lobber.shells == 0)
    }

    fn lobber_ids(&self) -> Vec<u32> {
        let all = self.lobbers.iter().flat_map(|lobbers| &lobbers.all);
        all.map(|lobber| lobber.enemy).collect()
    }

    /// Those without shells walk back the way they came. Nothing holds them up, because they can't hit it.
    pub(crate) fn lobbers_walk_away(&mut self) {
        for enemy in self.lobber_ids() {
            if !self.walks_away(enemy) {
                continue;
            }
            if let Some(Point { x, y }) = self.enemy_walks_back(enemy) {
                let shown = self.sees_enemy(enemy);
                self.remove_enemy(enemy);
                if let Some(lobbers) = &mut self.lobbers {
                    lobbers.got_away += 1;
                }
                if shown {
                    self.tell_of_lobber(LobberEvent::LobberLeft { enemy, x, y });
                }
                self.end_wave_if_beaten();
            }
        }
    }

    /// Once all have moved, tells of each one that has just stopped to throw.
    pub(crate) fn lobbers_stop(&mut self) {
        let Some(rules) = &self.rules.lobbers else {
            return;
        };
        let throws_at_step = rules.first_throw_after(self.clock.step);
        for enemy in self.lobber_ids() {
            let at = self.enemy_there(enemy).0;
            let stops = self.is_in_throwing_reach(at)
                || self.held_by_fighter(EnemyKind::Lobber, at).is_some();
            let Some(lobber) = self.lobber_mut(enemy) else {
                continue;
            };
            let stands = lobber.shells > 0 && stops;
            let has_stopped = stands && !lobber.stands;
            lobber.stands = stands;
            if has_stopped {
                lobber.throws_on_step = throws_at_step;
                let Point { x, y } = at;
                self.tell_of_lobber(LobberEvent::LobberStopped {
                    enemy,
                    x,
                    y,
                    throws_at_step,
                });
            }
        }
    }

    /// While slag threatens, crews and fighters are inside and nobody could answer.
    fn lobbers_throw_now(&self) -> bool {
        matches!(self.clock.phase, Phase::Calm | Phase::Salvage)
    }

    /// Call this once a second, after the other enemies have hit.
    pub(crate) fn lobbers_throw(&mut self) {
        let Some(rules) = self
            .rules
            .lobbers
            .clone()
            .filter(|_| self.lobbers_throw_now())
        else {
            return;
        };
        let step = self.clock.step;
        // The other enemies may have just ended the run.
        if self.clock.outcome.is_some() {
            return;
        }
        for enemy in self.lobber_ids() {
            let is_ready = |lobber: &Lobber| lobber.stands && lobber.throws_on_step <= step;
            if !self.lobber(enemy).is_some_and(is_ready) {
                continue;
            }
            let from = self.enemy_there(enemy).0;
            let Some((aimed_at, at)) = self.lobber_aims_at(from, rules.stops_within) else {
                continue;
            };
            let Some(lobber) = self.lobber_mut(enemy) else {
                continue;
            };
            lobber.shells -= 1;
            lobber.throws_on_step = step + rules.throw_steps();
            lobber.stands = lobber.shells > 0;
            let shells = lobber.shells;
            let lands_on_step = step + rules.flight_steps();
            if let Some(lobbers) = &mut self.lobbers {
                lobbers.shells.push(Shell {
                    enemy,
                    aimed_at,
                    at,
                    lands_on_step,
                });
            }
            let Point { x, y } = from;
            self.tell_of_lobber(LobberEvent::LobberThrew {
                enemy,
                x,
                y,
                target_x: at.x,
                target_y: at.y,
                lands_at_step: lands_on_step,
                shells,
            });
            if shells == 0 {
                self.tell_of_lobber(LobberEvent::LobberTurned { enemy, x, y });
            }
        }
    }

    /// First a fighter that came for it, then a crew that did, then the nearest wall, then the
    /// nearest working gun, then the pad. Crews at work are left alone.
    fn lobber_aims_at(&self, from: Point, reach: i32) -> Option<(Target, Point)> {
        let hits = |target| !self.ignores(EnemyKind::Lobber, target);
        let fighter = || {
            let holding = self.held_by_fighter(EnemyKind::Lobber, from);
            let id = self.nearest_fighter_reaching(from).or(holding)?;
            Some((Target::Fighter(id), self.fighter_outside(id)?))
        };
        let crew = || {
            let fights = self.rules.waves.as_ref()?.marcher.reach;
            let near = self.crews.iter().filter(|crew| {
                crew.health > 0 && crew.task == Task::Idle && crew.at.within(fights, from)
            });
            let crew = near.min_by_key(|crew| (crew.at.distance(from), crew.id))?;
            Some((Target::Crew(crew.id), crew.at))
        };
        let nearest = |places: &mut dyn Iterator<Item = (u32, Point)>| {
            places
                .filter(|(_, at)| at.within(reach, from))
                .min_by_key(|&(id, at)| (at.squared_distance(from), id))
        };
        let wall = || {
            let (side, at) = nearest(&mut self.standing_walls())?;
            Some((Target::Wall(side), at))
        };
        let gun = || {
            let (id, at) = nearest(&mut self.working_guns())?;
            Some((Target::Gun(id), at))
        };
        let pad = self.pad.at;
        (hits(EnemyTarget::Fighter).then(fighter).flatten())
            .or_else(|| hits(EnemyTarget::Crew).then(crew).flatten())
            .or_else(|| hits(EnemyTarget::Wall).then(wall).flatten())
            .or_else(|| hits(EnemyTarget::Building).then(gun).flatten())
            .or_else(|| pad.within(reach, from).then_some((Target::Pad, pad)))
    }

    pub(crate) fn has_lobber_shells(&self) -> bool {
        (self.lobbers.as_ref()).is_some_and(|lobbers| !lobbers.shells.is_empty())
    }

    /// Call this once a second, also once the wave is gone. Stops if the pad is lost.
    pub(crate) fn lobber_shells_land(&mut self) {
        let step = self.clock.step;
        while let Some(lobbers) = &mut self.lobbers
            && self.clock.outcome.is_none()
            && (lobbers.shells.first()).is_some_and(|shell| shell.lands_on_step <= step)
        {
            let shell = lobbers.shells.remove(0);
            self.lobber_shell_lands(&shell);
        }
    }

    fn lobber_shell_lands(&mut self, shell: &Shell) {
        let Some(rules) = &self.rules.lobbers else {
            return;
        };
        let (damage, pad_damage, near) = (rules.damage, rules.pad_damage, rules.hits_within);
        let Shell { enemy, at, .. } = *shell;
        let is_there = |place: Option<Point>| place.is_some_and(|place| place.within(near, at));
        let hit = match shell.aimed_at {
            Target::Fighter(id) => is_there(self.fighter_outside(id)),
            Target::Crew(id) => {
                let crew = self.crews.iter().find(|crew| crew.id == id);
                let outside = crew.filter(|crew| crew.health > 0 && !crew.is_sheltered());
                is_there(outside.map(|crew| crew.at))
            }
            Target::Wall(side) => self.standing_walls().any(|(one, _)| one == side),
            Target::Gun(id) => is_there(self.standing_building(id)),
            Target::Pad => true,
        };
        let Point { x, y } = at;
        self.tell_of_lobber(LobberEvent::LobberShellLanded { enemy, x, y, hit });
        if !hit {
            return;
        }
        match shell.aimed_at {
            Target::Fighter(id) => self.enemy_hits_fighter(enemy, id, damage),
            Target::Crew(id) => self.enemy_hits_crew(enemy, id, damage),
            Target::Wall(side) => self.strike_wall(side, enemy, damage),
            Target::Gun(id) => self.enemy_hits_building(enemy, id, damage),
            Target::Pad => self.enemy_hits_pad(enemy, at, pad_damage),
        }
    }

    pub(crate) fn lobbers_view(&self) -> Option<LobbersView> {
        let (rules, lobbers) = (self.rules.lobbers.as_ref()?, self.lobbers.as_ref()?);
        let throws_now = self.lobbers_throw_now();
        let seen = (lobbers.all.iter()).filter(|lobber| self.sees_enemy(lobber.enemy));
        let all = seen.map(|lobber| LobberView {
            enemy: lobber.enemy,
            shells: lobber.shells,
            stands: lobber.stands,
            throws_at_step: (lobber.stands && throws_now)
                .then(|| lobber.throws_on_step.max(self.next_second())),
        });
        let shells = lobbers.shells.iter().map(|shell| LobberShellView {
            enemy: shell.enemy,
            x: shell.at.x,
            y: shell.at.y,
            lands_at_step: shell.lands_on_step,
        });
        Some(LobbersView {
            stops_within: rules.stops_within,
            throws_every_seconds: rules.throws_every_seconds,
            flight_seconds: rules.flight_seconds,
            damage: rules.damage,
            pad_damage: rules.pad_damage,
            hits_within: rules.hits_within,
            all: all.collect(),
            shells: shells.collect(),
        })
    }

    /// The next step on which enemies hit.
    fn next_second(&self) -> u32 {
        (self.clock.step + 1).next_multiple_of(STEPS_PER_SECOND)
    }

    /// Call this after the waves have been checked.
    pub(crate) fn check_saved_lobbers(&self) -> Result<(), String> {
        let (rules, lobbers) = match (&self.rules.lobbers, &self.lobbers) {
            (None, None) => return Ok(()),
            (Some(rules), Some(lobbers)) => (rules, lobbers),
            _ => return ensure(false, "lobbers are both on and off"),
        };
        ensure(
            lobbers.got_away <= self.most_gone_for_good()
                && (self.lobber_ids()).eq(&self.enemies_of_kind(EnemyKind::Lobber)),
            "which enemies are lobbers",
        )?;
        let step = self.clock.step;
        ensure(
            lobbers.all.iter().all(|lobber| {
                lobber.shells <= rules.shells
                    && (lobber.shells > 0 || !lobber.stands)
                    && lobber.throws_on_step <= rules.first_throw_after(step)
            }),
            "a lobber",
        )?;
        // A lost run ends before the shells of its last step land.
        let next = step + u32::from(self.clock.outcome.is_none());
        let can_be = |target| match target {
            // A relief crew may have left since.
            Target::Crew(id) => {
                let mut gone = self.relief_gone();
                self.crews.iter().any(|crew| crew.id == id) || gone.any(|gone| gone == id)
            }
            Target::Wall(side) => (side as usize) < SIDES,
            Target::Fighter(_) | Target::Gun(_) | Target::Pad => true,
        };
        ensure(
            (lobbers.shells).is_sorted_by_key(|shell| shell.lands_on_step)
                && lobbers.shells.iter().all(|shell| {
                    (next..=step + rules.flight_steps()).contains(&shell.lands_on_step)
                        && shell.lands_on_step.is_multiple_of(STEPS_PER_SECOND)
                        && (1..=self.enemies_sent()).contains(&shell.enemy)
                        && is_on_map(shell.at)
                        && can_be(shell.aimed_at)
                }),
            "a lobber's shell",
        )
    }
}
