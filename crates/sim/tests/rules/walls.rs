use std::collections::{BTreeMap, BTreeSet};

use slagfall_sim::{BeaconOrder, BeaconRules, Changes, Land, PowerRules, WallsView, WaveEvent};

use super::trucks::{build, with_trucks};
use super::*;

pub(super) fn walled() -> Rules {
    let mut rules = Rules::from_files(|name| match name {
        "walls" => fall_loop::content(name).replace("\"on\": false", "\"on\": true"),
        _ => fall_loop::content(name),
    })
    .unwrap();
    let own = super::rules();
    (rules.phases, rules.falls, rules.shields) = (own.phases, own.falls, own.shields);
    rules
}

pub(super) fn raise(crew: u32, side: u32) -> Order {
    Order::Walls(WallOrder::RaiseWall { crew, side })
}

fn wall_events(events: Vec<Event>) -> Vec<WallEvent> {
    let kinds = kinds(events).into_iter();
    kinds
        .filter_map(|kind| match kind {
            EventKind::Walls(event) => Some(event),
            _ => None,
        })
        .collect()
}

fn walls(sim: &Sim) -> WallsView {
    sim.snapshot().walls.unwrap()
}

/// A run with plenty of metal, by gathering the pile nearest to each crew first.
pub(super) fn with_metal(rules: Rules) -> Sim {
    let mut sim = sim_with(1, rules);
    for (crew, pile) in [(1, 1), (2, 2), (3, 3)] {
        give(&mut sim, Order::Gather { crew, pile });
    }
    run(&mut sim, 900);
    assert!(sim.snapshot().metal > 60);
    sim
}

#[test]
fn a_wall_costs_metal_and_time_and_is_refused_in_the_warning() {
    let mut sim = with_metal(walled());
    let metal = sim.snapshot().metal;
    give(&mut sim, Order::ShelterCrew { crew: 2 });
    give(&mut sim, Order::ShelterCrew { crew: 3 });
    let ordered = give(&mut sim, raise(1, 2));
    assert!(matches!(
        ordered[0],
        EventKind::CrewOrdered {
            task: TaskKind::RaiseWall,
            ..
        }
    ));
    let raised = wall_events(run(&mut sim, 550));
    assert_eq!(raised.len(), 20);
    let told = walls(&sim);
    let each_second = told.metal_per_second * told.health_per_metal;
    assert_eq!(told.max_health / each_second, 20);
    let after = sim.snapshot();
    assert_eq!((walls(&sim).sides[2].health, after.metal), (60, metal - 20));
    assert_eq!(after.crews[0].task, TaskKind::Idle);
    for (order, reason) in [
        (raise(1, 2), RefusedReason::NothingToRepair),
        (raise(1, 8), RefusedReason::NoSuchSide),
        (raise(9, 1), RefusedReason::NoSuchCrew),
    ] {
        assert_eq!(give(&mut sim, order), [EventKind::OrderRefused { reason }]);
    }
    run(&mut sim, WARNING_AT - 1450);
    let reason = RefusedReason::TooLate;
    assert_eq!(
        give(&mut sim, raise(1, 1)),
        [EventKind::OrderRefused { reason }]
    );
}

/// Every piece lands on one of the walls' sides, near or far. No shield is there to help.
fn fall_with(walls: &[u32], change: fn(&mut Rules)) -> (Vec<Event>, Sim) {
    let mut rules = walled();
    rules.shields.start.clear();
    rules.pad.health = 10_000;
    rules.crews.health = 10_000;
    change(&mut rules);
    let mut sim = with_metal(rules);
    for &side in walls {
        // The second order goes on if the crew stopped short of a trap.
        for _ in 0..2 {
            give(&mut sim, raise(side % 3 + 1, side));
            run(&mut sim, 30);
        }
    }
    let left = FALL_AT - sim.step();
    run(&mut sim, left);
    (run(&mut sim, SALVAGE_AT - FALL_AT), sim)
}

#[test]
fn a_wall_stops_blasts_from_its_side_only_and_wears_down() {
    let quick = |rules: &mut Rules| {
        rules.falls.near_pad_percent = 100;
    };
    let all: Vec<u32> = (0..8).collect();
    let (events, sim) = fall_with(&all, |rules| {
        rules.falls.near_pad_percent = 100;
        rules.crews.speed_per_second = MAP_SIZE;
        let walls = rules.walls.as_mut().unwrap();
        walls.distance = 1;
        walls.health = 10_000;
        walls.health_per_metal = 10_000;
        walls.trapped_sizes = 0;
    });
    let (bare, _) = fall_with(&[], quick);
    let hits = |events: &[Event]| {
        let pad = |event: &&Event| matches!(event.kind, EventKind::PadDamaged { .. });
        events.iter().filter(pad).count()
    };
    assert!(hits(&bare) > 0);
    assert_eq!(hits(&events), 0);
    let lost: u32 = wall_events(events)
        .iter()
        .map(|event| match event {
            WallEvent::WallHeld { size, damage, .. } => {
                assert_eq!(*damage, size * 15);
                *damage
            }
            other => panic!("{other:?}"),
        })
        .sum();
    let left: u32 = walls(&sim).sides.iter().map(|wall| wall.health).sum();
    assert!(lost > 0);
    assert_eq!(left, 8 * 10_000 - lost);
}

#[test]
fn a_weak_wall_falls_and_lets_the_blast_through() {
    let all: Vec<u32> = (0..8).collect();
    let (events, _) = fall_with(&all, |rules| {
        let walls = rules.walls.as_mut().unwrap();
        walls.distance = 1;
        walls.health = 1;
        rules.crews.speed_per_second = MAP_SIZE;
        rules.falls.blast_radius_per_size = MAP_SIZE;
    });
    let through = |event: &Event| matches!(event.kind, EventKind::PadDamaged { .. });
    assert_eq!(events.iter().filter(|event| through(event)).count(), 4);
    let walls = wall_events(events);
    assert!(!walls.is_empty());
    let fell = |event: &WallEvent| matches!(event, WallEvent::WallFell { .. });
    assert!(walls.iter().all(fell));
}

#[test]
fn a_wall_takes_off_as_much_as_it_has_and_the_rest_goes_on() {
    let all: Vec<u32> = (0..8).collect();
    let (events, sim) = fall_with(&all, |rules| {
        let walls = rules.walls.as_mut().unwrap();
        walls.distance = 1;
        walls.health = 20;
        walls.crumbles = 0;
        rules.crews.speed_per_second = MAP_SIZE;
        rules.falls.blast_radius_per_size = MAP_SIZE;
    });
    let per_size = sim.snapshot().damage_per_size.pad;
    let mut partly = 0;
    for event in wall_events(events.clone()) {
        let WallEvent::WallFell {
            zone,
            size,
            damage,
            passed_percent,
            ..
        } = event
        else {
            continue;
        };
        let (blast, left) = (15 * size, 15 * size - damage);
        assert_eq!(passed_percent, (100 * left).div_ceil(blast));
        let hit = events.iter().find_map(|event| match event.kind {
            EventKind::PadDamaged {
                zone: one, damage, ..
            } if one == zone => Some(damage),
            _ => None,
        });
        let expected = (left > 0).then(|| (size * per_size * left).div_ceil(blast));
        assert_eq!(hit, expected);
        partly += u32::from(left > 0);
    }
    assert!(partly > 0);
}

/// The ring is so wide that everything lands inside it.
#[test]
fn walls_that_face_each_other_trap_a_blast() {
    let mut checked = 0;
    let mut trap = |walls: &[u32]| {
        let (events, _) = fall_with(walls, |rules| {
            let walls = rules.walls.as_mut().unwrap();
            walls.distance = MAP_SIZE / 4;
            walls.health_per_metal = 60;
            walls.trapped_sizes = 1;
            rules.falls.near_pad_percent = 100;
            rules.crews.speed_per_second = MAP_SIZE;
        });
        // Whatever it hits is told its real size.
        let mut landed = BTreeMap::new();
        for event in &events {
            match event.kind {
                EventKind::SlagLanded { zone, size, .. } => _ = landed.insert(zone, size),
                EventKind::PadDamaged { zone, size, .. }
                | EventKind::PadSaved { zone, size, .. }
                | EventKind::CrewHurt { zone, size, .. }
                | EventKind::CrewSaved { zone, size, .. }
                | EventKind::ShieldTookBlast { zone, size, .. } => {
                    assert_eq!(landed[&zone], size);
                    checked += 1;
                }
                _ => {}
            }
        }
        wall_events(events)
            .into_iter()
            .filter_map(|event| match event {
                WallEvent::BlastTrapped {
                    size,
                    hits_as_size,
                    sides,
                    ..
                } => Some((hits_as_size - size, sides)),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(trap(&[0, 1, 2, 3]), []);
    assert_eq!(trap(&[0, 3, 4]), vec![(1, vec![0, 4]); 4]);
    assert_eq!(trap(&[0, 1, 4, 5]), vec![(2, vec![0, 1, 4, 5]); 4]);
    assert!(checked > 0);
}

#[test]
fn what_is_left_of_an_old_wall_traps_nothing() {
    let trapping = |health_per_metal: u32, orders: usize| {
        let mut rules = walled();
        rules.crews.speed_per_second = MAP_SIZE;
        let numbers = rules.walls.as_mut().unwrap();
        numbers.health_per_metal = health_per_metal;
        numbers.metal_per_second = 1;
        let mut sim = with_metal(rules);
        for (crew, side) in [(1, 0), (2, 4)].into_iter().take(orders) {
            // One second of work by each.
            while walls(&sim).sides[side as usize].health == 0 {
                give(&mut sim, raise(crew, side));
                sim.advance();
            }
            give(&mut sim, Order::ShelterCrew { crew });
        }
        // The second wall stopped short, and has another second of work.
        if orders == 3 {
            while walls(&sim).sides[4].health <= 20 {
                give(&mut sim, raise(2, 4));
                sim.advance();
            }
        }
        let sides = walls(&sim).sides;
        (
            sides[0].traps_with,
            sides[4].traps_with,
            sides[1].traps_with,
        )
    };
    // A full wall has 20 left once it has crumbled.
    assert_eq!(trapping(20, 2), (None, None, None));
    assert_eq!(trapping(21, 3), (Some(4), Some(0), None));
}

#[test]
fn a_side_says_what_it_would_trap_with_before_it_is_raised() {
    let mut rules = walled();
    rules.crews.speed_per_second = MAP_SIZE;
    rules.walls.as_mut().unwrap().health_per_metal = 60;
    let mut sim = with_metal(rules);
    give(&mut sim, raise(1, 0));
    run(&mut sim, 60);
    let sides = walls(&sim).sides;
    let would: Vec<_> = sides.iter().map(|wall| wall.would_trap_with).collect();
    let mut expected = [None; 8];
    expected[4] = Some(0);
    assert_eq!(would, expected);
    assert!(sides.iter().all(|wall| wall.traps_with.is_none()));
}

#[test]
fn cold_slag_makes_a_wall_quicker_and_spares_the_store() {
    let mut rules = walled();
    rules.falls.near_pad_percent = 100;
    rules.pad.health = 10_000;
    let mut sim = with_metal(rules);
    let to_calm = CYCLE - sim.step();
    run(&mut sim, to_calm + 200);
    let now = sim.snapshot();
    let sides = walls(&sim).sides;
    let wall = sides.iter().find(|wall| wall.slag.is_some()).unwrap();
    let pile = now.piles.iter().find(|pile| Some(pile.id) == wall.slag);
    let slag = pile.unwrap().metal;
    for crew in [2, 3] {
        give(&mut sim, Order::ShelterCrew { crew });
    }
    give(&mut sim, raise(1, wall.side));
    let mut raised = Vec::new();
    while raised.is_empty() {
        raised = wall_events(sim.advance());
    }
    let WallEvent::WallRaised { pile, health, .. } = raised[0] else {
        panic!("{raised:?}");
    };
    // Twice what a metal from the store gives.
    assert_eq!((pile, health), (wall.slag, 6));
    let after = sim.snapshot();
    let left = after.piles.iter().find(|one| Some(one.id) == pile);
    assert_eq!(left.map_or(0, |one| one.metal), slag - 1);
    assert_eq!(after.metal, now.metal);
}

#[test]
fn walls_crumble_as_calm_begins() {
    let mut rules = walled();
    rules.falls.near_pad_percent = 0;
    rules.falls.blast_radius_per_size = 0;
    let mut sim = with_metal(rules);
    give(&mut sim, raise(1, 3));
    let to_calm = CYCLE - sim.step();
    let events = wall_events(run(&mut sim, to_calm));
    let crumbled = events.iter().any(|event| {
        matches!(
            event,
            WallEvent::WallCrumbled {
                side: 3,
                damage: 40,
                health: 20,
                ..
            }
        )
    });
    assert!(crumbled, "{events:?}");
}

#[test]
fn a_run_with_walls_can_be_saved() {
    let mut rules = walled();
    rules.walls.as_mut().unwrap().tells_side = true;
    let mut sim = with_metal(rules);
    give(&mut sim, raise(1, 3));
    run(&mut sim, 100);
    let text = sim.save("test", Land::Flat);
    let (mut again, _) = Sim::load(&text).unwrap();
    assert_eq!(again.checksum(), sim.checksum());
    assert_eq!(run(&mut again, CYCLE), run(&mut sim, CYCLE));
}

#[test]
fn the_side_told_in_calm_does_not_change_the_fall() {
    let mut told = walled();
    told.walls.as_mut().unwrap().tells_side = true;
    let mut plain = walled();
    plain.walls.as_mut().unwrap().tells_side = false;
    let (mut told, mut plain) = (sim_with(43, told), sim_with(43, plain));
    assert!(walls(&told).leans_to.is_some() && walls(&plain).leans_to.is_none());
    run(&mut told, FALL_AT);
    run(&mut plain, FALL_AT);
    assert_eq!(told.snapshot().zones, plain.snapshot().zones);
}

/// The same piece costs the shield the same, whether the first thing it saves stands behind the
/// wall or beyond it.
#[test]
fn a_shield_pays_the_same_wherever_the_crew_stands() {
    let mut pieces = 0;
    for seed in 0..10 {
        // On the pad, or outside the ring and still under the shield.
        let [near, far] = [0, 900].map(|x| {
            let mut rules = rules_with_small_slag(1);
            rules.falls.blast_radius_per_size = MAP_SIZE;
            rules.shields.blast_damage_per_size = Some(60);
            rules.shields.start.truncate(1);
            rules.shields.radius = 1024;
            (rules.shields.start[0].x, rules.shields.start[0].y) = (0, 0);
            rules.crews.start.truncate(1);
            rules.crews.speed_per_second = MAP_SIZE;
            rules.walls = walled().walls;
            rules.walls.as_mut().unwrap().damage_per_size = 30;
            let mut sim = sim_with(seed, rules);
            give(&mut sim, Order::SetShelterAlone { on: false });
            // Enough for a wall on every side.
            give(&mut sim, Order::Gather { crew: 1, pile: 1 });
            run(&mut sim, 900);
            for side in 0..8 {
                give(&mut sim, raise(1, side));
                run(&mut sim, 20);
            }
            let pad = sim.snapshot().pad;
            give(&mut sim, move_crew(1, pad.x + x, pad.y));
            let left = SALVAGE_AT - sim.step();
            let events = kinds(run(&mut sim, left));
            let fell =
                |event: &EventKind| matches!(event, EventKind::Walls(WallEvent::WallFell { .. }));
            let paid = events.iter().find_map(|event| match event {
                EventKind::ShieldTookBlast { damage, .. } => Some(*damage),
                _ => None,
            });
            paid.filter(|_| events.iter().any(fell))
        });
        // The rest came down on the shield itself.
        assert_eq!(near, far, "{seed}");
        pieces += u32::from(near == Some(60));
    }
    assert!(pieces > 0);
}

/// The player hears that more would trap, and a second order goes on.
#[test]
fn a_crew_stops_short_of_a_trap_until_it_is_told_again() {
    let mut rules = walled();
    rules.crews.speed_per_second = MAP_SIZE;
    let mut sim = with_metal(rules);
    let finished = |sim: &mut Sim| {
        (0..400).find_map(|_| {
            sim.advance()
                .into_iter()
                .find_map(|event| match event.kind {
                    EventKind::CrewFinished { reason, .. } => Some(reason),
                    _ => None,
                })
        })
    };
    give(&mut sim, raise(1, 0));
    assert_eq!(finished(&mut sim), Some(FinishedReason::Raised));
    give(&mut sim, raise(1, 4));
    assert_eq!(finished(&mut sim), Some(FinishedReason::WouldTrap));
    let now = walls(&sim);
    assert_eq!(now.sides[4].health, now.most_without_trap);
    assert_eq!(now.sides[4].traps_with, None);

    // The order is told apart in a save too.
    give(&mut sim, raise(2, 4));
    let mut sim = Sim::load(&sim.save("test", Land::Flat)).unwrap().0;
    assert_eq!(finished(&mut sim), Some(FinishedReason::Raised));
    let now = walls(&sim);
    assert_eq!(now.sides[4].health, now.max_health);
    assert_eq!(now.sides[4].traps_with, Some(0));

    // It traps already, so there is nothing to stop short of.
    sim.advance();
    assert_eq!(walls(&sim).sides[0].traps_with, Some(4));
}

#[test]
fn of_two_crews_on_facing_walls_only_one_goes_on() {
    let mut rules = walled();
    rules.crews.speed_per_second = MAP_SIZE;
    let mut sim = with_metal(rules);
    give(&mut sim, raise(1, 1));
    give(&mut sim, raise(2, 5));
    run(&mut sim, 300);
    let now = walls(&sim);
    let pair = [now.sides[1].health, now.sides[5].health];
    assert_eq!(pair, [now.max_health, now.most_without_trap]);
}

#[test]
fn the_side_is_forgotten_once_its_fall_is_over() {
    let mut sim = sim_with(43, walled());
    let told = walls(&sim).leans_to;
    assert!(told.is_some());
    run(&mut sim, SALVAGE_AT - 1);
    assert_eq!(walls(&sim).leans_to, told);
    sim.advance();
    assert_eq!(walls(&sim).leans_to, None);
}

#[test]
fn a_wall_shelters_the_buildings_behind_it() {
    let hurt = |raised: &[u32]| {
        let mut rules = walled();
        rules.shields.start.clear();
        rules.pad.health = 10_000;
        rules.crews.health = 10_000;
        rules.crews.speed_per_second = MAP_SIZE;
        rules.falls.near_pad_percent = 0;
        rules.falls.blast_radius_per_size = MAP_SIZE;
        rules.buildings = Some(BuildingRules {
            refund_percent: 50,
            steepest: 255,
            kinds: vec![BuildingKind {
                name: "shed".into(),
                width: 1,
                depth: 1,
                price: Price {
                    metal: 1,
                    rare_metal: 0,
                },
                build_seconds: 1,
                health: 10_000,
                damage_per_size: 25,
            }],
        });
        let numbers = rules.walls.as_mut().unwrap();
        (numbers.health, numbers.health_per_metal) = (10_000, 10_000);
        (numbers.trapped_sizes, numbers.distance) = (0, 1280);
        let mut sim = with_metal(rules);
        let pad = sim.snapshot().pad;
        let shed = BuildingOrder::PlaceBuilding {
            kind: "shed".into(),
            x: pad.x + 1000,
            y: pad.y,
        };
        let placed = give(&mut sim, Order::Buildings(shed));
        assert!(matches!(placed[0], EventKind::Buildings(_)), "{placed:?}");
        for &side in raised {
            give(&mut sim, raise(side % 3 + 1, side));
            run(&mut sim, 60);
        }
        let left = SALVAGE_AT - sim.step();
        let events = run(&mut sim, left);
        let harm = |event: &Event| match &event.kind {
            EventKind::Buildings(BuildingEvent::BuildingDamaged { damage, .. }) => *damage,
            _ => 0,
        };
        events.iter().map(harm).sum::<u32>()
    };
    let all: Vec<u32> = (0..8).collect();
    let (walled, bare) = (hurt(&all), hurt(&[]));
    assert!(walled < bare, "{walled} of {bare}");
}

/// What one fall takes off a truck at the pad, with these walls around it.
fn harm_to_a_truck(raised: &[u32], change: fn(&mut Rules)) -> u32 {
    let mut rules = with_trucks(walled());
    rules.shields.start.clear();
    rules.pad.health = 10_000;
    rules.crews.health = 10_000;
    rules.crews.speed_per_second = MAP_SIZE;
    rules.falls.blast_radius_per_size = MAP_SIZE;
    let trucks = rules.trucks.as_mut().unwrap();
    (trucks.health, trucks.damage_per_size) = (10_000, 10);
    change(&mut rules);
    let mut sim = with_metal(rules);
    give(&mut sim, build());
    for &side in raised {
        // The second order goes on if the crew stopped short of a trap.
        for _ in 0..2 {
            give(&mut sim, raise(side % 3 + 1, side));
            run(&mut sim, 30);
        }
    }
    let left = SALVAGE_AT - sim.step();
    run(&mut sim, left);
    let truck = &sim.snapshot().trucks.unwrap().placed[0];
    truck.max_health - truck.health
}

#[test]
fn a_wall_shelters_a_truck_behind_it() {
    let strong = |rules: &mut Rules| {
        rules.falls.near_pad_percent = 0;
        let walls = rules.walls.as_mut().unwrap();
        (walls.health, walls.health_per_metal) = (10_000, 10_000);
        (walls.trapped_sizes, walls.distance) = (0, 1280);
    };
    // Each blast is more than this one can hold.
    let weak = |rules: &mut Rules| {
        rules.falls.near_pad_percent = 0;
        let walls = rules.walls.as_mut().unwrap();
        (walls.health, walls.health_per_metal) = (walls.damage_per_size / 2, 10_000);
        (walls.trapped_sizes, walls.distance) = (0, 1280);
        walls.crumbles = 0;
    };
    let all: Vec<u32> = (0..8).collect();
    let bare = harm_to_a_truck(&[], strong);
    let (behind_strong, behind_weak) = (harm_to_a_truck(&all, strong), harm_to_a_truck(&all, weak));
    assert!(
        behind_strong < behind_weak && behind_weak < bare,
        "{behind_strong}, {behind_weak} and {bare}"
    );
}

#[test]
fn a_trapped_blast_hits_a_truck_harder() {
    // The ring is so wide that all four pieces land inside it.
    let change = |rules: &mut Rules| {
        rules.falls.near_pad_percent = 100;
        let walls = rules.walls.as_mut().unwrap();
        (walls.distance, walls.health_per_metal) = (MAP_SIZE / 4, 60);
        walls.trapped_sizes = 1;
    };
    let bare = harm_to_a_truck(&[], change);
    assert_eq!(harm_to_a_truck(&[0], change), bare);
    assert_eq!(harm_to_a_truck(&[0, 4], change), bare + 4 * 10);
}

#[test]
fn walls_are_off_in_the_shipped_game() {
    let mut sim = sim(1);
    assert_eq!(sim.snapshot().walls, None);
    let reason = RefusedReason::SwitchedOff;
    assert_eq!(
        give(&mut sim, raise(1, 0)),
        [EventKind::OrderRefused { reason }]
    );
}

/// The beacon's warning knows what walls stop and what they trap.
#[test]
fn a_beacon_warns_as_the_walls_stand() {
    let mut seen = BTreeSet::new();
    // With the small blasts, only a trap makes slag beside the pad reach it.
    let blasts = [700, 1000, 1300, 1700, 2100, 2500].map(|away| (away, 512));
    for seed in 0..12 {
        for raised in [&[][..], &[0], &[0, 4]] {
            for (away, blast) in blasts.into_iter().chain([(700, 19)]) {
                let mut rules = walled();
                rules.falls.blast_radius_per_size = blast;
                rules.shields.start.clear();
                rules.pad.health = 10_000;
                rules.crews.health = 10_000;
                rules.crews.speed_per_second = MAP_SIZE;
                // Only the called slag comes near the pad, and as large as forecast.
                rules.falls.surprise_percent = 0;
                rules.falls.first_zones = 1;
                rules.falls.first_slag = 1 + seed as u32 % 3;
                rules.beacon = Some(BeaconRules {
                    metal_cost: 1,
                    reach: MAP_SIZE,
                    hold: 5,
                });
                let mut sim = sim_with(seed, rules);
                for (crew, pile) in [(1, 1), (2, 2), (3, 3)] {
                    give(&mut sim, Order::Gather { crew, pile });
                }
                run(&mut sim, 500);
                for &side in raised {
                    for _ in 0..2 {
                        give(&mut sim, raise(1, side));
                        run(&mut sim, 230);
                    }
                }
                let left = WARNING_AT - sim.step();
                run(&mut sim, left);
                let pad = sim.snapshot().pad;
                let (x, y) = (pad.x + away, pad.y);
                let call = sim.beacon_spot(x, y).unwrap().call;
                assert_eq!(call.size, call.largest_size);
                give(&mut sim, Order::Beacon(BeaconOrder::PlaceBeacon { x, y }));
                let events = kinds(run(&mut sim, SALVAGE_AT - WARNING_AT));
                let hurt = events
                    .iter()
                    .any(|event| matches!(event, EventKind::PadDamaged { .. }));
                assert_eq!(call.would_hurt_pad, hurt, "{seed} {raised:?} {away}");
                seen.insert((raised.len(), away, blast, hurt));
            }
        }
    }
    // A wall stops what would reach the pad.
    assert!(
        seen.contains(&(0, 1000, 512, true)) && seen.contains(&(1, 1000, 512, false)),
        "{seen:?}"
    );
    assert!(
        seen.contains(&(2, 700, 19, true)) && !seen.contains(&(0, 700, 19, true)),
        "{seen:?}"
    );
}

/// A full wall crumbles to exactly where a crew would stop, but no crew has stopped there.
#[test]
fn a_crumbled_wall_does_not_count_as_a_warning() {
    let mut rules = walled();
    rules.crews.speed_per_second = MAP_SIZE;
    rules.falls.near_pad_percent = 0;
    rules.falls.blast_radius_per_size = 0;
    let mut sim = with_metal(rules);
    let reasons = |events: Vec<Event>| {
        let kinds = kinds(events).into_iter();
        kinds
            .filter_map(|kind| match kind {
                EventKind::CrewFinished { reason, .. } => Some(reason),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    give(&mut sim, raise(1, 0));
    give(&mut sim, raise(2, 4));
    assert_eq!(
        reasons(run(&mut sim, 300)),
        [FinishedReason::WouldTrap, FinishedReason::Raised]
    );
    give(&mut sim, raise(2, 4));
    assert_eq!(reasons(run(&mut sim, 300)), [FinishedReason::Raised]);
    let to_calm = CYCLE - sim.step();
    run(&mut sim, to_calm + 1);
    let now = walls(&sim);
    let left = now.most_without_trap;
    assert_eq!((now.sides[0].health, now.sides[4].health), (left, left));

    give(&mut sim, raise(1, 4));
    assert_eq!(reasons(run(&mut sim, 300)), [FinishedReason::Raised]);
    // One order must not trap, also where a crew was told of it before the last fall.
    give(&mut sim, raise(2, 0));
    assert_eq!(reasons(run(&mut sim, 60)), [FinishedReason::WouldTrap]);
    assert_eq!(walls(&sim).sides[0].health, left);
    give(&mut sim, raise(2, 0));
    assert_eq!(reasons(run(&mut sim, 300)), [FinishedReason::Raised]);
    assert_eq!(walls(&sim).sides[0].traps_with, Some(4));
}

/// Crews, a building and the pad all stand behind weak walls, with or without a shield that
/// pays for blasts, and with enough power for it or not. The shield pays for the whole blast.
#[test]
fn everything_behind_a_wall_gets_only_what_is_left() {
    for (shielded, is_short) in [(false, false), (true, false), (true, true)] {
        let mut rules = walled();
        rules.pad.health = 10_000;
        rules.crews.health = 10_000;
        rules.crews.speed_per_second = MAP_SIZE;
        rules.falls.blast_radius_per_size = MAP_SIZE;
        rules.falls.near_pad_percent = 0;
        rules.shields.health = 10_000;
        rules.shields.blast_damage_per_size = Some(7);
        if !shielded {
            rules.shields.start.clear();
        }
        if is_short {
            let text = fall_loop::content("power").replace("\"on\": false,", "");
            let mut power: PowerRules = serde_json::from_str(&text).unwrap();
            (power.outpost_powers, power.short_damage_percent) = (0, 200);
            rules.power = Some(power);
        }
        let shield_harm = if is_short { 14 } else { 7 };
        rules.buildings = Some(BuildingRules {
            refund_percent: 50,
            steepest: 255,
            kinds: vec![BuildingKind {
                name: "shed".into(),
                width: 1,
                depth: 1,
                price: Price {
                    metal: 1,
                    rare_metal: 0,
                },
                build_seconds: 1,
                health: 10_000,
                damage_per_size: 23,
            }],
        });
        let (crew_harm, pad_harm) = (rules.crews.damage_per_size, rules.pad.damage_per_size);
        let numbers = rules.walls.as_mut().unwrap();
        (numbers.health, numbers.health_per_metal) = (20, 20);
        (numbers.trapped_sizes, numbers.distance) = (0, 1280);
        let mut sim = with_metal(rules);
        give(&mut sim, Order::SetShelterAlone { on: false });
        let pad = sim.snapshot().pad;
        let kind = "shed".into();
        let (x, y) = (pad.x + 1000, pad.y);
        let shed = BuildingOrder::PlaceBuilding { kind, x, y };
        give(&mut sim, Order::Buildings(shed));
        for side in 0..8 {
            give(&mut sim, raise(side % 3 + 1, side));
            run(&mut sim, 60);
        }
        let left = SALVAGE_AT - sim.step();
        let mut passed = BTreeMap::new();
        let mut seen = BTreeSet::new();
        for kind in kinds(run(&mut sim, left)) {
            let (what, zone, size, damage, each) = match kind {
                EventKind::Walls(WallEvent::WallFell {
                    zone, size, damage, ..
                }) => {
                    passed.insert(zone, 15 * size - damage);
                    continue;
                }
                EventKind::CrewHurt {
                    zone, size, damage, ..
                } => ("crew", zone, size, damage, crew_harm),
                EventKind::PadDamaged {
                    zone, size, damage, ..
                } => ("pad", zone, size, damage, pad_harm),
                EventKind::ShieldTookBlast {
                    zone, size, damage, ..
                } => ("shield", zone, size, damage, shield_harm),
                EventKind::Buildings(BuildingEvent::BuildingDamaged {
                    zone, size, damage, ..
                }) => ("building", zone, size, damage, 23),
                _ => continue,
            };
            let blast = 15 * size;
            let left = passed.get(&zone).copied().unwrap_or(blast);
            if what == "shield" {
                // The price of a piece never depends on what the shield saves from it.
                assert_eq!(damage, size * each);
            } else {
                assert_eq!(damage, (size * each * left).div_ceil(blast), "{what}");
            }
            if left < blast {
                seen.insert(what);
            }
        }
        let expected: &[_] = if shielded {
            &["shield"]
        } else {
            &["building", "crew", "pad"]
        };
        assert!(expected.iter().all(|what| seen.contains(what)), "{seen:?}");
    }
}

/// The fall between them may have changed the walls, so the crew stops and tells again.
#[test]
fn each_calm_and_each_salvage_needs_its_own_second_order() {
    let mut rules = walled();
    rules.crews.speed_per_second = MAP_SIZE;
    rules.falls.near_pad_percent = 0;
    rules.falls.blast_radius_per_size = 0;
    rules.walls.as_mut().unwrap().crumbles = 0;
    let mut sim = with_metal(rules);
    give(&mut sim, raise(1, 4));
    run(&mut sim, 230);
    for from in [sim.step(), SALVAGE_AT, CYCLE] {
        let left = from - sim.step();
        run(&mut sim, left);
        give(&mut sim, raise(2, 0));
        run(&mut sim, 100);
        let now = walls(&sim);
        assert_eq!(now.sides[0].health, now.most_without_trap, "from {from}");
    }
}

/// Slag hits a site only with the piece itself, which a trap makes no larger.
#[test]
fn a_trapped_blast_hits_a_machine_site_at_its_real_size() {
    let mut rules = walled();
    rules.pad.health = 10_000;
    rules.crews.speed_per_second = MAP_SIZE;
    rules.shields.start.clear();
    rules.falls.near_pad_percent = 100;
    let numbers = rules.walls.as_mut().unwrap();
    (numbers.distance, numbers.health_per_metal) = (MAP_SIZE / 4, 60);
    let small_site = SiteRules {
        health: 100,
        damage_per_size: 1,
        metal: 40,
        rare_metal: 0,
    };
    rules.machines = Some(MachineRules {
        hit_radius: MAP_SIZE,
        factory: small_site.clone(),
        small_site,
        ..super::machines::machine_rules()
    });
    let mut sim = with_metal(rules);
    for side in [0, 0, 4, 4] {
        give(&mut sim, raise(1, side));
        run(&mut sim, 30);
    }
    let left = SALVAGE_AT - sim.step();
    let mut trapped = BTreeMap::new();
    let mut hits = 0;
    for kind in kinds(run(&mut sim, left)) {
        match kind {
            EventKind::Walls(WallEvent::BlastTrapped { zone, size, .. }) => {
                trapped.insert(zone, size);
            }
            EventKind::Machines(MachineEvent::SiteDamaged {
                zone, size, damage, ..
            }) => {
                assert_eq!((size, damage), (trapped[&zone], trapped[&zone]));
                hits += 1;
            }
            _ => {}
        }
    }
    assert!(hits > 0);
}

/// Going on is allowed for one calm or salvage, also for a crew that is not done by then.
#[test]
fn a_crew_that_goes_on_stops_again_in_the_next_calm() {
    let mut rules = walled();
    rules.crews.speed_per_second = MAP_SIZE;
    rules.falls.near_pad_percent = 0;
    rules.falls.blast_radius_per_size = 0;
    let numbers = rules.walls.as_mut().unwrap();
    numbers.crumbles = 1;
    let mut sim = with_metal(rules);
    give(&mut sim, raise(1, 4));
    run(&mut sim, 230);
    let salvage = SALVAGE_AT - sim.step();
    run(&mut sim, salvage);
    give(&mut sim, raise(2, 0));
    run(&mut sim, 100);
    // Too late to finish before calm.
    let nearly_calm = CYCLE - 2 - sim.step();
    run(&mut sim, nearly_calm);
    give(&mut sim, raise(2, 0));
    run(&mut sim, 200);
    let now = walls(&sim);
    assert_eq!(now.sides[0].health, now.most_without_trap);
    assert_eq!(now.sides[0].traps_with, None);
}

/// Of two shields, one has a part that makes a hit cost less. The trapped size counts, both for
/// which of them takes the hit and for what it loses.
#[test]
fn a_trapped_hit_costs_a_shield_with_a_part_less() {
    let (mut hits, mut differ) = (0, 0);
    for seed in 0..12 {
        let mut rules = super::upgrades::free_upgrades(walled());
        rules.pad.health = 10_000;
        rules.crews.health = 10_000;
        rules.crews.speed_per_second = MAP_SIZE;
        rules.falls.near_pad_percent = 100;
        rules.shields.health = 10_000;
        rules.shields.radius = MAP_SIZE;
        rules.shields.damage_per_size = 100;
        let shield = rules.shields.start[0].clone();
        rules.shields.start = vec![shield.clone(), shield];
        let parts = &mut rules.upgrades.as_mut().unwrap().parts;
        let part = parts.iter_mut().find(|part| part.name == "tuned_dome");
        let Changes::Shield { damage_percent, .. } = &mut part.unwrap().changes else {
            panic!("it is a part for shields");
        };
        *damage_percent = 50;
        let numbers = rules.walls.as_mut().unwrap();
        (numbers.distance, numbers.health_per_metal) = (MAP_SIZE / 4, 60);
        let mut sim = sim_with(seed, rules);
        for (crew, pile) in [(1, 1), (2, 2), (3, 3)] {
            give(&mut sim, Order::Gather { crew, pile });
        }
        run(&mut sim, 500);
        for side in [0, 0, 4, 4] {
            give(&mut sim, raise(1, side));
            run(&mut sim, 30);
        }
        super::upgrades::fit(&mut sim, "tuned_dome", 2);
        let left = SALVAGE_AT - sim.step();
        let mut trapped = BTreeMap::new();
        let mut health = [10_000; 2];
        for kind in kinds(run(&mut sim, left)) {
            match kind {
                EventKind::Walls(WallEvent::BlastTrapped {
                    zone, hits_as_size, ..
                }) => _ = trapped.insert(zone, hits_as_size),
                EventKind::ShieldHeld {
                    shield,
                    zone,
                    size,
                    damage,
                    ..
                } => {
                    let after = |size: u32| [health[0] - 100 * size, health[1] - 50 * size];
                    let hit = trapped[&zone];
                    let best = |left: [u32; 2]| if left[1] > left[0] { 2 } else { 1 };
                    assert_eq!(shield, best(after(hit)));
                    assert_eq!(damage, hit * if shield == 2 { 50 } else { 100 });
                    hits += 1;
                    differ += u32::from(best(after(hit)) != best(after(size)));
                    health[shield as usize - 1] -= damage;
                }
                _ => {}
            }
        }
    }
    assert!(hits > 0 && differ > 0, "{hits} hits, {differ} differ");
}

/// Enemies are hurt by the blast, as crews are, and not by the piece alone.
#[test]
fn a_trapped_blast_hurts_enemies_at_its_larger_size() {
    let mut rules = walled();
    let content = fall_loop::content("waves").replacen("\"on\": false,", "", 1);
    rules.waves = Some(serde_json::from_str(&content).unwrap());
    let waves = rules.waves.as_mut().unwrap();
    (waves.first_fall, waves.through_a_fall_every) = (2, 1);
    waves.crew_hits_for_per_second = 0;
    waves.marcher.health = 1000;
    waves.marcher.damage_per_size = 1;
    rules.pad.health = 10_000;
    rules.crews.speed_per_second = MAP_SIZE;
    rules.shields.start.clear();
    rules.falls.near_pad_percent = 100;
    rules.falls.blast_radius_per_size = MAP_SIZE;
    rules.crews.damage_per_size = 0;
    let numbers = rules.walls.as_mut().unwrap();
    (numbers.distance, numbers.health_per_metal) = (MAP_SIZE / 4, 60);
    let mut sim = with_metal(rules);
    let left = CYCLE - sim.step();
    run(&mut sim, left);
    for side in [0, 0, 4, 4, 4] {
        give(&mut sim, raise(1, side));
        run(&mut sim, 30);
    }
    let left = CYCLE + SALVAGE_AT - sim.step();
    let mut trapped = BTreeMap::new();
    let mut hits = 0;
    for kind in kinds(run(&mut sim, left)) {
        match kind {
            EventKind::Walls(WallEvent::BlastTrapped {
                zone,
                size,
                hits_as_size,
                ..
            }) => {
                assert!(hits_as_size > size);
                trapped.insert(zone, hits_as_size);
            }
            EventKind::Waves(WaveEvent::EnemyHurt {
                zone: Some(zone),
                damage,
                ..
            }) => {
                if let Some(size) = trapped.get(&zone) {
                    assert_eq!(damage, *size);
                    hits += 1;
                }
            }
            _ => {}
        }
    }
    assert!(hits > 0);
}
