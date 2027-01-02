//! Trucks: building one, who drives it, and what slag does to it.
//!
//! A crew that drives does everything it does on foot, and is faster on roads. The truck is
//! always where its driver is, and stays where the driver leaves it.

mod messages;
mod rules;

use serde::{Deserialize, Serialize};

pub use messages::{TruckEvent, TruckOrder, TruckView, TrucksView};
pub use rules::TruckRules;

use crate::crews::{Job, Task};
use crate::falls::Zone;
use crate::point::Point;
use crate::save::{ensure, is_on_map};
use crate::shields::Toll;
use crate::sim::Sim;
use crate::{EventKind, FinishedReason, RefusedReason, Rules};

/// Raise this when what a save holds of this feature changes shape.
pub(crate) const VERSION: u32 = 1;

/// `None` in [`Sim`] while the feature is off.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Trucks {
    /// The first has id 1, and none ever goes.
    placed: Vec<Truck>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Truck {
    id: u32,
    at: Point,
    /// One with none left is broken: nobody drives it until it is repaired a little.
    health: u32,
    driver: Option<u32>,
}

impl Trucks {
    pub(crate) fn new(rules: &Rules) -> Option<Self> {
        rules.trucks.as_ref().map(|_| Self::default())
    }

    /// Broken ones count too. Crews are few, so building needs no limit of its own.
    fn next_cost(&self, rules: &TruckRules) -> u32 {
        let built = self.placed.len() as u32;
        rules.metal_cost + rules.metal_cost_rise * built
    }
}

impl Sim {
    pub(crate) fn order_truck(&mut self, order: TruckOrder) -> Result<(), RefusedReason> {
        if self.trucks.is_none() {
            return Err(RefusedReason::NotUnderstood);
        }
        match order {
            TruckOrder::BuildTruck {} => self.build_truck(),
            TruckOrder::TakeTruck { crew, truck } => {
                let found = self.find_truck(truck)?;
                if found.driver.is_some() {
                    return Err(RefusedReason::TruckTaken);
                }
                if found.health == 0 {
                    return Err(RefusedReason::TruckBroken);
                }
                let at = found.at;
                let index = self.crews.iter().position(|other| other.id == crew);
                let job = index.and_then(|index| match self.fills_up_at(index) {
                    // The player never chose that pile, so this order ends the work there.
                    Some(_) => Some(Job::BringHome),
                    None => self.crews[index].task.job(),
                });
                self.order_crew(crew, Task::TakeTruck { truck, job }, at)
            }
            TruckOrder::LeaveTruck { crew } => {
                if !self.crews.iter().any(|other| other.id == crew) {
                    return Err(RefusedReason::NoSuchCrew);
                }
                if self.driven_by(crew).is_none() {
                    return Err(RefusedReason::NotDriving);
                }
                // It brings the truck home.
                if self.is_leaving(crew) {
                    return Err(RefusedReason::CrewLeaving);
                }
                self.get_out(crew);
                Ok(())
            }
            TruckOrder::RepairTruck { crew, truck } => {
                let found = self.find_truck(truck)?;
                if found.driver.is_some_and(|driver| driver != crew) {
                    return Err(RefusedReason::TruckTaken);
                }
                if found.health == self.full_truck_health() {
                    return Err(RefusedReason::NothingToRepair);
                }
                self.order_crew(crew, Task::RepairTruck { truck }, found.at)
            }
        }
    }

    fn placed_trucks(&self) -> &[Truck] {
        self.trucks.as_ref().map_or(&[], |all| &all.placed)
    }

    fn placed_trucks_mut(&mut self) -> &mut [Truck] {
        self.trucks.as_mut().map_or(&mut [], |all| &mut all.placed)
    }

    fn find_truck(&self, id: u32) -> Result<&Truck, RefusedReason> {
        let found = self.placed_trucks().iter().find(|truck| truck.id == id);
        found.ok_or(RefusedReason::NoSuchTruck)
    }

    fn driven_by(&self, crew: u32) -> Option<&Truck> {
        let mut trucks = self.placed_trucks().iter();
        trucks.find(|truck| truck.driver == Some(crew))
    }

    fn full_truck_health(&self) -> u32 {
        self.rules.trucks.as_ref().map_or(0, |rules| rules.health)
    }

    fn build_truck(&mut self) -> Result<(), RefusedReason> {
        let (Some(trucks), Some(rules)) = (&mut self.trucks, &self.rules.trucks) else {
            return Err(RefusedReason::NotUnderstood);
        };
        let id = trucks.placed.len() as u32 + 1;
        let metal = trucks.next_cost(rules);
        if self.salvage.metal < metal {
            return Err(RefusedReason::NotEnoughMetal);
        }
        let rare_metal = rules.rare_metal_cost;
        if self.salvage.rare_metal < rare_metal {
            return Err(RefusedReason::NotEnoughRareMetal);
        }
        self.salvage.metal -= metal;
        self.salvage.rare_metal -= rare_metal;
        let at = self.pad.at;
        trucks.placed.push(Truck {
            id,
            at,
            health: rules.health,
            driver: None,
        });
        let Point { x, y } = at;
        self.tell_truck(TruckEvent::TruckBuilt {
            truck: id,
            x,
            y,
            metal,
            rare_metal,
        });
        self.rescue_if_stuck();
        Ok(())
    }

    pub(crate) fn driver_rules(&self, crew: u32) -> Option<&TruckRules> {
        self.driven_by(crew)?;
        self.rules.trucks.as_ref()
    }

    /// For a crew that has reached a truck to drive it. It then goes on with its job.
    pub(crate) fn get_in(&mut self, index: usize, id: u32, job: Option<Job>) {
        // Turning one crew away can send it to the shelter, and then the next one arrives here
        // before it is turned away too.
        let truck = self.find_truck(id).expect("no truck ever goes");
        if truck.driver.is_some() || truck.health == 0 {
            let why = if truck.driver.is_some() {
                FinishedReason::TruckTaken
            } else {
                FinishedReason::TruckBroken
            };
            self.finish(index, why);
            return;
        }
        let crew = self.crews[index].id;
        self.get_out(crew);
        let mut trucks = self.placed_trucks_mut().iter_mut();
        let truck = trucks.find(|truck| truck.id == id);
        let truck = truck.expect("no truck ever goes");
        truck.driver = Some(crew);
        let Point { x, y } = truck.at;
        let back_to = match job {
            Some(Job::Gather { pile }) => self.pile_to_return_to(index, pile),
            _ => None,
        };
        self.tell_truck(TruckEvent::TruckTaken {
            truck: id,
            crew,
            x,
            y,
            back_to_pile: back_to.map(|(pile, _)| pile),
        });
        self.turn_away(id, FinishedReason::TruckTaken, |task| {
            matches!(task, Task::TakeTruck { .. } | Task::RepairTruck { .. })
        });
        self.go_on_with(index, job, back_to);
    }

    /// A crew whose pile is gone takes home what it has, or stops. Without time to go back, it
    /// takes shelter.
    fn go_on_with(&mut self, index: usize, job: Option<Job>, back_to: Option<(u32, Point)>) {
        match (job, back_to) {
            (None, _) => {}
            (Some(_), Some((pile, at))) => {
                if !self.send_crew(index, Task::Gather { pile }, at) {
                    self.finish(index, FinishedReason::NoWayThere);
                }
            }
            (Some(Job::Gather { pile }), None) if self.is_pile(pile) => {
                self.send_crew(index, Task::Shelter, self.pad.at);
                self.arrivals();
            }
            (Some(Job::Gather { .. }), None) => self.stop_or_carry_home(index, None),
            (Some(Job::BringHome), None) => self.bring_home(index),
        }
    }

    /// Does nothing for a crew on foot. One on its way goes on without the truck.
    pub(crate) fn get_out(&mut self, crew: u32) {
        let mut trucks = self.placed_trucks_mut().iter_mut();
        let Some(truck) = trucks.find(|truck| truck.driver == Some(crew)) else {
            return;
        };
        truck.driver = None;
        let (id, Point { x, y }) = (truck.id, truck.at);
        self.tell_truck(TruckEvent::TruckLeft {
            truck: id,
            crew,
            x,
            y,
        });
        if let Some(index) = self.crews.iter().position(|other| other.id == crew) {
            self.drop_what_is_too_much(index);
            if self.fills_up_at(index).is_some() {
                // Only a truck goes on to piles by itself.
                self.stop_or_carry_home(index, None);
            } else {
                self.find_new_way(index);
            }
        }
    }

    /// For the driver of a truck that has just broken. The load stays where the truck is.
    fn wreck_under(&mut self, driver: u32) {
        let index = self.crews.iter().position(|crew| crew.id == driver);
        let index = index.expect("the driver is a crew");
        self.drop_load(index);
        if self.fills_up_at(index).is_some() {
            self.finish(index, FinishedReason::TruckBroken);
        }
        self.get_out(driver);
        if matches!(self.crews[index].task, Task::Deliver { .. }) {
            self.finish(index, FinishedReason::TruckBroken);
        }
    }

    /// Stops the crews whose task with this truck can't go on.
    fn turn_away(&mut self, id: u32, why: FinishedReason, stops: impl Fn(Task) -> bool) {
        for index in 0..self.crews.len() {
            let task = self.crews[index].task;
            let is_here = matches!(task, Task::TakeTruck { truck, .. } | Task::RepairTruck { truck }
                if truck == id);
            if is_here && stops(task) {
                self.finish(index, why);
            }
        }
    }

    /// Trucks go where their drivers have gone.
    pub(crate) fn move_trucks(&mut self) {
        let Some(trucks) = &mut self.trucks else {
            return;
        };
        for truck in &mut trucks.placed {
            let mut crews = self.crews.iter();
            if let Some(driver) = crews.find(|crew| Some(crew.id) == truck.driver) {
                truck.at = driver.at;
            }
        }
    }

    pub(crate) fn damage_trucks(&mut self, zone: &Zone, toll: &mut Toll) {
        let Some(rules) = &self.rules.trucks else {
            return;
        };
        let full_damage = zone.size * rules.damage_per_size;
        let blast = zone.size as i32 * self.rules.falls.blast_radius_per_size;
        for index in 0..self.placed_trucks().len() {
            let truck = &self.placed_trucks()[index];
            if truck.health == 0 || !truck.at.within(blast, zone.lands_at) {
                continue;
            }
            let (id, at, driver) = (truck.id, truck.at, truck.driver);
            let Point { x, y } = at;
            let rest = self.past_wall(zone, at, toll);
            if rest.is_nothing() {
                continue;
            }
            let (cover, shield) = match self.stop_blast(zone, at, toll) {
                Ok(shield) => {
                    self.tell_truck(TruckEvent::TruckSaved {
                        truck: id,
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
            let truck = &mut self.placed_trucks_mut()[index];
            let damage = rest.of(full_damage).min(truck.health);
            truck.health -= damage;
            let health = truck.health;
            self.tell_truck(TruckEvent::TruckDamaged {
                truck: id,
                zone: zone.id,
                x,
                y,
                size: toll.size,
                damage,
                health,
                cover,
                shield,
            });
            if health == 0 {
                if let Some(driver) = driver {
                    self.wreck_under(driver);
                }
                self.turn_away(id, FinishedReason::TruckBroken, |task| {
                    matches!(task, Task::TakeTruck { .. })
                });
            }
        }
    }

    /// Whether a truck stands within this distance that slag could still damage.
    pub(crate) fn could_hurt_truck(&self, at: Point, blast: i32) -> bool {
        let mut trucks = self.placed_trucks().iter();
        trucks.any(|truck| truck.health > 0 && truck.at.within(blast, at))
    }

    /// Its health now and at most.
    pub(crate) fn truck_health(&self, id: u32) -> (u32, u32) {
        let truck = self.find_truck(id).expect("no truck ever goes");
        (truck.health, self.full_truck_health())
    }

    pub(crate) fn truck_repaired(&mut self, id: u32, crew: u32, health: u32) {
        let mut trucks = self.placed_trucks_mut().iter_mut();
        let truck = trucks.find(|truck| truck.id == id);
        let truck = truck.expect("no truck ever goes");
        truck.health = health;
        let Point { x, y } = truck.at;
        self.tell_truck(TruckEvent::TruckRepaired {
            truck: id,
            crew,
            x,
            y,
            health,
        });
    }

    fn tell_truck(&mut self, event: TruckEvent) {
        self.say(EventKind::Trucks(event));
    }

    pub(crate) fn trucks_view(&self) -> Option<TrucksView> {
        let (trucks, rules) = (self.trucks.as_ref()?, self.rules.trucks.as_ref()?);
        let view = |truck: &Truck| TruckView {
            id: truck.id,
            x: truck.at.x,
            y: truck.at.y,
            health: truck.health,
            max_health: rules.health,
            driver: truck.driver,
        };
        Some(TrucksView {
            truck_metal_cost: trucks.next_cost(rules),
            truck_rare_metal_cost: rules.rare_metal_cost,
            road_speed_percent: rules.road_speed_percent,
            open_speed_percent: rules.open_speed_percent,
            damage_per_size: rules.damage_per_size,
            fill_up: self.must_carry() && self.fills_up(),
            placed: trucks.placed.iter().map(view).collect(),
        })
    }

    /// Whether this crew may be on its way to drive this truck, if the truck is at this place.
    pub(crate) fn can_be_taking(&self, id: u32, at: Point) -> bool {
        let truck = self.find_truck(id);
        truck.is_ok_and(|truck| truck.at == at && truck.driver.is_none() && truck.health > 0)
    }

    /// The same for repairing it.
    pub(crate) fn can_be_repairing(&self, id: u32, crew: u32, at: Point) -> bool {
        self.find_truck(id)
            .is_ok_and(|truck| truck.at == at && truck.driver.is_none_or(|driver| driver == crew))
    }

    pub(crate) fn check_saved_trucks(&self) -> Result<(), String> {
        ensure(
            self.rules.trucks.is_some() == self.trucks.is_some(),
            "trucks are both on and off",
        )?;
        let (Some(trucks), Some(rules)) = (&self.trucks, &self.rules.trucks) else {
            return Ok(());
        };
        // Far more than anyone can build at the price in `trucks.json`, and few enough that the next price cannot overflow.
        ensure(trucks.placed.len() <= 10_000, "the number of trucks")?;
        for (index, truck) in trucks.placed.iter().enumerate() {
            let drives = |driver: u32| {
                let mut crews = self.crews.iter();
                let has_other = trucks.placed[..index]
                    .iter()
                    .any(|other| other.driver == Some(driver));
                !has_other
                    && truck.health > 0
                    && crews.any(|crew| crew.id == driver && crew.health > 0 && crew.at == truck.at)
            };
            ensure(
                truck.id as usize == index + 1
                    && is_on_map(truck.at)
                    && truck.health <= rules.health
                    && truck.driver.is_none_or(drives),
                "a truck",
            )?;
        }
        Ok(())
    }
}
