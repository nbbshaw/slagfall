//! The goods in storehouses. What a storehouse is for is in [`crate::stores`].

use super::{ChainRules, Chains, KNOWN, StockView, StorePlace};
use crate::point::Point;
use crate::production::{Good, Plan, SiteId, Working};
use crate::save::ensure;
use crate::sim::Sim;
use crate::stores::StoreKind;

impl ChainRules {
    pub(super) fn goods_of(&self, kind: &StoreKind) -> Vec<Good> {
        kind.goods.iter().map(|name| self.good(name)).collect()
    }
}

impl Chains {
    pub(super) fn store_of(&self, building: u32) -> Option<SiteId> {
        let mut stores = self.stores.iter();
        let store = stores.find(|store| store.building == building)?;
        Some(store.flow)
    }

    /// Whether these are the goods of a storehouse of this kind.
    pub(super) fn keeps_as(&self, rules: &ChainRules, flow: SiteId, kind: &StoreKind) -> bool {
        self.flows.is_store(flow, &rules.goods_of(kind))
            && self.flows.has_room_for(flow, kind.holds)
            && self.flows.last().any(|last| last == flow) == kind.only_leftovers
    }

    /// The pad and every building that has to do with goods.
    pub(super) fn count_sites(&self) -> usize {
        1 + self.works.len() + self.stores.len() + self.magazines.len()
    }

    /// Whether no two storehouses share a building or their goods, none shares the pad's, and
    /// nothing else takes only what others leave.
    pub(super) fn stores_are_apart(&self) -> bool {
        let is_store = |flow| self.stores.iter().any(|store| store.flow == flow);
        self.flows.last().all(is_store)
            && self.stores.iter().enumerate().all(|(index, store)| {
                let mut others = self.stores[..index].iter();
                store.flow != self.pad
                    && !others
                        .any(|other| other.building >= store.building || other.flow == store.flow)
            })
    }
}

impl Sim {
    /// Oldest first.
    pub(crate) fn store_ids(&self) -> Vec<u32> {
        let stores = self.chains.iter().flat_map(|chains| &chains.stores);
        stores.map(|store| store.building).collect()
    }

    /// Does nothing for a building that is no storehouse.
    pub(crate) fn store_placed(&mut self, building: u32) {
        let Ok(Some(kind)) = self.storehouse(building) else {
            return;
        };
        let rules = self.rules.chains.as_ref().expect(KNOWN);
        let plan = Plan::Store {
            goods: rules.goods_of(kind),
            holds: kind.holds,
        };
        let only_leftovers = kind.only_leftovers;
        let chains = self.chains.as_mut().expect(KNOWN);
        let flow = chains.flows.add_site(plan).expect("the rules are checked");
        if only_leftovers {
            chains.flows.set_last(flow, true).expect(KNOWN);
        }
        chains.stores.push(StorePlace { building, flow });
        self.work_changed(building);
    }

    /// Whole goods, also while it is not in use. 0 if it is no storehouse or does not keep these.
    pub(crate) fn goods_in_store(&self, building: u32, goods: &str) -> u32 {
        let (Some(rules), Some(chains)) = (&self.rules.chains, &self.chains) else {
            return 0;
        };
        let flow = chains.store_of(building);
        flow.and_then(|flow| chains.flows.goods(flow, rules.good(goods)).ok())
            .unwrap_or(0)
    }

    /// Takes goods that are there, also while it is not in use.
    pub(crate) fn spend_store(&mut self, building: u32, goods: &str, count: u32) {
        let good = self.rules.chains.as_ref().expect(KNOWN).good(goods);
        let chains = self.chains.as_mut().expect(KNOWN);
        let flow = chains.store_of(building).expect(KNOWN);
        chains.flows.take(flow, good, count).expect(KNOWN);
    }

    pub(crate) fn stocks_in_store(&self, building: u32) -> Vec<StockView> {
        let kind = self.storehouse(building).ok().flatten();
        let goods = kind.iter().flat_map(|kind| &kind.goods);
        goods
            .map(|name| StockView {
                goods: name.clone(),
                count: self.goods_in_store(building, name),
                holds: kind.map_or(0, |kind| kind.holds),
            })
            .collect()
    }

    /// Cuts every belt that runs within this far of an explosion, at the nearest place. Gives the
    /// belts and the cuts.
    pub(crate) fn cut_belts_around(&mut self, from: Point, radius: i32) -> Vec<(u32, Point)> {
        let mut cuts = Vec::new();
        for belt in self.chains.iter_mut().flat_map(|all| &mut all.belts) {
            if let Some(hit) = belt.line.hit_by(from, radius) {
                belt.line.cut(&hit);
                cuts.push((belt.id, hit.at));
            }
        }
        for &(belt, _) in &cuts {
            self.belt_changed(belt);
        }
        cuts
    }

    pub(super) fn check_saved_stores(&self, chains: &Chains) -> Result<(), String> {
        let rules = self.rules.chains.as_ref().expect(KNOWN);
        let ids = self.building_ids().filter(|&id| {
            let store = self.storehouse(id);
            store.is_ok_and(|store| store.is_some())
        });
        ensure(
            ids.eq(chains.stores.iter().map(|store| store.building)) && chains.stores_are_apart(),
            "which buildings are storehouses",
        )?;
        for place in &chains.stores {
            let kind = self.storehouse(place.building).ok().flatten();
            let stopped = chains.flows.working(place.flow) == Ok(Working::Stopped);
            ensure(
                kind.is_some_and(|kind| chains.keeps_as(rules, place.flow, kind))
                    && stopped != self.is_in_use(place.building),
                "a storehouse",
            )?;
        }
        Ok(())
    }
}
