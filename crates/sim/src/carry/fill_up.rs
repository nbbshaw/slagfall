//! A truck that has emptied its pile goes on to others close by until it is full.

use serde::{Deserialize, Serialize};

use super::CarryEvent;
use crate::crews::{Job, Task};
use crate::point::Point;
use crate::sim::Sim;
use crate::{FinishedReason, Phase, STEPS_PER_SECOND};

/// The pile the player chose. Any other one that the crew works on, it chose by itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SentTo {
    pub(super) pile: u32,
    /// Whether it held rare metal then. If not, the crew leaves rare metal to the player.
    rare_metal: bool,
}

impl Sim {
    pub(crate) fn fills_up(&self) -> bool {
        let mut carry = self.rules.carry.iter();
        carry.any(|carry| carry.trucks_fill_up)
    }

    /// For every order to a crew. Fetching a truck is a step in the work it has already.
    pub(crate) fn note_where_sent(&mut self, index: usize, task: Task) {
        if !self.fills_up() || matches!(task, Task::TakeTruck { .. }) {
            return;
        }
        let before = self.load_of(index).sent_to;
        let sent_to = match task {
            Task::Gather { pile } | Task::Deliver { then: Some(pile) } => {
                let mut piles = self.salvage.piles.iter();
                let has_rare = piles.any(|other| other.id == pile && other.rare_metal > 0);
                let had_rare = before.is_some_and(|to| to.pile == pile && to.rare_metal);
                Some(SentTo {
                    pile,
                    rare_metal: has_rare || had_rare,
                })
            }
            _ => None,
        };
        if let Some(loads) = &mut self.loads {
            loads[index].sent_to = sent_to;
        }
    }

    /// The pile this crew chose by itself and now works on or goes to.
    pub(crate) fn fills_up_at(&self, index: usize) -> Option<u32> {
        let sent_to = self.load_of(index).sent_to?;
        match self.crews[index].task {
            Task::Gather { pile } if pile != sent_to.pile => Some(pile),
            _ => None,
        }
    }

    /// Sends a truck that is not full to the next pile, if there is one for it.
    pub(super) fn fill_up(&mut self, index: usize) -> bool {
        let Some((pile, at)) = self.next_pile(index) else {
            return false;
        };
        if !self.send_crew(index, Task::Gather { pile }, at) {
            return false;
        }
        let load = self.load_of(index);
        let crew = &self.crews[index];
        let (crew, Point { x, y }) = (crew.id, crew.at);
        self.tell_load(CarryEvent::LoadGoesOn {
            crew,
            x,
            y,
            metal: load.metal,
            rare_metal: load.rare_metal,
            to_pile: pile,
        });
        true
    }

    /// The closest pile that is closer than the pad, that nobody else works on, and from which
    /// the crew gets home in time.
    fn next_pile(&self, index: usize) -> Option<(u32, Point)> {
        let crew = &self.crews[index];
        let sent_to = self.load_of(index).sent_to?;
        self.driver_rules(crew.id)?;
        if self.room(index) == 0 {
            return None;
        }
        let now = self.clock.step;
        let home = self.steps_to_walk(index, crew.at, self.pad.at, now)?;
        // So that it does not turn round for lack of time just before it gets there.
        let left = self.steps_to_be_home().saturating_sub(STEPS_PER_SECOND);
        let mut best = None;
        for pile in &self.salvage.piles {
            let may_take = pile.rare_metal == 0 || sent_to.rare_metal;
            if !may_take || !self.is_seen(pile.at) || self.is_worked_on(pile.id) {
                continue;
            }
            let Some(there) = self.steps_to_walk(index, crew.at, pile.at, now) else {
                continue;
            };
            let is_closer = best.is_none_or(|(steps, _, _)| there < steps);
            if there < home
                && is_closer
                && self.is_open_for(index, pile.id, pile.at)
                && self.trip(index, pile.at).is_some_and(|trip| trip <= left)
            {
                best = Some((there, pile.id, pile.at));
            }
        }
        best.map(|(_, pile, at)| (pile, at))
    }

    /// Whether a crew cuts this pile, or is on its way to it, now or after another step.
    fn is_worked_on(&self, id: u32) -> bool {
        self.crews.iter().any(|crew| match crew.task {
            Task::Gather { pile } | Task::Deliver { then: Some(pile) } => pile == id,
            Task::TakeTruck { job, .. } => job == Some(Job::Gather { pile: id }),
            _ => false,
        })
    }

    /// On every step: a crew that is at a pile it chose by itself, or on its way there, heads home
    /// while it can still be in time. The player did not send it, so it must not wait for an order.
    pub(crate) fn stop_filling_up_in_time(&mut self, index: usize) -> bool {
        if self.fills_up_at(index).is_none() {
            return false;
        }
        let next = self.clock.step + 1;
        let home = self.steps_to_walk(index, self.crews[index].at, self.pad.at, next);
        // One more step must still leave it enough time. Turning round off the middle of a tile
        // can cost about half a second.
        let spare = match self.crews[index].arrived_on_step {
            Some(_) => 1,
            None => STEPS_PER_SECOND,
        };
        let is_time = home.is_none_or(|home| home.saturating_add(spare) > self.steps_to_be_home());
        if is_time {
            self.carry_home(index, None);
        }
        is_time
    }

    /// For a crew that got a truck while it was on its way home, or while it filled up another.
    pub(crate) fn bring_home(&mut self, index: usize) {
        if self.load_of(index).total() == 0 {
            self.finish(index, FinishedReason::PileEmpty);
        } else {
            self.carry_home(index, None);
        }
    }

    /// How many steps are left until being away costs something, if calm is as short as it can be.
    fn steps_to_be_home(&self) -> u32 {
        let rules = &self.rules.phases;
        let more_seconds = match self.clock.phase {
            Phase::Fall => return 0,
            Phase::Warning => 0,
            Phase::Calm => rules.warning_seconds,
            Phase::Salvage if self.must_be_home() => 0,
            Phase::Salvage => rules.shortest_calm_seconds + rules.warning_seconds,
        };
        self.clock.phase_ends - self.clock.step + more_seconds * STEPS_PER_SECOND
    }
}
