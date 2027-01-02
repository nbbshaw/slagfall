//! Working out the flows, and moving time on.

use super::{Belt, Production, Refused, Site, SiteId, Stock, Work, Working};
use crate::STEPS_PER_SECOND;

/// How often to look for belts that could carry more.
const MOST_TRIES: u32 = 4;

impl Stock {
    /// The most that may flow in. A full stock takes in only what leaves it, and one that
    /// nothing leaves fills to the brim.
    fn may_enter(&self) -> u64 {
        (self.room - self.grains).max(self.out)
    }

    /// The most that may flow out. An empty stock hands on only what comes in, and one that
    /// nothing enters is emptied to the last grain.
    fn may_leave(&self) -> u64 {
        self.grains.max(self.into)
    }

    /// Lets the flows go on for this many steps.
    fn run(&mut self, steps: u64) {
        // Only the difference, because the flows themselves could add up to too much.
        if self.into > self.out {
            self.grains += (self.into - self.out) * steps;
        } else {
            self.grains -= (self.out - self.into) * steps;
        }
    }

    /// For how many steps the flows can go on. `None` if for ever.
    fn lasts(&self) -> Option<u64> {
        if self.into > self.out {
            Some((self.room - self.grains) / (self.into - self.out))
        } else {
            self.grains.checked_div(self.out - self.into)
        }
    }
}

impl Work {
    /// Batches a step as long as nothing holds it up.
    pub(super) fn wanted(&self) -> u64 {
        match self.left {
            None => self.most,
            Some(0) => self.trickle,
            Some(left) => left.min(self.most),
        }
    }
}

impl Site {
    /// Sets the speed of the work, and what flows because of it.
    fn work_at(&mut self, speed: u64) {
        if let Some(work) = &mut self.work {
            work.now = speed;
            for (stock, &count) in self.stocks.iter_mut().zip(&work.takes) {
                stock.out = speed * u64::from(count);
            }
            self.stocks[work.takes.len()].into = speed * u64::from(work.makes);
        }
    }
}

impl Production {
    /// Moves time on to this step. Earlier steps change nothing.
    ///
    /// Going there at once or in any number of stops gives exactly the same state.
    pub fn advance_to(&mut self, step: u32) {
        while self.step < step {
            let stop = self.next_change.map_or(step, |change| change.min(step));
            let steps = u64::from(stop - self.step);
            for site in self.sites.iter_mut().flatten() {
                for stock in &mut site.stocks {
                    stock.run(steps);
                }
                if let Some(work) = &mut site.work
                    && let Some(left) = &mut work.left
                    && *left > 0
                {
                    *left -= work.now * steps;
                }
            }
            self.step = stop;
            if self.next_change == Some(stop) {
                self.settle();
            }
        }
    }

    /// The same buildings and belts once every store in between has filled or run low, when
    /// `endless` has room for everything and no deposit runs dry. What lies in them now makes no
    /// difference, so its flows say what the lines are good for.
    ///
    /// Where belts split and meet, stores can fill and drain in turn for ever. Each belt then
    /// carries the average of a long stretch.
    pub fn in_the_long_run(&self, endless: SiteId) -> Self {
        self.emptied(endless).settled_down()
    }

    /// The same buildings and belts before anything has flowed. It changes only with them, and as a
    /// deposit runs dry.
    pub(super) fn emptied(&self, endless: SiteId) -> Self {
        let mut first = self.clone();
        first.step = 0;
        first.next_change = None;
        for (index, site) in first.sites.iter_mut().enumerate() {
            let Some(site) = site else { continue };
            for stock in &mut site.stocks {
                (stock.grains, stock.into, stock.out) = (0, 0, 0);
                if index == endless.0 {
                    stock.room = u64::MAX / 2;
                }
            }
            if let Some(work) = &mut site.work {
                work.left = work.left.filter(|&left| left == 0);
                work.now = 0;
            }
        }
        for belt in first.belts.iter_mut().flatten() {
            belt.now = 0;
        }
        first
    }

    /// See [`Production::in_the_long_run`].
    pub(super) fn settled_down(&self) -> Self {
        /// Almost every line settles after far fewer.
        const MOST_CHANGES: u32 = 64;
        /// How many more to take the average of.
        const STRETCH: u32 = 256;
        /// A change that is further away than this comes only from rounding.
        const LONG: u32 = 100 * 3600 * STEPS_PER_SECOND;
        let mut later = self.clone();
        later.settle();
        let goes_on = |later: &Self| {
            let soon = |step: &u32| step - later.step < LONG;
            later.next_change.filter(soon)
        };
        for _ in 0..MOST_CHANGES {
            let Some(step) = goes_on(&later) else {
                return later;
            };
            later.advance_to(step);
        }
        let start = later.step;
        let mut carried = vec![0; later.belts.len()];
        for _ in 0..STRETCH {
            let Some(step) = goes_on(&later) else {
                return later;
            };
            let steps = u64::from(step - later.step);
            for (sum, belt) in carried.iter_mut().zip(&later.belts) {
                *sum += belt.as_ref().map_or(0, |belt| belt.now) * steps;
            }
            later.advance_to(step);
        }
        let steps = u64::from(later.step - start).max(1);
        for (sum, belt) in carried.into_iter().zip(&mut later.belts) {
            if let Some(belt) = belt {
                belt.now = sum / steps;
            }
        }
        later
    }

    /// Works out all flows again from what is in the stocks. It must be called whenever
    /// something changed, and never otherwise: looking at a region must leave no trace.
    ///
    /// Everything starts at full speed, and is then only ever slowed down until all stocks
    /// allow it. Goods never go round in a loop, so this always ends.
    pub(super) fn settle(&mut self) {
        for site in self.sites.iter_mut().flatten() {
            let stopped = site.stopped;
            if let Some(work) = &mut site.work {
                work.now = if stopped { 0 } else { work.wanted() };
            }
        }
        let sites = &self.sites;
        let stopped = |site: usize| sites[site].as_ref().is_some_and(|site| site.stopped);
        for belt in self.belts.iter_mut().flatten() {
            let still = belt.cut || stopped(belt.from.0) || stopped(belt.to.0);
            belt.now = if still { 0 } else { belt.most };
        }
        self.add_up();
        self.slow_until_possible();
        // A belt may have left goods that the one beside it could carry, so try again with more.
        // Where many belts split and meet again this could go on for long, so it stops early.
        // The flows are possible all the same, and goods left over wait in a store.
        for _ in 0..MOST_TRIES {
            let before = self.speeds();
            if !self.speed_up() {
                break;
            }
            self.slow_until_possible();
            if self.speeds() == before {
                break;
            }
        }
        self.plan_change();
    }

    /// Slows work and belts until every stock allows what flows into and out of it.
    fn slow_until_possible(&mut self) {
        let order = std::mem::take(&mut self.order);
        loop {
            let mut slowed = false;
            // Being blocked travels up the belts, and being short travels down.
            for &site in order.iter().rev() {
                slowed |= self.slow_down(site, Side::Into);
            }
            for &site in &order {
                slowed |= self.slow_down(site, Side::Out);
            }
            if !slowed {
                break;
            }
        }
        self.order = order;
    }

    fn speeds(&self) -> Vec<u64> {
        self.belts.iter().flatten().map(|belt| belt.now).collect()
    }

    /// Lets work go at full speed again, and each belt that shares a stock with others carry
    /// what they leave over there. The other belts may carry all they can. Returns whether any
    /// belt shares a stock, because otherwise nothing changes.
    fn speed_up(&mut self) -> bool {
        let mut shares = false;
        let mut speeds = Vec::with_capacity(self.belts.len());
        for belt in &self.belts {
            let Some(belt) = belt else {
                speeds.push(0);
                continue;
            };
            let mut speed = belt.most;
            let site = |index: usize| self.sites[index].as_ref();
            if let (Some(from), Some(to)) = (site(belt.from.0), site(belt.to.0)) {
                if belt.cut || from.stopped || to.stopped {
                    speed = 0;
                }
                let (from, to) = (&from.stocks[belt.from.1], &to.stocks[belt.to.1]);
                if from.to.len() > 1 || to.from.len() > 1 {
                    shares = true;
                    // Both ends count, or a blocked belt would claim its share again.
                    let more = from.may_leave().saturating_sub(from.out);
                    let more = more.min(to.may_enter().saturating_sub(to.into));
                    speed = speed.min(belt.now + more);
                }
            }
            speeds.push(speed);
        }
        if shares {
            for site in self.sites.iter_mut().flatten().filter(|site| !site.stopped) {
                if let Some(work) = &mut site.work {
                    work.now = work.wanted();
                }
            }
            for (belt, speed) in self.belts.iter_mut().zip(speeds) {
                if let Some(belt) = belt {
                    belt.now = speed;
                }
            }
            self.add_up();
        }
        shares
    }

    /// Notes when the flows can no longer go on.
    pub(super) fn plan_change(&mut self) {
        self.next_change = self.lasts().map(|steps| {
            let steps = u32::try_from(steps).unwrap_or(u32::MAX);
            self.step.saturating_add(steps)
        });
    }

    /// Adds up what flows into and out of every stock, from the speeds of the work and belts.
    pub(super) fn add_up(&mut self) {
        for site in self.sites.iter_mut().flatten() {
            for stock in &mut site.stocks {
                (stock.into, stock.out) = (0, 0);
            }
            if let Some(speed) = site.work.as_ref().map(|work| work.now) {
                site.work_at(speed);
            }
        }
        for belt in self.belts.iter().flatten() {
            if let Some(site) = &mut self.sites[belt.from.0] {
                site.stocks[belt.from.1].out += belt.now;
            }
            if let Some(site) = &mut self.sites[belt.to.0] {
                site.stocks[belt.to.1].into += belt.now;
            }
        }
    }

    /// Slows what flows into full stocks of this building, or out of empty ones.
    fn slow_down(&mut self, index: usize, side: Side) -> bool {
        let mut slowed = false;
        let stocks = self.sites[index].as_ref().map_or(0, |s| s.stocks.len());
        for number in 0..stocks {
            // What it makes comes last. If that is blocked, it also uses less.
            let number = match side {
                Side::Into => stocks - 1 - number,
                Side::Out => number,
            };
            let Some(site) = &mut self.sites[index] else {
                break;
            };
            let stock = &mut site.stocks[number];
            let (now, most) = match side {
                Side::Into => (stock.into, stock.may_enter()),
                Side::Out => (stock.out, stock.may_leave()),
            };
            if now <= most {
                continue;
            }
            slowed = true;
            // Goods come and go by belt, except for what the building uses and makes itself.
            let by_belt = match (&site.work, side) {
                (None, _) => true,
                (Some(work), Side::Into) => number != work.takes.len(),
                (Some(work), Side::Out) => number == work.takes.len(),
            };
            if by_belt {
                let mut belts = match side {
                    Side::Into => stock.from.clone(),
                    Side::Out => stock.to.clone(),
                };
                match side {
                    Side::Into => self.share(&mut belts, most),
                    Side::Out => {
                        let most = self.serve_first(&mut belts, most);
                        self.share_out(belts, most);
                    }
                }
            } else if let Some(work) = &site.work {
                let count = work.takes.get(number).copied().unwrap_or(work.makes);
                site.work_at(most / u64::from(count));
            }
        }
        slowed
    }

    /// Gives the belt that comes first all it can carry of this, and takes it off the list.
    /// Returns what is left for the others.
    fn serve_first(&mut self, belts: &mut Vec<usize>, most: u64) -> u64 {
        let belt = |index: usize| self.belts[index].as_ref();
        let first = |&index: &usize| belt(index).is_some_and(|belt| belt.first);
        let Some(place) = belts.iter().position(first) else {
            return most;
        };
        let index = belts.remove(place);
        let speed = belt(index).map_or(0, |belt| belt.now).min(most);
        self.carry_at(index, speed);
        most - speed
    }

    /// Splits this much evenly between the belts that take goods away, or between the buildings
    /// at their ends if each of those counts once.
    fn share_out(&mut self, mut belts: Vec<usize>, mut most: u64) {
        if !self.ends_once {
            self.share(&mut belts, most);
            return;
        }
        // For each building at an end, what its belts could carry now.
        let mut ends: Vec<(usize, u64, Vec<usize>)> = Vec::new();
        for index in belts {
            let Some(Belt { to, now, .. }) = &self.belts[index] else {
                continue;
            };
            match ends.iter_mut().find(|(end, ..)| *end == to.0) {
                Some((_, carries, belts)) => {
                    *carries += now;
                    belts.push(index);
                }
                None => ends.push((to.0, *now, vec![index])),
            }
        }
        ends.sort_by_key(|&(_, carries, _)| carries);
        let count = ends.len();
        for (done, (_, carries, mut belts)) in ends.into_iter().enumerate() {
            let part = carries.min(most.div_ceil((count - done) as u64));
            self.share(&mut belts, part);
            most -= part;
        }
    }

    /// Splits this much evenly between some belts. What one cannot carry goes to the others.
    fn share(&mut self, belts: &mut [usize], mut most: u64) {
        // The slowest first, so that what it leaves over is known. Equal ones stay in order.
        belts.sort_by_key(|&index| self.belts[index].as_ref().map(|belt| belt.now));
        for (done, &index) in belts.iter().enumerate() {
            let even = most.div_ceil((belts.len() - done) as u64);
            let now = self.belts[index].as_ref().map_or(0, |belt| belt.now);
            self.carry_at(index, now.min(even));
            most -= now.min(even);
        }
    }

    /// Sets the flow of a belt, and with it that of the stocks at its ends.
    fn carry_at(&mut self, index: usize, speed: u64) {
        let Some(Belt { from, to, now, .. }) = &mut self.belts[index] else {
            return;
        };
        let before = std::mem::replace(now, speed);
        if let Some(site) = &mut self.sites[from.0] {
            let out = &mut site.stocks[from.1].out;
            *out = *out - before + speed;
        }
        if let Some(site) = &mut self.sites[to.0] {
            let into = &mut site.stocks[to.1].into;
            *into = *into - before + speed;
        }
    }

    /// For how many steps all the flows can go on. `None` if for ever.
    pub(super) fn lasts(&self) -> Option<u64> {
        let sites = self.sites.iter().flatten();
        let stocks = sites.clone().flat_map(|site| &site.stocks);
        let deposits = sites.filter_map(|site| {
            let work = site.work.as_ref()?;
            // An empty one never changes again.
            work.left.filter(|&left| left > 0)?.checked_div(work.now)
        });
        stocks.filter_map(Stock::lasts).chain(deposits).min()
    }

    /// What a building is doing, and what holds it up.
    pub fn working(&self, site: SiteId) -> Result<Working, Refused> {
        let site = self.site(site)?;
        if site.stopped {
            return Ok(Working::Stopped);
        }
        let Some(work) = &site.work else {
            return Ok(Working::Stores);
        };
        if work.left == Some(0) {
            return Ok(Working::Dry);
        }
        if work.now == work.wanted() {
            return Ok(Working::Fully);
        }
        let made = &site.stocks[work.takes.len()];
        let most = work.most * u64::from(work.makes);
        let full = made.room - made.grains < most && made.out < most;
        let used = site.stocks.iter().zip(&work.takes);
        // Little also flows into a store that is full, so the emptiest is the one that is short.
        let short = used
            .filter(|(stock, count)| stock.into < work.most * u64::from(**count))
            .min_by_key(|(stock, count)| stock.grains / u64::from(**count));
        Ok(match short {
            Some((stock, _)) if !full => Working::Short(stock.good),
            _ => Working::Blocked,
        })
    }
}

#[derive(Clone, Copy)]
enum Side {
    Into,
    Out,
}
