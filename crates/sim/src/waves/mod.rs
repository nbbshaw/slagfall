//! Waves of enemies that march on the pad.
//!
//! Which falls have a wave, how large it is and where it comes from follow from the seed, the
//! land and the rules, so that is not state to keep. All enemies of a wave walk the same way, so
//! each one only remembers how far it has come.

mod messages;
mod rules;

use serde::{Deserialize, Serialize};
use slagfall_planet::{REGION_SIZE, TilePos};

pub use messages::{EnemyKind, EnemyView, WaveEvent, WaveTiming, WaveView, WavesView};
pub use rules::{EnemyRules, WaveRules};

use crate::clock::Clock;
use crate::crews::Task;
use crate::falls::Zone;
use crate::paths::{Ways, centre, tile_of};
use crate::point::Point;
use crate::random::Random;
use crate::save::ensure;
use crate::sim::Sim;
use crate::{Corner, EventKind, Outcome, Phase, STEPS_PER_SECOND, UNITS_PER_TILE};

/// Raise this when what a save holds of this feature changes shape or meaning.
pub(crate) const VERSION: u32 = 1;

/// The shortest and the longest way that a wave takes. If the land has none that short, it may
/// be longer, but never shorter.
const NEAR: u32 = 16 * UNITS_PER_TILE as u32;
const FAR: u32 = 56 * UNITS_PER_TILE as u32;

/// More than any run can be held up. It keeps an edited save from overflowing the clock.
const MOST_HELD_STEPS: u32 = 100_000_000;

/// `None` in [`Sim`] while the feature is off.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Waves {
    /// From the start of a wave until it is beaten.
    here: Option<Wave>,
    /// By id.
    enemies: Vec<Enemy>,
    last_id: u32,
    /// How much later than the rules for phases say this phase ends, because of waves so far.
    held_steps: u32,
    /// How long this phase has waited for the wave that is here.
    waited_steps: u32,
    /// The way of the wave of each fall of this run, from the edge of the map to the pad. Empty for a
    /// fall without a wave, and for all of them if the land lets nothing walk in. Worked out from the seed and the land, so it is not part of the state.
    #[serde(skip)]
    routes: Vec<Vec<Point>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Wave {
    fall: u32,
    to_come: u32,
    next_on_step: u32,
    wrecked_by_slag: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Enemy {
    id: u32,
    /// How far it has come, in position units times [`STEPS_PER_SECOND`], so that no step has to
    /// be rounded.
    walked: u32,
    /// Never 0. A wreck is gone.
    health: u32,
}

/// Who or what hurt an enemy.
#[derive(Clone, Copy)]
enum By {
    Crew(u32),
    Slag(u32),
}

/// A wave of this run, whether or not it has started.
struct Plan<'a> {
    fall: u32,
    timing: WaveTiming,
    count: u32,
    route: &'a [Point],
}

impl Enemy {
    fn at(&self, route: &[Point]) -> Point {
        let mut left = i64::from(self.walked / STEPS_PER_SECOND);
        for line in route.windows(2) {
            let length = line[0].distance(line[1]);
            if left < length {
                return line[0].towards(line[1], left);
            }
            left -= length;
        }
        route.last().copied().expect("a wave has a way to walk")
    }
}

impl Plan<'_> {
    fn length(&self) -> i64 {
        let lines = self.route.windows(2);
        lines.map(|line| line[0].distance(line[1])).sum()
    }

    /// Whether it has started, whatever became of it since.
    fn has_started(&self, clock: &Clock) -> bool {
        self.fall < clock.fall
            || self.fall == clock.fall
                && (self.timing == WaveTiming::InCalm || clock.phase != Phase::Calm)
    }

    fn view(&self, to_come: u32, last_fall: u32) -> WaveView {
        let corner = |&Point { x, y }: &Point| Corner { x, y };
        WaveView {
            fall: self.fall,
            last_stand: self.fall == last_fall,
            timing: self.timing,
            kind: EnemyKind::Marcher,
            count: self.count,
            to_come,
            route: self.route.iter().map(corner).collect(),
        }
    }
}

/// The way of the wave of each fall, or nothing for a fall without one. Each comes from its own place on the edge of the map.
fn routes(
    seed: u64,
    falls: u32,
    has_wave: impl Fn(u32) -> bool,
    ways: &Ways,
    pad: Point,
) -> Vec<Vec<Point>> {
    let home = ways.map_to(tile_of(pad));
    let last = REGION_SIZE - 1;
    let edge = (0..REGION_SIZE * REGION_SIZE)
        .map(|index| TilePos {
            x: index % REGION_SIZE,
            y: index / REGION_SIZE,
        })
        .filter(|tile| tile.x == 0 || tile.y == 0 || tile.x == last || tile.y == last);
    let open: Vec<(TilePos, u32)> = edge
        .filter_map(|tile| Some((tile, home.distance(tile)?)))
        .collect();
    let between = |longest: u32| -> Vec<TilePos> {
        let fits = |(_, distance): &&(TilePos, u32)| (NEAR..=longest).contains(distance);
        open.iter().filter(fits).map(|&(tile, _)| tile).collect()
    };
    let mut from = between(FAR);
    if from.is_empty() {
        from = between(u32::MAX);
    }
    if from.is_empty() {
        return Vec::new();
    }
    let route = |fall| {
        let choice = Random::for_waves(seed, fall).below(from.len() as u32);
        let start = centre(from[choice as usize]);
        let mut route = vec![start];
        route.extend(ways.route(start, pad)?);
        Some(route)
    };
    let way = |fall| has_wave(fall).then(|| route(fall)).flatten();
    (1..=falls)
        .map(|fall| way(fall).unwrap_or_default())
        .collect()
}

impl Sim {
    /// The wave that comes with a fall of this run.
    fn wave_in(&self, fall: u32) -> Option<Plan<'_>> {
        if fall > self.rules.falls.count {
            return None;
        }
        let (rules, waves) = (self.rules.waves.as_ref()?, self.waves.as_ref()?);
        let (timing, count) = rules.wave(fall, self.rules.falls.count)?;
        Some(Plan {
            fall,
            timing,
            count,
            route: waves
                .routes
                .get(fall as usize - 1)
                .filter(|route| !route.is_empty())?,
        })
    }

    pub(crate) fn start_waves(&mut self) {
        self.waves = self.rules.waves.as_ref().map(|_| Waves::default());
        self.find_wave_routes();
    }

    /// Also for a run that was just loaded.
    pub(crate) fn find_wave_routes(&mut self) {
        let (Some(rules), Some(waves)) = (&self.rules.waves, &mut self.waves) else {
            return;
        };
        let falls = self.rules.falls.count;
        let has_wave = |fall| rules.wave(fall, falls).is_some();
        // Enemies go round obstacles, also while crews walk straight over them.
        let own;
        let ways = match &self.ways {
            Some(ways) => ways,
            None => {
                own = Ways::new(&self.region);
                &own
            }
        };
        waves.routes = routes(self.seed, falls, has_wave, ways, self.pad.at);
    }

    /// What there is to say and to start as a phase begins.
    pub(crate) fn waves_begin(&mut self) {
        let (phase, fall) = (self.clock.phase, self.clock.fall);
        if let Some(waves) = &mut self.waves {
            waves.waited_steps = 0;
        }
        let starts = match phase {
            Phase::Calm => WaveTiming::InCalm,
            Phase::Warning => WaveTiming::ThroughTheFall,
            Phase::Fall | Phase::Salvage => return,
        };
        if let Some(plan) = self.wave_in(fall)
            && plan.timing == starts
        {
            let (count, Point { x, y }) = (plan.count, plan.route[0]);
            let sets_off_at_step = self.sets_off_at_step(&plan);
            self.wave_leaves();
            if let Some(waves) = &mut self.waves {
                waves.here = Some(Wave {
                    fall,
                    to_come: count,
                    next_on_step: sets_off_at_step,
                    wrecked_by_slag: 0,
                });
            }
            self.tell_of_wave(WaveEvent::WaveStarted {
                fall,
                timing: starts,
                kind: EnemyKind::Marcher,
                count,
                x,
                y,
                sets_off_at_step,
            });
        }
        if phase == Phase::Calm
            && let Some(plan) = self.wave_in(fall + 1)
        {
            let Point { x, y } = plan.route[0];
            let event = WaveEvent::WaveForecast {
                fall: plan.fall,
                timing: plan.timing,
                kind: EnemyKind::Marcher,
                count: plan.count,
                x,
                y,
            };
            self.tell_of_wave(event);
        }
    }

    /// When the first enemy of a wave that starts now appears.
    fn sets_off_at_step(&self, plan: &Plan) -> u32 {
        let (Some(rules), step) = (&self.rules.waves, self.clock.step) else {
            return self.clock.step;
        };
        match plan.timing {
            WaveTiming::InCalm => step + rules.sets_off_after_seconds * STEPS_PER_SECOND,
            WaveTiming::ThroughTheFall => {
                let walk = plan.length() * i64::from(STEPS_PER_SECOND)
                    / i64::from(rules.marcher.speed_per_second);
                let fall = self.rules.phases.fall_seconds * STEPS_PER_SECOND;
                let reaches_pad =
                    self.clock.phase_ends + fall * rules.reaches_pad_at_fall_percent / 100;
                let sets_off = i64::from(reaches_pad) - walk;
                sets_off.max(i64::from(step) + 1) as u32
            }
        }
    }

    /// Ends the wave that is here, beaten or not.
    pub(crate) fn wave_leaves(&mut self) {
        let Some(waves) = &mut self.waves else {
            return;
        };
        if let Some(wave) = waves.here.take() {
            let left = wave.to_come + waves.enemies.len() as u32;
            waves.enemies.clear();
            let fall = wave.fall;
            self.tell_of_wave(WaveEvent::WaveLeft { fall, left });
        }
    }

    /// Everything a wave does in a step: enemies walk, appear and hit, and crews hit back.
    pub(crate) fn enemies_act(&mut self) {
        if self.waves.as_ref().is_none_or(|waves| waves.here.is_none()) {
            return;
        }
        self.move_enemies();
        self.send_next_enemy();
        if self.clock.step.is_multiple_of(STEPS_PER_SECOND) {
            self.enemies_hit();
            if self.clock.outcome.is_none() {
                self.crews_hit_enemies();
            }
        }
    }

    /// The way of the wave that is here.
    fn wave_route(&self) -> &[Point] {
        let here = self.waves.as_ref().and_then(|waves| waves.here.as_ref());
        let plan = here.and_then(|wave| self.wave_in(wave.fall));
        plan.map_or(&[], |plan| plan.route)
    }

    fn at_pad(&self, at: Point) -> bool {
        at.within(self.rules.pad.radius, self.pad.at)
    }

    fn move_enemies(&mut self) {
        let Some(rules) = &self.rules.waves else {
            return;
        };
        let speed = rules.marcher.speed_per_second;
        let route = self.wave_route();
        let walking = self.waves.iter().flat_map(|waves| &waves.enemies);
        let moved: Vec<(u32, Point)> = walking
            .filter(|enemy| !self.at_pad(enemy.at(route)))
            .map(|enemy| {
                let further = Enemy {
                    walked: enemy.walked + speed,
                    ..enemy.clone()
                };
                (enemy.id, further.at(route))
            })
            .collect();
        for (id, Point { x, y }) in moved {
            self.enemy_mut(id).walked += speed;
            if self.at_pad(Point { x, y }) {
                self.tell_of_wave(WaveEvent::EnemyReachedPad { enemy: id, x, y });
            }
        }
    }

    fn send_next_enemy(&mut self) {
        let step = self.clock.step;
        let (Some(rules), Some(waves)) = (&self.rules.waves, &mut self.waves) else {
            return;
        };
        let Some(wave) = &mut waves.here else {
            return;
        };
        if wave.to_come == 0 || wave.next_on_step != step {
            return;
        }
        wave.to_come -= 1;
        wave.next_on_step = step + rules.gap_seconds * STEPS_PER_SECOND;
        waves.last_id += 1;
        let id = waves.last_id;
        waves.enemies.push(Enemy {
            id,
            walked: 0,
            health: rules.marcher.health,
        });
        let Point { x, y } = self.wave_route()[0];
        self.tell_of_wave(WaveEvent::EnemyAppeared {
            enemy: id,
            kind: EnemyKind::Marcher,
            x,
            y,
        });
    }

    fn enemy_mut(&mut self, id: u32) -> &mut Enemy {
        let mut enemies = self.waves.iter_mut().flat_map(|waves| &mut waves.enemies);
        let enemy = enemies.find(|enemy| enemy.id == id);
        enemy.expect("the enemy was just there")
    }

    fn enemies_at(&self) -> Vec<(u32, Point)> {
        let route = self.wave_route();
        let enemies = self.waves.iter().flat_map(|waves| &waves.enemies);
        enemies.map(|enemy| (enemy.id, enemy.at(route))).collect()
    }

    /// Each hits one thing: the pad if it is there, or else the nearest crew outside.
    fn enemies_hit(&mut self) {
        let Some(rules) = &self.rules.waves else {
            return;
        };
        let rules = rules.marcher.clone();
        for (enemy, at) in self.enemies_at() {
            let Point { x, y } = at;
            if self.at_pad(at) {
                let damage = rules.pad_damage_per_second.min(self.pad.health);
                self.pad.health -= damage;
                let health = self.pad.health;
                self.tell_of_wave(WaveEvent::EnemyHitPad {
                    enemy,
                    x,
                    y,
                    damage,
                    health,
                });
                if health == 0 {
                    self.end(Outcome::PadLost);
                    return;
                }
                continue;
            }
            let near = self.crews.iter_mut().filter(|crew| {
                crew.health > 0 && !crew.is_sheltered() && crew.at.within(rules.reach, at)
            });
            let Some(crew) = near.min_by_key(|crew| (crew.at.distance(at), crew.id)) else {
                continue;
            };
            let (id, task) = (crew.id, crew.task);
            let damage = rules.crew_damage_per_second.min(crew.health);
            crew.health -= damage;
            if crew.health == 0 {
                crew.stop(self.clock.step);
            }
            let event = WaveEvent::EnemyHitCrew {
                enemy,
                crew: crew.id,
                x: crew.at.x,
                y: crew.at.y,
                damage,
                health: crew.health,
            };
            let down = crew.health == 0;
            self.tell_of_wave(event);
            if down {
                self.put_down(id, task);
            }
        }
    }

    /// Crews with nothing else to do fight, so that no order takes one off its work by surprise.
    fn crews_hit_enemies(&mut self) {
        let Some(rules) = &self.rules.waves else {
            return;
        };
        let (reach, damage) = (rules.marcher.reach, rules.crew_hits_for_per_second);
        if damage == 0 {
            return;
        }
        for index in 0..self.crews.len() {
            let crew = &self.crews[index];
            if crew.health == 0 || crew.task != Task::Idle {
                continue;
            }
            let id = crew.id;
            if let Some(enemy) = self.nearest_enemy(crew.at, reach) {
                self.hurt_enemy(enemy, damage, By::Crew(id));
            }
        }
    }

    /// The nearest enemy within `reach`. Of two equally near, the one that appeared first.
    fn nearest_enemy(&self, from: Point, reach: i32) -> Option<u32> {
        let enemies = self.enemies_at().into_iter();
        let near = enemies.filter(|(_, at)| from.within(reach, *at));
        near.min_by_key(|(id, at)| (from.distance(*at), *id))
            .map(|(id, _)| id)
    }

    fn hurt_enemy(&mut self, id: u32, most: u32, by: By) {
        let route = self.wave_route();
        let mut enemies = self.waves.iter().flat_map(|waves| &waves.enemies);
        let Some(enemy) = enemies.find(|enemy| enemy.id == id) else {
            return;
        };
        let Point { x, y } = enemy.at(route);
        let damage = most.min(enemy.health);
        let health = enemy.health - damage;
        self.enemy_mut(id).health = health;
        let (crew, zone) = match by {
            By::Crew(crew) => (Some(crew), None),
            By::Slag(zone) => (None, Some(zone)),
        };
        self.tell_of_wave(WaveEvent::EnemyHurt {
            enemy: id,
            crew,
            zone,
            x,
            y,
            damage,
            health,
        });
        if health > 0 {
            return;
        }
        if let Some(waves) = &mut self.waves {
            waves.enemies.retain(|enemy| enemy.id != id);
            if let Some(wave) = &mut waves.here {
                wave.wrecked_by_slag += u32::from(zone.is_some());
            }
        }
        self.tell_of_wave(WaveEvent::EnemyWrecked {
            enemy: id,
            kind: EnemyKind::Marcher,
            crew,
            zone,
            x,
            y,
        });
        self.end_wave_if_beaten();
    }

    fn end_wave_if_beaten(&mut self) {
        let Some(waves) = &mut self.waves else {
            return;
        };
        let last = |wave: &mut Wave| wave.to_come == 0 && waves.enemies.is_empty();
        let Some(wave) = waves.here.take_if(last) else {
            return;
        };
        self.tell_of_wave(WaveEvent::WaveBeaten {
            fall: wave.fall,
            count: self.wave_in(wave.fall).map_or(0, |plan| plan.count),
            wrecked_by_slag: wave.wrecked_by_slag,
        });
        if self.clock.phase == Phase::Calm {
            let rest = self.rules.waves.as_ref();
            let rest = rest.map_or(0, |rules| rules.rest_seconds * STEPS_PER_SECOND);
            self.hold_phase_until(self.clock.step + rest);
        }
    }

    /// Slag spares nobody in its blast. Shields do not cover enemies.
    pub(crate) fn hurt_enemies(&mut self, zone: &Zone) {
        let Some(rules) = &self.rules.waves else {
            return;
        };
        let damage = zone.size * rules.marcher.damage_per_size;
        let blast = zone.size as i32 * self.rules.falls.blast_radius_per_size;
        if damage == 0 {
            return;
        }
        for (id, at) in self.enemies_at() {
            if at.within(blast, zone.lands_at) {
                self.hurt_enemy(id, damage, By::Slag(zone.id));
            }
        }
    }

    /// Until when this phase goes on if a wave is not beaten earlier. Calm waits for that, and so
    /// does the end of the run, but not for ever: a player could gather in peace while one enemy
    /// is left.
    fn phase_waits_until(&self) -> Option<u32> {
        let can_be_held = match self.clock.phase {
            Phase::Calm => true,
            Phase::Salvage => self.clock.fall == self.rules.falls.count,
            Phase::Warning | Phase::Fall => false,
        };
        let here = self
            .waves
            .as_ref()
            .is_some_and(|waves| waves.here.is_some());
        let left = self.waves.as_ref().zip(self.rules.waves.as_ref());
        let left = left.map(|(waves, rules)| {
            rules.longest_wait_seconds * STEPS_PER_SECOND - waves.waited_steps
        })?;
        (can_be_held && here && self.clock.outcome.is_none())
            .then_some(self.clock.phase_ends + left)
    }

    /// Puts off the end of this phase by a step if a wave has to be beaten first.
    pub(crate) fn hold_phase(&mut self) {
        let step = self.clock.step;
        let latest = self.phase_waits_until();
        if step != self.clock.phase_ends || latest.is_none_or(|latest| latest == step) {
            return;
        }
        self.hold_phase_until(step + 1);
        if let Some(waves) = &mut self.waves {
            waves.waited_steps += 1;
        }
    }

    fn hold_phase_until(&mut self, step: u32) {
        let later = step.saturating_sub(self.clock.phase_ends);
        if let Some(waves) = &mut self.waves {
            waves.held_steps += later;
            self.clock.phase_ends += later;
        }
    }

    pub(crate) fn held_steps(&self) -> u32 {
        self.waves.as_ref().map_or(0, |waves| waves.held_steps)
    }

    fn tell_of_wave(&mut self, event: WaveEvent) {
        self.say(EventKind::Waves(event));
    }

    pub(crate) fn waves_view(&self) -> Option<WavesView> {
        let (rules, waves) = (self.rules.waves.as_ref()?, self.waves.as_ref()?);
        let (fall, last_fall) = (self.clock.fall, self.rules.falls.count);
        let coming = [fall, fall + 1]
            .into_iter()
            .filter_map(|fall| self.wave_in(fall))
            .find(|plan| !plan.has_started(&self.clock));
        let here = waves.here.as_ref();
        let route = self.wave_route();
        let enemy_view = |enemy: &Enemy| {
            let at = enemy.at(route);
            EnemyView {
                id: enemy.id,
                kind: EnemyKind::Marcher,
                x: at.x,
                y: at.y,
                at_pad: self.at_pad(at),
                health: enemy.health,
                max_health: rules.marcher.health,
            }
        };
        Some(WavesView {
            coming: coming.map(|plan| plan.view(plan.count, last_fall)),
            here: here
                .and_then(|wave| Some(self.wave_in(wave.fall)?.view(wave.to_come, last_fall))),
            phase_waits_until_step: self.phase_waits_until(),
            enemies: waves.enemies.iter().map(enemy_view).collect(),
            reach: rules.marcher.reach,
            pad_damage_per_second: rules.marcher.pad_damage_per_second,
            crew_damage_per_second: rules.marcher.crew_damage_per_second,
            damage_per_size: rules.marcher.damage_per_size,
            crew_hits_for_per_second: rules.crew_hits_for_per_second,
        })
    }

    /// Before the clock is checked, because that adds `held_steps` to its times.
    pub(crate) fn check_saved_held_steps(&self) -> Result<(), String> {
        ensure(
            self.waves.is_some() == self.rules.waves.is_some(),
            "waves are both on and off",
        )?;
        let longest = self
            .rules
            .waves
            .as_ref()
            .map_or(0, |rules| rules.longest_wait_seconds);
        let waited = self.waves.as_ref().map_or(0, |waves| waves.waited_steps);
        ensure(
            self.held_steps() <= MOST_HELD_STEPS && waited <= longest * STEPS_PER_SECOND,
            "how long waves held up the run",
        )
    }

    /// Needs the routes, so it comes after they are worked out again.
    pub(crate) fn check_saved_waves(&self) -> Result<(), String> {
        let (Some(rules), Some(waves)) = (&self.rules.waves, &self.waves) else {
            return Ok(());
        };
        let Some(wave) = &waves.here else {
            return ensure(waves.enemies.is_empty(), "enemies without a wave");
        };
        let plan = self.wave_in(wave.fall);
        let Some(plan) = plan else {
            return ensure(false, "a wave that this run does not have");
        };
        let clock = &self.clock;
        // The next wave to start sends this one away.
        let started = (1..=clock.fall).rev().filter_map(|fall| self.wave_in(fall));
        let mut started = started.filter(|plan| plan.has_started(clock));
        let is_now = started.next().is_some_and(|plan| plan.fall == wave.fall);
        let soonest = clock.step + 1;
        let phases = &self.rules.phases;
        let wait = (rules.sets_off_after_seconds.max(rules.gap_seconds))
            .max(phases.warning_seconds + phases.fall_seconds)
            * STEPS_PER_SECOND;
        let known = wave.to_come.saturating_add(waves.enemies.len() as u32);
        ensure(
            is_now
                && (1..=plan.count).contains(&known)
                && wave.wrecked_by_slag <= plan.count - known
                && (wave.to_come == 0
                    || (soonest..=clock.step + wait).contains(&wave.next_on_step)),
            "the wave that is here",
        )?;
        let furthest = (plan.length() + 1) * i64::from(STEPS_PER_SECOND)
            + i64::from(rules.marcher.speed_per_second);
        let ids = waves.enemies.iter().map(|enemy| enemy.id);
        ensure(
            ids.is_sorted_by(|first, second| first < second)
                && waves.last_id <= MOST_HELD_STEPS
                && waves.enemies.iter().all(|enemy| {
                    (1..=waves.last_id).contains(&enemy.id)
                        && (1..=rules.marcher.health).contains(&enemy.health)
                        && i64::from(enemy.walked) <= furthest
                }),
            "an enemy",
        )
    }
}
