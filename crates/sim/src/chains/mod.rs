//! Goods: drills dig them up, workshops turn them into others, and belts carry them.
//!
//! What flows where is worked out in [`crate::production`]. This folder ties it to the buildings
//! on the map, and holds the belts that slag cuts and crews mend.

mod belt;
mod magazines;
mod messages;
mod rules;
mod settled;
mod splits;
mod stores;

use serde::{Deserialize, Serialize};

use belt::{Belt, Line, spot};
use magazines::Magazine;
pub use messages::*;
pub use rules::*;
use splits::Split;
pub use splits::SplitRules;
pub(crate) use splits::VERSION as SPLITS_VERSION;

use crate::buildings::{BuildingKind, Tiles};
use crate::crews::Task;
use crate::falls::Zone;
use crate::paths::Turns;
use crate::paths::{TILES, Ways, centre_of, index_of};
use crate::point::Point;
use crate::production::{Deposit, Good, LongRun, Plan, Production, SiteId, Working};
use crate::save::{ensure, is_on_map};
use crate::shields::Toll;
use crate::sim::{Sim, on_map};
use crate::{EventKind, FinishedReason, Phase, RefusedReason, Rules, STEPS_PER_SECOND};

/// Raise this when what a save holds of this feature changes shape.
pub(crate) const VERSION: u32 = 1;

/// Far more than anyone can lay in a run.
const MOST_IDS: u32 = 1_000_000_000;

const KNOWN: &str = "everything here is kept in step with the flows";

/// `None` in [`Sim`] while the feature is off.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Chains {
    flows: Production,
    pad: SiteId,
    /// Oldest first.
    works: Vec<WorkPlace>,
    /// Oldest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    magazines: Vec<Magazine>,
    /// Storehouses, oldest first. Left out while there are none, as in every save from before them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    stores: Vec<StorePlace>,
    belts: Vec<Belt>,
    /// The highest id given to a belt so far.
    last_belt: u32,
    /// What is left of each deposit in the rules. While a drill stands on one, the flows know
    /// better.
    left: Vec<Deposit>,
    #[serde(skip)]
    long_run: LongRun,
}

/// A drill or a workshop.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct WorkPlace {
    building: u32,
    flow: SiteId,
    /// The place in the list of the deposit under a drill.
    deposit: Option<usize>,
    /// Whether the player has been told that the deposit is empty.
    told_empty: bool,
}

/// A building that only keeps goods.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StorePlace {
    building: u32,
    flow: SiteId,
}

/// A belt that could be laid, or that could move.
struct Plans {
    line: Line,
    good: Good,
    /// What is left to pay.
    metal: u32,
    /// What comes back, for a shorter route of a belt that still waits.
    refund: u32,
    /// The belt between the same ends.
    moves: Option<u32>,
    /// Whether it would be a second belt between the same ends. Only the older of two could ever
    /// move.
    is_second: bool,
    /// Whether it leaves another belt.
    is_split: bool,
}

impl Plans {
    fn route(&self) -> BeltRoute {
        BeltRoute {
            route: self.line.corners(),
            tiles: self.line.length(),
            metal: self.metal,
            refund: self.refund,
            moves: self.moves,
            refused: None,
        }
    }
}

impl ChainRules {
    fn good(&self, name: &str) -> Good {
        let place = self.goods.iter().position(|other| other == name);
        Good(place.expect("the rules name only goods that exist") as u16)
    }

    fn name(&self, good: Good) -> String {
        self.goods[usize::from(good.0)].clone()
    }

    fn pad_goods(&self) -> Vec<Good> {
        self.pad.goods.iter().map(|name| self.good(name)).collect()
    }
}

impl BeltRules {
    fn price(&self, line: &Line) -> u32 {
        self.price_of(line.length())
    }

    /// Even a belt between neighbours costs something.
    fn price_of(&self, tiles: u32) -> u32 {
        tiles.div_ceil(self.tiles_per_metal).max(1)
    }

    fn steps_to_lay(&self, line: &Line) -> u32 {
        (line.length() * STEPS_PER_SECOND).div_ceil(self.tiles_laid_per_second)
    }
}

impl Chains {
    pub(crate) fn new(rules: &Rules) -> Option<Self> {
        let splits_are_on = rules.splits.is_some();
        let rules = rules.chains.as_ref()?;
        let mut flows = Production::new(0);
        if splits_are_on {
            flows.count_ends_once();
        }
        let pad = flows.add_site(Plan::Store {
            goods: rules.pad_goods(),
            holds: rules.pad.holds,
        });
        let left = rules.deposits.iter().map(|all| Deposit::new(all.holds));
        Some(Self {
            pad: pad.expect("the rules are checked"),
            flows,
            works: Vec::new(),
            magazines: Vec::new(),
            stores: Vec::new(),
            belts: Vec::new(),
            last_belt: 0,
            left: left.collect(),
            long_run: LongRun::default(),
        })
    }

    fn work_of(&self, building: u32) -> Option<&WorkPlace> {
        self.works.iter().find(|work| work.building == building)
    }

    /// Where goods for this end of a belt go. `None` stands for the landing pad.
    fn flow_of(&self, end: Option<u32>) -> Option<SiteId> {
        match end {
            None => Some(self.pad),
            Some(building) => {
                let work = self.work_of(building).map(|work| work.flow);
                work.or_else(|| self.store_of(building)).or_else(|| {
                    let mut magazines = self.magazines.iter();
                    Some(magazines.find(|one| one.building == building)?.flow)
                })
            }
        }
    }

    /// The drill on a deposit.
    fn drill_on(&self, deposit: usize) -> Option<&WorkPlace> {
        let mut works = self.works.iter();
        works.find(|work| work.deposit == Some(deposit))
    }

    fn left_in(&self, deposit: usize) -> Deposit {
        let drill = self.drill_on(deposit);
        let left = drill.and_then(|work| self.flows.deposit(work.flow).ok().flatten());
        left.unwrap_or(self.left[deposit])
    }

    /// Whether another belt leaves this one.
    fn is_left(&self, id: u32) -> bool {
        let mut splits = self.belts.iter().filter_map(|belt| belt.split);
        splits.any(|split| split.belt == id)
    }

    /// The buildings and belts that hold up the rest of their line to the pad, as the flows are in
    /// `later`. Up a line, that is the first building that works as fast as it can, or the belt that
    /// is full. Where stores fill and drain in turn for ever, `later` has the average of each belt but
    /// only one moment of each building, so there it is one of those that are slow now and then.
    fn slowest(&self, later: &Production) -> (Vec<u32>, Vec<u32>) {
        let carried = |belt: &Belt| later.goods_an_hour(belt.flow).unwrap_or(0);
        let (mut works, mut belts) = (Vec::new(), Vec::new());
        let to_pad = self.belts.iter().filter(|belt| belt.to.is_none());
        for last in to_pad.filter(|belt| carried(belt) > 0) {
            let mut belt = last;
            // Goods never go round in a loop, so this ends.
            while let Some(work) = self.work_of(belt.from) {
                match later.working(work.flow) {
                    Ok(Working::Fully | Working::Dry) => works.push(belt.from),
                    Ok(Working::Blocked) => belts.push(belt.id),
                    Ok(Working::Short(good)) => {
                        let brings = |one: &&Belt| {
                            let joins = later.joins(one.flow);
                            let fits = joins.is_ok_and(|joins| joins.2 == good);
                            // One that is cut or dug out sets no pace.
                            one.to == Some(belt.from) && fits && carried(one) > 0
                        };
                        // The one that brings least gains most from help.
                        let feeders = self.belts.iter().filter(brings);
                        if let Some(least) = feeders.min_by_key(|one| carried(one)) {
                            belt = least;
                            continue;
                        }
                    }
                    Ok(Working::Stopped | Working::Stores) | Err(_) => {}
                }
                break;
            }
        }
        (works, belts)
    }
}

fn both_or_neither(x: Option<i32>, y: Option<i32>) -> Result<Option<(i32, i32)>, RefusedReason> {
    match (x, y) {
        (Some(x), Some(y)) => Ok(Some((x, y))),
        (None, None) => Ok(None),
        _ => Err(RefusedReason::NotUnderstood),
    }
}

/// Orders and previews.
impl Sim {
    pub(crate) fn order_chain(&mut self, order: &ChainOrder) -> Result<(), RefusedReason> {
        match *order {
            ChainOrder::LayBelt {
                from,
                to,
                bend_x,
                bend_y,
            } => self.lay_belt(from, to, both_or_neither(bend_x, bend_y)?),
            ChainOrder::SplitBelt {
                belt,
                x,
                y,
                to,
                bend_x,
                bend_y,
            } => {
                let bend = both_or_neither(bend_x, bend_y)?;
                self.split_belt(belt, (x, y), to, bend)
            }
            ChainOrder::SetBeltFirst { belt, on } => self.set_belt_first(belt, on),
            ChainOrder::RemoveBelt { belt } => {
                self.find_belt(belt)?;
                self.remove_belt(belt);
                Ok(())
            }
            ChainOrder::RepairBelt { crew, belt } => {
                let line = &self.belts()[self.find_belt(belt)?].line;
                if !line.is_cut() {
                    return Err(RefusedReason::NothingToRepair);
                }
                let found = self.crews.iter().find(|other| other.id == crew);
                let from = found.ok_or(RefusedReason::NoSuchCrew)?.at;
                let cut = line.nearest_cut(from).expect("the line is cut");
                self.order_crew(crew, Task::RepairBelt { belt }, cut)
            }
        }
    }

    /// Where a belt would go, and whether an order for it would be allowed now. `None` if there
    /// are no belts.
    pub fn belt_route(
        &self,
        from: u32,
        to: Option<u32>,
        bend: Option<(i32, i32)>,
    ) -> Option<BeltRoute> {
        self.chains.as_ref()?;
        Some(self.show_plans(self.plan_belt(from, to, bend, None)))
    }

    fn show_plans(&self, plans: Result<Plans, RefusedReason>) -> BeltRoute {
        let refused = match &plans {
            _ if self.clock.outcome.is_some() => Some(RefusedReason::RunOver),
            Ok(plans) => self.may_lay(plans).err(),
            Err(why) => Some(*why),
        };
        let route = plans.map_or_else(BeltRoute::nowhere, |plans| plans.route());
        BeltRoute { refused, ..route }
    }

    /// Everything that could use what this building makes. `None` stands for the landing pad.
    pub fn belt_ends(&self, from: u32) -> Vec<Option<u32>> {
        let works = self.chains.iter().flat_map(|chains| &chains.works);
        let magazines = self.chains.iter().flat_map(|chains| &chains.magazines);
        let ends = works.map(|work| work.building).chain(self.store_ids());
        let ends = ends.chain(magazines.map(|one| one.building));
        let ends = ends.map(Some).chain([None]);
        ends.filter(|&to| self.goods_between(from, to).is_ok())
            .collect()
    }

    /// What a belt between them would carry.
    fn goods_between(&self, from: u32, to: Option<u32>) -> Result<Good, RefusedReason> {
        let rules = self.rules.chains.as_ref();
        let rules = rules.ok_or(RefusedReason::NoSuchBuilding)?;
        let made = &self.work_done_by(from)?.ok_or(RefusedReason::WrongGoods)?;
        let made = &made.makes.goods;
        let fits = match to {
            None => rules.pad.goods.contains(made),
            Some(to) => {
                let (work, store) = (self.work_done_by(to)?, self.storehouse(to)?);
                work.is_some_and(|work| work.takes.iter().any(|taken| taken.goods == *made))
                    || store.is_some_and(|store| store.goods.contains(made))
                    || self.magazine_of(to).is_some_and(|(kept, _)| kept == made)
            }
        };
        if fits {
            Ok(rules.good(made))
        } else {
            Err(RefusedReason::WrongGoods)
        }
    }

    /// `None` if this building does nothing with goods.
    fn work_done_by(&self, building: u32) -> Result<Option<&Work>, RefusedReason> {
        Ok(self.work_of_kind(&self.kind_of_building(building)?.name))
    }

    fn work_of_kind(&self, name: &str) -> Option<&Work> {
        let mut kinds = self.rules.chains.iter().flat_map(|all| &all.kinds);
        let kind = kinds.find(|kind| kind.building.name == name)?;
        Some(&kind.work)
    }

    /// Reasons that depend on the place come first, so that a player with too little metal
    /// still sees the route. `leaves_at` is the middle of a tile where it leaves another belt from
    /// the same building.
    fn plan_belt(
        &self,
        from: u32,
        to: Option<u32>,
        bend: Option<(i32, i32)>,
        leaves_at: Option<Point>,
    ) -> Result<Plans, RefusedReason> {
        let good = self.goods_between(from, to)?;
        let bend = bend.map(|(x, y)| on_map(x, y)).transpose()?;
        if bend.is_some_and(|bend| !self.is_seen(bend)) {
            return Err(RefusedReason::NotSeen);
        }
        let start = match leaves_at {
            Some(at) => Some(Tiles::one(at)),
            None => self.tiles_of(from),
        };
        let line = start.and_then(|start| self.find_line(start, to, bend));
        let line = line.ok_or(RefusedReason::NoRoute)?;
        let rules = self.rules.chains.as_ref().expect("there are goods");
        let one_only = rules.belts.wait_and_move;
        let between = |belt: &&Belt| one_only && belt.from == from && belt.to == to;
        let between: Vec<&Belt> = self.belts().iter().filter(between).collect();
        let mut whole = between.iter().copied().filter(|belt| belt.split.is_none());
        let same = whole.next().filter(|_| leaves_at.is_none());
        let price = rules.belts.price(&line);
        let paid = same.map_or(0, |belt| rules.belts.price(&belt.line));
        let waits = same.is_some_and(|belt| belt.waits);
        Ok(Plans {
            metal: price.saturating_sub(paid),
            refund: if waits { paid.saturating_sub(price) } else { 0 },
            moves: same.map(|belt| belt.id),
            is_second: same.is_none() && !between.is_empty(),
            is_split: leaves_at.is_some(),
            line,
            good,
        })
    }

    fn may_lay(&self, plans: &Plans) -> Result<(), RefusedReason> {
        let moves = plans
            .moves
            .map(|id| &self.belts()[self.find_belt(id).expect(KNOWN)]);
        let is_time = match self.clock.phase {
            Phase::Calm => true,
            // One that lies there can't get out of the way of slag.
            Phase::Warning => moves.is_none(),
            Phase::Fall => false,
            // It waits for the calm. Otherwise laying a new belt would beat sending a crew to mend
            // one. One that works already doesn't stop for that, and has no full price to give back.
            Phase::Salvage => {
                let rules = self.rules.chains.as_ref().expect(KNOWN);
                rules.belts.wait_and_move
                    && self.clock.fall < self.last_fall()
                    && moves.is_none_or(|belt| belt.waits)
                    && !plans.is_split
            }
        };
        if !is_time {
            return Err(RefusedReason::NotNow);
        }
        if plans.is_second {
            return Err(RefusedReason::SameBelt);
        }
        if let Some(belt) = moves {
            if belt.line.is_cut() {
                return Err(RefusedReason::BeltIsCut);
            }
            // They would be left without the way that they share.
            let chains = self.chains.as_ref().expect(KNOWN);
            if chains.is_left(belt.id) {
                return Err(RefusedReason::BeltSplits);
            }
            if belt.line == plans.line {
                return Err(RefusedReason::SameBelt);
            }
        }
        if self.salvage.metal < plans.metal {
            return Err(RefusedReason::NotEnoughMetal);
        }
        Ok(())
    }

    /// A short way over ground that has been seen, round everything that stands on it. Belts may
    /// cross. It is the shortest between the middles of the ends, so another could leave from a
    /// better side and save a tile or two.
    fn find_line(&self, start: Tiles, to: Option<u32>, bend: Option<Point>) -> Option<Line> {
        let end = match to {
            Some(to) => Some(self.tiles_of(to)?),
            None => None,
        };
        let is_start = |tile: usize| start.contain(centre_of(tile));
        let is_end = |tile: usize| match end {
            Some(end) => end.contain(centre_of(tile)),
            None => self.is_on_pad(Tiles::one(centre_of(tile))),
        };
        let taken: Vec<bool> = (0..TILES)
            .map(|tile| {
                let at = Tiles::one(centre_of(tile));
                self.is_on_pad(at) || self.something_stands_on(at) || !self.is_seen(centre_of(tile))
            })
            .collect();
        let ways = Ways::new(&self.region);
        let lay = |stops: [Point; 2], is_open: &dyn Fn(usize) -> bool| {
            ways.lay(
                &stops,
                |tile| taken[tile] && !is_open(tile),
                Turns::SidesOnly,
            )
        };
        let (from, to) = (start.middle(), end.map_or(self.pad.at, Tiles::middle));
        // A bend on what the belt joins is no bend.
        let bend = bend.filter(|&at| !is_start(index_of(at)) && !is_end(index_of(at)));
        let way = match bend {
            Some(bend) if taken[index_of(bend)] => return None,
            Some(bend) => {
                let mut way = lay([from, bend], &is_start)?;
                way.extend(lay([bend, to], &is_end)?);
                way
            }
            None => lay([from, to], &|tile| is_start(tile) || is_end(tile))?,
        };
        // From the last tile of the one to the first of the other.
        let first = way.iter().rposition(|&tile| is_start(tile))?;
        let last = way[first..].iter().position(|&tile| is_end(tile))?;
        Some(Line::new(way[first..=first + last].iter().copied()))
    }

    fn lay_belt(
        &mut self,
        from: u32,
        to: Option<u32>,
        bend: Option<(i32, i32)>,
    ) -> Result<(), RefusedReason> {
        let plans = self.plan_belt(from, to, bend, None)?;
        self.may_lay(&plans)?;
        self.put_belt(from, to, plans, None);
        Ok(())
    }

    /// Lays a belt if it can, and says where it goes or would have gone. Finding a way is slow,
    /// so this looks for it only once.
    pub(crate) fn try_belt(&mut self, from: u32, to: Option<u32>) -> BeltRoute {
        let plans = match self.plan_belt(from, to, None, None) {
            Ok(plans) => plans,
            Err(why) => return BeltRoute::nowhere(why),
        };
        let route = plans.route();
        let refused = self.may_lay(&plans).err();
        if refused.is_none() {
            self.put_belt(from, to, plans, None);
        }
        BeltRoute { refused, ..route }
    }

    fn put_belt(&mut self, from: u32, to: Option<u32>, plans: Plans, split: Option<Split>) {
        let Plans {
            line,
            good,
            metal,
            refund,
            moves,
            is_second: _,
            is_split: _,
        } = plans;
        let rules = self.rules.chains.as_ref().expect(KNOWN);
        let goods = rules.name(good);
        let most = rules.belts.goods_a_minute;
        let waits = self.clock.phase == Phase::Salvage;
        let starts = if waits {
            self.clock.phase_ends
        } else {
            self.clock.step
        };
        let ready_on_step = starts + rules.belts.steps_to_lay(&line);
        let Point { x, y } = line.middle();
        self.salvage.metal = self.salvage.metal - metal + refund;

        if let Some(id) = moves {
            let index = self.find_belt(id).expect(KNOWN);
            let belt = &mut self.chains.as_mut().expect(KNOWN).belts[index];
            belt.line = line;
            belt.ready_on_step = ready_on_step;
            self.tell_chain(ChainEvent::BeltMoved {
                belt: id,
                x,
                y,
                metal,
                refund,
                ready_at_step: ready_on_step,
            });
            self.belt_begins(id);
            // It has no cut, so a crew that still walks to one would go to the old way for nothing.
            self.end_tasks(Task::RepairBelt { belt: id }, FinishedReason::Repaired);
            return;
        }
        let chains = self.chains.as_mut().expect(KNOWN);
        let ends = [chains.flow_of(Some(from)), chains.flow_of(to)];
        let [giver, taker] = ends.map(|end| end.expect(KNOWN));
        let flow = chains.flows.add_belt(giver, taker, good, most);
        chains.last_belt += 1;
        let id = chains.last_belt;
        chains.belts.push(Belt {
            id,
            from,
            to,
            flow: flow.expect(KNOWN),
            ready_on_step,
            waits,
            line,
            split,
            is_passed: false,
        });
        self.tell_chain(ChainEvent::BeltLaid {
            belt: id,
            from,
            to,
            goods,
            x,
            y,
            metal,
            ready_at_step: ready_on_step,
        });
        self.belt_begins(id);
    }

    /// Call this when a belt has a new way. One of no length is ready at once.
    fn belt_begins(&mut self, id: u32) {
        let belt = &self.belts()[self.find_belt(id).expect(KNOWN)];
        let Point { x, y } = belt.line.middle();
        if belt.is_ready(self.clock.step) {
            self.tell_chain(ChainEvent::BeltReady { belt: id, x, y });
        }
        self.belt_changed(id);
        self.show_zones();
    }

    /// As calm begins, for what was ordered in the salvage.
    pub(crate) fn lay_waiting_belts(&mut self) {
        let step = self.clock.step;
        let (Some(rules), Some(chains)) = (&self.rules.chains, &mut self.chains) else {
            return;
        };
        let mut laid = Vec::new();
        for belt in chains.belts.iter_mut().filter(|belt| belt.waits) {
            belt.waits = false;
            belt.ready_on_step = step + rules.belts.steps_to_lay(&belt.line);
            laid.push(belt.id);
        }
        for id in laid {
            self.belt_begins(id);
        }
    }

    fn belts(&self) -> &[Belt] {
        self.chains.as_ref().map_or(&[], |chains| &chains.belts)
    }

    /// The buildings that each belt joins. `None` stands for the landing pad.
    pub(crate) fn belt_joins(&self) -> impl Iterator<Item = (u32, Option<u32>)> {
        self.belts().iter().map(|belt| (belt.from, belt.to))
    }

    fn find_belt(&self, id: u32) -> Result<usize, RefusedReason> {
        let found = self.belts().iter().position(|belt| belt.id == id);
        found.ok_or(RefusedReason::NoSuchBelt)
    }

    /// The metal that taking it up would give back now.
    fn belt_refund(&self, belt: &Belt) -> u32 {
        let rules = &self.rules.chains.as_ref().expect(KNOWN).belts;
        let chains = self.chains.as_ref().expect(KNOWN);
        chains.refund(
            belt,
            rules,
            self.rules.splits.as_ref(),
            self.refund_percent(),
        )
    }

    /// The belt must exist. A belt that leaves it keeps the way up to there.
    fn remove_belt(&mut self, id: u32) {
        let index = self.find_belt(id).expect(KNOWN);
        let metal = self.belt_refund(&self.belts()[index]);
        let step = self.clock.step;
        let rules = &self.rules.chains.as_ref().expect(KNOWN).belts;
        let chains = self.chains.as_mut().expect(KNOWN);
        let belt = chains.belts.remove(index);
        chains.flows.remove_belt(belt.flow).expect(KNOWN);
        chains.hand_over(&belt, rules, step);
        self.salvage.metal += metal;
        let Point { x, y } = belt.line.middle();
        self.tell_chain(ChainEvent::BeltRemoved {
            belt: id,
            x,
            y,
            metal,
        });
        self.end_tasks(Task::RepairBelt { belt: id }, FinishedReason::BeltRemoved);
    }

    fn tell_chain(&mut self, event: ChainEvent) {
        self.say(EventKind::Chains(event));
    }
}

/// What happens to the buildings that work with goods.
impl Sim {
    /// The deposit that a drill of this kind would dig from if it stood here. `None` for all
    /// other kinds. `Some(None)` if a drill finds nothing here.
    fn deposit_for(&self, kind: &BuildingKind, tiles: Tiles) -> Option<Option<usize>> {
        let work = self.work_of_kind(&kind.name)?;
        if !work.is_drill() {
            return None;
        }
        let deposits = self.rules.chains.iter().flat_map(|all| &all.deposits);
        let mut found = deposits.enumerate().filter(|&(index, deposit)| {
            let at = self.deposit_at(index);
            // Moving onto one that nobody has found would give it away.
            deposit.goods == work.makes.goods && tiles.contain(at) && self.has_been_seen(at)
        });
        Some(found.next().map(|(index, _)| index))
    }

    /// The middle of its tile. It may be off the map if the landing pad is near the edge.
    fn deposit_at(&self, index: usize) -> Point {
        let deposit = &self.rules.chains.as_ref().expect(KNOWN).deposits[index];
        let at = Point {
            x: self.pad.at.x + deposit.x,
            y: self.pad.at.y + deposit.y,
        };
        Tiles::one(at).middle()
    }

    fn has_been_seen(&self, deposit: Point) -> bool {
        is_on_map(deposit) && self.is_seen(deposit)
    }

    /// A drill moves onto the deposit that lies under it. An error if there is none.
    pub(crate) fn move_onto_deposit(
        &self,
        kind: &BuildingKind,
        tiles: Tiles,
    ) -> (Tiles, Result<(), RefusedReason>) {
        match self.deposit_for(kind, tiles) {
            None => (tiles, Ok(())),
            Some(None) if self.is_unseen(tiles) => (tiles, Err(RefusedReason::NotSeen)),
            Some(None) => (tiles, Err(RefusedReason::NoDeposit)),
            Some(Some(index)) => {
                let at = self.deposit_at(index);
                let tiles = Tiles::around(at, kind.width, kind.depth);
                // With an even width, one tile to the left is just as near.
                let starts = |first: i32, length: i32| (first - (1 - length % 2)..=first).rev();
                let ways = starts(tiles.y, tiles.depth).flat_map(|y| {
                    starts(tiles.x, tiles.width).map(move |x| Tiles { x, y, ..tiles })
                });
                // The most level one that is free, and the first of those that are equal.
                let best = ways.min_by_key(|&way| {
                    let rise = self.rise_under(way).unwrap_or(i32::MAX);
                    (self.is_taken(way, None), rise)
                });
                (best.unwrap_or(tiles), Ok(()))
            }
        }
    }

    /// Whether a belt lies on any of these tiles.
    pub(crate) fn belt_lies_on(&self, tiles: Tiles) -> bool {
        let covered = tiles.each().filter(|&at| is_on_map(at)).map(index_of);
        let mut covered = covered.filter(|&tile| self.belts().iter().any(|b| b.line.covers(tile)));
        covered.next().is_some()
    }

    pub(crate) fn work_placed(&mut self, building: u32) {
        self.magazine_placed(building);
        let Ok(Some(work)) = self.work_done_by(building) else {
            return;
        };
        let rules = self.rules.chains.as_ref().expect(KNOWN);
        let part = |batch: &Batch| (rules.good(&batch.goods), batch.count);
        let deposit = self.kind_of_building(building).ok().and_then(|kind| {
            let tiles = self.tiles_of(building)?;
            self.deposit_for(kind, tiles).flatten()
        });
        let chains = self.chains.as_ref().expect(KNOWN);
        let plan = Plan::Maker {
            takes: work.takes.iter().map(part).collect(),
            makes: part(&work.makes),
            batch_seconds: work.batch_seconds,
            holds: work.holds,
            deposit: deposit.map(|index| chains.left[index]),
        };
        let chains = self.chains.as_mut().expect(KNOWN);
        let flow = chains.flows.add_site(plan).expect(KNOWN);
        chains.works.push(WorkPlace {
            building,
            flow,
            deposit,
            // An old hole needs no news.
            told_empty: deposit.is_some_and(|index| chains.left[index] == Deposit::new(0)),
        });
        self.work_changed(building);
    }

    /// Takes away every belt that starts or ends at this building.
    pub(crate) fn remove_belts_of(&mut self, building: u32) {
        let joined = self.belts().iter().filter(|belt| belt.joins(building));
        let belts = joined.map(|belt| belt.id);
        for belt in belts.collect::<Vec<_>>() {
            self.remove_belt(belt);
        }
    }

    /// Takes the belts away before the building, while their ends still exist.
    pub(crate) fn work_removed(&mut self, building: u32) {
        self.remove_belts_of(building);
        let Some(chains) = &mut self.chains else {
            return;
        };
        let place = chains.magazines.iter().position(|m| m.building == building);
        if let Some(place) = place {
            let magazine = chains.magazines.remove(place);
            chains.flows.remove_site(magazine.flow).expect(KNOWN);
        }
        let place = chains.works.iter().position(|w| w.building == building);
        if let Some(place) = place {
            let work = chains.works.remove(place);
            if let Some(index) = work.deposit {
                let left = chains.flows.deposit(work.flow).expect(KNOWN);
                chains.left[index] = left.expect(KNOWN);
            }
            chains.flows.remove_site(work.flow).expect(KNOWN);
        }
        if let Some(flow) = chains.store_of(building) {
            chains.stores.retain(|store| store.building != building);
            chains.flows.remove_site(flow).expect(KNOWN);
        }
    }

    /// Call this whenever a building may have broken, been repaired, been upgraded or become ready,
    /// or a mortar's setting for powder has changed.
    pub(crate) fn work_changed(&mut self, building: u32) {
        self.fit_work(building);
        let in_use = self.takes_goods(building);
        if let Some(chains) = &mut self.chains
            && let Some(flow) = chains.flow_of(Some(building))
            && (chains.flows.working(flow) == Ok(Working::Stopped)) == in_use
        {
            chains.flows.set_stopped(flow, !in_use).expect(KNOWN);
        }
    }

    /// What it uses for a batch with its upgrade, in the order of the rules.
    fn takes_of(&self, building: u32, work: &Work) -> Vec<u32> {
        let counts = work.takes.iter().map(|batch| batch.count);
        counts
            .map(|count| self.upgraded_takes(building, count))
            .collect()
    }

    fn fit_work(&mut self, building: u32) {
        let Ok(Some(work)) = self.work_done_by(building) else {
            return;
        };
        let (seconds, percent) = (work.batch_seconds, self.work_percent(building));
        let takes = self.takes_of(building, work);
        if let Some(chains) = &mut self.chains
            && let Some(flow) = chains.work_of(building).map(|work| work.flow)
        {
            let done = chains.flows.set_work(flow, &takes, seconds, percent);
            done.expect(KNOWN);
        }
    }

    /// Call this whenever a belt may have been cut, been mended or become ready.
    fn belt_changed(&mut self, id: u32) {
        let step = self.clock.step;
        let chains = self.chains.as_mut().expect(KNOWN);
        chains.belt_changed(id, step);
    }
}

/// What happens as time goes on.
impl Sim {
    pub(crate) fn move_goods(&mut self) {
        let step = self.clock.step;
        let Some(chains) = &mut self.chains else {
            return;
        };
        chains.flows.advance_to(step);
        let mut empty = Vec::new();
        for work in &mut chains.works {
            if !work.told_empty && chains.flows.deposit(work.flow) == Ok(Some(Deposit::new(0))) {
                work.told_empty = true;
                empty.push(work.building);
            }
        }
        let ready = chains
            .belts
            .iter()
            .filter(|b| !b.waits && b.ready_on_step == step);
        let ready: Vec<_> = ready.map(|belt| (belt.id, belt.line.middle())).collect();
        for building in empty {
            let work = self.work_done_by(building).ok().flatten();
            let goods = work.expect(KNOWN).makes.goods.clone();
            let Point { x, y } = self.tiles_of(building).expect(KNOWN).middle();
            self.tell_chain(ChainEvent::DepositEmpty {
                building,
                x,
                y,
                goods,
            });
        }
        for (belt, Point { x, y }) in ready {
            self.tell_chain(ChainEvent::BeltReady { belt, x, y });
            self.belt_changed(belt);
        }
        for building in self.buildings_ready_now() {
            self.work_changed(building);
        }
        self.watch_splits();
    }

    /// Only a direct hit cuts a belt, and only in one place. A shield over that place
    /// saves it, and so does a wall that keeps off the whole blast.
    pub(crate) fn cut_belts(&mut self, zone: &Zone, toll: &mut Toll) {
        let Some(rules) = &self.rules.chains else {
            return;
        };
        // Only the piece itself cuts, so a trapped blast reaches no further.
        let reach = toll.size as i32 * rules.belts.cut_radius_per_size;
        for index in 0..self.belts().len() {
            let belt = &self.belts()[index];
            // One that waits is not on the ground yet.
            if belt.waits {
                continue;
            }
            let id = belt.id;
            let Some(hit) = belt.line.hit_by(zone.lands_at, reach) else {
                continue;
            };
            let rest = self.past_wall(zone, hit.at, toll);
            if rest.is_nothing() || self.stop_blast(zone, hit.at, toll).is_ok() {
                continue;
            }
            self.chains.as_mut().expect(KNOWN).belts[index]
                .line
                .cut(&hit);
            self.belt_changed(id);
            self.tell_chain(ChainEvent::BeltCut {
                belt: id,
                zone: zone.id,
                x: hit.at.x,
                y: hit.at.y,
                size: toll.size,
            });
        }
    }

    /// Whether slag of this size that lands within `spread` of this place could cut a belt.
    pub(crate) fn could_cut_belt(&self, middle: Point, spread: i32, size: u32) -> bool {
        let rules = self.rules.chains.as_ref();
        rules.is_some_and(|rules| {
            let reach = spread + size as i32 * rules.belts.cut_radius_per_size;
            let mut belts = self.belts().iter();
            belts.any(|belt| belt.line.comes_within(reach, middle))
        })
    }

    /// One second of a crew's work at a cut, or at the place where one was. `seconds` is how
    /// long it has been there.
    pub(crate) fn mend_belt(&mut self, crew: usize, id: u32, seconds: u32) {
        let index = self
            .find_belt(id)
            .expect("removing a belt ends its repairs");
        let at = self.crews[crew].at;
        if self.belts()[index].line.cuts().any(|cut| cut == at) {
            if self.salvage.metal < self.belt_rules().mend_metal {
                self.finish(crew, FinishedReason::NoMetal);
                return;
            }
            if seconds < self.seconds_to_mend_belt() {
                return;
            }
            self.mend_cut(id, at, 0);
            let cuts = self.belts()[index].line.cuts().len() as u32;
            self.tell_chain(ChainEvent::BeltMended {
                belt: id,
                crew: self.crews[crew].id,
                x: at.x,
                y: at.y,
                cuts,
            });
        }
        // Another crew may have mended the rest.
        match self.belts()[index].line.nearest_cut(at) {
            Some(next) => {
                if !self.send_on(crew, next) {
                    self.finish(crew, FinishedReason::NoWayThere);
                }
            }
            None => self.finish(crew, FinishedReason::Repaired),
        }
    }

    fn belt_rules(&self) -> &BeltRules {
        &self.rules.chains.as_ref().expect(KNOWN).belts
    }

    /// How long a crew works on one cut.
    pub(crate) fn seconds_to_mend_belt(&self) -> u32 {
        self.belt_rules().mend_seconds
    }

    /// Pays for mending the cut at this place, and returns the price. `None` if that
    /// would leave less metal than `floor`. The belt must exist.
    pub(crate) fn mend_cut(&mut self, id: u32, at: Point, floor: u32) -> Option<u32> {
        let price = self.belt_rules().mend_metal;
        self.pay_above(floor, price)?;
        let index = self.find_belt(id).expect(KNOWN);
        self.chains.as_mut().expect(KNOWN).belts[index]
            .line
            .mend(at);
        self.belt_changed(id);
        Some(price)
    }

    /// Every cut, by belt.
    pub(crate) fn belt_cuts(&self) -> impl Iterator<Item = (u32, Point)> {
        let belts = self.belts().iter();
        belts.flat_map(|belt| belt.line.cuts().map(|cut| (belt.id, cut)))
    }

    /// Whether a crew that mends this belt could be on its way to this place. Another crew may
    /// have mended the cut there.
    pub(crate) fn belt_goes_over(&self, id: u32, at: Point) -> bool {
        let mut belts = self.belts().iter();
        belts.any(|belt| {
            belt.id == id && belt.line.covers(index_of(at)) && centre_of(index_of(at)) == at
        })
    }
}

/// What other features ask of the goods.
impl Sim {
    /// `None` if this building makes nothing.
    pub(crate) fn goods_made_by(&self, building: u32) -> Result<Option<&String>, RefusedReason> {
        Ok(self.work_done_by(building)?.map(|work| &work.makes.goods))
    }

    /// Takes goods out of a building, or out of the landing pad for `None`. Takes nothing and
    /// returns false if there are not enough, or while the building is not in use.
    pub(crate) fn take_goods(&mut self, from: Option<u32>, goods: &str, count: u32) -> bool {
        if from.is_some_and(|building| !self.is_in_use(building)) {
            return false;
        }
        let (Some(rules), Some(chains)) = (&self.rules.chains, &mut self.chains) else {
            return false;
        };
        let good = rules.good(goods);
        chains
            .flow_of(from)
            .is_some_and(|flow| chains.flows.take(flow, good, count).is_ok())
    }

    /// Puts goods in the pad's store, and returns how many it had room for.
    pub(crate) fn bring_goods(&mut self, goods: &str, count: u32) -> u32 {
        let (Some(rules), Some(chains)) = (&self.rules.chains, &mut self.chains) else {
            return 0;
        };
        let (pad, good) = (chains.pad, rules.good(goods));
        let mut counts = (1..=count).rev();
        let fits = counts.find(|&count| chains.flows.put(pad, good, count).is_ok());
        fits.unwrap_or(0)
    }
}

/// The snapshot and saves.
impl Sim {
    pub(crate) fn goods_at_pad(&self, goods: &str) -> u32 {
        let (Some(rules), Some(chains)) = (&self.rules.chains, &self.chains) else {
            return 0;
        };
        let flow = chains.flow_of(None);
        flow.and_then(|flow| chains.flows.goods(flow, rules.good(goods)).ok())
            .unwrap_or(0)
    }

    pub(crate) fn chains_view(&self) -> Option<ChainsView> {
        let (rules, chains) = (self.rules.chains.as_ref()?, self.chains.as_ref()?);
        let stock = |flow: SiteId, name: &String, holds: u32| StockView {
            goods: name.clone(),
            count: chains.flows.goods(flow, rules.good(name)).unwrap_or(0),
            holds,
        };
        let deposits = rules.deposits.iter().enumerate();
        let deposits = deposits.filter_map(|(index, deposit)| {
            let at = self.deposit_at(index);
            self.has_been_seen(at).then(|| DepositView {
                id: index as u32 + 1,
                goods: deposit.goods.clone(),
                x: at.x,
                y: at.y,
                left: chains.left_in(index).goods(),
                held: deposit.holds,
                building: chains.drill_on(index).map(|work| work.building),
            })
        });
        let look = |later: &Production| {
            let goods = |belt: &Belt| later.goods_an_hour(belt.flow).unwrap_or(0);
            let in_the_long_run: Vec<u32> = chains.belts.iter().map(goods).collect();
            (in_the_long_run, chains.slowest(later))
        };
        let (in_the_long_run, (slowest_works, slowest_belts)) =
            chains.long_run.look(&chains.flows, chains.pad, look);
        let works = chains.works.iter().filter_map(|place| {
            let work = self.work_done_by(place.building).ok()??;
            let is_moving = chains.flows.made_an_hour(place.flow) != Ok(0);
            let held_up = if is_moving {
                WorkState::Slow
            } else {
                WorkState::Stopped
            };
            let (state, lacks) = match chains.flows.working(place.flow).ok()? {
                Working::Fully | Working::Stores => (WorkState::Working, None),
                Working::Short(good) => (held_up, Some(rules.name(good))),
                Working::Blocked => (held_up, None),
                Working::Dry => (WorkState::Empty, None),
                Working::Stopped => (WorkState::OutOfUse, None),
            };
            let goods = work.takes.iter().chain([&work.makes]);
            Some(WorkView {
                building: place.building,
                makes: work.makes.goods.clone(),
                state,
                lacks,
                stocks: goods
                    .map(|batch| stock(place.flow, &batch.goods, work.holds))
                    .collect(),
                slowest: slowest_works.contains(&place.building),
            })
        });
        let seconds = u64::from(self.seconds_a_fall());
        let belts = chains.belts.iter().zip(in_the_long_run);
        let belts = belts.map(|(belt, in_the_long_run)| BeltView {
            id: belt.id,
            from: belt.from,
            to: belt.to,
            goods: self
                .goods_between(belt.from, belt.to)
                .map_or_else(|_| String::new(), |good| rules.name(good)),
            route: belt.line.corners(),
            tiles: belt.line.length(),
            goods_an_hour: chains.flows.goods_an_hour(belt.flow).unwrap_or(0),
            goods_a_fall: ((u64::from(in_the_long_run) * seconds + 1800) / 3600) as u32,
            slowest: slowest_belts.contains(&belt.id),
            cuts: belt.line.cuts().map(spot).collect(),
            ready_at_step: belt.ready_on_step,
            waits: belt.waits,
            refund: self.belt_refund(belt),
            split: self.split_view(belt),
            first: chains.flows.is_first(belt.flow) == Ok(true),
        });
        let pad = rules.pad.goods.iter();
        Some(ChainsView {
            deposits: deposits.collect(),
            works: works.collect(),
            pad: pad
                .map(|name| stock(chains.pad, name, rules.pad.holds))
                .collect(),
            belts: belts.collect(),
            belt_refunds: self.refunds_with_buildings(),
            split_metal: self.rules.splits.as_ref().map(|splits| splits.metal),
            stores: self.store_views(),
            wait_and_move: rules.belts.wait_and_move,
        })
    }

    /// How much of these goods the deposits that have a drill still give, as the first workshop
    /// makes it with its upgrades. `None` if none has a drill, or if the workshop needs more than
    /// one kind of goods.
    pub(crate) fn still_in_ground(&self, goods: &str) -> Option<u32> {
        let (rules, chains) = (self.rules.chains.as_ref()?, self.chains.as_ref()?);
        let placed = chains.works.iter().filter_map(|place| {
            let work = self.work_done_by(place.building).ok()??;
            Some((work, self.takes_of(place.building, work)))
        });
        // Before the first workshop stands, as one without upgrades would.
        let usual = rules.kinds.iter().map(|kind| {
            let takes = kind.work.takes.iter().map(|batch| batch.count);
            (&kind.work, takes.collect())
        });
        let (maker, takes) = (placed.chain(usual)).find(|(work, _)| work.makes.goods == goods)?;
        let drilled = rules.deposits.iter().enumerate();
        let drilled = drilled.filter(|&(index, _)| chains.drill_on(index).is_some());
        let made = drilled.filter_map(|(index, deposit)| {
            let left = chains.left_in(index).goods();
            match (&maker.takes[..], &takes[..]) {
                ([], _) if deposit.goods == goods => Some(left),
                ([taken], [count]) if taken.goods == deposit.goods => {
                    Some(left / count * maker.makes.count)
                }
                _ => None,
            }
        });
        made.reduce(u32::saturating_add)
    }

    /// Whether this kind makes goods, and must stand on a deposit.
    pub(crate) fn made_by_kind(&self, name: &str) -> (Option<String>, bool) {
        self.work_of_kind(name).map_or((None, false), |work| {
            (Some(work.makes.goods.clone()), work.is_drill())
        })
    }

    /// Call this after the buildings have been checked.
    pub(crate) fn check_saved_chains(&self) -> Result<(), String> {
        let (rules, chains) = match (&self.rules.chains, &self.chains) {
            (None, None) => return Ok(()),
            (Some(rules), Some(chains)) => (rules, chains),
            _ => return Err("chains are both on and off".into()),
        };
        let flows = &chains.flows;
        let step = self.clock.step;
        ensure(flows.step() == step, "the time of the flows")?;
        ensure(
            flows.is_store(chains.pad, &rules.pad_goods())
                && flows.working(chains.pad) != Ok(Working::Stopped),
            "what the pad keeps",
        )?;
        ensure(
            chains.left.len() == rules.deposits.len()
                && (chains.left.iter().zip(&rules.deposits))
                    .all(|(left, rules)| *left <= Deposit::new(rules.holds)),
            "what is left in the ground",
        )?;

        let working = self.building_ids().filter(|&id| {
            let work = self.work_done_by(id);
            work.is_ok_and(|work| work.is_some())
        });
        ensure(
            working.eq(chains.works.iter().map(|work| work.building)),
            "which buildings work with goods",
        )?;
        for (index, place) in chains.works.iter().enumerate() {
            let work = self.work_done_by(place.building).ok().flatten();
            let work = work.ok_or("the save makes no sense: a building without work")?;
            let goods: Vec<_> = (work.takes.iter().chain([&work.makes]))
                .map(|batch| rules.good(&batch.goods))
                .collect();
            let tiles = self.tiles_of(place.building);
            let deposit = tiles.and_then(|tiles| {
                let kind = self.kind_of_building(place.building).ok()?;
                self.deposit_for(kind, tiles).flatten()
            });
            let left = flows.deposit(place.flow).ok().flatten();
            let percent = self.work_percent(place.building);
            let takes = self.takes_of(place.building, work);
            let as_fitted = flows.works_like(place.flow, &takes, work.batch_seconds, percent);
            let stopped = flows.working(place.flow) == Ok(Working::Stopped);
            let mut others = chains.works[..index].iter();
            ensure(
                flows.is_maker(place.flow, &goods)
                    && as_fitted == Ok(true)
                    && !others.any(|other| other.flow == place.flow)
                    && place.deposit == deposit
                    && work.is_drill() == deposit.is_some()
                    && deposit.is_some() == left.is_some()
                    && left.is_none_or(|left| {
                        deposit.is_some_and(|index| left <= chains.left[index])
                            && (left > Deposit::new(0) || place.told_empty)
                    })
                    && stopped != self.is_in_use(place.building),
                "a drill or workshop",
            )?;
        }

        self.check_saved_magazines(rules, chains)?;
        ensure(chains.last_belt <= MOST_IDS, "the number of belts")?;
        chains.check_splits_are(self.rules.splits.is_some())?;
        let mut last = 0;
        for (index, belt) in chains.belts.iter().enumerate() {
            let ends = [chains.flow_of(Some(belt.from)), chains.flow_of(belt.to)];
            let [Some(giver), Some(taker)] = ends else {
                return Err("the save makes no sense: the ends of a belt".into());
            };
            let good = self.goods_between(belt.from, belt.to);
            let mut others = chains.belts[..index].iter();
            ensure(
                belt.id > last
                    && belt.id <= chains.last_belt
                    && belt.line.is_sound()
                    && (if belt.waits {
                        let is_laid_at = self.clock.phase_ends;
                        rules.belts.wait_and_move
                            && self.clock.phase == Phase::Salvage
                            && self.clock.fall < self.last_fall()
                            && !belt.line.is_cut()
                            && belt.ready_on_step
                                <= is_laid_at + rules.belts.steps_to_lay(&belt.line)
                            && belt.split.is_none()
                            && !chains.is_left(belt.id)
                    } else {
                        belt.ready_on_step <= step + rules.belts.steps_to_lay(&belt.line)
                    })
                    && !others.any(|other| other.flow == belt.flow)
                    && good.is_ok_and(|good| flows.joins(belt.flow) == Ok((giver, taker, good))),
                "a belt",
            )?;
            last = belt.id;
        }
        chains.check_splits()?;
        ensure(
            (chains.belts.iter())
                .all(|belt| flows.is_cut(belt.flow) == Ok(!chains.is_open(belt, step))),
            "which belts are open",
        )?;
        self.check_saved_stores(chains)?;
        // Each one above is in the flows, and no two are the same. One more there could close a
        // loop with a belt laid later.
        ensure(
            flows.counts() == (chains.count_sites(), chains.belts.len()),
            "what the flows join",
        )?;
        Ok(())
    }
}
