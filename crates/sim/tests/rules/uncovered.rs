//! Old metal that slag uncovers.

use slagfall_sim::{UncoveredEvent, UncoveredRules};

use super::*;
use crate::waves::until;

const DISTANCE: i32 = 1_024;

/// Slag that harms nobody, so that every run goes on.
fn with_metal_after(piles_after_fall: &[u32]) -> Rules {
    let mut rules = rules();
    rules.pad.health = 10_000;
    rules.crews.damage_per_size = 0;
    rules.salvage.uncovered = Some(UncoveredRules {
        first_piles: 8,
        piles_after_fall: piles_after_fall.to_vec(),
        distance: DISTANCE,
    });
    rules
}

/// The pile, where it is, and its metal.
fn uncovered(events: &[Event]) -> Vec<(u32, (i32, i32), u32)> {
    let found = events.iter().filter_map(|event| match event.kind {
        EventKind::Uncovered(UncoveredEvent::MetalUncovered { pile, x, y, metal }) => {
            Some((pile, (x, y), metal))
        }
        _ => None,
    });
    found.collect()
}

fn salvage_of(sim: &mut Sim, fall: u32) -> Vec<Event> {
    until(sim, |now| now.fall == fall && now.phase == Phase::Salvage)
}

fn near(one: (i32, i32), other: (i32, i32), reach: i32) -> bool {
    let (x, y) = (i64::from(one.0 - other.0), i64::from(one.1 - other.1));
    x * x + y * y <= i64::from(reach).pow(2)
}

#[test]
fn slag_uncovers_metal_near_where_it_landed() {
    let mut piles_seen = 0;
    for seed in 0..20 {
        let mut sim = sim_with(seed, with_metal_after(&[0, 3, 1]));
        assert_eq!(sim.snapshot().piles.len(), 8);
        assert_eq!(uncovered(&salvage_of(&mut sim, 1)), []);
        for (fall, count) in [(2, 3), (3, 1)] {
            let events = salvage_of(&mut sim, fall);
            let begins = events
                .iter()
                .position(|event| {
                    matches!(
                        event.kind,
                        EventKind::PhaseStarted {
                            phase: Phase::Salvage,
                            ..
                        }
                    )
                })
                .unwrap();
            let found = uncovered(&events[begins..]);
            assert_eq!(found.len(), count, "seed {seed}");
            assert_eq!(uncovered(&events), found, "only as salvage begins");
            let landed: Vec<(i32, i32)> = events
                .iter()
                .filter_map(|event| match event.kind {
                    EventKind::SlagLanded { x, y, .. } => Some((x, y)),
                    _ => None,
                })
                .collect();
            let now = sim.snapshot();
            for (pile, at, metal) in found {
                let view = now.piles.iter().find(|one| one.id == pile).unwrap();
                assert!(view.uncovered && !view.scrap);
                assert_eq!((view.x, view.y), at);
                assert_eq!(
                    (view.metal, view.rare_metal, view.size, view.heat),
                    (metal, 0, 0, 0)
                );
                assert_eq!(metal, 40);
                // By the middle of its tile, which is at most this far from the place itself.
                let tile = 256;
                assert!(
                    landed.iter().any(|&slag| near(slag, at, DISTANCE + tile)),
                    "seed {seed}"
                );
                assert!(!near(at, (now.pad.x, now.pad.y), now.pad.radius));
                let on_its_tile =
                    |x: i32, y: i32| (x / tile, y / tile) == (at.0 / tile, at.1 / tile);
                assert_eq!(
                    now.piles
                        .iter()
                        .filter(|one| on_its_tile(one.x, one.y))
                        .count(),
                    1
                );
                piles_seen += 1;
            }
        }
        assert_eq!(
            uncovered(&salvage_of(&mut sim, 4)),
            [],
            "a fall the list leaves out"
        );
    }
    assert_eq!(piles_seen, 80);
}

#[test]
fn a_crew_gathers_uncovered_metal_and_slag_stays_the_same() {
    let landed = |rules: Rules| {
        let mut sim = sim_with(3, rules);
        let events: Vec<Event> = (1..=3)
            .flat_map(|fall| salvage_of(&mut sim, fall))
            .collect();
        let places = events.iter().filter_map(|event| match event.kind {
            EventKind::SlagLanded {
                zone, x, y, size, ..
            } => Some((zone, x, y, size)),
            _ => None,
        });
        (places.collect::<Vec<_>>(), uncovered(&events), sim)
    };
    let mut off = with_metal_after(&[1]);
    off.salvage.uncovered = None;
    let (without, none, sim) = landed(off);
    assert_eq!(
        (
            none.len(),
            sim.snapshot()
                .piles
                .iter()
                .filter(|pile| pile.size == 0)
                .count()
        ),
        (0, 10)
    );
    let (with, found, mut sim) = landed(with_metal_after(&[0, 0, 2]));
    assert_eq!(with, without);

    let before = sim.snapshot().metal;
    give(
        &mut sim,
        Order::Gather {
            crew: 1,
            pile: found[0].0,
        },
    );
    until(&mut sim, |now| {
        now.piles.iter().all(|pile| pile.id != found[0].0)
    });
    assert_eq!(sim.snapshot().metal, before + 40);
}

/// Shields stop all the slag, so there is none to lie near.
#[test]
fn without_slag_on_the_ground_metal_still_comes_up() {
    let mut rules = with_metal_after(&[2]);
    rules.shields.health = 10_000;
    rules.shields.radius = 8_000;
    rules.falls.near_pad_percent = 100;
    let mut sim = sim_with(5, rules);
    let events = salvage_of(&mut sim, 1);
    assert!(
        !events
            .iter()
            .any(|event| matches!(event.kind, EventKind::SlagLanded { .. }))
    );
    assert_eq!(uncovered(&events).len(), 2);
}

#[test]
fn numbers_out_of_range_are_refused() {
    let refused = |change: fn(&mut UncoveredRules), why: &str| {
        let mut rules = with_metal_after(&[1]);
        change(rules.salvage.uncovered.as_mut().unwrap());
        let error = Sim::new(1, rules, Region::flat()).unwrap_err();
        assert!(error.contains(why), "{error}");
    };
    refused(|rules| rules.first_piles = 1_001, "first_piles");
    refused(|rules| rules.piles_after_fall = vec![], "piles_after_fall");
    refused(
        |rules| rules.piles_after_fall = vec![0, 101],
        "piles_after_fall",
    );
    refused(|rules| rules.distance = 255, "distance");
}
