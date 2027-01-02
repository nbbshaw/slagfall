//! Waves of several kinds of enemies. Their numbers here only tell them apart.

use std::collections::BTreeMap;

use super::fighters::rules_with_fighters;
use super::waves::{rules_with_waves, until, waves};
use super::*;
use slagfall_sim::{
    EnemyCount, EnemyKind, EnemyKindRules, EnemyKindsRules, EnemyTarget, Land, WaveEvent,
};

const PRICES: [(EnemyKind, u32); 4] = [
    (EnemyKind::Marcher, 2),
    (EnemyKind::Climber, 1),
    (EnemyKind::Roofback, 4),
    (EnemyKind::Lobber, 2),
];

/// The shipped file with everything in it switched on.
pub(super) fn all_on(name: &str) -> String {
    match name {
        "enemies" | "waves" => content(name).replace("\"on\": false", "\"on\": true"),
        _ => content(name),
    }
}

pub(super) fn kinds_of(rules: &mut Rules) -> &mut EnemyKindsRules {
    rules.enemies.as_mut().unwrap()
}

/// With as many marchers as the shipped waves, and 12 falls. Every kind comes in every wave.
fn rules_with_kinds() -> Rules {
    let mut rules = rules_with_shipped_kinds();
    let kinds = kinds_of(&mut rules);
    for kind in [&mut kinds.climber, &mut kinds.roofback, &mut kinds.lobber] {
        kind.as_mut().unwrap().comes_through_a_fall = true;
    }
    rules
}

fn rules_with_shipped_kinds() -> Rules {
    let mut rules = rules_with_waves();
    let shipped = Rules::from_files(all_on).unwrap();
    rules.enemies = shipped.enemies;
    let waves = rules.waves.as_mut().unwrap();
    (waves.first_count, waves.extra_count, waves.last_stand_extra) = (3, 1, 1);
    rules.falls.count = 12;
    // Or a long run is lost to slag.
    rules.pad.damage_per_size = 0;
    rules
}

pub(super) fn only(kind: EnemyKind, change: impl FnOnce(&mut EnemyKindRules)) -> Rules {
    let mut rules = rules_with_kinds();
    let kinds = kinds_of(&mut rules);
    let all = [
        (EnemyKind::Climber, &mut kinds.climber),
        (EnemyKind::Roofback, &mut kinds.roofback),
        (EnemyKind::Lobber, &mut kinds.lobber),
    ];
    for (one, rules) in all {
        rules.take_if(|_| one != kind);
    }
    let [climber, roofback, lobber] = [&mut kinds.climber, &mut kinds.roofback, &mut kinds.lobber];
    change(
        [climber, roofback, lobber]
            .into_iter()
            .flatten()
            .next()
            .unwrap(),
    );
    rules
}

/// What each fall of this run brings, and what it is made of.
fn forecasts(seed: u64, mut rules: Rules) -> BTreeMap<u32, (u32, Vec<EnemyCount>)> {
    // Hardly any arrive, or a long run would be lost to them.
    rules.waves.as_mut().unwrap().marcher.speed_per_second = 10;
    let mut sim = sim_with(seed, rules);
    let mut all = BTreeMap::new();
    while sim.outcome().is_none() {
        for event in sim.advance() {
            if let EventKind::Waves(WaveEvent::WaveForecast {
                fall, count, kinds, ..
            }) = event.kind
            {
                all.insert(fall, (count, kinds));
            }
        }
    }
    all
}

fn worth(kinds: &[EnemyCount]) -> u32 {
    let price = |kind| PRICES.iter().find(|(one, _)| *one == kind).unwrap().1;
    kinds.iter().map(|one| one.count * price(one.kind)).sum()
}

fn others(kinds: &[EnemyCount]) -> Vec<EnemyKind> {
    let kinds = kinds.iter().map(|one| one.kind);
    kinds.filter(|&kind| kind != EnemyKind::Marcher).collect()
}

fn all_events(mut sim: Sim) -> Vec<Event> {
    let mut events = Vec::new();
    while sim.outcome().is_none() {
        events.extend(sim.advance());
    }
    events
}

#[test]
fn while_every_kind_is_off_a_run_is_the_same_as_without_them() {
    let shipped = Rules::from_files(content).unwrap();
    assert_eq!(shipped.enemies, None);
    let without = rules_with_waves();
    let mut with = without.clone();
    with.enemies = Some(EnemyKindsRules {
        climber: None,
        roofback: None,
        lobber: None,
        ..rules_with_kinds().enemies.unwrap()
    });
    let (without, with) = (sim_with(3, without), sim_with(3, with));
    assert_eq!(all_events(with), all_events(without));
}

#[test]
fn a_switch_of_its_own_leaves_a_kind_out() {
    let on = |name: &str| match name {
        "enemies" => content(name).replacen("\"on\": false", "\"on\": true", 2),
        "waves" => content(name).replacen("\"on\": false", "\"on\": true", 1),
        _ => content(name),
    };
    let kinds = Rules::from_files(on).unwrap().enemies.unwrap();
    assert!(kinds.climber.is_some() && kinds.roofback.is_none() && kinds.lobber.is_none());
}

#[test]
fn each_new_kind_comes_with_marchers_alone_and_later_waves_mix() {
    let mut mixed = 0;
    let mut first = Vec::new();
    for seed in 1..=12 {
        let all = forecasts(seed, rules_with_kinds());
        let worths: Vec<u32> = [3, 5, 7, 9, 11, 12].map(|fall| worth(&all[&fall].1)).into();
        assert_eq!(worths, [0, 8, 10, 12, 14, 18], "seed {seed}");
        let mut known: Vec<EnemyKind> = Vec::new();
        for (fall, (count, kinds)) in &all {
            let (kinds, all) = (
                others(kinds),
                kinds.iter().map(|one| one.count).sum::<u32>(),
            );
            assert!(*fall == 3 && *count == 3 || all == *count, "seed {seed}");
            let new = kinds.iter().filter(|kind| !known.contains(kind)).count();
            assert!(
                new == 0 || kinds.len() == 1,
                "seed {seed}, fall {fall}: {kinds:?}"
            );
            assert_eq!(new, usize::from([5, 7, 9].contains(fall)), "seed {seed}");
            mixed += u32::from(kinds.len() > 1);
            known.extend(kinds);
        }
        first.push(known[0]);
    }
    assert!(mixed > 0);
    first.sort();
    first.dedup();
    assert_eq!(first.len(), 3, "the order changes with the seed");
}

#[test]
fn a_last_stand_brings_nothing_new_and_a_run_only_so_many_kinds() {
    let mut rules = rules_with_kinds();
    rules.falls.count = 5;
    for (_, kinds) in forecasts(1, rules).values() {
        assert!(kinds.is_empty(), "{kinds:?}");
    }
    let mut rules = rules_with_kinds();
    rules.falls.count = 8;
    let all = forecasts(1, rules);
    let met = [&all[&5], &all[&7]].map(|(_, kinds)| others(kinds)[0]);
    assert!(others(&all[&8].1).iter().all(|kind| met.contains(kind)));
    let mut rules = rules_with_kinds();
    kinds_of(&mut rules).most_in_a_run = 1;
    let all = forecasts(1, rules);
    assert!(
        [5, 7, 9, 11, 12]
            .iter()
            .all(|fall| others(&all[fall].1) == others(&all[&5].1))
    );
}

#[test]
fn climbers_never_march_through_a_fall() {
    use EnemyKind::{Climber, Lobber, Roofback};
    let mut firsts = Vec::new();
    let mut climbers_came = Vec::new();
    for seed in 1..=12 {
        let all = forecasts(seed, rules_with_shipped_kinds());
        let met = |fall: u32| others(&all[&fall].1);
        // Falls 5, 9 and 12 have theirs during the fall, and 7 and 11 in the calm.
        for fall in [5, 9, 12] {
            let kinds = met(fall);
            assert!(
                !kinds.is_empty() && !kinds.contains(&Climber),
                "seed {seed}"
            );
        }
        firsts.extend(met(5));
        climbers_came.extend([7, 11].into_iter().find(|&fall| met(fall) == [Climber]));
        let mut known = [met(5), met(7), met(9), met(11)].concat();
        known.sort();
        known.dedup();
        assert_eq!(known, [Climber, Roofback, Lobber], "seed {seed}");
    }
    assert!(firsts.contains(&Roofback) && firsts.contains(&Lobber));
    assert_eq!(
        climbers_came.len(),
        12,
        "each comes first with marchers alone"
    );
    assert!(climbers_came.contains(&7) && climbers_came.contains(&11));
    // Without a kind for the fall, all are marchers, and the wave is worth as much.
    let mut rules = rules_with_shipped_kinds();
    (kinds_of(&mut rules).roofback, kinds_of(&mut rules).lobber) = (None, None);
    let all = forecasts(1, rules);
    for (fall, count) in [(5, 4), (9, 6), (12, 9)] {
        assert_eq!(all[&fall], (count, vec![]), "fall {fall}");
    }
    assert_eq!(others(&all[&7].1), [Climber]);
}

#[test]
fn a_kind_takes_its_share_of_the_points() {
    // Falls 5 to 12 are worth 4, 5, 6, 7 and 9 marchers.
    let count = |kind, count| EnemyCount { kind, count };
    for (kind, expected) in [
        (EnemyKind::Climber, [(3, 2), (4, 2), (5, 2), (5, 4), (7, 4)]),
        (
            EnemyKind::Roofback,
            [(2, 1), (3, 1), (4, 1), (5, 1), (7, 1)],
        ),
        (EnemyKind::Lobber, [(3, 1), (4, 1), (5, 1), (5, 2), (7, 2)]),
    ] {
        let all = forecasts(1, only(kind, |_| {}));
        for (fall, (marchers, others)) in [5, 7, 9, 11, 12].into_iter().zip(expected) {
            let made_of = vec![count(EnemyKind::Marcher, marchers), count(kind, others)];
            assert_eq!(all[&fall], (marchers + others, made_of), "fall {fall}");
        }
    }
}

#[test]
fn there_are_never_more_than_the_most() {
    let mut rules = only(EnemyKind::Climber, |_| {});
    let waves = rules.waves.as_mut().unwrap();
    (waves.first_count, waves.most_enemies) = (5, 5);
    for (fall, (count, _)) in forecasts(1, rules) {
        assert_eq!(count, 5, "fall {fall}");
    }
}

/// The calm of fall 7, whose wave brings this kind, with what it is made of.
pub(super) fn calm_with(rules: Rules) -> (Sim, Vec<EnemyCount>) {
    let mut sim = sim_with(1, rules);
    until(&mut sim, |now| (now.fall, now.phase) == (7, Phase::Calm));
    let here = waves(&sim).here.unwrap();
    assert_eq!((here.count, here.to_come), (here.count, here.count));
    (sim, here.kinds)
}

#[test]
fn what_was_announced_sets_off_with_another_kind_in_the_middle() {
    let (mut sim, kinds) = calm_with(only(EnemyKind::Roofback, |_| {}));
    let events = until(&mut sim, |now| {
        now.waves.as_ref().unwrap().here.as_ref().unwrap().to_come == 0
    });
    let came: Vec<EnemyKind> = (events.iter())
        .filter_map(|event| match event.kind {
            EventKind::Waves(WaveEvent::EnemyAppeared { kind, .. }) => Some(kind),
            _ => None,
        })
        .collect();
    let (marcher, roofback) = (EnemyKind::Marcher, EnemyKind::Roofback);
    assert_eq!(came, [marcher, marcher, roofback, marcher]);
    let count = |kind, count| EnemyCount { kind, count };
    assert_eq!(kinds, [count(marcher, 3), count(roofback, 1)]);
    let seen = waves(&sim).enemies;
    assert_eq!(seen.iter().map(|one| one.kind).collect::<Vec<_>>(), came);
    assert_eq!(seen.iter().map(|one| one.max_health).max(), Some(200));
}

#[test]
fn a_pair_walks_together_with_a_gap_of_its_own() {
    let (mut sim, kinds) = calm_with(only(EnemyKind::Climber, |climber| {
        (climber.gap_seconds, climber.numbers.speed_per_second) = (1, 64);
    }));
    assert_eq!(
        kinds.iter().map(|one| one.count).collect::<Vec<_>>(),
        [4, 2]
    );
    let mut set_off = Vec::new();
    while waves(&sim).here.unwrap().to_come > 0 {
        let step = sim.step();
        for event in sim.advance() {
            if let EventKind::Waves(WaveEvent::EnemyAppeared { kind, .. }) = event.kind {
                set_off.push((kind, step));
            }
        }
    }
    let gaps: Vec<(EnemyKind, u32)> = (set_off.windows(2))
        .map(|two| (two[1].0, two[1].1 - two[0].1))
        .collect();
    let (marcher, climber) = (EnemyKind::Marcher, EnemyKind::Climber);
    let usual = rules_with_kinds().waves.unwrap().gap_seconds * 10;
    assert_ne!(usual, 10);
    let order = [marcher, climber, climber, marcher, marcher];
    assert_eq!(
        gaps,
        order.map(|kind| (kind, if kind == climber { 10 } else { usual }))
    );
}

#[test]
fn each_kind_has_numbers_of_its_own() {
    let rules = only(EnemyKind::Lobber, |lobber| {
        let numbers = &mut lobber.numbers;
        (numbers.speed_per_second, numbers.pad_damage_per_second) = (600, 7);
        (numbers.health, numbers.damage_per_size) = (35, 0);
    });
    let (mut sim, _) = calm_with(rules);
    let view = waves(&sim).kinds;
    assert_eq!((view.len(), view[0].kind), (1, EnemyKind::Lobber));
    assert_eq!((view[0].speed_per_second, view[0].max_health), (600, 35));
    let events = until(&mut sim, |now| {
        let enemies = &now.waves.as_ref().unwrap().enemies;
        enemies.iter().filter(|one| one.at_pad).count() == 2
    });
    let lobber = waves(&sim)
        .enemies
        .into_iter()
        .find(|one| one.kind == EnemyKind::Lobber);
    let lobber = lobber.unwrap();
    assert!(lobber.at_pad, "it overtook all but the first");
    let hits = |id: u32, events: &[Event]| -> Vec<u32> {
        let hit = |event: &Event| match event.kind {
            EventKind::Waves(WaveEvent::EnemyHitPad { enemy, damage, .. }) if enemy == id => {
                Some(damage)
            }
            _ => None,
        };
        events.iter().filter_map(hit).collect()
    };
    let more = run(&mut sim, 10);
    assert_eq!(hits(lobber.id, &more), [7]);
    let first = waves(&sim).enemies[0].clone();
    assert_eq!(first.kind, EnemyKind::Marcher);
    assert!(
        hits(first.id, &[events, more].concat())
            .iter()
            .all(|&damage| damage == 1)
    );
}

/// How often climbers that ignore these hit a fighter and a crew that stand in the way.
fn after_passing(ignores: &[EnemyTarget]) -> (u32, u32) {
    let mut rules = only(EnemyKind::Climber, |climber| {
        climber.ignores = ignores.into();
        climber.climb_seconds = None;
    });
    rules.fighters = rules_with_fighters().fighters;
    let fighters = rules.fighters.as_mut().unwrap();
    (fighters.damage_per_second, fighters.goes_home_under) = (0, 0);
    fighters.health = 10_000;
    let (mut sim, _) = calm_with(rules);
    let pad = sim.snapshot().pad;
    let route = waves(&sim).here.unwrap().route;
    let from = &route[route.len() - 2];
    let (dx, dy) = (f64::from(from.x - pad.x), f64::from(from.y - pad.y));
    let part = 1500.0 / dx.hypot(dy);
    let at = |from: i32, way: f64| from + (way * part) as i32;
    let (x, y) = (at(pad.x, dx), at(pad.y, dy));
    give(&mut sim, move_crew(1, x, y));
    give(
        &mut sim,
        Order::Fighters(slagfall_sim::FighterOrder::SendFighters {
            fighters: vec![1],
            x,
            y,
        }),
    );
    let events = run(&mut sim, 500);
    let climbers: Vec<u32> = (waves(&sim).enemies.iter())
        .filter(|one| one.kind == EnemyKind::Climber)
        .map(|one| one.id)
        .collect();
    assert_eq!(climbers.len(), 2);
    let by_climbers = |event: &&Event| match &event.kind {
        EventKind::Fighters(slagfall_sim::FighterEvent::EnemyHitFighter { enemy, .. })
        | EventKind::Waves(WaveEvent::EnemyHitCrew { enemy, .. }) => climbers.contains(enemy),
        _ => false,
    };
    let (fighter, crew): (Vec<&Event>, Vec<&Event>) = (events.iter().filter(by_climbers))
        .partition(|event| matches!(event.kind, EventKind::Fighters(_)));
    (fighter.len() as u32, crew.len() as u32)
}

#[test]
fn a_kind_passes_what_it_ignores() {
    let (fighter, crew) = after_passing(&[]);
    assert!(fighter > 0 && crew == 0, "{fighter} {crew}");
    let (fighter, crew) = after_passing(&[EnemyTarget::Fighter]);
    assert!(fighter == 0 && crew > 0, "{fighter} {crew}");
    assert_eq!(
        after_passing(&[EnemyTarget::Fighter, EnemyTarget::Crew]),
        (0, 0)
    );
}

#[test]
fn a_run_with_several_kinds_goes_on_the_same_after_loading() {
    let mut sim = sim_with(2, rules_with_kinds());
    let mut seen = Vec::new();
    while sim.outcome().is_none() {
        if sim.step().is_multiple_of(97) {
            let (mut loaded, _) = Sim::load(&sim.save("run", Land::Flat)).unwrap();
            assert_eq!(loaded.snapshot(), sim.snapshot());
            for _ in 0..40 {
                assert_eq!(loaded.advance(), sim.advance());
            }
            assert_eq!(loaded.snapshot(), sim.snapshot());
            seen.extend(waves(&sim).enemies.iter().map(|one| one.kind));
        } else {
            sim.advance();
        }
    }
    seen.sort();
    seen.dedup();
    assert_eq!(seen.len(), 4);
}

#[test]
fn rules_that_make_no_sense_are_refused() {
    let refused = |change: &dyn Fn(&mut Rules)| {
        let mut rules = rules_with_kinds();
        change(&mut rules);
        Sim::new(1, rules, Region::flat()).expect_err("refused")
    };
    let climber = |rules: &mut Rules, points| {
        kinds_of(rules).climber.as_mut().unwrap().points = points;
    };
    // The second wave is worth 4 marchers, or 2 once the factory is gone.
    for (text, change) in [
        ("waves.json must be on", &|rules: &mut Rules| {
            rules.waves = None as Option<_>
        }),
        ("points_percent", &|rules| {
            kinds_of(rules).points_percent = 0
        }),
        ("most_in_a_run", &|rules| kinds_of(rules).most_in_a_run = 0),
        ("Climber: points", &|rules| climber(rules, 0)),
        ("Climber: points", &|rules| climber(rules, 3)),
        ("Climber: points", &|rules| climber(rules, u32::MAX)),
        ("Climber: gap_seconds", &|rules| {
            kinds_of(rules).climber.as_mut().unwrap().gap_seconds = 0;
        }),
        ("Lobber: health", &|rules| {
            kinds_of(rules).lobber.as_mut().unwrap().numbers.health = 0;
        }),
        ("Climber: climb_seconds", &|rules| {
            kinds_of(rules).climber.as_mut().unwrap().climb_seconds = Some(0);
        }),
        ("Climber: it must ignore the wall", &|rules| {
            kinds_of(rules).climber.as_mut().unwrap().ignores.clear();
        }),
        ("Roofback: roof reach", &|rules| {
            let roofback = kinds_of(rules).roofback.as_mut().unwrap();
            roofback.roof.as_mut().unwrap().reach = 0;
        }),
        ("Roofback: gun_damage_percent", &|rules| {
            let roofback = kinds_of(rules).roofback.as_mut().unwrap();
            roofback.roof.as_mut().unwrap().gun_damage_percent = 101;
        }),
        ("Roofback: roof keeps_apart", &|rules| {
            let roofback = kinds_of(rules).roofback.as_mut().unwrap();
            roofback.roof.as_mut().unwrap().keeps_apart = 513;
        }),
    ] as [(&str, &dyn Fn(&mut Rules)); 13]
    {
        let why = refused(change);
        assert!(
            why.starts_with("enemies.json: ") && why.contains(text),
            "{why}"
        );
    }
    // What is wrong with the waves is told first.
    let why = refused(&|rules| rules.waves.as_mut().unwrap().first_count = u32::MAX);
    assert!(why.starts_with("waves.json: first_count"), "{why}");
}
