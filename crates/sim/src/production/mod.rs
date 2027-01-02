//! What buildings make and belts carry, as steady flows.
//!
//! Flows change only when something happens: a store fills or runs low, a deposit runs dry, a
//! belt is cut or mended, goods are spent. In between, any number of steps is one sum. So a
//! region nobody looks at costs almost nothing, and [`Production::advance_to`] gives exactly the
//! same state however the time is divided up. A region on screen uses it too, one step at a time.
//!
//! Goods on their way along a belt are not counted anywhere: a belt hands on what it takes at
//! once. The screen draws them from the belt's flow.
//!
//! [`crate::chains`] ties it to the buildings and belts on the map.

mod flow;
mod saved;

use serde::{Deserialize, Serialize};

use crate::STEPS_PER_SECOND;

/// How finely goods are counted. Most times and rates divide it exactly, and what does not is
/// rounded down for all the goods of a batch alike, so nothing is ever made from nothing.
const GRAINS: u64 = 3_603_600;

/// The largest number of goods, seconds or goods in a second that a plan may name.
const MOST: u32 = 1_000_000;

/// A kind of goods. The content files will say which is which.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Good(pub u16);

/// A building's place in the order they were added. Never used again after removal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct SiteId(usize);

/// A belt's place in the order they were laid. Never used again after removal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct BeltId(usize);

/// What is left in the ground, down to the parts of a batch. Keep it when a drill is removed and
/// give it to the next one, and nothing is lost or gained.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Deposit(u64);

impl Deposit {
    pub fn new(goods: u32) -> Self {
        Self(u64::from(goods) * GRAINS)
    }

    /// Whole goods. What is only partly there does not count.
    pub fn goods(self) -> u32 {
        (self.0 / GRAINS) as u32
    }
}

/// What a building does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Plan {
    /// Only keeps goods: the pad, a warehouse, a gun's magazine.
    Store { goods: Vec<Good>, holds: u32 },
    /// Turns goods into one other kind, or digs that kind up if it `takes` none.
    Maker {
        takes: Vec<(Good, u32)>,
        makes: (Good, u32),
        batch_seconds: u32,
        /// How much of each kind of goods fits inside.
        holds: u32,
        /// What a drill digs from. `None` if it never runs dry.
        deposit: Option<Deposit>,
    },
}

/// Why an order was turned down. Nothing has changed then.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// A number is zero or far too large, or the same goods are listed twice.
    BadPlan,
    NoSuchSite,
    NoSuchBelt,
    /// The first building does not give these goods, or the second does not take them.
    WrongGoods,
    /// Goods would come back to where they started.
    Loop,
    NotEnough,
    NoRoom,
}

/// One thing the screen can say about a building.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Working {
    /// As fast as it can.
    Fully,
    /// Slower than it could, or not at all, for want of this.
    Short(Good),
    /// Slower than it could, or not at all, because its goods have nowhere to go.
    Blocked,
    /// The deposit is empty. It may still make a little, see [`Production::set_trickle`].
    Dry,
    /// See [`Production::set_stopped`].
    Stopped,
    /// It only keeps goods.
    Stores,
}

/// All the buildings and belts of one region.
///
/// It can be saved as it is. Reading it back checks everything, so a changed save is refused.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "saved::Saved")]
pub struct Production {
    step: u32,
    sites: Vec<Option<Site>>,
    belts: Vec<Option<Belt>>,
    /// See [`Production::count_ends_once`].
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    ends_once: bool,
    /// All buildings, each after every building that sends goods to it.
    #[serde(skip)]
    order: Vec<usize>,
    /// The step from which the flows below have to be worked out again.
    #[serde(skip)]
    next_change: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Site {
    stocks: Vec<Stock>,
    work: Option<Work>,
    stopped: bool,
    /// See [`Production::set_last`].
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    last: bool,
}

/// One kind of goods in one building.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Stock {
    good: Good,
    grains: u64,
    room: u64,
    /// What flows in and out in a step now, by belt or by the building's own work.
    #[serde(skip)]
    into: u64,
    #[serde(skip)]
    out: u64,
    /// The belts that bring these goods, and those that take them away.
    #[serde(skip)]
    from: Vec<usize>,
    #[serde(skip)]
    to: Vec<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Work {
    /// Goods used in one batch, in the order of the first stocks. The last stock is what it makes.
    takes: Vec<u32>,
    makes: u32,
    /// Batches still in the deposit, in grains.
    left: Option<u64>,
    /// Batches a step at full speed, in grains.
    most: u64,
    /// The same once the deposit is empty. See [`Production::set_trickle`].
    #[serde(default, skip_serializing_if = "is_zero")]
    trickle: u64,
    /// Batches a step now, in grains.
    now: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Belt {
    good: Good,
    /// Which stock of which building it takes from, and which it fills.
    from: (usize, usize),
    to: (usize, usize),
    cut: bool,
    /// See [`Production::set_first`].
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    first: bool,
    /// Grains a step, at most and now.
    most: u64,
    now: u64,
}

fn is_zero(number: &u64) -> bool {
    *number == 0
}

fn sensible(number: u32) -> bool {
    (1..=MOST).contains(&number)
}

/// Batches a step for work of this speed, in grains. A batch slower than a grain a step would
/// never come, and none is faster than one a second.
fn speed_of(batch_seconds: u32, percent: u32) -> u64 {
    let steps = u64::from(batch_seconds) * u64::from(STEPS_PER_SECOND);
    let most = GRAINS * u64::from(percent) / (100 * steps);
    most.clamp(1, GRAINS / u64::from(STEPS_PER_SECOND))
}

impl Site {
    fn new(plan: Plan) -> Result<Self, Refused> {
        let (goods, holds, work) = match plan {
            Plan::Store { goods, holds } => (goods, holds, None),
            Plan::Maker {
                takes,
                makes: (made, makes),
                batch_seconds,
                holds,
                deposit,
            } => {
                let fits = |count: u32| (1..=holds).contains(&count);
                let good = sensible(batch_seconds)
                    && fits(makes)
                    && takes.iter().all(|&(_, count)| fits(count))
                    && deposit.is_none_or(|deposit| deposit.0 <= Deposit::new(MOST).0);
                if !good {
                    return Err(Refused::BadPlan);
                }
                let most = speed_of(batch_seconds, 100);
                let (mut goods, takes): (Vec<_>, Vec<_>) = takes.into_iter().unzip();
                goods.push(made);
                let work = Work {
                    takes,
                    makes,
                    left: deposit.map(|deposit| deposit.0 / u64::from(makes)),
                    most,
                    trickle: 0,
                    now: 0,
                };
                (goods, holds, Some(work))
            }
        };
        let twice = (1..goods.len()).any(|index| goods[..index].contains(&goods[index]));
        if goods.is_empty() || twice || !sensible(holds) {
            return Err(Refused::BadPlan);
        }
        let room = u64::from(holds) * GRAINS;
        let stock = |good| Stock {
            good,
            grains: 0,
            room,
            into: 0,
            out: 0,
            from: Vec::new(),
            to: Vec::new(),
        };
        Ok(Self {
            stocks: goods.into_iter().map(stock).collect(),
            work,
            stopped: false,
            last: false,
        })
    }

    fn stock_of(&self, good: Good) -> Option<usize> {
        self.stocks.iter().position(|stock| stock.good == good)
    }

    /// Whether this stock is what the building makes, as opposed to what it uses.
    fn is_made(&self, stock: usize) -> bool {
        self.work
            .as_ref()
            .is_some_and(|work| stock == work.takes.len())
    }
}

impl Production {
    /// Nothing built yet, at this step of the run.
    pub fn new(step: u32) -> Self {
        Self {
            step,
            sites: Vec::new(),
            belts: Vec::new(),
            ends_once: false,
            order: Vec::new(),
            next_change: None,
        }
    }

    pub fn step(&self) -> u32 {
        self.step
    }

    /// The step at which flows next change by themselves. `None` if they never will.
    pub fn next_change(&self) -> Option<u32> {
        self.next_change
    }

    pub fn add_site(&mut self, plan: Plan) -> Result<SiteId, Refused> {
        self.sites.push(Some(Site::new(plan)?));
        self.rebuilt();
        Ok(SiteId(self.sites.len() - 1))
    }

    /// Lays a belt that carries at most this many goods a minute.
    pub fn add_belt(
        &mut self,
        from: SiteId,
        to: SiteId,
        good: Good,
        goods_a_minute: u32,
    ) -> Result<BeltId, Refused> {
        if !sensible(goods_a_minute) {
            return Err(Refused::BadPlan);
        }
        let giver = self.site(from)?;
        let taker = self.site(to)?;
        let out = giver.stock_of(good).ok_or(Refused::WrongGoods)?;
        let into = taker.stock_of(good).ok_or(Refused::WrongGoods)?;
        if giver.work.is_some() && !giver.is_made(out) || taker.is_made(into) {
            return Err(Refused::WrongGoods);
        }
        if self.leads(to.0, from.0) {
            return Err(Refused::Loop);
        }
        self.belts.push(Some(Belt {
            good,
            from: (from.0, out),
            to: (to.0, into),
            cut: false,
            first: false,
            most: u64::from(goods_a_minute) * GRAINS / u64::from(60 * STEPS_PER_SECOND),
            now: 0,
        }));
        self.rebuilt();
        Ok(BeltId(self.belts.len() - 1))
    }

    /// Takes a building away, with the goods in it and every belt to or from it.
    pub fn remove_site(&mut self, site: SiteId) -> Result<(), Refused> {
        self.site(site)?;
        self.sites[site.0] = None;
        for belt in &mut self.belts {
            let ends = |belt: &Belt| belt.from.0 == site.0 || belt.to.0 == site.0;
            if belt.as_ref().is_some_and(ends) {
                *belt = None;
            }
        }
        self.rebuilt();
        Ok(())
    }

    pub fn remove_belt(&mut self, belt: BeltId) -> Result<(), Refused> {
        self.belt(belt)?;
        self.belts[belt.0] = None;
        self.rebuilt();
        Ok(())
    }

    /// Cuts a belt, or mends it.
    pub fn set_cut(&mut self, belt: BeltId, cut: bool) -> Result<(), Refused> {
        self.belt(belt)?;
        if let Some(belt) = &mut self.belts[belt.0] {
            belt.cut = cut;
        }
        self.settle();
        Ok(())
    }

    /// From now on a building shares its goods evenly between the buildings that its belts reach,
    /// and not between the belts. Those that reach the same one divide its share.
    pub fn count_ends_once(&mut self) {
        self.ends_once = true;
        self.settle();
    }

    /// See [`Production::count_ends_once`].
    pub fn counts_ends_once(&self) -> bool {
        self.ends_once
    }

    /// Lets this belt take all it can from its building before the other belts there get any, or
    /// share evenly with them again. Only one belt from a building can be first.
    pub fn set_first(&mut self, belt: BeltId, first: bool) -> Result<(), Refused> {
        let from = self.belt(belt)?.from;
        for (index, other) in self.belts.iter_mut().enumerate() {
            if let Some(other) = other.as_mut().filter(|other| other.from == from) {
                other.first = if index == belt.0 {
                    first
                } else {
                    other.first && !first
                };
            }
        }
        self.settle();
        Ok(())
    }

    /// See [`Production::set_first`].
    pub fn is_first(&self, belt: BeltId) -> Result<bool, Refused> {
        Ok(self.belt(belt)?.first)
    }

    /// Lets this building take only what the others that the same belts' source feeds leave over,
    /// unless its belt is first. See [`Production::set_first`].
    pub fn set_last(&mut self, site: SiteId, last: bool) -> Result<(), Refused> {
        self.site(site)?;
        if let Some(site) = &mut self.sites[site.0] {
            site.last = last;
        }
        self.settle();
        Ok(())
    }

    /// Which buildings take only what others leave. See [`Production::set_last`].
    pub fn last(&self) -> impl Iterator<Item = SiteId> + '_ {
        let sites = self.sites.iter().enumerate();
        sites.filter_map(|(index, site)| site.as_ref()?.last.then_some(SiteId(index)))
    }

    /// Stops a building that is broken or not finished, or starts it again. While it stands
    /// still it keeps its goods, and no belt brings it any or takes any away.
    pub fn set_stopped(&mut self, site: SiteId, stopped: bool) -> Result<(), Refused> {
        self.site(site)?;
        if let Some(site) = &mut self.sites[site.0] {
            site.stopped = stopped;
        }
        self.settle();
        Ok(())
    }

    /// Lets a building work at this part of the speed in its plan, and use this much for a batch.
    /// More than 100 is faster. What it holds and a drill's trickle stay as they are.
    pub fn set_work(
        &mut self,
        site: SiteId,
        takes: &[u32],
        batch_seconds: u32,
        percent: u32,
    ) -> Result<(), Refused> {
        let room = self.site(site)?.stocks[0].room;
        let fits = |&count: &u32| sensible(count) && u64::from(count) * GRAINS <= room;
        let sensible_work =
            sensible(batch_seconds) && (1..=1000).contains(&percent) && takes.iter().all(fits);
        let as_it_is = self.works_like(site, takes, batch_seconds, percent)?;
        let work = self.sites[site.0].as_mut().and_then(|s| s.work.as_mut());
        let work = work.filter(|work| sensible_work && work.takes.len() == takes.len());
        let work = work.ok_or(Refused::BadPlan)?;
        // Working out the flows again is the slow part, and hardly ever needed.
        if !as_it_is {
            work.most = speed_of(batch_seconds, percent);
            work.takes = takes.to_vec();
            self.settle();
        }
        Ok(())
    }

    /// Whether a building works at this speed and uses this much. See [`Production::set_work`].
    pub fn works_like(
        &self,
        site: SiteId,
        takes: &[u32],
        batch_seconds: u32,
        percent: u32,
    ) -> Result<bool, Refused> {
        let work = self.site(site)?.work.as_ref();
        Ok(work.is_some_and(|work| {
            work.most == speed_of(batch_seconds, percent) && work.takes == takes
        }))
    }

    /// Lets a drill go on for ever at this part of its speed once its deposit is empty. Does
    /// nothing for other buildings.
    pub fn set_trickle(&mut self, site: SiteId, percent: u32) -> Result<(), Refused> {
        if percent > 100 {
            return Err(Refused::BadPlan);
        }
        self.site(site)?;
        let work = self.sites[site.0].as_mut().and_then(|s| s.work.as_mut());
        if let Some(work) = work.filter(|work| work.left.is_some()) {
            work.trickle = work.most * u64::from(percent) / 100;
        }
        self.settle();
        Ok(())
    }

    /// Spends whole goods, such as powder for a shot.
    pub fn take(&mut self, site: SiteId, good: Good, count: u32) -> Result<(), Refused> {
        let stock = self.stock_mut(site, good)?;
        let left = stock.grains.checked_sub(u64::from(count) * GRAINS);
        stock.grains = left.ok_or(Refused::NotEnough)?;
        self.settle();
        Ok(())
    }

    /// Brings whole goods from outside, such as what a crew carries home.
    pub fn put(&mut self, site: SiteId, good: Good, count: u32) -> Result<(), Refused> {
        let stock = self.stock_mut(site, good)?;
        let more = stock.grains + u64::from(count) * GRAINS;
        if more > stock.room {
            return Err(Refused::NoRoom);
        }
        stock.grains = more;
        self.settle();
        Ok(())
    }

    /// Whole goods in a building. What is only partly there does not count.
    pub fn goods(&self, site: SiteId, good: Good) -> Result<u32, Refused> {
        let site = self.site(site)?;
        let stock = site.stock_of(good).ok_or(Refused::WrongGoods)?;
        Ok((site.stocks[stock].grains / GRAINS) as u32)
    }

    /// What is left for a drill to dig. `None` if it never runs dry.
    pub fn deposit(&self, site: SiteId) -> Result<Option<Deposit>, Refused> {
        let work = self.site(site)?.work.as_ref();
        Ok(work.and_then(|work| Some(Deposit(work.left? * u64::from(work.makes)))))
    }

    /// How many goods a belt carries in an hour now, for drawing it.
    pub fn goods_an_hour(&self, belt: BeltId) -> Result<u32, Refused> {
        let steps = u64::from(3600 * STEPS_PER_SECOND);
        Ok((self.belt(belt)?.now * steps / GRAINS) as u32)
    }

    /// How many goods a building makes in an hour now. 0 for one that only keeps goods.
    pub fn made_an_hour(&self, site: SiteId) -> Result<u32, Refused> {
        let steps = u64::from(3600 * STEPS_PER_SECOND);
        let work = self.site(site)?.work.as_ref();
        let made = work.map_or(0, |work| work.now * u64::from(work.makes));
        Ok((made * steps / GRAINS) as u32)
    }

    /// How many buildings and how many belts there are.
    pub fn counts(&self) -> (usize, usize) {
        (
            self.sites.iter().flatten().count(),
            self.belts.iter().flatten().count(),
        )
    }

    /// Whether this building uses and makes exactly these goods, what it makes last.
    pub fn is_maker(&self, site: SiteId, goods: &[Good]) -> bool {
        self.has(site, goods, true)
    }

    /// Whether this building only keeps goods, and exactly these.
    pub fn is_store(&self, site: SiteId, goods: &[Good]) -> bool {
        self.has(site, goods, false)
    }

    /// Whether this building has room for exactly this many of everything it keeps.
    pub fn has_room_for(&self, site: SiteId, holds: u32) -> bool {
        let room = u64::from(holds) * GRAINS;
        self.site(site)
            .is_ok_and(|site| site.stocks.iter().all(|stock| stock.room == room))
    }

    fn has(&self, site: SiteId, goods: &[Good], works: bool) -> bool {
        self.site(site).is_ok_and(|site| {
            let stocks = site.stocks.iter().map(|stock| &stock.good);
            site.work.is_some() == works && stocks.eq(goods)
        })
    }

    /// Where a belt starts, where it ends and what it carries.
    pub fn joins(&self, belt: BeltId) -> Result<(SiteId, SiteId, Good), Refused> {
        let belt = self.belt(belt)?;
        Ok((SiteId(belt.from.0), SiteId(belt.to.0), belt.good))
    }

    pub fn is_cut(&self, belt: BeltId) -> Result<bool, Refused> {
        Ok(self.belt(belt)?.cut)
    }

    fn site(&self, site: SiteId) -> Result<&Site, Refused> {
        let found = self.sites.get(site.0).and_then(Option::as_ref);
        found.ok_or(Refused::NoSuchSite)
    }

    fn belt(&self, belt: BeltId) -> Result<&Belt, Refused> {
        let found = self.belts.get(belt.0).and_then(Option::as_ref);
        found.ok_or(Refused::NoSuchBelt)
    }

    fn stock_mut(&mut self, site: SiteId, good: Good) -> Result<&mut Stock, Refused> {
        let found = self.sites.get_mut(site.0).and_then(Option::as_mut);
        let site = found.ok_or(Refused::NoSuchSite)?;
        let stock = site.stock_of(good).ok_or(Refused::WrongGoods)?;
        Ok(&mut site.stocks[stock])
    }

    /// Whether belts lead from one building to another, or they are the same.
    fn leads(&self, from: usize, to: usize) -> bool {
        // In this order, a building's goods have only ever come from earlier ones.
        let mut reached = vec![false; self.sites.len()];
        reached[from] = true;
        for &site in &self.order {
            if reached[site] {
                for next in self.sent_to(site) {
                    reached[next] = true;
                }
            }
        }
        reached[to]
    }

    /// The building at the far end of each belt that leaves this one.
    fn sent_to(&self, site: usize) -> impl Iterator<Item = usize> {
        let stocks = self.sites[site].iter().flat_map(|site| &site.stocks);
        let belts = stocks.flat_map(|stock| &stock.to);
        belts.filter_map(|&belt| Some(self.belts[belt].as_ref()?.to.0))
    }

    /// Call this after a building or a belt came or went.
    fn rebuilt(&mut self) {
        self.link();
        self.settle();
    }

    /// Notes which belts go where.
    fn link(&mut self) {
        for stock in self.sites.iter_mut().flatten().flat_map(|s| &mut s.stocks) {
            stock.from.clear();
            stock.to.clear();
        }
        let mut coming = vec![0_usize; self.sites.len()];
        for (index, belt) in self.belts.iter().enumerate() {
            let Some(belt) = belt else { continue };
            coming[belt.to.0] += 1;
            if let Some(site) = &mut self.sites[belt.from.0] {
                site.stocks[belt.from.1].to.push(index);
            }
            if let Some(site) = &mut self.sites[belt.to.0] {
                site.stocks[belt.to.1].from.push(index);
            }
        }
        let first = (0..coming.len()).filter(|&site| coming[site] == 0);
        let mut order: Vec<usize> = first.collect();
        let mut next = 0;
        while let Some(&site) = order.get(next) {
            next += 1;
            for site in self.sent_to(site) {
                coming[site] -= 1;
                if coming[site] == 0 {
                    order.push(site);
                }
            }
        }
        self.order = order;
    }
}
