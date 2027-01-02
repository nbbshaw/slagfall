//! What a building keeps for its own use, and belts bring. Today only mortars have one.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::{Belt, ChainRules, Chains, KNOWN, MissedView};
use crate::production::{Plan, SiteId, Working};
use crate::save::ensure;
use crate::sim::Sim;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Magazine {
    pub(super) building: u32,
    pub(super) flow: SiteId,
}

impl Sim {
    /// The goods that this building keeps, and how much of them fits inside. `None` if it keeps
    /// none, or also makes some.
    pub(super) fn magazine_of(&self, building: u32) -> Option<(&str, u32)> {
        self.mortar_magazine(building)
    }

    /// Whether belts may bring it goods now.
    pub(super) fn takes_goods(&self, building: u32) -> bool {
        self.is_in_use(building) && self.mortar_takes_goods(building)
    }

    pub(super) fn magazine_placed(&mut self, building: u32) {
        let Some((goods, holds)) = self.magazine_of(building) else {
            return;
        };
        let rules = self.rules.chains.as_ref().expect(KNOWN);
        let goods = vec![rules.good(goods)];
        let chains = self.chains.as_mut().expect(KNOWN);
        let flow = chains.flows.add_site(Plan::Store { goods, holds });
        let flow = flow.expect(KNOWN);
        chains.magazines.push(Magazine { building, flow });
        self.work_changed(building);
    }

    /// How much of these goods is in a building that keeps them.
    pub(crate) fn goods_in_magazine(&self, building: u32, goods: &str) -> u32 {
        let (Some(rules), Some(chains)) = (&self.rules.chains, &self.chains) else {
            return 0;
        };
        let flow = chains.flow_of(Some(building));
        flow.and_then(|flow| chains.flows.goods(flow, rules.good(goods)).ok())
            .unwrap_or(0)
    }

    /// Each place from which these goods are missed by buildings that keep some and are not full.
    /// That is a workshop that fills one, and whatever else it fills, because that then takes a
    /// larger share. The landing pad is first, then buildings by id.
    pub(crate) fn missed_in_magazines(&self, goods: &str) -> Vec<MissedView> {
        let (Some(rules), Some(chains)) = (&self.rules.chains, &self.chains) else {
            return Vec::new();
        };
        let good = rules.good(goods);
        let step = self.clock.step;
        let brings = |belt: &&Belt| chains.flows.carries(belt.flow) == Ok(true);
        let mut missed: BTreeMap<Option<u32>, MissedView> = BTreeMap::new();
        for &Magazine { building, .. } in &chains.magazines {
            let holds = self
                .magazine_of(building)
                .filter(|&(kept, _)| kept == goods);
            let Some((_, holds)) = holds.filter(|_| self.takes_goods(building)) else {
                continue;
            };
            let count = holds.saturating_sub(self.goods_in_magazine(building, goods));
            if count == 0 {
                continue;
            }
            let mut places = BTreeSet::new();
            let to_it = || chains.belts.iter().filter(|belt| belt.to == Some(building));
            // While nothing comes, it can't come more slowly either.
            for from in to_it().filter(brings).map(|belt| belt.from) {
                places.insert(Some(from));
                // One that comes first loses nothing to the others.
                let mut from_there = to_it().filter(|belt| belt.from == from);
                if from_there.any(|belt| chains.flows.is_first(belt.flow) == Ok(true)) {
                    continue;
                }
                // These may stand still only because their end is full.
                let others = chains.belts.iter().filter(|other| other.from == from);
                let others = others.filter(|other| chains.is_open(other, step));
                places.extend(others.map(|other| other.to).filter(|&to| {
                    to.is_none_or(|to| chains.store_of(to).is_some() && self.is_in_use(to))
                        && chains
                            .flow_of(to)
                            .is_some_and(|flow| chains.flows.goods(flow, good).is_ok())
                }));
            }
            for place in places {
                let all = missed.entry(place).or_insert(MissedView {
                    building: place,
                    mortars: 0,
                    count: 0,
                });
                all.mortars += 1;
                all.count += count;
            }
        }
        missed.into_values().collect()
    }

    pub(super) fn check_saved_magazines(
        &self,
        rules: &ChainRules,
        chains: &Chains,
    ) -> Result<(), String> {
        let magazines = &chains.magazines;
        let keeping = self
            .building_ids()
            .filter(|&id| self.magazine_of(id).is_some());
        ensure(
            keeping.eq(magazines.iter().map(|one| one.building)),
            "which buildings have a magazine",
        )?;
        for (index, Magazine { building, flow }) in magazines.iter().enumerate() {
            let goods = self
                .magazine_of(*building)
                .map(|(goods, _)| rules.good(goods));
            let mut others = magazines[..index].iter();
            let mut stores = chains.stores.iter();
            let stopped = chains.flows.working(*flow) == Ok(Working::Stopped);
            ensure(
                *flow != chains.pad
                    && chains.flows.is_store(*flow, goods.as_slice())
                    && !others.any(|other| other.flow == *flow)
                    && !stores.any(|store| store.flow == *flow)
                    && stopped != self.takes_goods(*building),
                "a magazine",
            )?;
        }
        Ok(())
    }
}
