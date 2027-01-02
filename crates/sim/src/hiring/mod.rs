//! Hiring more crews than a run starts with. Each of them eats rations, so what the player can
//! feed is the limit.

mod messages;
mod rules;
#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

pub use messages::{Food, HiringEvent, HiringOrder, HiringView};
pub use rules::HiringRules;

use crate::crews::{Crew, Task};
use crate::levels::Levels;
use crate::point::Point;
use crate::save::ensure;
use crate::sim::Sim;
use crate::{EventKind, Phase, RefusedReason, Rules, STEPS_PER_SECOND};

/// Raise this when what a save holds of this feature changes shape.
pub(crate) const VERSION: u32 = 2;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Hiring {
    rations: u32,
    /// The oldest first. Not every crew after those of the start has to be one of them.
    crews: Vec<Hired>,
    /// Whether the outpost buys what is missing as calm begins.
    keeps_fed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Hired {
    crew: u32,
    /// How many calms in a row it has gone without food.
    calms_without: u32,
    /// What it had done of its work when its food last changed.
    done: Option<Done>,
}

/// The work of a crew up to a change of its pace. It counts only while the crew stays where it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Done {
    /// When it began that work.
    arrived_on_step: u32,
    seconds: u32,
    /// The end of the last of those seconds. One that had begun already ends at the old pace, so
    /// this can still be to come.
    until_step: u32,
}

impl Hiring {
    /// `None` while the feature is off.
    pub(crate) fn new(rules: &Rules) -> Option<Self> {
        let rules = rules.hiring.as_ref()?;
        Some(Self {
            rations: rules.rations_at_start,
            crews: Vec::new(),
            keeps_fed: true,
        })
    }

    fn hired(&self, crew: u32) -> Option<&Hired> {
        self.crews.iter().find(|hired| hired.crew == crew)
    }
}

impl Sim {
    /// How many crews there should be: those of the start, those that were hired, those that came
    /// with a level, and relief crews until they leave.
    pub(crate) fn crew_count(&self) -> usize {
        let hired = self.hiring.as_ref().map_or(0, |all| all.crews.len());
        let levels = self.levels.as_ref().map_or(0, Levels::crews);
        self.rules.crews.start.len() + hired + levels + self.relief_here()
    }

    /// Where this crew is in the list. Its number doesn't say, because relief crews leave.
    fn index_of(&self, crew: u32) -> usize {
        let index = self.crews.iter().position(|one| one.id == crew);
        index.expect("only relief crews ever leave")
    }

    /// Once every name is taken they start again from the first, with a number: "Flint 2".
    pub(crate) fn crew_name(&self, id: u32) -> String {
        let hired = self.rules.hiring.iter().flat_map(|rules| &rules.names);
        let levels = self.rules.levels.iter().flat_map(|rules| &rules.names);
        let start = self.rules.crews.start.iter().map(|start| &start.name);
        let names: Vec<&String> = start.chain(levels).chain(hired).collect();
        let (names, index) = match self.relief_names(id) {
            Some((relief, index)) => (relief.iter().collect(), index),
            None => (names, self.number_without_relief(id) as usize - 1),
        };
        let name = names[index % names.len()];
        match index / names.len() {
            0 => name.clone(),
            round => format!("{name} {}", round + 1),
        }
    }

    pub(crate) fn food(&self, crew: u32) -> Food {
        let (Some(rules), Some(hiring)) = (&self.rules.hiring, &self.hiring) else {
            return Food::Fed;
        };
        match hiring.hired(crew).map(|hired| hired.calms_without) {
            None | Some(0) => Food::Fed,
            Some(calms) if calms <= rules.hungry_calms => Food::Hungry,
            Some(_) => Food::Resting,
        }
    }

    /// How many steps this crew needs for one second of work on this task.
    pub(crate) fn steps_of_work(&self, crew: u32, task: Task) -> u32 {
        let fed = match &self.rules.hiring {
            Some(rules) if self.food(crew) == Food::Hungry => rules.hungry_work_percent,
            _ => 100,
        };
        let percent = fed * self.build_percent(crew, task) / 100;
        // Rounded down to whole steps, and a step does a second of work at most.
        (STEPS_PER_SECOND * 100 / percent.max(1)).max(1)
    }

    /// When this crew began its work, or the last step that counts in `Done`, and the seconds of
    /// work up to then. `None` while it is on its way.
    fn work_so_far(&self, index: usize) -> Option<(u32, u32)> {
        let Crew {
            id,
            arrived_on_step,
            ..
        } = self.crews[index];
        let arrived = arrived_on_step?;
        let hired = self.hiring.as_ref().and_then(|hiring| hiring.hired(id));
        let done = hired.and_then(|hired| hired.done);
        let done = done.filter(|done| done.arrived_on_step == arrived);
        Some(done.map_or((arrived, 0), |done| (done.until_step, done.seconds)))
    }

    /// How many seconds of work this crew has done where it is, if one of them ends on this step.
    pub(crate) fn second_of_work(&self, index: usize) -> Option<u32> {
        let crew = &self.crews[index];
        let arrived = crew.arrived_on_step?;
        // Rest does as much for a hungry crew.
        let ((from, seconds), pace) = if crew.task == Task::Shelter {
            ((arrived, 0), STEPS_PER_SECOND)
        } else {
            (
                self.work_so_far(index)?,
                self.steps_of_work(crew.id, crew.task),
            )
        };
        let since = self.clock.step.checked_sub(from)?;
        let ends = self.clock.step > arrived && since.is_multiple_of(pace);
        ends.then_some(seconds + since / pace)
    }

    /// Call this before the food of a crew may change, so that what it has done stays done.
    fn keep_work(&mut self, place: usize, index: usize) {
        let Some((from, seconds)) = self.work_so_far(index) else {
            return;
        };
        let pace = self.steps_of_work(self.crews[index].id, self.crews[index].task);
        let begun = self.clock.step.saturating_sub(from).div_ceil(pace);
        let done = self.crews[index].arrived_on_step.map(|arrived| Done {
            arrived_on_step: arrived,
            seconds: seconds + begun,
            until_step: from + begun * pace,
        });
        if let Some(hiring) = &mut self.hiring {
            hiring.crews[place].done = done;
        }
    }

    pub(crate) fn order_hiring(&mut self, order: &HiringOrder) -> Result<(), RefusedReason> {
        let (Some(rules), Some(hiring)) = (&self.rules.hiring, &self.hiring) else {
            return Err(RefusedReason::NotUnderstood);
        };
        let calm = self.clock.phase == Phase::Calm;
        let pay = |metal: Option<u32>| {
            let metal = metal.filter(|&metal| metal <= self.salvage.metal);
            metal.ok_or(RefusedReason::NotEnoughMetal)
        };
        match *order {
            HiringOrder::KeepCrewsFed { on } => self.keep_fed(on),
            _ if !calm => return Err(RefusedReason::NotCalm),
            HiringOrder::HireCrew => {
                let (metal, rare_metal) = self.price_of_next(rules, hiring);
                pay(Some(metal))?;
                if self.salvage.rare_metal < rare_metal {
                    return Err(RefusedReason::NotEnoughRareMetal);
                }
                self.hire(metal, rare_metal);
            }
            HiringOrder::BuyRations { amount: 0 } => return Err(RefusedReason::NotUnderstood),
            HiringOrder::BuyRations { amount } => {
                let metal = pay(rules.ration_metal_cost.checked_mul(amount))?;
                self.stock_up(amount, metal);
                // Whoever went without this calm eats at once.
                self.feed(false);
            }
        }
        Ok(())
    }

    fn keep_fed(&mut self, on: bool) {
        if let Some(hiring) = &mut self.hiring {
            hiring.keeps_fed = on;
        }
        self.tell_hiring(HiringEvent::CrewsKeptFed { on });
    }

    fn hire(&mut self, metal: u32, rare_metal: u32) {
        self.salvage.metal -= metal;
        self.salvage.rare_metal -= rare_metal;
        let id = self.add_crew();
        if let Some(hiring) = &mut self.hiring {
            hiring.crews.push(Hired {
                crew: id,
                calms_without: 0,
                done: None,
            });
        }
        let Point { x, y } = self.pad.at;
        self.tell_hiring(HiringEvent::CrewHired {
            crew: id,
            name: self.crew_name(id),
            x,
            y,
            metal,
            rare_metal,
        });
        self.warn_of_hunger(id);
    }

    /// One more crew, at the pad and ready to go. Whoever calls this keeps what makes it special,
    /// and counts it in `crew_count`.
    pub(crate) fn add_crew(&mut self) -> u32 {
        let id = self.add_borrowed_crew();
        self.add_people(id);
        id
    }

    /// The same for one that does not stay, so that nobody gets to know who is in it.
    pub(crate) fn add_borrowed_crew(&mut self) -> u32 {
        // Crews that have left keep their numbers.
        let id = (self.crews.len() + self.relief_gone().count()) as u32 + 1;
        let mut crew = Crew::new(id, self.pad.at, self.rules.crews.health);
        crew.stop(self.clock.step);
        self.crews.push(crew);
        self.add_pack();
        self.add_load();
        id
    }

    fn stock_up(&mut self, amount: u32, metal: u32) {
        let Some(hiring) = &mut self.hiring else {
            return;
        };
        self.salvage.metal -= metal;
        hiring.rations = hiring.rations.saturating_add(amount);
        let rations = hiring.rations;
        self.tell_hiring(HiringEvent::RationsBought {
            amount,
            metal,
            rations,
        });
    }

    /// Each hired crew eats as calm begins, the one hired first before the others.
    pub(crate) fn feed_crews(&mut self) {
        if let (Some(rules), Some(hiring)) = (&self.rules.hiring, &mut self.hiring)
            && rules.rations_each_calm > 0
        {
            let amount = rules.rations_each_calm;
            hiring.rations = hiring.rations.saturating_add(amount);
            let rations = hiring.rations;
            self.tell_hiring(HiringEvent::RationsDelivered { amount, rations });
        }
        self.buy_missing();
        self.feed(true);
        for crew in self.hired_crews() {
            self.warn_of_hunger(crew);
        }
    }

    /// As many of the missing rations as there is metal for, unless the player turned that off.
    fn buy_missing(&mut self) {
        let (Some(rules), Some(hiring)) = (&self.rules.hiring, &self.hiring) else {
            return;
        };
        let missing = eaten(rules, hiring.crews.len() as u32);
        let missing = missing.saturating_sub(hiring.rations);
        let amount = missing.min(self.salvage.metal / rules.ration_metal_cost);
        let metal = amount * rules.ration_metal_cost;
        if hiring.keeps_fed && amount > 0 {
            self.stock_up(amount, metal);
        }
    }

    /// Feeds every hired crew as a calm begins, or later only those who went without.
    fn feed(&mut self, calm_begins: bool) {
        let Some(rules) = &self.rules.hiring else {
            return;
        };
        let portion = rules.rations_per_crew;
        let mut eaten = 0;
        let mut changed = Vec::new();
        for (place, id) in self.hired_crews().into_iter().enumerate() {
            let index = self.index_of(id);
            let before = self.food(id);
            if !calm_begins && before == Food::Fed {
                continue;
            }
            self.keep_work(place, index);
            let Some(hiring) = &mut self.hiring else {
                return;
            };
            let calms = &mut hiring.crews[place].calms_without;
            if hiring.rations >= portion {
                hiring.rations -= portion;
                eaten += portion;
                *calms = 0;
            } else if calm_begins {
                *calms = calms.saturating_add(1);
            }
            let food = self.food(id);
            if food != before {
                changed.push((index, food));
            }
        }
        if eaten > 0 {
            let rations = self.hiring.as_ref().map_or(0, |hiring| hiring.rations);
            self.tell_hiring(HiringEvent::RationsEaten {
                amount: eaten,
                rations,
            });
        }
        for (index, food) in changed {
            let Crew { id, at, .. } = self.crews[index];
            self.tell_hiring(HiringEvent::CrewFoodChanged {
                crew: id,
                food,
                x: at.x,
                y: at.y,
            });
        }
    }

    fn hired_crews(&self) -> Vec<u32> {
        let hired = self.hiring.iter().flat_map(|hiring| &hiring.crews);
        hired.map(|hired| hired.crew).collect()
    }

    /// Whether this crew eats rations.
    pub(crate) fn is_hired(&self, crew: u32) -> bool {
        let hiring = self.hiring.as_ref();
        hiring.is_some_and(|hiring| hiring.hired(crew).is_some())
    }

    /// Whether the next calm has nothing for this hired crew, as things are now.
    pub(crate) fn runs_out_for(&self, crew: u32) -> bool {
        let (Some(rules), Some(hiring)) = (&self.rules.hiring, &self.hiring) else {
            return false;
        };
        // There is no calm after the last fall.
        if self.clock.fall >= self.last_fall() {
            return false;
        }
        // Those who were hired before it eat first.
        let first = hiring.crews.iter().take_while(|hired| hired.crew <= crew);
        let eaters = first.count() as u32;
        let to_buy = if hiring.keeps_fed {
            self.salvage.metal / rules.ration_metal_cost
        } else {
            0
        };
        let stock = hiring.rations.saturating_add(rules.rations_each_calm);
        eaten(rules, eaters) > stock.saturating_add(to_buy)
    }

    fn warn_of_hunger(&mut self, crew: u32) {
        if self.food(crew) != Food::Fed || !self.runs_out_for(crew) {
            return;
        }
        let Point { x, y } = self.crews[self.index_of(crew)].at;
        self.tell_hiring(HiringEvent::FoodRunsOut { crew, x, y });
    }

    /// Crews with nothing to eat go to the shelter and stay there. One that carries another home
    /// does that first.
    pub(crate) fn rest_crews(&mut self) {
        for id in self.hired_crews() {
            let index = self.index_of(id);
            let crew = &self.crews[index];
            let busy = matches!(crew.task, Task::Shelter | Task::Carry { .. });
            if crew.health > 0 && !busy && self.food(crew.id) == Food::Resting {
                // It can always walk home, because that is where it was hired.
                self.crews[index].task = Task::Shelter;
                self.send_on(index, self.pad.at);
            }
        }
    }

    fn tell_hiring(&mut self, event: HiringEvent) {
        self.say(EventKind::Hiring(event));
    }

    /// What the next crew costs in metal and rare metal.
    fn price_of_next(&self, rules: &HiringRules, hiring: &Hiring) -> (u32, u32) {
        let hired = hiring.crews.len() as u32;
        let after = |first: u32, rise: u32| hired.saturating_mul(rise).saturating_add(first);
        let rare_metal = if self.must_carry() {
            after(rules.rare_metal_cost, rules.rare_metal_cost_rise)
        } else {
            after(
                rules.rare_metal_cost_before_carrying,
                rules.rare_metal_cost_rise_before_carrying,
            )
        };
        (after(rules.metal_cost, rules.metal_cost_rise), rare_metal)
    }

    pub(crate) fn hiring_view(&self) -> Option<HiringView> {
        let (rules, hiring) = (self.rules.hiring.as_ref()?, self.hiring.as_ref()?);
        let hired = hiring.crews.len() as u32;
        let (metal_cost, rare_metal_cost) = self.price_of_next(rules, hiring);
        Some(HiringView {
            metal_cost,
            rare_metal_cost,
            rations: hiring.rations,
            ration_metal_cost: rules.ration_metal_cost,
            rations_per_crew: rules.rations_per_crew,
            eaten_each_calm: eaten(rules, hired),
            keeps_fed: hiring.keeps_fed,
            calms_left: hiring.rations.checked_div(eaten(rules, hired)),
            calms_left_with_one_more: hiring.rations.checked_div(eaten(rules, hired + 1)),
        })
    }

    pub(crate) fn check_saved_hiring(&self) -> Result<(), String> {
        let on = self.rules.hiring.is_some();
        ensure(on == self.hiring.is_some(), "hiring without rules")?;
        let (Some(rules), Some(hiring)) = (&self.rules.hiring, &self.hiring) else {
            return Ok(());
        };
        let step = self.clock.step;
        ensure(
            hiring
                .crews
                .iter()
                .all(|hired| hired.calms_without < self.clock.fall),
            "how long a crew went without food",
        )?;
        let start = self.rules.crews.start.len() as u32;
        let known = |hired: &Hired| {
            hired.crew > start && self.crews.iter().any(|crew| crew.id == hired.crew)
        };
        ensure(
            hiring.crews.iter().all(known) && hiring.crews.is_sorted_by(|a, b| a.crew < b.crew),
            "which crews were hired",
        )?;
        let slowest = STEPS_PER_SECOND * 100 / rules.hungry_work_percent;
        ensure(
            hiring
                .crews
                .iter()
                .filter_map(|hired| hired.done)
                .all(|done| {
                    let steps = done.until_step.checked_sub(done.arrived_on_step);
                    let begun = done.seconds > 0;
                    done.arrived_on_step <= step
                        && done.until_step < step.saturating_add(slowest)
                        && begun == steps.is_some_and(|steps| steps > 0)
                        && steps.is_some_and(|steps| done.seconds <= steps / STEPS_PER_SECOND)
                }),
            "what a hired crew had done",
        )
    }
}

/// What this many hired crews eat in one calm.
fn eaten(rules: &HiringRules, crews: u32) -> u32 {
    crews.saturating_mul(rules.rations_per_crew)
}
