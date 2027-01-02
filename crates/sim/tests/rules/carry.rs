use super::trucks::{build, leave, take, with_trucks};
use super::*;
use crate::fall_loop::content;
use crate::roads::{PAD, lay};
use slagfall_sim::{CarryEvent, CarryRules, Land, Snapshot};

fn carrying() -> Rules {
    with_carrying(rules())
}

pub fn with_carrying(mut rules: Rules) -> Rules {
    rules.carry = Some(CarryRules {
        from_fall: 1,
        load: 30,
        loaded_speed_percent: 50,
        truck_load: 90,
        trucks_fill_up: false,
    });
    rules
}

pub fn carried(events: &[Event]) -> Vec<(u32, &CarryEvent)> {
    events
        .iter()
        .filter_map(|event| match &event.kind {
            EventKind::Carry(carry) => Some((event.step, carry)),
            _ => None,
        })
        .collect()
}

/// All the metal there is, wherever it is.
fn all_metal(now: &Snapshot) -> u32 {
    let loads = now
        .crews
        .iter()
        .map(|crew| crew.load.as_ref().unwrap().metal);
    now.metal + loads.sum::<u32>() + now.piles.iter().map(|pile| pile.metal).sum::<u32>()
}

fn far_pile(sim: &Sim) -> u32 {
    let now = sim.snapshot();
    let far = |x: i32, y: i32| (x - now.pad.x).abs() + (y - now.pad.y).abs();
    let pile = now.piles.iter().max_by_key(|pile| far(pile.x, pile.y));
    pile.unwrap().id
}

#[test]
fn one_order_brings_a_whole_pile_home_and_only_delivered_metal_counts() {
    let mut rules = carrying();
    rules.phases.calm_seconds = vec![600];
    let mut sim = sim_with(1, rules);
    let pile = far_pile(&sim);
    let total = all_metal(&sim.snapshot());
    give(&mut sim, Order::Gather { crew: 1, pile });
    let mut events = Vec::new();
    for _ in 0..5000 {
        let before = sim.snapshot().metal;
        let new = sim.advance();
        let delivered: u32 = carried(&new)
            .iter()
            .map(|(_, event)| match event {
                CarryEvent::LoadDelivered { metal, .. } => *metal,
                _ => 0,
            })
            .sum();
        assert_eq!(sim.snapshot().metal, before + delivered);
        assert_eq!(all_metal(&sim.snapshot()), total);
        events.extend(new);
    }
    let loads: Vec<(u32, Option<u32>)> = carried(&events)
        .iter()
        .filter_map(|(_, event)| match event {
            CarryEvent::LoadDelivered {
                metal,
                back_to_pile,
                ..
            } => Some((*metal, *back_to_pile)),
            _ => None,
        })
        .collect();
    assert_eq!(loads, [(30, Some(pile)), (10, None)]);
    assert_eq!(sim.snapshot().crews[0].task, TaskKind::Idle);
}

#[test]
fn a_full_crew_walks_home_at_half_speed() {
    let mut rules = carrying();
    rules.phases.calm_seconds = vec![600];
    let mut sim = sim_with(1, rules);
    let pile = far_pile(&sim);
    // From the middle of the pad, so that both ways are equally long.
    give(&mut sim, Order::ShelterCrew { crew: 1 });
    run(&mut sim, 100);
    let left = sim.step();
    give(&mut sim, Order::Gather { crew: 1, pile });
    let events = run(&mut sim, 2000);
    let arrived = events
        .iter()
        .find(|event| matches!(event.kind, EventKind::CrewArrived { .. }));
    let out = arrived.unwrap().step - left;
    let carried = carried(&events);
    let home = carried[1].0 - carried[0].0;
    assert!(home.abs_diff(2 * out) <= 1, "{out} out, {home} home");
}

#[test]
fn an_order_to_a_full_crew_does_not_lose_the_load_or_start_again() {
    let mut rules = carrying();
    rules.phases.calm_seconds = vec![600];
    let mut sim = sim_with(1, rules);
    let pile = far_pile(&sim);
    give(&mut sim, Order::Gather { crew: 1, pile });
    while sim.snapshot().crews[0].task != TaskKind::Deliver {
        sim.advance();
    }
    run(&mut sim, 20);
    let state = sim.checksum();
    give(&mut sim, Order::Gather { crew: 1, pile });
    assert_eq!(sim.checksum(), state, "the order it already has");
    // Another pile: home first, and then there.
    let other = sim.snapshot().piles[0].id;
    assert_ne!(other, pile);
    give(
        &mut sim,
        Order::Gather {
            crew: 1,
            pile: other,
        },
    );
    assert_eq!(sim.snapshot().crews[0].task, TaskKind::Deliver);
    let events = run(&mut sim, 1000);
    let to = carried(&events)
        .into_iter()
        .find_map(|(_, event)| match event {
            CarryEvent::LoadDelivered { back_to_pile, .. } => Some(*back_to_pile),
            _ => None,
        });
    assert_eq!(to, Some(Some(other)));
}

#[test]
fn sheltering_delivers_and_leaving_at_the_last_moment_is_in_time() {
    for late in [0, 1] {
        let mut sim = sim_with(1, carrying());
        let pile = far_pile(&sim);
        run(&mut sim, WARNING_AT - 250);
        give(&mut sim, Order::Gather { crew: 1, pile });
        let leave_by = loop {
            let now = sim.snapshot();
            let load = now.crews[0].load.as_ref().unwrap();
            assert_eq!(load.leave_by_step.is_some(), now.phase == Phase::Warning);
            if let Some(leave_by) = load.leave_by_step
                && now.step >= leave_by + late
            {
                break leave_by;
            }
            sim.advance();
        };
        assert_eq!(sim.step(), leave_by + late);
        assert!(sim.snapshot().crews[0].load.as_ref().unwrap().metal > 0);
        give(&mut sim, Order::ShelterCrew { crew: 1 });
        while sim.step() < FALL_AT {
            sim.advance();
        }
        assert_eq!(sim.snapshot().metal > 0, late == 0, "late by {late}");
    }
}

#[test]
fn a_crew_does_not_go_back_out_by_itself_when_there_is_no_time() {
    let mut sim = sim_with(1, carrying());
    let pile = far_pile(&sim);
    run(&mut sim, WARNING_AT - 550);
    give(&mut sim, Order::Gather { crew: 1, pile });
    let left = FALL_AT + 100 - sim.step();
    let events = run(&mut sim, left);
    let (step, last) = *carried(&events).last().unwrap();
    assert!(step > WARNING_AT, "{step}");
    let to = matches!(
        last,
        CarryEvent::LoadDelivered {
            back_to_pile: None,
            ..
        }
    );
    assert!(to, "{last:?}");
    assert_eq!(sim.snapshot().crews[0].task, TaskKind::Shelter);
}

/// Rare metal that was cut in time stays, even in a pile that a crew dropped.
#[test]
fn a_crew_that_goes_down_drops_a_pile_that_does_not_cool() {
    let mut rules = carrying();
    rules.shields.start.clear();
    rules.pad.health = 10_000;
    rules.falls.blast_radius_per_size = MAP_SIZE;
    rules.phases.salvage_seconds = 25;
    rules.crews.gather_per_second = 10;
    let mut sim = sim_with(1, rules);
    give(&mut sim, Order::ShelterCrew { crew: 2 });
    while sim.snapshot().phase != Phase::Salvage {
        sim.advance();
    }
    let hot = sim.snapshot().piles;
    let hot = hot.iter().max_by_key(|pile| pile.rare_metal).unwrap().id;
    let (mut held, mut dropped) = (0, None);
    while dropped.is_none() {
        let now = sim.snapshot();
        assert!(now.outcome.is_none(), "no crew went down with rare metal");
        let load = now.crews[1].load.as_ref().unwrap();
        if load.rare_metal == 0 && now.crews[1].health > 0 {
            give(&mut sim, Order::Gather { crew: 2, pile: hot });
        } else if now.crews[1].health > 0 {
            // Stands about in the open, until the next fall.
            held = load.rare_metal;
            let (x, y) = (now.pad.x + 700, now.pad.y);
            give(&mut sim, move_crew(2, x, y));
        }
        for event in sim.advance() {
            if let EventKind::Carry(CarryEvent::LoadDropped {
                pile, rare_metal, ..
            }) = event.kind
            {
                dropped = Some((pile, rare_metal));
            }
        }
    }
    let (pile, rare_metal) = dropped.unwrap();
    assert!(rare_metal > 0 && rare_metal == held);
    run(&mut sim, 700);
    let now = sim.snapshot();
    let left = now.piles.iter().find(|other| other.id == pile).unwrap();
    assert_eq!(left.rare_metal, rare_metal);
    assert_eq!(now.crews[1].load.as_ref().unwrap().rare_metal, 0);
}

#[test]
fn a_load_still_on_the_way_when_the_run_ends_is_named() {
    let mut rules = carrying();
    rules.falls.count = 1;
    let mut sim = sim_with(1, rules);
    run(&mut sim, SALVAGE_AT + 1);
    let pile = far_pile(&sim);
    give(&mut sim, Order::Gather { crew: 1, pile });
    assert!(
        sim.snapshot().crews[0]
            .load
            .as_ref()
            .unwrap()
            .leave_by_step
            .is_some()
    );
    let events = run(&mut sim, CYCLE);
    let ends = &events[events.len() - 2..];
    let EventKind::Carry(CarryEvent::LoadTooLate { crew: 1, metal, .. }) = ends[0].kind else {
        panic!("{ends:?}");
    };
    assert!(matches!(ends[1].kind, EventKind::RunEnded { .. }));
    let now = sim.snapshot();
    assert_eq!(now.metal, 0);
    assert_eq!(now.crews[0].load.as_ref().unwrap().metal, metal);
}

/// The way still ahead is worked out from how fast the crew was, and that depends on its load.
#[test]
fn a_crew_keeps_the_way_it_was_on_when_the_run_ends() {
    let mut on_the_way = 0;
    for seed in 0..20 {
        let mut rules = carrying();
        rules.crews.walk_around = true;
        rules.crews.gather_per_second = 30;
        rules.crews.damage_per_size = 0;
        rules.pad.health = 1;
        rules.shields.start.clear();
        let mut sim = Sim::new(seed, rules, Land::Generated.region(seed)).unwrap();
        let mut before = sim.snapshot();
        while before.outcome.is_none() {
            for (crew, pile) in before.crews.iter().zip(&before.piles) {
                if crew.task == TaskKind::Idle {
                    let (crew, pile) = (crew.id, pile.id);
                    sim.command(&Command {
                        step: sim.step(),
                        order: Order::Gather { crew, pile },
                    });
                }
            }
            before = sim.snapshot();
            sim.advance();
            let now = sim.snapshot();
            if now.outcome.is_some() {
                for (was, is) in before.crews.iter().zip(&now.crews) {
                    let ahead = &is.route;
                    assert!(was.route.ends_with(ahead), "seed {seed}: {was:?} {is:?}");
                    let walks = (is.x, is.y) != (is.target_x, is.target_y);
                    assert_eq!(walks, !ahead.is_empty(), "seed {seed}: {is:?}");
                    let loaded = is.load.as_ref().unwrap().metal > 0;
                    on_the_way += u32::from(walks && loaded);
                }
            }
            before = now;
        }
    }
    assert!(on_the_way > 5, "{on_the_way}");
}

/// The truck stands on the pad. Another crew takes it just before this one gets there.
#[test]
fn a_crew_stopped_on_the_pad_unloads_too() {
    let mut rules = with_trucks(carrying());
    rules.trucks.as_mut().unwrap().metal_cost = 0;
    let mut sim = sim_with(1, rules);
    give(&mut sim, build());
    give(&mut sim, Order::ShelterCrew { crew: 2 });
    let pile = far_pile(&sim);
    gather_until(&mut sim, pile, 5);
    let (metal, _) = load(&sim);
    give(&mut sim, take(1, 1));
    loop {
        let now = sim.snapshot();
        let (x, y) = (now.crews[0].x - now.pad.x, now.crews[0].y - now.pad.y);
        if x * x + y * y < now.pad.radius * now.pad.radius {
            assert_ne!((x, y), (0, 0));
            break;
        }
        sim.advance();
    }
    assert_eq!((load(&sim).0, sim.snapshot().metal), (metal, 0));
    let events = give(&mut sim, take(2, 1));
    let turned_away = |event: &EventKind| {
        matches!(
            event,
            EventKind::CrewFinished {
                crew: 1,
                reason: FinishedReason::TruckTaken,
                ..
            }
        )
    };
    assert!(events.iter().any(turned_away), "{events:?}");
    assert_eq!((load(&sim).0, sim.snapshot().metal), (0, metal));
}

#[test]
fn carrying_ships_switched_off() {
    assert!(content("carry").contains("\"on\": false"));
    assert_eq!(shipped_rules().carry, None);
    assert_eq!(sim(1).snapshot().crews[0].load, None);
    let on = Rules::from_files(|name| match name {
        "carry" => content(name).replace("\"on\": false", "\"on\": true"),
        _ => content(name),
    });
    // The tests here use a larger truck, so that full ones are easy to tell apart.
    let mut expected = carrying().carry.unwrap();
    expected.truck_load = 45;
    assert_eq!(on.unwrap().carry, Some(expected));
}

/// Crew 1 drives a truck that cost nothing, from the pad.
fn driving(change: impl Fn(&mut Rules)) -> Sim {
    let mut rules = with_trucks(carrying());
    rules.phases.calm_seconds = vec![600];
    rules.trucks.as_mut().unwrap().metal_cost = 0;
    rules.salvage.old_pile_metal = 200;
    change(&mut rules);
    let mut sim = sim_with(1, rules);
    give(&mut sim, build());
    give(&mut sim, take(1, 1));
    run(&mut sim, 50);
    sim
}

fn load(sim: &Sim) -> (u32, u32) {
    let crew = &sim.snapshot().crews[0];
    let load = crew.load.as_ref().unwrap();
    (load.metal + load.rare_metal, load.most)
}

/// Gathers until the crew holds this much.
fn gather_until(sim: &mut Sim, pile: u32, held: u32) {
    give(sim, Order::Gather { crew: 1, pile });
    for _ in 0..2000 {
        if load(sim).0 >= held {
            return;
        }
        sim.advance();
    }
    panic!("the crew never held {held}");
}

#[test]
fn a_driver_carries_three_times_as_much_and_is_not_slowed() {
    let mut sim = driving(|_| {});
    assert_eq!(load(&sim), (0, 90));
    let pile = far_pile(&sim);
    let left = sim.step();
    give(&mut sim, Order::Gather { crew: 1, pile });
    let events = run(&mut sim, 1200);
    let arrived = events
        .iter()
        .find(|event| matches!(event.kind, EventKind::CrewArrived { .. }));
    let out = arrived.unwrap().step - left;
    let carried = carried(&events);
    assert!(matches!(
        carried[1].1,
        CarryEvent::LoadDelivered { metal: 90, .. }
    ));
    let home = carried[1].0 - carried[0].0;
    assert!(home.abs_diff(out) <= 1, "{out} out, {home} home");
}

/// Both walks by road are quicker, and the last moment to leave comes later for it.
#[test]
fn the_last_moment_to_leave_counts_on_the_road() {
    let last_moment = |road: bool| {
        let mut rules = with_trucks(carrying());
        rules.roads.as_mut().unwrap().metal_per_tile = 1;
        let mut sim = sim_with(1, rules);
        for (crew, pile) in [(1, 1), (2, 2), (3, 3)] {
            give(&mut sim, Order::Gather { crew, pile });
        }
        run(&mut sim, 1000);
        if road {
            let answer = give(&mut sim, lay(PAD, PAD, 13_000, PAD));
            assert!(matches!(answer[0], EventKind::Roads(_)), "{answer:?}");
        }
        let left = WARNING_AT - 300 - sim.step();
        run(&mut sim, left);
        give(&mut sim, move_crew(1, 13_000, PAD));
        run(&mut sim, 301);
        let leave_by = sim.snapshot().crews[0].load.as_ref().unwrap().leave_by_step;
        while Some(sim.step()) != leave_by {
            sim.advance();
        }
        give(&mut sim, Order::ShelterCrew { crew: 1 });
        let left = FALL_AT - sim.step();
        run(&mut sim, left - 2);
        assert_ne!(
            (sim.snapshot().crews[0].x, sim.snapshot().crews[0].y),
            (PAD, PAD)
        );
        run(&mut sim, 2);
        let there = &sim.snapshot().crews[0];
        assert_eq!((there.x, there.y), (PAD, PAD));
        leave_by.unwrap()
    };
    assert!(last_moment(true) > last_moment(false) + 40);
}

#[test]
fn a_driver_that_gets_out_keeps_what_it_can_carry_on_foot() {
    let mut sim = driving(|_| {});
    let pile = far_pile(&sim);
    gather_until(&mut sim, pile, 60);
    let total = all_metal(&sim.snapshot());
    let held = load(&sim).0;
    let answer = give(&mut sim, leave(1));
    let dropped = answer.iter().find_map(|event| match event {
        EventKind::Carry(CarryEvent::LoadDropped { metal, .. }) => Some(*metal),
        _ => None,
    });
    assert_eq!(dropped, Some(held - 30));
    assert_eq!(load(&sim), (30, 30));
    assert_eq!(all_metal(&sim.snapshot()), total);
    // It has no room for more, so it goes home, without gathering nothing first.
    let events = kinds(run(&mut sim, 10));
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, EventKind::MetalGathered { .. }))
    );
    assert_eq!(sim.snapshot().crews[0].task, TaskKind::Deliver);
}

#[test]
fn a_truck_that_breaks_on_the_way_home_leaves_its_load_there() {
    let mut sim = driving(|rules| {
        rules.phases.calm_seconds = vec![150];
        rules.crews.damage_per_size = 0;
        rules.trucks.as_mut().unwrap().damage_per_size = 1000;
        rules.falls.blast_radius_per_size = MAP_SIZE;
        rules.shields.start.clear();
        rules.pad.health = 10_000;
    });
    let pile = far_pile(&sim);
    gather_until(&mut sim, pile, 50);
    let (x, y) = (sim.snapshot().crews[0].x, sim.snapshot().crews[0].y);
    give(&mut sim, move_crew(1, x, y));
    let left = FALL_AT - 5 - sim.step();
    run(&mut sim, left);
    // Still on the way when slag lands.
    give(&mut sim, Order::ShelterCrew { crew: 1 });
    let mut events = Vec::new();
    while load(&sim).0 > 0 {
        events = kinds(sim.advance());
        assert_eq!(sim.snapshot().outcome, None);
    }
    let dropped = events.iter().position(|event| {
        matches!(
            event,
            EventKind::Carry(CarryEvent::LoadDropped { crew: 1, .. })
        )
    });
    let left = events.iter().position(|event| {
        matches!(
            event,
            EventKind::Trucks(TruckEvent::TruckLeft { crew: 1, .. })
        )
    });
    assert!(dropped.is_some() && dropped < left, "{events:?}");
    let now = sim.snapshot();
    assert_eq!(now.metal, 0);
    let truck = &now.trucks.unwrap().placed[0];
    let lies = now.piles.last().unwrap();
    assert_eq!((lies.x, lies.y), (truck.x, truck.y));
    // The crew itself goes on, on foot.
    assert_eq!(now.crews[0].task, TaskKind::Shelter);
}

#[test]
fn carrying_can_start_later_in_a_run() {
    let mut rules = carrying();
    rules.carry.as_mut().unwrap().from_fall = 2;
    let mut sim = sim_with(1, rules);
    let pile = far_pile(&sim);
    give(&mut sim, Order::Gather { crew: 1, pile });
    let events = run(&mut sim, CYCLE - 1);
    assert_eq!(carried(&events), []);
    let now = sim.snapshot();
    assert!(now.metal > 0 && now.crews[0].load.is_none());
    let events = sim.advance();
    assert_eq!(carried(&events), [(CYCLE, &CarryEvent::CarryingStarted)]);
    let now = sim.snapshot();
    assert_eq!(now.crews[0].load.as_ref().map(|load| load.metal), Some(0));
    assert!(now.metal > 0, "what counted before stays");
}
