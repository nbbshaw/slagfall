//! Crews: where they walk and what they do when they get there.

mod rules;

use serde::{Deserialize, Serialize};

pub use rules::{CrewRules, CrewStart};

use crate::falls::Zone;
use crate::pad::Pad;
use crate::paths::{Fast, Line, PathMap, tile_of};
use crate::point::Point;
use crate::save::{ensure, is_on_map};
use crate::shields::Toll;
use crate::sim::Sim;
use crate::trucks::TruckRules;
use crate::walls::Rest;
use crate::{
    Corner, CrewView, EventKind, FinishedReason, Food, Phase, RefusedReason, Rules,
    STEPS_PER_SECOND, SavedReason, TaskKind,
};

/// Raise this when what a save holds of this feature changes shape or meaning.
pub(crate) const VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) enum Task {
    Idle,
    Move,
    /// On the way to fight an enemy at the pad, without an order.
    Defend,
    Shelter,
    Gather {
        pile: u32,
    },
    RepairPad,
    RepairShield {
        shield: u32,
    },
    RepairBuilding {
        building: u32,
    },
    /// On the way to a crew that is down.
    Fetch {
        crew: u32,
    },
    /// Bringing that crew home.
    Carry {
        crew: u32,
    },
    RepairBelt {
        belt: u32,
    },
    RepairRoad {
        tile: usize,
    },
    BreakSite {
        site: u32,
    },
    TurnSite {
        site: u32,
    },
    BreakNest {
        nest: u32,
    },
    BreakPods,
    TakeTruck {
        truck: u32,
        /// What the crew goes back to with the truck.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        job: Option<Job>,
    },
    RepairTruck {
        truck: u32,
    },
    RepairMender {
        mender: u32,
    },
    /// `None` is the landing pad.
    FetchCharge {
        building: Option<u32>,
    },
    BuildMemorial {
        memorial: u32,
    },
    RaiseWall {
        side: u32,
        may_trap: bool,
    },
    /// Take a load to the pad, and then go back to this pile.
    Deliver {
        then: Option<u32>,
    },
    SetUpGun {
        building: u32,
    },
    /// To take it to this place, which is where its middle will be.
    PackGun {
        building: u32,
        to: Point,
    },
    /// On the way with it, and then setting it up.
    CarryGun {
        building: u32,
    },
    /// Where it goes is the crew's target.
    LayMine,
    DigUpMine {
        mine: u32,
    },
}

/// Work that fetching a truck is a step of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) enum Job {
    Gather { pile: u32 },
    BringHome,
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
    /// The straight lines from `set_off_from` to `target`, by where each one ends. Empty when the
    /// crew is there. Worked out again from those two and the roads, so it is not part of the
    /// state.
    #[serde(skip)]
    route: Vec<Line>,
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
            route: Vec::new(),
        }
    }

    fn set_off(&mut self, target: Point, route: Vec<Line>, step: u32) {
        self.target = target;
        self.route = route;
        self.set_off_from = self.at;
        self.set_off_on_step = step;
        self.arrived_on_step = None;
    }

    /// How far the crew would be on open ground.
    fn travelled(&self, speed: i64, step: u32) -> i64 {
        speed * i64::from(step - self.set_off_on_step) / i64::from(STEPS_PER_SECOND)
    }

    /// Where the crew is, given how far it would be on open ground, and which line of its route it
    /// is on.
    fn along_route(&self, mut travelled: i64) -> (Point, usize) {
        let mut start = self.set_off_from;
        for (index, &line) in self.route.iter().enumerate() {
            let along = travelled * i64::from(line.percent) / 100;
            if along < start.distance(line.end) {
                return (start.towards(line.end, along), index);
            }
            travelled -= line.cost(start);
            start = line.end;
        }
        (self.target, self.route.len())
    }

    pub(crate) fn is_sheltered(&self) -> bool {
        self.task == Task::Shelter && self.arrived_on_step.is_some()
    }

    pub(crate) fn stop(&mut self, step: u32) {
        self.task = Task::Idle;
        self.target = self.at;
        self.route.clear();
        self.arrived_on_step = Some(step);
    }
}

/// `home` gives the ways to the pad, if crews go round obstacles. One that could not walk to the
/// pad from its place starts on the pad instead.
pub(crate) fn starting_crews(rules: &Rules, pad: &Pad, home: Option<&PathMap>) -> Vec<Crew> {
    let crew = |(id, start): (u32, &CrewStart)| {
        let place = pad.offset(start.x, start.y);
        let has_way = home.is_none_or(|home| home.distance(tile_of(place)).is_some());
        let at = if has_way { place } else { pad.at };
        Crew::new(id, at, rules.crews.health)
    };
    (1..).zip(&rules.crews.start).map(crew).collect()
}

impl Task {
    /// The work that goes on once the crew has a truck.
    pub(crate) fn job(self) -> Option<Job> {
        match self {
            Self::Gather { pile } | Self::Deliver { then: Some(pile) } => {
                Some(Job::Gather { pile })
            }
            Self::Deliver { then: None } => Some(Job::BringHome),
            Self::TakeTruck { job, .. } => job,
            _ => None,
        }
    }

    pub(crate) fn kind(self) -> TaskKind {
        match self {
            Self::Idle => TaskKind::Idle,
            Self::Move => TaskKind::Move,
            Self::Defend => TaskKind::Defend,
            Self::Shelter => TaskKind::Shelter,
            Self::Gather { .. } => TaskKind::Gather,
            Self::RepairPad => TaskKind::RepairPad,
            Self::RepairShield { .. } => TaskKind::RepairShield,
            Self::RepairBuilding { .. } => TaskKind::RepairBuilding,
            Self::Fetch { .. } => TaskKind::Fetch,
            Self::Carry { .. } => TaskKind::Carry,
            Self::BreakSite { .. } => TaskKind::BreakSite,
            Self::TurnSite { .. } => TaskKind::TurnSite,
            Self::RepairBelt { .. } => TaskKind::RepairBelt,
            Self::RaiseWall { .. } => TaskKind::RaiseWall,
            Self::RepairRoad { .. } => TaskKind::RepairRoad,
            Self::BreakNest { .. } => TaskKind::BreakNest,
            Self::BreakPods => TaskKind::BreakPods,
            Self::TakeTruck { .. } => TaskKind::TakeTruck,
            Self::RepairTruck { .. } => TaskKind::RepairTruck,
            Self::RepairMender { .. } => TaskKind::RepairMender,
            Self::SetUpGun { .. } => TaskKind::SetUpBuilding,
            Self::PackGun { .. } | Self::CarryGun { .. } => TaskKind::MoveBuilding,
            Self::FetchCharge { .. } => TaskKind::FetchCharge,
            Self::BuildMemorial { .. } => TaskKind::BuildMemorial,
            Self::Deliver { .. } => TaskKind::Deliver,
            Self::LayMine => TaskKind::LayMine,
            Self::DigUpMine { .. } => TaskKind::DigUpMine,
        }
    }

    /// Building and repairs, which a specialist does faster or more slowly.
    pub(crate) fn is_building(self) -> bool {
        match self {
            Self::RepairPad
            | Self::RepairShield { .. }
            | Self::RepairBuilding { .. }
            | Self::RepairBelt { .. }
            | Self::RepairRoad { .. }
            | Self::RepairTruck { .. }
            | Self::RepairMender { .. }
            | Self::BuildMemorial { .. }
            | Self::RaiseWall { .. }
            | Self::SetUpGun { .. }
            | Self::PackGun { .. }
            | Self::CarryGun { .. }
            | Self::LayMine
            | Self::DigUpMine { .. } => true,
            Self::Idle
            | Self::Move
            | Self::Defend
            | Self::Shelter
            | Self::Gather { .. }
            | Self::Fetch { .. }
            | Self::Carry { .. }
            | Self::BreakSite { .. }
            | Self::TurnSite { .. }
            | Self::BreakNest { .. }
            | Self::BreakPods
            | Self::TakeTruck { .. }
            | Self::FetchCharge { .. }
            | Self::Deliver { .. } => false,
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
        let index = self.crews.iter().position(|crew| crew.id == id);
        let index = index.ok_or(RefusedReason::NoSuchCrew)?;
        let (task, target) = self.unload_first(index, task, target);
        let crew = &self.crews[index];
        if crew.health == 0 {
            return Err(RefusedReason::CrewDown);
        }
        if self.food(id) == Food::Resting {
            return Err(RefusedReason::CrewResting);
        }
        if self.is_leaving(id) {
            return Err(RefusedReason::CrewLeaving);
        }
        let before = crew.task;
        // The same order again must not restart the walk or the work.
        let is_new = crew.task != task || crew.target != target;
        if is_new && !self.send_crew(index, task, target) {
            return Err(RefusedReason::NoWayThere);
        }
        self.note_where_sent(index, task);
        let at = self.crews[index].at;
        self.walk_on(id);
        let Point { x, y } = target;
        self.say(EventKind::CrewOrdered {
            crew: id,
            task: task.kind(),
            x,
            y,
        });
        self.sent_out(id, at, task);
        self.note_order_in_attack(id, task);
        if before != task {
            self.put_down(id, before);
        }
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
        // It may have been there already.
        self.wait_if_just_sent(index);
        Ok(())
    }

    /// Whether there is a way. If not, nothing changes.
    pub(crate) fn send_crew(&mut self, index: usize, task: Task, target: Point) -> bool {
        let has_way = self.send_on(index, target);
        if has_way {
            self.crews[index].task = task;
        }
        has_way
    }

    /// The straight lines this crew takes from one place to another. `None` if there is no way.
    pub(crate) fn route(&self, crew: u32, from: Point, to: Point) -> Option<Vec<Line>> {
        let Some(ways) = &self.ways else {
            return Some(vec![Line::open(to)]);
        };
        let home = self.home_ways.as_ref().and_then(|home| home.to(to));
        match self.fast_for(self.driver_rules(crew)) {
            Some(fast) => ways.route_by_road(home, from, to, &fast),
            None => {
                let corners = ways.route_with(home, from, to)?;
                Some(corners.into_iter().map(Line::open).collect())
            }
        }
    }

    /// Where a crew is fast now, on foot or with a truck. `None` if it is nowhere.
    fn fast_for(&self, truck: Option<&TruckRules>) -> Option<Fast> {
        let rules = self.rules.roads.as_ref()?;
        Some(Fast {
            tiles: self.roads.as_ref()?.fast_tiles()?,
            percent: truck.map_or(rules.speed_percent, |truck| {
                truck.road_speed_percent * 100 / truck.open_speed_percent
            }),
        })
    }

    /// Works out the distances from the pad again, now that roads have changed.
    pub(crate) fn find_ways_home(&mut self) {
        let truck = self.rules.trucks.as_ref();
        let driving = truck.and_then(|truck| self.fast_for(Some(truck)));
        let speeds: Vec<Fast> = self.fast_for(None).into_iter().chain(driving).collect();
        if let (Some(ways), Some(home)) = (&self.ways, &mut self.home_ways) {
            home.use_roads(ways, &speeds);
        }
    }

    /// Roads and trucks make a way quicker, but they never open one.
    pub(crate) fn is_way(&self, from: Point, to: Point) -> bool {
        let ways = self.ways.as_ref();
        ways.is_none_or(|ways| ways.route(from, to).is_some())
    }

    /// For when roads have changed. A crew on its way looks for a quick way from where it is now.
    /// If it is off the middle of a tile, that can cost it up to about half a second. Doing this
    /// every time keeps its route one that can be worked out again when the run is loaded.
    pub(crate) fn set_off_again(&mut self) {
        self.find_ways_home();
        for index in 0..self.crews.len() {
            self.find_new_way(index);
        }
    }

    /// The same for one crew. Does nothing if it is not on its way.
    pub(crate) fn find_new_way(&mut self, index: usize) {
        let crew = &self.crews[index];
        if crew.arrived_on_step.is_none() && !self.send_on(index, crew.target) {
            self.finish(index, FinishedReason::NoWayThere);
        }
    }

    /// For a run that was just loaded.
    pub(crate) fn find_saved_routes(&mut self) -> Result<(), String> {
        for index in 0..self.crews.len() {
            let crew = &self.crews[index];
            if crew.arrived_on_step.is_none() {
                let route = self.route(crew.id, crew.set_off_from, crew.target);
                ensure(route.is_some(), "where a crew is going")?;
                self.crews[index].route = route.unwrap_or_default();
            }
        }
        Ok(())
    }

    /// How far this crew gets in a second on open ground. A driver is not slowed by whom it
    /// carries, and a suit makes no truck faster or slower. Who drives changes only while a crew stands still or as it sets off again, so
    /// this holds for a whole walk.
    pub(crate) fn open_speed(&self, index: usize) -> i64 {
        let crew = &self.crews[index];
        let Some(truck) = self.driver_rules(crew.id) else {
            return self.walking_speed(crew.id, crew.task);
        };
        let speed = i64::from(self.rules.crews.speed_per_second);
        speed * i64::from(truck.open_speed_percent) / 100
    }

    pub(crate) fn move_crews(&mut self) {
        for index in 0..self.crews.len() {
            let speed = self.speed_now(index);
            let crew = &mut self.crews[index];
            if crew.arrived_on_step.is_none() {
                let travelled = crew.travelled(speed, self.clock.step);
                (crew.at, _) = crew.along_route(travelled);
            }
        }
        self.move_trucks();
        self.arrivals();
    }

    /// Where this crew will be after so many steps if nobody tells it anything else.
    pub(crate) fn place_after(&self, index: usize, steps: u32) -> Point {
        let crew = &self.crews[index];
        if crew.arrived_on_step.is_some() {
            return crew.at;
        }
        let travelled = crew.travelled(self.speed_now(index), self.clock.step);
        let more = self.length_in(index, steps);
        crew.along_route(travelled + more).0
    }

    pub(crate) fn arrivals(&mut self) {
        for index in 0..self.crews.len() {
            let crew = &mut self.crews[index];
            if crew.arrived_on_step.is_some() || crew.at != crew.target {
                continue;
            }
            crew.arrived_on_step = Some(self.clock.step);
            crew.route.clear();
            let event = EventKind::CrewArrived {
                crew: crew.id,
                task: crew.task.kind(),
                x: crew.at.x,
                y: crew.at.y,
            };
            let task = crew.task;
            if matches!(task, Task::Move | Task::Defend | Task::TakeTruck { .. }) {
                crew.task = Task::Idle;
            }
            self.say(event);
            self.unload(index, task);
            if let Task::TakeTruck { truck, job } = task {
                self.get_in(index, truck, job);
            } else if task == Task::Move {
                self.crew_takes_post(index);
            }
        }
    }

    /// Crews work once a second, counted from when each one arrived. A hungry one needs longer for
    /// the same work, and a specialist more or less time for building.
    pub(crate) fn work(&mut self) {
        for index in 0..self.crews.len() {
            if self.stop_filling_up_in_time(index) {
                continue;
            }
            let crew = &self.crews[index];
            let task = crew.task;
            if let Task::Gather { pile } = task
                && !self.salvage.piles.iter().any(|other| other.id == pile)
            {
                self.stop_or_carry_home(index, None);
                continue;
            }
            if let Task::RepairRoad { tile } = task
                && !self.is_road_cut(tile)
            {
                self.next_road_repair(index);
                continue;
            }
            if let Task::BreakSite { .. } | Task::TurnSite { .. } = task
                && !self.still_works_on_site(index)
            {
                continue;
            }
            if let Task::BreakNest { .. } | Task::BreakPods = task
                && !self.still_works_at_hive(index)
            {
                continue;
            }
            let Some(second) = self.second_of_work(index) else {
                continue;
            };
            match task {
                Task::Idle
                | Task::Move
                | Task::Defend
                | Task::Fetch { .. }
                | Task::Carry { .. }
                | Task::TakeTruck { .. }
                | Task::FetchCharge { .. }
                | Task::Deliver { .. } => {}
                Task::Shelter => self.heal(index),
                Task::Gather { pile } => self.gather(index, pile, second),
                Task::RepairPad
                | Task::RepairShield { .. }
                | Task::RepairBuilding { .. }
                | Task::RepairTruck { .. }
                | Task::RepairMender { .. } => {
                    self.repair(index, task);
                }
                Task::BreakSite { site } | Task::TurnSite { site } => {
                    self.work_on_site(index, site, second);
                }
                Task::RepairBelt { belt } => {
                    self.mend_belt(index, belt, second);
                }
                Task::RaiseWall { side, may_trap } => self.raise_wall(index, side, may_trap),
                Task::RepairRoad { tile } => self.mend_road(index, tile),
                Task::BreakNest { nest } => self.work_on_nest(index, nest),
                Task::BreakPods => self.work_on_pods(index),
                Task::SetUpGun { .. } | Task::PackGun { .. } | Task::CarryGun { .. } => {
                    self.work_on_gun(index, task);
                }
                Task::BuildMemorial { memorial } => self.build_memorial(index, memorial),
                Task::LayMine => self.lay_mine(index, second),
                Task::DigUpMine { mine } => self.dig_up_mine(index, mine, second),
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

    fn repair(&mut self, index: usize, task: Task) {
        let rate = self.rules.crews.repair_per_second;
        let crew = self.crews[index].id;
        let find = |shield: u32| self.shields.iter().position(|other| other.id == shield);
        let shield = match task {
            Task::RepairShield { shield } => find(shield),
            _ => None,
        };
        let (health, full) = match (task, shield) {
            (Task::RepairBuilding { building }, _) => self.building_health(building),
            (Task::RepairTruck { truck }, _) => self.truck_health(truck),
            (Task::RepairMender { mender }, _) => self.mender_health(mender),
            (_, Some(shield)) => (self.shields[shield].health, self.rules.shields.health),
            (_, None) => (self.pad.health, self.rules.pad.health),
        };
        if health == full {
            self.finish(index, FinishedReason::Repaired);
            return;
        }
        let price = self.rules.crews.repair_metal_per_second;
        if self.salvage.metal < price {
            self.finish(index, FinishedReason::NoMetal);
            return;
        }
        self.salvage.metal -= price;
        let health = (health + rate).min(full);
        if let Task::RepairBuilding { building } = task {
            self.building_repaired(building, crew, health);
        } else if let Task::RepairTruck { truck } = task {
            self.truck_repaired(truck, crew, health);
        } else if let Task::RepairMender { mender } = task {
            self.mender_repaired(mender, crew, health);
        } else if let Some(shield) = shield {
            let shield = &mut self.shields[shield];
            shield.health = health;
            let event = EventKind::ShieldRepaired {
                shield: shield.id,
                crew,
                x: shield.at.x,
                y: shield.at.y,
                health,
            };
            self.say(event);
        } else {
            self.pad.health = health;
            self.say(EventKind::PadRepaired {
                crew,
                x: self.pad.at.x,
                y: self.pad.at.y,
                health,
            });
        }
        if health == full {
            self.finish(index, FinishedReason::Repaired);
            // It flies off, and may come down somewhere else before the others get there.
            if let Task::RepairMender { .. } = task {
                self.end_tasks(task, FinishedReason::Repaired);
            }
        }
    }

    /// Stops every crew with this task, because what it was for is gone.
    pub(crate) fn end_tasks(&mut self, task: Task, reason: FinishedReason) {
        for index in 0..self.crews.len() {
            if self.crews[index].task == task {
                self.finish(index, reason);
            }
        }
    }

    pub(crate) fn finish(&mut self, index: usize, reason: FinishedReason) {
        self.halt(index, reason);
        let slag_is_near = matches!(self.clock.phase, Phase::Warning | Phase::Fall);
        if slag_is_near {
            self.seek_shelter(index);
        }
    }

    /// The same, but it stays where it is.
    pub(crate) fn halt(&mut self, index: usize, reason: FinishedReason) {
        self.crew_leaves_post(self.crews[index].id);
        let crew = &mut self.crews[index];
        crew.stop(self.clock.step);
        let event = EventKind::CrewFinished {
            crew: crew.id,
            reason,
            x: crew.at.x,
            y: crew.at.y,
        };
        self.say(event);
        // It may have been stopped on its way, just as it came to the pad.
        self.unload(index, Task::Idle);
    }

    /// As a warning begins, crews that wait outside for an order go to the shelter. The player
    /// can still send them out again.
    pub(crate) fn shelter_idle_crews(&mut self) {
        self.end_defence();
        // First, so that the audit knows who stays out only for a while.
        for index in 0..self.crews.len() {
            self.wait_for_watcher(index);
        }
        for index in 0..self.crews.len() {
            let crew = &self.crews[index];
            if crew.health > 0 && crew.task == Task::Idle && !self.waits_for_watcher(index) {
                self.seek_shelter(index);
            }
        }
    }

    pub(crate) fn shelters_alone(&self) -> bool {
        let rule = self.rules.crews.shelter_after_work;
        self.shelter_alone.unwrap_or(rule)
    }

    /// A crew with nothing left to do does not wait in the open for slag, unless the player wants
    /// that or it cannot get to the pad.
    pub(crate) fn seek_shelter(&mut self, index: usize) {
        // Grief does not ask whether the player wants that.
        let wanted = self.shelters_alone() || self.grieves(self.crews[index].id);
        let in_site = self.site_around(&self.crews[index]).is_some();
        // Only the player's own order may lose them the audit.
        if !wanted || in_site || self.audit_needs_outside(index) {
            return;
        }
        self.go_to_shelter(index);
    }

    /// Without an order. It stays where it is if there is no way.
    pub(crate) fn go_to_shelter(&mut self, index: usize) {
        let Point { x, y } = self.pad.at;
        if self.send_on(index, self.pad.at) {
            let crew = &mut self.crews[index];
            crew.task = Task::Shelter;
            let crew = crew.id;
            self.say(EventKind::CrewSeeksShelter { crew, x, y });
            self.arrivals();
        }
    }

    /// If every crew is down and there is not enough to treat even one, the first comes back
    /// free, so there is always a way out. Only during calm, like treatment. One that is leaving
    /// takes no orders, so it is no help.
    pub(crate) fn rescue_if_stuck(&mut self) {
        let mut crews = self.crews.iter().filter(|crew| !self.is_leaving(crew.id));
        if self.clock.phase == Phase::Calm
            && crews.all(|crew| {
                crew.health == 0 && self.salvage.rare_metal < self.treatment_price(crew.id)
            })
        {
            self.bring_back(0, 0);
        }
    }

    /// As calm begins, crews that are down wait for treatment.
    pub(crate) fn care_for_crews(&mut self) {
        self.calm_finds_home();
        // Free help comes first, so the first aid course never costs the player any.
        self.rescue_if_stuck();
        self.first_aid();
        for index in 0..self.crews.len() {
            self.ask_for_treatment(index);
        }
    }

    pub(crate) fn ask_for_treatment(&mut self, index: usize) {
        let crew = &self.crews[index];
        if crew.health > 0 {
            return;
        }
        let event = EventKind::CrewAwaitsTreatment {
            crew: crew.id,
            x: crew.at.x,
            y: crew.at.y,
            rare_metal_cost: self.treatment_price(crew.id),
        };
        self.say(event);
    }

    pub(crate) fn treat(&mut self, id: u32) -> Result<(), RefusedReason> {
        let index = self.crews.iter().position(|crew| crew.id == id);
        let index = index.ok_or(RefusedReason::NoSuchCrew)?;
        if self.crews[index].health > 0 {
            return Err(RefusedReason::CrewNotDown);
        }
        if self.clock.phase != Phase::Calm {
            return Err(RefusedReason::NotCalm);
        }
        let price = self.treatment_price(id);
        if self.salvage.rare_metal < price {
            return Err(RefusedReason::NotEnoughRareMetal);
        }
        self.salvage.rare_metal -= price;
        self.bring_back(index, price);
        Ok(())
    }

    fn bring_back(&mut self, index: usize, rare_metal_paid: u32) {
        let crew = &mut self.crews[index];
        crew.health = self.rules.crews.health;
        crew.at = self.pad.at;
        crew.stop(self.clock.step);
        let event = EventKind::CrewRecovered {
            crew: crew.id,
            x: self.pad.at.x,
            y: self.pad.at.y,
            rare_metal_paid,
        };
        let id = crew.id;
        self.say(event);
        self.no_longer_down(id);
    }

    /// Crews on their way to a shield that has moved follow it, if they can get there.
    pub(crate) fn follow_shield(&mut self, id: u32, to: Point) {
        for index in 0..self.crews.len() {
            let follows = self.crews[index].task == Task::RepairShield { shield: id };
            if follows && !self.send_on(index, to) {
                self.finish(index, FinishedReason::NoWayThere);
            }
        }
    }

    /// Sends a crew to another place in the middle of its task. If there is no way, says so and
    /// changes nothing.
    pub(crate) fn send_on(&mut self, index: usize, to: Point) -> bool {
        let crew = &self.crews[index];
        let route = self.route(crew.id, crew.at, to);
        let has_way = route.is_some();
        if let Some(route) = route {
            self.crews[index].set_off(to, route, self.clock.step);
        }
        has_way
    }

    pub(crate) fn hurt_crews(&mut self, zone: &Zone, toll: &mut Toll) {
        let blast = zone.size as i32 * self.rules.falls.blast_radius_per_size;
        for index in 0..self.crews.len() {
            let crew = &self.crews[index];
            if !crew.at.within(blast, zone.lands_at) {
                continue;
            }
            let (id, at) = (crew.id, crew.at);
            if crew.health == 0 {
                self.hit_lying(id, at, zone, toll);
                continue;
            }
            let is_sheltered = crew.is_sheltered() || self.sheltered_in_site(crew, zone);
            let rest = if is_sheltered {
                Rest::WHOLE
            } else {
                self.past_wall(zone, at, toll)
            };
            let safe = if is_sheltered {
                Ok((SavedReason::Shelter, None))
            } else if rest.is_nothing() {
                Ok((SavedReason::Wall, None))
            } else {
                self.stop_blast(zone, at, toll)
                    .map(|shield| (SavedReason::Shield, Some(shield)))
            };
            let (cover, shield) = match safe {
                Ok((reason, shield)) => {
                    self.say(EventKind::CrewSaved {
                        crew: id,
                        reason,
                        shield,
                        zone: zone.id,
                        x: at.x,
                        y: at.y,
                        size: toll.size,
                    });
                    continue;
                }
                Err(why) => why,
            };
            let damage = zone.size * self.crew_damage_per_size(id);
            let crew = &mut self.crews[index];
            let damage = rest.of(damage).min(crew.health);
            crew.health -= damage;
            let task = crew.task;
            let down = crew.health == 0;
            if crew.health == 0 {
                crew.stop(self.clock.step);
            }
            let event = EventKind::CrewHurt {
                crew: crew.id,
                zone: zone.id,
                x: crew.at.x,
                y: crew.at.y,
                size: toll.size,
                damage,
                health: crew.health,
                cover,
                shield,
            };
            self.say(event);
            if down {
                self.put_down(id, task);
                self.drop_load(index);
                self.get_out(id);
            }
        }
    }

    pub(crate) fn crew_views(&self) -> Vec<CrewView> {
        let route = |index: usize, crew: &Crew| {
            if self.ways.is_none() || crew.arrived_on_step.is_some() {
                return Vec::new();
            }
            let speed = self.speed_now(index);
            let (_, line) = crew.along_route(crew.travelled(speed, self.clock.step));
            let ahead = crew.route[line..].iter();
            ahead
                .map(|line| line.end)
                .map(|Point { x, y }| Corner { x, y })
                .collect()
        };
        let hired = |crew: &Crew| self.is_hired(crew.id);
        let view = |(index, crew): (usize, &Crew)| CrewView {
            id: crew.id,
            name: self.crew_name(crew.id),
            x: crew.at.x,
            y: crew.at.y,
            target_x: crew.target.x,
            target_y: crew.target.y,
            route: route(index, crew),
            task: crew.task.kind(),
            can_be_treated: crew.health == 0 && self.clock.phase == Phase::Calm,
            health: crew.health,
            max_health: self.rules.crews.health,
            home: self.fetching.as_ref().map(|_| self.is_home(crew.id)),
            treatment_cost: self
                .fetching
                .as_ref()
                .map(|_| self.treatment_price(crew.id)),
            in_danger: self.loss.as_ref().map(|_| self.is_in_danger(crew.id)),
            load: self.load_view(index),
            food: hired(crew).then(|| self.food(crew.id)),
            food_runs_out: hired(crew).then(|| self.runs_out_for(crew.id)),
            specialist: self.specialist(crew.id),
            relief: self.relief_stage(crew.id),
        };
        self.crews.iter().enumerate().map(view).collect()
    }

    pub(crate) fn check_saved_crews(&self) -> Result<(), String> {
        let rules = &self.rules.crews;
        ensure(self.crews.len() == self.crew_count(), "the number of crews")?;
        // Relief crews that have left leave gaps, and nobody else does.
        let gone = self.relief_gone();
        let ever = self.crews.len() + gone.clone().count();
        let ids = (1..=ever as u32).filter(|&id| !gone.clone().any(|other| other == id));
        ensure(
            ids.eq(self.crews.iter().map(|crew| crew.id)),
            "the numbers of the crews",
        )?;
        for (index, crew) in self.crews.iter().enumerate() {
            let task_fits = match crew.task {
                Task::Idle => crew.arrived_on_step.is_some(),
                Task::Move | Task::Defend => crew.arrived_on_step.is_none(),
                Task::Shelter | Task::RepairPad => crew.target == self.pad.at,
                // Another crew may have just emptied the pile. This one notices a step later.
                Task::Gather { pile } => self.had_pile(pile),
                Task::RepairShield { shield } => self
                    .shields
                    .iter()
                    .any(|other| other.id == shield && other.at == crew.target),
                Task::RepairBuilding { building } => self.building_stands_at(building, crew.target),
                // Their features check these themselves.
                Task::Fetch { .. } | Task::BuildMemorial { .. } => true,
                Task::Carry { .. } => crew.target == self.pad.at,
                Task::BreakSite { site } | Task::TurnSite { site } => {
                    self.site_stands_at(site, crew.target)
                }
                Task::RepairBelt { belt } => self.belt_goes_over(belt, crew.target),
                Task::RaiseWall { side, .. } => self.is_at_wall(side, crew.target),
                Task::RepairRoad { tile } => self.has_road_at(tile, crew.target),
                Task::BreakNest { nest } => self.nest_stands_at(nest, crew.target),
                Task::BreakPods => self.pods_stand_at(crew.target),
                Task::TakeTruck { truck, job } => {
                    let had_pile = |job| match job {
                        Job::Gather { pile } => self.had_pile(pile),
                        Job::BringHome => true,
                    };
                    crew.arrived_on_step.is_none()
                        && self.can_be_taking(truck, crew.target)
                        && job.is_none_or(had_pile)
                }
                Task::RepairTruck { truck } => self.can_be_repairing(truck, crew.id, crew.target),
                Task::RepairMender { mender } => self.mender_lies_at(mender, crew.target),
                Task::SetUpGun { .. } | Task::PackGun { .. } | Task::CarryGun { .. } => {
                    self.gun_work_fits(crew.task, crew.target)
                }
                Task::FetchCharge { building } => {
                    self.place_of_charges(building) == Ok(crew.target)
                }
                Task::LayMine => self.rules.mines.is_some(),
                Task::DigUpMine { mine } => self.has_mine_at(mine, crew.target),
                Task::Deliver { then } => {
                    crew.arrived_on_step.is_none()
                        && crew.target == self.pad.at
                        && self.can_be_delivering(index)
                        && then.is_none_or(|pile| self.had_pile(pile))
                }
            };
            let there = crew
                .arrived_on_step
                .is_none_or(|step| step <= self.clock.step && crew.at == crew.target);
            ensure(
                is_on_map(crew.at)
                    && is_on_map(crew.target)
                    && is_on_map(crew.set_off_from)
                    && crew.health <= rules.health
                    && (crew.health > 0 || crew.task == Task::Idle)
                    && crew.set_off_on_step <= self.clock.step
                    && there
                    && task_fits,
                "a crew",
            )?;
        }
        Ok(())
    }
}
