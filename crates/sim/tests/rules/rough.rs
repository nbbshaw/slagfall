use slagfall_sim::{
    BeaconEvent, BeaconOrder, GaleRules, NarrowRules, RoughEvent, RoughRules, WeatherKind,
};
use slagfall_sim::{Land, Snapshot, ZoneView};

use super::*;

const ROUGH: i32 = 1536;
const EXACT: u32 = 100;

fn with_rough(mut rules: Rules, first_fall: u32) -> Rules {
    rules.falls.rough = Some(RoughRules {
        first_fall,
        radius: ROUGH,
        exact_seconds: EXACT / STEPS_PER_SECOND,
        narrows: None,
    });
    rules
}

fn start(seed: u64, rules: Rules) -> Sim {
    Sim::new(seed, rules, Region::flat()).unwrap()
}

fn squared(one: (i32, i32), other: (i32, i32)) -> i64 {
    let (dx, dy) = (i64::from(one.0 - other.0), i64::from(one.1 - other.1));
    dx * dx + dy * dy
}

fn within(one: (i32, i32), other: (i32, i32), reach: i32) -> bool {
    squared(one, other) <= i64::from(reach).pow(2)
}

fn zone(now: &Snapshot, id: u32) -> Option<&ZoneView> {
    now.zones.iter().find(|zone| zone.zone == id)
}

/// Where and when each piece comes down.
fn landing(event: &Event) -> Option<(u32, (i32, i32))> {
    match event.kind {
        EventKind::SlagLanded { zone, x, y, .. } | EventKind::ShieldHeld { zone, x, y, .. } => {
            Some((zone, (x, y)))
        }
        _ => None,
    }
}

#[test]
fn a_zone_is_a_rough_area_around_it_until_just_before_its_slag_lands() {
    let (mut off_middle, mut landings) = (0, 0);
    for seed in 0..40 {
        let mut plain = start(seed, rules());
        let mut sim = start(seed, with_rough(rules(), 1));
        run(&mut plain, WARNING_AT);
        let told = run(&mut sim, WARNING_AT);
        let exact = plain.snapshot().zones;
        let rough = sim.snapshot().zones;
        let forecast: Vec<ZoneView> = told
            .into_iter()
            .filter_map(|event| match event.kind {
                EventKind::ZoneForecast(zone) => Some(zone),
                _ => None,
            })
            .collect();
        assert_eq!(forecast, rough);
        for (rough, exact) in rough.iter().zip(&exact) {
            assert!(rough.rough && rough.lands_at_step.is_none());
            assert_eq!(rough.radius, ROUGH);
            assert_eq!(rough.likely_size, exact.likely_size);
            let apart = squared((rough.x, rough.y), (exact.x, exact.y));
            assert!(
                apart <= i64::from(ROUGH - exact.radius).pow(2),
                "seed {seed}"
            );
            off_middle += u32::from(apart > 300 * 300);
        }

        let mut became = vec![None; rough.len() + 1];
        while sim.snapshot().phase != Phase::Salvage {
            let before = sim.snapshot();
            let events = sim.advance();
            let now = sim.snapshot();
            for event in &events {
                if let EventKind::Rough(RoughEvent::ZoneExact(view)) = &event.kind {
                    let was = &exact[view.zone as usize - 1];
                    assert_eq!((view.x, view.y, view.radius), (was.x, was.y, was.radius));
                    assert_eq!(view.lands_at_step, Some(now.step + EXACT));
                    assert!(!view.rough && zone(&before, view.zone).unwrap().rough);
                    assert_eq!(zone(&now, view.zone), Some(view));
                    assert_eq!(became[view.zone as usize].replace(now.step), None);
                }
                if let Some((id, at)) = landing(event) {
                    assert_eq!(became[id as usize], Some(now.step - EXACT), "seed {seed}");
                    let first = &rough[id as usize - 1];
                    assert!(within((first.x, first.y), at, ROUGH));
                    landings += 1;
                }
            }
            for zone in &now.zones {
                assert_eq!(zone.rough, became[zone.zone as usize].is_none());
            }
        }
    }
    assert!(
        landings == 160 && off_middle > 100,
        "{landings} {off_middle}"
    );
}

#[test]
fn falls_before_the_first_rough_one_are_as_without_it() {
    let (mut plain, mut sim) = (start(3, rules()), start(3, with_rough(rules(), 2)));
    for _ in 0..CYCLE {
        assert_eq!(plain.advance(), sim.advance());
        assert_eq!(plain.snapshot(), sim.snapshot());
    }
    run(&mut sim, WARNING_AT);
    assert!(sim.snapshot().zones.iter().all(|zone| zone.rough));
}

/// The place nearest to `to` on the line along which a gale may carry the zone.
fn nearest_on_strip(zone: &ZoneView, to: (i32, i32)) -> (i32, i32) {
    let Some(end) = zone.drifts_to else {
        return (zone.x, zone.y);
    };
    let (dx, dy) = (f64::from(end.x - zone.x), f64::from(end.y - zone.y));
    let long = (dx * dx + dy * dy).max(1.0);
    let moved = f64::from(to.0 - zone.x) * dx + f64::from(to.1 - zone.y) * dy;
    let along = (moved / long).clamp(0.0, 1.0);
    (zone.x + (dx * along) as i32, zone.y + (dy * along) as i32)
}

/// Where a gale carries slag, and out of sight, a rough area still holds all that can come.
#[test]
fn a_rough_area_never_lies_in_a_gale_or_to_scouts() {
    let gale = RECORDINGS
        .iter()
        .find(|(name, _)| *name == "gale.json")
        .unwrap();
    let gale = Replay::from_json(gale.1).unwrap().start().unwrap();
    let weather = gale.rules().weather.clone().unwrap();
    let GaleRules { most_drift, .. } = weather.gale;
    assert!(most_drift > 0);
    let (mut carried, mut shown) = (0, 0);
    for seed in 0..40 {
        let mut rules = match seed / 2 % 2 {
            0 => with_rough(rules(), 1),
            _ => with_narrows(rules(), 2048, 30, 5),
        };
        rules.weather = Some(weather.clone());
        let weather = rules.weather.as_mut().unwrap();
        weather.regions.flat = vec![WeatherKind::Gale];
        (weather.first_fall, weather.chance_percent) = (2, 100);
        // Few zones are out of sight when crews see far.
        rules.scouting = (seed % 2 == 1).then_some(ScoutingRules {
            pad_sight: 5,
            crew_sight: CrewSight {
                glass_desert: 3,
                slag_sea: 3,
                fungus_forest: 3,
                polar_ice: 3,
                canyon: 3,
                megastructure: 3,
                caves: 3,
            },
            building_sight: 2,
            goal_percent: 60,
            stops_for_slag: true,
        });
        rules.pad.health = 10_000;
        let mut sim = start(seed, rules);
        for crew in 1..=3 {
            give(&mut sim, move_crew(crew, 3_000 * crew as i32, 2_000));
        }
        // The first fall has no weather.
        run(&mut sim, CYCLE + WARNING_AT - 1);
        // What was said first about each zone.
        let mut first: Vec<ZoneView> = Vec::new();
        while sim.snapshot().phase != Phase::Salvage {
            let before = sim.snapshot();
            for event in sim.advance() {
                if let EventKind::ZoneForecast(view) = &event.kind {
                    first.push(view.clone());
                }
                let Some((id, at)) = landing(&event) else {
                    continue;
                };
                let told = first.iter().find(|zone| zone.zone == id).unwrap();
                assert!(
                    within(nearest_on_strip(told, at), at, told.radius + 2),
                    "seed {seed}"
                );
                shown += u32::from(told.rough);
                carried += u32::from(told.drifts_to.is_some());
            }
            // The strip of a rough area holds the strip that the zone will have.
            let now = sim.snapshot();
            for exact in now.zones.iter().filter(|zone| !zone.rough) {
                let Some(rough) = zone(&before, exact.zone).filter(|zone| zone.rough) else {
                    continue;
                };
                let room = rough.radius - exact.radius;
                assert!(within((rough.x, rough.y), (exact.x, exact.y), room));
                let end = exact.drifts_to.map(|to| (to.x, to.y)).unwrap();
                assert!(
                    within(nearest_on_strip(rough, end), end, room + 2),
                    "seed {seed}"
                );
            }
        }
    }
    assert!(carried > 100 && shown > 80, "{carried} {shown}");
}

fn offset_in(zone: &ZoneView) -> i32 {
    if zone.rough { zone.radius - 768 } else { 0 }
}

/// How much of the area where a zone may be is in reach of a beacon at `at`.
fn share(at: (i32, i32), zone: &ZoneView, reach: i32) -> f64 {
    let offset = offset_in(zone);
    let steps = (-8..=8).flat_map(|across| (-8..=8).map(move |along| (across, along)));
    let places: Vec<_> = steps.filter(|(a, b)| a * a + b * b <= 64).collect();
    let inside = places.iter().filter(|(a, b)| {
        let place = (zone.x + offset * a / 8, zone.y + offset * b / 8);
        within(at, place, reach)
    });
    inside.count() as f64 / places.len() as f64
}

/// Every answer about a beacon follows from what the snapshot shows, so that trying one place after
/// another finds nothing out. And what comes is always among what it said.
#[test]
fn a_beacon_preview_gives_no_zone_away_and_is_never_wrong() {
    let (mut sure, mut unsure, mut called, mut missed) = (0, 0, 0, 0);
    // In hundredths, and only where the forecast leaves it open.
    let (mut expected, mut came) = (0, 0);
    let mut compared = 0;
    for seed in 0..80 {
        let mut rules = match seed % 2 {
            0 => with_rough(rules(), 1),
            _ => with_narrows(rules(), 2048, 30, 5),
        };
        rules.pad.health = 10_000;
        let own = rules.beacon.as_mut().unwrap();
        (own.metal_cost, own.reach) = (1, 1500);
        let beacon = rules.beacon.clone().unwrap();
        let mut sim = start(seed, rules);
        give(&mut sim, Order::Gather { crew: 1, pile: 1 });
        // Later the areas differ in size, if they narrow.
        run(&mut sim, WARNING_AT + 10 + 60 * (seed as u32 / 2 % 4));
        let now = sim.snapshot();
        for probe in 0..40 {
            let (x, y) = (5_000 + 1_000 * (probe % 7), 5_000 + 1_000 * (probe / 7));
            let call = sim.beacon_spot(x, y).unwrap().call;
            let reaches = |zone: &ZoneView, sign: i32| {
                let reach = beacon.reach + sign * offset_in(zone);
                let in_reach = reach >= 0 && within((x, y), (zone.x, zone.y), reach);
                zone.likely_size <= beacon.hold && in_reach
            };
            let near = |sign| {
                let near = now.zones.iter().filter(move |zone| reaches(zone, sign));
                near.map(|zone| zone.zone).collect::<Vec<_>>()
            };
            let mut all = [call.takes.clone(), call.may_take.clone()].concat();
            all.sort_unstable();
            assert_eq!(all, near(1), "seed {seed}");
            let certain = near(-1);
            assert!(call.takes.iter().all(|zone| certain.contains(zone)));
            let size = |ids: &[u32]| -> u32 {
                let of = |id: &u32| zone(&now, *id).unwrap().likely_size;
                ids.iter().map(of).sum()
            };
            if size(&all) <= beacon.hold {
                assert_eq!(call.takes.len(), certain.len());
            }
            sure += call.takes.len();
            unsure += call.may_take.len();
            let likely = call.may_take_percent.unwrap_or(0) as usize;
            if size(&all) <= beacon.hold {
                // The same from what the player sees, or the number would give a place away.
                let maybe = call.may_take.iter().map(|id| zone(&now, *id).unwrap());
                let told: f64 = maybe.map(|zone| share((x, y), zone, beacon.reach)).sum();
                assert!(
                    (likely as f64 - 100.0 * told).abs() < 1.0,
                    "{likely} {told}"
                );
                compared += usize::from(likely > 0);
            }
            assert_eq!(call.may_take.is_empty(), call.may_take_percent.is_none());
            assert!(likely <= 100 * call.may_take.len());
        }
        // In the middle of a rough area.
        let (x, y) = (now.zones[0].x, now.zones[0].y);
        give(&mut sim, Order::Beacon(BeaconOrder::PlaceBeacon { x, y }));
        while sim.snapshot().phase == Phase::Warning {
            let call = sim.snapshot().beacon.unwrap().standing.unwrap().call;
            for event in sim.advance() {
                match event.kind {
                    EventKind::Beacon(BeaconEvent::BeaconAnswered { zones, size, .. }) => {
                        assert!(call.takes.iter().all(|zone| zones.contains(zone)));
                        came += 100 * (zones.len() - call.takes.len());
                        expected += call.may_take_percent.unwrap_or(0) as usize;
                        let told = |zone| call.takes.contains(zone) || call.may_take.contains(zone);
                        assert!(zones.iter().all(told), "seed {seed}");
                        assert!(size <= call.largest_size, "seed {seed}");
                        called += 1;
                    }
                    EventKind::Beacon(BeaconEvent::BeaconUnanswered { .. }) => {
                        assert!(call.takes.is_empty());
                        expected += call.may_take_percent.unwrap_or(0) as usize;
                        missed += 1;
                    }
                    _ => {}
                }
            }
        }
        // What it called is one piece at the beacon from now on, and never becomes exact again.
        let own = sim
            .snapshot()
            .zones
            .into_iter()
            .find(|zone| zone.radius == 0);
        if let Some(own) = own {
            assert!(!own.rough && own.lands_at_step.is_none());
            let events = run(&mut sim, SALVAGE_AT - FALL_AT);
            assert!(events.iter().all(|event| !matches!(&event.kind,
                EventKind::Rough(RoughEvent::ZoneExact(view)) if view.zone == own.zone)));
        }
    }
    assert!(sure > 50 && unsure > 500, "{sure} {unsure}");
    assert!(compared > 100, "{compared}");
    assert!(called > 50, "{called} {missed}");
    // Over many falls, as much comes as it said.
    let off_by = expected.abs_diff(came);
    assert!(
        expected > 3_000 && off_by * 8 < expected,
        "{expected} {came}"
    );
}

#[test]
fn a_crew_out_in_the_open_is_told_when_it_stands_in_an_exact_zone() {
    let (mut warned, mut spared) = (0, 0);
    for seed in 0..60 {
        let mut rules = with_rough(rules(), 1);
        rules.crews.shelter_after_work = false;
        rules.pad.health = 10_000;
        let mut sim = start(seed, rules);
        give(&mut sim, move_crew(1, 9_500, 8_192));
        give(&mut sim, move_crew(2, 8_192, 6_900));
        give(&mut sim, Order::ShelterCrew { crew: 3 });
        run(&mut sim, WARNING_AT);
        while sim.snapshot().phase != Phase::Salvage {
            let events = sim.advance();
            let now = sim.snapshot();
            for event in &events {
                let EventKind::Rough(RoughEvent::ZoneExact(view)) = &event.kind else {
                    continue;
                };
                for crew in now.crews.iter().filter(|crew| crew.health > 0) {
                    let told = events.iter().any(|event| {
                        event.kind
                            == EventKind::Rough(RoughEvent::CrewInZone {
                                crew: crew.id,
                                zone: view.zone,
                                x: crew.x,
                                y: crew.y,
                                lands_at_step: now.step + EXACT,
                            })
                    });
                    let home = (now.pad.x, now.pad.y);
                    let covered = crew.task == TaskKind::Shelter && (crew.x, crew.y) == home
                        || now.shields.iter().any(|shield| {
                            shield.health > 0
                                && within((shield.x, shield.y), (crew.x, crew.y), shield.radius)
                        });
                    let reach = view.radius + view.blast_radius;
                    let in_it = within((view.x, view.y), (crew.x, crew.y), reach);
                    // It may have been hurt or stopped later in the same step, but not moved.
                    assert_eq!(told, in_it && !covered, "seed {seed}, crew {}", crew.id);
                    warned += u32::from(told);
                    spared += u32::from(in_it && covered);
                }
            }
        }
    }
    assert!(warned > 20 && spared > 20, "{warned} {spared}");
}

#[test]
fn rough_areas_out_of_range_are_refused() {
    let refusal = |name: &str, value: i32| {
        let mut rules = with_rough(rules(), 2);
        let rough = rules.falls.rough.as_mut().unwrap();
        match name {
            "first_fall" => rough.first_fall = value as u32,
            "radius" => rough.radius = value,
            _ => rough.exact_seconds = value as u32,
        }
        Sim::new(1, rules, Region::flat()).err()
    };
    assert_eq!(refusal("radius", 769), None);
    for (name, value) in [("first_fall", 0), ("radius", 768), ("exact_seconds", 0)] {
        assert!(refusal(name, value).unwrap().contains(name));
    }
}

fn with_narrows(rules: Rules, radius: i32, from_seconds: u32, every_seconds: u32) -> Rules {
    let mut rules = with_rough(rules, 1);
    rules.falls.rough.as_mut().unwrap().narrows = Some(NarrowRules {
        radius,
        from_seconds,
        every_seconds,
    });
    rules
}

fn holds(outer: &ZoneView, inner: &ZoneView) -> bool {
    let room = outer.radius - inner.radius;
    within((outer.x, outer.y), (inner.x, inner.y), room)
}

/// Also with steps so small that rounding counts, and in a flare that makes zones smaller.
#[test]
fn an_area_narrows_in_steps_that_each_lie_inside_the_one_before() {
    let mut changes = 0;
    for (radius, from, every) in [(2048, 30, 5), (2048, 29, 1), (800, 29, 1), (8000, 20, 5)] {
        for seed in 0..40 {
            let mut rules = with_narrows(rules(), radius, from, every);
            rules.pad.health = 10_000;
            let mut sim = start(seed, rules);
            let (mut plain, mut lands) = (Vec::new(), vec![0; 20]);
            run(&mut sim, WARNING_AT);
            let first = sim.snapshot().zones;
            assert!(first.iter().all(|zone| zone.rough && zone.radius == radius));
            let mut told: Vec<Vec<(u32, ZoneView)>> = vec![Vec::new(); first.len() + 1];
            while sim.snapshot().phase != Phase::Salvage {
                let before = sim.snapshot();
                let events = sim.advance();
                let now = sim.snapshot();
                for event in &events {
                    match &event.kind {
                        EventKind::Rough(RoughEvent::ZoneNarrowed(view)) => {
                            assert!(view.rough && view.lands_at_step.is_none());
                            told[view.zone as usize].push((now.step, view.clone()));
                        }
                        EventKind::Rough(RoughEvent::ZoneExact(view)) => {
                            lands[view.zone as usize] = view.lands_at_step.unwrap();
                            plain.push(view.clone());
                        }
                        _ => continue,
                    }
                }
                // The map changes only when an event says so, and always inwards.
                for new in &now.zones {
                    let old = zone(&before, new.zone).unwrap();
                    let last = told[new.zone as usize].last().map_or(0, |one| one.0);
                    if old != new && new.rough {
                        assert_eq!(last, now.step);
                    }
                    assert!(holds(old, new), "seed {seed}: {old:?} {new:?}");
                }
            }
            let all = (from - 10) / every;
            for exact in &plain {
                let told = &told[exact.zone as usize];
                assert_eq!(told.len() as u32, all - 1);
                for (count, (step, view)) in (1..).zip(told) {
                    let left = lands[exact.zone as usize] - step;
                    assert_eq!(left, 10 * (from - count * every));
                    assert!(holds(view, exact));
                    changes += 1;
                }
            }
            assert_eq!(plain.len(), first.len());
        }
    }
    assert!(changes > 2_000, "{changes}");
}

/// The zone is as likely near the edge of the first area as in its middle, and neither the first
/// change nor the second says much about where it ends.
#[test]
fn the_middle_of_an_area_says_nothing_of_where_it_ends() {
    let (mut count, mut inner, mut further) = (0, 0, 0);
    for seed in 0..400 {
        let mut sim = start(seed, with_narrows(rules(), 2048, 30, 5));
        run(&mut sim, WARNING_AT);
        let first = sim.snapshot().zones;
        while sim.snapshot().phase != Phase::Salvage {
            for event in sim.advance() {
                let EventKind::Rough(RoughEvent::ZoneExact(view)) = &event.kind else {
                    continue;
                };
                let was = &first[view.zone as usize - 1];
                let off = squared((was.x, was.y), (view.x, view.y));
                count += 1;
                // Half of an even spread lies within 0.707 of the radius, and a quarter in half.
                inner += u32::from(off <= 905 * 905);
                further += u32::from(off > 640 * 640);
            }
        }
    }
    assert!(count > 1_500);
    assert!(
        (45..=55).contains(&(inner * 100 / count)),
        "{inner}/{count}"
    );
    assert!(
        (70..=80).contains(&(further * 100 / count)),
        "{further}/{count}"
    );
}

/// A run goes on from its save in the middle of the narrowing, and its areas are the same.
#[test]
fn a_run_goes_on_from_a_save_while_areas_narrow() {
    let rules = with_narrows(rules(), 2048, 30, 5);
    let mut sim = start(5, rules);
    run(&mut sim, WARNING_AT + 120);
    let mut again = Sim::load(&sim.save("test", Land::Flat)).unwrap().0;
    while sim.snapshot().phase != Phase::Salvage {
        assert_eq!(sim.snapshot(), again.snapshot());
        assert_eq!(sim.advance(), again.advance());
    }
}

#[test]
fn narrowing_out_of_range_is_refused() {
    let refused = |radius, from, every| {
        let rules = with_narrows(rules(), radius, from, every);
        Sim::new(1, rules, Region::flat()).is_err()
    };
    assert!(!refused(2048, 30, 5));
    for (radius, from, every) in [
        (768, 30, 5),
        (1_000_000, 30, 5),
        (2048, 10, 5),
        (2048, 31, 5),
        (2048, 30, 0),
        (2048, 1_000, 1),
    ] {
        assert!(refused(radius, from, every), "{radius} {from} {every}");
    }
}

#[test]
fn narrowing_ships_switched_off() {
    let rules = shipped_rules();
    assert_eq!(rules.falls.rough.unwrap().narrows, None);
}
