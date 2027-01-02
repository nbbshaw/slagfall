//! Roofbacks, whose roof keeps ground guns off the machines near them. Their numbers are the
//! shipped ones, unless a test changes them.

use std::collections::BTreeMap;

use super::enemy_kinds::{calm_with, kinds_of, only};
use super::fighters::rules_with_fighters;
use super::guns::{building, gun, gun_at, rules_with_guns};
use super::waves::{until, waves, with_fog_of_war};
use super::*;
use slagfall_sim::{
    EnemyKind, EnemyTarget, EnemyView, FighterEvent, FighterOrder, GunEvent, WaveEvent,
};

const ROOF: EnemyKind = EnemyKind::Roofback;

/// The wave of fall 7 is two marchers, a roofback and a last marcher.
/// The roofback is slower than the shipped one, so that marchers soon catch up with it.
fn rules_with_roofbacks() -> Rules {
    only(ROOF, |kind| kind.numbers.speed_per_second = 180)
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

/// How far each of these walks in the next step.
fn steps_of(sim: &mut Sim) -> BTreeMap<u32, f64> {
    let before = enemies(sim);
    sim.advance();
    let after = enemies(sim);
    let both = before
        .iter()
        .filter_map(|(id, one)| Some((*id, away(at(one), at(after.get(id)?)))));
    both.collect()
}

/// The wave of fall 7 is 11 marchers and a roofback in the middle.
#[test]
fn four_keep_apart_under_a_roof_and_the_others_walk_past() {
    let mut rules = rules_with_roofbacks();
    let wave = rules.waves.as_mut().unwrap();
    (wave.first_count, wave.extra_count) = (3, 5);
    kinds_of(&mut rules).points_percent = 20;
    let (mut sim, kinds) = calm_with(rules);
    let counts: Vec<u32> = kinds.iter().map(|one| one.count).collect();
    assert_eq!(counts, [11, 1]);
    until(&mut sim, |now| {
        now.waves.as_ref().unwrap().here.as_ref().unwrap().to_come == 0
    });
    let roof = enemies(&sim)
        .into_values()
        .find(|one| one.kind == ROOF)
        .unwrap();
    let (stay, pass): (Vec<u32>, Vec<u32>) = enemies(&sim)
        .into_keys()
        .filter(|id| *id > roof.id)
        .partition(|id| *id <= roof.id + 4);
    assert!(stay.len() == 4 && !pass.is_empty(), "{pass:?}");
    let (mut in_place, mut passing) = (0, 0);
    while !enemies(&sim)[&roof.id].at_pad {
        let now = enemies(&sim);
        let under: Vec<&EnemyView> = stay.iter().map(|id| &now[id]).collect();
        let mut ahead = &now[&roof.id];
        for one in under.iter().filter(|one| one.covered) {
            let gap = away(at(ahead), at(one));
            // Give or take the rounding.
            assert!(gap > 123.0, "{gap}");
            ahead = one;
        }
        // From the step in which the last one has its place, none is ever out of cover.
        let last = away(at(&now[&roof.id]), at(under[3]));
        if in_place > 0 || last < 503.0 {
            in_place += 1;
            assert!(under.iter().all(|one| one.covered), "{last}");
        }
        let steps = steps_of(&mut sim);
        for id in &pass {
            let after = enemies(&sim)[id].clone();
            if !after.at_pad {
                assert!(steps[id] > 25.0, "{}", steps[id]);
                passing += u32::from(after.covered);
            }
        }
    }
    assert!(in_place > 50 && passing > 5, "{in_place} {passing}");
    assert!(pass.iter().all(|id| enemies(&sim)[id].at_pad));
}

#[test]
fn those_ahead_of_a_roof_never_wait_for_it() {
    let mut rules = rules_with_roofbacks();
    kinds_of(&mut rules).roofback.as_mut().unwrap().gap_seconds = 1;
    let (mut sim, _) = calm_with(rules);
    until(&mut sim, |now| {
        let enemies = &now.waves.as_ref().unwrap().enemies;
        enemies.iter().any(|one| one.kind == ROOF)
    });
    let mut covered = 0;
    for _ in 0..30 {
        let ahead = enemies(&sim);
        let ahead = ahead.values().filter(|one| one.kind != ROOF && one.covered);
        let ahead: Vec<u32> = ahead.map(|one| one.id).collect();
        let roof = enemies(&sim).into_values().find(|one| one.kind == ROOF);
        let roof = roof.unwrap().id;
        let steps = steps_of(&mut sim);
        for id in ahead.iter().filter(|id| **id < roof) {
            covered += 1;
            assert!(steps[id] > 25.0, "{}", steps[id]);
        }
    }
    assert!(covered > 5, "{covered}");
}

/// Compared with the same run where everything is in view.
#[test]
fn what_is_covered_never_gives_a_hidden_roof_away() {
    let open = rules_with_roofbacks();
    let fog = with_fog_of_war(open.clone(), 4);
    let ((mut open, _), (mut fog, _)) = (calm_with(open), calm_with(fog));
    // A crew beside the way sees the roof go out of view before those behind it.
    let (x, y) = beside_the_way(&open, 2_500.0, 900.0);
    for sim in [&mut open, &mut fog] {
        give(sim, move_crew(1, x, y));
    }
    let (mut covered, mut hidden) = (0, 0);
    while waves(&open).here.is_some() && waves(&open).enemies.iter().any(|one| !one.at_pad)
        || waves(&open).here.is_some_and(|here| here.to_come > 0)
    {
        open.advance();
        fog.advance();
        let (all, seen) = (enemies(&open), enemies(&fog));
        hidden += u32::from(seen.len() < all.len());
        for (id, one) in &seen {
            assert_eq!((one.covered, at(one)), (all[id].covered, at(&all[id])));
            covered += u32::from(one.covered);
        }
        let has_roof = seen.values().any(|one| one.kind == ROOF);
        assert!(has_roof || seen.values().all(|one| !one.covered));
    }
    assert!(covered > 5 && hidden > 5, "{covered} {hidden}");
}

/// The marchers stand at the pad, in reach of the gun, as the roof comes past it.
#[test]
fn a_gun_leaves_a_near_roof_alone_while_it_can_hit_something_else() {
    let mut rules = rules_with_roofbacks();
    let with_guns = rules_with_guns();
    (rules.guns, rules.buildings) = (with_guns.guns, with_guns.buildings);
    kinds_of(&mut rules)
        .roofback
        .as_mut()
        .unwrap()
        .numbers
        .building_damage_per_second = 0;
    let marcher = &mut rules.waves.as_mut().unwrap().marcher;
    (marcher.building_damage_per_second, marcher.health) = (0, 2_000);
    rules.pad.health = 10_000;
    rules.crews.speed_per_second = MAP_SIZE;
    let mut sim = sim_with(1, rules);
    give(&mut sim, Order::Gather { crew: 1, pile: 1 });
    until(&mut sim, |now| (now.fall, now.phase) == (7, Phase::Calm));
    let spot = beside_the_way(&sim, 1_500.0, 500.0);
    let id = gun_at(&mut sim, spot);
    let place = building(&sim, id);
    let place = (place.x, place.y);
    let mut nearer = 0;
    until(&mut sim, |now| {
        let enemies = &now.waves.as_ref().unwrap().enemies;
        enemies.iter().any(|one| one.at_pad)
    });
    while !roof_and_last(&sim).is_some_and(|(roof, _)| roof.at_pad) {
        let before = enemies(&sim);
        for event in sim.advance() {
            let EventKind::Guns(GunEvent::GunFired { enemy, .. }) = event.kind else {
                continue;
            };
            let far = |one: &EnemyView| away(place, at(one));
            if before[&enemy].kind == ROOF {
                let mut open = before.values().filter(|one| one.id != enemy);
                assert!(open.all(|one| one.covered || far(one) > 1_990.0));
                continue;
            }
            let roof = before.values().find(|one| one.kind == ROOF);
            nearer += u32::from(roof.is_some_and(|roof| far(roof) < far(&before[&enemy])));
        }
    }
    assert!(nearer > 0);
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
    assert!(slow > 5 && fast > 10, "{slow} {fast}");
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
