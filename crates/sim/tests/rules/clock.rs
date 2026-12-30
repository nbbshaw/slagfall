use super::*;

/// If this fails on one platform only, that platform disagrees with the others and must be
/// fixed. If it fails everywhere, the rules changed: when that was the intent, run the example
/// `update_recordings` and say so in the pull request.
#[test]
fn recorded_run_reaches_the_recorded_checksum() {
    for (name, text) in RECORDINGS {
        let recording = Replay::from_json(text).unwrap();
        assert_eq!(recording.play().unwrap(), recording.checksum, "{name}");
    }
    assert_eq!(platform_check(), Replay::from_json(CHECK).unwrap().checksum);
}

#[test]
fn checksum_notices_seed_orders_time_and_land() {
    let base = sim(1).checksum();
    assert_eq!(base, sim(1).checksum());
    assert_ne!(base, sim(2).checksum());

    let mut ordered = sim(1);
    give(&mut ordered, move_crew(1, 5, 5));
    assert_ne!(base, ordered.checksum());

    let mut later = sim(1);
    later.advance();
    assert_ne!(base, later.checksum());

    let land = Region::generate(1, RegionPos { x: 0, y: 0 });
    let elsewhere = Sim::new(1, rules(), land).unwrap();
    assert_ne!(base, elsewhere.checksum());
}

#[test]
fn phases_follow_the_content_file_and_the_run_ends_after_the_last_fall() {
    let mut rules = rules();
    rules.falls.count = 2;
    rules.pad.damage_per_size = 0;
    let mut sim = sim_with(3, rules);
    let mut events = run(&mut sim, 2 * CYCLE);
    let ended = events.pop().unwrap();
    assert_eq!(ended.step, 2 * CYCLE);
    assert!(matches!(
        ended.kind,
        EventKind::RunEnded {
            outcome: Outcome::Survived,
            fall: 2,
            ..
        }
    ));
    let phases: Vec<_> = events
        .iter()
        .filter_map(|event| match event.kind {
            EventKind::PhaseStarted { phase, fall, .. } => Some((event.step, phase, fall)),
            _ => None,
        })
        .collect();
    assert_eq!(
        phases,
        [
            (WARNING_AT, Phase::Warning, 1),
            (FALL_AT, Phase::Fall, 1),
            (SALVAGE_AT, Phase::Salvage, 1),
            (CYCLE, Phase::Calm, 2),
            (CYCLE + WARNING_AT, Phase::Warning, 2),
            (CYCLE + FALL_AT, Phase::Fall, 2),
            (CYCLE + SALVAGE_AT, Phase::Salvage, 2),
        ]
    );

    let end = sim.snapshot();
    assert!(run(&mut sim, 5000).is_empty());
    assert_eq!(sim.snapshot(), end);
    assert_eq!(
        give(&mut sim, move_crew(1, 5, 5)),
        [EventKind::OrderRefused {
            reason: RefusedReason::RunOver
        }]
    );
}

/// The steps on which the phases of a run begin, and then the step on which it ends.
fn times(first_calm_seconds: Option<u32>) -> Vec<u32> {
    let mut rules = rules();
    rules.falls.count = 2;
    rules.pad.damage_per_size = 0;
    rules.phases.first_calm_seconds = first_calm_seconds;
    run(&mut sim_with(3, rules), 2 * CYCLE)
        .iter()
        .filter(|event| {
            matches!(
                event.kind,
                EventKind::PhaseStarted { .. } | EventKind::RunEnded { .. }
            )
        })
        .map(|event| event.step)
        .collect()
}

#[test]
fn a_shorter_first_calm_only_moves_what_comes_after_it() {
    let usual = times(None);
    assert_eq!(usual.len(), 8);
    let calm = rules().phases.calm_seconds;
    assert_eq!(times(Some(calm)), usual);

    let sooner = (calm - 20) * STEPS_PER_SECOND;
    let moved: Vec<u32> = usual.iter().map(|step| step - sooner).collect();
    assert_eq!(times(Some(20)), moved);
}

#[test]
fn a_seed_comes_back_as_the_signed_number_it_was() {
    let sim = sim((-5_i64).cast_unsigned());
    assert_eq!(sim.snapshot().seed, "-5");
}

#[test]
fn a_refused_order_says_why_and_changes_nothing() {
    let mut sim = sim(1);
    let before = sim.checksum();
    let wrong_step = Command {
        step: 1,
        order: move_crew(1, 5, 5),
    };
    assert_eq!(
        kinds(sim.command(&wrong_step)),
        [EventKind::OrderRefused {
            reason: RefusedReason::WrongStep
        }]
    );
    for (order, reason) in [
        (move_crew(4, 5, 5), RefusedReason::NoSuchCrew),
        (move_crew(1, MAP_SIZE, 5), RefusedReason::OutsideMap),
        (move_crew(1, 5, -1), RefusedReason::OutsideMap),
        (move_crew(1, i32::MIN, i32::MAX), RefusedReason::OutsideMap),
        (Order::ShelterCrew { crew: 0 }, RefusedReason::NoSuchCrew),
        (Order::TreatCrew { crew: 9 }, RefusedReason::NoSuchCrew),
        (Order::TreatCrew { crew: 1 }, RefusedReason::CrewNotDown),
        (
            Order::Gather { crew: 1, pile: 99 },
            RefusedReason::NoSuchPile,
        ),
        (
            Order::Gather { crew: 9, pile: 1 },
            RefusedReason::NoSuchCrew,
        ),
        (Order::RepairPad { crew: 1 }, RefusedReason::NothingToRepair),
        (
            Order::RepairShield { crew: 1, shield: 1 },
            RefusedReason::NothingToRepair,
        ),
        (
            Order::RepairShield { crew: 1, shield: 2 },
            RefusedReason::NoSuchShield,
        ),
        (
            Order::BuildShield { x: 5, y: -5 },
            RefusedReason::OutsideMap,
        ),
        (
            Order::BuildShield { x: 5, y: 5 },
            RefusedReason::NotEnoughMetal,
        ),
        (
            Order::MoveShield {
                shield: 2,
                x: 5,
                y: 5,
            },
            RefusedReason::NoSuchShield,
        ),
        (
            Order::MoveShield {
                shield: 1,
                x: 5,
                y: -5,
            },
            RefusedReason::OutsideMap,
        ),
    ] {
        assert_eq!(give(&mut sim, order), [EventKind::OrderRefused { reason }]);
        assert_eq!(sim.checksum(), before);
    }
}
