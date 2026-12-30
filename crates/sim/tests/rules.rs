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
    let mut surprises = [0; 3];
    for seed in 0..50 {
        let mut sim = sim(seed);
        let mut earlier = Vec::new();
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
                surprises[(size - zone.likely_size + 1) as usize] += 1;
                assert!((start + 1951..start + 2250).contains(&event.step));
            }
            assert_eq!(landed, forecast.len());
            let places: Vec<_> = forecast.iter().map(|zone| (zone.x, zone.y)).collect();
            assert_ne!(places, earlier, "two falls in a row were the same");
            earlier = places;
            assert!(sim.snapshot().zones.is_empty());
        }
    }
    // Smaller and larger are each asked for a quarter of the time, but slag that is already
    // the smallest or largest cannot go further.
    let [smaller, same, larger] = surprises;
    assert!(
        smaller > 200 && larger > 200 && same > smaller + larger,
        "{surprises:?}"
    );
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
            "per_second\": 0",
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

/// The final state alone would miss this, because no zones are left at the end.
#[test]
fn platform_check_covers_the_falls_themselves() {
    let mut check = Replay::from_json(CHECK).unwrap();
    let shipped = check.play().unwrap();
    // The random rolls stay the same, so only the size of some slag on landing changes.
    check.rules.smaller_than_forecast_percent = 0;
    assert_ne!(check.play().unwrap(), shipped);
}

#[test]
fn an_order_to_stay_put_arrives_at_once() {
    let mut sim = sim(1);
    sim.command(&move_crew(0, 1, 100, 100));
    run(&mut sim, 7);
    let crew = &sim.snapshot().crews[0];
    let (x, y) = (crew.x, crew.y);
    let kinds: Vec<_> = sim
        .command(&move_crew(7, 1, x, y))
        .into_iter()
        .map(|event| event.kind)
        .collect();
    assert_eq!(
        kinds,
        [
            EventKind::CrewOrdered { crew: 1, x, y },
            EventKind::CrewArrived { crew: 1, x, y },
        ]
    );
    assert!(run(&mut sim, 10).is_empty());
}

#[test]
fn crews_keep_to_a_straight_line_at_the_speed_in_the_rules() {
    for speed in [1, 29, 384] {
        let mut rules = rules();
        rules.crew_speed_per_second = speed;
        let mut sim = Sim::new(1, rules).unwrap();
        sim.command(&move_crew(0, 1, 16_000, 9_000));
        for second in 1..=20 {
            run(&mut sim, 10);
            let crew = &sim.snapshot().crews[0];
            let (dx, dy) = (i64::from(crew.x - 7680), i64::from(crew.y - 8192));
            let travelled = (dx * dx + dy * dy).isqrt();
            let expected = i64::from(speed) * second;
            assert!((expected - 2..=expected + 1).contains(&travelled));
            // The line runs 8320 across for every 808 down.
            assert!((dx * 808 - dy * 8320).abs() <= 8320 + 808);
        }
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
