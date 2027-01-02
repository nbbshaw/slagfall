//! Foreman school.

use super::levels::levels;
use super::trainings::{refused, run_to, train, training_rules, trainings};
use super::*;
use slagfall_sim::{Land, LevelOrder, Pay, Specialist, Training, TrainingEvent, TrainingOrder};

/// Every calm from the second on offers this one only.
pub(super) fn with_only(mut rules: Rules, training: Training) -> Rules {
    let mut trainings = training_rules();
    (trainings.rally, trainings.evacuation_drill) = (None, None);
    trainings.foreman_school = training == Training::ForemanSchool;
    rules.trainings = Some(trainings);
    rules
}

#[test]
fn foreman_school_is_offered_only_with_levels() {
    let card = |rules: Rules, training| {
        let mut sim = sim_with(1, with_only(rules, training));
        run_to(&mut sim, CYCLE);
        trainings(&sim).card
    };
    let school = Training::ForemanSchool;
    assert_eq!(card(rules(), school), []);
    let mut with_levels = rules();
    with_levels.levels = levels(|_| {}).rules().levels.clone();
    assert_eq!(card(with_levels, school), [school]);
}

fn school(sim: &mut Sim, crew: u32, specialist: Specialist) -> Vec<EventKind> {
    let order = TrainingOrder::SchoolCrew { crew, specialist };
    give(sim, Order::Trainings(order))
}

/// In the calm before fall 2, with the training bought.
fn with_a_school() -> Sim {
    let mut sim = levels(|rules| *rules = with_only(rules.clone(), Training::ForemanSchool));
    give(
        &mut sim,
        Order::Levels(LevelOrder::BuyLevel {
            specialist: Specialist::Gatherer,
            pay: Pay::Metal,
        }),
    );
    run_to(&mut sim, CYCLE);
    let early = refused(RefusedReason::NotTrained);
    assert_eq!(school(&mut sim, 1, Specialist::Builder), early);
    train(&mut sim, Training::ForemanSchool);
    sim
}

#[test]
fn one_crew_of_the_start_becomes_a_specialist() {
    let mut sim = with_a_school();
    assert_eq!(trainings(&sim).foreman_school.unwrap().crew, None);
    // Crew 4 came with a level, and there is no crew 9.
    let came_later = refused(RefusedReason::NotFromStart);
    assert_eq!(school(&mut sim, 4, Specialist::Builder), came_later);
    let nobody = refused(RefusedReason::NoSuchCrew);
    assert_eq!(school(&mut sim, 9, Specialist::Builder), nobody);
    let before = sim.snapshot().crews[1].clone();
    let schooled = TrainingEvent::CrewSchooled {
        crew: 2,
        name: before.name,
        specialist: Specialist::Builder,
        x: before.x,
        y: before.y,
    };
    let answer = school(&mut sim, 2, Specialist::Builder);
    assert_eq!(answer, [EventKind::Trainings(schooled)]);
    assert_eq!(trainings(&sim).foreman_school.unwrap().crew, Some(2));
    let crews = sim.snapshot().crews;
    let of = |crew: usize| crews[crew - 1].specialist;
    assert_eq!(
        [1, 2, 3, 4].map(of),
        [
            None,
            Some(Specialist::Builder),
            None,
            Some(Specialist::Gatherer)
        ]
    );
    // Only one, and for good.
    let again = refused(RefusedReason::AlreadySchooled);
    assert_eq!(school(&mut sim, 1, Specialist::Gatherer), again);
    assert_eq!(school(&mut sim, 2, Specialist::Gatherer), again);
    run(&mut sim, CYCLE);
    assert_eq!(
        sim.snapshot().crews[1].specialist,
        Some(Specialist::Builder)
    );
}

#[test]
fn it_works_like_a_specialist_of_a_level() {
    let repaired = |specialist: Option<Specialist>| {
        let mut sim = with_a_school();
        if let Some(specialist) = specialist {
            school(&mut sim, 2, specialist);
        }
        give(&mut sim, Order::RepairPad { crew: 2 });
        // Short, so that there is metal to the end.
        let events = run(&mut sim, 100);
        let works = |event: &&Event| matches!(event.kind, EventKind::PadRepaired { .. });
        events.iter().filter(works).count()
    };
    let all = [None, Some(Specialist::Builder), Some(Specialist::Gatherer)];
    let [usual, builder, gatherer] = all.map(repaired);
    let close = |count: usize, wanted: usize| count.abs_diff(wanted) <= 2;
    assert!(
        usual > 5 && close(builder, 2 * usual) && close(gatherer, usual / 2),
        "{usual} {builder} {gatherer}"
    );
}

#[test]
fn a_run_with_a_schooled_crew_goes_on_the_same_after_loading() {
    let mut sim = with_a_school();
    give(&mut sim, Order::RepairPad { crew: 3 });
    run(&mut sim, 7);
    school(&mut sim, 3, Specialist::Builder);
    goes_on_after_loading(&mut sim, 200);
}

fn goes_on_after_loading(sim: &mut Sim, steps: u32) {
    let (mut loaded, _) = Sim::load(&sim.save("run", Land::Flat)).unwrap();
    for _ in 0..steps {
        assert_eq!(loaded.advance(), sim.advance());
        assert_eq!(loaded.checksum(), sim.checksum());
    }
    assert_eq!(loaded.snapshot(), sim.snapshot());
}
