use super::*;

#[test]
fn an_order_is_answered_before_time_moves_and_the_crew_arrives() {
    let mut sim = sim(1);
    let (crew, task, x, y) = (1, TaskKind::Move, 16_383, 1);
    let answer = give(&mut sim, move_crew(crew, x, y));
    assert_eq!(answer, [EventKind::CrewOrdered { crew, task, x, y }]);
    assert_eq!(sim.step(), 0);

    // About 46 tiles at 1.5 tiles a second.
    let arrived = run(&mut sim, 400);
    assert_eq!(arrived.len(), 1);
    assert_eq!(arrived[0].kind, EventKind::CrewArrived { crew, task, x, y });
    assert!((300..330).contains(&arrived[0].step));
}

#[test]
fn an_order_to_stay_put_arrives_at_once() {
    let mut sim = sim(1);
    give(&mut sim, move_crew(1, 100, 100));
    run(&mut sim, 7);
    let view = &sim.snapshot().crews[0];
    let (crew, task, x, y) = (1, TaskKind::Move, view.x, view.y);
    assert_eq!(
        give(&mut sim, move_crew(1, x, y)),
        [
            EventKind::CrewOrdered { crew, task, x, y },
            EventKind::CrewArrived { crew, task, x, y },
        ]
    );
    assert!(run(&mut sim, 10).is_empty());
}

#[test]
fn repeating_an_order_every_step_does_not_hold_a_crew_back() {
    let mut rules = rules();
    rules.crews.speed_per_second = 9;
    let mut once = sim_with(1, rules.clone());
    let mut often = sim_with(1, rules);
    give(&mut once, move_crew(1, 16_000, 9_000));
    for _ in 0..200 {
        give(&mut often, move_crew(1, 16_000, 9_000));
        once.advance();
        often.advance();
    }
    assert_eq!(once.checksum(), often.checksum());
}

#[test]
fn crews_keep_to_a_straight_line_at_the_speed_in_the_rules() {
    for speed in [1, 29, 384] {
        let mut rules = rules();
        rules.crews.speed_per_second = speed;
        let mut sim = sim_with(1, rules);
        let start = sim.snapshot().crews[0].clone();
        let (across, down) = (8320, 808);
        give(&mut sim, move_crew(1, start.x + across, start.y + down));
        for second in 1..=20 {
            run(&mut sim, 10);
            let crew = &sim.snapshot().crews[0];
            let (dx, dy) = (i64::from(crew.x - start.x), i64::from(crew.y - start.y));
            let travelled = (dx * dx + dy * dy).isqrt();
            let expected = i64::from(speed) * second;
            assert!((expected - 2..=expected + 1).contains(&travelled));
            let off_line = (dx * i64::from(down) - dy * i64::from(across)).abs();
            assert!(off_line <= i64::from(across + down));
        }
    }
}

#[test]
fn only_exposed_crews_are_hurt() {
    let mut rules = rules_where_slag_hits_everything();
    rules.shields.radius = 0;
    rules.pad.health = 10_000;
    let mut sim = sim_with(1, rules);
    run(&mut sim, WARNING_AT);
    give(&mut sim, Order::ShelterCrew { crew: 1 });
    let events = kinds(run(&mut sim, SALVAGE_AT - WARNING_AT));
    let crews = sim.snapshot().crews;
    assert_eq!((crews[0].health, crews[1].health), (100, 0));
    let sheltered = events.iter().filter(|kind| {
        let reason = SavedReason::Shelter;
        matches!(kind, EventKind::CrewSaved { crew: 1, reason: why, shield: None, .. } if *why == reason)
    });
    assert_eq!(sheltered.count(), 4, "once for each piece of slag");
    assert_eq!(
        give(&mut sim, move_crew(2, 5, 5)),
        [EventKind::OrderRefused {
            reason: RefusedReason::CrewDown
        }]
    );
}

#[test]
fn a_crew_stays_down_until_paid_for_unless_no_crew_is_left() {
    let mut rules = rules_where_slag_hits_everything();
    rules.shields.start.clear();
    rules.pad.health = 10_000;
    let mut sim = sim_with(1, rules);
    run(&mut sim, SALVAGE_AT);
    let refused = |reason| [EventKind::OrderRefused { reason }];
    let treat = |crew| Order::TreatCrew { crew };
    assert_eq!(give(&mut sim, treat(2)), refused(RefusedReason::NotCalm));

    // All three are down and there is nothing to pay with, so the first is back for free.
    let changes = |events: Vec<Event>| -> Vec<(u32, bool)> {
        events
            .iter()
            .filter_map(|event| match event.kind {
                EventKind::CrewRecovered {
                    crew,
                    rare_metal_paid: 0,
                    ..
                } => Some((crew, true)),
                EventKind::CrewAwaitsTreatment { crew, .. } => Some((crew, false)),
                _ => None,
            })
            .collect()
    };
    let events = run(&mut sim, CYCLE - SALVAGE_AT);
    assert_eq!(changes(events), [(1, true), (2, false), (3, false)]);
    let after = sim.snapshot();
    let crew = &after.crews[0];
    assert_eq!(
        (crew.x, crew.y, crew.health),
        (after.pad.x, after.pad.y, 100)
    );
    let treatable: Vec<bool> = after.crews.iter().map(|crew| crew.can_be_treated).collect();
    assert_eq!(treatable, [false, true, true]);
    assert_eq!(
        give(&mut sim, treat(1)),
        refused(RefusedReason::CrewNotDown)
    );
    assert_eq!(
        give(&mut sim, treat(2)),
        refused(RefusedReason::NotEnoughRareMetal)
    );

    // While one crew is up, the others wait however long it takes.
    give(&mut sim, Order::ShelterCrew { crew: 1 });
    let events = run(&mut sim, CYCLE);
    assert_eq!(changes(events), [(2, false), (3, false)]);
}

#[test]
fn treatment_brings_a_crew_back_at_once() {
    let mut rules = rules_where_slag_hits_everything();
    rules.shields.start.clear();
    rules.pad.health = 10_000;
    rules.crews.treatment_cost = 2;
    let mut sim = sim_with(1, rules);
    give(&mut sim, Order::ShelterCrew { crew: 1 });
    run(&mut sim, SALVAGE_AT);
    let hot = sim.snapshot().piles.pop().unwrap().id;
    give(&mut sim, Order::Gather { crew: 1, pile: hot });
    run(&mut sim, CYCLE - SALVAGE_AT);
    let before = sim.snapshot();
    let (x, y) = (before.pad.x, before.pad.y);
    let recovered = EventKind::CrewRecovered {
        crew: 2,
        x,
        y,
        rare_metal_paid: 2,
    };
    assert_eq!(give(&mut sim, Order::TreatCrew { crew: 2 }), [recovered]);
    let after = sim.snapshot();
    assert_eq!(after.rare_metal, before.rare_metal - 2);
    assert_eq!(after.rare_metal_gathered, before.rare_metal_gathered);
    assert_eq!(after.crews[1].health, 100);
    assert!(!after.crews[1].can_be_treated);
}

/// The second calm of a run in which crew 1 gathered hot slag and then every crew went down.
fn all_down_at_the_second_calm(treatment_cost: u32) -> (Sim, Vec<Event>) {
    all_down_with(rules_where_slag_hits_everything(), treatment_cost)
}

pub(super) fn all_down_with(mut rules: Rules, treatment_cost: u32) -> (Sim, Vec<Event>) {
    rules.shields.start.clear();
    rules.shields.metal_cost = 1;
    rules.shields.rare_metal_cost = 1;
    rules.pad.health = 10_000;
    rules.crews.treatment_cost = treatment_cost;
    let mut sim = sim_with(1, rules);
    give(&mut sim, Order::ShelterCrew { crew: 1 });
    run(&mut sim, SALVAGE_AT);
    let pile = sim.snapshot().piles.pop().unwrap().id;
    give(&mut sim, Order::Gather { crew: 1, pile });
    let events = run(&mut sim, 2 * CYCLE - SALVAGE_AT);
    (sim, events)
}

pub(super) fn free_returns(events: &[EventKind]) -> usize {
    let free = |kind: &&EventKind| {
        matches!(
            kind,
            EventKind::CrewRecovered {
                crew: 1,
                rare_metal_paid: 0,
                ..
            }
        )
    };
    events.iter().filter(free).count()
}

#[test]
fn a_crew_returns_free_only_when_the_player_cannot_pay() {
    let held = all_down_at_the_second_calm(10_000).0.snapshot().rare_metal;
    assert!(held > 1);

    let (sim, events) = all_down_at_the_second_calm(held + 1);
    assert_eq!(free_returns(&kinds(events)), 1);
    assert_eq!(sim.snapshot().crews[0].health, 100);

    // Exactly enough is enough, so all three wait for the player to choose.
    let (mut sim, events) = all_down_at_the_second_calm(held);
    assert_eq!(free_returns(&kinds(events)), 0);
    assert!(sim.snapshot().crews.iter().all(|crew| crew.can_be_treated));

    // Spending it on a shield must not leave the player with no crew for a whole cycle.
    let events = give(&mut sim, Order::BuildShield { x: 7, y: 8 });
    assert!(matches!(events[0], EventKind::ShieldPlaced { .. }));
    assert_eq!(free_returns(&events), 1);
    assert_eq!(sim.snapshot().crews[0].health, 100);
}

#[test]
fn crews_are_treated_only_during_calm() {
    let (mut sim, _) = all_down_at_the_second_calm(1);
    run(&mut sim, WARNING_AT);
    assert_eq!(sim.snapshot().phase, Phase::Warning);
    assert!(sim.snapshot().crews.iter().all(|crew| !crew.can_be_treated));
    assert_eq!(
        give(&mut sim, Order::TreatCrew { crew: 1 }),
        [EventKind::OrderRefused {
            reason: RefusedReason::NotCalm
        }]
    );
}

#[test]
fn a_hurt_crew_heals_in_the_shelter() {
    let mut rules = rules_where_slag_hits_everything();
    rules.shields.radius = 0;
    rules.pad.damage_per_size = 0;
    rules.crews.damage_per_size = 1;
    let mut sim = sim_with(1, rules);
    run(&mut sim, SALVAGE_AT);
    assert_eq!(sim.snapshot().crews[0].health, 100 - 8);
    give(&mut sim, Order::ShelterCrew { crew: 1 });
    let events = run(&mut sim, 100);
    assert!(matches!(
        events.last().unwrap().kind,
        EventKind::CrewRecovered { crew: 1, .. }
    ));
    assert_eq!(sim.snapshot().crews[0].health, 100);
}

#[test]
fn repairs_use_metal_and_stop_without_it() {
    let mut rules = rules_where_slag_hits_everything();
    rules.shields.health = 1000;
    rules.shields.radius = MAP_SIZE;
    rules.salvage.old_pile_metal = 5;
    rules.crews.repair_per_second = 2;
    rules.crews.repair_metal_per_second = 3;
    let mut sim = sim_with(1, rules);
    give(&mut sim, Order::Gather { crew: 1, pile: 1 });
    run(&mut sim, SALVAGE_AT);
    let before = sim.snapshot();
    assert_eq!(before.metal, 5);
    assert_eq!(before.repair_metal_per_second, 3);
    assert_eq!(before.repair_health_per_second, 2);
    let damaged = sim.snapshot().shields[0].health;
    assert_eq!(damaged, 1000 - 8 * 30);

    let order = Order::RepairShield { crew: 1, shield: 1 };
    give(&mut sim, order);
    let events = kinds(run(&mut sim, CYCLE - SALVAGE_AT - 1));
    assert_eq!(sim.snapshot().shields[0].health, damaged + 2);
    assert_eq!(sim.snapshot().metal, 2);
    assert!(matches!(
        events.last().unwrap(),
        EventKind::CrewFinished {
            reason: FinishedReason::NoMetal,
            ..
        }
    ));
}

/// The kinds of event as crew 1 empties a small pile and one more second passes. It is told to
/// start on `step`.
fn after_work(step: u32, on: bool) -> (Sim, Vec<EventKind>) {
    let mut rules = rules();
    rules.crews.shelter_after_work = on;
    rules.crews.speed_per_second = MAP_SIZE;
    rules.salvage.old_pile_metal = 1;
    let mut sim = sim_with(1, rules);
    run(&mut sim, step);
    give(&mut sim, Order::Gather { crew: 1, pile: 1 });
    let events = run(&mut sim, 2 * STEPS_PER_SECOND + 10);
    let mut events = kinds(events);
    let finished = |event: &EventKind| matches!(event, EventKind::CrewFinished { .. });
    let finished = events.iter().position(finished).unwrap();
    let events = events.split_off(finished + 1);
    (sim, events)
}

#[test]
fn a_crew_that_finishes_during_a_warning_goes_to_shelter() {
    let (sim, events) = after_work(WARNING_AT, true);
    let now = sim.snapshot();
    let (crew, x, y) = (1, now.pad.x, now.pad.y);
    let task = TaskKind::Shelter;
    assert_eq!(
        events,
        [
            EventKind::CrewSeeksShelter { crew, x, y },
            EventKind::CrewArrived { crew, task, x, y },
        ]
    );
    assert_eq!(now.crews[0].task, task);
}

#[test]
fn a_crew_that_finishes_during_a_fall_goes_to_shelter() {
    let (sim, events) = after_work(FALL_AT, true);
    assert_eq!(sim.snapshot().phase, Phase::Fall);
    let seeks = |event: &EventKind| matches!(event, EventKind::CrewSeeksShelter { crew: 1, .. });
    assert!(events.iter().any(seeks), "{events:?}");
    assert_eq!(sim.snapshot().crews[0].task, TaskKind::Shelter);
}

#[test]
fn a_crew_that_finishes_waits_where_it_is_in_calm_or_with_the_rule_off() {
    for (step, on) in [(0, true), (SALVAGE_AT, true), (WARNING_AT, false)] {
        let (sim, events) = after_work(step, on);
        let seeks = |event: &EventKind| matches!(event, EventKind::CrewSeeksShelter { .. });
        assert!(!events.iter().any(seeks), "{step} {on}");
        assert_eq!(sim.snapshot().crews[0].task, TaskKind::Idle);
    }
}

#[test]
fn crews_with_no_work_go_to_shelter_as_a_warning_begins() {
    for on in [true, false] {
        let mut rules = rules();
        rules.crews.shelter_after_work = on;
        let mut sim = sim_with(1, rules);
        // Crew 1 has work, crew 2 was sent out in the calm, and crew 3 never got an order.
        give(
            &mut sim,
            Order::MoveCrew {
                crew: 2,
                x: 0,
                y: 0,
            },
        );
        run(&mut sim, WARNING_AT - 1);
        give(&mut sim, Order::Gather { crew: 1, pile: 1 });
        let events = kinds(run(&mut sim, 1));
        let sent = |event: &EventKind| match *event {
            EventKind::CrewSeeksShelter { crew, .. } => Some(crew),
            _ => None,
        };
        let sent: Vec<u32> = events.iter().filter_map(sent).collect();
        assert_eq!(sent, if on { vec![2, 3] } else { vec![] });

        // The player has the last word.
        give(
            &mut sim,
            Order::MoveCrew {
                crew: 3,
                x: 0,
                y: 0,
            },
        );
        run(&mut sim, SALVAGE_AT - WARNING_AT - 1);
        let crew = sim.snapshot().crews.swap_remove(2);
        assert_eq!((crew.x, crew.y), (0, 0));
    }
}

#[test]
fn the_player_decides_whether_crews_shelter_by_themselves() {
    for rule in [false, true] {
        for on in [false, true] {
            let mut rules = rules();
            rules.crews.shelter_after_work = rule;
            rules.crews.speed_per_second = MAP_SIZE;
            rules.salvage.old_pile_metal = 1;
            let mut sim = sim_with(1, rules);
            let events = give(&mut sim, Order::SetShelterAlone { on });
            assert_eq!(events, [EventKind::ShelterAloneSet { on }]);
            run(&mut sim, WARNING_AT);
            give(&mut sim, Order::Gather { crew: 1, pile: 1 });
            run(&mut sim, 2 * STEPS_PER_SECOND + 10);
            let task = if on {
                TaskKind::Shelter
            } else {
                TaskKind::Idle
            };
            assert_eq!(sim.snapshot().crews[0].task, task, "{rule} {on}");
        }
    }
}

#[test]
fn a_crew_already_on_its_way_to_shelter_goes_on_when_the_player_turns_it_off() {
    let mut rules = rules();
    rules.crews.shelter_after_work = true;
    rules.salvage.old_pile_metal = 1;
    let mut sim = sim_with(1, rules);
    run(&mut sim, WARNING_AT);
    give(&mut sim, Order::Gather { crew: 1, pile: 1 });
    let seeks = |event: &Event| matches!(event.kind, EventKind::CrewSeeksShelter { .. });
    while !sim.advance().iter().any(seeks) {
        assert!(sim.outcome().is_none());
    }
    let walks = sim.snapshot().crews;
    give(&mut sim, Order::SetShelterAlone { on: false });
    assert_eq!(sim.snapshot().crews, walks);
    while sim.snapshot().crews[0].x != sim.snapshot().pad.x {
        assert_eq!(sim.snapshot().crews[0].task, TaskKind::Shelter);
        sim.advance();
        assert!(sim.outcome().is_none());
    }
}

#[test]
fn a_crew_still_walking_to_shelter_can_be_hurt() {
    let mut rules = rules_where_slag_hits_everything();
    rules.shields.start.clear();
    rules.pad.health = 10_000;
    rules.crews.speed_per_second = 1;
    let mut sim = sim_with(1, rules);
    give(&mut sim, Order::ShelterCrew { crew: 1 });
    run(&mut sim, SALVAGE_AT);
    assert_eq!(sim.snapshot().crews[0].health, 0);
}

#[test]
fn a_repair_crew_follows_a_shield_that_moves() {
    let mut rules = rules_with_small_slag(4);
    rules.shields.health = 1000;
    let mut sim = sim_with(1, rules);
    give(&mut sim, Order::Gather { crew: 1, pile: 1 });
    run(&mut sim, SALVAGE_AT);
    let damaged = sim.snapshot().shields[0].health;
    give(&mut sim, Order::RepairShield { crew: 1, shield: 1 });
    run(&mut sim, 1);
    let (shield, x, y) = (1, 9000, 9000);
    give(&mut sim, Order::MoveShield { shield, x, y });
    let events = kinds(run(&mut sim, CYCLE - SALVAGE_AT - 2));
    let arrived = EventKind::CrewArrived {
        crew: 1,
        task: TaskKind::RepairShield,
        x,
        y,
    };
    assert!(events.contains(&arrived), "{events:?}");
    assert!(sim.snapshot().shields[0].health > damaged);
}

#[test]
fn an_order_to_shelter_again_says_the_crew_is_there() {
    let mut sim = sim(1);
    give(&mut sim, Order::ShelterCrew { crew: 1 });
    run(&mut sim, 100);
    let answer = give(&mut sim, Order::ShelterCrew { crew: 1 });
    assert!(matches!(
        answer[..],
        [
            EventKind::CrewOrdered { .. },
            EventKind::CrewArrived {
                task: TaskKind::Shelter,
                ..
            }
        ]
    ));
}
