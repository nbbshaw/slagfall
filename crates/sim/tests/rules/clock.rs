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

/// Every calm of a run, as told by the event, or by the snapshot for the first. Checks that each
/// lasts as long as it says.
fn calms(rules: Rules, region: Region) -> Vec<CalmView> {
    let mut sim = Sim::new(3, rules, region).unwrap();
    let mut calms = vec![sim.snapshot().calm.unwrap()];
    let mut started = 0;
    while sim.outcome().is_none() {
        for event in sim.advance() {
            let now = sim.snapshot();
            match event.kind {
                EventKind::PhaseStarted {
                    phase: Phase::Calm,
                    calm,
                    ..
                } => {
                    assert_eq!(calm, now.calm);
                    calms.push(calm.unwrap());
                    started = event.step;
                }
                EventKind::PhaseStarted { phase, calm, .. } => {
                    assert_eq!((calm, now.calm), (None, None));
                    if phase == Phase::Warning {
                        let length = event.step - started;
                        assert_eq!(length, calms.last().unwrap().seconds * STEPS_PER_SECOND);
                    }
                }
                _ => {}
            }
        }
    }
    calms
}

fn seconds(calms: &[CalmView]) -> Vec<u32> {
    calms.iter().map(|calm| calm.seconds).collect()
}

/// No fall can do any harm, so nothing makes a calm longer.
fn harmless_rules() -> Rules {
    let mut rules = rules();
    rules.phases.calm_seconds = vec![20, 60, 55, 50, 45];
    rules.phases.hard_fall_seconds = 10;
    rules.phases.shortest_calm_seconds = 30;
    rules.falls.blast_radius_per_size = 0;
    rules.pad.damage_per_size = 0;
    rules.crews.damage_per_size = 0;
    rules.shields.damage_per_size = 0;
    rules
}

#[test]
fn each_fall_has_a_calm_of_its_own_length() {
    let calms = calms(harmless_rules(), Region::flat());
    // The list has five, so the last one comes twice.
    assert_eq!(seconds(&calms), [20, 60, 55, 50, 45, 45]);
}

#[test]
fn land_changes_every_calm_but_only_the_first_may_be_very_short() {
    let mut rules = harmless_rules();
    rules.phases.calm_percent.canyon = 50;
    let canyon = Region::generate(1, RegionPos { x: 0, y: 0 });
    let calms = calms(rules, canyon);
    assert_eq!(seconds(&calms), [10, 30, 30, 30, 30, 30]);
    assert!(calms.iter().all(|calm| calm.land_percent == 50));
    assert_eq!(calms[2].usual_seconds, 55);
}

#[test]
fn every_kind_of_land_has_its_own_percent() {
    let mut rules = rules();
    rules.phases.calm_percent = CalmPercent {
        flat: 101,
        glass_desert: 102,
        slag_sea: 103,
        fungus_forest: 104,
        polar_ice: 105,
        canyon: 106,
        megastructure: 107,
    };
    let percent = |region| {
        let sim = Sim::new(1, rules.clone(), region).unwrap();
        sim.snapshot().calm.unwrap().land_percent
    };
    assert_eq!(percent(Region::flat()), 101);
    // No planet has to have every kind, so look on several.
    let planets: Vec<_> = (1..9)
        .map(|seed| Planet::new(seed, PlanetSize::Small))
        .collect();
    for (kind, expected) in [
        (RegionKind::GlassDesert, 102),
        (RegionKind::SlagSea, 103),
        (RegionKind::FungusForest, 104),
        (RegionKind::PolarIce, 105),
        (RegionKind::Canyon, 106),
        (RegionKind::Megastructure, 107),
    ] {
        let region = planets.iter().find_map(|planet| {
            let mut regions = planet.size().regions();
            planet.region(regions.find(|&at| planet.kind(at) == Some(kind))?)
        });
        assert_eq!(percent(region.unwrap()), expected, "{kind:?}");
    }
}

#[test]
fn a_fall_that_hurts_makes_only_the_next_calm_longer() {
    type Change = fn(&mut Rules);
    // The shield breaks once and stays broken. The pad is hit in every fall, and as every crew
    // goes down, one comes back free to be hit again.
    let harms: [(&str, Change, [u32; 6]); 4] = [
        (
            "the pad",
            |rules| rules.pad.damage_per_size = 1,
            [0, 10, 10, 10, 10, 10],
        ),
        (
            "a crew",
            |rules| rules.crews.damage_per_size = 1000,
            [0, 10, 10, 10, 10, 10],
        ),
        (
            "a shield",
            |rules| {
                rules.shields.start = shipped_rules().shields.start;
                rules.shields.radius = MAP_SIZE;
                rules.shields.damage_per_size = 1000;
            },
            [0, 10, 0, 0, 0, 0],
        ),
        (
            "a shield that slag landed beside",
            |rules| {
                rules.shields.start = shipped_rules().shields.start;
                rules.shields.radius = 0;
                rules.shields.blast_damage_per_size = Some(1000);
            },
            [0, 10, 0, 0, 0, 0],
        ),
    ];
    for (name, change, expected) in harms {
        let mut rules = harmless_rules();
        rules.falls.blast_radius_per_size = MAP_SIZE;
        rules.shields.start.clear();
        rules.pad.health = 1000;
        change(&mut rules);
        let calms = calms(rules, Region::flat());
        let extra: Vec<u32> = calms.iter().map(|calm| calm.hard_fall_seconds).collect();
        assert_eq!(extra, expected, "{name}");
        assert_eq!(calms[1].seconds, 70, "{name}");
    }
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

#[test]
fn the_player_can_end_the_run_once_the_last_slag_is_down() {
    let mut rules = rules();
    rules.falls.count = 2;
    rules.pad.damage_per_size = 0;
    let mut sim = sim_with(3, rules);
    let not_now = [EventKind::OrderRefused {
        reason: RefusedReason::NotNow,
    }];
    for step in 0..CYCLE + SALVAGE_AT {
        assert!(!sim.snapshot().can_finish, "step {step}");
        if step % 100 == 0 {
            assert_eq!(give(&mut sim, Order::FinishRun), not_now);
        }
        sim.advance();
    }
    assert!(sim.snapshot().can_finish);
    run(&mut sim, 7);
    let now = sim.snapshot();
    let events = give(&mut sim, Order::FinishRun);
    let ended = EventKind::RunEnded {
        outcome: Outcome::Survived,
        fall: 2,
        rare_metal: now.rare_metal,
        rare_metal_gathered: now.rare_metal_gathered,
        lost_to: None,
    };
    assert_eq!(events, [ended]);
    let end = sim.snapshot();
    assert_eq!(
        (end.outcome, end.can_finish),
        (Some(Outcome::Survived), false)
    );
    assert!(run(&mut sim, 1000).is_empty());
    let (loaded, _) = Sim::load(&sim.save("test", slagfall_sim::Land::Flat)).unwrap();
    assert_eq!(loaded.checksum(), sim.checksum());
}
