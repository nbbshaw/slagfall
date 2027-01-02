//! Trucks, which are off in the shipped rules.

use super::upgrades::{fit, free_upgrades};
use super::*;
use crate::fall_loop::content;
use crate::roads::{PAD, lay, refused, rich, steps_to_arrive, with_roads};

const TRUCKS: TruckRules = TruckRules {
    metal_cost: 50,
    metal_cost_rise: 0,
    rare_metal_cost: 30,
    road_speed_percent: 300,
    open_speed_percent: 150,
    health: 60,
    damage_per_size: 30,
};

/// Twenty tiles from the pad.
const FAR: i32 = PAD + 20 * 256;

pub fn with_trucks(mut rules: Rules) -> Rules {
    rules = with_roads(rules);
    rules.trucks = Some(TruckRules {
        metal_cost: 10,
        metal_cost_rise: 40,
        rare_metal_cost: 0,
        ..TRUCKS
    });
    rules
}

pub fn build() -> Order {
    Order::Trucks(TruckOrder::BuildTruck {})
}

pub fn take(crew: u32, truck: u32) -> Order {
    Order::Trucks(TruckOrder::TakeTruck { crew, truck })
}

pub fn leave(crew: u32) -> Order {
    Order::Trucks(TruckOrder::LeaveTruck { crew })
}

fn mend(crew: u32, truck: u32) -> Order {
    Order::Trucks(TruckOrder::RepairTruck { crew, truck })
}

/// All three crews and a truck are at the pad, and a road leads to `FAR`.
pub fn with_truck(rules: Rules) -> Sim {
    let mut sim = rich(with_trucks(rules));
    give(&mut sim, lay(PAD, PAD, FAR, PAD));
    let built = EventKind::Trucks(TruckEvent::TruckBuilt {
        truck: 1,
        x: PAD,
        y: PAD,
        metal: 10,
        rare_metal: 0,
    });
    assert_eq!(give(&mut sim, build()), [built]);
    sim
}

fn truck(sim: &Sim) -> TruckView {
    sim.snapshot().trucks.unwrap().placed.swap_remove(0)
}

fn is_finished(events: &[EventKind], id: u32, why: FinishedReason) -> bool {
    events.iter().any(
        |event| matches!(event, EventKind::CrewFinished { crew, reason, .. } if *crew == id && *reason == why),
    )
}

#[test]
fn trucks_ship_switched_off() {
    assert!(content("trucks").contains("\"on\": false"));
    let mut sim = sim_with(1, with_roads(rules()));
    assert_eq!(sim.snapshot().trucks, None);
    for order in [build(), take(1, 1), leave(1), mend(1, 1)] {
        let answer = give(&mut sim, order);
        assert_eq!(answer, refused(RefusedReason::NotUnderstood));
    }
}

/// The shipped file is thrown away while it is off, so this checks it as if it were on.
#[test]
fn the_shipped_file_is_good_when_switched_on_with_roads() {
    let on = |roads: bool| {
        Rules::from_files(|name| match name {
            "trucks" => content(name).replace("\"on\": false", "\"on\": true"),
            "roads" if roads => content(name).replace("\"on\": false", "\"on\": true"),
            "crews" => content(name).replacen('{', "{\"walk_around\": true,", 1),
            _ => content(name),
        })
    };
    assert_eq!(on(true).unwrap().trucks, Some(TRUCKS));
    assert_eq!(
        on(false).unwrap_err(),
        "trucks.json: trucks need roads to be on"
    );
}

#[test]
fn a_truck_that_is_slower_on_a_road_than_a_crew_on_foot_is_refused() {
    let with_road_speed = |percent: u32| {
        let speed = format!("\"road_speed_percent\": {percent}");
        Rules::from_files(|name| match name {
            "trucks" => content(name)
                .replace("\"on\": false", "\"on\": true")
                .replace("\"road_speed_percent\": 300", &speed),
            "roads" => content(name).replace("\"on\": false", "\"on\": true"),
            "crews" => content(name).replacen('{', "{\"walk_around\": true,", 1),
            _ => content(name),
        })
    };
    let on_foot = with_road_speed(300).unwrap().roads.unwrap().speed_percent;
    assert!(with_road_speed(on_foot).is_ok());
    assert_eq!(
        with_road_speed(on_foot - 1).unwrap_err(),
        "trucks.json: a truck must not be slower on a road than a crew on foot"
    );
}

#[test]
fn a_bad_order_is_refused_with_the_reason() {
    let mut poor = sim_with(1, with_trucks(rules()));
    let refusals = |sim: &mut Sim, orders: &[(Order, RefusedReason)]| {
        for (order, reason) in orders {
            let state = sim.checksum();
            assert_eq!(give(sim, order.clone()), refused(*reason), "{order:?}");
            assert_eq!(sim.checksum(), state);
        }
    };
    refusals(
        &mut poor,
        &[
            (build(), RefusedReason::NotEnoughMetal),
            (take(1, 1), RefusedReason::NoSuchTruck),
            (mend(1, 1), RefusedReason::NoSuchTruck),
            (leave(1), RefusedReason::NotDriving),
            (leave(9), RefusedReason::NoSuchCrew),
        ],
    );
    let mut sim = with_truck(rules());
    refusals(
        &mut sim,
        &[
            (take(9, 1), RefusedReason::NoSuchCrew),
            (mend(1, 1), RefusedReason::NothingToRepair),
        ],
    );
    give(&mut sim, take(1, 1));
    refusals(
        &mut sim,
        &[
            (take(2, 1), RefusedReason::TruckTaken),
            (take(1, 1), RefusedReason::TruckTaken),
            (mend(2, 1), RefusedReason::TruckTaken),
        ],
    );
}

#[test]
fn a_truck_can_cost_rare_metal_too() {
    let mut rules = with_trucks(rules());
    let trucks = rules.trucks.as_mut().unwrap();
    trucks.metal_cost_rise = 0;
    trucks.rare_metal_cost = 1;
    let mut sim = rich(rules);
    let refusal = refused(RefusedReason::NotEnoughRareMetal);
    let poor = sim.snapshot();
    assert_eq!(poor.rare_metal, 0);
    assert_eq!(give(&mut sim, build()), refusal);
    assert_eq!(sim.snapshot().metal, poor.metal);

    // Only slag that has just come down holds any.
    let until_salvage = SALVAGE_AT - sim.step();
    run(&mut sim, until_salvage);
    let piles = sim.snapshot().piles;
    let hot = piles.iter().max_by_key(|pile| pile.rare_metal).unwrap();
    let pile = hot.id;
    give(&mut sim, Order::Gather { crew: 1, pile });
    let until_calm = CYCLE - sim.step() % CYCLE;
    run(&mut sim, until_calm);
    let before = sim.snapshot();
    let view = before.trucks.unwrap();
    assert_eq!((view.truck_metal_cost, view.truck_rare_metal_cost), (10, 1));
    let built = EventKind::Trucks(TruckEvent::TruckBuilt {
        truck: 1,
        x: PAD,
        y: PAD,
        metal: 10,
        rare_metal: 1,
    });
    assert_eq!(give(&mut sim, build()), [built]);
    let paid = sim.snapshot();
    assert_eq!(paid.metal, before.metal - 10);
    assert_eq!(paid.rare_metal, before.rare_metal - 1);
    assert_eq!(paid.trucks.unwrap().truck_metal_cost, 10);
}

#[test]
fn only_trucks_that_cost_metal_may_stay_at_one_price() {
    let checked = |metal_cost, metal_cost_rise| {
        let mut rules = with_trucks(rules());
        rules.trucks = Some(TruckRules {
            metal_cost,
            metal_cost_rise,
            ..TRUCKS
        });
        Sim::new(1, rules, Region::flat()).is_ok()
    };
    assert!(checked(50, 0) && checked(0, 1));
    assert!(!checked(0, 0));
}

#[test]
fn each_truck_costs_more_than_the_last_and_crews_drive_one_each() {
    let mut rules = with_trucks(rules());
    rules.trucks.as_mut().unwrap().metal_cost_rise = 5;
    let mut sim = rich(rules);
    for (id, price) in [(1, 10), (2, 15), (3, 20)] {
        assert_eq!(sim.snapshot().trucks.unwrap().truck_metal_cost, price);
        let metal = sim.snapshot().metal;
        give(&mut sim, build());
        assert_eq!(sim.snapshot().metal, metal - price);
        give(&mut sim, take(id, id));
    }
    let trucks = sim.snapshot().trucks.unwrap();
    assert_eq!(trucks.truck_metal_cost, 25);
    let drivers: Vec<_> = trucks.placed.iter().map(|truck| truck.driver).collect();
    assert_eq!(drivers, [Some(1), Some(2), Some(3)]);
    give(&mut sim, take(1, 3));
    assert_eq!(sim.snapshot().trucks.unwrap().placed[0].driver, Some(1));
}

#[test]
fn a_driver_is_three_times_as_fast_on_a_road_and_takes_the_truck_along() {
    let mut sim = with_truck(rules());
    let events = give(&mut sim, take(1, 1));
    let taken = EventKind::Trucks(TruckEvent::TruckTaken {
        truck: 1,
        crew: 1,
        x: PAD,
        y: PAD,
        back_to_pile: None,
    });
    assert_eq!(events.last(), Some(&taken));
    assert_eq!(truck(&sim).driver, Some(1));
    assert_eq!(sim.snapshot().crews[0].task, TaskKind::Idle);
    give(&mut sim, move_crew(1, FAR, PAD));
    // On foot this takes 134 steps, and 77 by road.
    assert_eq!(steps_to_arrive(&mut sim), 52);
    assert_eq!((truck(&sim).x, truck(&sim).y), (FAR, PAD));
}

#[test]
fn off_the_road_a_driver_is_half_as_fast_again_as_on_foot() {
    let mut sim = with_truck(rules());
    give(&mut sim, take(1, 1));
    give(&mut sim, move_crew(1, PAD, FAR));
    // On foot this takes 134 steps.
    assert_eq!(steps_to_arrive(&mut sim), 89);
}

/// A faster suit works again as soon as the crew gets out.
#[test]
fn a_suit_changes_how_fast_a_crew_walks_and_not_how_fast_it_drives() {
    let steps = |suit: bool, drives: bool| {
        let mut rules = free_upgrades(rules());
        rules.phases.calm_seconds = vec![600];
        let mut sim = with_truck(rules);
        give(&mut sim, Order::ShelterCrew { crew: 1 });
        run(&mut sim, 200);
        give(&mut sim, take(1, 1));
        if suit {
            for upgrade in ["padded_suit", "runner_frame"] {
                let events = fit(&mut sim, upgrade, 1);
                let refused = |event: &EventKind| matches!(event, EventKind::OrderRefused { .. });
                assert!(!events.iter().any(refused), "{events:?}");
            }
        }
        if !drives {
            give(&mut sim, leave(1));
        }
        give(&mut sim, move_crew(1, PAD, FAR));
        steps_to_arrive(&mut sim)
    };
    assert_eq!(steps(true, true), steps(false, true));
    assert!(steps(true, false) < steps(false, false));
}

#[test]
fn a_crew_that_gets_out_on_the_way_goes_on_without_the_truck() {
    let mut sim = with_truck(rules());
    give(&mut sim, take(1, 1));
    give(&mut sim, move_crew(1, FAR, PAD));
    run(&mut sim, 30);
    let left = truck(&sim);
    assert!(left.x > PAD);
    give(&mut sim, leave(1));
    let events = kinds(run(&mut sim, 200));
    let there = |event: &EventKind| matches!(event, EventKind::CrewArrived { crew: 1, .. });
    assert!(events.iter().any(there));
    assert_eq!(
        truck(&sim),
        TruckView {
            driver: None,
            ..left
        }
    );
    // Another crew can fetch it from there.
    give(&mut sim, take(2, 1));
    assert_eq!(sim.snapshot().crews[1].task, TaskKind::TakeTruck);
    run(&mut sim, 200);
    assert_eq!(truck(&sim).driver, Some(2));
}

#[test]
fn only_the_first_of_two_crews_gets_the_truck() {
    let mut sim = with_truck(rules());
    give(&mut sim, move_crew(1, FAR, PAD));
    give(&mut sim, move_crew(2, PAD + 512, PAD));
    run(&mut sim, 200);
    give(&mut sim, take(1, 1));
    give(&mut sim, take(2, 1));
    let events = kinds(run(&mut sim, 50));
    assert_eq!(truck(&sim).driver, Some(2));
    assert!(is_finished(&events, 1, FinishedReason::TruckTaken));
}

/// In a warning, each crew that is turned away goes to the shelter at once.
#[test]
fn only_one_of_three_crews_that_arrive_together_in_a_warning_gets_the_truck() {
    let mut rules = rules();
    rules.crews.shelter_after_work = true;
    let mut sim = with_truck(rules);
    for crew in 1..=3 {
        give(&mut sim, move_crew(crew, PAD + 2000, PAD));
    }
    while sim.snapshot().phase != Phase::Warning {
        sim.advance();
    }
    for crew in 1..=3 {
        give(&mut sim, take(crew, 1));
    }
    let events = kinds(run(&mut sim, 60));
    let takers: Vec<u32> = events
        .iter()
        .filter_map(|event| match event {
            EventKind::Trucks(TruckEvent::TruckTaken { crew, .. }) => Some(*crew),
            _ => None,
        })
        .collect();
    assert_eq!((takers, truck(&sim).driver), (vec![1], Some(1)));
    for crew in [2, 3] {
        assert!(is_finished(&events, crew, FinishedReason::TruckTaken));
        let crew = &sim.snapshot().crews[crew as usize - 1];
        assert_eq!(crew.task, TaskKind::Shelter);
    }
}

#[test]
fn a_crew_that_gets_out_on_a_road_walks_on_at_its_own_pace() {
    let steps = |ordered_again: bool| {
        let mut sim = with_truck(rules());
        give(&mut sim, take(1, 1));
        give(&mut sim, move_crew(1, FAR, PAD));
        run(&mut sim, 20);
        give(&mut sim, leave(1));
        if ordered_again {
            // The order it already has would change nothing.
            give(&mut sim, move_crew(1, PAD, PAD));
            give(&mut sim, move_crew(1, FAR, PAD));
        }
        steps_to_arrive(&mut sim)
    };
    assert_eq!(steps(false), steps(true));
}

/// This truck gains nothing on a road, so it takes the straight way over open ground.
#[test]
fn a_driver_chooses_its_way_by_the_speed_of_the_truck() {
    let mut rules = with_trucks(rules());
    let on_foot = rules.roads.as_ref().unwrap().speed_percent;
    let trucks = rules.trucks.as_mut().unwrap();
    trucks.road_speed_percent = on_foot;
    trucks.open_speed_percent = on_foot;
    let mut sim = rich(rules);
    give(&mut sim, build());
    give(&mut sim, lay(PAD, PAD, FAR, PAD));
    give(&mut sim, lay(FAR, PAD, FAR, FAR));
    give(&mut sim, take(1, 1));
    for crew in [1, 2] {
        give(&mut sim, move_crew(crew, FAR, FAR));
    }
    run(&mut sim, 40);
    let crews = sim.snapshot().crews;
    assert!(crews[0].y > PAD + 1000, "the driver: {:?}", crews[0]);
    assert!((crews[1].y - PAD).abs() < 256, "on foot: {:?}", crews[1]);
}

/// One piece of slag reaches everything, and no shield helps.
fn rules_with_one_blast() -> Rules {
    let mut rules = rules_with_small_slag(1);
    rules.shields.radius = 0;
    rules.crews.damage_per_size = 0;
    rules.pad.damage_per_size = 0;
    rules
}

#[test]
fn slag_breaks_a_truck_and_a_crew_repairs_it() {
    let mut rules = rules_with_one_blast();
    rules.crews.repair_per_second = 7;
    rules.crews.repair_metal_per_second = 1;
    let mut rules = with_trucks(rules);
    rules.trucks.as_mut().unwrap().damage_per_size = 100;
    let mut sim = rich(rules);
    give(&mut sim, build());
    give(&mut sim, take(1, 1));
    give(
        &mut sim,
        Order::MoveShield {
            shield: 1,
            x: 0,
            y: 0,
        },
    );
    // The driver is safe at the pad, and the truck is not.
    give(&mut sim, Order::ShelterCrew { crew: 1 });
    let events = kinds(run(&mut sim, SALVAGE_AT - 1400));
    let broken = |event: &EventKind| {
        matches!(
            event,
            EventKind::Trucks(TruckEvent::TruckDamaged {
                damage: 60,
                health: 0,
                cover: Cover::None,
                ..
            })
        )
    };
    assert_eq!(events.iter().filter(|event| broken(event)).count(), 1);
    let left = EventKind::Trucks(TruckEvent::TruckLeft {
        truck: 1,
        crew: 1,
        x: PAD,
        y: PAD,
    });
    assert!(events.contains(&left));
    assert_eq!(truck(&sim).driver, None);
    let answer = give(&mut sim, take(1, 1));
    assert_eq!(answer, refused(RefusedReason::TruckBroken));

    let metal = sim.snapshot().metal;
    give(&mut sim, mend(1, 1));
    let events = kinds(run(&mut sim, 100));
    assert!(is_finished(&events, 1, FinishedReason::Repaired));
    // 60 at 7 a second.
    assert_eq!((truck(&sim).health, sim.snapshot().metal), (60, metal - 9));
}

#[test]
fn a_shield_keeps_a_truck_whole() {
    let mut rules = rules_with_small_slag(1);
    rules.shields.damage_per_size = 1000;
    rules.shields.radius = 600;
    let mut sim = with_truck(rules);
    let events = kinds(run(&mut sim, SALVAGE_AT - 1400));
    let saved = |event: &EventKind| {
        matches!(
            event,
            EventKind::Trucks(TruckEvent::TruckSaved { shield: 1, .. })
        )
    };
    assert!(events.iter().any(saved), "{events:?}");
    assert_eq!(truck(&sim).health, 60);
}

#[test]
fn a_driver_that_goes_down_leaves_the_truck() {
    let mut rules = rules_with_one_blast();
    rules.crews.damage_per_size = 1000;
    let mut sim = with_truck(rules);
    give(&mut sim, take(1, 1));
    give(&mut sim, move_crew(1, FAR, PAD));
    run(&mut sim, SALVAGE_AT - 1400);
    let truck = truck(&sim);
    assert_eq!(sim.snapshot().crews[0].health, 0);
    assert_eq!((truck.x, truck.health, truck.driver), (FAR, 30, None));
}
