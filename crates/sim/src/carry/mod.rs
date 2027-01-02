//! Carrying: metal counts only once a crew has brought it to the landing pad.

mod fill_up;
mod messages;
mod rules;
#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

pub use messages::{CarryEvent, LoadView};
pub use rules::CarryRules;

use self::fill_up::SentTo;
use crate::crews::Task;
use crate::point::Point;
use crate::salvage::Pile;
use crate::save::ensure;
use crate::sim::Sim;
use crate::{EventKind, FinishedReason, Phase, Rules, STEPS_PER_SECOND};

/// Raise this when what a save holds of this feature changes shape.
pub(crate) const VERSION: u32 = 1;

/// What one crew holds. Rare metal does not cool once it is cut from the slag.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Load {
    metal: u32,
    rare_metal: u32,
    /// Only kept while trucks fill up by themselves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    sent_to: Option<SentTo>,
}

impl Load {
    fn total(self) -> u32 {
        self.metal + self.rare_metal
    }
}

/// One load for each crew, or `None` if metal counts as soon as it is gathered.
pub(crate) fn empty_loads(rules: &Rules) -> Option<Vec<Load>> {
    let crews = rules.crews.start.len();
    rules.carry.as_ref().map(|_| vec![Load::default(); crews])
}

impl Sim {
    /// The rules, once metal has to be carried. That never stops again during a run.
    fn carry_rules(&self) -> Option<&CarryRules> {
        let carry = self.rules.carry.as_ref()?;
        (self.clock.fall >= carry.from_fall).then_some(carry)
    }

    /// Whether metal has to be brought home now before it counts.
    pub(crate) fn must_carry(&self) -> bool {
        self.carry_rules().is_some()
    }

    /// As a calm begins.
    pub(crate) fn start_carrying(&mut self) {
        if self
            .carry_rules()
            .is_some_and(|carry| carry.from_fall == self.clock.fall)
        {
            self.tell_load(CarryEvent::CarryingStarted);
        }
    }

    /// A new crew carries nothing.
    pub(crate) fn add_load(&mut self) {
        if let Some(loads) = &mut self.loads {
            loads.push(Load::default());
        }
    }

    /// For a crew that leaves for good. Its load must be empty.
    pub(crate) fn remove_load(&mut self, index: usize) {
        if let Some(loads) = &mut self.loads {
            loads.remove(index);
        }
    }

    fn load_of(&self, index: usize) -> Load {
        let loads = self.loads.as_ref();
        loads.map_or(Load::default(), |loads| loads[index])
    }

    fn take_load(&mut self, index: usize) -> Load {
        let load = self.load_of(index);
        if let Some(loads) = &mut self.loads {
            loads[index].metal = 0;
            loads[index].rare_metal = 0;
        }
        load
    }

    /// The most this crew can carry, with the truck it drives.
    fn most_load(&self, index: usize) -> u32 {
        match self.carry_rules() {
            Some(carry) if self.driver_rules(self.crews[index].id).is_some() => carry.truck_load,
            Some(carry) => carry.load,
            None => u32::MAX,
        }
    }

    /// How much more this crew can pick up.
    pub(crate) fn room(&self, index: usize) -> u32 {
        let most = self.most_load(index);
        most.saturating_sub(self.load_of(index).total())
    }

    /// A load changes only while a crew stands still, and getting out of a truck starts a new
    /// walk, so this holds for a whole walk. A rally comes on top: see [`Sim::speed_now`].
    pub(crate) fn loaded_speed(&self, index: usize) -> i64 {
        let speed = self.open_speed(index);
        let Some(carry) = self.carry_rules() else {
            return speed;
        };
        if self.driver_rules(self.crews[index].id).is_some() {
            return speed;
        }
        let slower = (100 - carry.loaded_speed_percent) * self.load_of(index).total() / carry.load;
        (speed * i64::from(100 - slower) / 100).max(1)
    }

    /// A full crew sent to a pile unloads first. One already doing that carries on.
    pub(crate) fn unload_first(&self, index: usize, task: Task, target: Point) -> (Task, Point) {
        if let Task::Gather { pile } = task {
            let then = Task::Deliver { then: Some(pile) };
            if self.room(index) == 0 || self.crews[index].task == then {
                return (then, self.pad.at);
            }
        }
        (task, target)
    }

    /// Puts what was gathered in the crew's load, or straight in the stores without this rule.
    pub(crate) fn pick_up(&mut self, index: usize, metal: u32, rare_metal: u32) {
        let carries = self.carry_rules().is_some();
        if carries && let Some(loads) = &mut self.loads {
            loads[index].metal += metal;
            loads[index].rare_metal += rare_metal;
        } else {
            self.store(metal, rare_metal);
        }
    }

    fn store(&mut self, metal: u32, rare_metal: u32) {
        self.salvage.metal += metal;
        self.salvage.rare_metal += rare_metal;
        self.salvage.rare_metal_gathered += rare_metal;
    }

    /// After gathering, or once the pile is gone: a crew with a full load or nothing left to
    /// gather takes home what it has, or fills up its truck first.
    pub(crate) fn stop_or_carry_home(&mut self, index: usize, pile: Option<u32>) {
        let load = self.load_of(index);
        if load.total() == 0 || (pile.is_some() && self.room(index) > 0) {
            if pile.is_none() {
                self.finish(index, FinishedReason::PileEmpty);
            }
            return;
        }
        if pile.is_none() && self.fill_up(index) {
            return;
        }
        // It does not come back to a pile that it was not sent to.
        let pile = pile.filter(|_| self.fills_up_at(index).is_none());
        self.carry_home(index, pile);
    }

    /// Sends a crew home with its load, and then back to this pile.
    fn carry_home(&mut self, index: usize, pile: Option<u32>) {
        let load = self.load_of(index);
        if !self.send_crew(index, Task::Deliver { then: pile }, self.pad.at) {
            self.finish(index, FinishedReason::NoWayThere);
            return;
        }
        let crew = &self.crews[index];
        let (crew, Point { x, y }) = (crew.id, crew.at);
        self.tell_load(CarryEvent::LoadSetOff {
            crew,
            x,
            y,
            metal: load.metal,
            rare_metal: load.rare_metal,
            back_to_pile: pile,
        });
    }

    /// How long the way is for this crew, as if it were all open ground. `None` if
    /// there is no way.
    pub(crate) fn length_to_walk(&self, index: usize, from: Point, to: Point) -> Option<i64> {
        let route = self.route(self.crews[index].id, from, to)?;
        let starts = std::iter::once(from).chain(route.iter().map(|line| line.end));
        Some(starts.zip(&route).map(|(at, line)| line.cost(at)).sum())
    }

    /// How many steps this crew takes from one place to another with what it carries now, if it
    /// sets off on step `start`, which is now or later. `None` if there is no way.
    fn steps_to_walk(&self, index: usize, from: Point, to: Point, start: u32) -> Option<u32> {
        let length = self.length_to_walk(index, from, to)?;
        Some(self.steps_for(index, length, start))
    }

    /// A vent is gone as the salvage ends, so nobody sets out for it by itself without time to
    /// get there and work for a second. Any other pile waits.
    fn is_open_for(&self, index: usize, pile: u32, at: Point) -> bool {
        if !self.is_vent(pile) {
            return true;
        }
        let now = self.clock.step;
        let there = self.steps_to_walk(index, self.crews[index].at, at, now);
        there.is_some_and(|there| {
            now.saturating_add(there).saturating_add(STEPS_PER_SECOND) < self.clock.phase_ends
        })
    }

    /// Whether a crew at the pad can walk to a pile, work there for a second and be back before
    /// something is lost by being away. Crews never set out by themselves during a fall.
    fn has_time_for(&self, index: usize, id: u32, pile: Point) -> bool {
        if self.clock.phase == Phase::Fall || !self.is_open_for(index, id, pile) {
            return false;
        }
        if !self.must_be_home() {
            return true;
        }
        let Some(length) = self.length_to_walk(index, self.pad.at, pile) else {
            return false;
        };
        // Each walk on its own, because a rally can end between them.
        let walk = |start: u32| start + self.steps_for(index, length, start) + STEPS_PER_SECOND;
        walk(walk(self.clock.step)) <= self.clock.phase_ends
    }

    /// The same for a crew that is somewhere else. In calm it has all the time it wants, because
    /// the player sees when it must leave.
    fn can_work_and_be_back(&self, index: usize, id: u32, pile: Point) -> bool {
        if self.clock.phase == Phase::Fall || !self.is_open_for(index, id, pile) {
            return false;
        }
        let left = self.clock.phase_ends - self.clock.step;
        !self.must_be_home() || self.trip(index, pile).is_some_and(|trip| trip <= left)
    }

    /// How many steps a crew needs to go to a pile, work there for a second and go home.
    fn trip(&self, index: usize, pile: Point) -> Option<u32> {
        let now = self.clock.step;
        let there = self.steps_to_walk(index, self.crews[index].at, pile, now)?;
        let until_done = there.saturating_add(STEPS_PER_SECOND);
        // A rally can end before the way home.
        let leaves = now.saturating_add(until_done);
        let home = self.steps_to_walk(index, pile, self.pad.at, leaves)?;
        Some(until_done.saturating_add(home))
    }

    /// The pile a crew goes back to after an errand, if it is still there and there is time.
    pub(crate) fn pile_to_return_to(&self, index: usize, pile: u32) -> Option<(u32, Point)> {
        let mut piles = self.salvage.piles.iter();
        let at = piles.find(|other| other.id == pile)?.at;
        self.can_work_and_be_back(index, pile, at)
            .then_some((pile, at))
    }

    /// Whether something is lost by not being on the pad when this phase ends: a crew in a
    /// warning, and a load in the last salvage.
    fn must_be_home(&self) -> bool {
        match self.clock.phase {
            Phase::Warning => true,
            Phase::Salvage => self.clock.fall == self.last_fall(),
            Phase::Calm | Phase::Fall => false,
        }
    }

    /// Any crew that stops on the pad unloads there, whatever it was sent for. One that has
    /// more to fetch goes back, or takes shelter if there is no time for that.
    pub(crate) fn unload(&mut self, index: usize, task: Task) {
        let (crew, at) = (self.crews[index].id, self.crews[index].at);
        if self.load_of(index).total() == 0 || !self.pad.at.within(self.rules.pad.radius, at) {
            return;
        }
        let load = self.take_load(index);
        self.store(load.metal, load.rare_metal);
        let more = match task {
            Task::Deliver { then: Some(pile) } => {
                let mut piles = self.salvage.piles.iter();
                piles.find(|other| other.id == pile)
            }
            _ => None,
        };
        let more = more.map(|pile| (pile.id, pile.at));
        let back_to = more.filter(|&(id, at)| self.has_time_for(index, id, at));
        self.tell_load(CarryEvent::LoadDelivered {
            crew,
            x: at.x,
            y: at.y,
            metal: load.metal,
            rare_metal: load.rare_metal,
            back_to_pile: back_to.map(|(pile, _)| pile),
        });
        if let Some((pile, at)) = back_to {
            if !self.send_crew(index, Task::Gather { pile }, at) {
                self.finish(index, FinishedReason::NoWayThere);
            }
        } else if more.is_some() {
            self.send_crew(index, Task::Shelter, self.pad.at);
            self.arrivals();
        } else if matches!(task, Task::Deliver { .. }) {
            self.finish(index, FinishedReason::PileEmpty);
        }
    }

    /// Leaves the whole load on the ground. It is not lost, and does not cool. A crew that was
    /// taking it home has nothing left to do.
    pub(crate) fn drop_load(&mut self, index: usize) {
        let load = self.take_load(index);
        self.leave_on_ground(index, load);
    }

    /// For a crew that has just left its truck: it keeps what it can carry on foot, and rare
    /// metal before the rest.
    pub(crate) fn drop_what_is_too_much(&mut self, index: usize) {
        let most = self.most_load(index);
        let Some(loads) = &mut self.loads else {
            return;
        };
        let load = &mut loads[index];
        let mut rest = *load;
        load.rare_metal = load.rare_metal.min(most);
        load.metal = load.metal.min(most - load.rare_metal);
        rest.rare_metal -= load.rare_metal;
        rest.metal -= load.metal;
        self.leave_on_ground(index, rest);
    }

    fn leave_on_ground(&mut self, index: usize, load: Load) {
        if load.total() == 0 {
            return;
        }
        let (crew, at) = (self.crews[index].id, self.crews[index].at);
        let pile = self.salvage.add_pile(Pile {
            id: 0,
            at,
            size: 0,
            metal: load.metal,
            rare_metal: load.rare_metal,
            landed_on_step: self.clock.step,
            is_scrap: false,
            is_uncovered: false,
        });
        self.tell_load(CarryEvent::LoadDropped {
            crew,
            pile,
            x: at.x,
            y: at.y,
            metal: load.metal,
            rare_metal: load.rare_metal,
        });
    }

    /// What is still on the way when the run ends does not count. The crews keep it, because
    /// nothing changes after the end, and how fast they were tells where on their way they are.
    pub(crate) fn lose_loads(&mut self) {
        for index in 0..self.crews.len() {
            let load = self.load_of(index);
            let crew = &self.crews[index];
            let (crew, Point { x, y }) = (crew.id, crew.at);
            if load.total() > 0 {
                self.tell_load(CarryEvent::LoadTooLate {
                    crew,
                    x,
                    y,
                    metal: load.metal,
                    rare_metal: load.rare_metal,
                });
            }
        }
    }

    fn tell_load(&mut self, event: CarryEvent) {
        self.say(EventKind::Carry(event));
    }

    pub(crate) fn load_view(&self, index: usize) -> Option<LoadView> {
        self.carry_rules()?;
        let load = self.load_of(index);
        Some(LoadView {
            metal: load.metal,
            rare_metal: load.rare_metal,
            most: self.most_load(index),
            leave_by_step: self.leave_by(index),
            fills_up_at: self.fills_up_at(index),
        })
    }

    /// The last step on which this crew, with what it carries now, can set off and be on the
    /// pad in time. In a warning that is before the fall, and in the last salvage before the
    /// run ends. In calm it is before the next fall, and only for a crew so far out that the
    /// warning alone is too short for its way home. Otherwise it is `None`.
    fn leave_by(&self, index: usize) -> Option<u32> {
        let crew = &self.crews[index];
        let is_calm = self.clock.phase == Phase::Calm;
        if !(self.must_be_home() || is_calm)
            || crew.health == 0
            || crew.is_sheltered()
            || self.clock.outcome.is_some()
        {
            return None;
        }
        let length = self.length_to_walk(index, crew.at, self.pad.at)?;
        let ends = self.clock.phase_ends;
        if !is_calm {
            return Some(self.last_start(index, length, ends));
        }
        let fall = ends + self.rules.phases.warning_seconds * STEPS_PER_SECOND;
        let last = self.last_start(index, length, fall);
        (last < ends).then_some(last)
    }

    /// Whether this crew has something to bring home.
    pub(crate) fn can_be_delivering(&self, index: usize) -> bool {
        self.load_of(index).total() > 0
    }

    /// The most that can lie in a pile that a crew dropped.
    pub(crate) fn largest_dropped_load(&self) -> u32 {
        self.rules
            .carry
            .as_ref()
            .map_or(0, |carry| carry.truck_load)
    }

    pub(crate) fn check_saved_loads(&self) -> Result<(), String> {
        ensure(
            self.rules.carry.is_some() == self.loads.is_some(),
            "carrying is both on and off",
        )?;
        let Some(loads) = &self.loads else {
            return Ok(());
        };
        ensure(loads.len() == self.crews.len(), "the number of loads")?;
        for (index, load) in loads.iter().enumerate() {
            let most = self.most_load(index);
            // Before metal has to be carried, `most` has no limit, and the sum may not fit.
            let may_hold = self.carry_rules().is_some() && self.crews[index].health > 0;
            let fits = || load.metal <= most && load.rare_metal <= most && load.total() <= most;
            let is_empty = load.metal == 0 && load.rare_metal == 0;
            ensure(is_empty || (may_hold && fits()), "a load")?;
            let may_be_sent = |to: SentTo| self.fills_up() && self.had_pile(to.pile);
            ensure(
                load.sent_to.is_none_or(may_be_sent),
                "where a truck was sent",
            )?;
        }
        Ok(())
    }
}
