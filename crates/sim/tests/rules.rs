use slagfall_sim::{
    Command, Event, EventKind, Order, Phase, RefusedReason, Replay, Rules, Sim, platform_check,
};

const RULES: &str = include_str!("../../../game/data/fall_loop.json");
const CHECK: &str = include_str!("platform_check.json");

fn rules() -> Rules {
    Rules::from_json(RULES).unwrap()
}

fn sim(seed: u64) -> Sim {
    Sim::new(seed, rules()).unwrap()
}

fn move_crew(step: u32, crew: u32, x: i32, y: i32) -> Command {
    Command {
        step,
        order: Order::MoveCrew { crew, x, y },
    }
}

fn run(sim: &mut Sim, steps: u32) -> Vec<Event> {
    (0..steps).flat_map(|_| sim.advance()).collect()
}

/// If this fails on one platform only, that platform disagrees with the others and must be
/// fixed. If it fails everywhere, the rules changed: when that was the intent, put the new
/// checksum in the file and say so in the pull request.
#[test]
fn recorded_run_reaches_the_recorded_checksum() {
    let check = Replay::from_json(CHECK).unwrap();
    assert_eq!(platform_check(), check.checksum);
}

#[test]
fn checksum_notices_seed_orders_and_time() {
    let base = sim(1).checksum();
    assert_eq!(base, sim(1).checksum());
    assert_ne!(base, sim(2).checksum());

    let mut ordered = sim(1);
    ordered.command(&move_crew(0, 1, 5, 5));
    assert_ne!(base, ordered.checksum());

    let mut later = sim(1);
    later.advance();
    assert_ne!(base, later.checksum());
}

#[test]
fn phases_follow_the_content_file() {
    let events = run(&mut sim(3), 2 * 2850);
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
            (1500, Phase::Warning, 1),
            (1950, Phase::Fall, 1),
            (2250, Phase::Salvage, 1),
            (2850, Phase::Calm, 2),
            (4350, Phase::Warning, 2),
            (4800, Phase::Fall, 2),
            (5100, Phase::Salvage, 2),
            (5700, Phase::Calm, 3),
        ]
    );
}

#[test]
fn every_forecast_zone_lands_inside_itself_during_the_fall_and_falls_grow() {
    let rules = rules();
    for seed in 0..50 {
        let mut sim = sim(seed);
        for fall in 1..=6 {
            let events = run(&mut sim, 2850);
            let start = (fall - 1) * 2850;
            let forecast: Vec<_> = events
                .iter()
                .filter_map(|event| match &event.kind {
                    EventKind::ZoneForecast(zone) => Some(zone),
                    _ => None,
                })
                .collect();
            assert_eq!(forecast.len() as u32, 4 + fall - 1);

            let mut landed = 0;
            for event in &events {
                let EventKind::SlagLanded { zone, x, y, size } = event.kind else {
                    continue;
                };
                landed += 1;
                let zone = forecast.iter().find(|z| z.zone == zone).unwrap();
                let (dx, dy) = (i64::from(x - zone.x), i64::from(y - zone.y));
                assert!(dx * dx + dy * dy <= i64::from(zone.radius).pow(2));
                assert!((0..rules.map_size).contains(&x) && (0..rules.map_size).contains(&y));
                assert!((size - zone.likely_size).abs() <= 1 && (1..=3).contains(&size));
                assert!((start + 1951..start + 2250).contains(&event.step));
            }
            assert_eq!(landed, forecast.len());
            assert!(sim.snapshot().zones.is_empty());
        }
    }
}

#[test]
fn player_orders_do_not_change_the_forecast() {
    let mut quiet = sim(9);
    let mut busy = sim(9);
    busy.command(&move_crew(0, 1, 100, 100));
    run(&mut quiet, 1500);
    run(&mut busy, 1500);
    assert_eq!(quiet.snapshot().zones, busy.snapshot().zones);
}

#[test]
fn an_order_is_answered_before_time_moves_and_the_crew_arrives() {
    let mut sim = sim(1);
    let answer = sim.command(&move_crew(0, 1, 16_383, 1));
    assert_eq!(
        answer,
        [Event {
            step: 0,
            kind: EventKind::CrewOrdered {
                crew: 1,
                x: 16_383,
                y: 1
            }
        }]
    );
    assert_eq!(sim.step(), 0);

    // About 46 tiles at 1.5 tiles a second.
    let arrived = run(&mut sim, 400);
    assert_eq!(arrived.len(), 1);
    assert!(matches!(
        arrived[0].kind,
        EventKind::CrewArrived {
            crew: 1,
            x: 16_383,
            y: 1
        }
    ));
    assert!((300..330).contains(&arrived[0].step));
}

#[test]
fn a_refused_order_says_why_and_changes_nothing() {
    let mut sim = sim(1);
    let before = sim.checksum();
    for (command, expected) in [
        (move_crew(1, 1, 5, 5), RefusedReason::WrongStep),
        (move_crew(0, 4, 5, 5), RefusedReason::NoSuchCrew),
        (move_crew(0, 1, 16_384, 5), RefusedReason::OutsideMap),
        (move_crew(0, 1, 5, -1), RefusedReason::OutsideMap),
        (
            move_crew(0, 1, i32::MIN, i32::MAX),
            RefusedReason::OutsideMap,
        ),
    ] {
        let events = sim.command(&command);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].kind, EventKind::OrderRefused { reason: expected });
    }
    assert_eq!(sim.checksum(), before);
}

#[test]
fn bad_content_is_named_in_the_error() {
    for (from, to, named) in [
        ("\"map_size\": 16384", "\"map_size\": 0", "map_size"),
        (
            "\"fall_seconds\": 30",
            "\"fall_seconds\": 0",
            "fall_seconds",
        ),
        (
            "\"zone_radius\": 768",
            "\"zone_radius\": 8193",
            "zone_radius",
        ),
        (
            "per_second\": 384",
            "per_second\": 19",
            "crew_speed_per_second",
        ),
        ("\"x\": 7680", "\"x\": 16384", "crew starts outside"),
        ("\"calm_seconds\"", "\"calm_secs\"", "calm_secs"),
    ] {
        let text = RULES.replace(from, to);
        assert_ne!(text, RULES);
        let error = Rules::from_json(&text).unwrap_err();
        assert!(error.contains(named), "{error}");
    }
}

#[test]
fn the_slowest_allowed_crew_still_arrives() {
    let mut rules = rules();
    rules.crew_speed_per_second = 20;
    let mut sim = Sim::new(1, rules).unwrap();
    sim.command(&move_crew(0, 1, 7_700, 8_212));
    let events = run(&mut sim, 200);
    assert!(matches!(events[0].kind, EventKind::CrewArrived { .. }));
}
