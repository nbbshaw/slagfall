//! The hive's hold on a region: its nests, the watcher that brings it lessons, and the pods in
//! which it grows its answers. What it learns is worked out in `hive.rs`.

mod gunfire;
mod messages;
mod rules;
mod waiting;

use serde::{Deserialize, Serialize};
use slagfall_planet::{REGION_SIZE, Region, SiteKind, TilePos};

pub use messages::{
    FlightView, HiveEvent, HiveOrder, HiveView, NestView, PodsView, Share, TacticView,
    WatcherState, WatcherView,
};
pub use rules::{HiveRules, NestRules, WatcherRules};

use super::harm::{Harm, Tactic};
use super::hive::{Answer, Hive};
use crate::crews::Task;
use crate::falls::Zone;
use crate::paths::{centre, centre_of, tile_of};
use crate::point::Point;
use crate::random::Random;
use crate::salvage::Pile;
use crate::save::{ensure, is_on_map};
use crate::sim::Sim;
use crate::{
    EventKind, FinishedReason, Phase, RefusedReason, Rules, STEPS_PER_SECOND, UNITS_PER_TILE,
};

/// Raise this when what a save holds of this feature changes shape.
pub(crate) const VERSION: u32 = 4;

/// The health of a nest and the harm done to it are kept in hundredths, so that an answer
/// weakens each second of work by exactly its percentage.
const HUNDREDTHS: u32 = 100;
/// How far from the First Nest pods grow.
const PODS_TILES_AWAY: u32 = 3;

/// `None` in [`Sim`] while the feature is off.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Hold {
    mind: Hive,
    /// By id. The land may have none.
    nests: Vec<Nest>,
    /// What the player did to it since the last lesson, in hundredths of health.
    harm: Harm,
    /// The last lesson, in the order of [`Tactic::ALL`].
    last_shares: Option<[u32; Tactic::ALL.len()]>,
    /// Gone from the fall until the next calm.
    watcher: Option<Watcher>,
    /// There while any answer grows.
    pods: Option<PodCluster>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    posts: Vec<waiting::Post>,
}

/// Who or what ended a nest, by its id.
#[derive(Clone, Copy)]
enum Breaker {
    Crew(u32),
    Slag(u32),
    Gun(u32),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Nest {
    /// The region's own number for the place, so there are gaps.
    id: u32,
    /// It stands where a factory would.
    first: bool,
    at: Point,
    health_hundredths: u32,
    /// Whether anything hurt it since calm last began, so that it cannot heal.
    hurt: bool,
    /// Whether the player knows of it.
    found: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
enum Watcher {
    Watching {
        at: Point,
    },
    /// From the start of the warning, though it may still sit there until `since`.
    Flying {
        from: Point,
        to: Point,
        since: u32,
        until: u32,
    },
    Stopped {
        at: Point,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PodCluster {
    at: Point,
    health: u32,
}

impl HiveRules {
    fn nest(&self, first: bool) -> &NestRules {
        if first {
            &self.first_nest
        } else {
            &self.small_nest
        }
    }
}

impl Hold {
    fn new(seed: u64, rules: &Rules, region: &Region) -> Option<Self> {
        let rules = rules.hive.as_ref()?;
        let nest = |(id, site): (u32, slagfall_planet::Site)| {
            let first = match site.kind {
                SiteKind::Factory => true,
                SiteKind::Depot | SiteKind::GuardPost | SiteKind::RepairBay => false,
                _ => return None,
            };
            Some(Nest {
                id,
                first,
                at: centre(site.at),
                health_hundredths: rules.nest(first).health * HUNDREDTHS,
                hurt: false,
                found: false,
            })
        };
        Some(Self {
            mind: Hive::default(),
            nests: (1..).zip(region.sites(seed)).filter_map(nest).collect(),
            harm: Harm::default(),
            last_shares: None,
            watcher: None,
            pods: None,
            posts: Vec::new(),
        })
    }

    fn standing(&self) -> impl Iterator<Item = &Nest> {
        self.nests.iter().filter(|nest| nest.health_hundredths > 0)
    }

    /// The First Nest, or another once that is gone. The watcher flies there, and pods grow there.
    fn home(&self) -> Option<Point> {
        let home = self.standing().min_by_key(|nest| (!nest.first, nest.id))?;
        Some(home.at)
    }
}

impl Watcher {
    /// Whether it is in the air, given where it is now.
    fn is_on_its_way(self, at: Point, step: u32) -> bool {
        matches!(self, Self::Flying { to, since, .. } if step > since && at != to)
    }

    fn at(self, step: u32) -> Point {
        match self {
            Self::Watching { at } | Self::Stopped { at } => at,
            Self::Flying {
                from,
                to,
                since,
                until,
            } => {
                let flown = i64::from(step.clamp(since, until) - since);
                from.towards(to, from.distance(to) * flown / i64::from(until - since))
            }
        }
    }
}

/// The player: finding nests, and orders and work at them.
impl Sim {
    pub(crate) fn start_hive(&mut self) {
        self.hive = Hold::new(self.seed, &self.rules, &self.region);
        self.find_nests();
        self.send_watcher();
        self.events.clear();
    }

    fn hive_and_rules(&mut self) -> Option<(&mut Hold, &HiveRules)> {
        self.hive.as_mut().zip(self.rules.hive.as_ref())
    }

    fn tell_of_hive(&mut self, event: HiveEvent) {
        self.say(EventKind::Hive(event));
    }

    pub(crate) fn order_against_hive(&mut self, order: &HiveOrder) -> Result<(), RefusedReason> {
        let (crew, task) = match *order {
            HiveOrder::BreakNest { crew, nest } => (crew, Task::BreakNest { nest }),
            HiveOrder::BreakPods { crew } => (crew, Task::BreakPods),
        };
        let at = self.may_hurt_hive(task)?;
        self.order_crew(crew, task, at)
    }

    /// Where a crew goes for this task, if there is anything left to do.
    fn may_hurt_hive(&self, task: Task) -> Result<Point, RefusedReason> {
        let hold = self.hive.as_ref().ok_or(RefusedReason::NoSuchSite)?;
        if let Task::BreakNest { nest } = task {
            let mut nests = hold.nests.iter().filter(|other| other.found);
            let nest = nests.find(|other| other.id == nest);
            let nest = nest.ok_or(RefusedReason::NoSuchSite)?;
            if nest.health_hundredths == 0 {
                return Err(RefusedReason::SiteEnded);
            }
            Ok(nest.at)
        } else {
            let pods = hold.pods.as_ref().filter(|pods| self.is_seen(pods.at));
            Ok(pods.ok_or(RefusedReason::NoSuchSite)?.at)
        }
    }

    /// Whether this crew can go on with its task at the hive, or on its way there. If not, says
    /// so and ends the task.
    pub(crate) fn still_works_at_hive(&mut self, index: usize) -> bool {
        let crew = &self.crews[index];
        let goes_on = self.may_hurt_hive(crew.task) == Ok(crew.target);
        if !goes_on {
            self.finish(index, FinishedReason::SiteEnded);
        }
        goes_on
    }

    /// A crew has been at a nest for another second.
    pub(crate) fn work_on_nest(&mut self, index: usize, id: u32) {
        let (crew, at) = (self.crews[index].id, self.crews[index].at);
        let Some((hold, rules)) = self.hive_and_rules() else {
            return;
        };
        let harm = rules.breaking_per_second * HUNDREDTHS;
        let tactic = Tactic::Breaking;
        let harm = hold.mind.harm_done(tactic, harm, &rules.learning);
        let left = self.hurt_nest(id, harm, Some(tactic));
        self.tell_of_hive(HiveEvent::NestWorked {
            nest: id,
            crew,
            x: at.x,
            y: at.y,
            health: left,
        });
        if left == 0 {
            self.break_nest(id, Breaker::Crew(crew));
        }
        self.after_work_at_hive(index, left == 0);
    }

    pub(crate) fn work_on_pods(&mut self, index: usize) {
        let (crew, Point { x, y }) = (self.crews[index].id, self.crews[index].at);
        let Some((hold, rules)) = self.hive_and_rules() else {
            return;
        };
        let Some(pods) = &mut hold.pods else {
            return;
        };
        let harm = rules.breaking_per_second.min(pods.health);
        pods.health -= harm;
        let health = pods.health;
        hold.harm.add(Tactic::Breaking, harm * HUNDREDTHS);
        self.tell_of_hive(HiveEvent::HivePodsWorked { crew, x, y, health });
        if health == 0 {
            self.clear_pods();
            self.tell_of_hive(HiveEvent::HivePodsBroken { crew, x, y });
        }
        self.after_work_at_hive(index, health == 0);
    }

    /// The hive hurts whoever works there. A crew that has just become weak stops by itself, but
    /// one that was sent back like that goes on until it is down.
    fn after_work_at_hive(&mut self, index: usize, done: bool) {
        let Some(rules) = &self.rules.hive else {
            return;
        };
        let stops_at = rules.crew_stops_at;
        let crew = &mut self.crews[index];
        let before = crew.health;
        let damage = rules.crew_damage_per_second.min(before);
        crew.health -= damage;
        if crew.health == 0 {
            crew.stop(self.clock.step);
        }
        let (id, health, Point { x, y }) = (crew.id, crew.health, crew.at);
        if damage > 0 {
            self.tell_of_hive(HiveEvent::HiveHurtCrew {
                crew: id,
                x,
                y,
                damage,
                health,
            });
        }
        if health == 0 {
            self.drop_load(index);
            self.get_out(id);
            self.rescue_if_stuck();
            if self.clock.phase == Phase::Calm {
                // As calm begins, the others are told of.
                self.ask_for_treatment(index);
            }
        } else if done {
            self.finish(index, FinishedReason::WorkDone);
        } else if before > stops_at && health <= stops_at {
            self.finish(index, FinishedReason::TooHurt);
        }
    }

    /// Tells the player about each nest that has come into view.
    pub(crate) fn find_nests(&mut self) {
        let nests = self.hive.iter().flat_map(|hold| &hold.nests);
        let new = nests.filter(|nest| !nest.found && self.is_seen(nest.at));
        let new: Vec<u32> = new.map(|nest| nest.id).collect();
        for id in new {
            let nest = self.nest_mut(id);
            nest.found = true;
            let (first, Point { x, y }) = (nest.first, nest.at);
            self.tell_of_hive(HiveEvent::NestFound {
                nest: id,
                first,
                x,
                y,
            });
        }
    }

    /// Whether the player has found the First Nest, or it is gone. `None` if the hive does not
    /// hold this region.
    pub(crate) fn first_nest_is_known(&self) -> Option<bool> {
        let mut nests = self.hive.as_ref()?.nests.iter();
        nests
            .find(|nest| nest.first)
            .map(|nest| nest.found || nest.health_hundredths == 0)
    }

    pub(crate) fn has_nests(&self) -> bool {
        let mut nests = self.hive.iter().flat_map(Hold::standing);
        nests.next().is_some()
    }

    /// Whether a crew that breaks this nest goes to this place.
    pub(crate) fn nest_stands_at(&self, id: u32, at: Point) -> bool {
        let mut nests = self.hive.iter().flat_map(|hold| &hold.nests);
        nests.any(|nest| nest.id == id && nest.found && nest.at == at)
    }

    /// The same for pods. They may just be gone, which a crew notices a step later.
    pub(crate) fn pods_stand_at(&self, at: Point) -> bool {
        let hold = self.hive.as_ref();
        hold.is_some_and(|hold| hold.pods.as_ref().is_none_or(|pods| pods.at == at))
    }
}

/// What happens to the nests.
impl Sim {
    fn nest_mut(&mut self, id: u32) -> &mut Nest {
        let nests = self.hive.iter_mut().flat_map(|hold| &mut hold.nests);
        let mut nests = nests.filter(|nest| nest.id == id);
        nests.next().expect("a nest stays where it is, even broken")
    }

    /// Takes this many hundredths, and remembers which tactic did it. Returns what is left in
    /// whole points, rounded up, so that 0 means broken.
    fn hurt_nest(&mut self, id: u32, harm: u32, tactic: Option<Tactic>) -> u32 {
        let nest = self.nest_mut(id);
        let harm = harm.min(nest.health_hundredths);
        nest.health_hundredths -= harm;
        nest.hurt |= harm > 0;
        let left = nest.health_hundredths.div_ceil(HUNDREDTHS);
        if let (Some(hold), Some(tactic)) = (&mut self.hive, tactic) {
            hold.harm.add(tactic, harm);
        }
        left
    }

    /// How far a beacon here calls, if a nest that the player knows of helps it.
    pub(crate) fn reach_beside_nest(&self, at: Point) -> Option<i32> {
        let (hold, rules) = (self.hive.as_ref()?, self.rules.hive.as_ref()?);
        let mut nests = hold.standing().filter(|nest| nest.found);
        let helped = nests.any(|nest| nest.at.within(rules.beacon_within, at));
        helped.then_some(rules.beacon_reach)
    }

    /// Whether slag from a landing zone here could hit a nest that the player knows of. One that
    /// nobody has found must not make a zone visible, because that would give it away.
    pub(crate) fn could_hit_found_nest(&self, centre: Point, radius: i32) -> bool {
        let hit = self.rules.hive.as_ref().map_or(0, |rules| rules.hit_radius);
        let mut nests = self.hive.iter().flat_map(Hold::standing);
        nests.any(|nest| nest.found && centre.within(radius + hit, nest.at))
    }

    /// Slag that has landed. The hive does not learn from slag that nobody called. The nest eats
    /// what hits it, so nobody can hurt it with a beacon and gather the metal as well.
    pub(crate) fn damage_nests(&mut self, zone: &Zone, called: bool, pile: u32) {
        let Some((hold, rules)) = self.hive.as_ref().zip(self.rules.hive.as_ref()) else {
            return;
        };
        let reach = if called {
            rules.hit_radius.max(rules.beacon_within)
        } else {
            rules.hit_radius
        };
        let near = |nest: &&Nest| nest.at.within(reach, zone.lands_at);
        let hit: Vec<(u32, bool, Point)> = hold
            .standing()
            .filter(near)
            .map(|nest| (nest.id, nest.found, nest.at))
            .collect();
        let harm = zone.size * rules.slag_damage_per_size * HUNDREDTHS;
        let eater = hit.first().map(|&(id, ..)| id);
        for (id, found, Point { x, y }) in hit {
            let health = self.hurt_nest(id, harm, called.then_some(Tactic::Lures));
            if found {
                self.tell_of_hive(HiveEvent::NestHitBySlag {
                    nest: id,
                    zone: zone.id,
                    x,
                    y,
                    size: zone.size,
                    called,
                    health,
                });
            }
            if health == 0 {
                self.break_nest(id, Breaker::Slag(zone.id));
            }
        }
        if let Some(nest) = eater {
            self.nest_eats(nest, pile);
        }
    }

    /// A nest is gone for good. Its metal stays on the ground, whoever broke it, until a crew
    /// fetches it. Without nests, there is no hive here.
    fn break_nest(&mut self, id: u32, by: Breaker) {
        let (crew, zone, building) = match by {
            Breaker::Crew(crew) => (Some(crew), None, None),
            Breaker::Slag(zone) => (None, Some(zone), None),
            Breaker::Gun(building) => (None, None, Some(building)),
        };
        let nest = self.nest_mut(id);
        let (first, found, at) = (nest.first, nest.found, nest.at);
        let (metal, rare_metal) = self.rules.hive.as_ref().map_or((0, 0), |rules| {
            let nest = rules.nest(first);
            (nest.metal, nest.rare_metal)
        });
        // Cold from the start, like metal from old falls, so nothing of it is lost by waiting.
        let pile = (metal + rare_metal > 0).then(|| {
            self.salvage.add_pile(Pile {
                id: 0,
                at,
                size: 0,
                metal,
                rare_metal,
                landed_on_step: self.clock.step,
            })
        });
        if found {
            self.tell_of_hive(HiveEvent::NestBroken {
                nest: id,
                crew,
                zone,
                building,
                x: at.x,
                y: at.y,
                pile,
                metal,
                rare_metal,
            });
        }
        if let Some(hold) = &mut self.hive
            && hold.standing().next().is_none()
        {
            hold.watcher = None;
            self.clear_pods();
        }
    }

    /// Nothing hatches from the pods any more.
    fn clear_pods(&mut self) {
        if let Some(hold) = &mut self.hive {
            hold.pods = None;
            for tactic in Tactic::ALL {
                hold.mind.break_pods(tactic);
            }
        }
    }

    /// The step on which the nests eat, while that is still to come in this salvage.
    fn nests_eat_at(&self) -> Option<u32> {
        let rules = self.rules.hive.as_ref()?;
        let salvage = self.rules.phases.salvage_seconds;
        let left = salvage.checked_sub(rules.eats_after_seconds)?;
        if self.clock.phase != Phase::Salvage || self.clock.outcome.is_some() {
            return None;
        }
        let step = self.clock.phase_ends - left * STEPS_PER_SECOND;
        (self.clock.step <= step).then_some(step)
    }

    /// Which nest would eat which pile now. Each takes the nearest hot one, unless a crew is
    /// cutting it or it is more than what is left of their part of the fall.
    fn meals(&self) -> Vec<(u32, u32)> {
        let Some((hold, rules)) = self.hive.as_ref().zip(self.rules.hive.as_ref()) else {
            return Vec::new();
        };
        let fallen = self.rules.falls.slag_in(self.clock.fall);
        let mut room = (fallen * rules.eats_percent / 100).max(1);
        let is_cut = |id: u32| {
            let cuts = Task::Gather { pile: id };
            let mut crews = self.crews.iter();
            crews.any(|crew| crew.task == cuts && crew.arrived_on_step.is_some())
        };
        let piles = self.salvage.piles.iter();
        let mut hot: Vec<_> = piles
            .filter(|pile| self.is_hot(pile) && !is_cut(pile.id))
            .collect();
        let mut meals = Vec::new();
        for nest in hold.standing() {
            let nearest = (0..hot.len())
                .filter(|&index| hot[index].size <= room)
                .min_by_key(|&index| (nest.at.squared_distance(hot[index].at), hot[index].id));
            if let Some(index) = nearest {
                let pile = hot.remove(index);
                room -= pile.size;
                meals.push((nest.id, pile.id));
            }
        }
        meals
    }

    /// Long enough into the salvage for a crew to get there first.
    pub(crate) fn nests_eat(&mut self) {
        if self.nests_eat_at() != Some(self.clock.step) {
            return;
        }
        for (nest, pile) in self.meals() {
            self.nest_eats(nest, pile);
        }
    }

    fn nest_eats(&mut self, nest: u32, pile: u32) {
        let piles = &mut self.salvage.piles;
        let Some(place) = piles.iter().position(|other| other.id == pile) else {
            return;
        };
        let eaten = piles.remove(place);
        self.weather_forgets(pile);
        if self.is_seen(eaten.at) {
            let found = self.nest_mut(nest).found;
            self.tell_of_hive(HiveEvent::NestAte {
                nest: found.then_some(nest),
                pile,
                x: eaten.at.x,
                y: eaten.at.y,
                size: eaten.size,
            });
        }
    }
}

/// What the hive does through a fall.
impl Sim {
    /// As calm begins: nests heal, answers begin to grow, and the watcher comes out.
    pub(crate) fn hive_rests(&mut self) {
        let fall = self.clock.fall;
        let Some((hold, rules)) = self.hive_and_rules() else {
            return;
        };
        let mut healed = Vec::new();
        for nest in &mut hold.nests {
            let full = rules.nest(nest.first).health * HUNDREDTHS;
            let left = nest.health_hundredths;
            if !nest.hurt && (1..full).contains(&left) {
                nest.health_hundredths = (left + rules.heal_each_calm * HUNDREDTHS).min(full);
                if nest.found {
                    healed.push((nest.id, nest.at, nest.health_hundredths));
                }
            }
            nest.hurt = false;
        }
        for (nest, Point { x, y }, health) in healed {
            self.tell_of_hive(HiveEvent::NestHealed {
                nest,
                x,
                y,
                health: health.div_ceil(HUNDREDTHS),
            });
        }
        self.grow_pods(fall);
        self.send_watcher();
    }

    fn grow_pods(&mut self, fall: u32) {
        let Some((hold, rules)) = self.hive.as_mut().zip(self.rules.hive.as_ref()) else {
            return;
        };
        let Some(home) = hold.home() else {
            return;
        };
        let growing = hold.mind.grow(fall, &rules.learning);
        if growing.is_empty() {
            return;
        }
        let health = rules.pod_health;
        let at = self.beside(home);
        let mut events = Vec::new();
        if let Some(hold) = &mut self.hive {
            hold.pods = Some(PodCluster { at, health });
            for tactic in growing {
                if let Some(pods) = hold.mind.lesson(tactic).pods {
                    events.push(HiveEvent::HiveGrowing {
                        tactic,
                        answer: pods.answer,
                        hatches_after_fall: pods.hatch_after_fall,
                    });
                }
            }
        }
        for event in events {
            self.tell_of_hive(event);
        }
    }

    /// Where pods grow: straight out from a nest, where a crew can walk to them from there. Nests are
    /// drawn 14 metres wide, so the pods stand clear of it if the land lets them. Of the sides that
    /// are left, the one nearest to the pad counts, and then the south, where the camera looks from.
    fn beside(&self, nest: Point) -> Point {
        let sides = [(0, 1), (-1, 0), (1, 0), (0, -1)];
        let reached = (1..=PODS_TILES_AWAY).rev().find_map(|tiles| {
            sides
                .into_iter()
                .filter_map(|side| self.walk_straight(nest, side, tiles))
                .min_by_key(|&at| self.pad.at.squared_distance(at))
        });
        reached.unwrap_or(nest)
    }

    /// The middle of the tile that many steps away in one direction, if a crew can walk there straight.
    fn walk_straight(&self, from: Point, (x, y): (isize, isize), tiles: u32) -> Option<Point> {
        let mut tile = tile_of(from);
        for _ in 0..tiles {
            let next = TilePos {
                x: tile.x.checked_add_signed(x)?,
                y: tile.y.checked_add_signed(y)?,
            };
            if !self.region.can_step(tile, next) {
                return None;
            }
            tile = next;
        }
        Some(centre(tile))
    }

    /// Chooses where the watcher sits this calm: somewhere the player can see it.
    fn send_watcher(&mut self) {
        let Some((hold, rules)) = self.hive.as_ref().zip(self.rules.hive.as_ref()) else {
            return;
        };
        if hold.home().is_none() {
            return;
        }
        let WatcherRules {
            nearest, furthest, ..
        } = rules.watcher;
        let pad = self.pad.at;
        let spots = (0..REGION_SIZE * REGION_SIZE).map(centre_of).filter(|&at| {
            pad.within(furthest, at)
                && pad.squared_distance(at) >= i64::from(nearest).pow(2)
                && self.is_seen(at)
        });
        let spots: Vec<Point> = spots.collect();
        let mut random = Random::for_hive(self.seed, self.clock.fall);
        let at = if spots.is_empty() {
            pad
        } else {
            spots[random.below(spots.len() as u32) as usize]
        };
        if let Some(hold) = &mut self.hive {
            hold.watcher = Some(Watcher::Watching { at });
        }
    }

    /// As the warning begins, the watcher decides when to fly home with what it has seen. It goes
    /// late, so that a crew that waits for it there has little time left to find cover. If home is
    /// too far for its usual speed, it leaves at once and flies as fast as it must.
    pub(crate) fn watcher_leaves(&mut self) {
        let (step, fall_begins) = (self.clock.step, self.clock.phase_ends);
        let Some((hold, rules)) = self.hive_and_rules() else {
            return;
        };
        if let (Some(Watcher::Watching { at }), Some(home)) = (hold.watcher, hold.home()) {
            let rules = &rules.watcher;
            let flight = at.distance(home) as u32 * STEPS_PER_SECOND;
            let flight = flight.div_ceil(rules.speed_per_second);
            let ahead = rules.home_before_fall_seconds * STEPS_PER_SECOND;
            let until = fall_begins.saturating_sub(ahead).max(step + 1);
            hold.watcher = Some(Watcher::Flying {
                from: at,
                to: home,
                since: until.saturating_sub(flight.max(1)).max(step),
                until,
            });
        }
    }

    /// Once it is home, nobody can stop it. A crew in the shelter does not go out for it.
    pub(crate) fn stop_watcher(&mut self) {
        for index in 0..self.crews.len() {
            self.wait_if_just_sent(index);
        }
        self.catch_watcher();
        self.end_waiting();
    }

    fn catch_watcher(&mut self) {
        let step = self.clock.step;
        let Some((hold, rules)) = self.hive.as_mut().zip(self.rules.hive.as_ref()) else {
            return;
        };
        let Some(watcher) = hold.watcher else {
            return;
        };
        let at = watcher.at(step);
        if !watcher.is_on_its_way(at, step) {
            return;
        }
        let Some(near) = rules.watcher.stopped_within() else {
            return;
        };
        let mut crews = self.crews.iter();
        let stops =
            crews.find(|crew| crew.health > 0 && !crew.is_sheltered() && crew.at.within(near, at));
        if let Some(crew) = stops.map(|crew| crew.id) {
            hold.watcher = Some(Watcher::Stopped { at });
            hold.harm = Harm::default();
            let Point { x, y } = at;
            self.tell_of_hive(HiveEvent::HiveWatcherStopped { crew, x, y });
        }
    }

    /// As the fall begins, what the watcher brought home becomes a lesson.
    pub(crate) fn hive_learns(&mut self) {
        let Some((hold, rules)) = self.hive.as_mut().zip(self.rules.hive.as_ref()) else {
            return;
        };
        let Some(Watcher::Flying { .. }) = hold.watcher.take() else {
            return;
        };
        let harm = std::mem::take(&mut hold.harm);
        let Some(shares) = harm.shares() else {
            self.tell_of_hive(HiveEvent::HiveSawNothing);
            return;
        };
        let known = |mind: &Hive| {
            Tactic::ALL.map(|tactic| {
                let lesson = mind.lesson(tactic);
                let growing = lesson.pods.map_or(Answer::None, |pods| pods.answer);
                (lesson.answer, growing)
            })
        };
        let before = known(&hold.mind);
        hold.mind.learn(&harm, &rules.learning);
        hold.last_shares = Some(shares);
        let after = known(&hold.mind);
        if after.iter().all(|&(_, growing)| growing == Answer::None) {
            hold.pods = None;
        }
        let share = |(tactic, percent)| Share { tactic, percent };
        let seen = Tactic::ALL.into_iter().zip(shares).map(share);
        self.tell_of_hive(HiveEvent::HiveLearned {
            shares: seen.filter(|share| share.percent > 0).collect(),
        });
        for (tactic, (was, is)) in Tactic::ALL.into_iter().zip(before.into_iter().zip(after)) {
            if is != was {
                let answer = is.0;
                self.tell_of_hive(HiveEvent::HiveForgot { tactic, answer });
            }
        }
    }

    /// The fall is over, and what has grown counts from now on.
    pub(crate) fn pods_hatch(&mut self) {
        let fall = self.clock.fall;
        let Some(hold) = &mut self.hive else {
            return;
        };
        hold.pods = None;
        let hatched = hold.mind.hatch(fall).into_iter();
        let events: Vec<HiveEvent> = hatched
            .map(|tactic| HiveEvent::HiveHatched {
                tactic,
                answer: hold.mind.lesson(tactic).answer,
            })
            .collect();
        for event in events {
            self.tell_of_hive(event);
        }
    }
}

impl Sim {
    pub(crate) fn hive_view(&self) -> Option<HiveView> {
        let (hold, rules) = (self.hive.as_ref()?, self.rules.hive.as_ref()?);
        let eats_at_step = self.nests_eat_at().filter(|&step| step > self.clock.step);
        let meals = if eats_at_step.is_some() {
            self.meals()
        } else {
            Vec::new()
        };
        let sees_pile = |id: u32| {
            let mut piles = self.salvage.piles.iter();
            piles.any(|pile| pile.id == id && self.is_seen(pile.at))
        };
        let nests = hold.nests.iter().filter(|nest| nest.found).map(|nest| {
            let meal = meals.iter().find(|(eater, _)| *eater == nest.id);
            let eats_pile = meal.map(|&(_, pile)| pile).filter(|&pile| sees_pile(pile));
            NestView {
                id: nest.id,
                x: nest.at.x,
                y: nest.at.y,
                first: nest.first,
                health: nest.health_hundredths.div_ceil(HUNDREDTHS),
                max_health: rules.nest(nest.first).health,
                eats_pile,
                eats_at_step: eats_at_step.filter(|_| eats_pile.is_some()),
                metal: rules.nest(nest.first).metal,
                rare_metal: rules.nest(nest.first).rare_metal,
            }
        });
        let pods = hold.pods.as_ref().filter(|pods| self.is_seen(pods.at));
        let step = self.clock.step;
        let watcher = hold.watcher.map(|watcher| {
            let at = watcher.at(step);
            let state = match watcher {
                _ if watcher.is_on_its_way(at, step) => WatcherState::FlyingHome,
                Watcher::Flying { since, .. } if step > since => WatcherState::Home,
                Watcher::Flying { .. } | Watcher::Watching { .. } => WatcherState::Watching,
                Watcher::Stopped { .. } => WatcherState::Stopped,
            };
            let to = match watcher {
                Watcher::Watching { .. } => hold.home(),
                Watcher::Flying { to, .. } if state != WatcherState::Home => Some(to),
                Watcher::Flying { .. } | Watcher::Stopped { .. } => None,
            };
            let flight = to.map(|to| {
                let mut found = hold.nests.iter().filter(|nest| nest.found);
                let nest = found.find(|nest| nest.at == to).map(|nest| nest.id);
                // Its direction is exact, because anyone can see that when it flies. How far the
                // nest is would be news.
                let shown = nest.map_or_else(|| a_tile_on(at, to), |_| to);
                FlightView {
                    nest,
                    x: shown.x,
                    y: shown.y,
                }
            });
            (state, at, flight)
        });
        let last_shares = hold.last_shares.unwrap_or_default();
        let once_hatched = hold.mind.once_hatched();
        let tactics = Tactic::ALL.into_iter().zip(last_shares);
        let tactics = tactics.map(|(tactic, last_share)| {
            let lesson = hold.mind.lesson(tactic);
            TacticView {
                tactic,
                last_share,
                memory: lesson.memory(),
                answer: lesson.answer,
                growing: lesson.pods.map(|pods| pods.answer),
                harm_percent: hold.mind.percent_done(tactic, &rules.learning),
                percent_once_hatched: once_hatched
                    .as_ref()
                    .map(|later| later.percent_done(tactic, &rules.learning)),
            }
        });
        Some(HiveView {
            nests: nests.collect(),
            pods: pods.map(|pods| PodsView {
                x: pods.at.x,
                y: pods.at.y,
                health: pods.health,
                max_health: rules.pod_health,
            }),
            watcher: watcher.filter(|(_, at, _)| self.is_seen(*at)).map(
                |(state, Point { x, y }, flight)| WatcherView {
                    state,
                    x,
                    y,
                    stopped_within: rules.watcher.stopped_within,
                    flight,
                },
            ),
            tactics: tactics
                .filter(|view| {
                    let unusual = |percent| percent != 100;
                    let changed = unusual(view.harm_percent)
                        || view.percent_once_hatched.is_some_and(unusual);
                    view.last_share > 0 || view.memory > 0 || changed
                })
                .collect(),
            hit_radius: rules.hit_radius,
            beacon_within: rules.beacon_within,
            crew_damage_per_second: rules.crew_damage_per_second,
            crew_stops_at: rules.crew_stops_at,
        })
    }

    /// How many nests are gone. Each may have left a pile.
    pub(crate) fn broken_nests(&self) -> u32 {
        let nests = self.hive.iter().flat_map(|hold| &hold.nests);
        nests.filter(|nest| nest.health_hundredths == 0).count() as u32
    }

    /// The most metal and rare metal that a broken nest can leave.
    pub(crate) fn most_in_a_nest(&self) -> (u32, u32) {
        self.rules.hive.as_ref().map_or((0, 0), |rules| {
            let (small, first) = (&rules.small_nest, &rules.first_nest);
            (
                small.metal.max(first.metal),
                small.rare_metal.max(first.rare_metal),
            )
        })
    }

    pub(crate) fn check_saved_hive(&self) -> Result<(), String> {
        let fresh = Hold::new(self.seed, &self.rules, &self.region);
        ensure(
            fresh.is_some() == self.hive.is_some(),
            "the hive is both on and off",
        )?;
        let (Some(fresh), Some(hold), Some(rules)) = (fresh, &self.hive, &self.rules.hive) else {
            return Ok(());
        };
        ensure(fresh.nests.len() == hold.nests.len(), "the number of nests")?;
        for (nest, fresh) in hold.nests.iter().zip(&fresh.nests) {
            ensure(
                (nest.id, nest.first, nest.at) == (fresh.id, fresh.first, fresh.at)
                    && nest.health_hundredths <= fresh.health_hundredths
                    && (!nest.found || self.is_seen(nest.at)),
                "a nest",
            )?;
        }
        let phase = self.clock.phase;
        let has_home = hold.home().is_some();
        let watcher_fits = match hold.watcher {
            None => !has_home || matches!(phase, Phase::Fall | Phase::Salvage),
            Some(Watcher::Watching { at }) => has_home && phase == Phase::Calm && is_on_map(at),
            Some(Watcher::Stopped { at }) => has_home && phase == Phase::Warning && is_on_map(at),
            Some(Watcher::Flying {
                from,
                to,
                since,
                until,
            }) => {
                has_home
                    && phase == Phase::Warning
                    && is_on_map(from)
                    && hold.nests.iter().any(|nest| nest.at == to)
                    && since < until
                    && until <= self.clock.phase_ends
            }
        };
        ensure(watcher_fits, "the watcher")?;
        self.check_saved_posts(&hold.posts)?;
        let growing = Tactic::ALL.map(|tactic| hold.mind.lesson(tactic).pods.is_some());
        let grows = growing.contains(&true);
        let pods_fit = match &hold.pods {
            None => !grows,
            Some(pods) => {
                grows
                    && has_home
                    && phase != Phase::Salvage
                    && is_on_map(pods.at)
                    && (1..=rules.pod_health).contains(&pods.health)
            }
        };
        let shares_fit = |shares: [u32; Tactic::ALL.len()]| {
            shares.iter().all(|&share| share <= 100) && shares.iter().sum::<u32>() == 100
        };
        ensure(
            pods_fit
                && hold.mind.is_possible(self.clock.fall)
                && hold.last_shares.is_none_or(shares_fit),
            "what the hive knows",
        )
    }
}

/// The place one tile from here in the direction of another, even if that is nearer.
fn a_tile_on(from: Point, to: Point) -> Point {
    let distance = from.distance(to).max(1);
    let along = |from: i32, to: i32| {
        let way = i64::from(to - from) * i64::from(UNITS_PER_TILE) / distance;
        from + way as i32
    };
    Point {
        x: along(from.x, to.x),
        y: along(from.y, to.y),
    }
}

#[cfg(test)]
mod tests {
    use slagfall_planet::RegionPos;

    use super::*;
    use crate::replay::Replay;

    fn rules() -> Rules {
        let text = include_str!("../../../tests/hive.json");
        Replay::from_json(text).unwrap().rules
    }

    #[test]
    fn pods_stand_clear_of_every_nest() {
        for seed in 0..40 {
            let land = Region::generate(seed, RegionPos { x: 0, y: 0 });
            for land in [Region::flat(), land] {
                let sim = Sim::new(seed, rules(), land).unwrap();
                for nest in &sim.hive.as_ref().unwrap().nests {
                    let (x, y) = tiles_between(nest.at, sim.beside(nest.at));
                    assert_eq!((x.min(y), x.max(y)), (0, PODS_TILES_AWAY as usize));
                }
            }
        }
    }

    /// Nests stand on open land, so this looks from every tile of a few regions.
    #[test]
    fn on_steep_land_pods_stand_as_far_away_as_they_can() {
        let mut sim = Sim::new(1, rules(), Region::flat()).unwrap();
        let mut seen = [0; PODS_TILES_AWAY as usize + 1];
        for tile in 0..8 * REGION_SIZE * REGION_SIZE {
            let (x, tile) = (tile / REGION_SIZE.pow(2), tile % REGION_SIZE.pow(2));
            if tile == 0 {
                sim.region = Region::generate(1, RegionPos { x: x as i32, y: 0 });
            }
            let from = centre_of(tile);
            let (x, y) = tiles_between(from, sim.beside(from));
            assert!(x == 0 || y == 0, "not straight out");
            let tiles = x + y;
            seen[tiles] += 1;
            if tiles < PODS_TILES_AWAY as usize {
                for side in [(0, 1), (1, 0), (0, -1), (-1, 0)] {
                    assert_eq!(sim.walk_straight(from, side, tiles as u32 + 1), None);
                }
            }
        }
        assert!(seen[1] > 0 && seen[2] > 0 && seen[3] > 0, "{seen:?}");
    }

    fn tiles_between(from: Point, to: Point) -> (usize, usize) {
        let (from, to) = (tile_of(from), tile_of(to));
        (from.x.abs_diff(to.x), from.y.abs_diff(to.y))
    }

    #[test]
    fn of_two_sides_as_near_to_the_pad_pods_take_the_south() {
        let mut sim = Sim::new(1, rules(), Region::flat()).unwrap();
        let nest = centre(TilePos { x: 20, y: 20 });
        sim.pad.at = centre(TilePos { x: 30, y: 30 });
        assert_eq!(tile_of(sim.beside(nest)), TilePos { x: 20, y: 23 });
    }
}
