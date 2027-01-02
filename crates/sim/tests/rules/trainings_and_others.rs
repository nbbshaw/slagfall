//! How a rally and the drill get on with each other, and with what else crews can be doing.

use super::carry::with_carrying;
use super::fetching::fetch;
use super::hive::sheltering;
use super::machines::{DEPOT, rules_without_harm, sim_at_sites, turn_site};
use super::scouting::hiding_rules;
use super::trainings::{
    drilled, is_covered, place_of, rally, reaches, refused, run_to, told, train, trained,
    trainings, with_trainings,
};
use super::trucks::{take, with_truck};
use super::*;
use slagfall_sim::{
    CarryEvent, CrewView, Land, RoughRules, Snapshot, Training, TrainingEvent, ZoneView,
};

/// Who left because of which zone.
fn evacuated(events: &[Event]) -> Vec<(u32, u32)> {
    let only = told(events).into_iter().filter_map(|event| match event {
        TrainingEvent::CrewEvacuated { crew, zone, .. } => Some((crew, zone)),
        _ => None,
    });
    only.collect()
}

fn in_exact_zone<'a>(now: &'a Snapshot, at: (i32, i32)) -> Option<&'a ZoneView> {
    let mut exact = now.zones.iter().filter(|zone| !zone.rough);
    exact.find(|zone| reaches(zone, at))
}

fn crew(now: &Snapshot, id: u32) -> &CrewView {
    now.crews.iter().find(|one| one.id == id).unwrap()
}

/// A step of waiting near the end of a rally can cost the whole rest.
#[test]
fn a_rally_never_makes_the_drill_too_late() {
    let (mut left, mut crossed) = (0, 0);
    for seed in 0..40 {
        for call in [0, 40, 60, 80, 110] {
            let mut rules = with_trainings(rules());
            rules.pad.health = 10_000;
            rules.crews.health = 10_000;
            let numbers = rules.trainings.as_mut().unwrap();
            numbers.rally.as_mut().unwrap().seconds = 10;
            let mut sim = trained(seed, rules, Training::Rally);
            run_to(&mut sim, 2 * CYCLE);
            train(&mut sim, Training::EvacuationDrill);
            give(&mut sim, move_crew(1, 9_700, 8_192));
            give(&mut sim, move_crew(2, 8_192, 6_700));
            give(&mut sim, move_crew(3, 6_900, 9_000));
            let mut gone_for = evacuated(&run_to(&mut sim, 2 * CYCLE + FALL_AT + call));
            let ends = sim.step() + 100;
            rally(&mut sim);
            while sim.snapshot().phase != Phase::Salvage {
                let before = sim.snapshot();
                let events = sim.advance();
                let now = sim.snapshot();
                let gone = evacuated(&events);
                left += gone.len();
                gone_for.extend(gone.iter().copied());
                crossed += u32::from(!gone.is_empty() && now.step + 30 > ends && now.step < ends);
                for event in &events {
                    let EventKind::SlagLanded { zone, .. } = event.kind else {
                        continue;
                    };
                    let zone = before.zones.iter().find(|one| one.zone == zone).unwrap();
                    for one in &now.crews {
                        // The drill works once a fall for each crew.
                        let mut before = gone_for.iter().filter(|(crew, _)| *crew == one.id);
                        if before.any(|(_, left)| *left != zone.zone) {
                            continue;
                        }
                        let at = (one.x, one.y);
                        assert!(
                            !reaches(zone, at) || is_covered(&now, at),
                            "seed {seed}, rally {call}: crew {} at {}",
                            one.id,
                            now.step
                        );
                    }
                }
            }
        }
    }
    assert!(left > 100 && crossed > 5, "{left} {crossed}");
}

/// Also with a rally that ends while the crew is out.
#[test]
fn a_crew_with_a_load_goes_out_again_only_if_it_can_be_back() {
    let (mut again, mut sent_home) = (0, 0);
    for seed in 0..60 {
        for call in [0, 100, 200, 300] {
            let mut rules = with_carrying(with_trainings(rules()));
            rules.carry.as_mut().unwrap().loaded_speed_percent = 100;
            rules.pad.health = 10_000;
            let mut sim = trained(seed, rules, Training::Rally);
            run_to(&mut sim, CYCLE + WARNING_AT - 300);
            let piles: Vec<u32> = sim.snapshot().piles.iter().map(|pile| pile.id).collect();
            for (crew, pile) in (1..=3).zip(piles) {
                give(&mut sim, Order::Gather { crew, pile });
            }
            run_to(&mut sim, CYCLE + WARNING_AT + call);
            rally(&mut sim);
            let mut went = [false; 3];
            while sim.step() < CYCLE + FALL_AT {
                for event in sim.advance() {
                    if let EventKind::Carry(CarryEvent::LoadDelivered {
                        crew,
                        back_to_pile: Some(_),
                        ..
                    }) = event.kind
                    {
                        went[crew as usize - 1] = true;
                        again += 1;
                    }
                }
                let now = sim.snapshot();
                for one in &now.crews {
                    let leave_by = one.load.as_ref().unwrap().leave_by_step;
                    if leave_by == Some(now.step) && went[one.id as usize - 1] {
                        give(&mut sim, Order::ShelterCrew { crew: one.id });
                        sent_home += 1;
                    }
                }
            }
            let now = sim.snapshot();
            for one in now.crews.iter().filter(|one| went[one.id as usize - 1]) {
                let home = (one.x, one.y) == (now.pad.x, now.pad.y);
                assert!(home, "seed {seed}, rally {call}: crew {}", one.id);
            }
        }
    }
    assert!(again > 20 && sent_home > 20, "{again} {sent_home}");
}

#[test]
fn a_driver_gets_nothing_from_a_rally() {
    let mut rules = rules();
    rules.phases.calm_seconds = vec![100];
    rules.trainings = with_trainings(rules.clone()).trainings;
    rules.falls.blast_radius_per_size = 0;
    rules.pad.health = 10_000;
    let mut sim = with_truck(rules);
    give(&mut sim, take(1, 1));
    until_phase(&mut sim, 2, Phase::Calm);
    train(&mut sim, Training::Rally);
    until_phase(&mut sim, 2, Phase::Warning);
    let way = |sim: &mut Sim, steps| {
        let (x, y) = place_of(sim, 0);
        run(sim, steps);
        let now = place_of(sim, 0);
        (now.0 - x).abs() + (now.1 - y).abs()
    };
    assert_eq!(sim.snapshot().trucks.unwrap().placed[0].driver, Some(1));
    give(&mut sim, move_crew(1, 8_320, 200));
    way(&mut sim, 1);
    let usual = way(&mut sim, 30);
    give(&mut sim, move_crew(1, 8_320, 16_000));
    give(&mut sim, move_crew(2, 8_320, 200));
    way(&mut sim, 1);
    rally(&mut sim);
    assert!(usual > 1_000, "{usual}");
    assert!(way(&mut sim, 30).abs_diff(usual) <= 2);
    // The others stand still now, and it drives on.
    give(&mut sim, move_crew(1, 8_320, 200));
    let left = trainings(&sim).rally.unwrap().ends_at_step.unwrap() - sim.step();
    run(&mut sim, left);
    give(&mut sim, move_crew(1, 8_320, 16_000));
    way(&mut sim, 1);
    assert!(way(&mut sim, 25).abs_diff(usual * 25 / 30) <= 2);
}

fn until_phase(sim: &mut Sim, fall: u32, phase: Phase) -> Vec<Event> {
    let mut events = Vec::new();
    while (sim.snapshot().fall, sim.snapshot().phase) != (fall, phase) {
        events.extend(sim.advance());
    }
    events
}

#[test]
fn a_rally_needs_somebody_who_stands() {
    let mut rules = with_trainings(rules_where_slag_hits_everything());
    rules.shields.start.clear();
    rules.pad.health = 10_000;
    rules.crews.damage_per_size = 100;
    let mut sim = trained(1, rules, Training::Rally);
    run_to(&mut sim, CYCLE + SALVAGE_AT);
    assert_eq!(health_of_crews(&sim), [0, 0, 0]);
    assert_eq!(rally(&mut sim), refused(RefusedReason::AllCrewsDown));
}

#[test]
fn nothing_can_be_called_once_the_run_has_ended() {
    let mut rules = with_trainings(rules_where_slag_hits_everything());
    rules.shields.start.clear();
    rules.pad.health = 1_000;
    rules.crews.damage_per_size = 0;
    let mut sim = trained(1, rules, Training::Rally);
    while sim.outcome().is_none() {
        sim.advance();
    }
    assert!(!trainings(&sim).rally.unwrap().ready);
    assert_eq!(rally(&mut sim), refused(RefusedReason::RunOver));
}

/// Every crew is down, and the training takes what the treatment of one would have cost.
#[test]
fn a_training_never_leaves_the_player_stuck() {
    let mut rules = with_trainings(rules_where_slag_hits_everything());
    rules.shields.start.clear();
    rules.pad.health = 10_000;
    rules.crews.damage_per_size = 100;
    rules.crews.gather_per_second = 20;
    rules.salvage.cooling_step_seconds = 1_000;
    rules.crews.speed_per_second = MAP_SIZE;
    rules.crews.treatment_cost = 1;
    let mut sim = sim_with(1, rules.clone());
    run_to(&mut sim, CYCLE);
    // The first crew comes back free, and brings in some rare metal before it goes down again.
    let piles = sim.snapshot().piles;
    let pile = piles.iter().find(|pile| pile.rare_metal > 0).unwrap().id;
    give(&mut sim, Order::Gather { crew: 1, pile });
    run_to(&mut sim, 2 * CYCLE - 1);
    let had = sim.snapshot().rare_metal;
    assert!(had > 0);
    assert_eq!(health_of_crews(&sim), [0, 0, 0]);
    rules.trainings.as_mut().unwrap().rare_metal = vec![had];
    let mut sim = sim_with(1, rules);
    run_to(&mut sim, CYCLE);
    give(&mut sim, Order::Gather { crew: 1, pile });
    run_to(&mut sim, 2 * CYCLE);
    assert_eq!(health_of_crews(&sim), [0, 0, 0]);
    let said = train(&mut sim, Training::Rally);
    assert!(matches!(said[0], EventKind::Trainings(_)), "{said:?}");
    assert!(health_of_crews(&sim)[0] > 0, "{said:?}");
}

#[test]
fn a_crew_under_a_shield_stays() {
    let mut in_danger = 0;
    for seed in 0..40 {
        let mut sim = drilled(seed, 384);
        let pad = sim.snapshot().pad;
        give(&mut sim, move_crew(1, pad.x + 800, pad.y));
        run_to(&mut sim, CYCLE + FALL_AT);
        while sim.snapshot().phase != Phase::Salvage {
            let before = sim.snapshot();
            let at = (before.crews[0].x, before.crews[0].y);
            let events = sim.advance();
            if is_covered(&before, at) && is_covered(&sim.snapshot(), at) {
                in_danger += u32::from(in_exact_zone(&before, at).is_some());
                let gone = evacuated(&events);
                assert!(gone.iter().all(|&(crew, _)| crew != 1), "seed {seed}");
            }
        }
    }
    assert!(in_danger > 100, "{in_danger}");
}

/// Where somebody is who walks on for so long, on open ground.
fn place_after(one: &CrewView, steps: u32) -> (i32, i32) {
    let (dx, dy) = (
        f64::from(one.target_x - one.x),
        f64::from(one.target_y - one.y),
    );
    let part = (38.4 * f64::from(steps) / dx.hypot(dy).max(1.0)).min(1.0);
    (one.x + (dx * part) as i32, one.y + (dy * part) as i32)
}

#[test]
fn a_crew_that_is_out_in_time_walks_on() {
    let mut passed = 0;
    for seed in 0..40 {
        let mut sim = drilled(seed, 384);
        run_to(&mut sim, CYCLE + FALL_AT);
        let mut lands = Vec::new();
        while sim.snapshot().phase != Phase::Salvage {
            // To and fro.
            if sim.step().is_multiple_of(50) {
                let way = if sim.step().is_multiple_of(100) {
                    3_500
                } else {
                    -3_500
                };
                let (x, y) = place_of(&sim, 0);
                give(&mut sim, move_crew(1, (x + way).clamp(100, 16_000), y));
            }
            let events = sim.advance();
            let now = sim.snapshot();
            for event in &events {
                if let EventKind::Rough(slagfall_sim::RoughEvent::ZoneExact(view)) = &event.kind {
                    lands.push((view.clone(), now.step + 100));
                }
            }
            let gone = evacuated(&events);
            let one = crew(&now, 1);
            for (zone, step) in lands.iter().filter(|(_, step)| *step > now.step) {
                if gone.iter().all(|one| *one != (1, zone.zone)) {
                    let at = (one.x, one.y);
                    let out = !reaches(zone, place_after(one, step - now.step));
                    passed += u32::from(reaches(zone, at) && out && step - now.step < 30);
                }
            }
            if gone.iter().any(|one| one.0 == 1) {
                // It has a new target now, so this looks at where it was going.
                break;
            }
        }
    }
    assert!(passed > 100, "{passed}");
}

#[test]
fn a_crew_in_a_half_turned_site_stays() {
    let mut rules = rules_without_harm();
    rules.falls.near_pad_percent = 0;
    (rules.falls.first_zones, rules.falls.first_slag) = (14, 20);
    let mut rules = with_trainings(rules);
    rules.falls.rough = Some(RoughRules {
        first_fall: 1,
        ..rules.falls.rough.unwrap()
    });
    let mut sim = sim_at_sites(rules);
    until_phase(&mut sim, 1, Phase::Warning);
    give(&mut sim, turn_site(1, DEPOT));
    until_phase(&mut sim, 2, Phase::Calm);
    train(&mut sim, Training::EvacuationDrill);
    // Beside it, on other tiles.
    give(&mut sim, move_crew(2, DEPOT.1 + 300, DEPOT.2));
    give(&mut sim, move_crew(3, DEPOT.1, DEPOT.2 + 300));
    let home = place_of(&sim, 0);
    assert_eq!(home, (DEPOT.1, DEPOT.2));
    let (mut in_danger, mut others) = (0, 0);
    while sim.outcome().is_none() {
        let now = sim.snapshot();
        in_danger += u32::from(in_exact_zone(&now, home).is_some());
        for (crew, _) in evacuated(&sim.advance()) {
            assert_ne!(crew, 1);
            others += 1;
        }
        assert_eq!(place_of(&sim, 0), home);
    }
    assert!(in_danger > 50 && others > 0, "{in_danger} {others}");
}

#[test]
fn a_crew_that_carries_somebody_goes_on() {
    let mut in_danger = 0;
    for seed in 0..40 {
        let mut rules = with_trainings(rules());
        rules.crews.damage_per_size = 100;
        rules.crews.treatment_cost = 999;
        rules.crews.speed_per_second = 200;
        rules.shields.start.clear();
        rules.pad.health = 10_000;
        rules.fetching = Some(FetchingRules {
            fetched_treatment_cost: 999,
            carry_speed_percent: 50,
        });
        let mut sim = sim_with(seed, rules);
        give(&mut sim, move_crew(1, 9_700, 8_192));
        for crew in [2, 3] {
            give(&mut sim, Order::ShelterCrew { crew });
        }
        run_to(&mut sim, CYCLE);
        if health_of_crews(&sim)[0] > 0 {
            continue;
        }
        train(&mut sim, Training::EvacuationDrill);
        let home = (sim.snapshot().pad.x, sim.snapshot().pad.y);
        run_to(&mut sim, CYCLE + FALL_AT - 40);
        give(&mut sim, fetch(2, 1));
        while sim.snapshot().phase != Phase::Salvage {
            let before = sim.snapshot();
            let events = sim.advance();
            let one = crew(&before, 2);
            if one.task != TaskKind::Carry || place_of(&sim, 1) == home {
                continue;
            }
            in_danger += u32::from(in_exact_zone(&before, (one.x, one.y)).is_some());
            let gone = evacuated(&events);
            assert!(gone.iter().all(|&(crew, _)| crew != 2), "seed {seed}");
        }
    }
    assert!(in_danger > 50, "{in_danger}");
}

/// The player did not send it there, so it goes to the shelter as usual when a warning begins.
#[test]
fn a_crew_that_the_drill_sent_has_no_post_there() {
    let posts = |sim: &Sim| {
        let text = sim.save("test", Land::Flat);
        let state = text.lines().nth(1).unwrap();
        let save: serde_json::Value = serde_json::from_str(state).unwrap();
        let posts = save["hive"]["state"]["posts"].as_array();
        posts.is_some_and(|posts| posts.iter().any(|post| post["crew"] == 1))
    };
    let (mut sent, mut had) = (0, 0);
    for (x, y) in [
        (9_700, 8_192),
        (8_192, 6_700),
        (6_900, 9_000),
        (10_500, 9_500),
    ] {
        let mut sim = sheltering(|rules| {
            *rules = with_trainings(rules.clone());
            rules.falls.blast_radius_per_size = 0;
            rules.falls.zone_radius = 1_500;
            rules.pad.health = 10_000;
        });
        until_phase(&mut sim, 2, Phase::Calm);
        train(&mut sim, Training::EvacuationDrill);
        until_phase(&mut sim, 2, Phase::Warning);
        give(&mut sim, move_crew(1, x, y));
        run(&mut sim, 100);
        had += u32::from(posts(&sim));
        let events = until_phase(&mut sim, 2, Phase::Salvage);
        if evacuated(&events).iter().any(|&(crew, _)| crew == 1) {
            sent += 1;
            assert!(!posts(&sim), "{x} {y}");
        }
    }
    assert!(had == 4 && sent > 1, "{had} {sent}");
}

/// Slag that came to light before the crew left would otherwise still stop it on the way out.
#[test]
fn a_crew_goes_on_past_slag_that_has_just_come_to_light() {
    let mut out = 0;
    for seed in 0..150 {
        let mut rules = with_trainings(hiding_rules());
        rules.pad.health = 10_000;
        rules.crews.health = 10_000;
        rules.scouting.as_mut().unwrap().crew_sight.glass_desert = 4;
        (rules.falls.first_zones, rules.falls.first_slag) = (30, 30);
        rules.falls.near_pad_percent = 0;
        let mut sim = trained(seed, rules, Training::EvacuationDrill);
        run_to(&mut sim, CYCLE + FALL_AT);
        let mut known = Vec::new();
        let mut leaving = None;
        while sim.snapshot().phase != Phase::Salvage {
            // To and fro, so that it has somewhere to go as slag comes to light.
            if leaving.is_none() && sim.step().is_multiple_of(150) {
                let way = if sim.step().is_multiple_of(300) {
                    4_000
                } else {
                    -4_000
                };
                let (x, y) = place_of(&sim, 0);
                give(&mut sim, move_crew(1, (x + way).clamp(100, 16_000), y));
            }
            let events = sim.advance();
            for event in &events {
                match event.kind {
                    EventKind::ZoneForecast(ref zone) => known.push(zone.zone),
                    EventKind::CrewFinished {
                        crew: 1,
                        reason: FinishedReason::SlagAhead,
                        ..
                    } if leaving.is_some() => {
                        let now = known.len();
                        assert!(leaving != Some(now), "seed {seed}, step {}", sim.step());
                        leaving = None;
                    }
                    EventKind::CrewArrived { crew: 1, .. } if leaving.take().is_some() => out += 1,
                    _ => (),
                }
            }
            if evacuated(&events).iter().any(|&(crew, _)| crew == 1) {
                leaving = Some(known.len());
            }
        }
    }
    assert!(out > 5, "{out}");
}
