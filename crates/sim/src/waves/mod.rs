//! Waves of enemies that march on the pad.
//!
//! Which falls have a wave, how large it is and where it comes from follow from the seed, the
//! land and the rules, so that is not state to keep. All enemies of a wave walk the same way, so
//! each one only remembers how far it has come.

mod climbing;
mod defending;
mod kinds;
mod messages;
mod roofs;
mod rules;

use serde::{Deserialize, Serialize};
use slagfall_planet::{REGION_SIZE, TilePos};

pub use kinds::{EnemyKindRules, EnemyKindsRules};
pub use messages::{
    EnemyCount, EnemyKind, EnemyKindView, EnemyTarget, EnemyView, WaveEvent, WaveTiming, WaveView,
    WavesView,
};
pub use roofs::RoofRules;
pub use rules::{EnemyRules, WaveRules};

use kinds::counts;

use crate::clock::Clock;
use crate::crews::{Crew, Task};
use crate::falls::Zone;
use crate::lasting::Blow;
use crate::machines::MainSite;
use crate::paths::{Ways, centre, tile_of};
use crate::point::Point;
use crate::random::Random;
use crate::save::{ensure, is_on_map};
use crate::sim::Sim;
use crate::{Corner, EventKind, Phase, STEPS_PER_SECOND, UNITS_PER_TILE};

/// Raise this when what a save holds of this feature changes shape or meaning.
pub(crate) const VERSION: u32 = 6;
pub(crate) use kinds::VERSION as KINDS_VERSION;

/// The shortest and the longest way that a wave takes. If the land has none that short, it may
/// be longer, but never shorter. No factory is nearer than the shortest either: the planet sees to that.
const NEAR: u32 = 16 * UNITS_PER_TILE as u32;
const FAR: u32 = 56 * UNITS_PER_TILE as u32;

/// `None` in [`Sim`] while the feature is off.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Waves {
    /// From the start of a wave until it is beaten.
    here: Option<Wave>,
    /// By id.
    enemies: Vec<Enemy>,
    last_id: u32,
    /// Crews that left the shelter by themselves to fight, and go back after it. By id.
    from_shelter: Vec<u32>,
    /// How much later than the rules for phases say this phase ends, because of waves so far.
    held_steps: u32,
    /// How long this phase has waited for the wave that is here.
    waited_steps: u32,
    /// The fall that was coming or under way when a crew found the factory, and when it was broken
    /// or turned.
    factory_found_in: Option<u32>,
    factory_ended_in: Option<u32>,
    /// The way from the factory to the pad. Empty if waves never come from there. Worked out
    /// again like `routes`.
    #[serde(skip)]
    factory_route: Vec<Point>,
    /// The way of the wave of each fall of this run, from the edge of the map to the pad. Empty for a
    /// fall without a wave, and for all of them if the land lets nothing walk in. Worked out from the seed and the land, so it is not part of the state.
    #[serde(skip)]
    routes: Vec<Vec<Point>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Wave {
    fall: u32,
    /// A player can call the last stand while the ordinary wave of the same fall is here.
    last_stand: bool,
    /// How many set off. The factory can end while they walk, and changes only later waves.
    count: u32,
    to_come: u32,
    /// The kinds of all of them, in the order in which they set off. Left out if they are all marchers.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    line_up: Vec<EnemyKind>,
    next_on_step: u32,
    wrecked_by_slag: u32,
    /// Crews that the player sent somewhere, or to the shelter, since an enemy of this wave was first
    /// at the pad in this calm or salvage. By id. `None` until then.
    told_to_stay: Option<Vec<u32>>,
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
    sight: Sight,
    /// While it walks back to its way after a ram shoved it off. `walked` stays as it was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    aside: Option<Aside>,
    /// For one with a roof that has been at the pad. Never true for others.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    roof_dropped: bool,
    /// Left out for a marcher.
    #[serde(default, skip_serializing_if = "EnemyKind::is_marcher")]
    kind: EnemyKind,
    /// How long it still stands on the wall that it climbs. Left out while it climbs none.
    #[serde(default, skip_serializing_if = "is_zero")]
    on_wall_steps: u32,
}

fn is_zero(number: &u32) -> bool {
    *number == 0
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Aside {
    from: Point,
    /// How far it has come back, counted like that of [`Enemy`].
    walked: u32,
}

/// Whether the player sees an enemy. Kept, so that one stays on show for the whole step in which
/// it brings down the crew that saw it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Sight {
    /// Not yet, so nothing was said of it.
    Never,
    Shown,
    /// It was shown before.
    Lost,
}

/// Who or what hurt an enemy.
#[derive(Clone, Copy)]
pub(crate) enum By {
    Crew(u32),
    Slag(u32),
    /// A gun, or a storehouse that blew up.
    Building(u32),
    Fighter(u32),
    Mine(u32),
}

/// A wave of this run, whether or not it has started.
struct Plan<'a> {
    fall: u32,
    last_stand: bool,
    timing: WaveTiming,
    /// What it is worth in marchers.
    worth: u32,
    /// The same if the factory still worked.
    full_worth: u32,
    route: &'a [Point],
}

/// What comes of a wave once no factory builds machines for it.
fn halved(count: u32) -> u32 {
    count.div_ceil(2)
}

impl Waves {
    /// The way of the wave of a fall. Falls up to the one after the coming one are announced, so
    /// what happens to the factory changes only the ways of later ones.
    fn route(&self, fall: u32) -> Option<&[Point]> {
        let unannounced = |since: Option<u32>| since.is_some_and(|since| fall > since + 1);
        let from_factory = !self.factory_route.is_empty()
            && unannounced(self.factory_found_in)
            && !unannounced(self.factory_ended_in);
        let route = if from_factory {
            &self.factory_route
        } else {
            self.routes.get(fall as usize - 1)?
        };
        (!route.is_empty()).then_some(route)
    }
}

impl Enemy {
    fn at(&self, route: &[Point]) -> Point {
        let on_way = self.on_way(route);
        self.aside.as_ref().map_or(on_way, |aside| {
            let back = i64::from(aside.walked / STEPS_PER_SECOND);
            aside.from.towards(on_way, back)
        })
    }

    /// The same enemy after a step.
    fn further(&self, speed: u32, route: &[Point]) -> Self {
        let mut further = self.clone();
        if let Some(aside) = &mut further.aside {
            aside.walked += speed;
            if further.at(route) == self.on_way(route) {
                further.aside = None;
            }
        } else {
            further.walked += speed;
        }
        further
    }

    /// The same enemy after a step back to where it came from. One that was shoved off its way first
    /// goes straight back to it.
    fn further_back(&self, speed: u32, route: &[Point]) -> Self {
        if self.aside.is_some() {
            return self.further(speed, route);
        }
        let walked = self.walked.saturating_sub(speed);
        Self {
            walked,
            ..self.clone()
        }
    }

    /// Whether one that walks away is back where its way begins, and leaves the map.
    fn is_gone(&self) -> bool {
        self.aside.is_none() && self.walked == 0
    }

    /// Where it is on its way, or comes back to it.
    fn on_way(&self, route: &[Point]) -> Point {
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

    /// The straight lines it walked in its last step, this long, round every corner on the way.
    fn last_step(&self, length: u32, route: &[Point]) -> Vec<Point> {
        if let Some(aside) = &self.aside {
            let before = Self {
                aside: Some(Aside {
                    walked: aside.walked.saturating_sub(length),
                    ..aside.clone()
                }),
                ..self.clone()
            };
            return vec![before.at(route), self.at(route)];
        }
        let before = Self {
            walked: self.walked.saturating_sub(length),
            ..self.clone()
        };
        let passed = |corner: i64| {
            let corner = corner * i64::from(STEPS_PER_SECOND);
            (i64::from(before.walked) + 1..i64::from(self.walked)).contains(&corner)
        };
        let mut places = vec![before.at(route)];
        let mut corner = 0;
        for line in route.windows(2) {
            corner += line[0].distance(line[1]);
            if passed(corner) {
                places.push(line[1]);
            }
        }
        places.push(self.at(route));
        places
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

    fn view(&self, line_up: &[EnemyKind], count: u32, to_come: u32, left: u32) -> WaveView {
        let corner = |&Point { x, y }: &Point| Corner { x, y };
        WaveView {
            fall: self.fall,
            last_stand: self.last_stand,
            timing: self.timing,
            kind: EnemyKind::Marcher,
            count,
            kinds: counts(line_up),
            to_come,
            left,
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
    /// The wave that comes with a fall of this run, as far as anyone knows yet.
    fn wave_in(&self, fall: u32) -> Option<Plan<'_>> {
        if fall > self.last_fall() {
            return None;
        }
        self.plan(fall, self.last_stand() == Some(fall))
    }

    /// Of the ordinary waves up to this fall, how many are over and how many there are. One whose
    /// time ran out is over too, or a single enemy left behind could keep the player waiting.
    pub(crate) fn waves_over_by(&self, last: u32) -> (u32, u32) {
        let waves = (1..=last).filter_map(|fall| self.plan(fall, false));
        let here = |fall| {
            let here = self.waves.as_ref().and_then(|waves| waves.here.as_ref());
            here.is_some_and(|wave| wave.fall == fall)
        };
        let is_over = |plan: &Plan| {
            let (fall, now) = (plan.fall, self.clock.fall);
            fall < now || plan.has_started(&self.clock) && !here(fall)
        };
        waves.fold((0, 0), |(over, all), plan| {
            (over + u32::from(is_over(&plan)), all + 1)
        })
    }

    /// The wave of a fall, if that is the last stand or if it is not.
    fn plan(&self, fall: u32, last_stand: bool) -> Option<Plan<'_>> {
        let (rules, waves) = (self.rules.waves.as_ref()?, self.waves.as_ref()?);
        let (timing, full_worth) = if last_stand {
            (WaveTiming::ThroughTheFall, rules.last_stand(fall))
        } else {
            rules.wave(fall)?
        };
        Some(Plan {
            fall,
            last_stand,
            timing,
            worth: match waves.factory_ended_in {
                Some(_) => halved(full_worth),
                None => full_worth,
            },
            full_worth,
            route: waves.route(fall)?,
        })
    }

    pub(crate) fn start_waves(&mut self) {
        self.waves = self.rules.waves.as_ref().map(|_| Waves::default());
        self.find_wave_routes();
        self.watch_factory();
    }

    /// Remembers when the factory was found and when it ended. Waves that were announced by then
    /// keep their way, but without a factory fewer come.
    pub(crate) fn watch_factory(&mut self) {
        let fall = self.clock.fall;
        let main_site = self.main_site();
        let (Some(MainSite { found, works, .. }), Some(waves)) = (main_site, &mut self.waves)
        else {
            return;
        };
        if found && waves.factory_found_in.is_none() {
            waves.factory_found_in = Some(fall);
        }
        if works || waves.factory_ended_in.is_some() {
            return;
        }
        waves.factory_ended_in = Some(fall);
        if self.clock.outcome.is_some() {
            return;
        }
        for fall in [fall, fall + 1] {
            let plan = self.wave_in(fall);
            if plan.is_some_and(|plan| !plan.has_started(&self.clock)) {
                self.forecast_wave(fall);
            }
        }
        let fewer_come = (fall..=self.last_fall()).any(|fall| {
            let plan = self.wave_in(fall);
            plan.is_some_and(|plan| !plan.has_started(&self.clock) && plan.worth < plan.full_worth)
        });
        if !found && fewer_come {
            self.tell_of_wave(WaveEvent::WavesWeakened);
        }
    }

    /// Also for a run that was just loaded.
    pub(crate) fn find_wave_routes(&mut self) {
        let factory = self.main_site().map(|site| site.at);
        let (Some(rules), Some(waves)) = (&self.rules.waves, &mut self.waves) else {
            return;
        };
        let falls = self.rules.last_fall();
        // With region stages, the player can make any fall the last stand.
        let any = self.stages.is_some();
        let has_wave = |fall| any || fall == falls || rules.wave(fall).is_some();
        // Enemies go round obstacles, also while crews walk straight over them.
        let own;
        let ways = match &self.ways {
            Some(ways) => ways,
            None => {
                own = Ways::new(&self.region);
                &own
            }
        };
        let pad = self.pad.at;
        waves.routes = routes(self.seed, falls, has_wave, ways, pad);
        let route = |at: Point| Some([vec![at], ways.route(at, pad)?].concat());
        waves.factory_route = factory.and_then(route).unwrap_or_default();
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
            let Point { x, y } = plan.route[0];
            let last_stand = plan.last_stand;
            let (line_up, count) = self.enemies_of(&plan);
            let leader = line_up.first().copied().unwrap_or_default();
            let sets_off_at_step = self.sets_off_at_step(&plan, leader);
            let kinds = counts(&line_up);
            self.end_defence();
            self.wave_leaves();
            if let Some(waves) = &mut self.waves {
                waves.here = Some(Wave {
                    fall,
                    last_stand,
                    count,
                    to_come: count,
                    line_up,
                    next_on_step: sets_off_at_step,
                    wrecked_by_slag: 0,
                    told_to_stay: None,
                });
            }
            self.mortars_meet_wave();
            self.tell_of_wave(WaveEvent::WaveStarted {
                fall,
                timing: starts,
                kind: EnemyKind::Marcher,
                count,
                kinds,
                x,
                y,
                sets_off_at_step,
            });
        }
        if phase == Phase::Calm {
            self.forecast_wave(fall + 1);
        }
    }

    /// Once another fall than `before` brings the last stand. What was said of the wave of a
    /// fall that is close may no longer hold. Of one further off, nothing was said yet.
    pub(crate) fn tell_new_last_stand(&mut self, before: Option<u32>) {
        let (now, fall) = (self.last_stand(), self.clock.fall);
        if let Some(last) = now
            && now != before
            && last <= fall + 1
        {
            self.forecast_wave(last);
        }
    }

    fn forecast_wave(&mut self, fall: u32) {
        if let Some(plan) = self.wave_in(fall) {
            let Point { x, y } = plan.route[0];
            let (line_up, count) = self.enemies_of(&plan);
            let event = WaveEvent::WaveForecast {
                fall,
                last_stand: plan.last_stand,
                timing: plan.timing,
                kind: EnemyKind::Marcher,
                count,
                kinds: counts(&line_up),
                x,
                y,
            };
            self.tell_of_wave(event);
        }
    }

    /// The kinds of all enemies of a wave, or nothing if they are all marchers, and how many they
    /// are.
    fn enemies_of(&self, plan: &Plan) -> (Vec<EnemyKind>, u32) {
        self.enemies_worth(plan, plan.worth)
    }

    fn enemies_worth(&self, plan: &Plan, worth: u32) -> (Vec<EnemyKind>, u32) {
        let rules = self.rules.waves.as_ref().zip(self.rules.enemies.as_ref());
        let line_up = rules.map_or_else(Vec::new, |(waves, kinds)| {
            kinds.line_up(waves, self.seed, plan.fall, plan.last_stand, worth)
        });
        let count = match line_up.len() as u32 {
            0 => worth,
            count => count,
        };
        (line_up, count)
    }

    /// `None` for a marcher.
    fn kind(&self, kind: EnemyKind) -> Option<&EnemyKindRules> {
        self.rules.enemies.as_ref()?.of(kind)
    }

    /// The numbers of this kind, if there are waves.
    fn numbers(&self, kind: EnemyKind) -> Option<&EnemyRules> {
        let marcher = self.rules.waves.as_ref().map(|rules| &rules.marcher);
        self.kind(kind).map(|rules| &rules.numbers).or(marcher)
    }

    pub(crate) fn speed(&self, kind: EnemyKind) -> u32 {
        let numbers = self.numbers(kind);
        numbers.map_or(0, |numbers| numbers.speed_per_second)
    }

    pub(crate) fn ignores(&self, kind: EnemyKind, target: EnemyTarget) -> bool {
        let rules = self.kind(kind);
        rules.is_some_and(|rules| rules.ignores.contains(&target))
    }

    /// When the first enemy of a wave that starts now appears, which is of this kind.
    fn sets_off_at_step(&self, plan: &Plan, leader: EnemyKind) -> u32 {
        let (rules, step) = (self.rules.waves.as_ref(), self.clock.step);
        let Some((rules, numbers)) = rules.zip(self.numbers(leader)) else {
            return step;
        };
        match plan.timing {
            WaveTiming::InCalm => step + rules.sets_off_after_seconds * STEPS_PER_SECOND,
            WaveTiming::ThroughTheFall => {
                let walk = plan.length() * i64::from(STEPS_PER_SECOND)
                    / i64::from(numbers.speed_per_second);
                let fall = self.rules.phases.fall_seconds * STEPS_PER_SECOND;
                let reaches_pad =
                    self.clock.phase_ends + fall * rules.reaches_pad_at_fall_percent / 100;
                let sets_off = i64::from(reaches_pad) - walk;
                let sets_off = sets_off.max(i64::from(step) + 1) as u32;
                // None sets off while a flare keeps them from walking.
                if self.flare_stops_machines(plan.fall) && sets_off > self.clock.phase_ends {
                    self.clock.phase_ends + fall
                } else {
                    sets_off
                }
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
            let left = left + self.lobbers_end_wave();
            self.unload_guns();
            let fall = wave.fall;
            self.tell_of_wave(WaveEvent::WaveLeft { fall, left });
            if let Some(enemy) = self.marked_enemy() {
                self.end_mark(enemy);
            }
        }
    }

    /// Everything a wave does in a step: enemies walk, appear and hit, and crews hit back.
    pub(crate) fn enemies_act(&mut self) {
        if self.waves.as_ref().is_none_or(|waves| waves.here.is_none()) {
            self.end_defence();
            if self.has_lobber_shells() && self.clock.step.is_multiple_of(STEPS_PER_SECOND) {
                self.do_harm(Self::lobber_shells_land);
            }
            return;
        }
        self.move_enemies();
        self.lobbers_walk_away();
        self.forget_shoves();
        self.send_next_enemy();
        // After all have moved, and before anything does harm.
        self.lose_sight_of_enemies();
        self.notice_enemies();
        self.enemies_set_off_mines();
        self.lobbers_stop();
        self.idle_crews_defend();
        if self.clock.step.is_multiple_of(STEPS_PER_SECOND) {
            self.do_harm(|sim| {
                sim.enemies_hit();
                sim.lobbers_throw();
                sim.lobber_shells_land();
            });
            if self.clock.outcome.is_none() {
                self.crews_hit_enemies();
                self.fighters_fire();
                self.rams_shove();
                self.guns_fire();
            }
        }
    }

    /// Everything by which enemies can bring down a crew goes through here.
    fn do_harm(&mut self, harm: impl FnOnce(&mut Self)) {
        let stood = |sim: &Self| sim.crews.iter().map(|crew| crew.health > 0).collect();
        let before: Vec<bool> = stood(self);
        harm(self);
        if self.clock.phase == Phase::Calm && before != stood(self) {
            self.care_for_downed(&before);
        }
    }

    /// Calm began without these crews being down, so what it does for those that are comes now.
    /// After every enemy has hit, or a crew that comes back could be hit again at once.
    pub(crate) fn care_for_downed(&mut self, stood: &[bool]) {
        self.rescue_if_stuck();
        for (index, _) in stood.iter().enumerate().filter(|(_, stood)| **stood) {
            self.ask_for_treatment(index);
        }
    }

    /// The way of the wave that is here.
    fn wave_route(&self) -> &[Point] {
        let here = self.waves.as_ref().and_then(|waves| waves.here.as_ref());
        let plan = here.and_then(|wave| self.plan(wave.fall, wave.last_stand));
        plan.map_or(&[], |plan| plan.route)
    }

    pub(crate) fn has_wave_here(&self) -> bool {
        self.waves
            .as_ref()
            .is_some_and(|waves| waves.here.is_some())
    }

    /// Whether the first enemy of the wave that is here has set off, or does so in this step.
    pub(crate) fn wave_is_on_its_way(&self) -> bool {
        let here = self.waves.as_ref().and_then(|waves| waves.here.as_ref());
        here.is_some_and(|wave| {
            let sets_off = wave.next_on_step == self.clock.step && !self.are_stopped();
            wave.to_come < wave.count || sets_off
        })
    }

    /// The next wave that has been announced and has not started.
    fn coming_wave(&self) -> Option<Plan<'_>> {
        let fall = self.clock.fall;
        let falls = [fall, fall + 1].into_iter();
        let mut plans = falls.filter_map(|fall| self.wave_in(fall));
        plans.find(|plan| !plan.has_started(&self.clock))
    }

    /// Whether a wave that the player knows of is still to set off.
    pub(crate) fn wave_will_set_off(&self) -> bool {
        self.coming_wave().is_some() || self.has_wave_here() && !self.wave_is_on_its_way()
    }

    /// The nearest place to this one on the way of a wave that is here or has been announced.
    /// `None` without such a wave.
    pub(crate) fn nearest_on_announced_way(&self, at: Point) -> Option<Point> {
        let coming = self.coming_wave().map_or(&[][..], |plan| plan.route);
        let lines = [self.wave_route(), coming].into_iter();
        let lines = lines.flat_map(|route| route.windows(2));
        let places = lines.map(|line| at.nearest_on_line(line[0], line[1]));
        places.min_by_key(|place| at.squared_distance(*place))
    }

    /// How far this place is from the way of the wave that is here, squared.
    pub(crate) fn distance_to_wave_route(&self, at: Point) -> i64 {
        let lines = self.wave_route().windows(2);
        let distances = lines.map(|line| at.squared_distance_to_line(line[0], line[1]));
        distances.min().unwrap_or(i64::MAX)
    }

    /// The side of the wall that this enemy stands before, if one holds it up.
    fn held_by_wall(&self, enemy: &Enemy, route: &[Point]) -> Option<u32> {
        if self.ignores(enemy.kind, EnemyTarget::Wall) {
            return None;
        }
        self.wall_before(enemy, route)
    }

    /// The side of the wall that is in the way of its next step, also if walls don't hold it up.
    fn wall_before(&self, enemy: &Enemy, route: &[Point]) -> Option<u32> {
        let speed = self.numbers(enemy.kind)?.speed_per_second;
        let next = enemy.further(speed, route);
        self.wall_ahead(enemy.at(route), next.at(route))
    }

    /// The fighter that an enemy at this place stops for, to hit it.
    pub(crate) fn held_by_fighter(&self, kind: EnemyKind, at: Point) -> Option<u32> {
        if self.ignores(kind, EnemyTarget::Fighter) {
            return None;
        }
        let over_walls = self.ignores(kind, EnemyTarget::Wall);
        self.fighter_holding(at, self.numbers(kind)?.reach, over_walls)
    }

    /// What a crew takes off an enemy in a second. Less once there are fighters.
    fn crew_hits_for(&self, rules: &WaveRules) -> u32 {
        let fighters = self.rules.fighters.as_ref();
        fighters.map_or(rules.crew_hits_for_per_second, |fighters| {
            fighters.crew_hits_for_per_second
        })
    }

    /// Every enemy of this run that has set off so far.
    pub(crate) fn enemies_sent(&self) -> u32 {
        self.waves.as_ref().map_or(0, |waves| waves.last_id)
    }

    /// Every kind of enemy there is so far is a machine. In the step that ends the fall they go on.
    fn are_stopped(&self) -> bool {
        self.clock.phase == Phase::Fall
            && self.clock.step < self.clock.phase_ends
            && self.flare_stops_machines(self.clock.fall)
    }

    pub(crate) fn at_pad(&self, at: Point) -> bool {
        at.within(self.rules.pad.radius, self.pad.at)
    }

    fn move_enemies(&mut self) {
        if self.are_stopped() {
            return;
        }
        let route = self.wave_route();
        let walking = self.waves.iter().flat_map(|waves| &waves.enemies);
        let paces = self.paces(walking.clone());
        let moved: Vec<(Enemy, Point)> = walking
            .filter(|enemy| !self.stands(enemy, route))
            .map(|enemy| {
                let further = enemy.further(self.pace_of(enemy, &paces), route);
                let at = further.at(route);
                (further, at)
            })
            .collect();
        for (mut further, Point { x, y }) in moved {
            let id = further.id;
            if self.climbs(id) {
                continue;
            }
            further.on_wall_steps = 0;
            *self.enemy_mut(id) = further;
            self.notice_enemy(id);
            if self.at_pad(Point { x, y }) {
                self.tell_of_wave(WaveEvent::EnemyReachedPad { enemy: id, x, y });
                self.reached_pad(id);
            }
        }
    }

    fn send_next_enemy(&mut self) {
        let (step, are_stopped) = (self.clock.step, self.are_stopped());
        let (Some(rules), Some(waves)) = (&self.rules.waves, &mut self.waves) else {
            return;
        };
        let Some(wave) = &mut waves.here else {
            return;
        };
        // Once the first has set off, a stop puts off the next by as long as it lasts, so that
        // they keep their distance. The step that was told for the first stays true.
        let is_due = wave.next_on_step == step;
        if are_stopped && wave.to_come > 0 && (is_due || wave.to_come < wave.count) {
            wave.next_on_step += 1;
            return;
        }
        if wave.to_come == 0 || !is_due {
            return;
        }
        let place = (wave.count - wave.to_come) as usize;
        let kind = wave.line_up.get(place).copied().unwrap_or_default();
        wave.to_come -= 1;
        let next = wave.line_up.get(place + 1).copied().unwrap_or_default();
        let gap = kinds::gap_seconds(rules, self.rules.enemies.as_ref(), next);
        wave.next_on_step = step + gap * STEPS_PER_SECOND;
        waves.last_id += 1;
        let id = waves.last_id;
        let numbers = self.rules.enemies.as_ref().and_then(|all| all.of(kind));
        let numbers = numbers.map_or(&rules.marcher, |other| &other.numbers);
        waves.enemies.push(Enemy {
            id,
            walked: 0,
            health: numbers.health,
            sight: Sight::Never,
            aside: None,
            roof_dropped: false,
            kind,
            on_wall_steps: 0,
        });
        self.lobber_sets_off(id, kind);
        let at = self.wave_route()[0];
        let Point { x, y } = at;
        self.notice_enemy(id);
        if self.at_pad(at) {
            self.tell_of_wave(WaveEvent::EnemyReachedPad { enemy: id, x, y });
            self.reached_pad(id);
        }
    }

    pub(crate) fn enemy_there(&self, id: u32) -> (Point, u32) {
        let enemy = self.enemy(id);
        (enemy.at(self.wave_route()), enemy.health)
    }

    /// Whether this enemy is off its way, because a ram shoved it. `None` if it is gone.
    pub(crate) fn is_aside(&self, id: u32) -> Option<bool> {
        let mut enemies = self.waves.iter().flat_map(|waves| &waves.enemies);
        let enemy = enemies.find(|enemy| enemy.id == id);
        enemy.map(|enemy| enemy.aside.is_some())
    }

    /// How far an enemy has come on its way, in position units.
    pub(crate) fn walked_by(&self, id: u32) -> u32 {
        self.enemy(id).walked / STEPS_PER_SECOND
    }

    /// The place on its way that an enemy came past this long before. `None` if that is before
    /// its start.
    pub(crate) fn on_way(&self, id: u32, back: u32) -> Option<Point> {
        let enemy = self.enemy(id);
        let walked = enemy.walked.checked_sub(back * STEPS_PER_SECOND)?;
        let there = Enemy {
            walked,
            ..enemy.clone()
        };
        Some(there.on_way(self.wave_route()))
    }

    /// For one that is shoved. It has to walk this much of its way again, and falls off a wall that
    /// it stood on, so it climbs that from the start.
    pub(crate) fn put_enemy(&mut self, id: u32, to: Point, back: u32) {
        let was_at_pad = self.at_pad(self.enemy_there(id).0);
        let on_way = self.on_way(id, back);
        let enemy = self.enemy_mut(id);
        enemy.walked = enemy.walked.saturating_sub(back * STEPS_PER_SECOND);
        enemy.on_wall_steps = 0;
        enemy.aside = (on_way != Some(to)).then_some(Aside {
            from: to,
            walked: 0,
        });
        if self.at_pad(to) && !was_at_pad {
            let Point { x, y } = to;
            self.tell_of_wave(WaveEvent::EnemyReachedPad { enemy: id, x, y });
            self.reached_pad(id);
        }
    }

    fn enemy(&self, id: u32) -> &Enemy {
        let mut enemies = self.waves.iter().flat_map(|waves| &waves.enemies);
        let enemy = enemies.find(|enemy| enemy.id == id);
        enemy.expect("the enemy was just there")
    }

    /// Whether something lets the player see this enemy now. One that can do harm is never hidden,
    /// and neither is one that a gun can shoot.
    /// The player also sees the roof over an enemy in view, or nothing would say why guns leave
    /// that one alone.
    fn can_see_enemy(&self, enemy: &Enemy) -> bool {
        self.can_see_it_alone(enemy) || {
            let under = self.under_its_roof(enemy).into_iter();
            under.flatten().any(|other| self.can_see_it_alone(other))
        }
    }

    fn can_see_it_alone(&self, enemy: &Enemy) -> bool {
        let route = self.wave_route();
        let at = enemy.at(route);
        // Crews fight as far as a marcher reaches.
        let reaches = [enemy.kind, EnemyKind::Marcher].map(|kind| self.numbers(kind));
        let reach = reaches.iter().flatten().map(|one| one.reach).max();
        let reach = reach.unwrap_or(0);
        let near = |crew: &Crew| crew.health > 0 && crew.at.within(reach, at);
        self.at_pad(at)
            || self.is_watched(at)
            || self.crews.iter().any(near)
            || self.building_within(reach, at).is_some()
            || self.is_in_reach_of_a_gun(at)
            || self.threatens_from_afar(enemy.id, at)
            || self.is_in_reach_of_a_fighter(at)
            || self.held_by_fighter(enemy.kind, at).is_some()
            || self.held_by_wall(enemy, route).is_some()
            || enemy.on_wall_steps > 0
    }

    /// Shows an enemy that has come into view, and tells of it the first time.
    fn notice_enemy(&mut self, id: u32) {
        let enemy = self.enemy(id);
        if enemy.sight == Sight::Shown || !self.can_see_enemy(enemy) {
            return;
        }
        self.show_enemy(id);
    }

    fn show_enemy(&mut self, id: u32) {
        let enemy = self.enemy(id);
        let before = enemy.sight;
        let (Point { x, y }, kind) = (enemy.at(self.wave_route()), enemy.kind);
        self.enemy_mut(id).sight = Sight::Shown;
        if before == Sight::Never {
            self.tell_of_wave(WaveEvent::EnemyAppeared {
                enemy: id,
                kind,
                x,
                y,
            });
        }
    }

    /// Up to `most` of the enemies this near, the nearest first, and of those at the same distance
    /// the one that came first. The player sees them in this step even if nothing else shows them.
    pub(crate) fn show_nearest_enemies(&mut self, most: u32, reach: i32, at: Point) -> Vec<u32> {
        let mut near = self.enemies_at();
        near.retain(|(_, enemy)| enemy.within(reach, at));
        near.sort_by_key(|(id, enemy)| (enemy.squared_distance(at), *id));
        let near: Vec<u32> = near
            .into_iter()
            .map(|(id, _)| id)
            .take(most as usize)
            .collect();
        for &id in &near {
            self.show_enemy(id);
        }
        near
    }

    /// Asks only about those on show, so that the answer gives no hidden one away.
    pub(crate) fn sees_enemy_within(&self, reach: i32, at: Point) -> bool {
        let shown = self.enemies_with(|enemy| enemy.sight == Sight::Shown);
        let mut near = shown.into_iter().map(|id| self.enemy_there(id).0);
        near.any(|enemy| enemy.within(reach, at))
    }

    /// Also at the end of every step and order, because both can bring something to see from.
    pub(crate) fn notice_enemies(&mut self) {
        for id in self.enemies_with(|enemy| enemy.sight != Sight::Shown) {
            self.notice_enemy(id);
        }
    }

    fn lose_sight_of_enemies(&mut self) {
        let gone = |enemy: &Enemy| enemy.sight == Sight::Shown && !self.can_see_enemy(enemy);
        for id in self.enemies_with(gone) {
            self.enemy_mut(id).sight = Sight::Lost;
            self.end_mark(id);
        }
    }

    fn enemies_with(&self, is_one: impl Fn(&Enemy) -> bool) -> Vec<u32> {
        let enemies = self.waves.iter().flat_map(|waves| &waves.enemies);
        let found = enemies.filter(|enemy| is_one(enemy));
        found.map(|enemy| enemy.id).collect()
    }

    fn enemy_mut(&mut self, id: u32) -> &mut Enemy {
        let mut enemies = self.waves.iter_mut().flat_map(|waves| &mut waves.enemies);
        let enemy = enemies.find(|enemy| enemy.id == id);
        enemy.expect("the enemy was just there")
    }

    pub(crate) fn enemies_at(&self) -> Vec<(u32, Point)> {
        let route = self.wave_route();
        let enemies = self.waves.iter().flat_map(|waves| &waves.enemies);
        enemies.map(|enemy| (enemy.id, enemy.at(route))).collect()
    }

    /// Where each enemy that the player sees will be after so many steps, if nothing changes. Leaves
    /// out a lobber that will have left the map by then.
    pub(crate) fn seen_enemies_after(&self, steps: u32) -> Vec<Point> {
        let enemies = self.enemies_after(steps).into_iter();
        let seen = enemies.filter(|enemy| enemy.sight == Sight::Shown);
        seen.map(|enemy| enemy.at(self.wave_route())).collect()
    }

    /// All of them walk on together, because a roof sets the pace of others.
    fn enemies_after(&self, steps: u32) -> Vec<Enemy> {
        let route = self.wave_route();
        let enemies = self.waves.iter().flat_map(|waves| &waves.enemies);
        let mut enemies: Vec<Enemy> = enemies.cloned().collect();
        if self.are_stopped() {
            return enemies;
        }
        for _ in 0..steps {
            let paces = self.paces(&enemies);
            enemies.retain_mut(|enemy| {
                if self.walks_away(enemy.id) {
                    // At its own speed, as in `enemy_walks_back`.
                    *enemy = enemy.further_back(self.speed(enemy.kind), route);
                    return !enemy.is_gone();
                }
                if self.stands(enemy, route) {
                    return true;
                }
                let speed = self.pace_of(enemy, &paces);
                enemy.on_wall_steps = self.steps_on_wall(enemy);
                if enemy.on_wall_steps == 0 {
                    *enemy = enemy.further(speed, route);
                }
                true
            });
        }
        enemies
    }

    /// Whether it goes no further for now: it is at the pad, or a wall or a fighter holds it up,
    /// or it is a lobber that throws from here or walks away.
    fn stands(&self, enemy: &Enemy, route: &[Point]) -> bool {
        let at = enemy.at(route);
        self.at_pad(at)
            || self.comes_no_nearer(enemy.id, at)
            || self.held_by_wall(enemy, route).is_some()
            || self.held_by_fighter(enemy.kind, at).is_some()
    }

    pub(crate) fn enemies_within(&self, reach: i32, at: Point) -> Vec<u32> {
        let enemies = self.enemies_at().into_iter();
        let near = enemies.filter(|(_, enemy)| at.within(reach, *enemy));
        near.map(|(id, _)| id).collect()
    }

    /// Each hits one thing: the wall that holds it up, or else the nearest fighter, or else the pad
    /// if it is there, or else the nearest crew outside, or else the nearest building. None at the
    /// pad has a wall ahead.
    fn enemies_hit(&mut self) {
        let are_stopped = self.are_stopped();
        for (enemy, at) in self.enemies_at() {
            if self.is_lobber(enemy) {
                continue;
            }
            let kind = self.enemy(enemy).kind;
            let Some(rules) = self.numbers(kind).cloned() else {
                return;
            };
            let at_pad = self.at_pad(at);
            if are_stopped && !at_pad {
                continue;
            }
            // Asked again for each, because the one before may have brought the wall down, or the
            // fighter.
            let wall = self.held_by_wall(self.enemy(enemy), self.wave_route());
            if let Some(side) = wall.filter(|_| !at_pad) {
                self.strike_wall(side, enemy, rules.wall_damage_per_second);
                continue;
            }
            if let Some(fighter) = self.held_by_fighter(kind, at) {
                self.enemy_hits_fighter(enemy, fighter, rules.crew_damage_per_second);
                continue;
            }
            if at_pad {
                self.enemy_hits_pad(enemy, at, rules.pad_damage_per_second);
                if self.clock.outcome.is_some() {
                    return;
                }
                continue;
            }
            let hits_crews = !self.ignores(kind, EnemyTarget::Crew);
            let near = self.crews.iter().filter(|crew| {
                hits_crews
                    && crew.health > 0
                    && !crew.is_sheltered()
                    && crew.at.within(rules.reach, at)
            });
            let Some(crew) = near.min_by_key(|crew| (crew.at.distance(at), crew.id)) else {
                if !self.ignores(kind, EnemyTarget::Building) {
                    self.hit_nearest_building(enemy, at, &rules);
                }
                continue;
            };
            self.enemy_hits_crew(enemy, crew.id, rules.crew_damage_per_second);
        }
    }

    /// `from` is the enemy, or where its shell lands. The run can end here.
    pub(crate) fn enemy_hits_pad(&mut self, enemy: u32, from: Point, most: u32) {
        let damage = if self.is_pad_spared() {
            0
        } else {
            most.min(self.pad.health)
        };
        self.pad.health -= damage;
        let (health, Point { x, y }) = (self.pad.health, from);
        self.tell_of_wave(WaveEvent::EnemyHitPad {
            enemy,
            x,
            y,
            damage,
            health,
        });
        self.pad_was_hit(damage, Blow::Machine);
    }

    pub(crate) fn enemy_hits_crew(&mut self, enemy: u32, id: u32, most: u32) {
        let Some(index) = self.crews.iter().position(|crew| crew.id == id) else {
            return;
        };
        let crew = &mut self.crews[index];
        let task = crew.task;
        let damage = most.min(crew.health);
        crew.health -= damage;
        if crew.health == 0 {
            crew.stop(self.clock.step);
        }
        let event = WaveEvent::EnemyHitCrew {
            enemy,
            crew: id,
            x: crew.at.x,
            y: crew.at.y,
            damage,
            health: crew.health,
        };
        let down = crew.health == 0;
        self.tell_of_wave(event);
        if down {
            self.drop_load(index);
            self.put_down(id, task);
            self.get_out(id);
        }
    }

    fn hit_nearest_building(&mut self, enemy: u32, at: Point, rules: &EnemyRules) {
        let (reach, most) = (rules.reach, rules.building_damage_per_second);
        let Some(building) = self.building_within(reach, at).filter(|_| most > 0) else {
            return;
        };
        self.enemy_hits_building(enemy, building, most);
    }

    /// Only for a building that stands.
    pub(crate) fn enemy_hits_building(&mut self, enemy: u32, building: u32, most: u32) {
        let (damage, health) = self.hit_building(building, most);
        let Point { x, y } = self.building_middle(building).expect("it was just hit");
        self.tell_of_wave(WaveEvent::EnemyHitBuilding {
            enemy,
            building,
            x,
            y,
            damage,
            health,
        });
    }

    /// Crews with nothing else to do fight, so that no order takes one off its work by surprise.
    fn crews_hit_enemies(&mut self) {
        let Some(rules) = &self.rules.waves else {
            return;
        };
        let (reach, damage) = (rules.marcher.reach, self.crew_hits_for(rules));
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
    pub(crate) fn nearest_enemy(&self, from: Point, reach: i32) -> Option<u32> {
        let enemies = self.enemies_at().into_iter();
        let near = enemies.filter(|(_, at)| from.within(reach, *at));
        near.min_by_key(|(id, at)| (from.distance(*at), *id))
            .map(|(id, _)| id)
    }

    /// The enemy that came nearest to this place on its last step, if that was this near. Where it
    /// stopped is not enough to ask, because a fast one could step over the place.
    pub(crate) fn nearest_to_come_by(&self, at: Point, reach: i32) -> Option<u32> {
        let route = self.wave_route();
        let enemies = self.waves.iter().flat_map(|waves| &waves.enemies);
        let passed = enemies.filter_map(|enemy| {
            let step = self.numbers(enemy.kind)?.speed_per_second;
            let lines = enemy.last_step(step, route);
            let lines = lines.windows(2);
            let places = lines.map(|line| at.nearest_on_line(line[0], line[1]));
            let nearest = places.map(|place| at.squared_distance(place)).min()?;
            (nearest <= i64::from(reach).pow(2)).then_some((nearest, enemy.id))
        });
        passed.min().map(|(_, id)| id)
    }

    pub(crate) fn hurt_enemy(&mut self, id: u32, most: u32, by: By) {
        let route = self.wave_route();
        let mut enemies = self.waves.iter().flat_map(|waves| &waves.enemies);
        let Some(enemy) = enemies.find(|enemy| enemy.id == id) else {
            return;
        };
        let (Point { x, y }, kind) = (enemy.at(route), enemy.kind);
        let shown = enemy.sight == Sight::Shown;
        let damage = most.min(enemy.health);
        let health = enemy.health - damage;
        self.enemy_mut(id).health = health;
        let (mut crew, mut zone, mut building) = (None, None, None);
        let (mut fighter, mut mine) = (None, None);
        match by {
            By::Crew(id) => crew = Some(id),
            By::Slag(id) => zone = Some(id),
            By::Building(id) => building = Some(id),
            By::Fighter(id) => fighter = Some(id),
            By::Mine(id) => mine = Some(id),
        }
        if shown {
            self.tell_of_wave(WaveEvent::EnemyHurt {
                enemy: id,
                crew,
                zone,
                building,
                fighter,
                mine,
                x,
                y,
                damage,
                health,
            });
        }
        if health > 0 {
            return;
        }
        self.remove_enemy(id);
        if let Some(wave) = self.waves.as_mut().and_then(|waves| waves.here.as_mut()) {
            wave.wrecked_by_slag += u32::from(zone.is_some());
        }
        if shown {
            self.tell_of_wave(WaveEvent::EnemyWrecked {
                enemy: id,
                kind,
                crew,
                zone,
                building,
                fighter,
                mine,
                x,
                y,
            });
            if let Some(zone) = zone {
                self.credit_ram(id, zone, Point { x, y });
            }
        }
        self.leave_enemy_wreck(Point { x, y });
        self.end_wave_if_beaten();
    }

    pub(crate) fn remove_enemy(&mut self, id: u32) {
        if let Some(waves) = &mut self.waves {
            waves.enemies.retain(|enemy| enemy.id != id);
        }
        self.lobber_gone(id);
        self.end_mark(id);
    }

    /// Moves it a step back to where it came from, unless it has to stand still. Gives that place
    /// once it is there.
    pub(crate) fn enemy_walks_back(&mut self, id: u32) -> Option<Point> {
        if self.are_stopped() {
            return None;
        }
        let speed = self.numbers(self.enemy(id).kind)?.speed_per_second;
        let back = self.enemy(id).further_back(speed, self.wave_route());
        let is_gone = back.is_gone();
        *self.enemy_mut(id) = back;
        is_gone
            .then(|| self.wave_route().first().copied())
            .flatten()
    }

    /// Whether there is such an enemy and the player sees it.
    pub(crate) fn is_enemy_shown(&self, id: u32) -> bool {
        let mut enemies = self.waves.iter().flat_map(|waves| &waves.enemies);
        enemies.any(|enemy| enemy.id == id && enemy.sight == Sight::Shown)
    }

    pub(crate) fn sees_enemy(&self, id: u32) -> bool {
        self.enemy(id).sight == Sight::Shown
    }

    pub(crate) fn end_wave_if_beaten(&mut self) {
        let Some(waves) = &mut self.waves else {
            return;
        };
        let last = |wave: &mut Wave| wave.to_come == 0 && waves.enemies.is_empty();
        let Some(wave) = waves.here.take_if(last) else {
            return;
        };
        self.unload_guns();
        let (fall, left) = (wave.fall, self.lobbers_end_wave());
        self.tell_of_wave(if left > 0 {
            WaveEvent::WaveLeft { fall, left }
        } else {
            WaveEvent::WaveBeaten {
                fall,
                count: wave.count,
                wrecked_by_slag: wave.wrecked_by_slag,
            }
        });
        self.crumble_walls();
        if self.clock.phase == Phase::Calm {
            let rest = self.rules.waves.as_ref();
            let rest = rest.map_or(0, |rules| rules.rest_seconds * STEPS_PER_SECOND);
            self.hold_phase_until(self.clock.step + rest);
        }
    }

    /// Slag spares nobody in its blast. Shields do not cover enemies.
    pub(crate) fn hurt_enemies(&mut self, zone: &Zone) {
        for id in self.enemies_under(zone) {
            let damage = self.slag_damage(zone, self.enemy(id).kind);
            self.hurt_enemy(id, damage, By::Slag(zone.id));
        }
    }

    /// Whether the player sees an enemy being hit by this slag.
    pub(crate) fn hits_an_enemy(&self, zone: &Zone) -> bool {
        let mut hit = self.enemies_under(zone).into_iter();
        hit.any(|id| self.enemy(id).sight == Sight::Shown)
    }

    fn slag_damage(&self, zone: &Zone, kind: EnemyKind) -> u32 {
        let numbers = self.numbers(kind);
        numbers.map_or(0, |numbers| zone.size * numbers.damage_per_size)
    }

    /// Those that this slag hurts.
    fn enemies_under(&self, zone: &Zone) -> Vec<u32> {
        let blast = zone.size as i32 * self.rules.falls.blast_radius_per_size;
        let mut near = self.enemies_within(blast, zone.lands_at);
        near.retain(|&id| self.slag_damage(zone, self.enemy(id).kind) > 0);
        near
    }

    /// Until when this phase goes on if a wave is not beaten earlier. Calm waits for that, and so
    /// does the end of the run, but not for ever: a player could gather in peace while one enemy
    /// is left.
    fn phase_waits_until(&self) -> Option<u32> {
        let can_be_held = match self.clock.phase {
            Phase::Calm => true,
            Phase::Salvage => self.clock.fall == self.last_fall(),
            Phase::Warning | Phase::Fall => false,
        };
        let left = self.waves.as_ref().zip(self.rules.waves.as_ref());
        let left = left.map(|(waves, rules)| {
            rules.longest_wait_seconds * STEPS_PER_SECOND - waves.waited_steps
        })?;
        (can_be_held && self.has_wave_here() && self.clock.outcome.is_none())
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
        let fall = self.clock.fall;
        let coming = self.coming_wave();
        let here = waves.here.as_ref();
        let route = self.wave_route();
        let in_view = waves.enemies.iter();
        let roofs = self.roofs(in_view.filter(|enemy| enemy.sight == Sight::Shown));
        let enemy_view = |enemy: &Enemy| {
            let at = enemy.at(route);
            (enemy.sight == Sight::Shown).then(|| EnemyView {
                id: enemy.id,
                kind: enemy.kind,
                x: at.x,
                y: at.y,
                at_pad: self.at_pad(at),
                at_wall: self.held_by_wall(enemy, route),
                on_wall: self.wall_climbed(enemy, route),
                roof_dropped: enemy.roof_dropped,
                covered: self.is_covered(enemy, at, &roofs),
                stopped: self.are_stopped() && !self.at_pad(at),
                health: enemy.health,
                max_health: (self.numbers(enemy.kind)).map_or(0, |numbers| numbers.health),
            })
        };
        let whole = |plan: Plan| {
            let (line_up, count) = self.enemies_of(&plan);
            plan.view(&line_up, count, count, count)
        };
        Some(WavesView {
            coming: coming.map(whole),
            if_called: (self.can_call_proving_fall().then(|| self.plan(fall, true)))
                .flatten()
                .map(whole),
            here: here.and_then(|wave| {
                let plan = self.plan(wave.fall, wave.last_stand)?;
                let left = wave.to_come + waves.enemies.len() as u32;
                Some(plan.view(&wave.line_up, wave.count, wave.to_come, left))
            }),
            phase_waits_until_step: self.phase_waits_until(),
            enemies: waves.enemies.iter().filter_map(enemy_view).collect(),
            reach: rules.marcher.reach,
            pad_damage_per_second: rules.marcher.pad_damage_per_second,
            crew_damage_per_second: rules.marcher.crew_damage_per_second,
            wall_damage_per_second: rules.marcher.wall_damage_per_second,
            building_damage_per_second: rules.marcher.building_damage_per_second,
            damage_per_size: rules.marcher.damage_per_size,
            crew_hits_for_per_second: self.crew_hits_for(rules),
            kinds: (self.rules.enemies.as_ref()).map_or_else(Vec::new, EnemyKindsRules::views),
        })
    }

    /// Before the clock is checked, because that adds `held_steps` to its times.
    pub(crate) fn check_saved_held_steps(&self) -> Result<(), String> {
        ensure(
            self.waves.is_some() == self.rules.waves.is_some(),
            "waves are both on and off",
        )?;
        let rules = self.rules.waves.as_ref();
        let (longest, rest) = rules.map_or((0, 0), |rules| {
            (rules.longest_wait_seconds, rules.rest_seconds)
        });
        let waited = self.waves.as_ref().map_or(0, |waves| waves.waited_steps);
        // Each calm waits once, and so does the last salvage.
        let most = (self.rules.last_fall() + 1) * (longest + rest);
        ensure(
            self.held_steps() <= most * STEPS_PER_SECOND && waited <= longest * STEPS_PER_SECOND,
            "how long waves held up the run",
        )
    }

    /// All enemies of the waves that can have started so far. It grows only as a wave starts, so
    /// a run that fits it once always does.
    fn most_enemies_sent(&self) -> u64 {
        let (fall, in_calm) = (self.clock.fall, self.clock.phase == Phase::Calm);
        let last_stand = self.last_stand() == Some(fall);
        let ordinary = (1..=fall)
            .filter_map(|fall| self.plan(fall, false))
            .filter(|plan| {
                plan.fall < fall || plan.timing == WaveTiming::InCalm || !in_calm && !last_stand
            });
        let last = self.plan(fall, true).filter(|_| last_stand && !in_calm);
        ordinary
            .chain(last)
            .map(|plan| {
                let worth = [plan.full_worth, halved(plan.full_worth)];
                let counts = worth.map(|worth| self.enemies_worth(&plan, worth).1);
                u64::from(counts[0].max(counts[1]))
            })
            .sum()
    }

    /// By id.
    pub(crate) fn enemies_of_kind(&self, kind: EnemyKind) -> Vec<u32> {
        self.enemies_with(|enemy| enemy.kind == kind)
    }

    /// How many of the wave that is here are gone, but not wrecked by slag.
    pub(crate) fn most_gone_for_good(&self) -> u32 {
        let waves = self.waves.as_ref();
        let wave = waves.and_then(|waves| Some((waves.here.as_ref()?, waves.enemies.len())));
        wave.map_or(0, |(wave, enemies)| {
            wave.count - wave.to_come - enemies as u32 - wave.wrecked_by_slag
        })
    }

    /// Needs the routes, so it comes after they are worked out again.
    pub(crate) fn check_saved_waves(&self) -> Result<(), String> {
        let (Some(rules), Some(waves)) = (&self.rules.waves, &self.waves) else {
            return Ok(());
        };
        let main_site = self.main_site();
        let found = main_site.is_some_and(|site| site.found);
        let ended = main_site.is_some_and(|site| !site.works);
        let falls = [waves.factory_found_in, waves.factory_ended_in];
        ensure(
            falls.map(|fall| fall.is_some()) == [found, ended]
                && (falls.iter().flatten()).all(|fall| (1..=self.clock.fall).contains(fall)),
            "when the factory was found or ended",
        )?;
        self.check_saved_defence(waves)?;
        let to_come = waves.here.as_ref().map_or(0, |wave| wave.to_come);
        ensure(
            u64::from(waves.last_id) + u64::from(to_come) <= self.most_enemies_sent(),
            "the number of enemies",
        )?;
        let Some(wave) = &waves.here else {
            return ensure(waves.enemies.is_empty(), "enemies without a wave");
        };
        let has_come = (1..=self.clock.fall).contains(&wave.fall);
        let plan = has_come.then(|| self.plan(wave.fall, wave.last_stand));
        let Some(plan) = plan.flatten() else {
            return ensure(false, "a wave that this run does not have");
        };
        let clock = &self.clock;
        // The next wave to start sends this one away.
        let started = (1..=clock.fall).rev().filter_map(|fall| self.wave_in(fall));
        let mut started = started.filter(|plan| plan.has_started(clock));
        let is_now = started
            .next()
            .is_some_and(|plan| (plan.fall, plan.last_stand) == (wave.fall, wave.last_stand));
        // The player called the last stand while this wave was here already.
        let was_here = self.stages.is_some()
            && clock.phase == Phase::Calm
            && self.last_stand() == Some(clock.fall)
            && (wave.fall, wave.last_stand, plan.timing) == (clock.fall, false, WaveTiming::InCalm);
        let soonest = clock.step + 1;
        let phases = &self.rules.phases;
        let place = wave.count.saturating_sub(wave.to_come) as usize;
        let next = wave.line_up.get(place).copied().unwrap_or_default();
        let gap = kinds::gap_seconds(rules, self.rules.enemies.as_ref(), next);
        let wait = (rules.sets_off_after_seconds.max(gap))
            .max(phases.warning_seconds + phases.fall_seconds)
            * STEPS_PER_SECOND;
        let known = wave.to_come.saturating_add(waves.enemies.len() as u32);
        let ended = waves.factory_ended_in.unwrap_or(u32::MAX);
        let is_worth = |worth| {
            let (line_up, count) = self.enemies_worth(&plan, worth);
            (&wave.line_up, wave.count) == (&line_up, count)
        };
        let count_fits = wave.fall <= ended && is_worth(plan.full_worth)
            || wave.fall >= ended && is_worth(halved(plan.full_worth));
        ensure(
            (is_now || was_here)
                && count_fits
                && (1..=wave.count).contains(&known)
                && wave.wrecked_by_slag <= wave.count - known
                && (wave.to_come == 0
                    || (soonest..=clock.step + wait).contains(&wave.next_on_step)),
            "the wave that is here",
        )?;
        // No more set off than were sent in all.
        let before = waves.last_id.saturating_sub(wave.count - wave.to_come);
        let fits = |enemy: &Enemy| {
            let place = enemy.id.saturating_sub(before + 1) as usize;
            let kind = wave.line_up.get(place).copied().unwrap_or_default();
            self.numbers(kind).is_some_and(|numbers| {
                let furthest = (plan.length() + 1) * i64::from(STEPS_PER_SECOND)
                    + i64::from(numbers.speed_per_second);
                enemy.kind == kind
                    && (1..=numbers.health).contains(&enemy.health)
                    && i64::from(enemy.walked) <= furthest
                    && enemy.on_wall_steps <= self.climb_steps(kind)
                    && self.has_right_roof(enemy)
            })
        };
        let ids = waves.enemies.iter().map(|enemy| enemy.id);
        ensure(
            ids.is_sorted_by(|first, second| first < second)
                && waves.enemies.iter().all(|enemy| {
                    (1..=waves.last_id).contains(&enemy.id)
                        && fits(enemy)
                        && enemy.aside.as_ref().is_none_or(|aside| {
                            self.rams.is_some()
                                && is_on_map(aside.from)
                                && enemy.at(plan.route) != enemy.on_way(plan.route)
                        })
                        && (enemy.sight == Sight::Shown || !self.can_see_enemy(enemy))
                }),
            "an enemy",
        )
    }
}
