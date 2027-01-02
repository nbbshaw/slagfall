//! Orders for supplies: the outpost sends goods away, and gets metal at once or a relief crew for
//! one fall.
//!
//! A relief crew works like any other, but it is only borrowed. It costs the player nothing if it
//! is hurt, so nothing that looks at how the player's own crews fare counts it.

mod messages;
mod rules;
#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

pub use messages::{
    ReliefStage, ShieldOrderView, SupplyCommand, SupplyEvent, SupplyOrdersView, SupplyReward,
};
pub use rules::SupplyOrderRules;

use crate::crews::Task;
use crate::point::Point;
use crate::save::ensure;
use crate::sim::Sim;
use crate::{EventKind, Phase, RefusedReason, Rules, STEPS_PER_SECOND};

/// Raise this when what a save holds of this feature changes shape or meaning.
pub(crate) const VERSION: u32 = 1;

/// `None` in [`Sim`] while the feature is off.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SupplyOrders {
    /// The fall before which the last order was filled.
    filled_before_fall: Option<u32>,
    /// Every relief crew of the run, the oldest first. Those that have left stay in the list, so
    /// that no later crew gets their number.
    relief: Vec<Relief>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Relief {
    crew: u32,
    /// The fall that it came for.
    before_fall: u32,
    /// `None` once it has left.
    stage: Option<ReliefStage>,
}

impl SupplyOrders {
    pub(crate) fn new(rules: &Rules) -> Option<Self> {
        rules.supply_orders.as_ref().map(|_| Self::default())
    }
}

/// What other features ask.
impl Sim {
    fn all_relief(&self) -> &[Relief] {
        self.supply_orders.as_ref().map_or(&[], |all| &all.relief)
    }

    /// `None` for the player's own crews, and for a relief crew that has left.
    pub(crate) fn relief_stage(&self, crew: u32) -> Option<ReliefStage> {
        let found = self.all_relief().iter().find(|one| one.crew == crew)?;
        found.stage
    }

    /// Whether this crew is only borrowed.
    pub(crate) fn is_relief(&self, crew: u32) -> bool {
        self.relief_stage(crew).is_some()
    }

    /// Whether it is on its way out, and takes no more orders.
    pub(crate) fn is_leaving(&self, crew: u32) -> bool {
        self.relief_stage(crew) == Some(ReliefStage::GoesHome)
    }

    /// How many relief crews are here now.
    pub(crate) fn relief_here(&self) -> usize {
        let relief = self.all_relief().iter();
        relief.filter(|one| one.stage.is_some()).count()
    }

    /// The numbers of crews that have left.
    pub(crate) fn relief_gone(&self) -> impl Iterator<Item = u32> + Clone {
        let gone = self.all_relief().iter().filter(|one| one.stage.is_none());
        gone.map(|one| one.crew)
    }

    /// For the name of one of the player's own crews: its number if relief crews had none.
    pub(crate) fn number_without_relief(&self, crew: u32) -> u32 {
        let before = self.all_relief().iter().filter(|one| one.crew < crew);
        crew - before.count() as u32
    }

    /// The names that relief crews take, and which of them in turn this one is, from 0. `None` for
    /// one of the player's own.
    pub(crate) fn relief_names(&self, crew: u32) -> Option<(&[String], usize)> {
        let place = self.all_relief().iter().position(|one| one.crew == crew)?;
        Some((&self.rules.supply_orders.as_ref()?.names, place))
    }
}

impl Sim {
    fn can_fill_order(&self) -> Result<&SupplyOrderRules, RefusedReason> {
        let (Some(rules), Some(orders)) = (&self.rules.supply_orders, &self.supply_orders) else {
            return Err(RefusedReason::SwitchedOff);
        };
        let fall = self.clock.fall;
        if fall < rules.first_fall {
            return Err(RefusedReason::TooEarly);
        }
        // Once the fall has begun, the next calm is the one to wait for in either case.
        if self.clock.phase != Phase::Calm {
            return Err(RefusedReason::NotCalm);
        }
        if orders.filled_before_fall == Some(fall) {
            return Err(RefusedReason::OneOrderAFall);
        }
        if self.goods_at_pad(&rules.goods) < rules.count {
            return Err(RefusedReason::NotEnoughGoods);
        }
        Ok(rules)
    }

    pub(crate) fn order_supplies(&mut self, order: &SupplyCommand) -> Result<(), RefusedReason> {
        match *order {
            SupplyCommand::FillSupplyOrder { reward } => self.fill_order(reward),
            SupplyCommand::OrderShield { x, y } => self.order_shield(x, y),
        }
    }

    /// Whether goods can pay the rare metal of the next shield now, wherever it would stand.
    fn can_order_shield(&self) -> Result<&SupplyOrderRules, RefusedReason> {
        let rules = self.can_fill_order()?;
        let (metal, rare_metal) = self.shield_cost();
        if rare_metal == 0 {
            return Err(RefusedReason::NoRareMetalToSave);
        }
        if self.salvage.metal < metal {
            return Err(RefusedReason::NotEnoughMetal);
        }
        Ok(rules)
    }

    fn order_shield(&mut self, x: i32, y: i32) -> Result<(), RefusedReason> {
        let rules = self.can_order_shield()?;
        let (goods, count) = (rules.goods.clone(), rules.count);
        let (metal, rare_metal_saved) = self.shield_cost();
        // Refuses a place that is not possible before anything is taken.
        let shield = self.build_shield_for(x, y, (metal, 0))?;
        let taken = self.take_goods(None, &goods, count);
        debug_assert!(taken, "can_fill_order looked");
        self.order_is_filled();
        self.tell_supplies(SupplyEvent::ShieldOrdered {
            shield,
            x,
            y,
            goods,
            count,
            metal,
            rare_metal_saved,
        });
        Ok(())
    }

    fn order_is_filled(&mut self) {
        if let Some(orders) = &mut self.supply_orders {
            orders.filled_before_fall = Some(self.clock.fall);
        }
    }

    fn fill_order(&mut self, reward: SupplyReward) -> Result<(), RefusedReason> {
        let rules = self.can_fill_order()?;
        let (goods, count) = (rules.goods.clone(), rules.count);
        let metal = match reward {
            SupplyReward::Metal => rules.metal,
            SupplyReward::ReliefCrew => 0,
        };
        if !self.take_goods(None, &goods, count) {
            return Err(RefusedReason::NotEnoughGoods);
        }
        self.salvage.metal += metal;
        self.order_is_filled();
        let Point { x, y } = self.pad.at;
        self.tell_supplies(SupplyEvent::SupplyOrderFilled {
            reward,
            x,
            y,
            goods,
            count,
            metal,
        });
        if reward == SupplyReward::ReliefCrew {
            self.relief_arrives();
        }
        Ok(())
    }

    fn relief_arrives(&mut self) {
        let crew = self.add_borrowed_crew();
        if let Some(orders) = &mut self.supply_orders {
            orders.relief.push(Relief {
                crew,
                before_fall: self.clock.fall,
                stage: Some(ReliefStage::Here),
            });
        }
        let Point { x, y } = self.pad.at;
        self.tell_supplies(SupplyEvent::ReliefArrived {
            crew,
            name: self.crew_name(crew),
            x,
            y,
        });
    }

    fn set_relief_stage(&mut self, crew: u32, stage: Option<ReliefStage>) {
        let relief = self
            .supply_orders
            .iter_mut()
            .flat_map(|all| &mut all.relief);
        for one in relief.filter(|one| one.crew == crew) {
            one.stage = stage;
        }
    }

    fn relief_with(&self, fits: impl Fn(ReliefStage) -> bool) -> Vec<u32> {
        let relief = self.all_relief().iter();
        let here = relief.filter(|one| one.stage.is_some_and(&fits));
        here.map(|one| one.crew).collect()
    }

    /// As a calm begins, before anything asks how the player's crews are. Whoever is not at the
    /// pad yet walks home first, so that no metal is lost.
    pub(crate) fn relief_is_over(&mut self) {
        for crew in self.relief_with(|stage| stage != ReliefStage::GoesHome) {
            self.set_relief_stage(crew, Some(ReliefStage::GoesHome));
            if self.leaves_if_it_can(crew) {
                continue;
            }
            let found = self.crews.iter().find(|one| one.id == crew);
            if let Some(Point { x, y }) = found.map(|one| one.at) {
                self.tell_supplies(SupplyEvent::ReliefGoesHome { crew, x, y });
            }
        }
    }

    /// The last thing in a step, because other features count on the list of crews until then.
    pub(crate) fn follow_relief(&mut self) {
        if self.clock.outcome.is_some() {
            return;
        }
        self.warn_of_leaving();
        let mut has_left = false;
        for crew in self.relief_with(|stage| stage == ReliefStage::GoesHome) {
            has_left |= self.leaves_if_it_can(crew);
        }
        if has_left {
            // It may have been the last one that was up.
            self.rescue_if_stuck();
        }
    }

    fn warn_of_leaving(&mut self) {
        let Some(rules) = &self.rules.supply_orders else {
            return;
        };
        // After the last fall the run ends, and nobody leaves.
        let soon = self.clock.step + rules.warn_seconds * STEPS_PER_SECOND;
        if self.clock.phase != Phase::Salvage
            || self.clock.fall >= self.last_fall()
            || soon < self.clock.phase_ends
        {
            return;
        }
        for crew in self.relief_with(|stage| stage == ReliefStage::Here) {
            let found = self.crews.iter().find(|one| one.id == crew);
            let Some(Point { x, y }) = found.filter(|one| one.health > 0).map(|one| one.at) else {
                continue;
            };
            self.set_relief_stage(crew, Some(ReliefStage::LeavesSoon));
            self.tell_supplies(SupplyEvent::ReliefLeavesSoon {
                crew,
                x,
                y,
                leaves_at_step: self.clock.phase_ends,
            });
        }
    }

    /// A crew that is due to go leaves from the pad, or wherever it lies. Otherwise it is sent
    /// home. One that carries another crew brings that home first.
    fn leaves_if_it_can(&mut self, crew: u32) -> bool {
        let Some(index) = self.crews.iter().position(|one| one.id == crew) else {
            return false;
        };
        let one = &self.crews[index];
        if one.health > 0 {
            if matches!(one.task, Task::Carry { .. }) {
                return false;
            }
            let is_there = self.pad.at.within(self.rules.pad.radius, one.at);
            if !is_there {
                let on_its_way = one.task == Task::Shelter;
                if on_its_way || self.send_crew(index, Task::Shelter, self.pad.at) {
                    return false;
                }
            }
        }
        self.relief_leaves(index);
        true
    }

    fn relief_leaves(&mut self, index: usize) {
        let (crew, at) = (self.crews[index].id, self.crews[index].at);
        let down = self.crews[index].health == 0;
        // So that getting out of a truck does not send it anywhere.
        self.crews[index].stop(self.clock.step);
        self.unload(index, Task::Idle);
        // What it could not bring in stays where it is.
        self.drop_load(index);
        self.get_out(crew);
        if down {
            self.no_longer_down(crew);
        }
        self.hand_back_charge(index);
        self.crew_leaves_post(crew);
        self.defence_forgets(crew);
        self.weather_forgets_crew(crew);
        self.walk_on(crew);
        self.drill_forgets(crew);
        let name = self.crew_name(crew);
        self.crews.remove(index);
        self.remove_pack(index);
        self.remove_load(index);
        self.set_relief_stage(crew, None);
        self.tell_supplies(SupplyEvent::ReliefLeft {
            crew,
            name,
            x: at.x,
            y: at.y,
            down,
        });
    }

    fn tell_supplies(&mut self, event: SupplyEvent) {
        self.say(EventKind::Supplies(event));
    }

    pub(crate) fn supply_orders_view(&self) -> Option<SupplyOrdersView> {
        let rules = self.rules.supply_orders.as_ref()?;
        let (metal_cost, rare_metal_saved) = self.shield_cost();
        Some(SupplyOrdersView {
            goods: rules.goods.clone(),
            count: rules.count,
            metal: rules.metal,
            first_fall: rules.first_fall,
            refused: self.can_fill_order().err(),
            shield: ShieldOrderView {
                metal_cost,
                rare_metal_saved,
                refused: self.can_order_shield().err(),
            },
            guns_need: self.needed_by_guns(&rules.goods),
            mortars_need: self.room_in_mortars(&rules.goods),
        })
    }

    pub(crate) fn check_saved_supply_orders(&self) -> Result<(), String> {
        let (rules, orders) = match (&self.rules.supply_orders, &self.supply_orders) {
            (Some(rules), Some(orders)) => (rules, orders),
            (None, None) => return Ok(()),
            _ => return Err("supply orders are both on and off".into()),
        };
        let fall = self.clock.fall;
        let filled = orders.filled_before_fall;
        ensure(
            filled.is_none_or(|filled| (rules.first_fall..=fall).contains(&filled)),
            "the orders that were filled",
        )?;
        let start = self.rules.crews.start.len() as u32;
        let fits = |one: &Relief| {
            let found = self.crews.iter().find(|crew| crew.id == one.crew);
            let stage_fits = match one.stage {
                None => found.is_none(),
                Some(ReliefStage::Here) => found.is_some() && one.before_fall == fall,
                Some(ReliefStage::LeavesSoon) => {
                    found.is_some() && one.before_fall == fall && self.clock.phase == Phase::Salvage
                }
                // One that goes down leaves at once, but nobody leaves once the run is over.
                Some(ReliefStage::GoesHome) => {
                    found.is_some_and(|crew| crew.health > 0 || self.clock.outcome.is_some())
                        && one.before_fall < fall
                }
            };
            stage_fits
                && one.crew > start
                && one.before_fall >= rules.first_fall
                && Some(one.before_fall) <= filled
                && !self.is_hired(one.crew)
                && self.specialist(one.crew).is_none()
        };
        ensure(
            orders.relief.iter().all(fits)
                && (orders.relief)
                    .is_sorted_by(|a, b| a.crew < b.crew && a.before_fall < b.before_fall),
            "the relief crews",
        )
    }
}
