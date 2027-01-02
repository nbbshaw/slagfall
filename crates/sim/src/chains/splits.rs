//! Belts that split: a new belt leaves a running one and takes the same goods to a second end.
//!
//! In the flows, each of them carries goods from the building where the first one starts to its
//! own end. So a building shares what it makes evenly between all the ends it reaches, and what
//! one of them cannot take goes to the others. On the map they share the way up to the place where
//! they part, and slag that cuts it there stops them all.
//!
//! The player can also let one belt come first. It takes all it can, and the others share the rest.

use serde::{Deserialize, Serialize};

use super::belt::{Belt, Line};
use super::{BeltRoute, BeltRules, ChainEvent, Chains, KNOWN, Plans, SplitStop, SplitView};
use crate::RefusedReason;
use crate::paths::centre_of;
use crate::point::Point;
use crate::rules::{MOST, in_range};
use crate::save::ensure;
use crate::sim::{Sim, on_map};

/// The numbers in `game/data/splits.json`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SplitRules {
    /// What a split costs on top of the belt that leaves there.
    pub metal: u32,
}

impl SplitRules {
    pub(crate) fn check(&self, chains_are_on: bool) -> Result<(), String> {
        if !chains_are_on {
            return Err("chains.json must be on too".into());
        }
        in_range("metal", self.metal, 0, MOST)
    }
}

/// Where a belt leaves another one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Split {
    /// The belt that it leaves.
    pub(super) belt: u32,
    /// The place of the tile in the line of that belt.
    pub(super) place: usize,
}

impl Chains {
    fn belt(&self, id: u32) -> Option<&Belt> {
        self.belts.iter().find(|belt| belt.id == id)
    }

    /// Whether goods can go along this belt, all the way from the building where they start.
    pub(super) fn is_open(&self, belt: &Belt, step: u32) -> bool {
        let mut goes_on = !belt.line.is_cut() && belt.ready_on_step <= step;
        let mut split = belt.split;
        while goes_on && let Some(Split { belt, place }) = split {
            let before = self.belt(belt).expect(KNOWN);
            goes_on = !before.line.is_cut_up_to(place) && before.ready_on_step <= step;
            split = before.split;
        }
        goes_on
    }

    /// Call this whenever a belt may have been cut, been mended or become ready. It counts for
    /// the belts that leave it too.
    pub(super) fn belt_changed(&mut self, id: u32, step: u32) {
        for index in 0..self.belts.len() {
            let belt = &self.belts[index];
            let (flow, is_open) = (belt.flow, self.is_open(belt, step));
            // Working out the flows again is the slow part.
            if belt.id == id || self.flows.is_cut(flow) == Ok(is_open) {
                self.flows.set_cut(flow, !is_open).expect(KNOWN);
            }
        }
    }

    /// The belt that takes over the first stretch of this one when it is taken up, and the place
    /// up to which it does. It is the one that leaves last, so that the others still have theirs.
    fn heir(&self, id: u32) -> Option<(u32, usize)> {
        let leaving = self.belts.iter().filter_map(|belt| {
            let split = belt.split.filter(|split| split.belt == id)?;
            Some((belt.id, split.place))
        });
        leaving.max_by_key(|&(_, place)| place)
    }

    /// The metal that taking up this belt would give back now.
    pub(super) fn refund(
        &self,
        belt: &Belt,
        rules: &BeltRules,
        splits: Option<&SplitRules>,
        percent: u32,
    ) -> u32 {
        let stays = self.heir(belt.id).map(|(_, place)| place);
        if belt.line.is_cut_after(stays.unwrap_or(0)) {
            return 0;
        }
        let splitting = splits.filter(|_| belt.split.is_some());
        let paid = rules.price(&belt.line) + splitting.map_or(0, |splits| splits.metal);
        let stays = stays.map_or(0, |place| rules.price_of(place as u32));
        (paid - stays) * percent / 100
    }

    /// Gives the first stretch of a belt that has just been taken up to the one that needs it.
    pub(super) fn hand_over(&mut self, gone: &Belt, rules: &BeltRules, step: u32) {
        let Some((heir, place)) = self.heir(gone.id) else {
            return;
        };
        for belt in &mut self.belts {
            if belt.id == heir {
                belt.line.go_on_from(&gone.line, place);
                belt.split = gone.split;
                // What is taken up need not be finished first.
                let whole = step + rules.steps_to_lay(&belt.line);
                belt.ready_on_step = belt.ready_on_step.max(gone.ready_on_step).min(whole);
            } else if let Some(split) = &mut belt.split {
                if split.belt == gone.id {
                    split.belt = heir;
                } else if split.belt == heir {
                    split.place += place;
                }
            }
        }
        self.belt_changed(heir, step);
    }

    /// The belts that share a stretch with others, each with the first belt of its group.
    fn groups(&self) -> Vec<(usize, u32)> {
        let first = |belt: &Belt| {
            let mut first = belt;
            while let Some(split) = first.split {
                first = self.belt(split.belt).expect(KNOWN);
            }
            first.id
        };
        let all = self.belts.iter().enumerate();
        let all: Vec<_> = all.map(|(index, belt)| (index, first(belt))).collect();
        let shared = |id: u32| all.iter().filter(|&&(_, first)| first == id).count() > 1;
        let groups = all.iter().filter(|&&(_, first)| shared(first));
        groups.copied().collect()
    }

    /// Whether each belt leaves one that is there, in the middle of it and with the same goods, and
    /// none leaves itself by a detour.
    pub(super) fn check_splits(&self) -> Result<(), String> {
        for belt in &self.belts {
            let mut last = belt;
            let mut before = 0;
            while let Some(split) = last.split {
                let from = self.belt(split.belt);
                let from = from.ok_or("the save makes no sense: where a belt splits")?;
                before += 1;
                ensure(
                    before < self.belts.len()
                        && from.from == belt.from
                        && from.line.place_between(split.place) == Some(last.line.first()),
                    "where a belt splits",
                )?;
                last = from;
            }
        }
        Ok(())
    }
}

impl Sim {
    /// A belt from the tile of this one that is nearest to `x` and `y`.
    fn plan_split(
        &self,
        belt: u32,
        (x, y): (i32, i32),
        to: Option<u32>,
        bend: Option<(i32, i32)>,
    ) -> Result<(u32, Split, Plans), RefusedReason> {
        let rules = self.rules.splits.as_ref();
        let rules = rules.ok_or(RefusedReason::SwitchedOff)?;
        let at = on_map(x, y)?;
        let old = &self.belts()[self.find_belt(belt)?];
        // Between buildings that touch there is no tile to leave from.
        let (place, tile) = old.line.nearest_to(at).ok_or(RefusedReason::NoRoute)?;
        let mut plans = self.plan_belt(old.from, to, bend, Some(centre_of(tile)))?;
        plans.metal += rules.metal;
        Ok((old.from, Split { belt, place }, plans))
    }

    pub(super) fn split_belt(
        &mut self,
        belt: u32,
        at: (i32, i32),
        to: Option<u32>,
        bend: Option<(i32, i32)>,
    ) -> Result<(), RefusedReason> {
        let (from, split, plans) = self.plan_split(belt, at, to, bend)?;
        self.may_lay(&plans)?;
        self.put_belt(from, to, plans, Some(split));
        Ok(())
    }

    /// The other belts from the same building come after it, or share evenly with it again.
    pub(super) fn set_belt_first(&mut self, belt: u32, on: bool) -> Result<(), RefusedReason> {
        if self.rules.splits.is_none() {
            return Err(RefusedReason::SwitchedOff);
        }
        let flow = self.belts()[self.find_belt(belt)?].flow;
        let chains = self.chains.as_mut().expect(KNOWN);
        chains.flows.set_first(flow, on).expect(KNOWN);
        self.tell_chain(ChainEvent::BeltFirstSet { belt, on });
        Ok(())
    }

    /// Where a belt that leaves this one near `at` would go, and whether an order for it would
    /// be allowed now. `None` while belts cannot split.
    pub fn split_route(
        &self,
        belt: u32,
        at: (i32, i32),
        to: Option<u32>,
        bend: Option<(i32, i32)>,
    ) -> Option<BeltRoute> {
        self.rules.splits.as_ref()?;
        let plans = self.plan_split(belt, at, to, bend);
        Some(self.show_plans(plans.map(|(_, _, plans)| plans)))
    }

    pub(super) fn split_view(&self, belt: &Belt) -> Option<SplitView> {
        let split = belt.split?;
        let Point { x, y } = centre_of(belt.line.first());
        Some(SplitView {
            belt: split.belt,
            x,
            y,
        })
    }

    /// Tells the player when one way of a split takes nothing any more and its goods go the other
    /// way.
    pub(super) fn watch_splits(&mut self) {
        let Some(chains) = self.chains.as_ref().filter(|_| self.rules.splits.is_some()) else {
            return;
        };
        let moves = |index: usize| {
            let an_hour = chains.flows.goods_an_hour(chains.belts[index].flow);
            an_hour.expect(KNOWN) > 0
        };
        let groups = chains.groups();
        let is_first = |index: usize| chains.flows.is_first(chains.belts[index].flow) == Ok(true);
        let mut passed = vec![None; chains.belts.len()];
        for &(index, group) in &groups {
            let belt = &chains.belts[index];
            let others = groups.iter().filter(|&&(_, other)| other == group);
            let is_passed = belt.ready_on_step <= self.clock.step
                && !moves(index)
                && others.copied().any(|(other, _)| moves(other));
            if is_passed {
                let end_works = belt.to.is_none_or(|to| self.is_in_use(to));
                // The player let another one come first, so this is no news.
                let waits = (0..chains.belts.len()).any(|other| {
                    other != index
                        && chains.belts[other].from == belt.from
                        && is_first(other)
                        && moves(other)
                });
                passed[index] = if !chains.is_open(belt, self.clock.step) {
                    Some(SplitStop::Cut)
                } else if !end_works {
                    Some(SplitStop::OutOfUse)
                } else {
                    (!waits).then_some(SplitStop::Full)
                };
            }
        }
        let mut news = Vec::new();
        let chains = self.chains.as_mut().expect(KNOWN);
        for (belt, why) in chains.belts.iter_mut().zip(passed) {
            if let Some(why) = why.filter(|_| !belt.is_passed) {
                news.push((belt.id, belt.line.middle(), why));
            }
            belt.is_passed = why.is_some();
        }
        for (belt, Point { x, y }, why) in news {
            self.tell_chain(ChainEvent::BeltPassedBy { belt, x, y, why });
        }
    }
}

impl Line {
    /// Puts the start of another line, up to this place, before this one, which begins there.
    fn go_on_from(&mut self, other: &Line, place: usize) {
        let cuts = other.cuts.iter().copied().filter(|&cut| cut <= place);
        let cuts = cuts.chain(self.cuts.iter().map(|cut| cut + place));
        self.cuts = cuts.collect();
        let start = other.tiles[..place].iter();
        self.tiles = start.chain(&self.tiles).copied().collect();
    }
}
