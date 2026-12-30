use slagfall_sim::{FallRefused, Land, Settled, SettledEvent, SettledEventKind};

use super::chains::{chain_events, chain_rules, run_to, whole_line_on};
use super::*;
use crate::shipped::content;

const FALL_STEPS: u32 = 300;

/// A drill, a workshop and two belts, on a map whose first fall is also its last. All falls are
/// the same size, and slag wrecks nothing but belts.
fn settling_rules() -> Rules {
    let mut rules = chain_rules();
    let text = content("settled").replace("\"on\": false,", "");
    rules.settled = Some(serde_json::from_str(&text).unwrap());
    rules.falls = shipped_rules().falls;
    rules.falls.count = 1;
    rules.falls.extra_zones = 0;
    rules.falls.extra_slag = 0;
    rules.falls.blast_radius_per_size = 1;
    rules.shields.health = 10_000;
    rules.pad.health = 10_000;
    let chains = rules.chains.as_mut().unwrap();
    // Wide enough that most falls cut something.
    chains.belts.cut_radius_per_size = 256;
    chains.pad.holds = 1000;
    for deposit in &mut chains.deposits {
        deposit.holds = 5000;
    }
    for kind in &mut chains.kinds {
        kind.building.damage_per_size = 1;
    }
    rules
}

fn won(seed: u64, rules: Rules) -> Sim {
    let mut sim = whole_line_on(seed, rules);
    while sim.outcome().is_none() {
        sim.advance();
    }
    assert_eq!(sim.outcome(), Some(Outcome::Survived));
    sim
}

fn settled(seed: u64, rules: Rules) -> Settled {
    won(seed, rules).settle().unwrap()
}

/// Ten falls, one every 1,500 steps, moving on by at most `jump` steps at a time.
fn ten_falls(region: &mut Settled, jump: u32) -> Vec<SettledEvent> {
    let start = region.step();
    let mut events = Vec::new();
    for fall in 2..12 {
        let begins = start + (fall - 1) * 1500;
        region.expect_fall(fall, begins).unwrap();
        while region.step() < begins + FALL_STEPS {
            let next = (region.step() + jump).min(begins + FALL_STEPS);
            events.extend(region.advance_to(next));
        }
    }
    events
}

fn is_cut(event: &SettledEvent) -> bool {
    matches!(event.kind, SettledEventKind::BeltCut { .. })
}

#[test]
fn settling_ships_switched_off() {
    assert!(content("settled").contains("\"on\": false"));
    assert_eq!(shipped_rules().settled, None);
    let mut rules = settling_rules();
    rules.settled = None;
    assert_eq!(won(1, rules).settle(), None);
}

#[test]
fn only_a_region_that_was_won_can_be_settled() {
    let mut sim = whole_line_on(1, settling_rules());
    assert_eq!(sim.settle(), None);
    while sim.outcome().is_none() {
        assert_eq!(sim.settle(), None);
        sim.advance();
    }
    assert!(sim.settle().is_some());
}

/// The promise: looking at a region never changes what it earns or loses.
#[test]
fn one_jump_and_single_steps_end_the_same() {
    let mut cuts = 0;
    let mut mended = 0;
    for seed in 1..=20 {
        let start = settled(seed, settling_rules());
        let [mut away, mut watched, mut glanced_at] = [start.clone(), start.clone(), start];
        let events = ten_falls(&mut away, u32::MAX / 2);
        assert_eq!(events, ten_falls(&mut watched, 1), "seed {seed}");
        assert_eq!(events, ten_falls(&mut glanced_at, 137), "seed {seed}");
        assert_eq!(away, watched, "seed {seed}");
        assert_eq!(away, glanced_at, "seed {seed}");
        cuts += events.iter().filter(|event| is_cut(event)).count();
        mended += events
            .iter()
            .filter(|event| matches!(event.kind, SettledEventKind::BeltMended { .. }))
            .count();
    }
    assert!(cuts > 20 && mended > 20, "{cuts} cuts, {mended} mended");
}

/// The same fall on the same region, once with crews, shields and all the rest, and once in the
/// background.
#[test]
fn a_fall_does_the_same_as_in_a_full_run() {
    let mut cuts = 0;
    for seed in 1..=40 {
        // A heavy fall, and a shield that covers only some of the belts.
        let mut rules = settling_rules();
        rules.falls.first_zones = 8;
        rules.falls.first_slag = 20;
        rules.shields.radius = 600;
        let mut longer = rules.clone();
        longer.falls.count = 2;
        let mut full = whole_line_on(seed, longer);
        let mut region = settled(seed, rules);
        run_to(&mut full, region.step());
        while full.snapshot().phase != Phase::Warning {
            full.advance();
        }
        let begins = full.snapshot().phase_ends_at_step;
        let ends = begins + FALL_STEPS;
        region.expect_fall(2, begins).unwrap();

        let in_full: Vec<_> = chain_events(run_to(&mut full, ends))
            .into_iter()
            .map(|(step, event)| match event {
                ChainEvent::BeltCut { belt, x, y, .. } => (step, belt, x, y),
                other => panic!("{other:?}"),
            })
            .collect();
        let mut sent = 0;
        let mut in_background = Vec::new();
        for event in region.advance_to(ends) {
            match event.kind {
                SettledEventKind::BeltCut { belt, x, y } => {
                    in_background.push((event.step, belt, x, y));
                }
                SettledEventKind::GoodsSent { count, .. } => sent += count,
                other => panic!("{other:?}"),
            }
        }
        assert_eq!(in_full, in_background, "seed {seed}");
        cuts += in_full.len();
        let pad = full.snapshot().chains.unwrap().pad[0].count;
        assert_eq!(pad, sent + region.goods_on_pad("powder"), "seed {seed}");
    }
    assert!(cuts > 10, "{cuts}");
}

#[test]
fn belts_are_mended_one_by_one_after_the_fall() {
    let mut rules = settling_rules();
    // Every piece cuts both belts.
    rules.chains.as_mut().unwrap().belts.cut_radius_per_size = 10_000;
    rules.shields.start.clear();
    rules.falls.first_zones = 1;
    rules.falls.first_slag = 1;
    let mut region = settled(1, rules);
    // The fall before settling cut them too.
    assert_eq!(region.cut_belts(), [1, 2]);
    let begins = region.step() + 100;
    region.expect_fall(2, begins).unwrap();
    let ends = begins + FALL_STEPS;
    region.advance_to(ends);
    let events = region.advance_to(ends + 1000);
    let steps: Vec<_> = events.iter().map(|event| event.step).collect();
    assert_eq!(steps, [ends + 300, ends + 500]);
    let belts = events.iter().map(|event| match event.kind {
        SettledEventKind::BeltMended { belt, .. } => belt,
        ref other => panic!("{other:?}"),
    });
    // Belt 2 is the one that ends at the pad.
    assert_eq!(belts.collect::<Vec<_>>(), [2, 1]);
    assert!(region.cut_belts().is_empty());
}

#[test]
fn without_metal_a_belt_waits_and_carries_nothing() {
    let mut rules = settling_rules();
    rules.chains.as_mut().unwrap().belts.cut_radius_per_size = 10_000;
    rules.shields.start.clear();
    rules.settled.as_mut().unwrap().metal_a_fall = 1;
    let mut region = settled(1, rules);
    let events = ten_falls(&mut region, 5000);
    let mended = |event: &SettledEvent| matches!(event.kind, SettledEventKind::BeltMended { .. });
    assert!(!events.iter().any(mended));
    assert_eq!(region.cut_belts(), [1, 2]);
    let on_pad = region.goods_on_pad("powder");
    region.advance_to(region.step() + 10_000);
    assert_eq!(region.goods_on_pad("powder"), on_pad);
}

#[test]
fn goods_leave_as_a_fall_begins_and_none_are_lost() {
    let mut rules = settling_rules();
    rules.falls.near_pad_percent = 0;
    rules.chains.as_mut().unwrap().belts.cut_radius_per_size = 1;
    let mut region = settled(1, rules);
    let begins = region.step() + 3000;
    region.expect_fall(2, begins).unwrap();
    assert!(region.advance_to(begins - 1).is_empty());
    let before = region.goods_on_pad("powder");
    assert!(before > 10, "{before}");
    let events = region.advance_to(begins);
    let goods = "powder".to_owned();
    let kind = SettledEventKind::GoodsSent { goods, count: 10 };
    let step = begins;
    assert_eq!(events, [SettledEvent { step, kind }]);
    let after = region.goods_on_pad("powder");
    assert!((before - 10..=before - 9).contains(&after), "{after}");
}

#[test]
fn a_fall_must_fit_between_the_others() {
    let mut region = settled(1, settling_rules());
    let now = region.step();
    assert_eq!(region.expect_fall(0, now + 9), Err(FallRefused::NoSuchFall));
    assert_eq!(region.expect_fall(2, now), Err(FallRefused::TooLate));
    region.expect_fall(2, now + 10).unwrap();
    let too_soon = Err(FallRefused::TooSoon);
    assert_eq!(region.expect_fall(3, now + 5000), too_soon);
    region.advance_to(now + 10);
    assert_eq!(region.expect_fall(3, now + 9 + FALL_STEPS), too_soon);
    region.expect_fall(3, now + 10 + FALL_STEPS).unwrap();
    // Time never runs backwards.
    let before = region.clone();
    assert!(region.advance_to(0).is_empty());
    assert_eq!(region, before);
}

#[test]
fn falls_stay_as_large_as_the_last_one() {
    let mut rules = settling_rules();
    rules.falls.extra_zones = 5;
    rules.falls.extra_slag = 10;
    let mut region = settled(1, rules);
    // With falls that grew, this one would have thousands of pieces, or stop the test.
    let begins = region.step() + 10;
    region.expect_fall(u32::MAX, begins).unwrap();
    region.advance_to(begins + FALL_STEPS);
}

#[test]
fn a_saved_run_can_still_be_settled() {
    let sim = won(1, settling_rules());
    let (loaded, _) = Sim::load(&sim.save("test", Land::Flat)).unwrap();
    assert!(sim.settle().is_some());
    assert_eq!(loaded.settle(), sim.settle());
}
