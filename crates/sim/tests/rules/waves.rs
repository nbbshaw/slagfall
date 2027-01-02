//! Waves of enemies. Slag does no harm here unless a test
//! says so, and nothing hurts crews much, so that what happens is the wave's doing.

use std::collections::BTreeSet;

use super::carry::{carried, with_carrying};
use super::people::with_people;
use super::trucks::{build, take, with_trucks};
use super::*;
use slagfall_planet::{Planet, PlanetSize, RegionId, RegionKind};
use slagfall_sim::{
    AuditFailure, CarryEvent, EnemyView, FighterEvent, FighterOrder, Land, MachineOrder, Question,
    QuestionEvent, QuestionOrder, ScoutingEvent, ScoutingRules, SiteState, Snapshot, StageOrder,
    StageRules, WallView, WaveEvent, WaveTiming, WaveView, WavesView,
};

/// Mostly the shipped numbers, on a pad that can take a lot.
pub(super) fn rules_with_waves() -> Rules {
    let on = |name: &str| match name {
        "waves" => content(name).replacen("\"on\": false", "\"on\": true", 1),
        _ => content(name),
    };
    let mut rules = rules();
    rules.waves = Rules::from_files(on).unwrap().waves;
    // Counts of their own, so that tuning the game never changes what tests expect.
    let waves = rules.waves.as_mut().unwrap();
    (waves.first_count, waves.extra_count, waves.last_stand_extra) = (4, 2, 4);
    waves.crew_hits_for_per_second = 3;
    waves.idle_crews_defend = false;
    waves.marcher.damage_per_size = 50;
    rules.falls.blast_radius_per_size = 0;
    rules.pad.health = 10_000;
    rules
}

/// The run as this phase of this fall begins.
fn sim_at(rules: Rules, fall: u32, phase: Phase) -> Sim {
    let mut sim = sim_with(1, rules);
    until(&mut sim, |sim| (sim.fall, sim.phase) == (fall, phase));
    sim
}

/// What happens up to and with the step after which `done` is true.
pub(super) fn until(sim: &mut Sim, done: impl Fn(&slagfall_sim::Snapshot) -> bool) -> Vec<Event> {
    let mut events = Vec::new();
    while !done(&sim.snapshot()) {
        assert!(sim.outcome().is_none(), "the run ended too early");
        events.extend(sim.advance());
    }
    events
}

pub(super) fn waves(sim: &Sim) -> WavesView {
    sim.snapshot().waves.expect("waves are on")
}

fn enemy(sim: &Sim, id: u32) -> EnemyView {
    let mut enemies = waves(sim).enemies.into_iter();
    enemies.find(|enemy| enemy.id == id).unwrap()
}

fn told(events: &[Event]) -> impl Iterator<Item = (u32, &WaveEvent)> {
    events.iter().filter_map(|event| match &event.kind {
        EventKind::Waves(said) => Some((event.step, said)),
        _ => None,
    })
}

/// Sends a crew to where enemies reach the pad, seen from the first corner before it.
fn send_to_fight(sim: &mut Sim, crew: u32) {
    let pad = sim.snapshot().pad;
    let route = waves(sim).here.unwrap().route;
    let from = route[route.len() - 2];
    let (dx, dy) = (f64::from(from.x - pad.x), f64::from(from.y - pad.y));
    let part = f64::from(pad.radius) / dx.hypot(dy);
    let at = |pad: i32, way: f64| pad + (way * part) as i32;
    give(sim, move_crew(crew, at(pad.x, dx), at(pad.y, dy)));
}

#[test]
fn without_the_feature_no_wave_comes() {
    let mut sim = sim(1);
    assert_eq!(sim.snapshot().waves, None);
    assert_eq!(told(&run(&mut sim, 6 * CYCLE)).count(), 0);
}

#[test]
fn waves_are_announced_a_whole_fall_ahead_and_grow() {
    let mut sim = sim_with(1, rules_with_waves());
    let (mut forecast, mut started) = (Vec::new(), Vec::new());
    while sim.outcome().is_none() {
        let events = sim.advance();
        let now = sim.snapshot();
        for (_, said) in told(&events) {
            match *said {
                WaveEvent::WaveForecast {
                    fall,
                    timing,
                    count,
                    ..
                } => {
                    assert_eq!((now.fall + 1, now.phase), (fall, Phase::Calm));
                    forecast.push((fall, timing, count));
                }
                WaveEvent::WaveStarted {
                    fall,
                    timing,
                    count,
                    ..
                } => {
                    let phase = match timing {
                        WaveTiming::InCalm => Phase::Calm,
                        WaveTiming::ThroughTheFall => Phase::Warning,
                    };
                    assert_eq!((now.fall, now.phase), (fall, phase));
                    started.push((fall, timing, count));
                }
                _ => {}
            }
        }
    }
    let through = WaveTiming::ThroughTheFall;
    let waves = [
        (3, WaveTiming::InCalm, 4),
        (5, through, 6),
        (6, through, 12),
    ];
    assert_eq!(forecast, waves);
    assert_eq!(started, waves);
}

#[test]
fn the_snapshot_shows_a_wave_from_its_forecast() {
    let mut sim = sim_with(1, rules_with_waves());
    until(&mut sim, |now| now.fall == 2);
    let coming = waves(&sim).coming.unwrap();
    assert_eq!((coming.fall, coming.count, coming.to_come), (3, 4, 4));
    assert!(!coming.last_stand);
    let pad = sim.snapshot().pad;
    let (first, last) = (coming.route[0], coming.route.last().unwrap());
    assert_eq!((last.x, last.y), (pad.x, pad.y));
    let on_edge = |at: i32| at == 128 || at == MAP_SIZE - 128;
    assert!(on_edge(first.x) || on_edge(first.y), "{first:?}");

    until(&mut sim, |now| now.fall == 3);
    let now = waves(&sim);
    assert_eq!(now.coming, None);
    assert_eq!(now.here, Some(coming));
    assert!(now.phase_waits_until_step.is_some());

    let sim = sim_at(rules_with_waves(), 5, Phase::Calm);
    let coming = waves(&sim).coming.unwrap();
    assert_eq!((coming.fall, coming.last_stand), (5, false));
    let sim = sim_at(rules_with_waves(), 6, Phase::Calm);
    assert!(waves(&sim).coming.unwrap().last_stand);
}

#[test]
fn enemies_walk_the_announced_way_one_after_another() {
    let mut sim = sim_at(rules_with_waves(), 3, Phase::Calm);
    let route = waves(&sim).here.unwrap().route;
    run(&mut sim, 99);
    assert_eq!(waves(&sim).enemies, []);
    run(&mut sim, 1);
    let first = enemy(&sim, 1);
    assert_eq!((first.x, first.y), (route[0].x, route[0].y));
    run(&mut sim, 20);
    let (first, second) = (enemy(&sim, 1), enemy(&sim, 2));
    assert_eq!((second.x, second.y), (route[0].x, route[0].y));
    let walked = f64::from(first.x - second.x).hypot(f64::from(first.y - second.y));
    assert!((walked - 2.0 * 288.0).abs() < 2.0, "{walked}");
    assert_eq!(waves(&sim).here.unwrap().to_come, 2);

    let events = until(&mut sim, |now| {
        now.waves
            .as_ref()
            .unwrap()
            .enemies
            .iter()
            .all(|one| one.at_pad)
    });
    let pad = sim.snapshot().pad;
    let reached: Vec<u32> = told(&events)
        .filter_map(|(step, said)| match *said {
            WaveEvent::EnemyReachedPad { x, y, .. } => {
                let away = f64::from(x - pad.x).hypot(f64::from(y - pad.y));
                assert!((600.0..=640.0).contains(&away), "{away}");
                Some(step)
            }
            _ => None,
        })
        .collect();
    assert_eq!(reached.len(), 4);
    assert!(reached.windows(2).all(|two| two[1] - two[0] == 20));
}

#[test]
fn enemies_at_the_pad_wear_it_down_until_the_run_is_lost() {
    let mut rules = rules_with_waves();
    rules.pad.health = 100;
    let mut sim = sim_at(rules, 3, Phase::Calm);
    let mut events = Vec::new();
    while sim.outcome().is_none() {
        events.extend(sim.advance());
    }
    assert_eq!(sim.outcome(), Some(Outcome::PadLost));
    let hits = told(&events).filter_map(|(_, said)| match *said {
        WaveEvent::EnemyHitPad { damage, health, .. } => Some((damage, health)),
        _ => None,
    });
    assert!(hits.eq((0..100).rev().map(|health| (1, health))));
}

#[test]
fn a_wave_through_a_fall_reaches_the_pad_in_the_middle_of_it() {
    let mut sim = sim_at(rules_with_waves(), 5, Phase::Warning);
    let events = until(&mut sim, |now| now.phase == Phase::Salvage);
    let reached = told(&events).find(|(_, said)| matches!(said, WaveEvent::EnemyReachedPad { .. }));
    let ends = events.last().unwrap().step;
    // It stops at the edge of the pad, and the way was measured to its middle.
    let edge = 640 * 10 / 288;
    let early = (ends - 150) - reached.unwrap().0;
    assert!((edge - 2..=edge + 2).contains(&early), "{early}");
}

#[test]
fn enemies_on_their_way_hit_crews_outside_and_only_those() {
    let mut sim = sim_at(with_people(rules_with_waves()), 3, Phase::Calm);
    let route = waves(&sim).here.unwrap().route;
    // On the way, well short of the pad. The other crews are far from it, or in the shelter.
    let pad = sim.snapshot().pad;
    let between = |from: i32, to: i32| from + (to - from) / 2;
    let from = route[route.len() - 2];
    give(
        &mut sim,
        move_crew(1, between(from.x, pad.x), between(from.y, pad.y)),
    );
    give(&mut sim, Order::ShelterCrew { crew: 2 });
    give(&mut sim, Order::ShelterCrew { crew: 3 });
    let mut events = Vec::new();
    while !waves(&sim)
        .enemies
        .iter()
        .any(|enemy| enemy.id == 4 && enemy.at_pad)
    {
        events.extend(sim.advance());
    }
    let hits: Vec<(u32, u32, u32)> = told(&events)
        .filter_map(|(_, said)| match *said {
            WaveEvent::EnemyHitCrew {
                crew,
                damage,
                health,
                ..
            } => Some((crew, damage, health)),
            _ => None,
        })
        .collect();
    assert!(!hits.is_empty());
    let mut left = 100;
    for hit in &hits {
        left -= 5;
        assert_eq!(*hit, (1, 5, left));
    }
    assert_eq!(sim.snapshot().crews[0].health, left);
}

#[test]
fn a_crew_downed_by_enemies_has_someone_hurt_worst() {
    let mut rules = with_people(rules_with_waves());
    rules.waves.as_mut().unwrap().marcher.crew_damage_per_second = 100;
    let mut sim = sim_at(rules, 3, Phase::Calm);
    let start = waves(&sim).here.unwrap().route[0];
    give(&mut sim, move_crew(1, start.x, start.y));
    until(&mut sim, |now| now.crews[0].health == 0);
    let people = sim.snapshot().people.unwrap();
    let down: Vec<u32> = people
        .iter()
        .filter(|one| one.hurt_worst)
        .map(|one| one.crew)
        .collect();
    assert_eq!(down, [1]);
    assert_eq!(sim.snapshot().crews[0].task, TaskKind::Idle);
}

/// Enemies hit the driver, never the truck.
#[test]
fn a_driver_downed_by_enemies_leaves_the_truck_whole() {
    let mut rules = with_trucks(rules_with_waves());
    rules.waves.as_mut().unwrap().marcher.crew_damage_per_second = 100;
    rules.trucks.as_mut().unwrap().metal_cost = 0;
    let mut sim = sim_at(rules, 3, Phase::Calm);
    give(&mut sim, Order::ShelterCrew { crew: 1 });
    until(&mut sim, |now| {
        (now.crews[0].x, now.crews[0].y) == (now.pad.x, now.pad.y)
    });
    give(&mut sim, build());
    give(&mut sim, take(1, 1));
    let start = waves(&sim).here.unwrap().route[0];
    give(&mut sim, move_crew(1, start.x, start.y));
    until(&mut sim, |now| now.crews[0].health == 0);
    let now = sim.snapshot();
    let truck = &now.trucks.unwrap().placed[0];
    assert_eq!((truck.driver, truck.health), (None, truck.max_health));
    assert_eq!((truck.x, truck.y), (now.crews[0].x, now.crews[0].y));
    assert_ne!((truck.x, truck.y), (now.pad.x, now.pad.y));
    loads(&sim);
}

#[test]
fn a_crew_downed_by_enemies_drops_its_load_there() {
    let mut rules = with_carrying(rules_with_waves());
    let marcher = &mut rules.waves.as_mut().unwrap().marcher;
    // The crew is slow with its load, so they hit it from far away.
    (marcher.crew_damage_per_second, marcher.reach) = (100, 4_000);
    let mut sim = sim_at(rules, 2, Phase::Salvage);
    let load = |now: &slagfall_sim::Snapshot| now.crews[0].load.clone().unwrap();
    let pile = sim.snapshot().piles[0].id;
    give(&mut sim, Order::Gather { crew: 1, pile });
    until(&mut sim, |now| load(now).metal + load(now).rare_metal >= 10);
    let now = sim.snapshot();
    let held = load(&now);
    // Stay there until the wave comes.
    give(&mut sim, move_crew(1, now.crews[0].x, now.crews[0].y));
    until(&mut sim, |now| (now.fall, now.phase) == (3, Phase::Calm));
    let start = waves(&sim).here.unwrap().route[0];
    give(&mut sim, move_crew(1, start.x, start.y));
    let events = until(&mut sim, |now| now.crews[0].health == 0);
    let now = sim.snapshot();
    let dropped: Vec<_> = carried(&events)
        .into_iter()
        .filter_map(|(_, event)| match *event {
            CarryEvent::LoadDropped {
                crew: 1,
                x,
                y,
                metal,
                rare_metal,
                ..
            } => Some((x, y, metal, rare_metal)),
            _ => None,
        })
        .collect();
    let crew = &now.crews[0];
    assert_eq!(dropped, [(crew.x, crew.y, held.metal, held.rare_metal)]);
    assert_eq!((load(&now).metal, load(&now).rare_metal), (0, 0));
    loads(&sim);
}

#[test]
fn crews_with_nothing_else_to_do_beat_a_wave_and_calm_leaves_time_after_it() {
    let mut rules = rules_with_waves();
    rules.phases.calm_seconds = vec![60];
    let mut sim = sim_at(rules, 3, Phase::Calm);
    for crew in 1..=3 {
        send_to_fight(&mut sim, crew);
    }
    let ends = sim.snapshot().phase_ends_at_step;
    let events = until(&mut sim, |now| now.waves.as_ref().unwrap().here.is_none());
    let beaten = events.last().unwrap();
    assert_eq!(
        beaten.kind,
        EventKind::Waves(WaveEvent::WaveBeaten {
            fall: 3,
            count: 4,
            wrecked_by_slag: 0,
        })
    );
    let wrecked = told(&events).filter(|(_, said)| {
        matches!(
            said,
            WaveEvent::EnemyWrecked {
                crew: Some(_),
                zone: None,
                ..
            }
        )
    });
    assert_eq!(wrecked.count(), 4);
    // The wave held up the end of calm, which now leaves 20 seconds.
    assert!(beaten.step > ends);
    let now = sim.snapshot();
    assert_eq!(
        (now.phase, now.phase_ends_at_step),
        (Phase::Calm, beaten.step + 200)
    );
    assert_eq!(waves(&sim).phase_waits_until_step, None);
    run(&mut sim, 199);
    assert_eq!(sim.snapshot().phase, Phase::Calm);
    run(&mut sim, 1);
    assert_eq!(sim.snapshot().phase, Phase::Warning);
}

#[test]
fn a_busy_crew_does_not_fight() {
    let mut rules = rules_with_waves();
    // From the middle of the pad, they could reach every enemy at it.
    rules.waves.as_mut().unwrap().marcher.reach = 1000;
    let mut sim = sim_at(rules, 3, Phase::Calm);
    for crew in 1..=3 {
        give(&mut sim, Order::ShelterCrew { crew });
    }
    let events = run(&mut sim, 1000);
    assert!(told(&events).any(|(_, said)| matches!(said, WaveEvent::EnemyHitPad { .. })));
    assert!(!told(&events).any(|(_, said)| matches!(said, WaveEvent::EnemyHurt { .. })));
}

/// Crews at the pad go to fight by themselves, and every wave comes in a long calm.
fn rules_that_defend() -> Rules {
    let mut rules = rules_with_waves();
    rules.phases.calm_seconds = vec![200];
    let waves = rules.waves.as_mut().unwrap();
    waves.idle_crews_defend = true;
    waves.crew_hits_for_per_second = 20;
    waves.through_a_fall_every = 0;
    rules
}

fn task(sim: &Sim, crew: usize) -> TaskKind {
    sim.snapshot().crews[crew - 1].task
}

fn is_attacked(now: &Snapshot) -> bool {
    let waves = now.waves.as_ref().unwrap();
    waves.enemies.iter().any(|enemy| enemy.at_pad)
}

fn defenders(events: &[Event]) -> Vec<u32> {
    let who = |(_, said): (u32, &WaveEvent)| match said {
        WaveEvent::CrewDefends { crew, .. } => Some(*crew),
        _ => None,
    };
    told(events).filter_map(who).collect()
}

/// All crews stand in the middle of the pad or in the shelter as the first enemy gets there.
fn attacked(mut rules: Rules, sheltered: bool) -> (Sim, Vec<Event>) {
    for start in &mut rules.crews.start {
        (start.x, start.y) = (0, 0);
    }
    let mut sim = sim_at(rules, 3, Phase::Calm);
    for crew in 1..=3 {
        if sheltered {
            give(&mut sim, Order::ShelterCrew { crew });
        }
    }
    let events = until(&mut sim, is_attacked);
    (sim, events)
}

#[test]
fn crews_with_nothing_to_do_defend_the_pad_by_themselves() {
    for sheltered in [false, true] {
        let (mut sim, events) = attacked(rules_that_defend(), sheltered);
        assert_eq!(defenders(&events), [1, 2, 3], "all go, and at once");
        let there = enemy(&sim, 1);
        let last = events.last().unwrap();
        assert_eq!(
            last.kind,
            EventKind::Waves(WaveEvent::CrewDefends {
                crew: 3,
                enemy: 1,
                x: there.x,
                y: there.y
            })
        );
        assert_eq!(task(&sim, 1), TaskKind::Defend);
        loads(&sim);
        let events = until(&mut sim, |now| now.waves.as_ref().unwrap().here.is_none());
        assert!(matches!(
            events.last().unwrap().kind,
            EventKind::Waves(WaveEvent::WaveBeaten { count: 4, .. })
        ));
        let (now, pad) = (sim.snapshot(), sim.snapshot().pad);
        assert!(pad.health > 9_950, "they came in time: {}", pad.health);
        run(&mut sim, 1);
        let after = if sheltered {
            TaskKind::Shelter
        } else {
            TaskKind::Idle
        };
        for crew in &now.crews {
            assert_eq!(task(&sim, crew.id as usize), after);
            let (dx, dy) = (crew.x - pad.x, crew.y - pad.y);
            assert!(dx.pow(2) + dy.pow(2) <= pad.radius.pow(2), "never off it");
        }
    }
}

#[test]
fn without_the_rule_they_stand_by() {
    let mut rules = rules_that_defend();
    rules.waves.as_mut().unwrap().idle_crews_defend = false;
    let (mut sim, mut events) = attacked(rules, false);
    events.extend(run(&mut sim, 100));
    assert_eq!(defenders(&events), [0; 0]);
    assert_eq!(task(&sim, 1), TaskKind::Idle);
}

#[test]
fn what_the_player_orders_in_an_attack_wins() {
    let (mut sim, _) = attacked(rules_that_defend(), true);
    let pad = sim.snapshot().pad;
    // Away from the enemies, but still on the pad.
    let there = enemy(&sim, 1);
    let (x, y) = (2 * pad.x - there.x, 2 * pad.y - there.y);
    give(&mut sim, Order::ShelterCrew { crew: 1 });
    give(&mut sim, move_crew(2, x, y));
    assert_eq!(task(&sim, 1), TaskKind::Shelter);
    loads(&sim);
    let events = until(&mut sim, |now| now.waves.as_ref().unwrap().here.is_none());
    assert_eq!(defenders(&events), [0; 0]);
    let now = sim.snapshot();
    assert_eq!(now.crews[0].task, TaskKind::Shelter);
    assert_eq!((now.crews[1].x, now.crews[1].y), (x, y));
    // The next wave is another attack.
    let events = until(&mut sim, |now| now.fall == 5 && is_attacked(now));
    assert!(defenders(&events).contains(&2));
}

#[test]
fn an_order_between_two_enemies_counts_too() {
    for again in [false, true] {
        let mut rules = rules_that_defend();
        let waves = rules.waves.as_mut().unwrap();
        (waves.crew_hits_for_per_second, waves.gap_seconds) = (100, 10);
        let (mut sim, _) = attacked(rules, true);
        if again {
            give(&mut sim, Order::ShelterCrew { crew: 1 });
        }
        until(&mut sim, |now| !is_attacked(now));
        assert!(waves_here(&sim), "more are on their way");
        give(&mut sim, Order::ShelterCrew { crew: 1 });
        loads(&sim);
        let events = until(&mut sim, |now| now.waves.as_ref().unwrap().here.is_none());
        assert!(told(&events).any(|(_, said)| matches!(said, WaveEvent::EnemyReachedPad { .. })));
        assert!(!defenders(&events).contains(&1));
        assert_eq!(task(&sim, 1), TaskKind::Shelter);
    }
}

fn waves_here(sim: &Sim) -> bool {
    waves(sim).here.is_some()
}

#[test]
fn crews_from_the_shelter_are_back_in_it_for_the_next_slag() {
    let mut rules = rules_that_defend();
    rules.falls.blast_radius_per_size = 16_384;
    rules.pad.damage_per_size = 0;
    // Nobody can beat this wave, so the warning is what sends them back.
    let waves = rules.waves.as_mut().unwrap();
    (waves.marcher.health, waves.longest_wait_seconds) = (1000, 0);
    (
        waves.crew_hits_for_per_second,
        waves.marcher.damage_per_size,
    ) = (1, 0);
    let mut sim = sim_with(1, rules);
    give(&mut sim, Order::SetShelterAlone { on: false });
    for crew in 1..=3 {
        give(&mut sim, Order::ShelterCrew { crew });
    }
    let events = until(&mut sim, |now| (now.fall, now.phase) == (3, Phase::Warning));
    assert_eq!(defenders(&events).len(), 3);
    for crew in 1..=3 {
        assert_eq!(task(&sim, crew), TaskKind::Shelter);
    }
    loads(&sim);
    until(&mut sim, |now| now.phase == Phase::Salvage);
    assert!(sim.snapshot().crews.iter().all(|crew| crew.health > 0));
}

#[test]
fn a_badly_hurt_crew_stays_where_it_is() {
    let mut rules = rules_that_defend();
    for (least, goes) in [(100, true), (101, false)] {
        rules.waves.as_mut().unwrap().defends_from_health = least;
        let (_, events) = attacked(rules.clone(), true);
        assert_eq!(!defenders(&events).is_empty(), goes);
    }
}

#[test]
fn a_crew_that_gets_work_in_an_attack_defends_after_it() {
    let mut rules = rules_that_defend();
    rules.waves.as_mut().unwrap().marcher.health = 1000;
    let (mut sim, _) = attacked(rules, false);
    run(&mut sim, 10);
    give(&mut sim, Order::RepairPad { crew: 1 });
    assert_eq!(task(&sim, 1), TaskKind::RepairPad);
    // There is no metal, so the work is over at once.
    let events = until(&mut sim, |now| now.crews[0].task == TaskKind::Defend);
    assert!(finished(&events, 1));
}

fn finished(events: &[Event], who: u32) -> bool {
    (events.iter())
        .any(|event| matches!(event.kind, EventKind::CrewFinished { crew, .. } if crew == who))
}

#[test]
fn a_crew_placed_away_from_the_pad_stays_there() {
    let mut rules = rules_that_defend();
    let start = &mut rules.crews.start[0];
    (start.x, start.y) = (-3000, 3000);
    let mut sim = sim_at(rules, 3, Phase::Calm);
    let before = sim.snapshot().crews[0].clone();
    let mut events = until(&mut sim, is_attacked);
    events.extend(run(&mut sim, 50));
    assert!(!defenders(&events).contains(&1));
    let after = &sim.snapshot().crews[0];
    assert_eq!((after.x, after.y), (before.x, before.y));
}

#[test]
fn nobody_defends_by_themselves_in_a_warning_or_a_fall() {
    let mut rules = rules_that_defend();
    let waves = rules.waves.as_mut().unwrap();
    waves.through_a_fall_every = 1;
    waves.reaches_pad_at_fall_percent = 0;
    waves.marcher.health = 1000;
    let mut sim = sim_at(rules, 3, Phase::Warning);
    let slag_is_near = |now: &Snapshot| now.phase == Phase::Salvage;
    let events = until(&mut sim, slag_is_near);
    assert!(is_attacked(&sim.snapshot()));
    assert_eq!(defenders(&events), [0; 0]);
    let events = run(&mut sim, 1);
    assert!(
        !defenders(&events).is_empty(),
        "the salvage is another matter"
    );
}

#[test]
fn a_warning_calls_off_those_on_their_way_to_defend() {
    let mut rules = rules_that_defend();
    let waves = rules.waves.as_mut().unwrap();
    (waves.longest_wait_seconds, waves.marcher.reach) = (0, 0);
    // So slow that the warning comes before they are there.
    rules.crews.speed_per_second = 20;
    rules.crews.shelter_after_work = true;
    let (sim, _) = attacked(rules.clone(), false);
    let long = (sim.snapshot().step - sim_at(rules.clone(), 3, Phase::Calm).step()) / 10 + 2;
    rules.phases.calm_seconds = vec![long];
    let mut sim = attacked(rules, false).0;
    assert_eq!(task(&sim, 1), TaskKind::Defend);
    until(&mut sim, |now| now.phase == Phase::Warning);
    assert_eq!(task(&sim, 1), TaskKind::Shelter);
    loads(&sim);
}

#[test]
fn calm_waits_for_a_wave_only_so_long_and_the_next_wave_sends_it_away() {
    let mut rules = rules_with_waves();
    rules.phases.calm_seconds = vec![60];
    let mut sim = sim_at(rules, 3, Phase::Calm);
    let ends = sim.snapshot().phase_ends_at_step;
    assert_eq!(waves(&sim).phase_waits_until_step, Some(ends + 600));
    until(&mut sim, |now| now.step == ends + 300);
    assert_eq!(waves(&sim).phase_waits_until_step, Some(ends + 600));
    until(&mut sim, |now| now.phase == Phase::Warning);
    assert_eq!(sim.step(), ends + 600);
    // What is left stays, and is no reason for the fall to wait.
    assert_eq!(waves(&sim).enemies.len(), 4);
    assert_eq!(waves(&sim).phase_waits_until_step, None);
    // The next calm waits again.
    until(&mut sim, |now| now.fall == 4 && now.phase == Phase::Calm);
    let ends = sim.snapshot().phase_ends_at_step;
    assert_eq!(waves(&sim).phase_waits_until_step, Some(ends + 600));

    let events = until(&mut sim, |now| now.fall == 5 && now.phase == Phase::Warning);
    let left: Vec<&WaveEvent> = told(&events)
        .map(|(_, said)| said)
        .filter(|said| matches!(said, WaveEvent::WaveLeft { .. }))
        .collect();
    assert_eq!(left, [&WaveEvent::WaveLeft { fall: 3, left: 4 }]);
    assert_eq!(waves(&sim).enemies, []);
    assert_eq!(waves(&sim).here.unwrap().fall, 5);
}

#[test]
fn the_end_of_the_run_waits_for_the_last_wave_only_so_long() {
    let mut sim = sim_at(rules_with_waves(), 6, Phase::Warning);
    // Crews with nothing to do would fight.
    for crew in 1..=3 {
        give(&mut sim, Order::ShelterCrew { crew });
    }
    until(&mut sim, |now| now.phase == Phase::Salvage);
    let ends = sim.snapshot().phase_ends_at_step;
    let mut events = Vec::new();
    while sim.outcome().is_none() {
        events.extend(sim.advance());
    }
    assert_eq!(sim.step(), ends + 600);
    assert_eq!(sim.outcome(), Some(Outcome::Survived));
    let left = told(&events).last().unwrap().1;
    assert_eq!(*left, WaveEvent::WaveLeft { fall: 6, left: 12 });
}

#[test]
fn slag_wrecks_enemies_in_its_blast_even_under_a_shield() {
    let mut rules = rules_with_waves();
    rules.falls.blast_radius_per_size = MAP_SIZE;
    rules.falls.first_slag = 10;
    rules.crews.damage_per_size = 0;
    rules.pad.damage_per_size = 0;
    let wave = rules.waves.as_mut().unwrap();
    wave.marcher.damage_per_size = 100;
    // It covers the pad, but no landing zone is near enough to be held.
    rules.shields.radius = 700;
    let mut sim = sim_at(rules, 5, Phase::Fall);
    let events = until(&mut sim, |now| now.phase == Phase::Salvage);
    let wrecked = told(&events).filter(|(_, said)| {
        matches!(
            said,
            WaveEvent::EnemyWrecked {
                crew: None,
                zone: Some(_),
                ..
            }
        )
    });
    let wrecked = wrecked.count() as u32;
    let beaten = told(&events).find_map(|(_, said)| match *said {
        WaveEvent::WaveBeaten {
            wrecked_by_slag, ..
        } => Some(wrecked_by_slag),
        _ => None,
    });
    assert_eq!((wrecked, beaten), (6, Some(6)));
    // One that comes through a fall leaves no calm to make longer.
    assert_eq!(sim.snapshot().phase_ends_at_step, sim.step() + 600);
}

#[test]
fn enemies_that_hurt_the_pad_fail_the_audit() {
    let on = |name: &str| match name {
        "questions" => content(name).replacen("\"on\": false", "\"on\": true", 1),
        _ => content(name),
    };
    let mut rules = rules_with_waves();
    rules.questions = Rules::from_files(on).unwrap().questions;
    let audit = &mut rules.questions.as_mut().unwrap().audit;
    (audit.fall, audit.falls, audit.stake_metal) = (5, 1, 1);
    let mut sim = sim_at(rules, 2, Phase::Calm);
    // Something to stake.
    let pile = sim.snapshot().piles[0].id;
    give(&mut sim, Order::Gather { crew: 1, pile });
    until(&mut sim, |now| now.fall == 5);
    let (question, answer) = (Question::Audit, "stake".to_owned());
    give(
        &mut sim,
        Order::Questions(QuestionOrder::AnswerQuestion { question, answer }),
    );
    let events = until(&mut sim, |now| now.phase == Phase::Salvage);
    let failed = events.iter().find_map(|event| match &event.kind {
        EventKind::Questions(QuestionEvent::AuditFailed { reason, .. }) => Some(*reason),
        _ => None,
    });
    assert_eq!(failed, Some(AuditFailure::PadHurt));
}

#[test]
fn enemies_go_round_cliffs_and_never_reach_an_island() {
    let coming_on = |seed, region| {
        let mut sim = Sim::new(seed, rules_with_waves(), region).unwrap();
        until(&mut sim, |now| now.fall == 2);
        waves(&sim).coming
    };
    // Crews walk straight over everything here, but enemies never do.
    let canyon = Region::generate(2, RegionPos { x: 0, y: 0 });
    let route = coming_on(2, canyon).unwrap().route;
    assert!(route.len() > 2, "{route:?}");

    let planet = Planet::new(10, PlanetSize::Small);
    let island = RegionId {
        face: 3,
        x: 1,
        y: 1,
    };
    assert_eq!(planet.kind(island), Some(RegionKind::SlagSea));
    assert_eq!(coming_on(10, planet.region(island).unwrap()), None);
}

#[test]
fn a_loaded_run_goes_on_with_its_wave() {
    let mut sim = sim_at(rules_with_waves(), 3, Phase::Calm);
    run(&mut sim, 130);
    let (mut loaded, _) = Sim::load(&sim.save("test", Land::Flat)).unwrap();
    assert_eq!(loaded.snapshot(), sim.snapshot());
    assert_eq!(run(&mut loaded, 3000), run(&mut sim, 3000));
    assert_eq!(loaded.checksum(), sim.checksum());
}

#[test]
fn a_run_can_be_saved_at_every_step_of_a_calm_that_waits() {
    let mut rules = rules_with_waves();
    rules.waves.as_mut().unwrap().longest_wait_seconds = 10;
    let mut sim = sim_at(rules, 3, Phase::Calm);
    let usual_end = sim.snapshot().phase_ends_at_step;
    let mut waited = false;
    // Into the next calm, because everything after the wait moved too.
    while sim.snapshot().fall < 4 {
        let (loaded, _) = Sim::load(&sim.save("test", Land::Flat)).unwrap();
        assert_eq!(loaded.checksum(), sim.checksum(), "step {}", sim.step());
        run(&mut sim, 1);
        waited |= sim.step() == usual_end + 50 && sim.snapshot().phase == Phase::Calm;
    }
    assert!(waited);
}

#[test]
fn a_crew_downed_by_enemies_puts_down_whom_it_carries() {
    let mut rules = rules_with_waves();
    let waves_rules = rules.waves.as_mut().unwrap();
    // Many that hit softly, so that the way home is long enough for them.
    waves_rules.first_count = 30;
    waves_rules.marcher.crew_damage_per_second = 10;
    waves_rules.crew_hits_for_per_second = 1;
    rules.fetching = Some(FetchingRules {
        fetched_treatment_cost: 1,
        carry_speed_percent: 50,
    });
    let mut sim = sim_at(rules, 3, Phase::Calm);
    let start = waves(&sim).here.unwrap().route[0];
    // The first stands where the enemies come from, and the second out of their reach.
    give(&mut sim, move_crew(1, start.x, start.y));
    give(&mut sim, move_crew(2, start.x + 1000, start.y));
    until(&mut sim, |now| now.crews[0].health == 0);
    assert_eq!(sim.snapshot().crews[1].health, 100);
    let order = FetchingOrder::FetchCrew { crew: 2, other: 1 };
    give(&mut sim, Order::Fetching(order));
    until(&mut sim, |now| now.crews[1].task == TaskKind::Carry);
    let events = until(&mut sim, |now| now.crews[1].health == 0);
    let lies = sim.snapshot().crews.swap_remove(1);
    let put_down = EventKind::Fetching(FetchingEvent::CrewPutDown {
        crew: 2,
        other: 1,
        x: lies.x,
        y: lies.y,
    });
    assert!(events.iter().any(|event| event.kind == put_down));
}

/// Everything is seen, so the player can call the last stand from the first calm on. If they
/// never do, it comes with fall `falls_to_call`.
fn staged(falls_to_call: u32) -> Sim {
    let mut rules = rules_with_waves();
    rules.stages = Some(StageRules {
        falls_to_call,
        last_fall: 12,
        waves_to_call: 0,
        player_calls: true,
    });
    rules.pad.damage_per_size = 0;
    let mut sim = sim_with(1, rules);
    sim.advance();
    sim
}

fn call_last_stand(sim: &mut Sim) -> Vec<Event> {
    let step = sim.step();
    let order = Order::Stages(StageOrder::CallProvingFall);
    sim.command(&Command { step, order })
}

fn forecasts(events: &[Event]) -> Vec<(u32, bool, u32)> {
    let forecast = |said: &WaveEvent| match *said {
        WaveEvent::WaveForecast {
            fall,
            last_stand,
            count,
            ..
        } => Some((fall, last_stand, count)),
        _ => None,
    };
    told(events)
        .filter_map(|(_, said)| forecast(said))
        .collect()
}

pub(super) fn loads(sim: &Sim) {
    let (loaded, _) = Sim::load(&sim.save("test", Land::Flat)).unwrap();
    assert_eq!(loaded.checksum(), sim.checksum());
    assert_eq!(loaded.snapshot(), sim.snapshot());
}

#[test]
fn calling_the_last_stand_brings_the_wave_that_was_shown() {
    // Neither of these falls has a wave of its own.
    for fall in [1, 2, 4] {
        let mut sim = staged(8);
        until(&mut sim, |now| (now.fall, now.phase) == (fall, Phase::Calm));
        let shown = waves(&sim).if_called.unwrap();
        assert_eq!((shown.fall, shown.last_stand), (fall, true));
        assert_eq!(shown.timing, WaveTiming::ThroughTheFall);
        assert!(!waves(&sim).coming.unwrap_or(shown.clone()).last_stand || fall == 1);

        let events = call_last_stand(&mut sim);
        assert_eq!(forecasts(&events), [(fall, true, shown.count)]);
        let now = waves(&sim);
        assert_eq!((now.coming.as_ref(), &now.if_called), (Some(&shown), &None));
        loads(&sim);
        assert_eq!(forecasts(&call_last_stand(&mut sim)), [], "told once");

        until(&mut sim, |now| now.phase == Phase::Fall);
        assert_eq!(waves(&sim).here.unwrap().route, shown.route);
        loads(&sim);
    }
}

#[test]
fn a_wave_that_is_here_at_the_call_stays_until_the_warning() {
    let mut sim = staged(8);
    until(&mut sim, |now| {
        now.waves.as_ref().unwrap().enemies.len() == 2
    });
    let before = waves(&sim).here.unwrap();
    assert_eq!((before.fall, before.timing), (3, WaveTiming::InCalm));
    call_last_stand(&mut sim);
    let now = waves(&sim);
    assert!(!now.here.unwrap().last_stand);
    assert_eq!(now.enemies.len(), 2);
    assert!(now.coming.unwrap().last_stand);
    let mut events = Vec::new();
    while sim.snapshot().phase == Phase::Calm {
        loads(&sim);
        events = sim.advance();
    }
    let mut said = told(&events)
        .map(|(_, said)| said)
        .filter(|said| !matches!(said, WaveEvent::EnemyHitPad { .. }));
    assert!(matches!(
        said.next(),
        Some(WaveEvent::WaveLeft { fall: 3, .. })
    ));
    assert!(matches!(
        said.next(),
        Some(WaveEvent::WaveStarted { fall: 3, .. })
    ));
    assert!(waves(&sim).here.unwrap().last_stand);
    loads(&sim);
}

#[test]
fn a_last_stand_that_nobody_calls_is_announced_once_and_a_fall_ahead() {
    let mut sim = staged(4);
    let events = until(&mut sim, |now| (now.fall, now.phase) == (4, Phase::Warning));
    let told: Vec<_> = forecasts(&events);
    assert_eq!(told.len(), 2);
    assert_eq!((told[0].0, told[0].1), (3, false));
    assert_eq!((told[1].0, told[1].1), (4, true));
    assert!(told[1].2 > told[0].2);
    assert!(waves(&sim).here.unwrap().last_stand);
}

#[test]
fn a_crew_comes_back_free_if_enemies_put_all_down_in_calm() {
    let mut rules = rules_with_waves();
    let waves_rules = rules.waves.as_mut().unwrap();
    waves_rules.first_count = 30;
    waves_rules.crew_hits_for_per_second = 1;
    rules.salvage.old_piles = 0;
    let mut sim = sim_at(rules, 3, Phase::Calm);
    assert_eq!(sim.snapshot().rare_metal, 0);
    let start = waves(&sim).here.unwrap().route[0];
    for crew in 1..=3 {
        give(&mut sim, move_crew(crew, start.x, start.y));
    }
    let free = |event: &Event| {
        matches!(
            event.kind,
            EventKind::CrewRecovered {
                crew: 1,
                rare_metal_paid: 0,
                ..
            }
        )
    };
    let mut asked = Vec::new();
    loop {
        let events = sim.advance();
        let now = sim.snapshot();
        assert_eq!(now.phase, Phase::Calm);
        assert!(now.crews.iter().any(|crew| crew.health > 0));
        asked.extend(events.iter().filter_map(|event| match event.kind {
            EventKind::CrewAwaitsTreatment { crew, .. } => Some(crew),
            _ => None,
        }));
        if events.iter().any(free) {
            break;
        }
    }
    asked.sort();
    asked.dedup();
    assert!(asked.contains(&2) && asked.contains(&3), "{asked:?}");
}

#[test]
fn enemies_spare_a_crew_in_the_shelter() {
    let mut rules = rules_with_waves();
    let marcher = &mut rules.waves.as_mut().unwrap().marcher;
    // Far enough to hit the pad's middle long before they are there.
    (marcher.reach, marcher.crew_damage_per_second) = (4000, 100);
    let mut sim = sim_at(rules, 3, Phase::Calm);
    for crew in [1, 2] {
        give(&mut sim, Order::ShelterCrew { crew });
    }
    let events = until(&mut sim, |now| {
        now.waves
            .as_ref()
            .unwrap()
            .enemies
            .iter()
            .any(|enemy| enemy.at_pad)
    });
    let hit: Vec<u32> = told(&events)
        .filter_map(|(_, said)| match said {
            WaveEvent::EnemyHitCrew { crew, .. } => Some(*crew),
            _ => None,
        })
        .collect();
    assert_eq!(hit, [3], "only the one outside");
}

#[test]
fn nothing_lands_once_enemies_have_ended_the_run() {
    let mut rules = rules_with_waves();
    rules.falls.first_slag = 10;
    rules.pad.damage_per_size = 0;
    let waves_rules = rules.waves.as_mut().unwrap();
    waves_rules.marcher.damage_per_size = 0;
    waves_rules.reaches_pad_at_fall_percent = 0;
    let landings = |events: &[Event]| -> Vec<u32> {
        let landed = events
            .iter()
            .filter(|event| matches!(event.kind, EventKind::SlagLanded { .. }));
        landed.map(|event| event.step).collect()
    };
    // The same run twice. The second time, the pad has just enough health to be lost on a step
    // on which slag would land.
    let run_with_both = |seed| {
        let mut events = Vec::new();
        let mut sim = sim_with(seed, rules.clone());
        while sim.outcome().is_none() {
            events.extend(sim.advance());
        }
        let hits = |by: u32| -> Vec<(u32, u32)> {
            let hit = |(at, said): (u32, &WaveEvent)| match said {
                WaveEvent::EnemyHitPad { damage, .. } if at <= by => Some((at, *damage)),
                _ => None,
            };
            told(&events).filter_map(hit).collect()
        };
        let on_both = |step: &u32| hits(*step).last().is_some_and(|(at, _)| at == step);
        let both = landings(&events).into_iter().find(on_both)?;
        let harm: u32 = hits(both).iter().map(|(_, damage)| damage).sum();
        Some((seed, both, harm))
    };
    let (seed, both, harm) = (0..20).find_map(run_with_both).unwrap();
    rules.pad.health = harm;
    let mut sim = sim_with(seed, rules);
    let mut events = Vec::new();
    while sim.outcome().is_none() {
        events = sim.advance();
    }
    assert_eq!((sim.step(), sim.outcome()), (both, Some(Outcome::PadLost)));
    assert!(landings(&events).is_empty());
}

#[test]
fn slag_that_hits_an_enemy_is_seen_only_as_it_lands() {
    let mut rules = rules_with_fog_of_war(14);
    // Slag far from the pad, with a blast that reaches enemies near it.
    rules.falls.near_pad_percent = 0;
    rules.falls.first_slag = 10;
    rules.falls.blast_radius_per_size = 1000;
    rules.crews.damage_per_size = 0;
    rules.pad.damage_per_size = 0;
    let waves_rules = rules.waves.as_mut().unwrap();
    waves_rules.first_count = 30;
    waves_rules.reaches_pad_at_fall_percent = 100;
    waves_rules.through_a_fall_every = 1;
    waves_rules.marcher.damage_per_size = 1;
    let mut found = 0;
    for seed in 0..30 {
        let mut sim = sim_with(seed, rules.clone());
        let mut shown = std::collections::BTreeSet::new();
        while sim.outcome().is_none() {
            let events = sim.advance();
            let hit = |zone: u32| {
                told(&events).any(|(_, said)| {
                    matches!(said, WaveEvent::EnemyHurt { zone: Some(by), .. } if *by == zone)
                })
            };
            for event in &events {
                match &event.kind {
                    EventKind::ZoneForecast(view) => {
                        shown.insert((sim.snapshot().fall, view.zone));
                    }
                    EventKind::Scouting(ScoutingEvent::SlagLandedUnseen { zone }) => {
                        assert!(!hit(*zone));
                    }
                    EventKind::SlagLanded { zone, .. }
                        if !shown.contains(&(sim.snapshot().fall, *zone)) =>
                    {
                        assert!(hit(*zone));
                        found += 1;
                    }
                    _ => {}
                }
            }
        }
    }
    assert!(found > 0);
}

/// Crews 1 to 3 raise walls in no time, and have the metal for it.
pub(super) fn rules_with_walls() -> Rules {
    let on = |name: &str| content(name).replacen("\"on\": false", "\"on\": true", 1);
    let mut rules = rules_with_waves();
    let walls = Rules::from_files(|name| match name {
        "walls" => on(name),
        _ => content(name),
    });
    rules.walls = walls.unwrap().walls;
    let walls = rules.walls.as_mut().unwrap();
    (walls.metal_per_second, walls.health_per_metal) = (1, 60);
    // All of it comes from the store.
    walls.slag_reach = 0;
    rules.crews.speed_per_second = MAP_SIZE;
    rules
}

pub(super) fn wall(sim: &Sim, side: u32) -> WallView {
    let walls = sim.snapshot().walls.unwrap();
    walls.sides[side as usize].clone()
}

fn raise(sim: &mut Sim, crew: u32, side: u32) {
    let order = Order::Walls(WallOrder::RaiseWall { crew, side });
    let answer = give(sim, order);
    assert!(
        matches!(answer[0], EventKind::CrewOrdered { .. }),
        "{answer:?}"
    );
    run(sim, 40);
}

/// The calm of the first wave begins, with a wall that the salvage before it left on the side
/// where the enemies come, or on the one across the pad.
pub(super) fn calm_behind_a_wall(rules: Rules, turned: u32) -> (Sim, u32, Vec<Event>) {
    let mut sim = sim_with(1, rules);
    // On foot first, so that it is seen also with scouting on.
    let pile = super::sim(1).snapshot().piles[0].clone();
    give(&mut sim, move_crew(1, pile.x, pile.y));
    run(&mut sim, 20);
    give(&mut sim, Order::Gather { crew: 1, pile: 1 });
    until(&mut sim, |now| (now.fall, now.phase) == (2, Phase::Salvage));
    assert!(sim.snapshot().metal > 10);
    let snapshot = sim.snapshot();
    let route = waves(&sim).coming.unwrap().route;
    let from = &route[route.len() - 2];
    let angle = f64::from(from.y - snapshot.pad.y).atan2(f64::from(from.x - snapshot.pad.x));
    let eighths = (angle / std::f64::consts::FRAC_PI_4).round() as i32;
    let side = (eighths.rem_euclid(8) as u32 + turned) % 8;
    raise(&mut sim, 1, side);
    assert_eq!(wall(&sim, side).health, 60);
    let events = until(&mut sim, |now| now.fall == 3);
    (sim, side, events)
}

pub(super) fn wall_events(events: &[Event]) -> Vec<WallEvent> {
    let only = events.iter().filter_map(|event| match &event.kind {
        EventKind::Walls(said) if !matches!(said, WallEvent::FallLeans { .. }) => Some(said),
        _ => None,
    });
    only.cloned().collect()
}

#[test]
fn a_wall_holds_enemies_up_until_they_have_struck_it_down() {
    let mut rules = rules_with_walls();
    rules.waves.as_mut().unwrap().crew_hits_for_per_second = 0;
    let (mut sim, side, _) = calm_behind_a_wall(rules, 0);
    let at_wall = |now: &slagfall_sim::Snapshot| {
        let enemies = &now.waves.as_ref().unwrap().enemies;
        enemies
            .iter()
            .filter(|enemy| enemy.at_wall.is_some())
            .count()
    };
    let mut events = until(&mut sim, |now| at_wall(now) == 1);
    let first = enemy(&sim, 1);
    assert_eq!((first.at_wall, first.at_pad), (Some(side), false));
    let pad = sim.snapshot().pad;
    let away = f64::from(first.x - pad.x).hypot(f64::from(first.y - pad.y));
    // It stops within one step of the ring.
    assert!((768.0..=768.0 + 30.0).contains(&away), "{away}");
    events.extend(until(&mut sim, |now| at_wall(now) == 4));
    // Crews pass, and stand beside it unhurt, because it strikes only the wall.
    give(&mut sim, move_crew(2, first.x, first.y));

    events.extend(until(&mut sim, |now| {
        now.waves
            .as_ref()
            .unwrap()
            .enemies
            .iter()
            .any(|enemy| enemy.at_pad)
    }));
    let struck: Vec<(u32, u32)> = wall_events(&events)
        .iter()
        .map(|said| match *said {
            WallEvent::WallStruck {
                side: at,
                damage,
                health,
                ..
            } if at == side => (damage, health),
            _ => panic!("{said:?}"),
        })
        .collect();
    let expected: Vec<(u32, u32)> = (0..60).rev().map(|health| (1, health)).collect();
    assert_eq!(struck, expected);
    assert_eq!(sim.snapshot().pad.health, 10_000);
    assert_eq!(enemy(&sim, 1).at_wall, None);
    assert_eq!(sim.snapshot().crews[1].health, 100);
}

#[test]
fn a_wall_on_another_side_holds_nobody_up() {
    let (mut sim, side, _) = calm_behind_a_wall(rules_with_walls(), 4);
    let events = until(&mut sim, |now| {
        let enemies = &now.waves.as_ref().unwrap().enemies;
        enemies.len() == 4 && enemies.iter().all(|enemy| enemy.at_pad)
    });
    assert_eq!(wall_events(&events), []);
    assert_eq!(wall(&sim, side).health, 60);
}

#[test]
fn walls_stand_until_the_wave_of_the_calm_is_beaten() {
    let mut rules = rules_with_walls();
    rules.waves.as_mut().unwrap().crew_hits_for_per_second = 100;
    let (mut sim, side, events) = calm_behind_a_wall(rules, 0);
    assert_eq!(wall_events(&events), []);
    assert_eq!(
        (wall(&sim, side).health, wall(&sim, side).to_crumble),
        (60, 40)
    );
    // Before the save, so that it holds walls that wait.
    let mut loaded = Sim::load(&sim.save("test", Land::Flat)).unwrap().0;

    // Three crews wreck each enemy as it comes to the wall.
    for sim in [&mut sim, &mut loaded] {
        for crew in 1..=3 {
            send_to_fight(sim, crew);
        }
        let events = until(sim, |now| now.waves.as_ref().unwrap().here.is_none());
        let struck = wall_events(&events)
            .iter()
            .filter(|said| matches!(said, WallEvent::WallStruck { .. }))
            .count() as u32;
        // What was struck off is part of what would have crumbled.
        let crumbled = WallEvent::WallCrumbled {
            side,
            x: wall(sim, side).x,
            y: wall(sim, side).y,
            damage: 40 - struck,
            health: 20,
        };
        assert_eq!(wall_events(&events).last(), Some(&crumbled));
        assert_eq!(
            (wall(sim, side).health, wall(sim, side).to_crumble),
            (20, 0)
        );
    }
    assert_eq!(sim, loaded);
}

#[test]
fn what_is_raised_during_a_wave_does_not_crumble_with_it() {
    let mut rules = rules_with_walls();
    // They never get to the wall in time.
    rules.waves.as_mut().unwrap().marcher.speed_per_second = 10;
    let (mut sim, side, _) = calm_behind_a_wall(rules, 0);
    let other = (side + 2) % 8;
    raise(&mut sim, 2, other);
    assert_eq!(
        (wall(&sim, other).health, wall(&sim, other).to_crumble),
        (60, 0)
    );

    // The wave is not beaten, so the old wall crumbles once calm has waited as long as it does.
    let events = until(&mut sim, |now| now.phase == Phase::Warning);
    assert_eq!(wall_events(&events).len(), 1);
    assert_eq!(wall(&sim, side).health, 20);
    assert_eq!(wall(&sim, other).health, 60);
}

#[test]
fn a_wall_that_is_down_is_not_struck_again() {
    let mut rules = rules_with_walls();
    rules.waves.as_mut().unwrap().crew_hits_for_per_second = 0;
    // The eighth hit ends it, while a third enemy waits for its turn.
    rules.waves.as_mut().unwrap().marcher.wall_damage_per_second = 8;
    let (mut sim, side, _) = calm_behind_a_wall(rules, 0);
    let events = until(&mut sim, |now| {
        let enemies = &now.waves.as_ref().unwrap().enemies;
        enemies.len() == 4 && enemies.iter().all(|enemy| enemy.at_pad)
    });
    let struck = wall_events(&events);
    assert_eq!(struck.len(), 8, "{struck:?}");
    assert!(matches!(
        struck[7],
        WallEvent::WallStruck {
            enemy: 2,
            damage: 4,
            health: 0,
            ..
        }
    ));
    assert_eq!(wall(&sim, side).health, 0);
}

#[test]
fn a_wall_does_not_stop_enemies_that_are_past_it() {
    let mut rules = rules_with_walls();
    rules.waves.as_mut().unwrap().crew_hits_for_per_second = 0;
    let marcher = &mut rules.waves.as_mut().unwrap().marcher;
    (marcher.speed_per_second, marcher.crew_damage_per_second) = (100, 0);
    let (mut sim, side, _) = calm_behind_a_wall(rules, 4);
    let side = (side + 4) % 8;
    // Between the ring and the pad.
    let away = |sim: &Sim| {
        let (enemy, pad) = (enemy(sim, 1), sim.snapshot().pad);
        f64::from(enemy.x - pad.x).hypot(f64::from(enemy.y - pad.y))
    };
    until(&mut sim, |now| {
        !now.waves.as_ref().unwrap().enemies.is_empty()
    });
    while away(&sim) > 768.0 {
        sim.advance();
    }
    let order = WallOrder::RaiseWall { crew: 2, side };
    give(&mut sim, Order::Walls(order));
    until(&mut sim, |now| {
        now.walls.as_ref().unwrap().sides[side as usize].health > 0
    });
    assert!(
        away(&sim) > 650.0,
        "it is raised before the enemy is at the pad"
    );
    let events = until(&mut sim, |now| {
        now.waves
            .as_ref()
            .unwrap()
            .enemies
            .iter()
            .any(|enemy| enemy.at_pad)
    });
    assert!(
        told(&events).any(|(_, said)| matches!(said, WaveEvent::EnemyReachedPad { enemy: 1, .. }))
    );
}

#[test]
fn walls_also_wait_for_a_wave_that_an_earlier_fall_left() {
    let mut rules = rules_with_walls();
    rules.waves.as_mut().unwrap().crew_hits_for_per_second = 0;
    let mut sim = sim_with(1, rules);
    give(&mut sim, Order::Gather { crew: 1, pile: 1 });
    until(&mut sim, |now| (now.fall, now.phase) == (5, Phase::Salvage));
    assert_eq!(waves(&sim).here.unwrap().fall, 5);
    raise(&mut sim, 1, 0);
    until(&mut sim, |now| now.fall == 6);
    assert_eq!(waves(&sim).here.unwrap().fall, 5);
    let first = wall(&sim, 0);
    assert_eq!((first.health, first.to_crumble), (60, 40));
}

/// Two walls that face each other, as calm with a wave begins. All they have is about to crumble.
fn calm_between_old_walls(health: [u32; 2]) -> Sim {
    let mut rules = rules_with_walls();
    let walls = rules.walls.as_mut().unwrap();
    (walls.crumbles, walls.health_per_metal) = (60, 2);
    let mut sim = sim_with(1, rules);
    for crew in 1..=3 {
        give(&mut sim, Order::Gather { crew, pile: crew });
    }
    until(&mut sim, |now| (now.fall, now.phase) == (2, Phase::Salvage));
    while sim.snapshot().phase == Phase::Salvage {
        for (crew, side, health) in [(1, 0, health[0]), (2, 4, health[1])] {
            let is_at_work = sim.snapshot().crews[crew as usize - 1].task == TaskKind::RaiseWall;
            let is_done = wall(&sim, side).health == health;
            if is_done && is_at_work {
                give(&mut sim, Order::ShelterCrew { crew });
            } else if !is_done && !is_at_work {
                // Again, whenever it stops short of a trap.
                give(&mut sim, Order::Walls(WallOrder::RaiseWall { crew, side }));
            }
        }
        sim.advance();
    }
    let now = [wall(&sim, 0), wall(&sim, 4)];
    assert_eq!(
        now.map(|wall| (wall.health, wall.to_crumble)),
        health.map(|all| (all, all))
    );
    sim
}

#[test]
fn what_is_about_to_crumble_is_no_part_of_a_trap() {
    let mut sim = calm_between_old_walls([32, 30]);
    assert_eq!(wall(&sim, 0).traps_with, None);
    assert_eq!(wall(&sim, 0).would_trap_with, None);
    // The first goes on to full health, all of it lasting, because nothing across would trap.
    let mut stopped = Vec::new();
    for (crew, side) in [(1, 0), (2, 4)] {
        give(&mut sim, Order::Walls(WallOrder::RaiseWall { crew, side }));
        let events = until(&mut sim, |now| {
            now.crews[crew as usize - 1].task != TaskKind::RaiseWall
        });
        stopped.extend(events.iter().filter_map(|event| match event.kind {
            EventKind::CrewFinished { reason, .. } => Some(reason),
            _ => None,
        }));
    }
    assert_eq!(stopped, [FinishedReason::Raised, FinishedReason::WouldTrap]);
    assert_eq!((wall(&sim, 0).health, wall(&sim, 0).to_crumble), (60, 0));
    assert_eq!((wall(&sim, 4).health, wall(&sim, 4).to_crumble), (50, 30));

    until(&mut sim, |now| now.phase == Phase::Warning);
    assert_eq!([wall(&sim, 0).health, wall(&sim, 4).health], [60, 20]);
    assert_eq!(wall(&sim, 0).traps_with, None);
}

#[test]
fn work_on_a_full_wall_makes_more_of_it_last() {
    let mut rules = rules_with_walls();
    let marcher = &mut rules.waves.as_mut().unwrap().marcher;
    marcher.speed_per_second = 10;
    rules.walls.as_mut().unwrap().health_per_metal = 30;
    let (mut sim, side, _) = calm_behind_a_wall(rules, 0);
    let metal = sim.snapshot().metal;
    assert_eq!(
        (wall(&sim, side).health, wall(&sim, side).to_crumble),
        (60, 40)
    );
    let order = Order::Walls(WallOrder::RaiseWall { crew: 1, side });
    give(&mut sim, order.clone());
    until(&mut sim, |now| {
        now.walls.as_ref().unwrap().sides[side as usize].to_crumble < 40
    });
    assert_eq!(
        (wall(&sim, side).health, wall(&sim, side).to_crumble),
        (60, 10)
    );
    run(&mut sim, 10);
    assert_eq!(
        (wall(&sim, side).health, wall(&sim, side).to_crumble),
        (60, 0)
    );
    assert_eq!(sim.snapshot().metal, metal - 2);
    let reason = RefusedReason::NothingToRepair;
    assert_eq!(give(&mut sim, order), [EventKind::OrderRefused { reason }]);
}

/// Flat land with a factory, which is seen from the start unless a test scouts.
const FACTORY: (i32, i32) = (2432, 7296);
const FACTORY_ID: u32 = 7;

fn rules_with_factory() -> Rules {
    let mut rules = rules_with_waves();
    let mut machines = super::machines::machine_rules();
    (machines.break_seconds, machines.turn_seconds) = (3, 1);
    machines.hit_radius = 0;
    rules.machines = Some(machines);
    rules
}

fn scouting(pad_sight: u32, goal_percent: u32) -> Option<ScoutingRules> {
    let rules = serde_json::json!({
        "pad_sight": pad_sight,
        "crew_sight": {
            "glass_desert": 5, "slag_sea": 5, "fungus_forest": 5, "polar_ice": 5,
            "canyon": 5, "megastructure": 5, "caves": 5
        },
        "building_sight": 3,
        "goal_percent": goal_percent,
        "stops_for_slag": true
    });
    Some(serde_json::from_value(rules).unwrap())
}

fn start_of(wave: &WaveView) -> (i32, i32) {
    (wave.route[0].x, wave.route[0].y)
}

fn factory(now: &Snapshot) -> Option<SiteState> {
    let mut sites = now.sites.iter().flatten();
    let factory = sites.find(|site| site.id == FACTORY_ID)?;
    Some(factory.state)
}

fn break_factory(sim: &mut Sim) -> Vec<Event> {
    give(sim, move_crew(1, FACTORY.0, FACTORY.1));
    let (crew, site) = (1, FACTORY_ID);
    give(sim, Order::Machines(MachineOrder::BreakSite { crew, site }));
    until(sim, |now| factory(now) == Some(SiteState::Broken))
}

#[test]
fn waves_come_out_of_a_factory_that_was_found() {
    let mut sim = sim_with(1, rules_with_factory());
    until(&mut sim, |now| now.fall == 2);
    let coming = waves(&sim).coming.unwrap();
    assert_eq!((coming.fall, start_of(&coming)), (3, FACTORY));
    let events = until(&mut sim, |now| {
        !now.waves.as_ref().unwrap().enemies.is_empty()
    });
    let appeared = told(&events).last().unwrap().1;
    assert!(matches!(
        appeared,
        WaveEvent::EnemyAppeared { x, y, .. } if (*x, *y) == FACTORY
    ));
    loads(&sim);
}

#[test]
fn an_announced_wave_keeps_its_way_when_the_factory_is_found() {
    let mut rules = rules_with_factory();
    rules.scouting = scouting(3, 100);
    let mut sim = sim_with(1, rules);
    until(&mut sim, |now| now.fall == 2);
    let announced = waves(&sim).coming.unwrap();
    assert_ne!(start_of(&announced), FACTORY);
    give(&mut sim, move_crew(1, FACTORY.0, FACTORY.1));
    until(&mut sim, |now| factory(now).is_some());
    assert_eq!(sim.snapshot().fall, 2);
    assert_eq!(waves(&sim).coming.unwrap(), announced);
    loads(&sim);
    until(&mut sim, |now| now.fall == 3);
    assert_eq!(waves(&sim).here.unwrap().route, announced.route);
    until(&mut sim, |now| now.fall == 4);
    assert_eq!(start_of(&waves(&sim).coming.unwrap()), FACTORY);
    loads(&sim);
}

#[test]
fn ending_the_factory_halves_waves_and_later_ones_come_from_the_edge() {
    let mut rules = rules_with_factory();
    rules.waves.as_mut().unwrap().first_count = 5;
    let mut whole = sim_with(1, rules.clone());
    let mut sim = sim_with(1, rules);
    until(&mut sim, |now| now.fall == 2);
    let before = waves(&sim).coming.unwrap();
    assert_eq!(before.count, 5);
    let events = break_factory(&mut sim);
    // The one that was announced is halved too, and keeps its way.
    assert_eq!(forecasts(&events), [(3, false, 3)]);
    let after = waves(&sim).coming.unwrap();
    assert_eq!((after.count, &after.route), (3, &before.route));
    loads(&sim);
    until(&mut sim, |now| now.fall == 3);
    assert_eq!(waves(&sim).here.unwrap().count, 3);
    loads(&sim);
    // The last stand is no exception.
    for (sim, count) in [(&mut whole, 13), (&mut sim, 7)] {
        until(sim, |now| (now.fall, now.phase) == (6, Phase::Warning));
        let here = waves(sim).here.unwrap();
        assert_eq!((here.last_stand, here.count), (true, count));
        assert_eq!(start_of(&here) == FACTORY, count == 13);
    }
}

#[test]
fn a_wave_that_walks_keeps_its_size_when_the_factory_ends() {
    let mut rules = rules_with_factory();
    let waves_rules = rules.waves.as_mut().unwrap();
    waves_rules.crew_hits_for_per_second = 0;
    waves_rules.marcher.crew_damage_per_second = 0;
    let mut sim = sim_with(1, rules);
    until(&mut sim, |now| now.fall == 3);
    let events = break_factory(&mut sim);
    let here = waves(&sim).here.unwrap();
    assert_eq!((here.fall, here.count), (3, 4));
    assert_eq!(forecasts(&events), []);
    loads(&sim);
    until(&mut sim, |now| {
        now.waves.as_ref().unwrap().enemies.len() == 4
    });
    loads(&sim);
}

#[test]
fn a_wave_that_was_whole_is_beaten_whole_after_the_factory_ended() {
    let mut rules = rules_with_factory();
    let waves_rules = rules.waves.as_mut().unwrap();
    waves_rules.crew_hits_for_per_second = 100;
    waves_rules.marcher.crew_damage_per_second = 0;
    let mut sim = sim_with(1, rules);
    until(&mut sim, |now| now.fall == 3);
    break_factory(&mut sim);
    for crew in [2, 3] {
        send_to_fight(&mut sim, crew);
    }
    let events = until(&mut sim, |now| now.waves.as_ref().unwrap().here.is_none());
    let beaten = told(&events).find_map(|(_, event)| match event {
        WaveEvent::WaveBeaten { fall, count, .. } => Some((*fall, *count)),
        _ => None,
    });
    assert_eq!(beaten, Some((3, 4)));
}

/// The wave of fall 3 starts in the very step in which a crew breaks the factory.
#[test]
fn a_factory_that_ends_as_a_wave_starts_makes_it_smaller() {
    let start = sim_at(rules_with_factory(), 3, Phase::Calm).step();
    let sizes: Vec<u32> = (20..=40)
        .filter_map(|before| {
            let mut sim = sim_with(1, rules_with_factory());
            give(&mut sim, move_crew(1, FACTORY.0, FACTORY.1));
            let wait = start - before;
            run(&mut sim, wait);
            let (crew, site) = (1, FACTORY_ID);
            give(
                &mut sim,
                Order::Machines(MachineOrder::BreakSite { crew, site }),
            );
            until(&mut sim, |now| factory(now) == Some(SiteState::Broken));
            let here = waves(&sim).here;
            (sim.step() == start).then(|| here.unwrap().count)
        })
        .collect();
    assert_eq!(sizes, [2]);
}

#[test]
fn slag_can_end_the_factory_and_the_run_at_once() {
    let mut rules = rules_with_factory();
    rules.falls.blast_radius_per_size = MAP_SIZE;
    rules.pad.health = 1;
    rules.shields.start.clear();
    let machines = rules.machines.as_mut().unwrap();
    (machines.hit_radius, machines.factory.damage_per_size) = (20_000, 100);
    let mut sim = sim_with(1, rules);
    while sim.outcome().is_none() {
        assert_eq!(factory(&sim.snapshot()), Some(SiteState::Working));
        sim.advance();
    }
    assert_eq!(factory(&sim.snapshot()), Some(SiteState::Broken));
    loads(&sim);
}

#[test]
fn the_last_stand_can_be_called_once_the_factory_is_gone_and_is_smaller() {
    let mut rules = rules_with_factory();
    rules.stages = Some(StageRules {
        falls_to_call: 8,
        last_fall: 12,
        waves_to_call: 0,
        player_calls: true,
    });
    // The same land with nothing that holds it, so the call is there from the start.
    let mut free = sim_with(
        1,
        Rules {
            machines: None,
            ..rules.clone()
        },
    );
    until(&mut free, |now| now.fall == 4);
    let whole = waves(&free).if_called.unwrap();

    let mut sim = sim_with(1, rules);
    until(&mut sim, |now| now.fall == 4);
    // The factory still holds the region.
    assert_eq!(waves(&sim).if_called, None);
    break_factory(&mut sim);
    // The region becomes secure in the step after.
    run(&mut sim, 1);
    assert_eq!(sim.snapshot().fall, 4);
    let half = waves(&sim).if_called.unwrap();
    assert_eq!(half.count, whole.count.div_ceil(2));
    // This fall was announced while the factory worked.
    assert_eq!(start_of(&half), FACTORY);
    loads(&sim);
}

#[test]
fn slag_on_a_hidden_factory_tells_why_fewer_come_but_not_where_it_was() {
    let weakened = |events: &[Event]| {
        told(events)
            .filter(|(_, event)| **event == WaveEvent::WavesWeakened)
            .count()
    };
    let mut rules = rules_with_factory();
    rules.falls.first_slag = 12;
    rules.crews.damage_per_size = 0;
    let machines = rules.machines.as_mut().unwrap();
    machines.hit_radius = 20_000;
    machines.small_site.damage_per_size = 0;

    // A factory the player knows says so itself.
    let mut known = sim_with(1, rules.clone());
    let events = until(&mut known, |now| now.fall == 2);
    assert_eq!(factory(&known.snapshot()), Some(SiteState::Broken));
    assert_eq!(weakened(&events), 0);

    rules.scouting = scouting(3, 100);
    let mut hidden = sim_with(1, rules.clone());
    let events = until(&mut hidden, |now| now.fall == 2);
    assert_eq!(factory(&hidden.snapshot()), None);
    assert_eq!(weakened(&events), 1);
    let machines = |event: &&Event| matches!(event.kind, EventKind::Machines(_));
    assert_eq!(events.iter().filter(machines).count(), 0);
    assert_eq!(waves(&hidden).coming.unwrap().count, 2);
    loads(&hidden);

    // Waves of one machine can't shrink, so there is nothing to tell.
    let waves_rules = rules.waves.as_mut().unwrap();
    (waves_rules.first_count, waves_rules.most_enemies) = (1, 1);
    let mut small = sim_with(1, rules.clone());
    let events = until(&mut small, |now| now.fall == 2);
    assert_eq!(waves(&small).coming.unwrap().count, 1);
    assert_eq!(weakened(&events), 0);

    // Nor with no wave left to come.
    rules.waves = rules_with_waves().waves;
    rules.falls.count = 1;
    let mut last = sim_with(1, rules);
    let events = until(&mut last, |now| now.outcome.is_some());
    assert_eq!(factory(&last.snapshot()), None);
    assert_eq!(weakened(&events), 0);
}

/// The region becomes secure so late that only the coming fall is left to call.
#[test]
fn a_last_stand_that_is_sure_only_now_is_announced_anew() {
    let mut rules = rules_with_waves();
    rules.scouting = scouting(1, 8);
    rules.stages = Some(StageRules {
        falls_to_call: 1,
        last_fall: 12,
        waves_to_call: 0,
        player_calls: true,
    });
    rules.crews.damage_per_size = 0;
    rules.pad.damage_per_size = 0;
    let mut sim = sim_with(3, rules);
    until(&mut sim, |now| now.fall == 2);
    assert!(!waves(&sim).coming.unwrap().last_stand);
    give(&mut sim, move_crew(1, 1000, 1000));
    let events = until(&mut sim, |now| {
        let coming = now.waves.as_ref().and_then(|waves| waves.coming.as_ref());
        coming.is_some_and(|wave| wave.last_stand)
    });
    let coming = waves(&sim).coming.unwrap();
    assert_eq!((coming.fall, sim.snapshot().phase), (2, Phase::Calm));
    assert_eq!(forecasts(&events), [(2, true, coming.count)]);
}

pub(super) fn rules_with_fog_of_war(sight: u32) -> Rules {
    with_fog_of_war(rules_with_waves(), sight)
}

pub(super) fn with_fog_of_war(mut rules: Rules, sight: u32) -> Rules {
    rules.scouting = serde_json::from_value(serde_json::json!({
        "pad_sight": sight,
        "crew_sight": {
            "glass_desert": sight, "slag_sea": sight, "fungus_forest": sight, "polar_ice": sight,
            "canyon": sight, "megastructure": sight, "caves": sight
        },
        "goal_percent": 100,
        "stops_for_slag": true,
        "building_sight": sight
    }))
    .unwrap();
    rules
}

#[test]
fn only_enemies_in_view_are_shown() {
    let (mut open, mut fog) = (
        sim_at(rules_with_waves(), 3, Phase::Calm),
        sim_at(rules_with_fog_of_war(5), 3, Phase::Calm),
    );
    let (mut hidden, mut shown) = (0, 0);
    let mut appeared = std::collections::BTreeSet::new();
    for _ in 0..600 {
        open.advance();
        let events = fog.advance();
        for (_, said) in told(&events) {
            if let WaveEvent::EnemyAppeared { enemy, .. } = said {
                assert!(appeared.insert(*enemy), "told once");
            }
        }
        let (all, seen) = (waves(&open), waves(&fog));
        let in_view = fog.in_view();
        let is_shown = |enemy: &EnemyView| {
            enemy.at_pad || in_view[(enemy.y / 256 * 64 + enemy.x / 256) as usize] == 1
        };
        let expected: Vec<_> = all.enemies.iter().filter(|one| is_shown(one)).collect();
        assert_eq!(seen.enemies.iter().collect::<Vec<_>>(), expected);
        assert!(
            seen.enemies
                .iter()
                .all(|enemy| appeared.contains(&enemy.id))
        );
        let (Some(here), Some(known)) = (all.here, seen.here) else {
            continue;
        };
        assert_eq!(known.left, here.to_come + all.enemies.len() as u32);
        assert_eq!(known, here, "the wave and its way are always known");
        hidden += all.enemies.len() - expected.len();
        shown += expected.len();
    }
    assert!(hidden > 0 && shown > 0);
}

/// Sight is shorter than an enemy's reach here.
#[test]
fn an_enemy_that_can_hit_a_crew_is_shown() {
    let mut rules = rules_with_fog_of_war(1);
    rules.waves.as_mut().unwrap().marcher.reach = 1500;
    let mut sim = sim_at(rules, 3, Phase::Calm);
    let route = waves(&sim).here.unwrap().route;
    give(&mut sim, move_crew(1, route[1].x, route[1].y));
    let mut hits = 0;
    let mut appeared = std::collections::BTreeSet::new();
    for _ in 0..600 {
        let events = sim.advance();
        let in_view = sim.in_view();
        for (_, said) in told(&events) {
            match said {
                WaveEvent::EnemyAppeared { enemy, .. } => {
                    appeared.insert(*enemy);
                }
                WaveEvent::EnemyHitCrew { enemy: id, .. } => {
                    assert!(appeared.contains(id));
                    let at = enemy(&sim, *id);
                    hits += u32::from(in_view[(at.y / 256 * 64 + at.x / 256) as usize] == 0);
                }
                _ => {}
            }
        }
    }
    assert!(hits > 0);
}

#[test]
fn slag_wrecks_an_enemy_out_of_view_without_a_word() {
    let mut rules = rules_with_fog_of_war(1);
    rules.falls.first_slag = 10;
    rules.falls.blast_radius_per_size = 2000;
    rules.crews.damage_per_size = 0;
    rules.pad.damage_per_size = 0;
    let wave = rules.waves.as_mut().unwrap();
    wave.reaches_pad_at_fall_percent = 100;
    wave.through_a_fall_every = 1;
    let mut silent = 0;
    for seed in 0..10 {
        let mut sim = sim_with(seed, rules.clone());
        while sim.outcome().is_none() {
            let left = waves(&sim).here.map(|wave| wave.left);
            let known: Vec<_> = waves(&sim).enemies.iter().map(|enemy| enemy.id).collect();
            let events = sim.advance();
            let now = waves(&sim).here.map(|wave| wave.left);
            let mut wrecks = 0;
            for (_, said) in told(&events) {
                if let WaveEvent::EnemyWrecked { enemy, .. } = said {
                    let new = |(_, said): (u32, &WaveEvent)| matches!(said, WaveEvent::EnemyAppeared { enemy: id, .. } if id == enemy);
                    assert!(known.contains(enemy) || told(&events).any(new));
                    wrecks += 1;
                }
            }
            if let (Some(left), Some(now)) = (left, now) {
                silent += left.saturating_sub(now).saturating_sub(wrecks);
            }
        }
    }
    assert!(silent > 0);
}

#[test]
fn an_enemy_at_the_pad_is_shown_however_short_the_sight() {
    let mut sim = sim_at(rules_with_fog_of_war(1), 3, Phase::Calm);
    // Not at the edge of the pad, where a crew would see it too.
    let pad = sim.snapshot().pad;
    for crew in 1..=3 {
        give(&mut sim, move_crew(crew, pad.x, pad.y));
    }
    let at_pad = |sim: &slagfall_sim::Snapshot| {
        let enemies = &sim.waves.as_ref().unwrap().enemies;
        enemies.iter().any(|enemy| enemy.at_pad)
    };
    let events = until(&mut sim, at_pad);
    let first = told(&events).find_map(|(_, said)| match said {
        WaveEvent::EnemyAppeared { enemy, .. } => Some(*enemy),
        _ => None,
    });
    let enemy = enemy(&sim, first.unwrap());
    assert!(enemy.at_pad);
    assert_eq!(
        sim.in_view()[(enemy.y / 256 * 64 + enemy.x / 256) as usize],
        0
    );
}

#[test]
fn an_enemy_that_a_wall_holds_up_is_shown() {
    let mut rules = rules_with_walls();
    rules.scouting = rules_with_fog_of_war(1).scouting;
    let (mut sim, ..) = calm_behind_a_wall(rules, 0);
    let pad = sim.snapshot().pad;
    for crew in 1..=3 {
        give(&mut sim, move_crew(crew, pad.x, pad.y));
    }
    let events = until(&mut sim, |now| {
        let enemies = &now.waves.as_ref().unwrap().enemies;
        enemies.iter().any(|enemy| enemy.at_wall.is_some())
    });
    let appeared = |said: &WaveEvent| matches!(said, WaveEvent::EnemyAppeared { enemy: 1, .. });
    assert_eq!(told(&events).filter(|(_, said)| appeared(said)).count(), 1);
    let first = enemy(&sim, 1);
    let in_view = sim.in_view();
    assert_eq!(in_view[(first.y / 256 * 64 + first.x / 256) as usize], 0);
}

pub(super) fn on_show(sim: &Sim) -> BTreeSet<u32> {
    let enemies = waves(sim).enemies.into_iter();
    enemies.map(|enemy| enemy.id).collect()
}

/// Which enemies these events name, of those that something was said of.
fn named(events: &[Event], which: impl Fn(&WaveEvent) -> Option<u32>) -> BTreeSet<u32> {
    told(events).filter_map(|(_, said)| which(said)).collect()
}

fn appeared(said: &WaveEvent) -> Option<u32> {
    match said {
        WaveEvent::EnemyAppeared { enemy, .. } => Some(*enemy),
        _ => None,
    }
}

fn wrecked(said: &WaveEvent) -> Option<u32> {
    match said {
        WaveEvent::EnemyWrecked { enemy, .. } => Some(*enemy),
        _ => None,
    }
}

/// Half of the first line that the wave walks.
fn on_the_way(sim: &Sim) -> (i32, i32) {
    let route = waves(sim).here.unwrap().route;
    let half = |from: i32, to: i32| from + (to - from) / 2;
    (half(route[0].x, route[1].x), half(route[0].y, route[1].y))
}

/// Crew 1 stands where the wave passes, and nobody else is near.
fn with_a_crew_on_the_way(mut rules: Rules, fall: u32, phase: Phase) -> Sim {
    rules.crews.speed_per_second = MAP_SIZE;
    let mut sim = sim_at(rules, fall, phase);
    let pad = sim.snapshot().pad;
    let (x, y) = on_the_way(&sim);
    give(&mut sim, move_crew(1, x, y));
    for crew in 2..=3 {
        give(&mut sim, move_crew(crew, pad.x, pad.y));
    }
    sim
}

#[test]
fn an_order_that_brings_an_enemy_into_view_says_so() {
    let mut rules = super::buildings::with_buildings(rules_with_fog_of_war(4));
    rules.scouting.as_mut().unwrap().building_sight = 16;
    rules.crews.speed_per_second = MAP_SIZE;
    let mut sim = sim_with(1, rules);
    let pile = super::sim(1).snapshot().piles[0].clone();
    give(&mut sim, move_crew(1, pile.x, pile.y));
    run(&mut sim, 20);
    let gather = Order::Gather {
        crew: 1,
        pile: pile.id,
    };
    give(&mut sim, gather);
    until(&mut sim, |now| now.fall == 3);
    let (x, y) = on_the_way(&sim);
    // Enemies are in view only on ground that was seen, so crew 1 walks their way first.
    let route = waves(&sim).here.unwrap().route;
    for corner in &route[..2] {
        give(&mut sim, move_crew(1, corner.x, corner.y));
        run(&mut sim, 20);
    }
    give(&mut sim, Order::ShelterCrew { crew: 1 });
    // All have set off, and none is near the pad yet.
    until(&mut sim, |now| {
        let waves = now.waves.as_ref().unwrap();
        waves.here.as_ref().unwrap().to_come == 0
    });
    let before = on_show(&sim);
    let answer = sim.command(&Command {
        step: sim.step(),
        order: super::buildings::place("shed", x, y),
    });
    assert!(
        matches!(answer[0].kind, EventKind::Buildings(_)),
        "{answer:?}"
    );
    let new: BTreeSet<u32> = on_show(&sim).difference(&before).copied().collect();
    assert!(!new.is_empty());
    assert_eq!(named(&answer, appeared), new);
}

#[test]
fn an_enemy_stays_on_show_as_it_brings_down_the_crew_that_saw_it() {
    let mut rules = rules_with_fog_of_war(1);
    rules.waves.as_mut().unwrap().marcher.crew_damage_per_second = 1000;
    let mut sim = with_a_crew_on_the_way(rules, 3, Phase::Calm);
    let hit = |said: &WaveEvent| match said {
        WaveEvent::EnemyHitCrew { enemy, health, .. } => {
            assert_eq!(*health, 0);
            Some(*enemy)
        }
        _ => None,
    };
    let mut by = BTreeSet::new();
    while by.is_empty() {
        assert_eq!(sim.outcome(), None);
        by = named(&sim.advance(), hit);
        assert!(on_show(&sim).is_superset(&by));
    }
    sim.advance();
    assert!(on_show(&sim).is_disjoint(&by), "nobody sees it any more");
}

#[test]
fn slag_that_brings_down_the_crew_too_still_says_what_it_wrecks() {
    let mut rules = rules_with_fog_of_war(1);
    rules.falls.blast_radius_per_size = 16_384;
    rules.pad.damage_per_size = 0;
    rules.crews.damage_per_size = 1000;
    rules.shields.start.clear();
    let crew_sight = &mut rules.scouting.as_mut().unwrap().crew_sight;
    crew_sight.glass_desert = 20;
    let wave = rules.waves.as_mut().unwrap();
    (wave.first_fall, wave.through_a_fall_every) = (2, 1);
    wave.marcher.damage_per_size = 1000;
    wave.marcher.crew_damage_per_second = 0;
    let mut sim = with_a_crew_on_the_way(rules, 2, Phase::Warning);
    let mut wrecks = 0;
    while wrecks == 0 {
        assert_eq!(sim.outcome(), None);
        let before = on_show(&sim);
        let events = sim.advance();
        let gone: BTreeSet<u32> = before.difference(&on_show(&sim)).copied().collect();
        if events
            .iter()
            .any(|event| matches!(event.kind, EventKind::SlagLanded { .. }))
        {
            assert_eq!(sim.snapshot().crews[0].health, 0);
            assert!(!gone.is_empty());
            assert!(named(&events, wrecked).is_superset(&gone));
            wrecks = gone.len();
        }
    }
}

#[test]
fn a_crew_that_comes_back_as_calm_begins_sees_enemies_at_once() {
    let mut rules = rules_with_fog_of_war(1);
    rules.falls.blast_radius_per_size = 16_384;
    rules.pad.damage_per_size = 0;
    rules.crews.damage_per_size = 1000;
    rules.shields.start.clear();
    let crew_sight = &mut rules.scouting.as_mut().unwrap().crew_sight;
    crew_sight.glass_desert = 64;
    let wave = rules.waves.as_mut().unwrap();
    (wave.first_fall, wave.through_a_fall_every) = (2, 1);
    wave.marcher.damage_per_size = 0;
    // So slow that they are still on their way.
    wave.marcher.speed_per_second = 10;
    let mut sim = sim_at(rules, 2, Phase::Salvage);
    assert!(sim.snapshot().crews.iter().all(|crew| crew.health == 0));
    while sim.snapshot().phase_ends_at_step > sim.step() + 1 {
        sim.advance();
        assert!(on_show(&sim).is_empty());
    }
    sim.advance();
    assert_eq!(sim.snapshot().phase, Phase::Calm);
    assert!(!on_show(&sim).is_empty());
    assert_eq!(
        waves(&sim).enemies.len() as u32,
        waves(&sim).here.unwrap().left
    );
}

/// Nobody fights here, so every wave is over only because its time runs out.
#[test]
fn the_last_stand_can_be_called_once_enough_waves_are_over() {
    let mut firsts = Vec::new();
    for last_fall in [2, 5, 8] {
        let mut rules = rules_with_waves();
        rules.pad.damage_per_size = 0;
        rules.stages = Some(StageRules {
            falls_to_call: last_fall,
            last_fall,
            waves_to_call: 2,
            player_calls: true,
        });
        let mut sim = sim_with(1, rules);
        sim.advance();
        loop {
            let now = sim.snapshot();
            let stages = now.stages.unwrap();
            if stages.can_call_proving_fall {
                firsts.push((last_fall, now.fall));
                let said = call_last_stand(&mut sim);
                assert!(!matches!(said[0].kind, EventKind::OrderRefused { .. }));
                break;
            }
            if now.phase == Phase::Calm {
                assert!(stages.waves_before_call > 0 && waves(&sim).if_called.is_none());
                let said = call_last_stand(&mut sim);
                let reason = RefusedReason::WavesToCome;
                assert_eq!(said[0].kind, EventKind::OrderRefused { reason });
            }
            assert_eq!(sim.outcome(), None);
            sim.advance();
        }
    }
    // Waves come with falls 3, 5 and 7. Two falls have none to wait for, and five only one.
    assert_eq!(firsts, [(2, 1), (5, 4), (8, 6)]);
}

#[test]
fn a_wave_that_is_beaten_counts_at_once_and_one_that_is_here_does_not() {
    let mut rules = staged(12).rules().clone();
    rules.stages.as_mut().unwrap().waves_to_call = 1;
    rules.waves.as_mut().unwrap().crew_hits_for_per_second = 1000;
    let mut sim = sim_at(rules, 3, Phase::Calm);
    for crew in 1..=3 {
        send_to_fight(&mut sim, crew);
    }
    until(&mut sim, |now| {
        let waves = now.waves.as_ref().unwrap();
        let can_call = now.stages.as_ref().unwrap().can_call_proving_fall;
        assert_eq!(can_call, waves.here.is_none());
        can_call
    });
    assert_eq!(
        (sim.snapshot().fall, sim.snapshot().phase),
        (3, Phase::Calm)
    );
}

/// A flare in fall 5, whose wave comes through the fall, or in an earlier one.
fn rules_with_waves_in_a_flare(fall: u32) -> Rules {
    let flare = super::weather::rules_with_flare(1);
    let mut rules = rules_with_waves();
    (rules.weather, rules.power) = (flare.weather, flare.power);
    rules.buildings = flare.buildings;
    rules.weather.as_mut().unwrap().first_fall = fall;
    // So that some have set off as the fall begins, and some have not.
    rules.waves.as_mut().unwrap().gap_seconds = 8;
    rules
}

#[test]
fn a_flare_stops_machines_on_their_way_while_slag_comes_down() {
    let mut sim = sim_at(rules_with_waves_in_a_flare(5), 5, Phase::Warning);
    until(&mut sim, |now| now.phase == Phase::Fall);
    let before = waves(&sim);
    assert!(!before.enemies.is_empty() && before.here.as_ref().unwrap().to_come > 0);
    assert!(before.enemies.iter().all(|one| one.stopped && !one.at_pad));
    let one = &before.enemies[0];
    give(&mut sim, move_crew(1, one.x, one.y));
    let places = |waves: &WavesView| -> Vec<_> {
        let all = waves.enemies.iter();
        all.map(|one| (one.id, one.x, one.y)).collect()
    };
    let events = until(&mut sim, |now| {
        let now_there = now.waves.as_ref().unwrap();
        if now.phase == Phase::Fall {
            assert_eq!(
                now_there.here.as_ref().unwrap().to_come,
                before.here.as_ref().unwrap().to_come
            );
            let there = places(now_there);
            assert!(there.iter().all(|one| places(&before).contains(one)));
        }
        now.phase == Phase::Salvage
    });
    // They go on in the step in which the salvage begins.
    let ends = events.last().unwrap().step;
    let hit = told(&events)
        .any(|(step, said)| step < ends && matches!(said, WaveEvent::EnemyHitCrew { .. }));
    let fought = told(&events).any(|(_, said)| matches!(said, WaveEvent::EnemyHurt { .. }));
    assert!(fought && !hit, "{events:?}");
    // Then they go on.
    assert!(waves(&sim).enemies.iter().all(|one| !one.stopped));
    let reached = |said: &WaveEvent| matches!(said, WaveEvent::EnemyReachedPad { .. });
    let events = until(&mut sim, |now| {
        now.waves
            .as_ref()
            .unwrap()
            .enemies
            .iter()
            .any(|one| one.at_pad)
    });
    assert!(told(&events).any(|(_, said)| reached(said)));
}

#[test]
fn machines_at_the_pad_go_on_in_a_flare() {
    let mut sim = sim_at(rules_with_waves_in_a_flare(3), 3, Phase::Fall);
    let there = waves(&sim).enemies;
    assert!(!there.is_empty() && there.iter().all(|one| one.at_pad && !one.stopped));
    let health = sim.snapshot().pad.health;
    run(&mut sim, 20);
    assert!(sim.snapshot().pad.health < health);
}

/// A wave with a short way would set off during the fall.
#[test]
fn no_machine_sets_off_while_a_flare_stops_them() {
    let mut late = 0;
    for seed in 0..40 {
        let start = |rules: Rules| {
            let mut sim = sim_with(seed, rules);
            let events = until(&mut sim, |now| (now.fall, now.phase) == (5, Phase::Warning));
            let started = told(&events).last().unwrap().1.clone();
            let WaveEvent::WaveStarted {
                sets_off_at_step, ..
            } = started
            else {
                panic!("{started:?}");
            };
            (sim, sets_off_at_step)
        };
        let mut rules = rules_with_waves_in_a_flare(5);
        rules.waves.as_mut().unwrap().reaches_pad_at_fall_percent = 90;
        rules.waves.as_mut().unwrap().marcher.speed_per_second = 600;
        let mut plain = rules.clone();
        plain.weather = None;
        let (mut sim, sets_off) = start(rules);
        let (usual, falls) = (start(plain).1, sim.snapshot().phase_ends_at_step);
        if usual < falls {
            assert_eq!(sets_off, usual, "seed {seed}");
            continue;
        }
        late += 1;
        until(&mut sim, |now| now.phase == Phase::Salvage);
        assert_eq!(sim.step(), sets_off, "seed {seed}");
        assert_eq!(waves(&sim).enemies.len(), 1, "seed {seed}");
    }
    assert!(late > 0, "every way was long");
}

#[test]
fn a_run_can_be_saved_while_a_flare_stops_machines() {
    let mut sim = sim_at(rules_with_waves_in_a_flare(5), 5, Phase::Warning);
    while sim.snapshot().phase != Phase::Calm {
        sim.advance();
        loads(&sim);
    }
}

/// Every place of the gap meets the fall in some run, so one is also due as the warning ends.
#[test]
fn machines_keep_their_distance_when_a_flare_stops_them() {
    let (mut due_as_it_ends, mut cut_by_the_fall) = (0, 0);
    for percent in 60..=100 {
        let mut rules = rules_with_waves_in_a_flare(5);
        let waves_rules = rules.waves.as_mut().unwrap();
        waves_rules.reaches_pad_at_fall_percent = percent;
        waves_rules.gap_seconds = 2;
        let gap = 2 * STEPS_PER_SECOND;
        let mut sim = sim_at(rules, 5, Phase::Warning);
        let falls = sim.snapshot().phase_ends_at_step;
        let mut appeared = Vec::new();
        while waves(&sim).here.is_some_and(|here| here.to_come > 0) {
            let sent = waves(&sim).here.unwrap().to_come;
            sim.advance();
            if waves(&sim).here.is_some_and(|here| here.to_come < sent) {
                appeared.push(sim.step());
            }
        }
        let fall = 30 * STEPS_PER_SECOND;
        assert!(
            appeared
                .iter()
                .all(|step| !(falls + 1..falls + fall).contains(step))
        );
        due_as_it_ends += u32::from(appeared.contains(&falls));
        for two in appeared.windows(2) {
            // The fall itself does not count: nobody walks in it.
            let over_it = two[0] <= falls && two[1] > falls;
            cut_by_the_fall += u32::from(over_it);
            let stood = if over_it { fall - 1 } else { 0 };
            assert_eq!(
                two[1] - two[0],
                gap + stood,
                "{percent}: {appeared:?}, {falls}"
            );
        }
    }
    assert!(due_as_it_ends > 0 && cut_by_the_fall > 0);
}

#[test]
fn the_first_machine_may_set_off_as_the_warning_ends_before_a_flare() {
    let sets_off_as_it_ends = (280..300).any(|speed| {
        let mut rules = rules_with_waves_in_a_flare(5);
        let waves_rules = rules.waves.as_mut().unwrap();
        waves_rules.reaches_pad_at_fall_percent = 97;
        waves_rules.marcher.speed_per_second = speed;
        let mut sim = sim_at(rules, 5, Phase::Warning);
        let falls = sim.snapshot().phase_ends_at_step;
        while sim.step() < falls {
            sim.advance();
        }
        let here = waves(&sim).here.unwrap();
        waves(&sim).enemies.len() == 1 && here.to_come + 1 == here.count && {
            let one = &waves(&sim).enemies[0];
            (one.x, one.y) == (here.route[0].x, here.route[0].y)
        }
    });
    assert!(sets_off_as_it_ends);
}

#[test]
fn a_run_with_enemies_still_there_cannot_be_ended() {
    let mut rules = rules_with_waves();
    rules.falls.count = 3;
    let mut sim = sim_at(rules.clone(), 3, Phase::Salvage);
    assert!(waves(&sim).here.is_some());
    assert!(!sim.snapshot().can_finish);
    let refused = EventKind::OrderRefused {
        reason: RefusedReason::NotNow,
    };
    assert_eq!(give(&mut sim, Order::FinishRun), [refused]);

    // Slag wrecks each enemy it hits, and crews the rest.
    let strong = rules.waves.as_mut().unwrap();
    (strong.marcher.health, strong.crew_hits_for_per_second) = (1, 100);
    strong.idle_crews_defend = true;
    let mut sim = sim_at(rules, 3, Phase::Salvage);
    until(&mut sim, |now| now.can_finish);
    assert!(waves(&sim).here.is_none());
}

/// Waves as shipped too, because fighters need them.
fn rules_with_shipped_fighters() -> Rules {
    let on = |name: &str| match name {
        "fighters" | "waves" => content(name).replacen("\"on\": false", "\"on\": true", 1),
        _ => content(name),
    };
    Rules::from_files(on).unwrap()
}

/// A while after the first hit, the health of a fighter that stands this far from the outpost, and
/// that of the wall before it.
fn hit_behind_a_wall(away: f64) -> (u32, u32) {
    let mut rules = rules_with_walls();
    rules.fighters = rules_with_shipped_fighters().fighters;
    let fighters = rules.fighters.as_mut().unwrap();
    (
        fighters.damage_per_second,
        fighters.crew_hits_for_per_second,
    ) = (0, 0);
    let (mut sim, side, _) = calm_behind_a_wall(rules, 0);
    let pad = sim.snapshot().pad;
    let route = waves(&sim).here.unwrap().route;
    let from = &route[route.len() - 2];
    let (dx, dy) = (f64::from(from.x - pad.x), f64::from(from.y - pad.y));
    let part = away / dx.hypot(dy);
    let (x, y) = (pad.x + (dx * part) as i32, pad.y + (dy * part) as i32);
    let order = FighterOrder::SendFighters {
        fighters: vec![1],
        x,
        y,
    };
    give(&mut sim, Order::Fighters(order));
    until(&mut sim, |now| {
        now.fighters.as_ref().unwrap().all[0].health < 150
            || now.walls.as_ref().unwrap().sides[side as usize].health < 60
    });
    run(&mut sim, 100);
    (
        sim.snapshot().fighters.unwrap().all[0].health,
        wall(&sim, side).health,
    )
}

#[test]
fn a_wall_also_keeps_enemies_from_a_fighter_behind_it() {
    for away in [0.0, 300.0, 500.0, 640.0, 740.0] {
        let (fighter, wall) = hit_behind_a_wall(away);
        assert_eq!(fighter, 150, "{away} from the outpost");
        assert!(wall < 60, "{away} from the outpost: {wall}");
    }
}

#[test]
fn a_flare_stops_machines_from_hitting_a_fighter() {
    let mut rules = rules_with_waves_in_a_flare(5);
    rules.fighters = rules_with_shipped_fighters().fighters;
    let mut sim = sim_at(rules, 5, Phase::Warning);
    until(&mut sim, |now| now.phase == Phase::Fall);
    let one = waves(&sim).enemies.remove(0);
    assert!(one.stopped && !one.at_pad);
    let order = FighterOrder::SendFighters {
        fighters: vec![1],
        x: one.x,
        y: one.y,
    };
    give(&mut sim, Order::Fighters(order));
    let events = until(&mut sim, |now| now.phase == Phase::Salvage);
    let ends = events.last().unwrap().step;
    let of_fighters = events.iter().filter_map(|event| match &event.kind {
        EventKind::Fighters(said) => Some((event.step, said)),
        _ => None,
    });
    let said: Vec<_> = of_fighters.filter(|(step, _)| *step < ends).collect();
    let any = |is: fn(&FighterEvent) -> bool| said.iter().any(|(_, said)| is(said));
    assert!(any(|said| matches!(
        said,
        FighterEvent::FighterFired { .. }
    )));
    assert!(!any(|said| matches!(
        said,
        FighterEvent::EnemyHitFighter { .. }
    )));
}
