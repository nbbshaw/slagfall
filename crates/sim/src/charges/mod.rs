//! Charges: goods that a crew takes along to blow open a hot piece of slag, so that it can
//! gather the rare metal before it cools.
//!
//! A crew carries one at a time, and uses it by itself on the first pile that is worth it. It
//! picks one up on an order. Unless `only_ordered` is on, it also takes one by itself while it
//! shelters at the pad in a fall or the salvage, and then leaves what guns need for the next wave.

mod messages;
mod rules;

use serde::{Deserialize, Serialize};

pub use messages::*;
pub use rules::ChargeRules;

use crate::crews::Task;
use crate::point::Point;
use crate::save::ensure;
use crate::sim::Sim;
use crate::{EventKind, FinishedReason, Food, Phase, RefusedReason, Rules};

/// Raise this when what a save holds of this feature changes shape.
pub(crate) const VERSION: u32 = 1;

/// `None` in [`Sim`] while the feature is off.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Charges {
    /// One for each crew, in the same order.
    crews: Vec<Pack>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Pack {
    has_charge: bool,
    /// The pile that this crew blew open last.
    opened: Option<u32>,
}

impl Charges {
    pub(crate) fn new(rules: &Rules) -> Option<Self> {
        rules.charges.as_ref()?;
        Some(Self {
            crews: vec![Pack::default(); rules.crews.start.len()],
        })
    }
}

impl Sim {
    /// A new crew comes with none.
    pub(crate) fn add_pack(&mut self) {
        if let Some(charges) = &mut self.charges {
            charges.crews.push(Pack::default());
        }
    }

    /// A crew that leaves from the pad puts the goods of its charge back, as far as there is room.
    pub(crate) fn hand_back_charge(&mut self, index: usize) {
        let Some(rules) = self
            .rules
            .charges
            .as_ref()
            .filter(|_| self.has_charge(index))
        else {
            return;
        };
        let (goods, count) = (rules.goods.clone(), rules.goods_each);
        let crew = &self.crews[index];
        if crew.health > 0 && self.pad.at.within(self.rules.pad.radius, crew.at) {
            self.bring_goods(&goods, count);
        }
    }

    /// For a crew that leaves for good.
    pub(crate) fn remove_pack(&mut self, index: usize) {
        if let Some(charges) = &mut self.charges {
            charges.crews.remove(index);
        }
    }

    pub(crate) fn order_charge(&mut self, order: &ChargeOrder) -> Result<(), RefusedReason> {
        let ChargeOrder::FetchCharge { crew, building } = *order;
        let at = self.place_of_charges(building)?;
        let index = self.crews.iter().position(|other| other.id == crew);
        let index = index.ok_or(RefusedReason::NoSuchCrew)?;
        if self.has_charge(index) {
            return Err(RefusedReason::HasCharge);
        }
        self.order_crew(crew, Task::FetchCharge { building }, at)
    }

    /// Where a crew goes for a charge. `None` stands for the landing pad.
    pub(crate) fn place_of_charges(&self, building: Option<u32>) -> Result<Point, RefusedReason> {
        let rules = self.rules.charges.as_ref();
        let rules = rules.ok_or(RefusedReason::SwitchedOff)?;
        match building {
            None => Ok(self.pad.at),
            Some(id)
                if self.goods_made_by(id)? != Some(&rules.goods)
                    && !(self.storehouse(id)?)
                        .is_some_and(|all| all.goods.contains(&rules.goods)) =>
            {
                Err(RefusedReason::WrongGoods)
            }
            Some(id) => {
                let tiles = self.tiles_of(id).ok_or(RefusedReason::NoSuchBuilding)?;
                Ok(tiles.middle())
            }
        }
    }

    fn has_charge(&self, index: usize) -> bool {
        self.charges
            .as_ref()
            .is_some_and(|charges| charges.crews[index].has_charge)
    }

    /// Crews that are where the goods are wait there until there is enough for a charge.
    pub(crate) fn pick_up_charges(&mut self) {
        let Some(rules) = &self.rules.charges else {
            return;
        };
        let (goods, count) = (rules.goods.clone(), rules.goods_each);
        // Before a fall the player may have other plans for the goods.
        let by_itself =
            !rules.only_ordered && matches!(self.clock.phase, Phase::Fall | Phase::Salvage);
        let kept = self.needed_by_guns(&goods);
        // Crews that were sent for one come before those that only shelter.
        let mut in_turn: Vec<usize> = (0..self.crews.len()).collect();
        in_turn.sort_by_key(|&index| self.crews[index].task == Task::Shelter);
        for index in in_turn {
            let crew = &self.crews[index];
            let building = match crew.task {
                // A crew that rests until it eats would only keep it from the others.
                Task::Shelter if by_itself && self.food(crew.id) != Food::Resting => None,
                Task::FetchCharge { building } => building,
                _ => continue,
            };
            if crew.arrived_on_step.is_none() || self.has_charge(index) {
                continue;
            }
            // A crew that only shelters leaves what guns need at the pad. When that has nothing to
            // spare, it looks on the shelves nearby, from which no gun loads.
            let building = if crew.task == Task::Shelter
                && self.goods_at_pad(&goods) < kept.saturating_add(count)
            {
                let store = self.shelves(&goods).take_near(crew.at, count);
                if store.is_none() {
                    continue;
                }
                store
            } else {
                building
            };
            if !self.take_goods(building, &goods, count) {
                continue;
            }
            if let Some(charges) = &mut self.charges {
                charges.crews[index].has_charge = true;
            }
            let crew = &self.crews[index];
            let was_sent = crew.task != Task::Shelter;
            self.say(EventKind::Charges(ChargeEvent::ChargeTaken {
                crew: crew.id,
                building,
                x: crew.at.x,
                y: crew.at.y,
            }));
            if was_sent {
                self.finish(index, FinishedReason::ChargeTaken);
            }
        }
    }

    /// How many times as fast as without a charge this crew gathers from this pile. Uses its charge
    /// if the pile is worth one.
    pub(crate) fn charge_times(&mut self, index: usize, pile: u32, rare_metal: u32) -> u32 {
        let (Some(rules), Some(charges)) = (&self.rules.charges, &mut self.charges) else {
            return 1;
        };
        let faster = rules.gather_times;
        let pack = &mut charges.crews[index];
        if pack.opened == Some(pile) {
            return faster;
        }
        if !pack.has_charge || rare_metal < rules.least_rare_metal {
            return 1;
        }
        *pack = Pack {
            has_charge: false,
            opened: Some(pile),
        };
        let crew = &self.crews[index];
        self.say(EventKind::Charges(ChargeEvent::ChargeUsed {
            crew: crew.id,
            pile,
            x: crew.at.x,
            y: crew.at.y,
        }));
        faster
    }

    pub(crate) fn charges_view(&self) -> Option<ChargesView> {
        let rules = self.rules.charges.as_ref()?;
        let crews = self.crews.iter().enumerate();
        let crews = crews.filter(|&(index, _)| self.has_charge(index));
        Some(ChargesView {
            goods: rules.goods.clone(),
            goods_each: rules.goods_each,
            gather_times: rules.gather_times,
            least_rare_metal: rules.least_rare_metal,
            guns_need: self.needed_by_guns(&rules.goods),
            mortars_need: (self.rules.mortars.as_ref())
                .map(|_| self.missed_in_magazines(&rules.goods)),
            in_ground: self.still_in_ground(&rules.goods),
            crews: crews.map(|(_, crew)| crew.id).collect(),
        })
    }

    pub(crate) fn check_saved_charges(&self) -> Result<(), String> {
        let packs = match (&self.rules.charges, &self.charges) {
            (None, None) => return Ok(()),
            (Some(_), Some(charges)) => &charges.crews,
            _ => return Err("charges are both on and off".into()),
        };
        ensure(
            packs.len() == self.crew_count()
                && packs
                    .iter()
                    .all(|pack| pack.opened.is_none_or(|pile| self.had_pile(pile))),
            "the charges that crews carry",
        )
    }
}
