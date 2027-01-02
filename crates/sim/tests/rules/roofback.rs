//! Roofbacks, whose roof keeps ground guns off the machines near them. Their numbers are the
//! shipped ones, unless a test changes them.

use std::collections::BTreeMap;

use super::enemy_kinds::{calm_with, kinds_of, only};
use super::fighters::rules_with_fighters;
use super::guns::{building, gun, gun_at, rules_with_guns};
use super::waves::{until, waves};
use super::*;
use slagfall_sim::{
    EnemyKind, EnemyTarget, EnemyView, FighterEvent, FighterOrder, GunEvent, WaveEvent,
};

const ROOF: EnemyKind = EnemyKind::Roofback;

/// The wave of fall 7 is two marchers, a roofback and a last marcher.
fn rules_with_roofbacks() -> Rules {
    only(ROOF, |_| {})
}

fn away(one: (i32, i32), other: (i32, i32)) -> f64 {
    f64::from(one.0 - other.0).hypot(f64::from(one.1 - other.1))
}

fn at(enemy: &EnemyView) -> (i32, i32) {
    (enemy.x, enemy.y)
}

/// By id.
fn enemies(sim: &Sim) -> BTreeMap<u32, EnemyView> {
    let all = waves(sim).enemies.into_iter();
    all.map(|one| (one.id, one)).collect()
}

/// The roofback, and the marcher that sets off after it.
fn roof_and_last(sim: &Sim) -> Option<(EnemyView, EnemyView)> {
    let all = enemies(sim);
    let roof = all.values().find(|one| one.kind == ROOF)?;
    Some((roof.clone(), all.get(&(roof.id + 1))?.clone()))
}

/// The point of the way that is this far from the middle of the outpost, and this far beside it.
fn beside_the_way(sim: &Sim, far: f64, aside: f64) -> (i32, i32) {
    let pad = sim.snapshot().pad;
    let route = waves(sim).here.unwrap().route;
    let from = &route[route.len() - 2];
    let (dx, dy) = (f64::from(from.x - pad.x), f64::from(from.y - pad.y));
    let long = dx.hypot(dy);
    let (x, y) = (dx * far - dy * aside, dy * far + dx * aside);
    (pad.x + (x / long) as i32, pad.y + (y / long) as i32)
}

#[test]
fn machines_behind_a_roof_walk_at_its_speed_and_those_ahead_do_not() {
    let (mut sim, _) = calm_with(rules_with_roofbacks());
    until(&mut sim, |now| {
        now.waves.as_ref().unwrap().here.as_ref().unwrap().to_come == 0
    });
    let before = enemies(&sim);
    run(&mut sim, 20);
    let after = enemies(&sim);
    let walked: Vec<i32> = before
        .iter()
        .map(|(id, one)| away(at(one), at(&after[id])).round() as i32)
        .collect();
    // Two seconds of 288 and 180 on a straight line, give or take the rounding.
    for (walked, expected) in walked.iter().zip([576, 576, 360, 360]) {
        assert!((walked - expected).abs() <= 2, "{walked} {expected}");
    }
    let covered: Vec<bool> = after.values().map(|one| one.covered).collect();
    assert_eq!(covered, [false, false, false, true]);
}

#[test]
fn a_gun_leaves_what_is_covered_alone_and_its_shots_bounce_off_the_roof() {
    let mut rules = rules_with_roofbacks();
    let with_guns = rules_with_guns();
    (rules.guns, rules.buildings) = (with_guns.guns, with_guns.buildings);
    // Nobody breaks the gun.
    let roofback = kinds_of(&mut rules).roofback.as_mut().unwrap();
    roofback.numbers.building_damage_per_second = 0;
    let marcher = &mut rules.waves.as_mut().unwrap().marcher;
    marcher.building_damage_per_second = 0;
    rules.crews.speed_per_second = MAP_SIZE;
    let mut sim = sim_with(1, rules);
    give(&mut sim, Order::Gather { crew: 1, pile: 1 });
    until(&mut sim, |now| (now.fall, now.phase) == (7, Phase::Calm));
    let spot = beside_the_way(&sim, 1_500.0, 500.0);
    let id = gun_at(&mut sim, spot);
    let gun_stands = building(&sim, id);
    let (mut bounced, mut full, mut at_pad) = (0, 0, 0);
    let mut aims_at_roof = false;
    let mut dropped = Vec::new();
    while waves(&sim).here.is_some() {
        let before = enemies(&sim);
        let events = sim.advance();
        for (place, event) in events.iter().enumerate() {
            if let EventKind::Waves(WaveEvent::RoofDropped { enemy, .. }) = event.kind {
                let EventKind::Waves(WaveEvent::EnemyReachedPad { enemy: one, .. }) =
                    events[place - 1].kind
                else {
                    panic!("{events:?}");
                };
                assert_eq!((enemy, before[&enemy].kind), (one, ROOF));
                dropped.push(enemy);
            }
            let EventKind::Guns(GunEvent::GunFired { enemy, damage, .. }) = event.kind else {
                continue;
            };
            let target = &before[&enemy];
            if target.kind == ROOF && target.at_pad {
                assert_eq!(damage, 20.min(target.health));
                at_pad += 1;
                continue;
            }
            if target.kind != ROOF {
                assert!(!target.covered);
                assert_eq!(damage, 20.min(target.health));
                full += 1;
                continue;
            }
            assert_eq!(damage, 6.min(target.health));
            let EventKind::Waves(WaveEvent::ShotBounced {
                enemy, building, ..
            }) = events[place + 1].kind
            else {
                panic!("{events:?}");
            };
            assert_eq!((enemy, building), (target.id, id));
            bounced += 1;
            // Nothing that it could hurt more was in reach.
            let open = before.values().filter(|one| {
                let far = away(at(one), (gun_stands.x, gun_stands.y));
                one.kind != ROOF && !one.covered && one.health > 0 && far < 1_990.0
            });
            let open: Vec<&EnemyView> = open.collect();
            let wrecked = |one: &&EnemyView| !enemies(&sim).contains_key(&one.id);
            assert!(open.iter().all(wrecked), "{open:?}");
        }
        let roof = enemies(&sim).into_values().find(|one| one.kind == ROOF);
        aims_at_roof |= roof.is_some_and(|roof| gun(&sim, id).target == Some(roof.id));
    }
    assert!(
        bounced > 5 && full > 5 && at_pad > 0 && aims_at_roof,
        "{bounced} {full} {at_pad} {aims_at_roof}"
    );
    assert_eq!(dropped.len(), 1);
}

/// A guard rig that only the roofback stops for, because it reaches further.
#[test]
fn a_roof_that_is_held_up_holds_up_nobody_else() {
    let mut rules = rules_with_roofbacks();
    rules.fighters = rules_with_fighters().fighters;
    let fighters = rules.fighters.as_mut().unwrap();
    (fighters.damage_per_second, fighters.goes_home_under) = (0, 0);
    fighters.health = 10_000;
    let roofback = kinds_of(&mut rules).roofback.as_mut().unwrap();
    roofback.numbers.reach = 1_200;
    let (mut sim, _) = calm_with(rules);
    let (x, y) = beside_the_way(&sim, 2_500.0, 900.0);
    let order = FighterOrder::SendFighters {
        fighters: vec![1],
        x,
        y,
    };
    give(&mut sim, Order::Fighters(order));
    let passed = |sim: &Sim| roof_and_last(sim).is_some_and(|(_, last)| last.at_pad);
    let (mut slow, mut fast) = (0, 0);
    while !passed(&sim) {
        let before = roof_and_last(&sim);
        sim.advance();
        let Some(((roof, last), (roof_now, last_now))) = before.zip(roof_and_last(&sim)) else {
            continue;
        };
        if at(&roof) != at(&roof_now) || last_now.at_pad {
            continue;
        }
        // The roof stands still. The other never does, and is fast again once it is past.
        let step = away(at(&last), at(&last_now));
        assert!(step > 15.0, "{step}");
        slow += u32::from(step < 20.0);
        fast += u32::from(step > 27.0);
    }
    assert!(slow > 10 && fast > 10, "{slow} {fast}");
}

#[test]
fn guard_rigs_and_crews_hit_what_a_roof_covers() {
    let mut rules = rules_with_roofbacks();
    rules.fighters = rules_with_fighters().fighters;
    let fighters = rules.fighters.as_mut().unwrap();
    (fighters.damage_per_second, fighters.goes_home_under) = (1, 0);
    fighters.health = 10_000;
    // It walks past the rig and the crew, and the marcher behind it stops for them.
    let roofback = kinds_of(&mut rules).roofback.as_mut().unwrap();
    roofback.ignores = vec![EnemyTarget::Fighter, EnemyTarget::Crew];
    // That one comes close, so that it is the nearest while the roof is still over it.
    rules.waves.as_mut().unwrap().marcher.reach = 100;
    let (mut sim, _) = calm_with(rules);
    let (x, y) = beside_the_way(&sim, 1_500.0, 0.0);
    give(&mut sim, move_crew(1, x, y));
    let order = FighterOrder::SendFighters {
        fighters: vec![1],
        x,
        y,
    };
    // Once all but the roofback and the one behind it are past.
    until(&mut sim, |now| {
        let enemies = &now.waves.as_ref().unwrap().enemies;
        enemies.iter().filter(|one| one.at_pad).count() == 2
    });
    give(&mut sim, Order::Fighters(order));
    let (mut by_rig, mut by_crew) = (0, 0);
    for _ in 0..600 {
        let before = enemies(&sim);
        for event in sim.advance() {
            match event.kind {
                EventKind::Fighters(FighterEvent::FighterFired { enemy, .. }) => {
                    by_rig += u32::from(before[&enemy].covered);
                }
                EventKind::Waves(WaveEvent::EnemyHurt {
                    enemy,
                    crew: Some(_),
                    ..
                }) => by_crew += u32::from(before[&enemy].covered),
                _ => {}
            }
        }
    }
    assert!(by_rig > 0 && by_crew > 0, "{by_rig} {by_crew}");
}

/// The marcher behind it stops at the pad too, where the roof would be over both.
#[test]
fn a_roof_at_the_outpost_covers_nobody() {
    let (mut sim, _) = calm_with(rules_with_roofbacks());
    let mut covered = 0;
    until(&mut sim, |now| {
        let enemies = &now.waves.as_ref().unwrap().enemies;
        enemies.iter().any(|one| one.kind == ROOF && one.at_pad)
    });
    while !roof_and_last(&sim).unwrap().1.at_pad {
        covered += u32::from(enemies(&sim).values().any(|one| one.covered));
        sim.advance();
    }
    covered += u32::from(enemies(&sim).values().any(|one| one.covered));
    assert_eq!(covered, 0);
}
