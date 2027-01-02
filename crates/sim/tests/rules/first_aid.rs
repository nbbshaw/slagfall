//! First aid course.

use super::fetching::{fetch, one_down_with};
use super::guns::rules_with_powder;
use super::hive::{FIRST, SEED, break_nest, rules_with_hive};
use super::loss::{in_danger, lying};
use super::people::with_people;
use super::stores::{FAR, full_store, store_rules, with_stores};
use super::trainings::{run_to, told, train, trained, training_rules, trainings};
use super::waves::{rules_with_waves, until, waves};
use super::weather::rules_with_fog;
use super::*;
use slagfall_sim::{AidRules, AidView, Land, Training, TrainingEvent};

/// Every piece takes down every crew, wherever it is.
fn deadly() -> Rules {
    let mut rules = rules_where_slag_hits_everything();
    rules.shields.start.clear();
    rules.pad.health = 10_000;
    rules.crews.damage_per_size = 100;
    with_course(rules)
}

/// First aid is the only training there is.
fn with_course(mut rules: Rules) -> Rules {
    let mut trainings = training_rules();
    (trainings.rally, trainings.evacuation_drill) = (None, None);
    trainings.foreman_school = false;
    trainings.first_aid_course = Some(AidRules { health_percent: 50 });
    rules.trainings = Some(trainings);
    rules
}

fn learn(sim: &mut Sim) {
    let bought = train(sim, Training::FirstAidCourse);
    let is_bought = |one: &EventKind| matches!(one, EventKind::Trainings(_));
    assert!(bought.iter().all(is_bought), "{bought:?}");
}

fn view(sim: &Sim) -> AidView {
    trainings(sim).first_aid_course.expect("it is trained")
}

/// In the calm before fall 2, with the training bought and only crew 1 up.
fn with_first_aid() -> Sim {
    let mut rules = deadly();
    // So nobody is ever brought back for want of rare metal.
    rules.crews.treatment_cost = 0;
    let mut sim = trained(1, rules, Training::FirstAidCourse);
    give(&mut sim, Order::TreatCrew { crew: 1 });
    assert_eq!(health_of_crews(&sim), [100, 0, 0]);
    sim
}

#[test]
fn the_first_crew_down_gets_up_where_it_lies() {
    let mut sim = with_first_aid();
    let unused = AidView {
        used: false,
        gets_up: None,
    };
    assert_eq!(view(&sim), unused);
    give(&mut sim, move_crew(1, 9_000, 7_000));
    run_to(&mut sim, CYCLE + SALVAGE_AT);
    assert_eq!(health_of_crews(&sim), [0, 0, 0]);
    let used = AidView {
        used: true,
        gets_up: Some(1),
    };
    assert_eq!(view(&sim), used);

    let events = run_to(&mut sim, 2 * CYCLE);
    let up = TrainingEvent::CrewGotUp {
        crew: 1,
        x: 9_000,
        y: 7_000,
        health: 50,
    };
    assert!(told(&events).contains(&up), "{events:?}");
    // Crews 2 and 3 went down before the training. They still wait for treatment.
    assert_eq!(health_of_crews(&sim), [50, 0, 0]);
    let waiting = events.iter().filter_map(|event| match event.kind {
        EventKind::CrewAwaitsTreatment { crew, .. } => Some(crew),
        _ => None,
    });
    assert_eq!(waiting.collect::<Vec<_>>(), [2, 3]);
    assert_eq!(view(&sim), unused);
    // It is up for good, and can go again.
    give(&mut sim, move_crew(1, 9_100, 7_000));
    run(&mut sim, 20);
    assert_eq!(sim.snapshot().crews[0].x, 9_100);

    // Once a fall, and not once a run.
    run_to(&mut sim, 3 * CYCLE);
    assert_eq!(health_of_crews(&sim), [50, 0, 0]);
}

#[test]
fn only_the_first_of_two_gets_up() {
    let mut rules = deadly();
    // Crew 3 comes second here, because slag has to come near.
    rules.falls.blast_radius_per_size = 512;
    rules.crews.speed_per_second = MAP_SIZE;
    let mut both_down = 0;
    for seed in 0..40 {
        let mut sim = sim_with(seed, rules.clone());
        for crew in 1..=3 {
            give(&mut sim, Order::ShelterCrew { crew });
        }
        run_to(&mut sim, CYCLE);
        train(&mut sim, Training::FirstAidCourse);
        run_to(&mut sim, CYCLE + FALL_AT);
        give(&mut sim, move_crew(1, 9_700, 8_192));
        give(&mut sim, move_crew(2, 6_900, 9_000));
        let events = run_to(&mut sim, CYCLE + SALVAGE_AT);
        let down: Vec<u32> = events
            .iter()
            .filter_map(|event| match event.kind {
                EventKind::CrewHurt {
                    crew, health: 0, ..
                } => Some(crew),
                _ => None,
            })
            .collect();
        assert_eq!(view(&sim).gets_up, down.first().copied());
        run_to(&mut sim, 2 * CYCLE);
        if let [first, second] = down[..] {
            both_down += 1;
            let health = health_of_crews(&sim);
            assert_eq!(health[first as usize - 1], 50);
            assert_eq!(health[second as usize - 1], 0);
        }
    }
    assert!(both_down > 3, "{both_down}");
}

#[test]
fn without_the_training_nobody_gets_up() {
    let mut sim = sim_with(1, deadly());
    run_to(&mut sim, 2 * CYCLE);
    assert_eq!(trainings(&sim).first_aid_course, None);
    // The one that comes back free is at the pad.
    let pad = sim.snapshot().pad;
    let first = sim.snapshot().crews.swap_remove(0);
    assert_eq!((first.health, first.x, first.y), (100, pad.x, pad.y));
}

#[test]
fn a_run_goes_on_the_same_after_loading_while_the_crew_lies_there() {
    let mut sim = with_first_aid();
    run_to(&mut sim, CYCLE + SALVAGE_AT);
    let (mut loaded, _) = Sim::load(&sim.save("test", Land::Flat)).unwrap();
    for _ in 0..CYCLE {
        assert_eq!(loaded.advance(), sim.advance());
    }
    assert_eq!(loaded.checksum(), sim.checksum());
}

#[test]
fn nobody_is_promised_help_when_no_calm_follows() {
    let mut rules = deadly();
    rules.falls.count = 3;
    let mut sim = trained(1, rules, Training::FirstAidCourse);
    run_to(&mut sim, CYCLE + SALVAGE_AT);
    assert!(view(&sim).gets_up.is_some());
    run_to(&mut sim, 2 * CYCLE + SALVAGE_AT);
    let none = AidView {
        used: true,
        gets_up: None,
    };
    assert_eq!(view(&sim), none);
    while sim.outcome().is_none() {
        sim.advance();
    }
    assert_eq!(view(&sim), none);
}

#[test]
fn the_free_return_is_not_lost() {
    let mut rules = deadly();
    rules.crews.treatment_cost = 1_000;
    let mut sim = trained(1, rules, Training::FirstAidCourse);
    // Crew 1 came back free before. It is the first down and comes back free again.
    assert_eq!(health_of_crews(&sim), [100, 0, 0]);
    let events = run_to(&mut sim, 2 * CYCLE);
    assert_eq!(told(&events), []);
    assert_eq!(health_of_crews(&sim), [100, 0, 0]);
    let (pad, now) = (sim.snapshot().pad, sim.snapshot());
    assert_eq!((now.crews[0].x, now.crews[0].y), (pad.x, pad.y));
}

/// With another crew first, both are up.
#[test]
fn first_aid_comes_on_top_of_the_free_return() {
    let mut rules = deadly();
    // Slag has to come near.
    rules.falls.blast_radius_per_size = 512;
    rules.crews.speed_per_second = MAP_SIZE;
    rules.crews.treatment_cost = 1_000;
    let mut both = 0;
    for seed in 0..60 {
        let mut sim = sim_with(seed, rules.clone());
        for crew in 1..=3 {
            give(&mut sim, Order::ShelterCrew { crew });
        }
        run_to(&mut sim, CYCLE);
        learn(&mut sim);
        run_to(&mut sim, CYCLE + FALL_AT);
        for (crew, x, y) in [(1, 9_000, 8_192), (2, 8_192, 7_400), (3, 7_400, 8_800)] {
            give(&mut sim, move_crew(crew, x, y));
        }
        run_to(&mut sim, 2 * CYCLE - 1);
        let first = view(&sim).gets_up;
        if health_of_crews(&sim) != [0, 0, 0] || first == Some(1) {
            continue;
        }
        sim.advance();
        let mut health = [100, 0, 0];
        health[first.unwrap() as usize - 1] = 50;
        assert_eq!(health_of_crews(&sim), health, "seed {seed}");
        both += 1;
    }
    assert!(both > 0);
}

/// Crew 1 went down after the course was bought, and nobody else did.
fn about_to_get_up(people: bool) -> Sim {
    let mut sim = one_down_with(people, 0, |rules| *rules = with_course(rules.clone()));
    run_to(&mut sim, CYCLE);
    learn(&mut sim);
    give(&mut sim, Order::TreatCrew { crew: 1 });
    let pad = sim.snapshot().pad;
    give(&mut sim, move_crew(1, pad.x + 4_000, pad.y));
    for crew in [2, 3] {
        give(&mut sim, Order::ShelterCrew { crew });
    }
    run_to(&mut sim, CYCLE + SALVAGE_AT);
    assert_eq!(health_of_crews(&sim), [0, 100, 100]);
    assert_eq!(view(&sim).gets_up, Some(1));
    sim
}

#[test]
fn whoever_carries_the_crew_stops_as_it_gets_up() {
    let mut sim = about_to_get_up(false);
    // Ten seconds to get there, and too few to get home.
    run_to(&mut sim, 2 * CYCLE - 150);
    give(&mut sim, fetch(2, 1));
    until(&mut sim, |now| now.crews[1].task == TaskKind::Carry);
    let events = run_to(&mut sim, 2 * CYCLE);
    let now = sim.snapshot();
    let (up, carrier) = (&now.crews[0], &now.crews[1]);
    assert_eq!(up.health, 50);
    let pad = (now.pad.x, now.pad.y);
    assert_ne!((up.x, up.y), pad, "it was still on the way");
    let stopped = EventKind::CrewFinished {
        crew: 2,
        reason: FinishedReason::NobodyToFetch,
        x: carrier.x,
        y: carrier.y,
    };
    assert!(events.iter().any(|event| event.kind == stopped));
    assert_eq!((up.task, carrier.task), (TaskKind::Idle, TaskKind::Idle));
    assert_eq!((up.target_x, up.target_y), (up.x, up.y));
    // Both stay there.
    let places = [(up.x, up.y), (carrier.x, carrier.y)];
    run(&mut sim, 50);
    let now = sim.snapshot();
    let after = [0, 1].map(|crew: usize| (now.crews[crew].x, now.crews[crew].y));
    assert_eq!(after, places);
}

/// Somebody who walked when it went down does not walk on.
#[test]
fn the_crew_stands_still_as_it_gets_up() {
    let mut sim = with_first_aid();
    run_to(&mut sim, CYCLE + FALL_AT);
    give(&mut sim, move_crew(1, 500, 500));
    run_to(&mut sim, 2 * CYCLE);
    let up = sim.snapshot().crews.swap_remove(0);
    assert_eq!((up.health, up.task), (50, TaskKind::Idle));
    assert_ne!((up.x, up.y), (500, 500));
    assert_eq!((up.target_x, up.target_y), (up.x, up.y));
    run(&mut sim, 50);
    let later = sim.snapshot().crews.swap_remove(0);
    assert_eq!((later.x, later.y), (up.x, up.y));
}

#[test]
fn nobody_in_the_crew_is_hurt_any_more() {
    let mut sim = about_to_get_up(true);
    let hurt = |sim: &Sim| {
        let people = sim.snapshot().people.unwrap();
        let hurt = people.iter().filter(|one| one.hurt_worst);
        hurt.map(|one| one.crew).collect::<Vec<_>>()
    };
    assert_eq!(hurt(&sim), [1]);
    run_to(&mut sim, 2 * CYCLE);
    assert!(hurt(&sim).is_empty());
    let (mut loaded, _) = Sim::load(&sim.save("test", Land::Flat)).unwrap();
    assert_eq!(loaded.advance(), sim.advance());
}

#[test]
fn a_crew_that_gets_up_is_in_no_danger() {
    let mut sim = lying(|rules| *rules = with_course(rules.clone()));
    run_to(&mut sim, CYCLE);
    learn(&mut sim);
    give(&mut sim, Order::TreatCrew { crew: 1 });
    give(&mut sim, move_crew(1, 9_000, 7_000));
    give(&mut sim, move_crew(2, 9_000, 7_000));
    run_to(&mut sim, CYCLE + SALVAGE_AT);
    let up = view(&sim).gets_up.unwrap() as usize - 1;
    assert_eq!(health_of_crews(&sim), [0, 0, 100]);
    let mut danger = [Some(true), Some(true), Some(false)];
    danger[up] = Some(false);
    assert_eq!(in_danger(&sim), danger);
}

/// A crew that is treated in the calm it went down in is not helped again.
#[test]
fn a_crew_that_was_treated_keeps_its_health() {
    let mut sim = downed_by_the_hive();
    assert_eq!(view(&sim).gets_up, Some(1));
    give(&mut sim, Order::TreatCrew { crew: 1 });
    let treated = AidView {
        used: true,
        gets_up: None,
    };
    assert_eq!(view(&sim), treated);
    let events = run_to(&mut sim, 2 * CYCLE);
    assert_eq!(told(&events), []);
    assert_eq!(health_of_crews(&sim)[0], 100);
}

fn downed_by_the_hive() -> Sim {
    let mut rules = with_course(rules_with_hive());
    rules.crews.treatment_cost = 0;
    rules.hive.as_mut().unwrap().crew_damage_per_second = 100;
    let mut sim = trained(SEED, rules, Training::FirstAidCourse);
    give(&mut sim, break_nest(1, FIRST));
    until(&mut sim, |now| now.crews[0].health == 0);
    assert_eq!(sim.snapshot().phase, Phase::Calm);
    sim
}

#[test]
fn whatever_puts_a_crew_down_counts() {
    let fog = {
        let mut rules = with_course(rules_with_fog());
        // Everybody goes down, but treatment can be paid, so nobody comes back free.
        rules.crews.treatment_cost = 0;
        rules.shields.start.clear();
        let mut sim = trained(1, rules, Training::FirstAidCourse);
        until(&mut sim, |now| now.crews[0].health == 0);
        sim
    };
    let enemy = {
        let mut rules = with_course(rules_with_waves());
        rules.waves.as_mut().unwrap().marcher.crew_damage_per_second = 100;
        let mut sim = trained(1, rules, Training::FirstAidCourse);
        until(&mut sim, |now| now.fall == 3);
        let start = waves(&sim).here.unwrap().route[0];
        give(&mut sim, move_crew(1, start.x, start.y));
        until(&mut sim, |now| now.crews[0].health == 0);
        sim
    };
    let explosion = {
        let mut rules = with_people(with_course(with_stores(rules_with_powder())));
        // Slag reaches everything, but hurts no crew.
        rules.falls = rules_with_small_slag(1).falls;
        (rules.crews.damage_per_size, rules.crews.treatment_cost) = (0, 0);
        rules.guns.as_mut().unwrap().guns[0].building.health = 1_000;
        let stores = store_rules(&mut rules);
        (stores.explosion.radius, stores.explosion.damage_each) = (MAP_SIZE, 20);
        // The storehouse outlasts the one piece of the first fall.
        let store = &mut stores.kinds[0].building;
        store.health = store.damage_per_size + 1;
        let mut sim = full_store(rules, FAR);
        until(&mut sim, |now| now.fall == 2);
        learn(&mut sim);
        assert_eq!(health_of_crews(&sim), [100, 100, 100]);
        until(&mut sim, |now| now.crews[0].health == 0);
        sim
    };
    for (what, mut sim) in [
        ("hive", downed_by_the_hive()),
        ("fog", fog),
        ("enemy", enemy),
        ("explosion", explosion),
    ] {
        let first = view(&sim).gets_up.expect(what);
        let fall = sim.snapshot().fall;
        until(&mut sim, |now| now.fall > fall);
        assert_eq!(health_of_crews(&sim)[first as usize - 1], 50, "{what}");
    }
}
