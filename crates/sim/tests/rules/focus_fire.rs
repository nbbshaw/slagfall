//! Focus fire: guns shoot first at the enemy that the player marked, and from further away.

use super::enemy_kinds::{kinds_of, only};
use super::foreman_school::with_only;
use super::guns::{beside_the_way, gun, gun_at, look_at, rules_with_guns};
use super::lobbers::{lobber, rich_calm, rules_with_lobbers, until_it_stands};
use super::trainings::{refused, told, train, trainings};
use super::waves::{until, waves, with_fog_of_war};
use super::*;
use slagfall_sim::{
    EnemyKind, EnemyView, FocusRules, FocusView, GunEvent, Land, Training, TrainingEvent,
    TrainingOrder, WaveEvent,
};

const FOCUS: Training = Training::FocusFire;
/// How far the gun reaches, and how far with the training.
const REACH: f64 = 2048.0;
const FAR: f64 = 2560.0;

fn with_focus(rules: Rules) -> Rules {
    let mut rules = with_only(rules, FOCUS);
    let trainings = rules.trainings.as_mut().unwrap();
    trainings.focus_fire = Some(FocusRules { reach_percent: 125 });
    rules
}

fn with_guns(mut rules: Rules) -> Rules {
    let guns = rules_with_guns();
    (rules.guns, rules.buildings) = (guns.guns, guns.buildings);
    rules.crews.speed_per_second = MAP_SIZE;
    // Nobody breaks the gun.
    rules.guns.as_mut().unwrap().guns[0].building.health = 10_000;
    rules.pad.health = 10_000;
    rules
}

/// A wave with one lobber in the calm of fall 7, and a gun on its way that it stops for. The
/// governor has the training.
fn gun_and_lobber(rules: Rules) -> (Sim, u32) {
    let mut sim = rich_calm(with_focus(with_guns(rules)));
    train(&mut sim, FOCUS);
    let at = beside_the_way(&sim, 90, 0.0);
    let gun = gun_at(&mut sim, at);
    (sim, gun)
}

fn mark(sim: &mut Sim, enemy: Option<u32>) -> Vec<EventKind> {
    give(sim, Order::Trainings(TrainingOrder::MarkEnemy { enemy }))
}

fn focus(sim: &Sim) -> FocusView {
    trainings(sim).focus_fire.expect("it is trained")
}

fn marked(sim: &Sim) -> Option<u32> {
    focus(sim).marked
}

fn ended(enemy: u32) -> TrainingEvent {
    TrainingEvent::MarkEnded { enemy }
}

/// The damage of each shot, and whom it hit.
fn shots(events: &[Event]) -> Vec<(u32, u32)> {
    let shots = events.iter().filter_map(|event| match event.kind {
        EventKind::Guns(GunEvent::GunFired { enemy, damage, .. }) => Some((enemy, damage)),
        _ => None,
    });
    shots.collect()
}

fn far_from(sim: &Sim, id: u32, enemy: &EnemyView) -> f64 {
    let placed = sim.snapshot().buildings.unwrap().placed;
    let gun = placed.iter().find(|one| one.id == id).unwrap();
    f64::from(gun.x - enemy.x).hypot(f64::from(gun.y - enemy.y))
}

#[test]
fn it_is_offered_only_with_guns_and_lobbers() {
    let card = |rules: Rules| {
        let mut sim = sim_with(1, with_focus(rules));
        run(&mut sim, CYCLE);
        trainings(&sim).card
    };
    assert_eq!(card(rules()), []);
    assert_eq!(card(rules_with_guns()), []);
    assert_eq!(card(rules_with_lobbers()), []);
    assert_eq!(card(with_guns(rules_with_lobbers())), [FOCUS]);
}

#[test]
fn a_gun_reaches_a_marked_lobber_that_it_could_not_hit() {
    let (mut sim, gun_id) = gun_and_lobber(rules_with_lobbers());
    until_it_stands(&mut sim);
    let one = lobber(&sim).unwrap();
    let away = far_from(&sim, gun_id, &one);
    assert!(away > REACH && away <= FAR, "{away}");
    assert_eq!(gun(&sim, gun_id).target, None);
    assert_eq!(shots(&run(&mut sim, 20)), []);
    let (id, x, y) = (one.id, one.x, one.y);
    let guns = vec![gun_id];
    let answer = EventKind::Trainings(TrainingEvent::EnemyMarked {
        enemy: id,
        x,
        y,
        guns: guns.clone(),
    });
    assert_eq!(mark(&mut sim, Some(id)), std::slice::from_ref(&answer));
    let view = FocusView {
        marked: Some(id),
        guns,
        reach_percent: 125,
    };
    assert_eq!(focus(&sim), view);
    assert_eq!(gun(&sim, gun_id).target, Some(id));
    // The same again changes nothing, and still gets an answer.
    assert_eq!(mark(&mut sim, Some(id)), [answer]);
    let events = until(&mut sim, |now| {
        let enemies = &now.waves.as_ref().unwrap().enemies;
        enemies.iter().all(|one| one.id != id)
    });
    // Each shot does what it always does.
    let (last, before) = shots(&events)
        .split_last()
        .map(|(a, b)| (*a, b.to_vec()))
        .unwrap();
    assert!(before.iter().all(|&shot| shot == (id, 20)) && last.0 == id);
    assert_eq!(told(&events), [ended(id)]);
    assert_eq!((marked(&sim), focus(&sim).guns), (None, vec![]));
}

/// Marchers come past the gun, and the last of them is marked as it sets off.
#[test]
fn guns_shoot_others_until_the_marked_enemy_is_in_reach_and_then_only_that() {
    let mut rules = rules_with_lobbers();
    let marcher = &mut rules.waves.as_mut().unwrap().marcher;
    (marcher.speed_per_second, marcher.health) = (400, 3_000);
    marcher.building_damage_per_second = 0;
    let (mut sim, gun_id) = gun_and_lobber(rules);
    until(&mut sim, |now| {
        let waves = now.waves.as_ref().unwrap();
        waves.here.as_ref().unwrap().to_come == 0
    });
    let all = waves(&sim).enemies;
    let last = all.iter().rfind(|one| one.kind == EnemyKind::Marcher);
    let id = last.unwrap().id;
    let answer = mark(&mut sim, Some(id));
    let EventKind::Trainings(TrainingEvent::EnemyMarked { guns, .. }) = &answer[0] else {
        panic!("{answer:?}");
    };
    // The player learns at once that no gun reaches it.
    assert!(guns.is_empty());
    let (mut others, mut nearer_ones) = (0, 0);
    while !waves(&sim)
        .enemies
        .iter()
        .any(|one| one.id == id && one.at_pad)
    {
        let events = sim.advance();
        let enemies = waves(&sim).enemies;
        let Some(one) = enemies.iter().find(|one| one.id == id) else {
            break;
        };
        let away = far_from(&sim, gun_id, one);
        assert_eq!(focus(&sim).guns.is_empty(), away > FAR, "{away}");
        for (enemy, _) in shots(&events) {
            others += u32::from(enemy != id);
            // It may have come into reach in this step.
            assert!(enemy == id || away > FAR - 50.0);
            let nearer = |other: &&EnemyView| far_from(&sim, gun_id, other) < away;
            nearer_ones += u32::from(enemy == id && enemies.iter().any(|one| nearer(&one)));
        }
    }
    assert!(others > 0 && nearer_ones > 0, "{others} {nearer_ones}");
}

#[test]
fn a_mark_moves_or_goes_as_the_player_says() {
    let (mut sim, _) = gun_and_lobber(rules_with_lobbers());
    until_it_stands(&mut sim);
    let ids: Vec<u32> = waves(&sim).enemies.iter().map(|one| one.id).collect();
    let nothing = refused(RefusedReason::NothingMarked);
    assert_eq!(mark(&mut sim, None), nothing);
    mark(&mut sim, Some(ids[0]));
    let said = mark(&mut sim, Some(ids[1]));
    assert_eq!(said[0], EventKind::Trainings(ended(ids[0])));
    assert_eq!((said.len(), marked(&sim)), (2, Some(ids[1])));
    // A wrong number leaves the mark where it is.
    let nobody = refused(RefusedReason::NoSuchEnemy);
    assert_eq!(mark(&mut sim, Some(99)), nobody);
    assert_eq!(marked(&sim), Some(ids[1]));
    assert_eq!(mark(&mut sim, None), [EventKind::Trainings(ended(ids[1]))]);
    assert_eq!(marked(&sim), None);
}

#[test]
fn without_the_training_nobody_is_marked() {
    let off = refused(RefusedReason::SwitchedOff);
    assert_eq!(mark(&mut sim(1), None), off);
    let mut sim = rich_calm(with_focus(with_guns(rules_with_lobbers())));
    until_it_stands(&mut sim);
    let id = lobber(&sim).unwrap().id;
    assert_eq!(trainings(&sim).focus_fire, None);
    let untrained = refused(RefusedReason::NotTrained);
    assert_eq!(mark(&mut sim, Some(id)), untrained);
}

#[test]
fn a_mark_ends_with_the_wave() {
    let mut rules = rules_with_lobbers();
    // Too slow to arrive before the calm has waited long enough, and too tough for slag and the gun.
    let waves_rules = rules.waves.as_mut().unwrap();
    (waves_rules.longest_wait_seconds, waves_rules.marcher.health) = (20, 10_000);
    let (mut sim, _) = gun_and_lobber(rules);
    until(&mut sim, |now| {
        !now.waves.as_ref().unwrap().enemies.is_empty()
    });
    let id = waves(&sim).enemies[0].id;
    mark(&mut sim, Some(id));
    let left = |event: &Event| matches!(event.kind, EventKind::Waves(WaveEvent::WaveLeft { .. }));
    let mut events = Vec::new();
    while !events.iter().any(left) {
        assert_eq!(marked(&sim), Some(id));
        assert!(waves(&sim).enemies.iter().any(|one| one.id == id));
        events = sim.advance();
    }
    assert_eq!(told(&events)[0], ended(id));
    assert_eq!(marked(&sim), None);
}

#[test]
fn a_mark_ends_as_the_player_loses_sight_of_the_enemy() {
    let mut rules = with_fog_of_war(rules_with_lobbers(), 3);
    rules.scouting.as_mut().unwrap().building_sight = 1;
    let mut sim = sim_with(1, with_focus(with_guns(rules)));
    until(&mut sim, |now| (now.fall, now.phase) == (7, Phase::Calm));
    train(&mut sim, FOCUS);
    let (x, y) = beside_the_way(&sim, 40, 600.0);
    give(&mut sim, Order::MoveCrew { crew: 1, x, y });
    until(&mut sim, |now| {
        !now.waves.as_ref().unwrap().enemies.is_empty()
    });
    let id = waves(&sim).enemies[0].id;
    mark(&mut sim, Some(id));
    look_at(&mut sim, (x, y));
    let seen = waves(&sim).enemies.iter().any(|one| one.id == id);
    assert!(!seen);
    assert_eq!(marked(&sim), None);
    let nobody = refused(RefusedReason::NoSuchEnemy);
    assert_eq!(mark(&mut sim, Some(id)), nobody);
}

/// The same with a roofback instead. Lobbers are on, but none comes.
fn gun_and_roofback() -> (Sim, u32) {
    let mut rules = only(EnemyKind::Roofback, |_| {});
    let roofback = kinds_of(&mut rules).roofback.as_mut().unwrap();
    (
        roofback.numbers.health,
        roofback.numbers.building_damage_per_second,
    ) = (5_000, 0);
    let marcher = &mut rules.waves.as_mut().unwrap().marcher;
    (marcher.health, marcher.building_damage_per_second) = (5_000, 0);
    rules.lobbers = None;
    let mut rules = with_focus(with_guns(rules));
    rules.trainings.as_mut().unwrap().first_card_fall = 2;
    let (lobbers, kind) = (rules_with_lobbers().lobbers, rules_with_lobbers().enemies);
    rules.lobbers = lobbers;
    let kinds = kinds_of(&mut rules);
    kinds.lobber = kind.unwrap().lobber;
    // Too dear for any wave.
    kinds.lobber.as_mut().unwrap().points = 4;
    let mut sim = rich_calm(rules);
    train(&mut sim, FOCUS);
    let at = beside_the_way(&sim, 85, 500.0);
    let gun = gun_at(&mut sim, at);
    (sim, gun)
}

#[test]
fn a_mark_does_not_shoot_through_a_roof() {
    let (mut sim, gun_id) = gun_and_roofback();
    let kind = |sim: &Sim, id: u32| {
        let enemies = waves(sim).enemies;
        enemies.into_iter().find(|one| one.id == id)
    };
    // The last marcher walks under the roof.
    until(&mut sim, |now| {
        now.waves
            .as_ref()
            .unwrap()
            .enemies
            .iter()
            .any(|one| one.covered)
    });
    let under = waves(&sim)
        .enemies
        .into_iter()
        .find(|one| one.covered)
        .unwrap();
    mark(&mut sim, Some(under.id));
    let mut kept_off = 0;
    while let Some(one) = kind(&sim, under.id).filter(|one| !one.at_pad) {
        let can_hit = focus(&sim).guns.contains(&gun_id);
        let near = far_from(&sim, gun_id, &one) <= FAR;
        assert_eq!(can_hit, near && !one.covered);
        kept_off += u32::from(near && one.covered);
        sim.advance();
    }
    assert!(kept_off > 0);
}

/// The first marchers stand at the pad, in reach and in the open, while it comes past the gun.
#[test]
fn a_marked_roofback_comes_before_others_with_its_roof_up() {
    let (mut sim, gun_id) = gun_and_roofback();
    let roof = |one: &EnemyView| one.kind == EnemyKind::Roofback;
    until(&mut sim, |now| {
        now.waves.as_ref().unwrap().enemies.iter().any(roof)
    });
    let id = waves(&sim).enemies.into_iter().find(roof).unwrap().id;
    mark(&mut sim, Some(id));
    let mut before_others = 0;
    loop {
        let enemies = waves(&sim).enemies;
        let marked = enemies.iter().find(|one| one.id == id).unwrap();
        if marked.at_pad {
            break;
        }
        if far_from(&sim, gun_id, marked) <= FAR {
            assert_eq!(gun(&sim, gun_id).target, Some(id));
            let mut open = enemies.iter().filter(|one| !roof(one) && !one.covered);
            before_others += u32::from(open.any(|one| far_from(&sim, gun_id, one) <= REACH));
        }
        sim.advance();
    }
    assert!(before_others > 20, "{before_others}");
}

#[test]
fn an_order_that_names_no_enemy_is_not_understood() {
    let order = |fields: &str| {
        let text = format!("{{\"step\":1,\"type\":\"mark_enemy\"{fields}}}");
        serde_json::from_str::<Command>(&text).map(|command| command.order)
    };
    let mark = |enemy| Order::Trainings(TrainingOrder::MarkEnemy { enemy });
    assert_eq!(order(",\"enemy\":5").unwrap(), mark(Some(5)));
    assert_eq!(order(",\"enemy\":null").unwrap(), mark(None));
    for wrong in ["", ",\"enemey\":5"] {
        assert!(order(wrong).is_err(), "{wrong}");
    }
}

#[test]
fn a_run_with_a_mark_goes_on_the_same_after_loading() {
    let (mut sim, _) = gun_and_lobber(rules_with_lobbers());
    until_it_stands(&mut sim);
    let id = lobber(&sim).unwrap().id;
    mark(&mut sim, Some(id));
    let (mut loaded, _) = Sim::load(&sim.save("run", Land::Flat)).unwrap();
    assert_eq!(marked(&loaded), Some(id));
    for _ in 0..200 {
        assert_eq!(loaded.advance(), sim.advance());
        assert_eq!(loaded.checksum(), sim.checksum());
    }
    assert_eq!(loaded.snapshot(), sim.snapshot());
}
