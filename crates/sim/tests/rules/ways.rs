//! Crews that go round obstacles, which is off in the shipped rules.

use super::upgrades::{fit, free_upgrades};
use super::*;
use slagfall_sim::Land;

/// Land with a cliff between the pad and `BEHIND_CLIFF`, and a ledge nobody can climb.
pub(super) const SEED: u64 = 2;
pub(super) const BEHIND_CLIFF: (i32, i32) = (7296, 7808);
pub(super) const LEDGE: (i32, i32) = (10112, 9600);

fn sim_on_land(seed: u64, mut rules: Rules, walk_around: bool) -> Sim {
    rules.crews.walk_around = walk_around;
    Sim::new(
        seed,
        rules,
        Region::generate(seed, RegionPos { x: 0, y: 0 }),
    )
    .unwrap()
}

fn to(crew: u32, (x, y): (i32, i32)) -> Order {
    move_crew(crew, x, y)
}

fn steps_to_arrive(sim: &mut Sim) -> usize {
    let arrived = |event: &EventKind| matches!(event, EventKind::CrewArrived { .. });
    1 + (0..WARNING_AT)
        .position(|_| kinds(sim.advance()).iter().any(arrived))
        .expect("the crew arrives before the warning")
}

#[test]
fn a_crew_takes_longer_round_a_cliff_than_over_it() {
    let mut over = sim_on_land(SEED, rules(), false);
    let mut round = sim_on_land(SEED, rules(), true);
    give(&mut over, to(1, BEHIND_CLIFF));
    give(&mut round, to(1, BEHIND_CLIFF));

    let start = round.snapshot().crews.swap_remove(0);
    assert!(start.route.len() > 2, "{:?}", start.route);
    run(&mut round, 1);
    assert_eq!(round.snapshot().crews[0].route, start.route);

    assert!(steps_to_arrive(&mut round) > 2 * steps_to_arrive(&mut over));
    let there = round.snapshot().crews.swap_remove(0);
    assert_eq!((there.x, there.y), BEHIND_CLIFF);
    assert_eq!(there.route, []);
}

#[test]
fn the_route_holds_only_the_lines_still_ahead() {
    let mut sim = sim_on_land(SEED, rules(), true);
    give(&mut sim, to(1, BEHIND_CLIFF));
    let start = sim.snapshot().crews.swap_remove(0).route;
    let mut lines = start.len();
    let mut seen = vec![lines];
    while lines > 0 {
        run(&mut sim, 1);
        let crew = sim.snapshot().crews.swap_remove(0);
        assert!(crew.route.len() <= lines);
        lines = crew.route.len();
        assert_eq!(crew.route, start[start.len() - lines..]);
        seen.push(lines);
    }
    seen.dedup();
    let each: Vec<usize> = (0..=start.len()).rev().collect();
    assert_eq!(seen, each, "every corner takes one line off");
    let there = sim.snapshot().crews.swap_remove(0);
    assert_eq!((there.x, there.y), BEHIND_CLIFF);
}

#[test]
fn a_crew_that_could_not_walk_to_the_pad_starts_on_it() {
    let pad = sim_on_land(SEED, rules(), true).snapshot().pad;
    let mut rules = rules();
    rules.crews.start[0].x = LEDGE.0 - pad.x;
    rules.crews.start[0].y = LEDGE.1 - pad.y;
    let first = |walk_around| {
        let sim = sim_on_land(SEED, rules.clone(), walk_around);
        let crew = sim.snapshot().crews.swap_remove(0);
        (crew.x, crew.y)
    };
    assert_eq!(first(false), LEDGE);
    assert_eq!(first(true), (pad.x, pad.y));
}

#[test]
fn a_crew_refuses_to_go_where_there_is_no_way() {
    let mut sim = sim_on_land(SEED, rules(), true);
    give(&mut sim, to(1, BEHIND_CLIFF));
    run(&mut sim, 30);
    let before = sim.checksum();
    let reason = RefusedReason::NoWayThere;
    let answer = give(&mut sim, to(1, LEDGE));
    assert_eq!(answer, [EventKind::OrderRefused { reason }]);
    assert_eq!(sim.checksum(), before);

    let mut over = sim_on_land(SEED, rules(), false);
    let answer = give(&mut over, to(1, LEDGE));
    assert!(matches!(answer[..], [EventKind::CrewOrdered { .. }]));
}

#[test]
fn a_repair_crew_stops_when_its_shield_moves_out_of_reach() {
    let mut rules = rules_with_small_slag(4);
    rules.shields.health = 1000;
    let mut sim = sim_on_land(SEED, rules, true);
    give(&mut sim, to(1, BEHIND_CLIFF));
    run(&mut sim, SALVAGE_AT);
    give(&mut sim, Order::RepairShield { crew: 1, shield: 1 });
    run(&mut sim, 1);
    let (x, y) = LEDGE;
    let answer = give(&mut sim, Order::MoveShield { shield: 1, x, y });
    let crew = sim.snapshot().crews.swap_remove(0);
    assert_eq!(crew.task, TaskKind::Idle);
    let stopped = EventKind::CrewFinished {
        crew: 1,
        reason: FinishedReason::NoWayThere,
        x: crew.x,
        y: crew.y,
    };
    assert_eq!(answer.last(), Some(&stopped));
}

#[test]
fn a_crew_that_seeks_shelter_goes_round_the_cliff() {
    let mut rules = rules_with_small_slag(4);
    rules.crews.shelter_after_work = true;
    rules.shields.health = 1000;
    rules.crews.damage_per_size = 0;
    let mut sim = sim_on_land(SEED, rules, true);
    run(&mut sim, CYCLE);
    give(&mut sim, to(1, BEHIND_CLIFF));
    run(&mut sim, WARNING_AT - 1);
    give(&mut sim, Order::RepairShield { crew: 1, shield: 1 });
    run(&mut sim, 1);
    // It loses its work at once, because nobody can get to the ledge.
    let (x, y) = LEDGE;
    give(&mut sim, Order::MoveShield { shield: 1, x, y });
    let now = sim.snapshot();
    assert_eq!(now.crews[0].task, TaskKind::Shelter);
    assert!(now.crews[0].route.len() > 1, "{:?}", now.crews[0].route);
    run(&mut sim, FALL_AT - WARNING_AT);
    let crew = sim.snapshot().crews.swap_remove(0);
    assert_eq!((crew.x, crew.y), (now.pad.x, now.pad.y));
}

#[test]
fn crews_can_reach_the_pad_and_the_metal_that_is_there_from_the_start() {
    for seed in 0..40 {
        let mut sim = sim_on_land(seed, rules(), true);
        for crew in 1..=3 {
            let answer = give(&mut sim, Order::ShelterCrew { crew });
            assert!(matches!(answer[0], EventKind::CrewOrdered { .. }));
        }
        for pile in sim.snapshot().piles {
            let answer = give(
                &mut sim,
                Order::Gather {
                    crew: 1,
                    pile: pile.id,
                },
            );
            assert!(matches!(answer[0], EventKind::CrewOrdered { .. }));
        }
    }
}

/// A suit is fitted when the crew is already past the first corner. It must go on from there, also
/// in a run that is saved and loaded.
#[test]
fn a_crew_that_gets_faster_on_the_way_keeps_to_its_route() {
    let mut rules = free_upgrades(rules());
    rules.pad.radius = MAP_SIZE / 2;
    let mut sim = sim_on_land(SEED, rules, true);
    give(&mut sim, to(1, BEHIND_CLIFF));
    let corners = |sim: &Sim| sim.snapshot().crews.swap_remove(0).route;
    let start = corners(&sim).len();
    while corners(&sim).len() == start {
        sim.advance();
    }
    let place = |sim: &Sim| {
        let crew = sim.snapshot().crews.swap_remove(0);
        (crew.x, crew.y)
    };
    let before = (place(&sim), corners(&sim));
    assert_ne!(before.1, []);
    let events = fit(&mut sim, "padded_suit", 1);
    assert!(matches!(events[..], [EventKind::Upgrades(_)]), "{events:?}");
    assert_eq!((place(&sim), corners(&sim)), before);

    let (mut copy, _) = Sim::load(&sim.save("test", Land::Generated)).unwrap();
    while !corners(&sim).is_empty() {
        assert_eq!(copy.advance(), sim.advance());
        assert_eq!(copy.snapshot(), sim.snapshot());
    }
    assert_eq!(place(&sim), BEHIND_CLIFF);
}

/// The corners on the map must be those that this crew still has ahead, at its own speed.
#[test]
fn the_route_fits_where_a_crew_with_a_suit_is() {
    for suit in ["runner_frame", "plated_suit"] {
        let mut sim = sim_on_land(SEED, free_upgrades(rules()), true);
        fit(&mut sim, "padded_suit", 1);
        fit(&mut sim, suit, 1);
        let first = sim.snapshot().crews.swap_remove(0);
        give(&mut sim, to(1, BEHIND_CLIFF));
        let corner = |corner: &slagfall_sim::Corner| (corner.x, corner.y);
        let ahead = |sim: &Sim| -> Vec<_> {
            let crew = sim.snapshot().crews.swap_remove(0);
            crew.route.iter().map(corner).collect()
        };
        let mut way = vec![(first.x, first.y)];
        way.extend(ahead(&sim));
        assert!(way.len() > 3, "{way:?}");
        let far = |a: (i32, i32), b: (i32, i32)| f64::from(a.0 - b.0).hypot(f64::from(a.1 - b.1));
        loop {
            sim.advance();
            let left = ahead(&sim).len();
            if left == 0 {
                break;
            }
            let crew = sim.snapshot().crews.swap_remove(0);
            let (at, next) = ((crew.x, crew.y), way.len() - left);
            let (from, to) = (way[next - 1], way[next]);
            let detour = far(from, at) + far(at, to) - far(from, to);
            assert!(
                detour < 3.0,
                "{suit}: {at:?} is not between {from:?} and {to:?}"
            );
        }
        let there = sim.snapshot().crews.swap_remove(0);
        assert_eq!((there.x, there.y), BEHIND_CLIFF, "{suit}");
    }
}

/// The rule only matters where there is something to go round.
#[test]
fn on_flat_land_nothing_changes() {
    let mut around = rules();
    around.crews.walk_around = true;
    let mut sims = [sim(3), sim_with(3, around)];
    for (crew, pile) in [(1, 2), (2, 5), (3, 7)] {
        let [a, b] = sims
            .each_mut()
            .map(|sim| give(sim, Order::Gather { crew, pile }));
        assert_eq!(a, b);
    }
    let [a, b] = sims.each_mut().map(|sim| run(sim, CYCLE));
    assert_eq!(a, b);
}

#[test]
fn while_it_is_off_the_snapshot_has_no_routes() {
    let mut sim = sim_on_land(SEED, rules(), false);
    give(&mut sim, to(1, BEHIND_CLIFF));
    run(&mut sim, 1);
    let text = serde_json::to_string(&sim.snapshot()).unwrap();
    assert!(!text.contains("route"));
}

#[test]
fn a_crew_is_carried_home_round_a_cliff() {
    let mut rules = rules_with_small_slag(1);
    rules.crews.speed_per_second = 1000;
    rules.crews.damage_per_size = 100;
    rules.crews.start.truncate(2);
    rules.shields.start.clear();
    rules.fetching = Some(FetchingRules {
        fetched_treatment_cost: 20,
        carry_speed_percent: 50,
    });
    let mut sim = sim_on_land(SEED, rules, true);
    give(&mut sim, to(1, BEHIND_CLIFF));
    give(&mut sim, Order::ShelterCrew { crew: 2 });
    run(&mut sim, SALVAGE_AT);
    let order = FetchingOrder::FetchCrew { crew: 2, other: 1 };
    give(&mut sim, Order::Fetching(order));
    while sim.snapshot().crews[1].task == TaskKind::Fetch {
        run(&mut sim, 1);
    }

    let [_, way_home] = &sim.snapshot().crews[..] else {
        panic!("two crews")
    };
    assert_eq!(way_home.task, TaskKind::Carry);
    assert!(way_home.route.len() > 2, "{:?}", way_home.route);
    while sim.snapshot().crews[1].task == TaskKind::Carry {
        run(&mut sim, 1);
        let [carried, carrier] = &sim.snapshot().crews[..] else {
            panic!("two crews")
        };
        assert_eq!((carried.x, carried.y), (carrier.x, carrier.y));
    }
    assert_eq!(sim.snapshot().crews[0].home, Some(true));
}
