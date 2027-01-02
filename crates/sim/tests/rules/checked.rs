//! Checked twice: as the forecast comes, the player learns the very spot and the real size of the
//! largest piece.

use std::cmp::Reverse;
use std::collections::BTreeMap;

use super::lasting::{start, with_lasting};
use super::masts::{mast_rules, put_up};
use super::shapes::shipped_with;
use super::trainings::run_to;
use super::*;
use slagfall_sim::{
    Carried, FallKind, Land, LastingEvent, LastingUpgrade, RoughEvent, RoughRules, ZoneView,
};

use LastingUpgrade::CheckedTwice;

/// How long before they land the other zones are exact. The warning is 10 seconds.
const EXACT: u32 = 4 * STEPS_PER_SECOND;

fn checking() -> Rules {
    let mut rules = with_lasting(rules());
    rules.falls.rough = Some(RoughRules {
        first_fall: 1,
        radius: 1536,
        exact_seconds: EXACT / STEPS_PER_SECOND,
        narrows: None,
    });
    rules
}

fn having(upgrades: &[LastingUpgrade]) -> Carried {
    Carried {
        run: Some(1),
        upgrades: upgrades.iter().map(|&upgrade| (upgrade, 1)).collect(),
        ..Carried::default()
    }
}

fn checked(seed: u64, rules: Rules) -> Sim {
    start(seed, rules, having(&[CheckedTwice]))
}

fn checks(events: &[Event]) -> Vec<(u32, &ZoneView)> {
    let only = events.iter().filter_map(|event| match &event.kind {
        EventKind::Lasting(LastingEvent::LargestZoneChecked(zone)) => Some((event.step, zone)),
        _ => None,
    });
    only.collect()
}

fn forecasts(events: &[Event]) -> Vec<&ZoneView> {
    let only = events.iter().filter_map(|event| match &event.kind {
        EventKind::ZoneForecast(zone) => Some(zone),
        _ => None,
    });
    only.collect()
}

fn exact(events: &[Event]) -> BTreeMap<u32, u32> {
    let only = events.iter().filter_map(|event| match &event.kind {
        EventKind::Rough(RoughEvent::ZoneExact(zone)) => Some((zone.zone, event.step)),
        _ => None,
    });
    only.collect()
}

/// When and where the slag of each zone came down, and its size.
fn landings(events: &[Event]) -> BTreeMap<u32, (u32, (i32, i32), u32)> {
    let only = events.iter().filter_map(|event| match event.kind {
        EventKind::SlagLanded {
            zone, x, y, size, ..
        }
        | EventKind::ShieldHeld {
            zone, x, y, size, ..
        } => Some((zone, (event.step, (x, y), size))),
        _ => None,
    });
    only.collect()
}

fn far(sim: &Sim, zone: &ZoneView) -> i64 {
    let pad = sim.snapshot().pad;
    let (dx, dy) = (i64::from(zone.x - pad.x), i64::from(zone.y - pad.y));
    dx * dx + dy * dy
}

/// The largest by these sizes, and of several the one that the forecast shows nearest to the pad.
fn expected(sim: &Sim, forecast: &[&ZoneView], size: impl Fn(&ZoneView) -> u32) -> u32 {
    let zones = forecast.iter();
    let first = zones.min_by_key(|zone| (Reverse(size(zone)), far(sim, zone), zone.zone));
    first.unwrap().zone
}

#[test]
fn the_spot_and_the_size_of_the_largest_piece_are_told_with_the_forecast() {
    let mut surprises = 0;
    for seed in 0..40 {
        let mut plain = start(seed, checking(), having(&[]));
        let mut sim = checked(seed, checking());
        run_to(&mut plain, WARNING_AT - 1);
        run_to(&mut sim, WARNING_AT - 1);
        let without = plain.advance();
        let first = sim.advance();
        // One more event, last but for what other features say, and nothing else is different.
        let told = checks(&first);
        let [(step, zone)] = told[..] else {
            panic!("seed {seed}: {told:?}")
        };
        assert_eq!(step, WARNING_AT);
        assert_eq!(forecasts(&first), forecasts(&without));
        assert_eq!(first.len(), without.len() + 1);
        let shown = sim.snapshot().zones;
        assert_eq!(shown.iter().find(|one| one.zone == zone.zone), Some(zone));
        assert!(!zone.rough);
        for one in shown.iter().filter(|one| one.zone != zone.zone) {
            assert!(one.rough && one.by_check.is_none());
        }

        let usual = run_to(&mut plain, SALVAGE_AT);
        let events = run_to(&mut sim, SALVAGE_AT);
        let landed = landings(&events);
        let size = |zone: &ZoneView| landed[&zone.zone].2;
        assert_eq!(zone.zone, expected(&sim, &forecasts(&first), size));
        let sight = zone.by_check.unwrap();
        let slag = sight.slag.unwrap();
        let real = (
            zone.lands_at_step.unwrap(),
            (sight.spot.x, sight.spot.y),
            slag.size,
        );
        assert_eq!(real, landed[&zone.zone], "seed {seed}");
        let rules = checking();
        assert_eq!(
            slag.blast_radius,
            slag.size as i32 * rules.falls.blast_radius_per_size
        );
        assert!(!sight.may_move, "no beacon stands");
        surprises += u32::from(slag.size != zone.likely_size);

        // The others become exact as ever, and this one is not told again.
        let mut wanted = exact(&usual);
        assert_eq!(
            wanted.remove(&zone.zone),
            Some(zone.lands_at_step.unwrap() - EXACT)
        );
        assert_eq!(exact(&events), wanted, "seed {seed}");
        assert!(checks(&events).is_empty());
        // It changes what the player knows, and nothing that happens.
        assert_eq!(landed, landings(&usual));
        assert_eq!(sim.snapshot().pad, plain.snapshot().pad);
    }
    assert!(surprises > 0);
}

/// A crew that stands in a zone is warned when it is about to land, and not half a minute before.
#[test]
fn crews_are_warned_of_it_at_the_usual_time() {
    let mut warned = 0;
    for seed in 0..60 {
        let mut rules = checking();
        rules.shields.start.clear();
        rules.falls.near_pad_percent = 100;
        let mut sim = checked(seed, rules);
        let before = run_to(&mut sim, WARNING_AT);
        let zone = checks(&before)[0].1.clone();
        let events = run_to(&mut sim, SALVAGE_AT);
        let in_zone = |event: &Event| match event.kind {
            EventKind::Rough(RoughEvent::CrewInZone { zone: one, .. }) if one == zone.zone => {
                Some(event.step)
            }
            _ => None,
        };
        assert_eq!(before.iter().find_map(in_zone), None);
        for step in events.iter().filter_map(in_zone) {
            assert_eq!(step, zone.lands_at_step.unwrap() - EXACT);
            warned += 1;
        }
    }
    assert!(warned > 0);
}

#[test]
fn it_tells_nothing_of_the_hidden_piece_in_a_shower() {
    let (mut showers, mut hit, mut others) = (0, 0, 0);
    for seed in 0..60 {
        let mut rules = checking();
        rules.shapes = shipped_with("shapes").shapes;
        let mut sim = checked(seed, rules);
        while sim.outcome().is_none() {
            let first = sim.advance();
            let Some(&(_, zone)) = checks(&first).first() else {
                continue;
            };
            let now = sim.snapshot();
            let next = now.next_fall.unwrap();
            let sight = zone.by_check.unwrap();
            if next.kind != FallKind::Shower {
                assert!(sight.slag.is_some());
                others += 1;
                continue;
            }
            // The same rule and the same words, whether it is the huge one or not.
            assert_eq!(sight.slag, None);
            assert_eq!(zone.likely_size, 1);
            let chosen = expected(&sim, &forecasts(&first), |zone| zone.likely_size);
            assert_eq!(zone.zone, chosen, "seed {seed}");
            showers += 1;
            let huge = next.hidden_size.unwrap();
            while sim.snapshot().fall == now.fall && sim.outcome().is_none() {
                let landed = landings(&sim.advance());
                if let Some(&(_, spot, size)) = landed.get(&chosen) {
                    assert_eq!(spot, (sight.spot.x, sight.spot.y));
                    hit += u32::from(size == huge);
                }
            }
        }
    }
    assert!(showers > 20 && others > 20, "{showers} {others}");
    // Chance alone finds it now and then.
    assert!(hit > 0 && hit * 2 < showers, "{hit} of {showers}");
}

#[test]
fn a_mast_still_tells_what_it_sees_of_that_zone() {
    let mut both = 0;
    for seed in 0..20 {
        let mut rules = with_lasting(mast_rules());
        rules.masts.as_mut().unwrap().masts[0].reach = MAP_SIZE;
        let mut sim = checked(seed, rules);
        put_up(&mut sim);
        let mut events = Vec::new();
        while checks(&events).is_empty() {
            events = sim.advance();
        }
        let id = checks(&events)[0].1.zone;
        while let Some(zone) = sim.snapshot().zones.iter().find(|zone| zone.zone == id) {
            assert!(!zone.rough);
            let check = zone.by_check.unwrap();
            if let Some(mast) = zone.by_mast {
                assert_eq!((mast.spot, mast.slag), (Some(check.spot), check.slag));
                both += 1;
            }
            sim.advance();
        }
    }
    assert!(both > 0);
}

#[test]
fn what_it_has_shown_is_kept_in_a_save() {
    let mut sim = checked(3, checking());
    run_to(&mut sim, WARNING_AT + 7);
    let (mut loaded, _) = Sim::load(&sim.save("test", Land::Flat)).unwrap();
    assert_eq!(loaded, sim);
    assert_eq!(loaded.snapshot(), sim.snapshot());
    let shown = loaded.snapshot().zones;
    assert!(shown.iter().any(|zone| zone.by_check.is_some()));
    for _ in 0..300 {
        assert_eq!(loaded.advance(), sim.advance());
    }
    assert_eq!(loaded.checksum(), sim.checksum());
}

#[test]
fn it_helps_in_falls_without_rough_zones_too() {
    let mut rules = checking();
    rules.falls.rough = None;
    let mut sim = checked(3, rules);
    let events = run_to(&mut sim, SALVAGE_AT);
    let told = checks(&events);
    let sight = told[0].1.by_check.unwrap();
    let (_, spot, size) = landings(&events)[&told[0].1.zone];
    assert_eq!(spot, (sight.spot.x, sight.spot.y));
    assert_eq!(size, sight.slag.unwrap().size);
    assert_eq!(told[0].1.lands_at_step, None);
}

#[test]
fn the_size_can_be_left_out() {
    let mut rules = checking();
    rules.lasting.as_mut().unwrap().checked_twice[0].shows_size = false;
    let mut sim = checked(3, rules);
    let events = run_to(&mut sim, WARNING_AT);
    assert_eq!(checks(&events)[0].1.by_check.unwrap().slag, None);
}
