use slagfall_sim::{
    FallRefused, HeavySlag, Land, Priority, PriorityRules, Settled, SettledEvent, SettledEventKind,
    SettledRules,
};

use super::chains::{
    DRILL, chain_events, chain_rules, lay, place, rich, rich_on, run_to, whole_line_on,
};
use super::shapes::shipped_with;
use super::*;
use crate::fall_loop::content;

const FALL_STEPS: u32 = 300;
/// So far off that a slow belt to the pad takes longer than a short fall.
const FAR_SHOP: (i32, i32) = (37 * 256, 45 * 256);

/// A drill, a workshop and two belts, on a map whose first fall is also its last. All falls are
/// the same size, and slag wrecks nothing but belts.
pub(super) fn settling_rules() -> Rules {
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

/// Sends what the region may send, and saves no metal.
fn pays(metal_a_fall: u32) -> PriorityRules {
    PriorityRules {
        goods_sent_percent: 100,
        goods_grown_percent: 0,
        metal_a_fall,
        metal_saved: 0,
    }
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

/// Plays the same heavy fall on the same region, once with crews, shields and all the rest, and
/// once in the background. Gives the number of cuts.
fn cuts_in_both(seed: u64, mut rules: Rules, shield: Option<(i32, i32)>) -> usize {
    rules.shields.radius = 600;
    let mut start = rules.shields.start.remove(0);
    if let Some((x, y)) = shield {
        (start.x, start.y) = (x, y);
        rules.shields.start.push(start);
    }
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
    let pad = full.snapshot().chains.unwrap().pad[0].count;
    assert_eq!(pad, sent + region.goods_on_pad("powder"), "seed {seed}");
    in_full.len()
}

#[test]
fn a_fall_does_the_same_as_in_a_full_run() {
    let mut rules = settling_rules();
    rules.falls.first_zones = 8;
    rules.falls.first_slag = 20;
    let cuts = |shield| {
        let in_one = |seed| cuts_in_both(seed, rules.clone(), shield);
        (1..=40).map(in_one).sum()
    };
    let (open, covered): (usize, usize) = (cuts(None), cuts(Some((1000, 0))));
    // The shield stands beside the belts and saves some of them.
    assert!(covered > 0 && covered + 5 < open, "{covered} of {open}");
}

/// Slag that burns up on a shield cuts nothing, not even a belt that the shield does not cover.
#[test]
fn a_shield_saves_belts_beyond_it_from_what_lands_on_it() {
    // Further from every belt than its radius of 600.
    let near = Some((0, 1200));
    let mut rules = settling_rules();
    rules.falls.first_zones = 1;
    rules.falls.first_slag = 2;
    rules.chains.as_mut().unwrap().belts.cut_radius_per_size = 900;
    // Belts that the first fall cut could not be cut again.
    let mut bare = rules.clone();
    bare.shields.start.clear();
    let still_whole = |seed: &u64| settled(*seed, bare.clone()).cut_belts().is_empty();
    let seeds: Vec<_> = (1..=200).filter(still_whole).collect();
    let cuts = |shield| {
        let in_one = |&seed| cuts_in_both(seed, rules.clone(), shield);
        seeds.iter().map(in_one).sum()
    };
    let (open, covered): (usize, usize) = (cuts(None), cuts(near));
    assert!(covered > 0 && covered < open, "{covered} of {open}");
}

#[test]
fn a_shield_that_was_down_is_repaired_on_settling() {
    let cuts = |region: &mut Settled| {
        let events = ten_falls(region, u32::MAX / 2);
        events.iter().filter(|event| is_cut(event)).count()
    };
    let (mut covered, mut open, mut down) = (0, 0, 0);
    for seed in 1..=40 {
        let mut rules = settling_rules();
        rules.shields.health = 1;
        rules.shields.radius = 1500;
        rules.shields.start.truncate(1);
        (rules.shields.start[0].x, rules.shields.start[0].y) = (1000, 0);
        let mut bare = rules.clone();
        bare.shields.start.clear();
        let sim = won(seed, rules);
        if sim.snapshot().shields[0].health == 0 {
            down += 1;
            covered += cuts(&mut sim.settle().unwrap());
            open += cuts(&mut settled(seed, bare));
        }
    }
    assert!(down > 3, "{down} were down");
    assert!(covered + 5 < open, "{covered} of {open}");
}

/// A region where belt 2, the one that ends at the pad, has two cuts or more, while belt 1 is
/// whole and keeps bringing the workshop what it needs.
fn cut_only_near_the_pad(seed: u64) -> Option<Settled> {
    let mut rules = settling_rules();
    // Pays for one cut.
    rules.settled.as_mut().unwrap().fortify = pays(3);
    rules.shields.start.clear();
    // Far from the pad, so that belt 2 is long enough for two cuts.
    let mut sim = rich_on(seed, rules);
    for order in [
        place("sulphur_drill", DRILL),
        place("powder_workshop", FAR_SHOP),
        lay(1, Some(2)),
        lay(2, None),
    ] {
        give(&mut sim, order);
    }
    while sim.outcome().is_none() {
        sim.advance();
    }
    let mut region = sim.settle().unwrap();
    let mut cuts = 0;
    // Fall after fall, too fast for any mending.
    for fall in 2..20 {
        let begins = region.step() + 1;
        region.expect_fall(fall, begins).unwrap();
        for event in region.advance_to(begins + FALL_STEPS) {
            let is_last = matches!(event.kind, SettledEventKind::BeltCut { belt: 2, .. });
            cuts += u32::from(is_last);
        }
        if region.cut_belts().contains(&1) {
            return None;
        }
        if cuts > 1 {
            return Some(region);
        }
    }
    None
}

#[test]
fn a_half_mended_belt_carries_nothing() {
    let mut region = (1..200).find_map(cut_only_near_the_pad).unwrap();
    // The cuts of belt 2 that are left after a mending, and the step of it.
    let mended = |events: Vec<SettledEvent>| {
        events.into_iter().find_map(|event| match event.kind {
            SettledEventKind::BeltMended { belt: 2, cuts, .. } => Some((event.step, cuts)),
            _ => None,
        })
    };
    let (_, cuts) = mended(region.advance_to(region.step() + 300)).unwrap();
    assert!(cuts > 0);
    let before = region.goods_on_pad("powder");
    region.advance_to(region.step() + 3000);
    assert_eq!(region.goods_on_pad("powder"), before);

    // Powder was waiting all the time: once the last cut is mended, ten come in as many seconds.
    for fall in 20..200 {
        let begins = region.step() + 1;
        region.expect_fall(fall, begins).unwrap();
        // One step before the mending.
        region.advance_to(begins + FALL_STEPS + 299);
        let before = region.goods_on_pad("powder");
        let (step, cuts) = mended(region.advance_to(region.step() + 1)).unwrap();
        region.advance_to(step + 110);
        let more = region.goods_on_pad("powder") - before;
        if cuts == 0 {
            assert!((10..=12).contains(&more), "{more}");
            return;
        }
        assert_eq!(more, 0);
    }
    panic!("never mended");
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
    rules.settled.as_mut().unwrap().fortify = pays(1);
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
    region.advance_to(now + 5000);
    for step in [u32::MAX, u32::MAX - 299, u32::MAX - 599, u32::MAX / 2 + 1] {
        assert_eq!(region.expect_fall(4, step), Err(FallRefused::TooLongAway));
    }
    let mut last = region.clone();
    last.expect_fall(4, u32::MAX / 2).unwrap();
    last.advance_to(u32::MAX);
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
    let mut with_kinds = rules.clone();
    with_kinds.shapes = shipped_with("shapes").shapes;
    with_kinds.weather = shipped_with("weather").weather;
    for rules in [rules, with_kinds] {
        let region = settled(1, rules);
        // With falls that grew, these would have thousands of pieces, or stop the test.
        for fall in u32::MAX - 9..=u32::MAX {
            let mut region = region.clone();
            let begins = region.step() + 10;
            region.expect_fall(fall, begins).unwrap();
            region.advance_to(begins + FALL_STEPS);
        }
    }
}

#[test]
fn a_saved_run_can_still_be_settled() {
    let sim = won(1, settling_rules());
    let (loaded, _) = Sim::load(&sim.save("test", Land::Flat)).unwrap();
    assert!(sim.settle().is_some());
    assert_eq!(loaded.settle(), sim.settle());
}

#[test]
fn slag_in_the_air_still_lands_when_the_next_fall_is_announced() {
    let mut cuts = 0;
    for seed in 1..=20 {
        let mut rules = settling_rules();
        rules.falls.first_zones = 8;
        rules.falls.first_slag = 20;
        rules.shields.start.clear();
        let mut late = settled(seed, rules);
        let mut early = late.clone();
        let begins = late.step() + 10;
        for region in [&mut late, &mut early] {
            region.expect_fall(2, begins).unwrap();
            region.advance_to(begins);
        }
        let next = begins + 5000;
        early.expect_fall(3, next).unwrap();
        let events = early.advance_to(begins + FALL_STEPS);
        assert_eq!(events, late.advance_to(begins + FALL_STEPS), "seed {seed}");
        late.expect_fall(3, next).unwrap();
        assert_eq!(early, late, "seed {seed}");
        cuts += events.iter().filter(|event| is_cut(event)).count();
    }
    assert!(cuts > 5, "{cuts}");
}

/// A fall brings metal for one cut, and there are three.
#[test]
fn a_belt_with_many_cuts_is_mended_over_several_falls() {
    let mut rules = settling_rules();
    rules.settled.as_mut().unwrap().fortify = pays(3);
    rules.shields.start.clear();
    let mut region = settled(1, rules);
    assert!(region.cut_belts().is_empty());
    let mut cuts = 0;
    let mut fall = 2;
    // Fall after fall, too fast for any mending.
    while cuts < 3 {
        assert!(fall < 100, "{cuts} cuts");
        let begins = region.step().max(2) + 1;
        region.expect_fall(fall, begins).unwrap();
        let events = region.advance_to(begins + FALL_STEPS);
        cuts += events.iter().filter(|event| is_cut(event)).count();
        fall += 1;
    }
    let mut paid = 0;
    let mut half_mended = false;
    while !region.cut_belts().is_empty() {
        assert!(fall < 100, "never mended");
        let mut in_this_fall = 0;
        let begins = region.step() + 10;
        region.expect_fall(fall, begins).unwrap();
        for event in region.advance_to(begins + 2900) {
            match event.kind {
                SettledEventKind::BeltCut { .. } => cuts += 1,
                SettledEventKind::BeltMended { metal, cuts, .. } => {
                    in_this_fall += metal;
                    half_mended |= cuts > 0;
                }
                SettledEventKind::GoodsSent { .. } | SettledEventKind::GoodsGrown { .. } => {}
            }
        }
        assert!(in_this_fall <= 2, "{in_this_fall}");
        paid += in_this_fall;
        fall += 1;
    }
    assert_eq!(paid, 2 * cuts as u32);
    assert!(half_mended);
}

#[test]
fn a_mended_line_brings_goods_again() {
    let mut rules = settling_rules();
    rules.chains.as_mut().unwrap().belts.cut_radius_per_size = 10_000;
    rules.shields.start.clear();
    rules.falls.first_zones = 1;
    rules.falls.first_slag = 1;
    let mut region = settled(1, rules);
    let begins = region.step() + 100;
    region.expect_fall(2, begins).unwrap();
    region.advance_to(begins + FALL_STEPS + 501);
    assert!(region.cut_belts().is_empty());
    let before = region.goods_on_pad("powder");
    region.advance_to(region.step() + 3000);
    // One every ten seconds, and what the drill and the workshop held while the belts were cut.
    let more = region.goods_on_pad("powder") - before;
    assert!((29..=60).contains(&more), "{more}");
}

#[test]
fn settling_finishes_and_repairs_what_the_player_left() {
    let mut rules = settling_rules();
    rules.phases.warning_seconds = 1;
    rules.phases.fall_seconds = 1;
    rules.phases.salvage_seconds = 1;
    rules.falls.blast_radius_per_size = MAP_SIZE;
    rules.shields.start.clear();
    let chains = rules.chains.as_mut().unwrap();
    chains.belts.cut_radius_per_size = 1;
    chains.belts.tiles_laid_per_second = 1;
    for kind in &mut chains.kinds {
        kind.building.damage_per_size = 100;
    }
    let mut sim = rich(rules);
    give(&mut sim, place("sulphur_drill", DRILL));
    give(&mut sim, place("powder_workshop", FAR_SHOP));
    while sim.snapshot().phase != Phase::Warning
        || sim.step() + 1 < sim.snapshot().phase_ends_at_step
    {
        sim.advance();
    }
    give(&mut sim, lay(1, Some(2)));
    give(&mut sim, lay(2, None));
    while sim.outcome().is_none() {
        sim.advance();
    }
    let snapshot = sim.snapshot();
    let buildings = snapshot.buildings.unwrap().placed;
    assert!(buildings.iter().all(|building| building.health == 0));
    let belts = snapshot.chains.unwrap().belts;
    assert_eq!(belts.len(), 2);
    assert!(belts.iter().any(|belt| belt.ready_at_step > sim.step()));

    let mut region = sim.settle().unwrap();
    region.advance_to(region.step() + 3000);
    let made = region.goods_on_pad("powder");
    assert!((27..=60).contains(&made), "{made}");
}

#[test]
fn a_lost_run_cannot_be_settled() {
    let mut rules = settling_rules();
    rules.falls.blast_radius_per_size = MAP_SIZE;
    rules.pad.health = 1;
    rules.shields.start.clear();
    let mut sim = whole_line_on(1, rules);
    while sim.outcome().is_none() {
        sim.advance();
    }
    assert_eq!(sim.outcome(), Some(Outcome::PadLost));
    assert_eq!(sim.settle(), None);
}

#[test]
fn a_region_settled_after_a_heavier_fall_keeps_getting_heavier_ones() {
    let mut growing = settling_rules();
    growing.falls.count = 2;
    growing.falls.extra_zones = 10;
    growing.falls.extra_slag = 20;
    growing.shields.start.clear();
    let mut steady = growing.clone();
    steady.falls.extra_zones = 0;
    steady.falls.extra_slag = 0;
    let cuts = |rules: Rules| -> usize {
        let in_one = |seed| {
            let mut region = settled(seed, rules.clone());
            // Mended after fall 3, so that fall 4 finds whole belts.
            let begins = region.step() + 10;
            region.expect_fall(3, begins).unwrap();
            region.advance_to(begins + 2900);
            region.expect_fall(4, begins + 3000).unwrap();
            let events = region.advance_to(begins + 3000 + FALL_STEPS);
            events.iter().filter(|event| is_cut(event)).count()
        };
        (1..=40).map(in_one).sum()
    };
    let (growing, steady) = (cuts(growing), cuts(steady));
    assert!(growing * 2 > steady * 3, "{growing} against {steady}");
}

/// The slag that heavy falls add is part of the last fall, and is not added again.
#[test]
fn a_region_settled_after_heavy_falls_keeps_getting_falls_like_the_last() {
    let mut growing = settling_rules();
    growing.falls.count = 2;
    growing.falls.extra_zones = 10;
    growing.falls.extra_slag = 20;
    let mut heavy = growing.clone();
    heavy.falls.extra_slag = 12;
    heavy.falls.heavy = Some(HeavySlag {
        from_fall: 2,
        extra_slag: 8,
    });
    let after = |rules: Rules| {
        let mut region = settled(1, rules);
        let begins = region.step() + 10;
        region.expect_fall(3, begins).unwrap();
        region.advance_to(begins + 2900)
    };
    let events = after(heavy);
    assert!(events.iter().any(is_cut));
    assert_eq!(events, after(growing));
}

/// Mending may be free. Then it goes on as long as there are cut belts, even at the end of all
/// steps that can be counted.
#[test]
fn free_mending_ends_with_time_and_can_be_saved() {
    let mut rules = settling_rules();
    let chains = rules.chains.as_mut().unwrap();
    chains.belts.cut_radius_per_size = 10_000;
    chains.belts.mend_metal = 0;
    rules.shields.start.clear();
    let settled_rules = rules.settled.as_mut().unwrap();
    settled_rules.fortify = pays(0);
    settled_rules.seconds_between_belts = 3600;
    let mut region = settled(1, rules);
    region.expect_fall(2, u32::MAX / 2).unwrap();
    let ends = u32::MAX / 2 + FALL_STEPS;
    for step in [ends, ends + 300, ends + 36_300, ends + 72_300] {
        region.advance_to(step);
        let (loaded, _) = Settled::load(&region.save("test", Land::Flat)).unwrap();
        assert_eq!(loaded, region);
    }
    assert!(region.cut_belts().is_empty());
    region.advance_to(u32::MAX);
}

/// A shower has more pieces than an ordinary fall, and both kinds have larger ones.
#[test]
fn a_region_with_showers_and_hammers_can_be_saved_before_each_fall() {
    let mut rules = settling_rules();
    let shapes = r#"{"kinds": ["shower", "hammer"], "shower_large_size": 4, "hammer_size": 4}"#;
    rules.shapes = Some(serde_json::from_str(shapes).unwrap());
    let mut region = settled(3, rules);
    for fall in 2..8 {
        let begins = region.step() + 1500;
        region.expect_fall(fall, begins).unwrap();
        let (loaded, _) = Settled::load(&region.save("test", Land::Flat)).unwrap();
        assert_eq!(loaded, region);
        region.advance_to(begins + FALL_STEPS);
    }
}

/// Falls every 1,500 steps, and what left the pad as each began: sent, and used up to grow.
fn leaves_the_pad(region: &mut Settled, falls: u32) -> Vec<(u32, u32)> {
    let mut all = Vec::new();
    for fall in 1..=falls {
        let begins = region.step() + 1500;
        region.expect_fall(fall, begins).unwrap();
        let (mut sent, mut grown) = (0, 0);
        for event in region.advance_to(begins) {
            match event.kind {
                SettledEventKind::GoodsSent { count, .. } => sent += count,
                SettledEventKind::GoodsGrown { count, .. } => grown += count,
                _ => {}
            }
        }
        all.push((sent, grown));
    }
    all
}

/// A region that slag never harms, with this much on its pad.
fn with_goods(goods: u32) -> Settled {
    let mut rules = settling_rules();
    rules.falls.near_pad_percent = 0;
    let chains = rules.chains.as_mut().unwrap();
    chains.belts.cut_radius_per_size = 1;
    chains.pad.holds = goods;
    let mut region = settled(1, rules);
    region.advance_to(region.step() + 10_000);
    assert_eq!(region.goods_on_pad("powder"), goods);
    region
}

#[test]
fn a_priority_counts_from_the_next_fall_on() {
    let mut region = with_goods(100);
    assert_eq!(region.priority(), Priority::Fortify);
    let begins = region.step() + 10;
    region.expect_fall(1, begins).unwrap();
    region.advance_to(begins);
    region.set_priority(Priority::Supply);
    assert_eq!(region.priority(), Priority::Supply);
    let sent = |priority| {
        let mut region = with_goods(100);
        region.set_priority(priority);
        leaves_the_pad(&mut region, 1)[0]
    };
    assert_eq!(sent(Priority::Supply), (15, 0));
    assert_eq!(sent(Priority::Grow), (5, 5));
    assert_eq!(sent(Priority::Fortify), (10, 0));
    // The fall that is on still has the metal of the old priority.
    let mut steady = region.clone();
    steady.set_priority(Priority::Fortify);
    let ends = begins + 1400;
    assert_eq!(region.advance_to(ends), steady.advance_to(ends));
    assert_eq!(leaves_the_pad(&mut region, 1), [(15, 0)]);
}

#[test]
fn growing_uses_only_goods_that_are_there_and_stops_at_its_limit() {
    // The lines bring at least 5 between two falls, so after ten there are 50.
    let mut region = with_goods(100);
    region.set_priority(Priority::Grow);
    assert_eq!(
        leaves_the_pad(&mut region, 11),
        [[(5, 5); 10].as_slice(), &[(5, 0)]].concat()
    );
    assert_eq!(region.growth_points(), 10);

    // A pad that holds 8 gives 3 to grow, and what is left of a point carries over.
    let mut region = with_goods(8);
    region.set_priority(Priority::Grow);
    let mut points = Vec::new();
    for _ in 0..4 {
        assert_eq!(leaves_the_pad(&mut region, 1), [(5, 3)]);
        points.push(region.growth_points());
    }
    assert_eq!(points, [0, 1, 1, 2]);

    let mut region = with_goods(4);
    region.set_priority(Priority::Grow);
    assert_eq!(leaves_the_pad(&mut region, 1), [(4, 0)]);
}

#[test]
fn only_fortify_saves_metal_and_any_priority_can_spend_it() {
    let mut region = with_goods(100);
    let mut saved = Vec::new();
    for _ in 0..5 {
        leaves_the_pad(&mut region, 1);
        saved.push(region.saved_metal());
    }
    // What the first fall left is there as the second begins.
    assert_eq!(saved, [0, 10, 20, 30, 30]);
    region.set_priority(Priority::Supply);
    leaves_the_pad(&mut region, 3);
    assert_eq!(region.saved_metal(), 30);
    let mut region = with_goods(100);
    region.set_priority(Priority::Grow);
    leaves_the_pad(&mut region, 3);
    assert_eq!(region.saved_metal(), 0);
}

#[test]
fn saved_metal_is_spent_after_that_of_the_fall() {
    let mut rules = settling_rules();
    // Every piece cuts both belts, at 2 metal each.
    rules.chains.as_mut().unwrap().belts.cut_radius_per_size = 10_000;
    rules.shields.start.clear();
    rules.falls.first_zones = 1;
    rules.falls.first_slag = 1;
    rules.settled.as_mut().unwrap().supply.metal_a_fall = 3;
    let mut region = settled(1, rules);
    let mut saved = Vec::new();
    for fall in 0..6 {
        if fall == 2 {
            region.set_priority(Priority::Supply);
        }
        leaves_the_pad(&mut region, 1);
        saved.push(region.saved_metal());
        // Long enough for all mending.
        region.advance_to(region.step() + 1400);
        assert!(region.cut_belts().is_empty(), "fall {fall}");
    }
    // Two falls each left 6 of 10. Then each fall costs 4 and brings 3.
    assert_eq!(saved, [0, 6, 12, 11, 10, 9]);
    assert_eq!(region.saved_metal(), 8);
}

#[test]
fn a_drill_goes_on_slowly_once_its_deposit_is_empty() {
    let mut rules = settling_rules();
    rules.falls.near_pad_percent = 0;
    let chains = rules.chains.as_mut().unwrap();
    chains.belts.cut_radius_per_size = 1;
    for deposit in &mut chains.deposits {
        deposit.holds = 100;
    }
    let mut stops = rules.clone();
    stops.settled.as_mut().unwrap().empty_deposit_percent = 0;
    let sim = won(1, rules);
    let mut region = sim.settle().unwrap();
    assert!(region.drills_on_empty().is_empty());
    region.advance_to(region.step() + 5000);
    assert_eq!(region.drills_on_empty(), [1]);
    // A drill digs one in 5 seconds, and now one in 20. Two make one powder.
    let before = region.goods_on_pad("powder");
    region.advance_to(region.step() + 8000);
    assert_eq!(region.goods_on_pad("powder"), before + 20);

    let mut dry = settled(1, stops);
    dry.advance_to(dry.step() + 5000);
    let before = dry.goods_on_pad("powder");
    dry.advance_to(dry.step() + 8000);
    assert_eq!(dry.goods_on_pad("powder"), before);
}

/// The deposit is empty before the region is settled, which stops the drill until then.
#[test]
fn settling_starts_a_drill_that_had_stopped() {
    let mut rules = settling_rules();
    rules.falls.near_pad_percent = 0;
    let chains = rules.chains.as_mut().unwrap();
    chains.belts.cut_radius_per_size = 1;
    for deposit in &mut chains.deposits {
        deposit.holds = 4;
    }
    let sim = won(1, rules);
    assert_eq!(sim.snapshot().chains.unwrap().deposits[0].left, 0);
    let mut region = sim.settle().unwrap();
    assert_eq!(region.drills_on_empty(), [1]);
    let before = region.goods_on_pad("powder");
    region.advance_to(region.step() + 8000);
    assert_eq!(region.goods_on_pad("powder"), before + 20);
}

#[test]
fn metal_is_saved_up_to_exactly_the_limit() {
    let mut rules = settling_rules();
    rules.falls.near_pad_percent = 0;
    // Not a part of the 30 that it saves.
    rules.settled.as_mut().unwrap().fortify.metal_a_fall = 9;
    rules.chains.as_mut().unwrap().belts.cut_radius_per_size = 1;
    let mut region = settled(1, rules);
    let mut saved = Vec::new();
    for _ in 0..6 {
        leaves_the_pad(&mut region, 1);
        saved.push(region.saved_metal());
    }
    assert_eq!(saved, [0, 9, 18, 27, 30, 30]);
}

#[test]
fn numbers_that_make_no_sense_are_refused() {
    type Change = fn(&mut SettledRules);
    let changes: [(&str, Change); 9] = [
        ("mending_waits_seconds", |r| r.mending_waits_seconds = 3601),
        ("seconds_between_belts", |r| r.seconds_between_belts = 0),
        ("goods_sent_a_fall", |r| r.goods_sent_a_fall = 10_001),
        ("empty_deposit_percent", |r| r.empty_deposit_percent = 101),
        ("goods_a_growth_point", |r| r.goods_a_growth_point = 0),
        ("most_growth_points", |r| r.most_growth_points = 10_001),
        ("goods_sent_percent", |r| r.supply.goods_sent_percent = 1001),
        ("goods_grown_percent", |r| {
            r.grow.goods_grown_percent = 1001;
        }),
        ("metal_saved", |r| r.fortify.metal_saved = 10_001),
    ];
    let accepted = changes.iter().filter(|(_, change)| {
        let mut rules = settling_rules();
        change(rules.settled.as_mut().unwrap());
        Sim::new(1, rules, Region::flat()).is_ok()
    });
    let accepted: Vec<_> = accepted.map(|(name, _)| name).collect();
    assert!(accepted.is_empty(), "{accepted:?}");

    for pick in 0..3 {
        let mut rules = settling_rules();
        let all = rules.settled.as_mut().unwrap();
        [&mut all.supply, &mut all.grow, &mut all.fortify][pick].metal_a_fall = 10_001;
        assert!(Sim::new(1, rules, Region::flat()).is_err(), "{pick}");
    }
}
