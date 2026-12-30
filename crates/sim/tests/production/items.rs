//! The slow way, to check the calculation against: every item is on its own, on every belt, in
//! every step. The game does not use it.

use std::collections::{BTreeMap, VecDeque};

use slagfall_sim::production::{Deposit, Good, Plan};

use crate::layout::{Layout, Line};

const STEPS_A_MINUTE: u32 = 600;

struct Site {
    plan: Plan,
    stock: BTreeMap<Good, u32>,
    deposit: Option<u32>,
    /// The step on which the batch being made is done.
    done_at: Option<u32>,
}

struct Belt {
    line: Line,
    cut: bool,
    free_at: u32,
    took_at: u32,
    /// The steps on which the items on it arrive.
    items: VecDeque<u32>,
}

pub struct Items {
    step: u32,
    sites: Vec<Site>,
    belts: Vec<Belt>,
}

impl Items {
    pub fn new(layout: &Layout) -> Self {
        let site = |plan: &Plan| Site {
            deposit: match plan {
                Plan::Maker { deposit, .. } => deposit.map(Deposit::goods),
                Plan::Store { .. } => None,
            },
            plan: plan.clone(),
            stock: BTreeMap::new(),
            done_at: None,
        };
        let belt = |&line: &Line| Belt {
            line,
            cut: false,
            free_at: 0,
            took_at: 0,
            items: VecDeque::new(),
        };
        Self {
            step: 0,
            sites: layout.plans.iter().map(site).collect(),
            belts: layout.lines.iter().map(belt).collect(),
        }
    }

    pub fn goods(&self, site: usize, good: Good) -> u32 {
        self.sites[site].stock.get(&good).copied().unwrap_or(0)
    }

    /// What was on a belt when it was cut still arrives.
    pub fn set_cut(&mut self, belt: usize, cut: bool) {
        self.belts[belt].cut = cut;
    }

    pub fn advance_to(&mut self, step: u32) {
        while self.step < step {
            self.step += 1;
            for site in &mut self.sites {
                site.work(self.step);
            }
            self.carry();
        }
    }

    fn carry(&mut self) {
        // The belt that has waited longest goes first, so that belts share evenly.
        let mut turns: Vec<usize> = (0..self.belts.len()).collect();
        turns.sort_by_key(|&index| self.belts[index].took_at);
        for index in turns {
            let Line {
                from,
                to,
                good,
                goods_a_minute,
                steps,
            } = self.belts[index].line;
            if self.belts[index].items.front() == Some(&self.step) {
                self.belts[index].items.pop_front();
                *self.sites[to].stock.entry(good).or_default() += 1;
            }
            let coming = self.belts.iter().filter(|belt| belt.line.to == to);
            let coming = coming.filter(|belt| belt.line.good == good);
            let coming: usize = coming.map(|belt| belt.items.len()).sum();
            let (Plan::Store { holds, .. } | Plan::Maker { holds, .. }) = &self.sites[to].plan;
            let room = self.goods(to, good) + (coming as u32) < *holds;
            let belt = &mut self.belts[index];
            let there = self.sites[from].stock.entry(good).or_default();
            if room && *there > 0 && !belt.cut && self.step >= belt.free_at {
                *there -= 1;
                belt.took_at = self.step;
                belt.free_at = self.step + STEPS_A_MINUTE / goods_a_minute;
                belt.items.push_back(self.step + steps);
            }
        }
    }
}

impl Site {
    fn work(&mut self, step: u32) {
        let Plan::Maker {
            takes,
            makes: (made, makes),
            batch_seconds,
            holds,
            ..
        } = &self.plan
        else {
            return;
        };
        if self.done_at == Some(step) {
            self.done_at = None;
            *self.stock.entry(*made).or_default() += makes;
        }
        let ready = takes
            .iter()
            .all(|(good, count)| self.stock.get(good).is_some_and(|there| there >= count));
        let room = self.stock.get(made).copied().unwrap_or(0) + makes <= *holds;
        if self.done_at.is_none() && ready && room && self.deposit.is_none_or(|left| left >= *makes)
        {
            for (good, count) in takes {
                *self.stock.entry(*good).or_default() -= count;
            }
            if let Some(left) = &mut self.deposit {
                *left -= makes;
            }
            self.done_at = Some(step + batch_seconds * 10);
        }
    }
}
