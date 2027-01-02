use super::*;
use crate::fall_loop::content;
use slagfall_sim::{
    BeaconEvent, BeaconOrder, BeaconRules, FallKind, FallNews, FallRules, ShapeEvent, WaveTiming,
};

const CALM: u32 = WARNING_AT;

/// The shipped rules, with this feature switched on.
pub fn shipped_with(feature: &str) -> Rules {
    let read = |name: &str| switched_on(name, feature);
    Rules::from_files(read).unwrap()
}

fn switched_on(name: &str, feature: &str) -> String {
    let text = content(name);
    if name == feature {
        text.replacen("\"on\": false", "\"on\": true", 1)
    } else {
        text
    }
}

/// With a huge piece, which no other fall has. The numbers are its own, so that tuning the game never
/// changes what tests expect.
fn rules_with_shapes() -> Rules {
    let mut shapes = shipped_with("shapes").shapes.unwrap();
    (shapes.shower_large_size, shapes.hammer_size) = (4, 4);
    Rules {
        shapes: Some(shapes),
        ..rules()
    }
}

/// What the player is told in each calm of a run, and the sizes forecast and landed after it.
fn falls(seed: u64, mut rules: Rules) -> Vec<(FallNews, Vec<u32>, Vec<u32>)> {
    rules.pad.damage_per_size = 0;
    let mut sim = sim_with(seed, rules);
    let mut all: Vec<(FallNews, _, _)> = Vec::new();
    for fall in 1..=6 {
        let news = sim.snapshot().next_fall.unwrap();
        assert_eq!(news.fall, fall);
        if let Some((before, ..)) = all.last() {
            assert_eq!(before.then, Some(news.kind), "told a fall ahead");
        }
        run(&mut sim, CALM - 1);
        assert_eq!(sim.snapshot().next_fall, Some(news));
        assert!(sim.snapshot().zones.is_empty(), "calm shows no zones");
        let (mut likely, mut landed) = (Vec::new(), Vec::new());
        for event in run(&mut sim, CYCLE - CALM + 1) {
            match event.kind {
                EventKind::ZoneForecast(zone) => likely.push(zone.likely_size),
                EventKind::SlagLanded { size, .. } | EventKind::ShieldHeld { size, .. } => {
                    landed.push(size);
                }
                EventKind::Shape(ShapeEvent::FallAnnounced(next)) => {
                    assert_eq!(Some(next), sim.snapshot().next_fall);
                    assert_eq!(next.fall, fall + 1);
                }
                _ => {}
            }
        }
        landed.sort_unstable();
        all.push((news, likely, landed));
    }
    assert_eq!(all[5].0.then, None, "nothing comes after the last fall");
    all
}

#[test]
fn a_kind_changes_the_pieces_and_never_the_total() {
    let slag_in = |fall: u32, rules: &FallRules| rules.first_slag + rules.extra_slag * (fall - 1);
    for seed in 0..50 {
        let rules = rules_with_shapes();
        for (news, likely, landed) in falls(seed, rules.clone()) {
            assert_eq!(news.total_size, slag_in(news.fall, &rules.falls));
            assert_eq!(landed.iter().sum::<u32>(), news.total_size);
            assert_eq!(
                (likely.len(), landed.len()),
                (landed.len(), news.pieces as usize)
            );
            match news.kind {
                FallKind::Ordinary => assert!(landed.iter().all(|&size| size <= 3)),
                FallKind::Shower => {
                    let (large, small) = landed.split_last().unwrap();
                    assert_eq!(Some(*large), news.hidden_size);
                    assert!(small.iter().chain(&likely).all(|&size| size == 1));
                }
                FallKind::Hammer => {
                    assert_eq!(news.pieces, news.total_size.div_ceil(4));
                    assert_eq!(likely.iter().sum::<u32>(), news.total_size);
                }
            }
        }
    }
}

#[test]
fn every_run_starts_ordinary_and_has_every_kind_in_an_order_from_the_seed() {
    let order = |seed: u64| -> Vec<FallKind> {
        falls(seed, rules_with_shapes())
            .iter()
            .map(|(news, ..)| news.kind)
            .collect()
    };
    let mut orders = Vec::new();
    for seed in 0..60 {
        let kinds = order(seed);
        let count = |kind| kinds.iter().filter(|&&other| other == kind).count();
        assert_eq!(kinds[0], FallKind::Ordinary);
        assert_eq!(
            [
                count(FallKind::Ordinary),
                count(FallKind::Shower),
                count(FallKind::Hammer)
            ],
            [2, 2, 2]
        );
        if !orders.contains(&kinds) {
            orders.push(kinds);
        }
    }
    assert!(orders.len() > 20, "{}", orders.len());
    assert_eq!(order(7), order(7));
}

/// The shipped weather can come in falls 3 to 6 and takes at most two of them.
#[test]
fn a_fall_with_weather_is_ordinary_and_the_others_still_have_a_shower_and_a_hammer() {
    let mut rules = rules_with_shapes();
    rules.weather = shipped_with("weather").weather;
    rules.pad.damage_per_size = 0;
    let mut with_weather = [0; 3];
    for seed in 0..60 {
        let mut sim = sim_with(seed, rules.clone());
        let (mut kinds, mut foggy) = (Vec::new(), 0);
        for fall in 1..=6 {
            let now = sim.snapshot();
            let kind = now.next_fall.unwrap().kind;
            if now.weather.is_some_and(|weather| weather.fall == fall) {
                assert_eq!(kind, FallKind::Ordinary, "seed {seed}, fall {fall}");
                foggy += 1;
            }
            kinds.push(kind);
            run(&mut sim, CYCLE);
        }
        assert!(kinds.contains(&FallKind::Shower), "seed {seed}: {kinds:?}");
        assert!(kinds.contains(&FallKind::Hammer), "seed {seed}: {kinds:?}");
        with_weather[foggy] += 1;
    }
    assert!(with_weather[1] > 0 && with_weather[2] > 0);
}

/// With the shipped waves, one marches through falls 5 and 9 and one comes with the last stand.
#[test]
fn a_fall_that_a_wave_marches_through_is_ordinary() {
    let mut rules = rules_with_shapes();
    rules.waves = shipped_with("waves").waves;
    let mut special = 0;
    for seed in 0..30 {
        let mut sim = sim_with(seed, rules.clone());
        for fall in 1..=rules.falls.count {
            let (news, mut marches) = (sim.snapshot().next_fall.unwrap(), false);
            while sim.outcome().is_none() && sim.snapshot().fall == fall {
                let now = sim.snapshot().waves.unwrap();
                marches |= now.here.or(now.coming).is_some_and(|wave| {
                    wave.fall == fall && wave.timing == WaveTiming::ThroughTheFall
                });
                run(&mut sim, 50);
            }
            assert!(!marches || news.kind == FallKind::Ordinary, "{seed} {fall}");
            special += u32::from(news.kind != FallKind::Ordinary);
            if sim.outcome().is_some() {
                break;
            }
        }
    }
    assert!(special > 30, "{special}");
}

/// Any zone of a shower may bring the huge piece, so whether one is hidden must not depend on
/// which it is. It would give the piece away.
#[test]
fn scouting_hides_a_zone_of_a_shower_only_where_the_huge_piece_does_no_harm() {
    let mut rules = rules_with_shapes();
    rules.pad.damage_per_size = 0;
    rules.shapes.as_mut().unwrap().kinds = vec![FallKind::Shower];
    let mut scouting = rules.clone();
    scouting.scouting = shipped_with("scouting").scouting;
    let blast = 4 * rules.falls.blast_radius_per_size;
    let safe = i64::from(rules.falls.zone_radius + blast + rules.pad.radius);
    let mut hidden = 0;
    // Few zones lie where only the huge piece would do harm.
    for seed in 0..200 {
        let zones = |rules: &Rules| {
            let mut sim = sim_with(seed, rules.clone());
            run(&mut sim, CYCLE + CALM);
            sim.snapshot()
        };
        let (all, seen) = (zones(&rules), zones(&scouting).zones);
        for zone in all.zones.iter().filter(|zone| !seen.contains(zone)) {
            let (x, y) = (zone.x - all.pad.x, zone.y - all.pad.y);
            let distance = i64::from(x).pow(2) + i64::from(y).pow(2);
            assert!(distance > safe.pow(2), "seed {seed}: {zone:?}");
            hidden += 1;
        }
    }
    assert!(hidden > 0);
}

/// Seeds 0 to 19 have it come at every point of a shower.
#[test]
fn the_player_knows_whether_the_huge_piece_is_still_to_come() {
    let mut rules = rules_with_shapes();
    rules.pad.damage_per_size = 0;
    rules.shapes.as_mut().unwrap().kinds = vec![FallKind::Shower];
    for seed in 0..20 {
        let mut sim = sim_with(seed, rules.clone());
        run(&mut sim, CYCLE + CALM);
        let (mut to_come, mut waiting) = (true, sim.snapshot().zones.len());
        while waiting > 0 {
            let news = sim.snapshot().next_fall.unwrap();
            assert_eq!(news.hidden_size, to_come.then_some(4), "seed {seed}");
            for event in run(&mut sim, 1) {
                if let EventKind::SlagLanded { size, .. } | EventKind::ShieldHeld { size, .. } =
                    event.kind
                {
                    waiting -= 1;
                    to_come &= size != 4;
                }
            }
        }
        assert!(!to_come);
        assert_eq!(sim.snapshot().next_fall, None, "every piece is down");
    }
}

#[test]
fn ordinary_falls_are_the_same_as_without_kinds() {
    let mut rules = rules_with_shapes();
    rules.shapes.as_mut().unwrap().kinds = vec![FallKind::Ordinary];
    let (mut with, mut without) = (sim_with(5, rules), sim(5));
    let quiet = |events: Vec<Event>| -> Vec<Event> {
        let news = |event: &Event| matches!(event.kind, EventKind::Shape(_));
        events.into_iter().filter(|event| !news(event)).collect()
    };
    assert_eq!(
        quiet(run(&mut with, 6 * CYCLE)),
        run(&mut without, 6 * CYCLE)
    );
    assert_eq!(without.snapshot().next_fall, None);
}

#[test]
fn numbers_that_cannot_make_a_fall_are_refused() {
    for (from, to, named) in [
        ("\"hammer_size\": 3", "\"hammer_size\": 1", "hammer_size"),
        ("_large_size\": 3", "_large_size\": 9", "slag in fall 1"),
        (
            "[\"ordinary\", \"shower\", \"shower\", \"hammer\", \"hammer\"]",
            "[]",
            "number of kinds",
        ),
    ] {
        let read = |name: &str| switched_on(name, "shapes").replacen(from, to, 1);
        let error = Rules::from_files(read).unwrap_err();
        assert!(
            error.starts_with("shapes.json: ") && error.contains(named),
            "{error}"
        );
    }
}

/// Every kind of fall keeps its weight when a beacon calls some of it, and the largest size the
/// player was shown is never too low.
#[test]
fn a_beacon_never_brings_more_than_it_said() {
    for kind in [FallKind::Shower, FallKind::Hammer] {
        let (mut with_hidden, mut without) = (0, 0);
        for seed in 0..40 {
            let mut rules = rules_with_shapes();
            rules.pad.damage_per_size = 0;
            rules.shapes.as_mut().unwrap().kinds = vec![kind];
            rules.beacon = Some(BeaconRules {
                metal_cost: 1,
                reach: MAP_SIZE,
                hold: 5,
            });
            let mut sim = sim_with(seed, rules);
            give(&mut sim, Order::Gather { crew: 1, pile: 1 });
            run(&mut sim, CYCLE + CALM);
            let news = sim.snapshot().next_fall.unwrap();
            assert_eq!(news.kind, kind);
            give(
                &mut sim,
                Order::Beacon(BeaconOrder::PlaceBeacon { x: 1000, y: 1000 }),
            );
            let promised = sim.snapshot().beacon.unwrap().standing.unwrap().call;
            assert!(!promised.takes.is_empty(), "{kind:?} {seed}");

            let mut landed = 0;
            let mut called = None;
            while sim.snapshot().phase != Phase::Salvage {
                for event in sim.advance() {
                    match event.kind {
                        EventKind::Beacon(BeaconEvent::BeaconAnswered { size, zones, .. }) => {
                            assert_eq!(zones, promised.takes);
                            called = Some(size);
                            let has_hidden = kind == FallKind::Shower && size > promised.size;
                            let hidden = sim.snapshot().next_fall.unwrap().hidden_size;
                            let still_hidden = kind == FallKind::Shower && !has_hidden;
                            assert_eq!(hidden.is_some(), still_hidden, "{kind:?} {seed}");
                            if has_hidden {
                                assert_eq!(size, promised.largest_size);
                                with_hidden += 1;
                            } else {
                                without += 1;
                            }
                        }
                        EventKind::SlagLanded { size, .. } | EventKind::ShieldHeld { size, .. } => {
                            landed += size;
                        }
                        _ => {}
                    }
                }
            }
            assert!(called.unwrap() <= promised.largest_size, "{kind:?} {seed}");
            assert_eq!(landed, news.total_size, "{kind:?} {seed}");
        }
        assert!(without > 0);
        assert_eq!(with_hidden > 0, kind == FallKind::Shower);
    }
}

/// Without power there is no flare, so a region that lists one has falls of every kind.
#[test]
fn a_flare_makes_its_fall_ordinary_only_where_there_is_power() {
    let mut special = 0;
    for seed in 0..20 {
        let mut with_power = super::weather::rules_with_flare(1);
        with_power.shapes = rules_with_shapes().shapes;
        let mut no_power = with_power.clone();
        no_power.power = None;
        let mut no_weather = no_power.clone();
        no_weather.weather = None;
        let kinds = |rules| falls(seed, rules).into_iter().map(|(news, ..)| news.kind);
        let without: Vec<FallKind> = kinds(no_power).collect();
        assert_eq!(without, kinds(no_weather).collect::<Vec<_>>());
        special += u32::from(without[2] != FallKind::Ordinary);
        let with: Vec<FallKind> = kinds(with_power).collect();
        assert_eq!((with[2], with[5]), (FallKind::Ordinary, FallKind::Ordinary));
    }
    assert!(special > 0, "fall 3 was ordinary anyway");
}
