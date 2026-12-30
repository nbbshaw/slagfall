//! What settled regions need of chains, where no crews and no player are around.

use super::{BeltRules, ChainRules, Chains, KNOWN};
use crate::falls::Zone;
use crate::point::Point;

impl Chains {
    /// Every building works and every belt lies, but cut belts stay cut.
    pub(crate) fn finish_everything(&mut self) {
        let step = self.flows.step();
        for work in &self.works {
            self.flows.set_stopped(work.flow, false).expect(KNOWN);
        }
        for belt in &mut self.belts {
            belt.ready_on_step = belt.ready_on_step.min(step);
            let cut = belt.line.is_cut();
            self.flows.set_cut(belt.flow, cut).expect(KNOWN);
        }
    }

    pub(crate) fn advance_to(&mut self, step: u32) {
        self.flows.advance_to(step);
    }

    pub(crate) fn on_pad(&self, rules: &ChainRules, goods: &str) -> u32 {
        if !rules.pad.goods.iter().any(|name| name == goods) {
            return 0;
        }
        self.flows.goods(self.pad, rules.good(goods)).expect(KNOWN)
    }

    pub(crate) fn cut_belts(&self) -> Vec<u32> {
        let cut = self.belts.iter().filter(|belt| belt.line.is_cut());
        cut.map(|belt| belt.id).collect()
    }

    /// Takes up to `most` goods from the pad, in the order of the rules.
    pub(crate) fn send_goods(&mut self, rules: &ChainRules, mut most: u32) -> Vec<(String, u32)> {
        let mut sent = Vec::new();
        for name in &rules.pad.goods {
            let count = self.on_pad(rules, name).min(most);
            if count > 0 {
                let taken = self.flows.take(self.pad, rules.good(name), count);
                taken.expect(KNOWN);
                most -= count;
                sent.push((name.clone(), count));
            }
        }
        sent
    }

    /// The belts that this slag cuts, and where. It is the same rule as in a full run.
    pub(crate) fn cut_by(
        &mut self,
        zone: &Zone,
        rules: &BeltRules,
        covered: impl Fn(Point) -> bool,
    ) -> Vec<(u32, Point)> {
        let reach = zone.size as i32 * rules.cut_radius_per_size;
        let mut cuts = Vec::new();
        for belt in &mut self.belts {
            let hit = belt.line.hit_by(zone.lands_at, reach);
            if let Some(hit) = hit.filter(|hit| !covered(hit.at)) {
                belt.line.cut(&hit);
                self.flows.set_cut(belt.flow, true).expect(KNOWN);
                cuts.push((belt.id, hit.at));
            }
        }
        cuts
    }

    /// Mends the whole belt that is cut nearest to this place, among those that `metal` is
    /// enough for. Gives the belt and what that cost.
    pub(crate) fn mend_nearest(&mut self, to: Point, price: u32, metal: u32) -> Option<(u32, u32)> {
        let cost = |cuts: usize| cuts as u32 * price;
        let cut = self.belts.iter_mut().filter_map(|belt| {
            let nearest = belt.line.nearest_cut(to)?;
            let enough = cost(belt.line.cuts().len()) <= metal;
            enough.then(|| (to.squared_distance(nearest), belt))
        });
        let (_, belt) = cut.min_by_key(|(distance, belt)| (*distance, belt.id))?;
        let cuts: Vec<_> = belt.line.cuts().collect();
        for &cut in &cuts {
            belt.line.mend(cut);
        }
        self.flows.set_cut(belt.flow, false).expect(KNOWN);
        Some((belt.id, cost(cuts.len())))
    }
}
