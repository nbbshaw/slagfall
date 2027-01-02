//! Small flying machines that mend one kind of thing by themselves: belts, guns or walls.
//!
//! The player chooses the kind once. From then on a mender flies to whatever of that kind is
//! damaged and pays for it out of the store, as a crew would, but more slowly and never below the
//! metal floor. Slag knocks it down, and a crew has to repair it where it lies. It never mends
//! shields or the pad, which stay the work of crews.

mod messages;
mod rules;
#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

pub use messages::{
    MenderEvent, MenderHomeReason, MenderJob, MenderOrder, MenderView, MendersView, Mends,
    OrderedMender,
};
pub use rules::MenderRules;

use crate::crews::{Crew, Task};
use crate::falls::Zone;
use crate::point::Point;
use crate::save::{ensure, is_on_map};
use crate::shields::Toll;
use crate::sim::Sim;
use crate::walls::Rest;
use crate::{EventKind, Phase, RefusedReason, Rules, STEPS_PER_SECOND, SavedReason};

/// Raise this when what a save holds of this feature changes shape or meaning.
pub(crate) const VERSION: u32 = 1;

/// `None` in [`Sim`] while the feature is off.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Menders {
    /// By id. They are never lost for good.
    all: Vec<Mender>,
    /// The oldest first.
    on_order: Vec<OrderedMender>,
}

/// The position is worked out from where it set off, so rounding never adds up.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Mender {
    id: u32,
    at: Point,
    health: u32,
    job: Option<MenderJob>,
    /// Checked again before each use, because an order may have taken it away.
    mends: Option<Mends>,
    target: Point,
    set_off_from: Point,
    set_off_on_step: u32,
    /// Set once it is at its target.
    arrived_on_step: Option<u32>,
    /// Whether the player has been told that there is too little metal.
    lacks_metal: bool,
    /// From when it has no health left until a crew has given it all of it back.
    down: bool,
}

impl Mender {
    /// `full` is all the health it can have, which it gets back at home. It may be there already.
    fn set_off(&mut self, mends: Option<Mends>, to: Point, step: u32, full: u32) {
        self.mends = mends;
        self.lacks_metal = false;
        self.target = to;
        self.set_off_from = self.at;
        self.set_off_on_step = step;
        self.arrived_on_step = (self.at == to).then_some(step);
        self.heal_at_home(full);
    }

    fn heal_at_home(&mut self, full: u32) {
        if self.is_sheltered() {
            self.health = full;
        }
    }

    /// It goes nowhere but to what it mends and home.
    fn is_sheltered(&self) -> bool {
        !self.down && self.mends.is_none() && self.arrived_on_step.is_some()
    }
}

/// What one turn of work did.
struct Turn {
    metal: u32,
    pile: Option<u32>,
    health: Option<u32>,
}

impl Menders {
    pub(crate) fn new(rules: &Rules) -> Option<Self> {
        rules.menders.as_ref().map(|_| Self::default())
    }
}

impl Sim {
    fn all_menders(&self) -> &[Mender] {
        self.menders.as_ref().map_or(&[], |menders| &menders.all)
    }

    fn all_menders_mut(&mut self) -> &mut [Mender] {
        self.menders
            .as_mut()
            .map_or(&mut [], |menders| &mut menders.all)
    }

    fn tell_of_mender(&mut self, event: MenderEvent) {
        self.say(EventKind::Menders(event));
    }

    /// Whether the game has anything of this kind.
    fn has_work_for(&self, job: MenderJob) -> bool {
        match job {
            MenderJob::Belts => self.rules.chains.is_some(),
            MenderJob::Guns => self.rules.guns.is_some(),
            MenderJob::Walls => self.rules.walls.is_some(),
        }
    }

    pub(crate) fn order_mender(&mut self, order: &MenderOrder) -> Result<(), RefusedReason> {
        match *order {
            MenderOrder::BuyMender { job } => self.buy_mender(job),
            MenderOrder::SetMenderJob { mender, job } => {
                let index = self.find_mender(mender)?;
                if job.is_some_and(|job| !self.has_work_for(job)) {
                    return Err(RefusedReason::SwitchedOff);
                }
                let mender = &mut self.all_menders_mut()[index];
                mender.job = job;
                let (id, Point { x, y }) = (mender.id, mender.at);
                self.tell_of_mender(MenderEvent::MenderJobSet {
                    mender: id,
                    job,
                    x,
                    y,
                });
                Ok(())
            }
            MenderOrder::RepairMender { crew, mender } => {
                let found = &self.all_menders()[self.find_mender(mender)?];
                if !found.down {
                    return Err(RefusedReason::NothingToRepair);
                }
                let at = found.at;
                self.order_crew(crew, Task::RepairMender { mender }, at)
            }
        }
    }

    fn find_mender(&self, id: u32) -> Result<usize, RefusedReason> {
        if self.menders.is_none() {
            return Err(RefusedReason::SwitchedOff);
        }
        let found = self.all_menders().iter().position(|one| one.id == id);
        found.ok_or(RefusedReason::NoSuchMender)
    }

    fn buy_mender(&mut self, job: MenderJob) -> Result<(), RefusedReason> {
        let has_work = self.has_work_for(job);
        let (Some(rules), Some(menders)) = (&self.rules.menders, &mut self.menders) else {
            return Err(RefusedReason::SwitchedOff);
        };
        if !has_work {
            return Err(RefusedReason::SwitchedOff);
        }
        if menders.all.len() + menders.on_order.len() >= rules.most as usize {
            return Err(RefusedReason::TooManyMenders);
        }
        let metal = rules.metal_cost;
        if self.salvage.metal < metal {
            return Err(RefusedReason::NotEnoughMetal);
        }
        self.salvage.metal -= metal;
        let ready_at_step = self.clock.step + rules.ready_seconds * STEPS_PER_SECOND;
        menders.on_order.push(OrderedMender { job, ready_at_step });
        let Point { x, y } = self.pad.at;
        self.tell_of_mender(MenderEvent::MenderBought {
            metal,
            job,
            x,
            y,
            ready_at_step,
        });
        Ok(())
    }

    /// The health of one that lies on the ground, now and at most. Any other needs no repair.
    pub(crate) fn mender_health(&self, id: u32) -> (u32, u32) {
        let index = self.find_mender(id).expect("no mender ever goes");
        let full = self.full_mender_health();
        let mender = &self.all_menders()[index];
        (if mender.down { mender.health } else { full }, full)
    }

    fn full_mender_health(&self) -> u32 {
        self.rules.menders.as_ref().map_or(0, |rules| rules.health)
    }

    pub(crate) fn mender_repaired(&mut self, id: u32, crew: u32, health: u32) {
        let index = self.find_mender(id).expect("no mender ever goes");
        let (full, step) = (self.full_mender_health(), self.clock.step);
        let mender = &mut self.all_menders_mut()[index];
        mender.health = health;
        if health == full {
            mender.down = false;
            // It waits there until it looks for work, later in this step.
            mender.set_off(None, mender.at, step, full);
        }
        let Point { x, y } = mender.at;
        self.tell_of_mender(MenderEvent::MenderRepaired {
            mender: id,
            crew,
            x,
            y,
            health,
        });
    }

    /// Whether it lies at this place and waits for a crew.
    pub(crate) fn mender_lies_at(&self, id: u32, at: Point) -> bool {
        let mut all = self.all_menders().iter();
        all.any(|one| one.id == id && one.down && one.at == at)
    }

    /// Those that are on their way fly on, and new ones come.
    pub(crate) fn move_menders(&mut self) {
        let Some(rules) = &self.rules.menders else {
            return;
        };
        let (step, home) = (self.clock.step, self.pad.at);
        let (speed, full) = (i64::from(rules.speed_per_second), rules.health);
        for mender in self.all_menders_mut() {
            if mender.down || mender.arrived_on_step.is_some() {
                continue;
            }
            let steps = i64::from(step - mender.set_off_on_step);
            let flown = speed * steps / i64::from(STEPS_PER_SECOND);
            mender.at = mender.set_off_from.towards(mender.target, flown);
            if mender.at == mender.target {
                mender.arrived_on_step = Some(step);
                mender.heal_at_home(full);
            }
        }
        while let Some(menders) = &mut self.menders
            && let Some(&OrderedMender { job, ready_at_step }) = menders.on_order.first()
            && ready_at_step <= step
        {
            menders.on_order.remove(0);
            let id = menders.all.len() as u32 + 1;
            menders.all.push(Mender {
                id,
                at: home,
                health: full,
                job: Some(job),
                mends: None,
                target: home,
                set_off_from: home,
                set_off_on_step: step,
                arrived_on_step: Some(step),
                lacks_metal: false,
                down: false,
            });
            let Point { x, y } = home;
            self.tell_of_mender(MenderEvent::MenderReady {
                mender: id,
                job,
                x,
                y,
            });
        }
    }

    /// Each one goes on with what it mends, or looks for something else.
    pub(crate) fn menders_work(&mut self) {
        for index in 0..self.all_menders().len() {
            if self.all_menders()[index].down {
                continue;
            }
            if self.still_mends(index) {
                self.mender_turn(index);
            }
            // Again, so that it sets off at once when a turn was the last.
            if !self.still_mends(index) {
                self.find_mending(index);
            }
        }
    }

    /// Whether what it mends still needs it, in the same place.
    fn still_mends(&self, index: usize) -> bool {
        let mender = &self.all_menders()[index];
        mender.mends.is_some_and(|mends| {
            let places = self.places_to_mend(mender.job);
            places.contains(&(mends, mender.target))
        })
    }

    /// Whether it has to be in the shelter now.
    fn menders_shelter(&self) -> bool {
        let rules = self.rules.menders.as_ref();
        rules.is_some_and(|rules| rules.shelters_from_slag)
            && matches!(self.clock.phase, Phase::Warning | Phase::Fall)
    }

    /// Everything of this kind that is damaged, and where to go for it. Leaves out what a crew
    /// mends or is on its way to mend.
    fn places_to_mend(&self, job: Option<MenderJob>) -> Vec<(Mends, Point)> {
        if self.menders_shelter() {
            return Vec::new();
        }
        let mut places: Vec<_> = match job {
            None => Vec::new(),
            Some(MenderJob::Belts) => {
                let cuts = self.belt_cuts();
                cuts.map(|(belt, at)| (Mends::Belt(belt), at)).collect()
            }
            Some(MenderJob::Guns) => {
                let guns = self.damaged_guns();
                guns.map(|(gun, at)| (Mends::Building(gun), at)).collect()
            }
            Some(MenderJob::Walls) => {
                let walls = self.walls_to_mend();
                walls.map(|(side, at)| (Mends::Wall(side), at)).collect()
            }
        };
        places.retain(|&place| !self.crews.iter().any(|crew| mends(crew) == Some(place)));
        places
    }

    /// The nearest place that no other mender has taken. With none, it goes home.
    fn find_mending(&mut self, index: usize) {
        let mender = &self.all_menders()[index];
        let taken = |&(mends, at): &(Mends, Point)| {
            let others = self.all_menders().iter().filter(|one| one.id != mender.id);
            let mut others = others.filter(|one| !one.down);
            others.any(|one| one.mends == Some(mends) && one.target == at)
        };
        let places = self.places_to_mend(mender.job).into_iter();
        // The first of those that are equally near.
        let next = places
            .filter(|place| !taken(place))
            .min_by_key(|&(_, at)| mender.at.squared_distance(at));
        let (id, home, step) = (mender.id, self.pad.at, self.clock.step);
        if next.is_none() && mender.mends.is_none() && mender.target == home {
            return;
        }
        let reason = if mender.job.is_none() {
            MenderHomeReason::NoJob
        } else if self.menders_shelter() {
            MenderHomeReason::Slag
        } else {
            MenderHomeReason::NothingToMend
        };
        let (mends, to) = next.map_or((None, home), |(mends, at)| (Some(mends), at));
        let full = self.full_mender_health();
        self.all_menders_mut()[index].set_off(mends, to, step, full);
        let Point { x, y } = to;
        self.tell_of_mender(match mends {
            Some(mends) => MenderEvent::MenderSetsOff {
                mender: id,
                mends,
                x,
                y,
            },
            None => MenderEvent::MenderGoesHome {
                mender: id,
                reason,
                x,
                y,
            },
        });
    }

    /// Does nothing until it is there and a turn is over.
    fn mender_turn(&mut self, index: usize) {
        let Some(rules) = &self.rules.menders else {
            return;
        };
        let steps = rules.seconds_per_crew_second * STEPS_PER_SECOND;
        let floor = rules.metal_floor;
        let mender = &self.all_menders()[index];
        let (id, at) = (mender.id, mender.at);
        let (Some(mends), Some(arrived)) = (mender.mends, mender.arrived_on_step) else {
            return;
        };
        let worked = self.clock.step - arrived;
        if worked == 0 || !worked.is_multiple_of(steps) {
            return;
        }
        let Point { x, y } = at;
        let done = match mends {
            Mends::Building(building) => self.mend_gun(building, floor),
            Mends::Wall(side) => self
                .add_to_wall(side as usize, false, floor)
                .map(|added| Turn {
                    metal: added.metal,
                    pile: added.pile,
                    health: Some(added.health),
                }),
            Mends::Belt(belt) => {
                if worked / steps < self.seconds_to_mend_belt() {
                    return;
                }
                self.mend_cut(belt, at, floor).map(|metal| Turn {
                    metal,
                    pile: None,
                    health: None,
                })
            }
        };
        let was_told = self.all_menders()[index].lacks_metal;
        self.all_menders_mut()[index].lacks_metal = done.is_none();
        match done {
            Some(Turn {
                metal,
                pile,
                health,
            }) => self.tell_of_mender(MenderEvent::MenderMended {
                mender: id,
                mends,
                x,
                y,
                metal,
                pile,
                health,
            }),
            None if !was_told => {
                self.tell_of_mender(MenderEvent::MenderLacksMetal { mender: id, x, y });
            }
            None => {}
        }
    }

    /// What a crew does in a second. `None` if that would leave less metal than `floor`.
    fn mend_gun(&mut self, building: u32, floor: u32) -> Option<Turn> {
        let crews = &self.rules.crews;
        let (metal, rate) = (crews.repair_metal_per_second, crews.repair_per_second);
        self.pay_above(floor, metal)?;
        let (health, full) = self.building_health(building);
        let health = (health + rate).min(full);
        self.set_building_health(building, health);
        Some(Turn {
            metal,
            pile: None,
            health: Some(health),
        })
    }

    /// Takes this much metal out of the store if at least `floor` stays there.
    pub(crate) fn pay_above(&mut self, floor: u32, price: u32) -> Option<()> {
        let left = self.salvage.metal.checked_sub(price)?;
        (left >= floor).then(|| self.salvage.metal = left)
    }

    /// Whether slag could knock one down within this distance.
    pub(crate) fn could_hurt_mender(&self, at: Point, blast: i32) -> bool {
        let out = self.all_menders().iter();
        let mut out = out.filter(|one| !one.down && !one.is_sheltered());
        out.any(|one| one.at.within(blast, at))
    }

    /// The same shelter, walls and shields keep slag from menders as from crews.
    pub(crate) fn hurt_menders(&mut self, zone: &Zone, toll: &mut Toll) {
        let blast = self.blast_radius(zone.size);
        for index in 0..self.all_menders().len() {
            let mender = &self.all_menders()[index];
            if mender.down || !mender.at.within(blast, zone.lands_at) {
                continue;
            }
            let (id, at, is_sheltered) = (mender.id, mender.at, mender.is_sheltered());
            let rest = if is_sheltered {
                Rest::WHOLE
            } else {
                self.past_wall(zone, at, toll)
            };
            let safe = if is_sheltered {
                Ok((SavedReason::Shelter, None))
            } else if rest.is_nothing() {
                Ok((SavedReason::Wall, None))
            } else {
                self.stop_blast(zone, at, toll)
                    .map(|shield| (SavedReason::Shield, Some(shield)))
            };
            let Point { x, y } = at;
            let (cover, shield) = match safe {
                Ok((reason, shield)) => {
                    self.tell_of_mender(MenderEvent::MenderSaved {
                        mender: id,
                        reason,
                        shield,
                        zone: zone.id,
                        x,
                        y,
                        size: toll.size,
                    });
                    continue;
                }
                Err(why) => why,
            };
            let rules = self.rules.menders.as_ref();
            let most = zone.size * rules.map_or(0, |rules| rules.damage_per_size);
            let (step, home, full) = (self.clock.step, self.pad.at, self.full_mender_health());
            // It may fly over ground that no crew can get to. Then it comes down at the pad.
            let falls_to = if self.is_way(home, at) { at } else { home };
            let mender = &mut self.all_menders_mut()[index];
            let damage = rest.of(most).min(mender.health);
            mender.health -= damage;
            let health = mender.health;
            if health == 0 {
                mender.down = true;
                mender.at = falls_to;
                mender.set_off(None, falls_to, step, full);
            }
            self.tell_of_mender(MenderEvent::MenderHurt {
                mender: id,
                zone: zone.id,
                x,
                y,
                size: toll.size,
                damage,
                health,
                cover,
                shield,
            });
        }
    }

    pub(crate) fn menders_view(&self) -> Option<MendersView> {
        let (rules, menders) = (self.rules.menders.as_ref()?, self.menders.as_ref()?);
        let view = |(index, mender): (usize, &Mender)| MenderView {
            id: mender.id,
            x: mender.at.x,
            y: mender.at.y,
            health: mender.health,
            target_x: mender.target.x,
            target_y: mender.target.y,
            job: mender.job,
            // An order may have just taken it away.
            mends: mender.mends.filter(|_| self.still_mends(index)),
            lacks_metal: mender.lacks_metal,
            sheltered: mender.is_sheltered(),
            down: mender.down,
        };
        let jobs = [MenderJob::Belts, MenderJob::Guns, MenderJob::Walls];
        Some(MendersView {
            metal_cost: rules.metal_cost,
            ready_seconds: rules.ready_seconds,
            most: rules.most,
            max_health: rules.health,
            damage_per_size: rules.damage_per_size,
            metal_floor: rules.metal_floor,
            seconds_per_crew_second: rules.seconds_per_crew_second,
            jobs: jobs
                .into_iter()
                .filter(|&job| self.has_work_for(job))
                .collect(),
            on_order: menders.on_order.clone(),
            all: menders.all.iter().enumerate().map(view).collect(),
        })
    }

    /// What one mends may be gone already, so that is not checked.
    pub(crate) fn check_saved_menders(&self) -> Result<(), String> {
        ensure(
            self.rules.menders.is_some() == self.menders.is_some(),
            "menders are both on and off",
        )?;
        let (Some(rules), Some(menders)) = (&self.rules.menders, &self.menders) else {
            return Ok(());
        };
        let (step, home) = (self.clock.step, self.pad.at);
        let latest = step + rules.ready_seconds * STEPS_PER_SECOND;
        ensure(
            menders.all.len() + menders.on_order.len() <= rules.most as usize
                && (menders.on_order.iter()).is_sorted_by_key(|one| one.ready_at_step)
                && menders.on_order.iter().all(|one| {
                    (step + 1..=latest).contains(&one.ready_at_step) && self.has_work_for(one.job)
                }),
            "the number of menders",
        )?;
        ensure(
            (1..).zip(&menders.all).all(|(id, mender)| {
                let places = [mender.at, mender.target, mender.set_off_from];
                let there = mender.arrived_on_step.is_none_or(|arrived| {
                    (mender.set_off_on_step..=step).contains(&arrived) && mender.at == mender.target
                });
                let idles_well = mender.mends.is_some()
                    || if mender.down {
                        mender.arrived_on_step.is_some()
                    } else {
                        mender.target == home
                    };
                let health_fits = match mender.health {
                    0 => mender.down,
                    health if health < rules.health => !mender.is_sheltered(),
                    health => health == rules.health && !mender.down,
                };
                mender.id == id
                    && health_fits
                    && places.into_iter().all(is_on_map)
                    && mender.set_off_on_step <= step
                    && there
                    && idles_well
                    && !(mender.down && mender.mends.is_some())
                    && (!mender.lacks_metal
                        || (mender.mends.is_some() && mender.arrived_on_step.is_some()))
                    && mender.job.is_none_or(|job| self.has_work_for(job))
            }),
            "a mender",
        )
    }
}

/// What a crew mends of the things that a mender could. The place is the one that it works at.
fn mends(crew: &Crew) -> Option<(Mends, Point)> {
    let what = match crew.task {
        Task::RepairBelt { belt } => Mends::Belt(belt),
        Task::RepairBuilding { building } => Mends::Building(building),
        Task::RaiseWall { side, .. } => Mends::Wall(side),
        _ => return None,
    };
    Some((what, crew.target))
}
