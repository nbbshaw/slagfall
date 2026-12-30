//! Working out the flows, and moving time on.

use super::{Belt, Production, Refused, Site, SiteId, Stock, Work, Working};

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
        self.left.map_or(self.most, |left| left.min(self.most))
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

    /// Works out all flows again from what is in the stocks. It must be called whenever
    /// something changed, and never otherwise: looking at a region must leave no trace.
    ///
    /// Everything starts at full speed, and is then only ever slowed down until all stocks
    /// allow it. Goods never go round in a loop, so this ends after a few rounds.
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
        self.plan_change();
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
                self.share(&mut belts, most);
            } else if let Some(work) = &site.work {
                let count = work.takes.get(number).copied().unwrap_or(work.makes);
                site.work_at(most / u64::from(count));
            }
        }
        slowed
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
            work.left?.checked_div(work.now)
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
        let mut used = site.stocks.iter().zip(&work.takes);
        let short = used.find(|(stock, count)| stock.into < work.most * u64::from(**count));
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
