//! Climbers, which get over walls. Their numbers are the shipped ones, unless a test changes them.

use std::collections::BTreeSet;

use super::enemy_kinds::only;
use super::fighters::rules_with_fighters;
use super::waves::{rules_with_walls, until, wall, wall_events, waves};
use super::*;
use slagfall_sim::{EnemyKind, EnemyView, FighterEvent, FighterOrder, Land, WallOrder, WaveEvent};

const CLIMB: u32 = STEPS_PER_SECOND;

/// Walls, and a wave of fall 5 with a pair of climbers behind two marchers and two more after them.
pub(super) fn rules_with_climbers() -> Rules {
    let mut rules = only(EnemyKind::Climber, |_| {});
    let with_walls = rules_with_walls();
    (rules.walls, rules.crews) = (with_walls.walls, with_walls.crews);
    rules.walls.as_mut().unwrap().crumbles = 0;
    // So that the second wave comes in the calm too.
    rules.waves.as_mut().unwrap().through_a_fall_every = 0;
    rules
}

/// The calm of the first wave with climbers, with a wall on the side where it comes.
pub(super) fn calm_behind_a_wall(rules: Rules) -> (Sim, u32) {
    calm_of_fall_behind_a_wall(5, rules)
}

fn calm_of_fall_behind_a_wall(fall: u32, rules: Rules) -> (Sim, u32) {
    let mut sim = sim_with(1, rules);
    give(&mut sim, Order::Gather { crew: 1, pile: 1 });
    until(&mut sim, |now| (now.fall, now.phase) == (fall, Phase::Calm));
    let (pad, route) = (sim.snapshot().pad, waves(&sim).here.unwrap().route);
    let from = &route[route.len() - 2];
    let angle = f64::from(from.y - pad.y).atan2(f64::from(from.x - pad.x));
    let side = (angle / std::f64::consts::FRAC_PI_4).round() as i32;
    let side = side.rem_euclid(8) as u32;
    let order = Order::Walls(WallOrder::RaiseWall { crew: 1, side });
    give(&mut sim, order);
    until(&mut sim, |now| {
        now.walls.as_ref().unwrap().sides[side as usize].health == 60
    });
    (sim, side)
}

pub(super) fn climbers(sim: &Sim) -> Vec<EnemyView> {
    let enemies = waves(sim).enemies.into_iter();
    enemies
        .filter(|one| one.kind == EnemyKind::Climber)
        .collect()
}

pub(super) fn climbs(events: &[Event]) -> Vec<(u32, u32, u32)> {
    let only = events.iter().filter_map(|event| match event.kind {
        EventKind::Waves(WaveEvent::EnemyClimbs { enemy, side, .. }) => {
            Some((event.step, enemy, side))
        }
        _ => None,
    });
    only.collect()
}

/// Until the first climber is on the wall.
pub(super) fn until_on_the_wall(sim: &mut Sim) -> Vec<Event> {
    until(sim, |now| {
        let enemies = &now.waves.as_ref().unwrap().enemies;
        enemies.iter().any(|one| one.on_wall.is_some())
    })
}

#[test]
fn a_climber_stands_on_a_wall_for_a_second_and_goes_on() {
    let (mut sim, side) = calm_behind_a_wall(rules_with_climbers());
    let events = until_on_the_wall(&mut sim);
    let on_top = climbers(&sim)[0].clone();
    assert_eq!((on_top.on_wall, on_top.at_wall), (Some(side), None));
    let told = climbs(&events);
    assert_eq!((told.len(), told[0].1, told[0].2), (1, on_top.id, side));
    // The step in which it got there is the first of them.
    let mut more = Vec::new();
    for _ in 1..CLIMB {
        more.extend(sim.advance());
        assert_eq!(climbers(&sim)[0], on_top);
    }
    more.extend(sim.advance());
    let after = climbers(&sim)[0].clone();
    assert_eq!(after.on_wall, None);
    assert_ne!((after.x, after.y), (on_top.x, on_top.y));
    more.extend(until(&mut sim, |now| {
        let enemies = &now.waves.as_ref().unwrap().enemies;
        let climbers = enemies.iter().filter(|one| one.kind == EnemyKind::Climber);
        climbers.filter(|one| one.at_pad).count() == 2
    }));
    // The other of the pair climbs too, and nobody climbs twice.
    let second: Vec<u32> = climbs(&more).iter().map(|one| one.1).collect();
    assert_eq!(second, [climbers(&sim)[1].id]);
}

#[test]
fn climbers_leave_the_wall_alone_and_marchers_do_not() {
    let (mut sim, side) = calm_behind_a_wall(rules_with_climbers());
    let events = run(&mut sim, 600);
    let strikes: BTreeSet<u32> = (wall_events(&events).iter())
        .filter_map(|event| match event {
            WallEvent::WallStruck { enemy, .. } => Some(*enemy),
            _ => None,
        })
        .collect();
    assert!(!strikes.is_empty());
    let pair: BTreeSet<u32> = climbs(&events).iter().map(|one| one.1).collect();
    assert_eq!(pair.len(), 2);
    assert!(strikes.is_disjoint(&pair), "{strikes:?} {pair:?}");
    assert!(wall(&sim, side).health < 60);
}

#[test]
fn without_a_wall_in_the_way_nobody_climbs() {
    let (mut sim, _) = calm_behind_a_wall(rules_with_climbers());
    let (mut open, _) = {
        let mut rules = rules_with_climbers();
        // So close that the outpost is reached first.
        rules.walls.as_mut().unwrap().distance = 300;
        calm_behind_a_wall(rules)
    };
    let arrives = |sim: &mut Sim| {
        let events = until(sim, |now| {
            let enemies = &now.waves.as_ref().unwrap().enemies;
            (enemies.iter()).any(|one| one.at_pad && one.kind == EnemyKind::Climber)
        });
        (climbs(&events).len(), sim.step())
    };
    let (climbed, late) = arrives(&mut sim);
    let (never, early) = arrives(&mut open);
    assert_eq!((climbed > 0, never, late), (true, 0, early + CLIMB));
}

#[test]
fn a_climber_goes_on_at_once_when_the_wall_falls_under_it() {
    let mut rules = rules_with_climbers();
    let waves = rules.waves.as_mut().unwrap();
    // The marchers are there first, and break it in one blow while the climber is on it.
    waves.marcher.wall_damage_per_second = 60;
    let climber = super::enemy_kinds::kinds_of(&mut rules).climber.as_mut();
    climber.unwrap().climb_seconds = Some(30);
    let (mut sim, side) = calm_behind_a_wall(rules);
    until_on_the_wall(&mut sim);
    let id = climbers(&sim)[0].id;
    until(&mut sim, |now| {
        now.walls.as_ref().unwrap().sides[side as usize].health == 0
    });
    let before = climbers(&sim).into_iter().find(|one| one.id == id).unwrap();
    assert_eq!(before.on_wall, None);
    sim.advance();
    let after = climbers(&sim).into_iter().find(|one| one.id == id).unwrap();
    assert_ne!((before.x, before.y), (after.x, after.y));
}

/// A roof holds its steps down to less than what it looks ahead for a wall.
#[test]
fn a_climber_behind_a_roof_climbs_a_wall_once() {
    let mut rules = rules_with_climbers();
    let with_roofs = only(EnemyKind::Roofback, |_| {}).enemies.unwrap();
    let kinds = rules.enemies.as_mut().unwrap();
    kinds.roofback = with_roofs.roofback;
    kinds.points_percent = 60;
    // The roof stops at the wall, and is still over them after their second on top.
    kinds.roofback.as_mut().unwrap().numbers.health = 10_000;
    rules.walls.as_mut().unwrap().distance = 2_048;
    // Each wave before this one is beaten at the pad.
    rules.pad.health = 10_000;
    let wave = rules.waves.as_mut().unwrap();
    (wave.first_count, wave.extra_count) = (3, 3);
    (wave.idle_crews_defend, wave.crew_hits_for_per_second) = (true, 1_000);
    // The first wave that mixes kinds.
    let (mut sim, _) = calm_of_fall_behind_a_wall(9, rules);
    let (mut told, mut under_a_roof) = (Vec::new(), 0);
    while sim.snapshot().phase == Phase::Calm {
        let events = sim.advance();
        let now = climbers(&sim);
        for (_, id, _) in climbs(&events) {
            told.push(id);
            under_a_roof += u32::from(now.iter().any(|one| one.id == id && one.covered));
        }
    }
    let once: BTreeSet<u32> = told.iter().copied().collect();
    assert_eq!(once.len(), told.len(), "{told:?}");
    assert!(under_a_roof > 0, "{told:?}");
}

/// A wall doesn't protect a guard rig from it, and the rig holds it on top.
#[test]
fn a_guard_rig_behind_the_wall_holds_a_climber_on_top() {
    let mut rules = rules_with_climbers();
    rules.fighters = rules_with_fighters().fighters;
    let fighters = rules.fighters.as_mut().unwrap();
    (fighters.damage_per_second, fighters.goes_home_under) = (0, 0);
    fighters.health = 10_000;
    // So that it gets there while a climber stands on top.
    fighters.speed_per_second = 10_000;
    let (mut sim, side) = calm_behind_a_wall(rules);
    let (pad, wall) = (sim.snapshot().pad, wall(&sim, side));
    let send = |sim: &mut Sim, tenths: i32| {
        let order = FighterOrder::SendFighters {
            fighters: vec![1],
            x: pad.x + (wall.x - pad.x) * tenths / 10,
            y: pad.y + (wall.y - pad.y) * tenths / 10,
        };
        give(sim, Order::Fighters(order));
    };
    until_on_the_wall(&mut sim);
    let on_top = climbers(&sim)[0].id;
    let stands = |sim: &Sim| {
        let all = climbers(sim);
        all.iter().find(|one| one.id == on_top).unwrap().on_wall == Some(side)
    };
    // Just inside the wall.
    send(&mut sim, 9);
    let mut events = Vec::new();
    for _ in 0..10 * CLIMB {
        events.extend(sim.advance());
        assert!(stands(&sim));
    }
    let hits = |event: &Event| match &event.kind {
        EventKind::Fighters(FighterEvent::EnemyHitFighter { enemy, .. }) => *enemy == on_top,
        _ => false,
    };
    assert!(events.iter().any(hits));
    // Its time on top stood still, and goes on once the rig is away.
    send(&mut sim, 0);
    let mut left = 0;
    while stands(&sim) {
        sim.advance();
        left += 1;
    }
    assert!((2..=CLIMB).contains(&left), "{left} steps");
}

#[test]
fn a_climber_on_a_wall_is_saved() {
    let (mut sim, _) = calm_behind_a_wall(rules_with_climbers());
    until_on_the_wall(&mut sim);
    run(&mut sim, 3);
    let (mut loaded, _) = Sim::load(&sim.save("run", Land::Flat)).unwrap();
    assert_eq!(loaded.snapshot(), sim.snapshot());
    for _ in 0..200 {
        assert_eq!(loaded.advance(), sim.advance());
        assert_eq!(loaded.snapshot(), sim.snapshot());
    }
}
