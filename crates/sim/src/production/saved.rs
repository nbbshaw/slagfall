//! Reading saved production back, and refusing what the rest of the code could not go on from.

use serde::Deserialize;

use super::{Belt, GRAINS, MOST, Production, STEPS_PER_SECOND, Site, sensible};
use crate::save::ensure;

/// What a save holds. The rest of [`Production`] is worked out from it again.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Saved {
    step: u32,
    sites: Vec<Option<Site>>,
    belts: Vec<Option<Belt>>,
    #[serde(default)]
    ends_once: bool,
}

impl TryFrom<Saved> for Production {
    type Error = String;

    fn try_from(saved: Saved) -> Result<Self, String> {
        let Saved {
            step,
            sites,
            belts,
            ends_once,
        } = saved;
        for site in sites.iter().flatten() {
            ensure(site.makes_sense(), "a building's goods or work")?;
        }
        for belt in belts.iter().flatten() {
            ensure(belt.fits(&sites), "a belt")?;
        }
        let first = belts.iter().flatten().filter(|belt| belt.first);
        let mut first: Vec<_> = first.map(|belt| belt.from).collect();
        let count = first.len();
        first.sort_unstable();
        first.dedup();
        ensure(first.len() == count, "which belt comes first")?;
        let mut production = Self {
            step,
            sites,
            belts,
            ends_once,
            order: Vec::new(),
            next_change: None,
        };
        production.link();
        ensure(
            production.order.len() == production.sites.len(),
            "belts that go round in a loop",
        )?;
        production.add_up();
        ensure(
            production.lasts() != Some(0),
            "goods that flow from an empty store or into a full one",
        )?;
        production.plan_change();
        Ok(production)
    }
}

impl Site {
    fn makes_sense(&self) -> bool {
        let Some(room) = self.stocks.first().map(|stock| stock.room) else {
            return false;
        };
        let most_room = u64::from(MOST) * GRAINS;
        let twice = |index: usize| {
            let good = self.stocks[index].good;
            self.stocks[..index].iter().any(|other| other.good == good)
        };
        (GRAINS..=most_room).contains(&room)
            && room.is_multiple_of(GRAINS)
            && self
                .stocks
                .iter()
                .all(|stock| stock.room == room && stock.grains <= room)
            && !(1..self.stocks.len()).any(twice)
            && self.work.as_ref().is_none_or(|work| {
                let fits = |&count: &u32| sensible(count) && u64::from(count) * GRAINS <= room;
                work.takes.len() + 1 == self.stocks.len()
                    && work.takes.iter().all(fits)
                    && fits(&work.makes)
                    && (1..=GRAINS / u64::from(STEPS_PER_SECOND)).contains(&work.most)
                    && work.left.is_none_or(|left| left <= most_room)
                    && work.trickle <= if work.left.is_some() { work.most } else { 0 }
                    && work.now <= if self.stopped { 0 } else { work.wanted() }
            })
    }
}

impl Belt {
    fn fits(&self, sites: &[Option<Site>]) -> bool {
        let site = |index: usize| sites.get(index).and_then(Option::as_ref);
        let (Some(from), Some(to)) = (site(self.from.0), site(self.to.0)) else {
            return false;
        };
        let good = |site: &Site, stock: usize| site.stocks.get(stock).map(|stock| stock.good);
        let still = self.cut || from.stopped || to.stopped;
        good(from, self.from.1) == Some(self.good)
            && good(to, self.to.1) == Some(self.good)
            && (from.work.is_none() || from.is_made(self.from.1))
            && !to.is_made(self.to.1)
            && (1..=u64::from(MOST) * GRAINS / u64::from(60 * STEPS_PER_SECOND))
                .contains(&self.most)
            && self.now <= if still { 0 } else { self.most }
    }
}
