//! What the danger that a player chose before a run adds to it.

use super::chains::whole_line_with;
use super::lasting::{harmless, start, to_the_end, with_lasting, with_waves};
use super::masts::{mast_rules, put_up};
use super::settled::settling_rules;
use super::*;
use slagfall_sim::{
    Carried, DangerView, FallKind, HeavyFallRules, HeavySizes, Land, LastingUpgrade, LengthRules,
    MapRules, Record, ShapeEvent, WaveEvent,
};

/// A run with one of each upgrade, so that the player may choose as many steps.
fn facing(danger: u32) -> Carried {
    Carried {
        run: Some(1),
        upgrades: LastingUpgrade::ALL.map(|upgrade| (upgrade, 1)).into(),
        danger,
        trainings: Vec::new(),
        face: None,
    }
}

/// So that all slag lands.
fn without_shields() -> Rules {
    let mut rules = harmless();
    rules.shields.start.clear();
    rules
}

/// How much slag each fall brings, as it lands.
fn slag_of_falls(events: &[Event]) -> Vec<u32> {
    let mut falls = Vec::new();
    for event in events {
        match event.kind {
            EventKind::PhaseStarted {
                phase: Phase::Fall, ..
            } => falls.push(0),
            EventKind::SlagLanded { size, .. } => *falls.last_mut().unwrap() += size,
            _ => {}
        }
    }
    falls
}

fn adds(waves_percent: u32, rare_metal_percent: u32, slag: u32) -> DangerView {
    DangerView {
        waves_percent,
        rare_metal_percent,
        slag,
    }
}

#[test]
fn the_player_can_read_what_each_danger_adds() {
    let steps = [adds(10, 10, 0), adds(20, 20, 1), adds(30, 30, 1)];
    for (danger, step) in (1..).zip(steps) {
        let now = start(1, harmless(), facing(danger)).snapshot();
        assert_eq!(now.lasting.unwrap().danger_adds, step);
    }
    let none = start(1, harmless(), facing(0)).snapshot();
    assert_eq!(none.lasting.unwrap().danger_adds, adds(0, 0, 0));

    let (rules, mut record) = (harmless(), Record::default());
    assert!(record.view(&rules).unwrap().danger_steps.is_empty());
    for picked in 1..=steps.len() {
        let mut run = start(5, harmless(), record.carry(&rules, 0).unwrap());
        to_the_end(&mut run);
        assert!(record.count(&rules, &run));
        let offer = record.view(&rules).unwrap().offer.unwrap();
        record.pick(&rules, offer.choices[0].upgrade).unwrap();
        assert_eq!(record.view(&rules).unwrap().danger_steps, steps[..picked]);
    }
}

#[test]
fn every_step_makes_waves_stronger() {
    let waves = |danger| {
        let mut rules = with_waves(harmless());
        rules.waves.as_mut().unwrap().marcher.pad_damage_per_second = 1;
        rules.pad.health = 10_000;
        let events = to_the_end(&mut start(4, rules, facing(danger)));
        let started = events.iter().filter_map(|event| match event.kind {
            EventKind::Waves(WaveEvent::WaveStarted { count, .. }) => Some(count),
            _ => None,
        });
        started.collect::<Vec<_>>()
    };
    // To the nearest whole enemy. The last one is the last stand.
    assert_eq!(waves(0), [3, 5, 7]);
    assert_eq!(waves(1), [3, 6, 8]);
    assert_eq!(waves(2), [4, 6, 8]);
    assert_eq!(waves(3), [4, 7, 9]);
}

#[test]
fn slag_holds_more_rare_metal_in_every_step_of_cooling() {
    let mut rules = harmless();
    // Only the same slag can be compared.
    rules.lasting.as_mut().unwrap().danger.steps_for_slag = 100;
    let piles = |danger| {
        let mut sim = start(4, rules.clone(), facing(danger));
        let mut seen = Vec::new();
        while sim.snapshot().fall == 1 {
            run(&mut sim, 50);
            let piles = sim.snapshot().piles.into_iter();
            let slag = piles.filter(|pile| pile.size > 0);
            seen.extend(slag.map(|pile| (pile.size, pile.heat, pile.metal, pile.rare_metal)));
        }
        seen
    };
    let (plain, harder) = (piles(0), piles(2));
    assert_eq!(plain.len(), harder.len());
    for (before, after) in plain.iter().zip(harder) {
        let (size, heat, metal, rare_metal) = after;
        assert_eq!((size, heat, metal), (before.0, before.1, before.2));
        // To the nearest whole one.
        assert_eq!(rare_metal, (before.3 * 120 + 50) / 100);
    }
    for heat in 0..=3 {
        assert!(plain.iter().any(|pile| pile.1 == heat), "heat {heat}");
    }
}

#[test]
fn a_mast_counts_the_rare_metal_that_danger_adds() {
    let mut compared = 0;
    for seed in 0..10 {
        let mut rules = with_lasting(mast_rules());
        rules.shields.start.clear();
        rules.masts.as_mut().unwrap().masts[0].building.health = 10_000;
        let mut sim = start(seed, rules, facing(1));
        put_up(&mut sim);
        let mut told = [None; 100];
        while sim.snapshot().phase != Phase::Salvage {
            for event in sim.advance() {
                let EventKind::SlagLanded { zone, pile, .. } = event.kind else {
                    continue;
                };
                let piles = sim.snapshot().piles;
                let pile = piles.iter().find(|other| other.id == pile).unwrap();
                if let Some(rare_metal) = told[zone as usize] {
                    assert_eq!(pile.rare_metal, rare_metal, "seed {seed}");
                    compared += 1;
                }
            }
            for zone in sim.snapshot().zones {
                let slag = zone.by_mast.and_then(|sight| sight.slag);
                told[zone.zone as usize] = slag.map(|slag| slag.rare_metal);
            }
        }
    }
    assert!(compared > 10, "only {compared}");
}

#[test]
fn only_every_second_step_brings_more_slag() {
    let slag = |rules: &Rules, danger| {
        slag_of_falls(&to_the_end(&mut start(4, rules.clone(), facing(danger))))
    };
    let mut rules = without_shields();
    let plain = slag(&rules, 0);
    let more: Vec<_> = plain.iter().map(|slag| slag + 1).collect();
    assert_eq!(slag(&rules, 1), plain);
    assert_eq!(slag(&rules, 2), more);
    assert_eq!(slag(&rules, 3), more);

    // There are no more zones, so what they can't hold does not come.
    rules.falls.extra_zones = 0;
    rules.falls.extra_slag = 0;
    rules.falls.first_zones = 2;
    rules.falls.first_slag = 2 * rules.falls.largest_size;
    assert_eq!(slag(&rules, 3), slag(&rules, 0));
}

/// With everything that the game ships switched on.
#[test]
fn the_most_danger_fits_the_rules_of_the_game() {
    let most = LastingUpgrade::ALL.len() as u32;
    let mut kinds = [0; 3];
    for seed in 0..12 {
        let falls = |danger| {
            let mut rules = with_lasting(shipped_rules());
            rules.pad.health = 10_000;
            let mut sim = Sim::start_with(
                seed,
                rules.clone(),
                Land::Generated.region(seed),
                facing(danger),
            )
            .unwrap();
            let mut told = Vec::new();
            while sim.outcome().is_none() {
                for event in sim.advance() {
                    if let EventKind::Shape(ShapeEvent::FallAnnounced(news)) = event.kind {
                        told.push((news.kind, news.total_size, news.pieces));
                    }
                }
                if sim.step().is_multiple_of(1900) {
                    let (loaded, _) = Sim::load(&sim.save("test", Land::Generated)).unwrap();
                    assert_eq!(loaded, sim, "seed {seed}");
                    assert!(loaded.plays_by(&rules));
                }
            }
            told
        };
        let (plain, harder) = (falls(0), falls(most));
        assert!(!plain.is_empty());
        assert_eq!(plain.len(), harder.len());
        for (before, after) in plain.iter().zip(harder) {
            assert_eq!(
                (before.0, before.1 + most / 2),
                (after.0, after.1),
                "seed {seed}"
            );
            let more = after.2 - before.2;
            let kind = match after.0 {
                FallKind::Ordinary => 0,
                FallKind::Shower => 1,
                FallKind::Hammer => 2,
            };
            match kind {
                0 => assert_eq!(more, 0),
                1 => assert_eq!(more, most / 2),
                _ => assert!(more <= most / 2),
            }
            kinds[kind] += 1;
        }
    }
    assert!(kinds.iter().all(|&count| count > 0), "{kinds:?}");
}

#[test]
fn danger_adds_to_runs_of_every_length() {
    let mut rules = without_shields();
    let map = MapRules {
        falls: 2,
        extra_zones: 1,
        extra_slag: 3,
    };
    rules.lengths = Some(LengthRules {
        short: map.clone(),
        normal: map.clone(),
        hard: map,
        heavy_falls: None,
    });
    let slag = |danger| slag_of_falls(&to_the_end(&mut start(4, rules.clone(), facing(danger))));
    let first = rules.falls.first_slag;
    assert_eq!(slag(0), [first, first + 3]);
    assert_eq!(slag(3), [first + 1, first + 4]);

    // On top of what heavy falls add, as far as the zones can hold it.
    for (extra_slag, in_last) in [(1, first + 5), (100, 15)] {
        rules.lengths.as_mut().unwrap().heavy_falls = Some(HeavyFallRules {
            last_falls: 1,
            extra_slag: HeavySizes {
                short: extra_slag,
                normal: extra_slag,
                hard: extra_slag,
            },
        });
        let mut sim = start(4, rules.clone(), facing(3));
        assert_eq!(slag_of_falls(&to_the_end(&mut sim)), [first + 1, in_last]);
    }
}

#[test]
fn a_run_with_danger_goes_on_from_its_save() {
    let rules = with_waves(harmless());
    let mut sim = start(4, rules.clone(), facing(3));
    while sim.outcome().is_none() {
        run(&mut sim, 700);
        let (mut loaded, _) = Sim::load(&sim.save("test", Land::Flat)).unwrap();
        assert_eq!(loaded, sim);
        assert!(loaded.plays_by(&rules));
        run(&mut loaded, 700);
        let mut twin = sim.clone();
        run(&mut twin, 700);
        assert_eq!(loaded.checksum(), twin.checksum());
    }
    // A change of what danger does is a change of the rules.
    let mut other = rules;
    other.lasting.as_mut().unwrap().danger.waves_percent = 20;
    assert!(!sim.plays_by(&other));
}

#[test]
fn a_region_won_with_danger_keeps_its_last_fall() {
    let cuts = |seed, first_slag, danger| {
        let mut rules = with_lasting(settling_rules());
        rules.falls.first_zones = 8;
        rules.falls.first_slag = first_slag;
        let mut sim = whole_line_with(seed, rules, facing(danger));
        to_the_end(&mut sim);
        let mut region = sim.settle().unwrap();
        let begins = region.step() + 1000;
        region.expect_fall(2, begins).unwrap();
        region.advance_to(begins + 300)
    };
    // The one that danger adds is counted once.
    for seed in 1..=20 {
        let with_danger = cuts(seed, 19, 3);
        assert_eq!(with_danger, cuts(seed, 20, 0), "seed {seed}");
    }
    let seeds = 1..=20;
    let differs = |seed: &u64| cuts(*seed, 21, 0) != cuts(*seed, 20, 0);
    assert!(seeds.filter(differs).count() > 0, "one more would show");
}
