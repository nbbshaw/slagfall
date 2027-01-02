//! A region that has been settled. Falls still cut its belts, and its administrator mends them.
//!
//! It never looks at single steps, only at the moments when something happens, so a region that
//! nobody watches costs almost nothing. A watched one runs the same code, only in smaller jumps.

mod rules;
mod saved;

use slagfall_planet::Region;

pub use rules::{Priority, PriorityRules, SettledRules};

use crate::chains::Chains;
use crate::falls::{Zone, forecast};
use crate::point::Point;
use crate::sim::Sim;
use crate::{Outcome, Rules, STEPS_PER_SECOND};

/// Raise this when `SettledRules` or what a save holds of a settled region changes shape or
/// meaning.
pub(crate) const VERSION: u32 = 2;

/// Leaves room to count what follows a fall. It is about seven years from the start.
const LAST_START: u32 = u32::MAX / 2;

/// What the player left behind, without crews, metal on the ground or a clock of its own.
/// Nothing here is damaged but the belts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settled {
    step: u32,
    seed: u64,
    rules: Rules,
    /// The fall it was settled after. Later ones are as heavy as this.
    last_fall: u32,
    region: Region,
    pad: Point,
    /// The administrator keeps them whole, so only where they stand matters.
    shields: Vec<Point>,
    chains: Chains,
    /// When the next fall begins, if it is known.
    fall_starts: Option<u32>,
    /// No other fall can begin before this.
    fall_ends: u32,
    /// The slag still to come down, by the step it lands on.
    landings: Vec<Zone>,
    /// For mending after this fall.
    metal: u32,
    /// From earlier falls. It is spent once `metal` is gone.
    saved_metal: u32,
    next_mending: Option<u32>,
    /// The one that counts for this fall.
    priority_now: Priority,
    /// The one that counts from the next fall on.
    priority: Priority,
    /// The goods that were used up to grow.
    grown: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettledEvent {
    pub step: u32,
    pub kind: SettledEventKind,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SettledEventKind {
    BeltCut {
        belt: u32,
        x: i32,
        y: i32,
    },
    /// `cuts` are the ones left. It carries goods again once there are none.
    BeltMended {
        belt: u32,
        metal: u32,
        cuts: u32,
    },
    GoodsSent {
        goods: String,
        count: u32,
    },
    /// They were used up to grow.
    GoodsGrown {
        goods: String,
        count: u32,
    },
}

/// Why a fall cannot come. Nothing has changed then.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FallRefused {
    /// Falls are counted from 1.
    NoSuchFall,
    /// It would begin now or in the past.
    TooLate,
    /// The fall before it is not over by then.
    TooSoon,
    /// Beyond the steps that can be counted.
    TooLongAway,
}

impl Sim {
    /// Hands the region to an administrator, who first finishes and repairs every
    /// building and shield. Cut belts wait until after the next fall.
    /// `None` until the player has won it, or if the rules leave out belts or settled regions.
    pub fn settle(&self) -> Option<Settled> {
        let rules = self.rules.settled.as_ref()?;
        if self.clock.outcome != Some(Outcome::Survived) {
            return None;
        }
        let mut chains = self.chains.clone()?;
        chains.finish_everything(rules.empty_deposit_percent);

        Some(Settled {
            step: self.clock.step,
            seed: self.seed,
            rules: self.rules.clone(),
            last_fall: self.clock.fall,
            region: self.region.clone(),
            pad: self.pad.at,
            shields: self.shields.iter().map(|shield| shield.at).collect(),
            chains,
            fall_starts: None,
            fall_ends: self.clock.step,
            landings: Vec::new(),
            metal: 0,
            saved_metal: 0,
            next_mending: None,
            priority_now: Priority::default(),
            priority: Priority::default(),
            grown: 0,
        })
    }
}

impl Settled {
    pub fn step(&self) -> u32 {
        self.step
    }

    /// Announces the next fall. The whole planet shares one clock, so whoever keeps it says when
    /// each fall begins. `fall` decides the luck, and never how much slag there is.
    pub fn expect_fall(&mut self, fall: u32, starts_on_step: u32) -> Result<(), FallRefused> {
        if fall == 0 {
            return Err(FallRefused::NoSuchFall);
        }
        if starts_on_step <= self.step {
            return Err(FallRefused::TooLate);
        }
        if self.fall_starts.is_some() || starts_on_step < self.fall_ends {
            return Err(FallRefused::TooSoon);
        }
        if starts_on_step > LAST_START {
            return Err(FallRefused::TooLongAway);
        }
        let mut rules = self.rules.clone();
        rules.falls.first_zones = self.rules.falls.zones_in(self.last_fall);
        rules.falls.first_slag = self.rules.falls.slag_in(self.last_fall);
        rules.falls.extra_zones = 0;
        rules.falls.extra_slag = 0;
        // They are in the sum already.
        rules.falls.danger_slag = 0;
        rules.falls.heavy = None;
        let coming = forecast(
            self.seed,
            fall,
            starts_on_step,
            &rules,
            &self.region,
            self.pad,
        );
        // Pieces of the fall before may still be in the air. Those that land together keep their
        // order, as in a full run.
        self.landings.extend(coming);
        self.landings.sort_by_key(|zone| zone.lands_on_step);
        self.fall_starts = Some(starts_on_step);
        self.fall_ends = starts_on_step + self.rules.phases.fall_seconds * STEPS_PER_SECOND;
        Ok(())
    }

    /// Moves time on to this step, in one jump or many: the result is the same. Does nothing if
    /// that step has passed.
    pub fn advance_to(&mut self, step: u32) -> Vec<SettledEvent> {
        let mut events = Vec::new();
        while let Some(moment) = self.next_moment().filter(|&moment| moment <= step) {
            self.move_on_to(moment);
            let kinds = self.act();
            events.extend(
                kinds
                    .into_iter()
                    .map(|kind| SettledEvent { step: moment, kind }),
            );
        }
        if step > self.step {
            self.move_on_to(step);
        }
        events
    }

    /// Whole goods of this kind on the pad.
    pub fn goods_on_pad(&self, goods: &str) -> u32 {
        let rules = self.rules.chains.as_ref();
        rules.map_or(0, |rules| self.chains.on_pad(rules, goods))
    }

    /// Counts from the next fall on.
    pub fn set_priority(&mut self, priority: Priority) {
        self.priority = priority;
    }

    /// The one that was chosen last. It may only count from the next fall on.
    pub fn priority(&self) -> Priority {
        self.priority
    }

    /// What its goods have added to the next level of the colony.
    pub fn growth_points(&self) -> u32 {
        let rules = self.rules.settled.as_ref().expect("settling needs it");
        self.grown / rules.goods_a_growth_point
    }

    /// The metal from earlier falls that is there for mending.
    pub fn saved_metal(&self) -> u32 {
        self.saved_metal
    }

    /// The belts that carry nothing until they are mended, oldest first.
    pub fn cut_belts(&self) -> Vec<u32> {
        self.chains.cut_belts()
    }

    /// The drills whose deposit is empty, so that they bring only a little.
    pub fn drills_on_empty(&self) -> Vec<u32> {
        self.chains.drills_on_empty()
    }

    fn move_on_to(&mut self, step: u32) {
        self.chains.advance_to(step);
        self.step = step;
    }

    fn next_moment(&self) -> Option<u32> {
        let landing = self.landings.first().map(|zone| zone.lands_on_step);
        [self.fall_starts, landing, self.next_mending]
            .into_iter()
            .flatten()
            .min()
    }

    /// What happens on this step, once the goods have moved.
    fn act(&mut self) -> Vec<SettledEventKind> {
        if self.fall_starts == Some(self.step) {
            return self.start_fall();
        }
        if self.next_mending == Some(self.step) {
            return self.mend().into_iter().collect();
        }
        let zone = self.landings.remove(0);
        self.land(&zone)
    }

    /// Mending stops until the fall is over. Metal that is left is saved, or gone.
    fn start_fall(&mut self) -> Vec<SettledEventKind> {
        self.fall_starts = None;
        let rules = self.rules.settled.as_ref().expect("settling needs it");
        let before = rules.of(self.priority_now);
        if self.saved_metal < before.metal_saved {
            self.saved_metal = (self.saved_metal + self.metal).min(before.metal_saved);
        }
        self.priority_now = self.priority;
        let now = rules.of(self.priority_now);
        self.metal = now.metal_a_fall;
        self.next_mending = Some(self.fall_ends + rules.mending_waits_seconds * STEPS_PER_SECOND);
        let part = |percent: u32| rules.goods_sent_a_fall * percent / 100;
        let chains = self.rules.chains.as_ref().expect("settling needs it");
        let sent = (self.chains).send_goods(chains, part(now.goods_sent_percent));
        let most = part(now.goods_grown_percent).min(rules.most_grown() - self.grown);
        let grown = self.chains.send_goods(chains, most);
        self.grown += grown.iter().map(|(_, count)| count).sum::<u32>();
        let sent = sent.into_iter();
        let sent = sent.map(|(goods, count)| SettledEventKind::GoodsSent { goods, count });
        let grown = grown.into_iter();
        let grown = grown.map(|(goods, count)| SettledEventKind::GoodsGrown { goods, count });
        sent.chain(grown).collect()
    }

    fn land(&mut self, zone: &Zone) -> Vec<SettledEventKind> {
        let radius = self.rules.shields.radius;
        let covered = |at: Point| self.shields.iter().any(|shield| shield.within(radius, at));
        if covered(zone.lands_at) {
            return Vec::new();
        }
        let rules = self.rules.chains.as_ref().expect("settling needs it");
        let cuts = self.chains.cut_by(zone, &rules.belts, covered).into_iter();
        cuts.map(|(belt, Point { x, y })| SettledEventKind::BeltCut { belt, x, y })
            .collect()
    }

    /// One belt, the one cut nearest to the pad. If the metal is not enough for all its cuts, the
    /// rest wait for the next fall.
    fn mend(&mut self) -> Option<SettledEventKind> {
        let price = self.rules.chains.as_ref()?.belts.mend_metal;
        let wait = self.rules.settled.as_ref()?.seconds_between_belts * STEPS_PER_SECOND;
        self.next_mending = None;
        let (belt, mended, cuts) =
            self.chains
                .mend_nearest(self.pad, price, self.metal + self.saved_metal)?;
        let metal = mended * price;
        // What would be gone after this fall goes first.
        let saved = metal.saturating_sub(self.metal);
        self.saved_metal -= saved;
        self.metal -= metal - saved;
        // None at the end of all steps that can be counted.
        self.next_mending = self.step.checked_add(wait);
        Some(SettledEventKind::BeltMended { belt, metal, cuts })
    }
}
