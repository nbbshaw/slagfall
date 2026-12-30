use slagfall_planet::{Region, RegionPos};
use slagfall_sim::{
    Command, Cover, Event, EventKind, FinishedReason, MAP_SIZE, Order, Outcome, Phase,
    RefusedReason, Replay, Rules, Sim, TaskKind, platform_check,
};

const RULES: &str = include_str!("../../../game/data/fall_loop.json");
const CHECK: &str = include_str!("platform_check.json");

/// Steps in one whole cycle, and in the parts of it, with the shipped rules.
const CYCLE: u32 = 2850;
const WARNING_AT: u32 = 1500;
const FALL_AT: u32 = 1950;
const SALVAGE_AT: u32 = 2250;

fn rules() -> Rules {
    Rules::from_json(RULES).unwrap()
}

/// Every piece of slag reaches everything on the map, so tests need not aim.
fn rules_where_slag_hits_everything() -> Rules {
    let mut rules = rules();
    rules.falls.blast_radius_per_size = MAP_SIZE;
    rules
}

fn sim_with(seed: u64, rules: Rules) -> Sim {
    Sim::new(seed, rules, Region::flat()).unwrap()
}

fn sim(seed: u64) -> Sim {
    sim_with(seed, rules())
}

fn give(sim: &mut Sim, order: Order) -> Vec<EventKind> {
    let step = sim.step();
    kinds(sim.command(&Command { step, order }))
}

fn kinds(events: Vec<Event>) -> Vec<EventKind> {
    events.into_iter().map(|event| event.kind).collect()
}

fn run(sim: &mut Sim, steps: u32) -> Vec<Event> {
    (0..steps).flat_map(|_| sim.advance()).collect()
}

fn move_crew(crew: u32, x: i32, y: i32) -> Order {
    Order::MoveCrew { crew, x, y }
}

/// If this fails on one platform only, that platform disagrees with the others and must be
/// fixed. If it fails everywhere, the rules changed: when that was the intent, put the new
/// checksum in the file and say so in the pull request.
#[test]
fn recorded_run_reaches_the_recorded_checksum() {
    assert_eq!(platform_check(), Replay::from_json(CHECK).unwrap().checksum);
}

#[test]
fn checksum_notices_seed_orders_time_and_land() {
    let base = sim(1).checksum();
    assert_eq!(base, sim(1).checksum());
    assert_ne!(base, sim(2).checksum());

    let mut ordered = sim(1);
    give(&mut ordered, move_crew(1, 5, 5));
    assert_ne!(base, ordered.checksum());

    let mut later = sim(1);
    later.advance();
    assert_ne!(base, later.checksum());

    let land = Region::generate(1, RegionPos { x: 0, y: 0 });
    let elsewhere = Sim::new(1, rules(), land).unwrap();
    assert_ne!(base, elsewhere.checksum());
}

#[test]
fn phases_follow_the_content_file_and_the_run_ends_after_the_last_fall() {
    let mut rules = rules();
    rules.falls.count = 2;
    rules.pad.damage_per_size = 0;
    let mut sim = sim_with(3, rules);
    let mut events = run(&mut sim, 2 * CYCLE);
    let ended = events.pop().unwrap();
    assert_eq!(ended.step, 2 * CYCLE);
    assert!(matches!(
        ended.kind,
        EventKind::RunEnded {
            outcome: Outcome::Survived,
            fall: 2,
            ..
        }
    ));
    let phases: Vec<_> = events
        .iter()
        .filter_map(|event| match event.kind {
            EventKind::PhaseStarted { phase, fall, .. } => Some((event.step, phase, fall)),
            _ => None,
        })
        .collect();
    assert_eq!(
        phases,
        [
            (WARNING_AT, Phase::Warning, 1),
            (FALL_AT, Phase::Fall, 1),
            (SALVAGE_AT, Phase::Salvage, 1),
            (CYCLE, Phase::Calm, 2),
            (CYCLE + WARNING_AT, Phase::Warning, 2),
            (CYCLE + FALL_AT, Phase::Fall, 2),
            (CYCLE + SALVAGE_AT, Phase::Salvage, 2),
        ]
    );

    let mut end = sim.snapshot();
    assert!(run(&mut sim, 5000).is_empty());
    end.step += 5000;
    assert_eq!(sim.snapshot(), end);
    assert_eq!(
        give(&mut sim, move_crew(1, 5, 5)),
        [EventKind::OrderRefused {
            reason: RefusedReason::RunOver
        }]
    );
}

/// The design lead's rule: 4 zones and 8 slag, then 1 zone and 2 slag more each time.
#[test]
fn every_fall_is_heavier_than_the_last_and_lands_where_it_was_forecast() {
    let mut surprises = [0; 3];
    for seed in 0..100 {
        let mut rules = rules();
        rules.pad.damage_per_size = 0;
        let mut sim = sim_with(seed, rules);
        let mut earlier = None;
        for fall in 1..=6 {
            let events = run(&mut sim, CYCLE);
            let start = (fall - 1) * CYCLE;
            let forecast: Vec<_> = events
                .iter()
                .filter_map(|event| match &event.kind {
                    EventKind::ZoneForecast(zone) => Some(zone),
                    _ => None,
                })
                .collect();
            let likely: u32 = forecast.iter().map(|zone| zone.likely_size).sum();
            assert_eq!((forecast.len() as u32, likely), (3 + fall, 6 + 2 * fall));

            let (mut pieces, mut slag) = (0, 0);
            for event in &events {
                let (EventKind::SlagLanded {
                    zone, x, y, size, ..
                }
                | EventKind::ShieldHeld {
                    zone, x, y, size, ..
                }) = event.kind
                else {
                    continue;
                };
                pieces += 1;
                slag += size;
                let zone = forecast.iter().find(|other| other.zone == zone).unwrap();
                let (dx, dy) = (i64::from(x - zone.x), i64::from(y - zone.y));
                assert!(dx * dx + dy * dy <= i64::from(zone.radius).pow(2));
                assert!((0..MAP_SIZE).contains(&x) && (0..MAP_SIZE).contains(&y));
                assert!((1..=3).contains(&size));
                surprises[(1 + size - zone.likely_size) as usize] += 1;
                assert!((start + FALL_AT + 1..start + SALVAGE_AT).contains(&event.step));
            }
            assert_eq!((pieces, slag), (3 + fall, likely));

            let first = Some((forecast[0].x, forecast[0].y));
            assert_ne!(first, earlier, "two falls in a row started the same");
            earlier = first;
        }
    }
    let [smaller, same, larger] = surprises;
    assert!(smaller == larger && smaller > 300 && same > smaller + larger);
}

#[test]
fn player_orders_do_not_change_the_forecast() {
    let mut quiet = sim(9);
    let mut busy = sim(9);
    give(&mut busy, move_crew(1, 100, 100));
    give(
        &mut busy,
        Order::MoveShield {
            shield: 1,
            x: 5,
            y: 5,
        },
    );
    run(&mut quiet, WARNING_AT);
    run(&mut busy, WARNING_AT);
    assert!(!quiet.snapshot().zones.is_empty());
    assert_eq!(quiet.snapshot().zones, busy.snapshot().zones);
}

#[test]
fn riskier_land_gets_more_zones() {
    let land = Region::generate(5, RegionPos { x: 0, y: 0 });
    let average =
        |risks: &[u8]| risks.iter().map(|&risk| u64::from(risk)).sum::<u64>() / risks.len() as u64;
    let mut rules = rules();
    rules.falls.near_pad_percent = 0;
    let mut hit = Vec::new();
    for seed in 0..200 {
        let mut sim = Sim::new(seed, rules.clone(), land.clone()).unwrap();
        run(&mut sim, WARNING_AT);
        for zone in sim.snapshot().zones {
            hit.push(land.fall_risk()[(zone.y / 256 * 64 + zone.x / 256) as usize]);
        }
    }
    let (land, hit) = (average(land.fall_risk()), average(&hit));
    assert!(hit > land + 5, "land {land}, hit {hit}");
}

#[test]
fn an_order_is_answered_before_time_moves_and_the_crew_arrives() {
    let mut sim = sim(1);
    let (crew, task, x, y) = (1, TaskKind::Move, 16_383, 1);
    let answer = give(&mut sim, move_crew(crew, x, y));
    assert_eq!(answer, [EventKind::CrewOrdered { crew, task, x, y }]);
    assert_eq!(sim.step(), 0);

    // About 46 tiles at 1.5 tiles a second.
    let arrived = run(&mut sim, 400);
    assert_eq!(arrived.len(), 1);
    assert_eq!(arrived[0].kind, EventKind::CrewArrived { crew, task, x, y });
    assert!((300..330).contains(&arrived[0].step));
}

#[test]
fn an_order_to_stay_put_arrives_at_once() {
    let mut sim = sim(1);
    give(&mut sim, move_crew(1, 100, 100));
    run(&mut sim, 7);
    let view = &sim.snapshot().crews[0];
    let (crew, task, x, y) = (1, TaskKind::Move, view.x, view.y);
    assert_eq!(
        give(&mut sim, move_crew(1, x, y)),
        [
            EventKind::CrewOrdered { crew, task, x, y },
            EventKind::CrewArrived { crew, task, x, y },
        ]
    );
    assert!(run(&mut sim, 10).is_empty());
}

#[test]
fn repeating_an_order_every_step_does_not_hold_a_crew_back() {
    let mut rules = rules();
    rules.crews.speed_per_second = 9;
    let mut once = sim_with(1, rules.clone());
    let mut often = sim_with(1, rules);
    give(&mut once, move_crew(1, 16_000, 9_000));
    for _ in 0..200 {
        give(&mut often, move_crew(1, 16_000, 9_000));
        once.advance();
        often.advance();
    }
    assert_eq!(once.checksum(), often.checksum());
}

#[test]
fn crews_keep_to_a_straight_line_at_the_speed_in_the_rules() {
    for speed in [1, 29, 384] {
        let mut rules = rules();
        rules.crews.speed_per_second = speed;
        let mut sim = sim_with(1, rules);
        let start = sim.snapshot().crews[0].clone();
        let (across, down) = (8320, 808);
        give(&mut sim, move_crew(1, start.x + across, start.y + down));
        for second in 1..=20 {
            run(&mut sim, 10);
            let crew = &sim.snapshot().crews[0];
            let (dx, dy) = (i64::from(crew.x - start.x), i64::from(crew.y - start.y));
            let travelled = (dx * dx + dy * dy).isqrt();
            let expected = i64::from(speed) * second;
            assert!((expected - 2..=expected + 1).contains(&travelled));
            let off_line = (dx * i64::from(down) - dy * i64::from(across)).abs();
            assert!(off_line <= i64::from(across + down));
        }
    }
}

#[test]
fn a_refused_order_says_why_and_changes_nothing() {
    let mut sim = sim(1);
    let before = sim.checksum();
    let wrong_step = Command {
        step: 1,
        order: move_crew(1, 5, 5),
    };
    assert_eq!(
        kinds(sim.command(&wrong_step)),
        [EventKind::OrderRefused {
            reason: RefusedReason::WrongStep
        }]
    );
    for (order, reason) in [
        (move_crew(4, 5, 5), RefusedReason::NoSuchCrew),
        (move_crew(1, MAP_SIZE, 5), RefusedReason::OutsideMap),
        (move_crew(1, 5, -1), RefusedReason::OutsideMap),
        (move_crew(1, i32::MIN, i32::MAX), RefusedReason::OutsideMap),
        (Order::ShelterCrew { crew: 0 }, RefusedReason::NoSuchCrew),
        (
            Order::Gather { crew: 1, pile: 99 },
            RefusedReason::NoSuchPile,
        ),
        (
            Order::Gather { crew: 9, pile: 1 },
            RefusedReason::NoSuchCrew,
        ),
        (Order::RepairPad { crew: 1 }, RefusedReason::NothingToRepair),
        (
            Order::RepairShield { crew: 1, shield: 1 },
            RefusedReason::NothingToRepair,
        ),
        (
            Order::RepairShield { crew: 1, shield: 2 },
            RefusedReason::NoSuchShield,
        ),
        (
            Order::BuildShield { x: 5, y: -5 },
            RefusedReason::OutsideMap,
        ),
        (
            Order::BuildShield { x: 5, y: 5 },
            RefusedReason::NotEnoughMetal,
        ),
        (
            Order::MoveShield {
                shield: 2,
                x: 5,
                y: 5,
            },
            RefusedReason::NoSuchShield,
        ),
        (
            Order::MoveShield {
                shield: 1,
                x: 5,
                y: -5,
            },
            RefusedReason::OutsideMap,
        ),
    ] {
        assert_eq!(give(&mut sim, order), [EventKind::OrderRefused { reason }]);
        assert_eq!(sim.checksum(), before);
    }
}

#[test]
fn a_shield_that_holds_saves_everything_but_uses_up_the_slag() {
    let mut rules = rules_where_slag_hits_everything();
    rules.shields.radius = MAP_SIZE;
    rules.shields.health = 10_000;
    let mut sim = sim_with(1, rules);
    let piles = sim.snapshot().piles;
    run(&mut sim, SALVAGE_AT);
    let after = sim.snapshot();
    assert_eq!(after.shields[0].health, 10_000 - 8 * 35);
    assert_eq!(after.pad.health, after.pad.max_health);
    assert!(after.crews.iter().all(|crew| crew.health == 100));
    assert_eq!(after.piles, piles);
}

/// Players must be able to say why they lost something.
#[test]
fn damage_says_whether_a_shield_was_missing_down_or_broken() {
    let causes = |radius: i32, move_it: bool| {
        let mut rules = rules_where_slag_hits_everything();
        rules.shields.radius = radius;
        rules.shields.health = 1;
        rules.shields.setup_seconds = 3600;
        rules.pad.health = 10_000;
        rules.crews.health = 10_000;
        let mut sim = sim_with(1, rules);
        if move_it {
            let order = Order::MoveShield {
                shield: 1,
                x: 9,
                y: 9,
            };
            give(&mut sim, order);
        }
        let mut pad = Vec::new();
        let mut crew = Vec::new();
        for event in run(&mut sim, SALVAGE_AT) {
            match event.kind {
                EventKind::PadDamaged { shield, .. } => pad.push(shield),
                EventKind::CrewHurt {
                    crew: 1, shield, ..
                } => crew.push(shield),
                _ => {}
            }
        }
        assert_eq!(pad, crew);
        pad
    };
    let (none, down, failed) = (Cover::None, Cover::Down, Cover::Failed);
    assert_eq!(causes(MAP_SIZE, false), [failed, down, down, down]);
    assert_eq!(causes(MAP_SIZE, true), [down; 4]);
    assert_eq!(causes(0, true), [none; 4]);
}

#[test]
fn only_exposed_crews_are_hurt_and_a_crew_that_is_down_comes_back() {
    let mut rules = rules_where_slag_hits_everything();
    rules.shields.radius = 0;
    rules.pad.health = 10_000;
    let mut sim = sim_with(1, rules);
    run(&mut sim, WARNING_AT);
    give(&mut sim, Order::ShelterCrew { crew: 1 });
    run(&mut sim, SALVAGE_AT - WARNING_AT);
    let crews = sim.snapshot().crews;
    assert_eq!((crews[0].health, crews[1].health), (100, 0));
    assert_eq!(
        give(&mut sim, move_crew(2, 5, 5)),
        [EventKind::OrderRefused {
            reason: RefusedReason::CrewDown
        }]
    );

    let events = run(&mut sim, CYCLE - SALVAGE_AT);
    let back = events
        .iter()
        .filter(|event| matches!(event.kind, EventKind::CrewRecovered { .. }))
        .count();
    assert_eq!(back, 2);
    let after = sim.snapshot();
    let crew = &after.crews[1];
    assert_eq!(
        (crew.x, crew.y, crew.health),
        (after.pad.x, after.pad.y, 100)
    );
}

#[test]
fn a_hurt_crew_heals_in_the_shelter() {
    let mut rules = rules_where_slag_hits_everything();
    rules.shields.radius = 0;
    rules.pad.damage_per_size = 0;
    rules.crews.damage_per_size = 1;
    let mut sim = sim_with(1, rules);
    run(&mut sim, SALVAGE_AT);
    assert_eq!(sim.snapshot().crews[0].health, 100 - 8);
    give(&mut sim, Order::ShelterCrew { crew: 1 });
    let events = run(&mut sim, 100);
    assert!(matches!(
        events.last().unwrap().kind,
        EventKind::CrewRecovered { crew: 1, .. }
    ));
    assert_eq!(sim.snapshot().crews[0].health, 100);
}

#[test]
fn losing_the_pad_ends_the_run_at_once() {
    let mut rules = rules_where_slag_hits_everything();
    rules.shields.radius = 0;
    rules.pad.health = 1;
    let mut sim = sim_with(1, rules);
    let away = Order::MoveShield {
        shield: 1,
        x: 0,
        y: 0,
    };
    give(&mut sim, away);
    let events = run(&mut sim, CYCLE);
    let [.., hit, ended] = &events[..] else {
        panic!("{events:?}");
    };
    assert!(matches!(hit.kind, EventKind::PadDamaged { health: 0, .. }));
    assert!(matches!(
        ended.kind,
        EventKind::RunEnded {
            outcome: Outcome::PadLost,
            fall: 1,
            ..
        }
    ));
    assert_eq!(hit.step, ended.step);
}

#[test]
fn gathering_empties_a_pile_one_second_at_a_time() {
    let mut sim = sim(1);
    let pile = sim.snapshot().piles[0].clone();
    give(
        &mut sim,
        Order::Gather {
            crew: 1,
            pile: pile.id,
        },
    );
    give(
        &mut sim,
        Order::Gather {
            crew: 2,
            pile: pile.id,
        },
    );
    let events = run(&mut sim, WARNING_AT - 1);
    let gathered: u32 = events
        .iter()
        .map(|event| match event.kind {
            EventKind::MetalGathered { metal, .. } => metal,
            _ => 0,
        })
        .sum();
    assert_eq!((pile.metal, pile.heat_percent), (40, 0));
    assert_eq!((gathered, sim.snapshot().metal), (40, 40));
    let finished = events
        .iter()
        .filter(|event| {
            let reason = FinishedReason::PileEmpty;
            matches!(event.kind, EventKind::CrewFinished { reason: why, .. } if why == reason)
        })
        .count();
    assert_eq!(finished, 2, "both crews are told");
    assert!(sim.snapshot().piles.iter().all(|other| other.id != pile.id));
}

#[test]
fn slag_loses_its_rare_metal_as_it_cools_and_keeps_the_rest() {
    let mut rules = rules();
    rules.shields.radius = 0;
    let mut sim = sim_with(1, rules);
    let events = run(&mut sim, FALL_AT + 300);
    let (landed, pile, size) = events
        .iter()
        .find_map(|event| match event.kind {
            EventKind::SlagLanded { pile, size, .. } => Some((event.step, pile, size)),
            _ => None,
        })
        .unwrap();
    let view = |sim: &Sim| {
        let piles = sim.snapshot().piles;
        piles.into_iter().find(|other| other.id == pile).unwrap()
    };
    let steps = landed + 300 - sim.step();
    run(&mut sim, steps);
    let half = view(&sim);
    assert_eq!((half.rare_metal, half.heat_percent), (size * 5, 50));
    let events = run(&mut sim, 300);
    let cold = view(&sim);
    assert_eq!((cold.rare_metal, cold.heat_percent), (0, 0));
    assert_eq!(cold.metal, size * 10);
    assert!(events.iter().any(|event| {
        event.step == landed + 600
            && matches!(event.kind, EventKind::SlagCooled { pile: which, .. } if which == pile)
    }));
}

#[test]
fn repairs_use_metal_and_stop_without_it() {
    let mut rules = rules_where_slag_hits_everything();
    rules.shields.health = 1000;
    rules.shields.radius = MAP_SIZE;
    rules.salvage.old_pile_metal = 1;
    let mut sim = sim_with(1, rules);
    give(&mut sim, Order::Gather { crew: 1, pile: 1 });
    run(&mut sim, SALVAGE_AT);
    assert_eq!(sim.snapshot().metal, 1);
    let damaged = sim.snapshot().shields[0].health;
    assert_eq!(damaged, 1000 - 8 * 35);

    let order = Order::RepairShield { crew: 1, shield: 1 };
    give(&mut sim, order);
    let events = kinds(run(&mut sim, CYCLE - SALVAGE_AT - 1));
    assert_eq!(sim.snapshot().shields[0].health, damaged + 2);
    assert_eq!(sim.snapshot().metal, 0);
    assert!(matches!(
        events.last().unwrap(),
        EventKind::CrewFinished {
            reason: FinishedReason::NoMetal,
            ..
        }
    ));
}

#[test]
fn each_shield_costs_more_and_protects_only_once_set_up() {
    let mut rules = rules();
    rules.shields.metal_cost = 10;
    rules.shields.rare_metal_cost = 0;
    let mut sim = sim_with(1, rules);
    give(&mut sim, Order::Gather { crew: 1, pile: 1 });
    run(&mut sim, WARNING_AT - 1);
    assert_eq!(sim.snapshot().metal, 40);
    let step = sim.step();
    assert_eq!(
        give(&mut sim, Order::BuildShield { x: 7, y: 8 }),
        [EventKind::ShieldPlaced {
            shield: 2,
            x: 7,
            y: 8,
            ready_at_step: step + 150
        }]
    );
    let after = sim.snapshot();
    assert_eq!((after.metal, after.shield_metal_cost), (30, 20));
    let events = run(&mut sim, 150);
    assert!(events.contains(&Event {
        step: step + 150,
        kind: EventKind::ShieldReady {
            shield: 2,
            x: 7,
            y: 8
        }
    }));
}

#[test]
fn bad_content_is_named_in_the_error() {
    for (from, to, named) in [
        (
            "\"fall_seconds\": 30",
            "\"fall_seconds\": 0",
            "fall_seconds",
        ),
        (
            "\"zone_radius\": 768",
            "\"zone_radius\": 4097",
            "zone_radius",
        ),
        ("per_second\": 384", "per_second\": 0", "speed_per_second"),
        ("\"calm_seconds\"", "\"calm_secs\"", "calm_secs"),
        ("\"first_slag\": 8", "\"first_slag\": 3", "slag in fall 1"),
        ("\"extra_slag\": 2", "\"extra_slag\": 9", "slag in fall 2"),
        ("_percent\": 60", "_percent\": 101", "near_pad_percent"),
        ("\"metal_cost\": 60", "\"metal_cost\": 0", "metal_cost"),
    ] {
        let text = RULES.replace(from, to);
        assert_ne!(text, RULES, "{from}");
        let error = Rules::from_json(&text).unwrap_err();
        assert!(error.contains(named), "{error}");
    }
}

#[test]
fn a_seed_comes_back_as_the_signed_number_it_was() {
    let sim = sim((-5_i64).cast_unsigned());
    assert_eq!(sim.snapshot().seed, "-5");
}

/// Clippy catches decimal sums and most ways to read the clock. This catches the rest.
#[test]
fn no_source_file_uses_decimal_types_or_the_clock() {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/src");
    let mut files = 0;
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        let text = std::fs::read_to_string(&path).unwrap();
        for banned in ["f32", "f64", "UNIX_EPOCH"] {
            assert!(!text.contains(banned), "{banned} in {path:?}");
        }
        files += 1;
    }
    assert!(files > 1);
}
