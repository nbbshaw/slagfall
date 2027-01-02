//! First aid course.

use super::trainings::{run_to, told, train, trained, training_rules, trainings};
use super::*;
use slagfall_sim::{AidRules, AidView, Land, Training, TrainingEvent};

/// Every piece takes down every crew, wherever it is.
fn deadly() -> Rules {
    let mut rules = rules_where_slag_hits_everything();
    rules.shields.start.clear();
    rules.pad.health = 10_000;
    rules.crews.damage_per_size = 100;
    let mut trainings = training_rules();
    (trainings.rally, trainings.evacuation_drill) = (None, None);
    trainings.first_aid_course = Some(AidRules { health_percent: 50 });
    rules.trainings = Some(trainings);
    rules
}

fn view(sim: &Sim) -> AidView {
    trainings(sim).first_aid_course.expect("it is trained")
}

/// In the calm before fall 2, with the training bought and only crew 1 up.
fn with_first_aid() -> Sim {
    let sim = trained(1, deadly(), Training::FirstAidCourse);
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
