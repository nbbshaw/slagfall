//! What settled regions need of chains, where no crews and no player are around.

use super::{BeltRules, ChainRules, Chains, KNOWN, MOST_IDS, WorkPlace};
use crate::Rules;
use crate::falls::Zone;
use crate::point::Point;
use crate::production::{Deposit, Working};
use crate::save::ensure;

impl Chains {
    /// Every building works and every belt lies, but cut belts stay cut. From now on, a drill on
    /// an empty deposit goes on at `trickle_percent` of its speed.
    pub(crate) fn finish_everything(&mut self, trickle_percent: u32) {
        let step = self.flows.step();
        for work in &self.works {
            self.flows.set_stopped(work.flow, false).expect(KNOWN);
            let trickle = self.flows.set_trickle(work.flow, trickle_percent);
            trickle.expect("the rules are checked");
        }
        for magazine in &self.magazines {
            let done = self.flows.set_stopped(magazine.flow, false);
            done.expect(KNOWN);
        }
        for store in &self.stores {
            self.flows.set_stopped(store.flow, false).expect(KNOWN);
        }
        for belt in &mut self.belts {
            belt.waits = false;
            belt.ready_on_step = belt.ready_on_step.min(step);
        }
        for index in 0..self.belts.len() {
            self.belt_changed(self.belts[index].id, step);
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

    pub(crate) fn count_belts(&self) -> u32 {
        self.belts.len() as u32
    }

    pub(crate) fn drills_on_empty(&self) -> Vec<u32> {
        let is_empty = |work: &&WorkPlace| self.flows.working(work.flow) == Ok(Working::Dry);
        let works = self.works.iter().filter(is_empty);
        works.map(|work| work.building).collect()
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
        let step = self.flows.step();
        for index in 0..self.belts.len() {
            let belt = &mut self.belts[index];
            let hit = belt.line.hit_by(zone.lands_at, reach);
            if let Some(hit) = hit.filter(|hit| !covered(hit.at)) {
                belt.line.cut(&hit);
                let id = belt.id;
                self.belt_changed(id, step);
                cuts.push((id, hit.at));
            }
        }
        cuts
    }

    /// Mends the belt that is cut nearest to this place, as far as `metal` goes, and the nearest
    /// cuts first. Gives the belt, how many cuts were mended and how many are left. `None` if
    /// there is nothing to mend or too little metal for one cut.
    pub(crate) fn mend_nearest(
        &mut self,
        to: Point,
        price: u32,
        metal: u32,
    ) -> Option<(u32, u32, u32)> {
        let cut = self.belts.iter_mut().filter_map(|belt| {
            let nearest = belt.line.nearest_cut(to)?;
            Some((to.squared_distance(nearest), belt))
        });
        let (_, belt) = cut.min_by_key(|(distance, belt)| (*distance, belt.id))?;
        let mut mended = 0;
        while (mended + 1) * price <= metal
            && let Some(cut) = belt.line.nearest_cut(to)
        {
            belt.line.mend(cut);
            mended += 1;
        }
        if mended == 0 {
            return None;
        }
        let (id, left) = (belt.id, belt.line.cuts().len() as u32);
        self.belt_changed(id, self.flows.step());
        Some((id, mended, left))
    }

    /// Refuses saved chains that the rest of this file could not go on from.
    pub(crate) fn check_settled(&self, rules: &Rules, step: u32) -> Result<(), String> {
        self.check_splits_are(rules.splits.is_some())?;
        let stores = rules.stores.as_ref();
        let rules = rules
            .chains
            .as_ref()
            .ok_or("a settled region needs rules for belts")?;
        let flows = &self.flows;
        ensure(flows.step() == step, "the time of the flows")?;
        ensure(
            flows.is_store(self.pad, &rules.pad_goods())
                && flows.working(self.pad) != Ok(Working::Stopped),
            "what the pad keeps",
        )?;
        ensure(
            self.left.len() == rules.deposits.len()
                && (self.left.iter().zip(&rules.deposits))
                    .all(|(left, rules)| *left <= Deposit::new(rules.holds)),
            "what is left in the ground",
        )?;
        for (index, place) in self.works.iter().enumerate() {
            let mut others = self.works[..index].iter();
            let mut kinds = rules.kinds.iter().map(|kind| &kind.work);
            let left = flows.deposit(place.flow).ok().flatten();
            ensure(
                !others.any(|other| {
                    other.building >= place.building
                        || other.flow == place.flow
                        || place.deposit.is_some() && other.deposit == place.deposit
                }) && kinds.any(|work| {
                    let goods = work.takes.iter().chain([&work.makes]);
                    let goods: Vec<_> = goods.map(|batch| rules.good(&batch.goods)).collect();
                    flows.is_maker(place.flow, &goods) && work.is_drill() == left.is_some()
                }) && left.is_some() == place.deposit.is_some()
                    && place.deposit.is_none_or(|index| {
                        let before = self.left.get(index);
                        before.is_some_and(|before| left <= Some(*before))
                    })
                    && flows.working(place.flow) != Ok(Working::Stopped),
                "a drill or workshop",
            )?;
        }
        for (index, place) in self.magazines.iter().enumerate() {
            let mut others = self.magazines[..index].iter();
            let mut works = self.works.iter();
            let mut stores = self.stores.iter();
            let mut goods = rules.goods.iter().map(|name| rules.good(name));
            ensure(
                place.flow != self.pad
                    && !others
                        .any(|other| other.building >= place.building || other.flow == place.flow)
                    && !works.any(|work| work.building == place.building)
                    && !stores
                        .any(|store| store.building == place.building || store.flow == place.flow)
                    && goods.any(|good| flows.is_store(place.flow, &[good]))
                    && flows.working(place.flow) != Ok(Working::Stopped),
                "a magazine",
            )?;
        }
        ensure(self.stores_are_apart(), "two storehouses")?;
        for place in &self.stores {
            let mut kinds = stores.iter().flat_map(|all| &all.kinds);
            ensure(
                kinds.any(|kind| self.keeps_as(rules, place.flow, kind))
                    && self.work_of(place.building).is_none()
                    && flows.working(place.flow) != Ok(Working::Stopped),
                "a storehouse",
            )?;
        }
        ensure(self.last_belt <= MOST_IDS, "the number of belts")?;
        let mut last = 0;
        for (index, belt) in self.belts.iter().enumerate() {
            let ends = [self.flow_of(Some(belt.from)), self.flow_of(belt.to)];
            let mut others = self.belts[..index].iter();
            ensure(
                belt.id > last
                    && self.work_of(belt.from).is_some()
                    && belt.id <= self.last_belt
                    && belt.line.is_sound()
                    && belt.is_ready(step)
                    && !others.any(|other| other.flow == belt.flow)
                    && flows
                        .joins(belt.flow)
                        .is_ok_and(|(giver, taker, _)| ends == [Some(giver), Some(taker)]),
                "a belt",
            )?;
            last = belt.id;
        }
        self.check_splits()?;
        ensure(
            (self.belts.iter())
                .all(|belt| flows.is_cut(belt.flow) == Ok(!self.is_open(belt, step))),
            "which belts are open",
        )?;
        ensure(
            flows.counts() == (self.count_sites(), self.belts.len()),
            "what the flows join",
        )
    }
}
