//! Trucks that fill up by themselves, and crews that fetch a truck in the middle of their work.
//! In here, because these tests lay out the piles themselves.

use serde_json::Value;
use slagfall_planet::Region;

use super::CarryEvent;
use crate::falls::Zone;
use crate::levels::{LevelOrder, LevelPrice, LevelRules, Specialist, SpecialistRules};
use crate::point::Point;
use crate::salvage::Pile;
use crate::shields::Toll;
use crate::{
    Command, CrewView, EventKind, FinishedReason, Land, Order, Phase, Rules, Sim, TaskKind,
    TruckEvent, TruckOrder,
};

const PAD: i32 = 8320;
const WARNING_AT: u32 = 3000;
const FALL_AT: u32 = 3300;

/// No slag hurts anyone, and crews gather 10 a second.
fn rules() -> Rules {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../game/data");
    let rules = Rules::from_files(|name| {
        let text = std::fs::read_to_string(format!("{folder}/{name}.json")).unwrap();
        let mut file: Value = serde_json::from_str(&text).unwrap();
        if let Some(on) = file.get_mut("on") {
            *on = ["roads", "trucks", "carry"].contains(&name).into();
        }
        if name == "crews" {
            file["walk_around"] = true.into();
        }
        file.to_string()
    });
    let mut rules = rules.unwrap();
    rules.salvage.old_piles = 0;
    rules.salvage.uncovered = None;
    rules.salvage.old_pile_metal = 300;
    rules.phases.calm_seconds = vec![300];
    rules.phases.shortest_calm_seconds = 1;
    rules.phases.warning_seconds = 30;
    rules.crews.gather_per_second = 10;
    rules.crews.damage_per_size = 0;
    rules.crews.shelter_after_work = false;
    rules.pad.damage_per_size = 0;
    let trucks = rules.trucks.as_mut().unwrap();
    trucks.metal_cost = 0;
    trucks.metal_cost_rise = 1;
    trucks.rare_metal_cost = 0;
    trucks.damage_per_size = 0;
    let carry = rules.carry.as_mut().unwrap();
    carry.from_fall = 1;
    (carry.load, carry.truck_load) = (30, 90);
    carry.trucks_fill_up = true;
    rules
}

/// Only these piles lie on the map, each `x` tiles east of the pad and `y` south of it. Their
/// ids count from 1.
fn with_piles(rules: Rules, piles: &[(i32, i32, u32, u32)]) -> Sim {
    let mut sim = Sim::new(1, rules, Region::flat()).unwrap();
    for &(x, y, metal, rare_metal) in piles {
        sim.salvage.add_pile(Pile {
            id: 0,
            at: Point {
                x: PAD + x * 256,
                y: PAD + y * 256,
            },
            // Like a dropped load, so it does not cool.
            size: 0,
            metal,
            rare_metal,
            landed_on_step: 0,
            is_scrap: false,
            is_uncovered: false,
        });
    }
    sim
}

/// The same, and crew 1 drives a truck.
fn driving(rules: Rules, piles: &[(i32, i32, u32, u32)]) -> Sim {
    let mut sim = with_piles(rules, piles);
    give(&mut sim, Order::ShelterCrew { crew: 1 });
    run(&mut sim, 100);
    give(&mut sim, Order::Trucks(TruckOrder::BuildTruck {}));
    give(&mut sim, take(1, 1));
    assert_eq!(crew(&sim).load.unwrap().most, 90);
    sim
}

fn give(sim: &mut Sim, order: Order) -> Vec<EventKind> {
    let step = sim.step();
    let events = sim.command(&Command { step, order });
    events.into_iter().map(|event| event.kind).collect()
}

fn run(sim: &mut Sim, steps: u32) -> Vec<EventKind> {
    let events = (0..steps).flat_map(|_| sim.advance());
    events.map(|event| event.kind).collect()
}

fn take(crew: u32, truck: u32) -> Order {
    Order::Trucks(TruckOrder::TakeTruck { crew, truck })
}

fn gather(pile: u32) -> Order {
    Order::Gather { crew: 1, pile }
}

fn crew(sim: &Sim) -> CrewView {
    sim.snapshot().crews.swap_remove(0)
}

fn held(sim: &Sim) -> u32 {
    let load = crew(sim).load.unwrap();
    load.metal + load.rare_metal
}

fn fills_up_at(sim: &Sim) -> Option<u32> {
    crew(sim).load.unwrap().fills_up_at
}

/// Where crew 1 went on to by itself, in order.
fn went_on_to(events: &[EventKind]) -> Vec<u32> {
    let to = |event: &EventKind| match event {
        EventKind::Carry(CarryEvent::LoadGoesOn { to_pile, .. }) => Some(*to_pile),
        _ => None,
    };
    events.iter().filter_map(to).collect()
}

fn delivered(events: &[EventKind]) -> Vec<(u32, Option<u32>)> {
    let load = |event: &EventKind| match event {
        EventKind::Carry(CarryEvent::LoadDelivered {
            metal,
            rare_metal,
            back_to_pile,
            ..
        }) => Some((metal + rare_metal, *back_to_pile)),
        _ => None,
    };
    events.iter().filter_map(load).collect()
}

fn finished(events: &[EventKind]) -> Vec<FinishedReason> {
    let why = |event: &EventKind| match event {
        EventKind::CrewFinished {
            crew: 1, reason, ..
        } => Some(*reason),
        _ => None,
    };
    events.iter().filter_map(why).collect()
}

fn reload(sim: &Sim) -> Sim {
    Sim::load(&sim.save("test", Land::Flat)).unwrap().0
}

/// Loading must give the same run, also in the middle of all this.
fn survives_a_save(sim: &Sim) {
    let again = reload(sim);
    assert_eq!(again.checksum(), sim.checksum());
}

#[test]
fn a_truck_goes_on_to_the_closest_pile_until_it_is_full_and_then_stops() {
    let piles = [
        (20, 0, 40, 0),
        (20, 6, 20, 0),
        (20, 3, 20, 0),
        (24, 0, 60, 0),
    ];
    let mut sim = driving(rules(), &piles);
    give(&mut sim, gather(1));
    let mut events = Vec::new();
    while fills_up_at(&sim).is_none() {
        events.extend(run(&mut sim, 1));
    }
    assert_eq!((fills_up_at(&sim), held(&sim)), (Some(3), 40));
    assert_eq!(crew(&sim).task, TaskKind::Gather);
    survives_a_save(&sim);
    events.extend(run(&mut sim, 1500));
    assert_eq!(went_on_to(&events), [3, 2, 4]);
    assert_eq!(delivered(&events), [(90, None)]);
    assert_eq!(finished(&events), [FinishedReason::PileEmpty]);
    // It was not sent to the last one, so it does not go back for the rest.
    let now = sim.snapshot();
    let left: Vec<_> = now.piles.iter().map(|pile| (pile.id, pile.metal)).collect();
    assert_eq!((now.metal, left), (90, vec![(4, 50)]));
    assert_eq!(now.crews[0].task, TaskKind::Idle);
}

#[test]
fn it_empties_the_pile_it_was_sent_to_first() {
    let mut sim = driving(rules(), &[(20, 0, 100, 0), (20, 3, 30, 0)]);
    give(&mut sim, gather(1));
    let events = run(&mut sim, 2500);
    assert_eq!(delivered(&events), [(90, Some(1)), (40, None)]);
    assert_eq!(went_on_to(&events), [2]);
}

#[test]
fn only_trucks_fill_up_and_only_with_the_rule() {
    let piles = [(20, 0, 20, 0), (20, 3, 20, 0)];
    let mut on_foot = with_piles(rules(), &piles);
    let mut without = rules();
    without.carry.as_mut().unwrap().trucks_fill_up = false;
    let mut without = driving(without, &piles);
    for sim in [&mut on_foot, &mut without] {
        give(sim, gather(1));
        let events = run(sim, 2000);
        assert!(went_on_to(&events).is_empty());
        assert_eq!(delivered(&events), [(20, None)]);
    }
}

#[test]
fn it_never_goes_further_than_the_outpost_is() {
    for (away, goes) in [(9, true), (11, false)] {
        let mut sim = driving(rules(), &[(10, 0, 20, 0), (10 + away, 0, 20, 0)]);
        give(&mut sim, gather(1));
        let events = run(&mut sim, 1500);
        assert_eq!(!went_on_to(&events).is_empty(), goes, "{away}");
    }
}

#[test]
fn it_takes_rare_metal_only_if_it_was_sent_for_some() {
    for (rare, to) in [(0, 3), (5, 2)] {
        let piles = [(20, 0, 20, rare), (20, 2, 20, 5), (20, 5, 20, 0)];
        let mut sim = driving(rules(), &piles);
        give(&mut sim, gather(1));
        let events = run(&mut sim, 1500);
        assert_eq!(went_on_to(&events)[0], to);
        let left = sim.snapshot().piles.iter().any(|pile| pile.rare_metal > 0);
        assert_eq!(left, rare == 0);
    }
}

#[test]
fn it_leaves_a_pile_that_another_crew_works_on() {
    let mut sim = driving(rules(), &[(20, 0, 20, 0), (20, 2, 300, 0), (20, 5, 20, 0)]);
    give(&mut sim, Order::Gather { crew: 2, pile: 2 });
    give(&mut sim, gather(1));
    let events = run(&mut sim, 1000);
    assert_eq!(went_on_to(&events), [3]);
}

#[test]
fn an_order_ends_it() {
    let mut sim = driving(rules(), &[(20, 0, 20, 0), (20, 6, 200, 0)]);
    give(&mut sim, gather(1));
    while fills_up_at(&sim).is_none() {
        run(&mut sim, 1);
    }
    let mut ordered = reload(&sim);
    give(&mut sim, Order::ShelterCrew { crew: 1 });
    assert_eq!(delivered(&run(&mut sim, 600)), [(20, None)]);
    // The same pile as an order is an order like any other: the crew comes back for the rest.
    give(&mut ordered, gather(2));
    assert_eq!(fills_up_at(&ordered), None);
    let events = run(&mut ordered, 1500);
    assert_eq!(delivered(&events)[0], (90, Some(2)));
}

/// Whenever the crew goes on by itself, it is home before the fall without another order.
#[test]
fn it_is_never_late_for_a_fall() {
    let (mut went_on, mut came_home_early) = (0, 0);
    for start in (FALL_AT - 900..FALL_AT - 100).step_by(7) {
        let mut sim = driving(rules(), &[(20, 0, 10, 0), (26, 0, 300, 0)]);
        let left = start - sim.step();
        run(&mut sim, left);
        give(&mut sim, gather(1));
        let left = FALL_AT - sim.step();
        let events = run(&mut sim, left);
        if went_on_to(&events).is_empty() {
            continue;
        }
        went_on += 1;
        assert_eq!((held(&sim), sim.snapshot().phase), (0, Phase::Fall));
        came_home_early += u32::from(delivered(&events)[0].0 < 90);
    }
    assert!(
        went_on > 50 && came_home_early > 5,
        "{went_on} {came_home_early}"
    );
}

/// A builder does not gather in every second, and must watch the time in the others too.
#[test]
fn a_slow_crew_is_never_late_either() {
    let mut rules = rules();
    rules.crews.gather_per_second = 1;
    let half = SpecialistRules {
        gather_percent: 50,
        build_percent: 100,
    };
    rules.levels = Some(LevelRules {
        goods_discount: None,
        prices: vec![LevelPrice {
            metal: 0,
            rare_metal: 0,
        }],
        gatherer: half,
        builder: half,
        names: Vec::new(),
    });
    let mut parked = with_piles(rules, &[(20, 0, 2, 0), (26, 3, 300, 0)]);
    let specialist = Specialist::Builder;
    parked
        .order_level(&LevelOrder::BuyLevel {
            specialist,
            pay: crate::Pay::Metal,
        })
        .unwrap();
    give(&mut parked, Order::Trucks(TruckOrder::BuildTruck {}));
    give(&mut parked, take(4, 1));
    let left = FALL_AT - 900 - parked.step();
    run(&mut parked, left);
    assert_eq!(parked.gather_percent(4), 50);

    let mut went_on = 0;
    while parked.step() < FALL_AT - 150 {
        let mut sim = reload(&parked);
        give(&mut sim, Order::Gather { crew: 4, pile: 1 });
        let left = FALL_AT - sim.step();
        if !went_on_to(&run(&mut sim, left)).is_empty() {
            went_on += 1;
            let load = sim.snapshot().crews.swap_remove(3).load.unwrap();
            assert_eq!(load.metal, 0, "ordered at step {}", parked.step());
        }
        run(&mut parked, 1);
    }
    assert!(went_on > 400, "{went_on}");
}

/// The player can end calm while a truck is on its way.
#[test]
fn it_turns_back_if_calm_ends_early() {
    // The far pile is too far to get home from in a warning this short.
    let mut rules = rules();
    rules.phases.warning_seconds = 10;
    let mut turned_back = 0;
    for wait in (0..60).step_by(5) {
        let mut sim = driving(rules.clone(), &[(20, 0, 10, 0), (20, 19, 300, 0)]);
        give(&mut sim, gather(1));
        while fills_up_at(&sim).is_none() {
            run(&mut sim, 1);
        }
        run(&mut sim, wait);
        let home = sim
            .steps_to_walk(0, sim.crews[0].at, sim.pad.at, sim.clock.step)
            .unwrap();
        if home > 90 {
            // Nothing could bring it home in time from here.
            continue;
        }
        sim.clock.phase_ends = sim.clock.step + 1;
        let was_on_its_way =
            crew(&sim).x != crew(&sim).target_x || crew(&sim).y != crew(&sim).target_y;
        let events = run(&mut sim, 101);
        assert_eq!(
            (held(&sim), sim.snapshot().phase),
            (0, Phase::Fall),
            "{wait}"
        );
        turned_back += u32::from(was_on_its_way && delivered(&events) == [(10, None)]);
    }
    assert!(turned_back > 0);
}

/// The player never chose the pile where the truck fills up.
#[test]
fn a_crew_that_fetches_another_truck_does_not_go_back_to_a_pile_it_chose() {
    for wait in [0, 200] {
        let mut sim = driving(rules(), &[(25, 25, 10, 0), (28, 28, 300, 0)]);
        give(&mut sim, Order::Trucks(TruckOrder::BuildTruck {}));
        give(&mut sim, gather(1));
        while fills_up_at(&sim).is_none() {
            run(&mut sim, 1);
        }
        run(&mut sim, wait / 10);
        give(&mut sim, take(1, 2));
        let events = run(&mut sim, 800);
        assert_eq!(delivered(&events).len(), 1);
        assert!(went_on_to(&events).is_empty());
        assert_eq!(finished(&events), [FinishedReason::PileEmpty]);
        assert_eq!(crew(&sim).task, TaskKind::Idle);
    }
}

#[test]
fn a_crew_that_gets_out_on_the_way_goes_home() {
    let mut sim = driving(rules(), &[(20, 0, 20, 0), (20, 6, 200, 0)]);
    give(&mut sim, gather(1));
    while fills_up_at(&sim).is_none() {
        run(&mut sim, 1);
    }
    give(&mut sim, Order::Trucks(TruckOrder::LeaveTruck { crew: 1 }));
    assert_eq!(crew(&sim).task, TaskKind::Deliver);
    assert_eq!(delivered(&run(&mut sim, 600)), [(20, None)]);
}

#[test]
fn a_truck_that_breaks_while_it_fills_up_stops_its_crew() {
    let mut rules = rules();
    rules.trucks.as_mut().unwrap().damage_per_size = 1000;
    rules.shields.start.clear();
    let mut sim = driving(rules, &[(20, 0, 20, 0), (20, 6, 200, 0)]);
    let left = WARNING_AT - 400 - sim.step();
    run(&mut sim, left);
    give(&mut sim, gather(1));
    while fills_up_at(&sim).is_none() {
        run(&mut sim, 1);
    }
    // By itself it never stays out there for so long.
    let at = sim.crews[0].at;
    let zone = Zone {
        id: 1,
        centre: at,
        likely_size: 1,
        lands_at: at,
        lands_on_step: sim.step(),
        size: 1,
    };
    sim.damage_trucks(&zone, &mut Toll::of(1));
    let events: Vec<_> = sim.events.drain(..).map(|event| event.kind).collect();
    assert_eq!(finished(&events), [FinishedReason::TruckBroken]);
    assert_eq!(held(&sim), 0);
}

/// Taking a truck is a step in the work that a crew has already.
#[test]
fn a_crew_goes_back_to_its_pile_with_the_truck() {
    for loaded in [false, true] {
        let mut sim = with_piles(rules(), &[(20, 0, 200, 0)]);
        give(&mut sim, Order::Trucks(TruckOrder::BuildTruck {}));
        give(&mut sim, gather(1));
        while loaded != (crew(&sim).task == TaskKind::Deliver) || sim.step() < 30 {
            run(&mut sim, 1);
        }
        give(&mut sim, take(1, 1));
        // The same order again changes nothing.
        let state = sim.checksum();
        give(&mut sim, take(1, 1));
        assert_eq!(sim.checksum(), state);
        survives_a_save(&sim);
        let events = run(&mut sim, 600);
        let taken = |event: &EventKind| {
            let back = EventKind::Trucks(TruckEvent::TruckTaken {
                truck: 1,
                crew: 1,
                x: PAD,
                y: PAD,
                back_to_pile: Some(1),
            });
            *event == back
        };
        assert!(events.iter().any(taken), "{events:?}");
        let now = crew(&sim);
        let to = (now.target_x, now.target_y);
        assert!(now.task == TaskKind::Gather && to == (PAD + 20 * 256, PAD) || held(&sim) == 90);
    }
}

#[test]
fn a_crew_whose_pile_is_gone_stops_at_the_truck_and_says_so() {
    let mut sim = with_piles(rules(), &[(20, 0, 200, 0)]);
    give(&mut sim, Order::Trucks(TruckOrder::BuildTruck {}));
    give(&mut sim, gather(1));
    run(&mut sim, 30);
    give(&mut sim, take(1, 1));
    sim.salvage.piles.clear();
    let events = run(&mut sim, 300);
    assert_eq!(finished(&events), [FinishedReason::PileEmpty]);
    assert_eq!(crew(&sim).task, TaskKind::Idle);
}

/// The truck stands out there, and the crew has its last load on it or in its hands.
#[test]
fn a_crew_that_was_bringing_its_last_load_home_goes_on_with_that() {
    let mut sim = driving(rules(), &[(10, 0, 20, 0)]);
    let parked = PAD + 14 * 256;
    give(
        &mut sim,
        Order::MoveCrew {
            crew: 1,
            x: parked,
            y: PAD,
        },
    );
    run(&mut sim, 300);
    give(&mut sim, Order::Trucks(TruckOrder::LeaveTruck { crew: 1 }));
    give(&mut sim, gather(1));
    while crew(&sim).task != TaskKind::Deliver {
        run(&mut sim, 1);
    }
    give(&mut sim, take(1, 1));
    let events = run(&mut sim, 600);
    assert_eq!(delivered(&events), [(20, None)]);
}

#[test]
fn without_time_to_go_back_it_takes_shelter() {
    let mut sim = with_piles(rules(), &[(20, 0, 200, 0)]);
    give(&mut sim, Order::Trucks(TruckOrder::BuildTruck {}));
    let left = FALL_AT - 200 - sim.step();
    run(&mut sim, left);
    give(&mut sim, gather(1));
    run(&mut sim, 20);
    give(&mut sim, take(1, 1));
    run(&mut sim, 170);
    assert_eq!(crew(&sim).task, TaskKind::Shelter);
}

#[test]
fn a_crew_without_work_still_waits_at_its_truck() {
    let sim = driving(rules(), &[(20, 0, 200, 0)]);
    assert_eq!(crew(&sim).task, TaskKind::Idle);
}

#[test]
fn a_save_that_sent_a_truck_to_a_pile_that_never_was_is_refused() {
    let mut sim = driving(rules(), &[(20, 0, 20, 0), (20, 6, 200, 0)]);
    give(&mut sim, gather(1));
    sim.loads.as_mut().unwrap()[0]
        .sent_to
        .as_mut()
        .unwrap()
        .pile = 99;
    assert!(sim.check_saved_loads().is_err());
}
