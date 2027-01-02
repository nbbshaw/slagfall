//! Belts that split: a new belt leaves a running one and takes the same goods to a second end.
//!
//! In the flows, each of them carries goods from the building where the first one starts to its
//! own end. So a building shares what it makes evenly between all the ends it reaches, and what
//! one of them cannot take goes to the others. An end counts once, however many belts go there.
//! On the map they share the way up to the place where they part, and slag that cuts it there
//! stops them all.
//!
//! The player can also let one belt come first. It takes all it can, and the others share the rest.

use std::cmp::Reverse;
use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::belt::{Belt, Line};
use super::{
    BeltRefundView, BeltRoute, BeltRules, ChainEvent, Chains, KNOWN, Plans, SplitStop, SplitView,
};
use crate::RefusedReason;
use crate::paths::centre_of;
use crate::point::Point;
use crate::rules::{MOST, in_range};
use crate::save::ensure;
use crate::sim::{Sim, on_map};

/// Its own, because the flows of a run with splits changed, and those without did not.
pub(crate) const VERSION: u32 = 2;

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

/// A belt that gets a part of one that is taken up.
struct Heir {
    belt: u32,
    /// The part lies behind this place in the line, and goes up to the other.
    after: usize,
    up_to: usize,
}

impl Heir {
    fn length(&self) -> usize {
        self.up_to - self.after
    }
}

fn find(belts: &[Belt], id: u32) -> Option<&Belt> {
    belts.iter().find(|belt| belt.id == id)
}

/// The belts that take over the first stretch of this one when it is taken up, each with its
/// part, from the start on. The one that is ready first takes all up to where it leaves, so
/// that no belt ever waits for another that is still being laid. Those that leave further on
/// then leave that one, and the same goes for them.
fn heirs(belts: &[Belt], id: u32, step: u32) -> Vec<Heir> {
    let leaving = |after: usize| {
        belts.iter().filter_map(move |belt| {
            let split = belt.split.filter(|split| split.belt == id)?;
            (split.place > after).then_some((belt, split.place))
        })
    };
    let mut heirs = Vec::new();
    let mut after = 0;
    // Of those that are ready the last one, which leaves the others where they are.
    while let Some((belt, up_to)) =
        leaving(after).min_by_key(|&(belt, place)| (belt.ready_on_step.max(step), Reverse(place)))
    {
        let belt = belt.id;
        heirs.push(Heir { belt, after, up_to });
        after = up_to;
    }
    heirs
}

/// The metal that taking up this belt would give back now: what the belts there are worth less
/// without it.
fn refund(
    belts: &[Belt],
    belt: &Belt,
    step: u32,
    rules: &BeltRules,
    splits: Option<&SplitRules>,
    percent: u32,
) -> u32 {
    if belt.waits {
        return rules.price(&belt.line);
    }
    let heirs = heirs(belts, belt.id, step);
    if belt
        .line
        .is_cut_after(heirs.last().map_or(0, |heir| heir.up_to))
    {
        return 0;
    }
    // The first heir starts where this one does, so if that is at a building, a split is gone.
    let split = belt.split.is_some() || !heirs.is_empty();
    let splitting = splits.filter(|_| split).map_or(0, |splits| splits.metal);
    let stays = heirs.iter().map(|heir| {
        let own = find(belts, heir.belt).expect(KNOWN).line.length();
        rules.price_of(own + heir.length() as u32) - rules.price_of(own)
    });
    let worth = rules.price(&belt.line) + splitting;
    worth.saturating_sub(stays.sum()) * percent / 100
}

/// Gives the first stretch of a belt that is gone to those that need it, and returns them.
fn pass_on(belts: &mut [Belt], gone: &Belt, rules: &BeltRules, step: u32) -> Vec<u32> {
    let heirs = heirs(belts, gone.id, step);
    for belt in belts.iter_mut() {
        let Some(split) = &mut belt.split else {
            continue;
        };
        if split.belt != gone.id {
            // It leaves one of them, whose line gets longer at its start.
            if let Some(heir) = heirs.iter().find(|heir| heir.belt == split.belt) {
                split.place += heir.length();
            }
            continue;
        }
        let own = heirs.iter().position(|heir| heir.belt == belt.id);
        if let Some(index) = own {
            belt.line
                .go_on_from(&gone.line, heirs[index].after, split.place);
            // What is taken up need not be finished first.
            let whole = step + rules.steps_to_lay(&belt.line);
            belt.ready_on_step = belt.ready_on_step.max(gone.ready_on_step).min(whole);
            belt.split = match index.checked_sub(1) {
                None => gone.split,
                Some(before) => Some(Split {
                    belt: heirs[before].belt,
                    place: heirs[before].length(),
                }),
            };
        } else if let Some(heir) = heirs.iter().find(|heir| split.place <= heir.up_to) {
            (split.belt, split.place) = (heir.belt, split.place - heir.after);
        }
    }
    heirs.iter().map(|heir| heir.belt).collect()
}

impl Chains {
    fn belt(&self, id: u32) -> Option<&Belt> {
        find(&self.belts, id)
    }

    /// Whether goods can go along this belt, all the way from the building where they start.
    pub(super) fn is_open(&self, belt: &Belt, step: u32) -> bool {
        let mut goes_on = !belt.line.is_cut() && belt.is_ready(step);
        let mut split = belt.split;
        while goes_on && let Some(Split { belt, place }) = split {
            let before = self.belt(belt).expect(KNOWN);
            goes_on = !before.line.is_cut_up_to(place) && before.ready_on_step <= step;
            split = before.split;
        }
        goes_on
    }

    /// Whether this belt and the stretches it shares are finished.
    fn is_laid(&self, belt: &Belt, step: u32) -> bool {
        let mut belt = belt;
        while belt.ready_on_step <= step {
            let Some(split) = belt.split else {
                return true;
            };
            belt = self.belt(split.belt).expect(KNOWN);
        }
        false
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

    /// The metal that taking up this belt would give back now.
    pub(super) fn refund(
        &self,
        belt: &Belt,
        rules: &BeltRules,
        splits: Option<&SplitRules>,
        percent: u32,
    ) -> u32 {
        refund(&self.belts, belt, self.flows.step(), rules, splits, percent)
    }

    /// The metal that taking up every belt of this building, one after the other, gives back. Each
    /// that goes changes what the next one is worth.
    pub(super) fn refund_with(
        &self,
        building: u32,
        rules: &BeltRules,
        splits: Option<&SplitRules>,
        percent: u32,
    ) -> u32 {
        // Only belts from the same building can share a stretch, so the others don't matter.
        let joined = self.belts.iter().filter(|belt| belt.joins(building));
        let from: BTreeSet<u32> = joined.map(|belt| belt.from).collect();
        let matters = |belt: &&Belt| from.contains(&belt.from);
        let mut left: Vec<Belt> = self.belts.iter().filter(matters).cloned().collect();
        let step = self.flows.step();
        let mut metal = 0;
        while let Some(index) = left.iter().position(|belt| belt.joins(building)) {
            metal += refund(&left, &left[index], step, rules, splits, percent);
            let gone = left.remove(index);
            pass_on(&mut left, &gone, rules, step);
        }
        metal
    }

    /// Gives the first stretch of a belt that has just been taken up to those that need it.
    pub(super) fn hand_over(&mut self, gone: &Belt, rules: &BeltRules, step: u32) {
        for heir in pass_on(&mut self.belts, gone, rules, step) {
            self.belt_changed(heir, step);
        }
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

    /// While belts cannot split, nothing may be left that only splits do.
    pub(super) fn check_splits_are(&self, on: bool) -> Result<(), String> {
        let split = |belt: &Belt| {
            belt.split.is_some() || belt.is_passed || self.flows.is_first(belt.flow) != Ok(false)
        };
        ensure(
            self.flows.counts_ends_once() == on && (on || !self.belts.iter().any(split)),
            "belts that split",
        )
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

    /// What the belts of each building give back when it is removed. `None` while belts cannot
    /// split, because then that is the sum of what each gives back.
    pub(super) fn refunds_with_buildings(&self) -> Option<Vec<BeltRefundView>> {
        let splits = self.rules.splits.as_ref()?;
        let rules = &self.rules.chains.as_ref()?.belts;
        let chains = self.chains.as_ref()?;
        let mut joined: Vec<u32> = (self.belts().iter())
            .flat_map(|belt| [Some(belt.from), belt.to])
            .flatten()
            .collect();
        joined.sort_unstable();
        joined.dedup();
        let percent = self.refund_percent();
        let refunds = joined.into_iter().map(|building| BeltRefundView {
            building,
            metal: chains.refund_with(building, rules, Some(splits), percent),
        });
        Some(refunds.collect())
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
            let carries = chains.flows.carries(chains.belts[index].flow);
            carries.expect(KNOWN)
        };
        let groups = chains.groups();
        let is_first = |index: usize| chains.flows.is_first(chains.belts[index].flow) == Ok(true);
        let mut passed = vec![None; chains.belts.len()];
        for &(index, group) in &groups {
            let belt = &chains.belts[index];
            let others = groups.iter().filter(|&&(_, other)| other == group);
            let is_passed = chains.is_laid(belt, self.clock.step)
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
        let moving: Vec<bool> = (0..chains.belts.len()).map(moves).collect();
        let mut news = Vec::new();
        let chains = self.chains.as_mut().expect(KNOWN);
        for ((belt, why), moves) in chains.belts.iter_mut().zip(passed).zip(moving) {
            if let Some(why) = why.filter(|_| !belt.is_passed) {
                news.push((belt.id, belt.line.middle(), why));
            }
            // Also while nothing moves anywhere, or it would be told again right after that.
            belt.is_passed = !moves && (belt.is_passed || why.is_some());
        }
        for (belt, Point { x, y }, why) in news {
            self.tell_chain(ChainEvent::BeltPassedBy { belt, x, y, why });
        }
    }
}

impl Line {
    /// Puts a part of another line before this one, which begins at the second place. A cut at the
    /// first place is not in that part.
    fn go_on_from(&mut self, other: &Line, after: usize, up_to: usize) {
        let cuts = other
            .cuts
            .iter()
            .filter(|&&cut| after < cut && cut <= up_to);
        let cuts = cuts.map(|cut| cut - after);
        let cuts = cuts.chain(self.cuts.iter().map(|cut| cut + up_to - after));
        self.cuts = cuts.collect();
        let start = other.tiles[after..up_to].iter();
        self.tiles = start.chain(&self.tiles).copied().collect();
    }
}
