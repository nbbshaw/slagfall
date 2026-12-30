use slagfall_planet::{Region, RegionPos};
use slagfall_sim::{
    Command, Cover, Event, EventKind, FinishedReason, MAP_SIZE, Order, Outcome, Phase,
    RefusedReason, Replay, Rules, SavedReason, Sim, TaskKind, platform_check,
};

const RULES: &str = include_str!("../../../game/data/fall_loop.json");
const CHECK: &str = include_str!("platform_check.json");

/// Steps in one whole cycle, and in the parts of it, with the shipped rules.
const CYCLE: u32 = 2850;
const WARNING_AT: u32 = 1500;
const FALL_AT: u32 = 1950;
const SALVAGE_AT: u32 = 2250;

fn rules() -> Rules {
    Rules::from_json(RULES).unwrap()
}

/// Every piece of slag reaches everything on the map, so tests need not aim.
fn rules_where_slag_hits_everything() -> Rules {
    let mut rules = rules();
    rules.falls.blast_radius_per_size = MAP_SIZE;
    rules
}

fn sim_with(seed: u64, rules: Rules) -> Sim {
    Sim::new(seed, rules, Region::flat()).unwrap()
}

fn sim(seed: u64) -> Sim {
    sim_with(seed, rules())
}

fn give(sim: &mut Sim, order: Order) -> Vec<EventKind> {
    let step = sim.step();
    kinds(sim.command(&Command { step, order }))
}

fn kinds(events: Vec<Event>) -> Vec<EventKind> {
    events.into_iter().map(|event| event.kind).collect()
}

fn run(sim: &mut Sim, steps: u32) -> Vec<Event> {
    (0..steps).flat_map(|_| sim.advance()).collect()
}

fn move_crew(crew: u32, x: i32, y: i32) -> Order {
    Order::MoveCrew { crew, x, y }
}

/// If this fails on one platform only, that platform disagrees with the others and must be
/// fixed. If it fails everywhere, the rules changed: when that was the intent, put the new
/// checksum in the file and say so in the pull request.
#[test]
fn recorded_run_reaches_the_recorded_checksum() {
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

/// The design lead's rule: 4 zones and 8 slag, then 1 zone and 2 slag more each time.
#[test]
fn every_fall_is_heavier_than_the_last_and_lands_where_it_was_forecast() {
    let mut surprises = [0; 3];
    for seed in 0..100 {
        let mut rules = rules();
        rules.pad.damage_per_size = 0;
        let mut sim = sim_with(seed, rules);
        let mut earlier = None;
        for fall in 1..=6 {
            let events = run(&mut sim, CYCLE);
            let start = (fall - 1) * CYCLE;
            let forecast: Vec<_> = events
                .iter()
                .filter_map(|event| match &event.kind {
                    EventKind::ZoneForecast(zone) => Some(zone),
                    _ => None,
                })
                .collect();
            let likely: u32 = forecast.iter().map(|zone| zone.likely_size).sum();
            assert_eq!((forecast.len() as u32, likely), (3 + fall, 6 + 2 * fall));

            let (mut pieces, mut slag) = (0, 0);
            for event in &events {
                let (EventKind::SlagLanded {
                    zone, x, y, size, ..
                }
                | EventKind::ShieldHeld {
                    zone, x, y, size, ..
                }) = event.kind
                else {
                    continue;
                };
                pieces += 1;
                slag += size;
                let zone = forecast.iter().find(|other| other.zone == zone).unwrap();
                let (dx, dy) = (i64::from(x - zone.x), i64::from(y - zone.y));
                assert!(dx * dx + dy * dy <= i64::from(zone.radius).pow(2));
                assert!((0..MAP_SIZE).contains(&x) && (0..MAP_SIZE).contains(&y));
                assert!((1..=3).contains(&size));
                surprises[(1 + size - zone.likely_size) as usize] += 1;
                assert!((start + FALL_AT + 1..start + SALVAGE_AT).contains(&event.step));
            }
            assert_eq!((pieces, slag), (3 + fall, likely));

            let first = Some((forecast[0].x, forecast[0].y));
            assert_ne!(first, earlier, "two falls in a row started the same");
            earlier = first;
        }
    }
    let [smaller, same, larger] = surprises;
    assert!(smaller == larger && smaller > 300 && same > smaller + larger);
}

#[test]
fn player_orders_do_not_change_the_forecast() {
    let mut quiet = sim(9);
    let mut busy = sim(9);
    give(&mut busy, move_crew(1, 100, 100));
    give(
        &mut busy,
        Order::MoveShield {
            shield: 1,
            x: 5,
            y: 5,
        },
    );
    run(&mut quiet, WARNING_AT);
    run(&mut busy, WARNING_AT);
    assert!(!quiet.snapshot().zones.is_empty());
    assert_eq!(quiet.snapshot().zones, busy.snapshot().zones);
}

#[test]
fn riskier_land_gets_more_zones() {
    let land = Region::generate(5, RegionPos { x: 0, y: 0 });
    let average =
        |risks: &[u8]| risks.iter().map(|&risk| u64::from(risk)).sum::<u64>() / risks.len() as u64;
    let mut rules = rules();
    rules.falls.near_pad_percent = 0;
    let mut hit = Vec::new();
    for seed in 0..200 {
        let mut sim = Sim::new(seed, rules.clone(), land.clone()).unwrap();
        run(&mut sim, WARNING_AT);
        for zone in sim.snapshot().zones {
            hit.push(land.fall_risk()[(zone.y / 256 * 64 + zone.x / 256) as usize]);
        }
    }
    let (land, hit) = (average(land.fall_risk()), average(&hit));
    assert!(hit > land + 5, "land {land}, hit {hit}");
}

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
fn a_shield_that_holds_saves_everything_but_uses_up_the_slag() {
    let mut rules = rules_where_slag_hits_everything();
    rules.shields.radius = MAP_SIZE;
    rules.shields.health = 10_000;
    let mut sim = sim_with(1, rules);
    let piles = sim.snapshot().piles;
    run(&mut sim, SALVAGE_AT);
    let after = sim.snapshot();
    assert_eq!(after.shields[0].health, 10_000 - 8 * 30);
    assert_eq!(after.pad.health, after.pad.max_health);
    assert!(after.crews.iter().all(|crew| crew.health == 100));
    assert_eq!(after.piles, piles);
}

/// Players must be able to say why they lost something.
#[test]
fn damage_says_whether_a_shield_was_missing_broken_or_late() {
    let causes = |radius: i32, move_it: bool| {
        let mut rules = rules_where_slag_hits_everything();
        rules.shields.radius = radius;
        rules.shields.health = 1;
        rules.shields.setup_seconds = 3600;
        rules.pad.health = 10_000;
        rules.crews.health = 10_000;
        let mut sim = sim_with(1, rules);
        if move_it {
            let order = Order::MoveShield {
                shield: 1,
                x: 9,
                y: 9,
            };
            give(&mut sim, order);
        }
        let mut pad = Vec::new();
        let mut crew = Vec::new();
        for event in run(&mut sim, SALVAGE_AT) {
            match event.kind {
                EventKind::PadDamaged { cover, shield, .. } => pad.push((cover, shield)),
                EventKind::CrewHurt {
                    crew: 1,
                    cover,
                    shield,
                    ..
                } => crew.push((cover, shield)),
                _ => {}
            }
        }
        assert_eq!(pad, crew);
        pad
    };
    let none = (Cover::None, None);
    let [broken, setting_up, failed] =
        [Cover::Broken, Cover::SettingUp, Cover::Failed].map(|cover| (cover, Some(1)));
    assert_eq!(causes(MAP_SIZE, false), [failed, broken, broken, broken]);
    assert_eq!(causes(MAP_SIZE, true), [setting_up; 4]);
    assert_eq!(causes(0, true), [none; 4]);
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
    let mut rules = rules_where_slag_hits_everything();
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

fn free_returns(events: &[EventKind]) -> usize {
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

/// The design lead's rule: a full shield stops any one piece.
#[test]
fn a_full_shield_holds_the_largest_slag_once() {
    let rules = rules();
    let worst = rules.falls.largest_size * rules.shields.damage_per_size;
    assert!(rules.shields.health > worst && rules.shields.health <= 2 * worst);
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
fn losing_the_pad_ends_the_run_at_once() {
    let mut rules = rules_where_slag_hits_everything();
    rules.shields.radius = 0;
    rules.pad.health = 1;
    let mut sim = sim_with(1, rules);
    let away = Order::MoveShield {
        shield: 1,
        x: 0,
        y: 0,
    };
    give(&mut sim, away);
    let events = run(&mut sim, CYCLE);
    let [.., hit, ended] = &events[..] else {
        panic!("{events:?}");
    };
    assert!(matches!(hit.kind, EventKind::PadDamaged { health: 0, .. }));
    assert!(matches!(
        ended.kind,
        EventKind::RunEnded {
            outcome: Outcome::PadLost,
            fall: 1,
            ..
        }
    ));
    assert_eq!(hit.step, ended.step);
}

#[test]
fn gathering_empties_a_pile_one_second_at_a_time() {
    let mut sim = sim(1);
    let pile = sim.snapshot().piles[0].clone();
    give(
        &mut sim,
        Order::Gather {
            crew: 1,
            pile: pile.id,
        },
    );
    give(
        &mut sim,
        Order::Gather {
            crew: 2,
            pile: pile.id,
        },
    );
    let events = run(&mut sim, WARNING_AT - 1);
    let gathered: u32 = events
        .iter()
        .map(|event| match event.kind {
            EventKind::MetalGathered { metal, .. } => metal,
            _ => 0,
        })
        .sum();
    assert_eq!((pile.metal, pile.heat_percent), (40, 0));
    assert_eq!((gathered, sim.snapshot().metal), (40, 40));
    let finished = events
        .iter()
        .filter(|event| {
            let reason = FinishedReason::PileEmpty;
            matches!(event.kind, EventKind::CrewFinished { reason: why, .. } if why == reason)
        })
        .count();
    assert_eq!(finished, 2, "both crews are told");
    assert!(sim.snapshot().piles.iter().all(|other| other.id != pile.id));
}

#[test]
fn slag_loses_its_rare_metal_in_steps_and_keeps_the_rest() {
    let mut rules = rules();
    rules.shields.start.clear();
    rules.pad.health = 10_000;
    let mut sim = sim_with(1, rules);
    let events = run(&mut sim, FALL_AT + 300);
    let (landed, pile, size) = events
        .iter()
        .find_map(|event| match event.kind {
            EventKind::SlagLanded { pile, size, .. } => Some((event.step, pile, size)),
            _ => None,
        })
        .unwrap();
    let mut drops = Vec::new();
    for event in events.into_iter().chain(run(&mut sim, 600)) {
        if let EventKind::SlagCooled {
            pile: which,
            heat,
            rare_metal,
            rare_metal_lost,
            ..
        } = event.kind
            && which == pile
        {
            assert_eq!(rare_metal_lost, 3 * size);
            drops.push((event.step - landed, heat, rare_metal));
        }
    }
    assert_eq!(drops, [(200, 2, 6 * size), (400, 1, 3 * size), (600, 0, 0)]);
    let piles = sim.snapshot().piles;
    let cold = piles.iter().find(|other| other.id == pile).unwrap();
    assert_eq!((cold.heat, cold.heat_percent), (0, 0));
    assert_eq!((cold.rare_metal, cold.metal), (0, size * 10));
    assert_eq!(
        (cold.cools_at_step, cold.rare_metal_after_cooling),
        (None, 0)
    );
}

/// Crews gather some of it along the way, so the promise has to hold for part of a pile too.
#[test]
fn the_snapshot_says_when_slag_next_cools_and_what_will_be_left() {
    let mut rules = rules();
    rules.shields.start.clear();
    rules.pad.health = 10_000;
    rules.crews.damage_per_size = 0;
    let mut sim = sim_with(1, rules);
    run(&mut sim, FALL_AT);
    let mut drops = 0;
    while sim.step() < CYCLE {
        let before = sim.snapshot();
        for event in sim.advance() {
            if let EventKind::SlagCooled {
                pile, rare_metal, ..
            } = event.kind
            {
                let pile = before.piles.iter().find(|other| other.id == pile).unwrap();
                assert_eq!(pile.cools_at_step, Some(event.step));
                assert_eq!(pile.rare_metal_after_cooling, rare_metal);
                drops += 1;
            }
        }
        let now = sim.snapshot();
        assert!(
            now.piles
                .iter()
                .all(|pile| pile.cools_at_step.is_none_or(|step| step > now.step))
        );
        if let Some(pile) = now.piles.iter().rfind(|pile| pile.rare_metal > 0) {
            let pile = pile.id;
            give(&mut sim, Order::Gather { crew: 1, pile });
        }
    }
    assert!(drops > 8, "{drops}");
}

/// Losing the pad ends a step early, which once let slag due to cool on that step stay hot.
#[test]
fn slag_never_holds_more_than_its_heat_allows() {
    // Quick cooling makes the two fall on the same step in several of these runs.
    let mut rules = rules();
    rules.salvage.cooling_step_seconds = 1;
    for seed in 0..100 {
        let mut sim = sim_with(seed, rules.clone());
        while sim.outcome().is_none() {
            sim.advance();
        }
        for pile in sim.snapshot().piles {
            assert_eq!(
                pile.cools_at_step, None,
                "nothing cools once the run is over"
            );
            assert_eq!(pile.rare_metal_after_cooling, pile.rare_metal);
            assert!(pile.rare_metal <= 3 * pile.heat * pile.size, "seed {seed}");
        }
    }
}

#[test]
fn fresh_slag_is_at_full_heat() {
    let mut rules = rules();
    rules.shields.start.clear();
    let mut sim = sim_with(1, rules);
    loop {
        let events = kinds(sim.advance());
        if events
            .iter()
            .any(|kind| matches!(kind, EventKind::SlagLanded { .. }))
        {
            break;
        }
    }
    let pile = sim.snapshot().piles.pop().unwrap();
    assert_eq!((pile.heat, pile.heat_percent), (3, 100));
    assert_eq!(pile.rare_metal, pile.size * 9);
}

#[test]
fn repairs_use_metal_and_stop_without_it() {
    let mut rules = rules_where_slag_hits_everything();
    rules.shields.health = 1000;
    rules.shields.radius = MAP_SIZE;
    rules.salvage.old_pile_metal = 5;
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

#[test]
fn each_shield_costs_more_and_protects_only_once_set_up() {
    let mut rules = rules();
    rules.shields.metal_cost = 10;
    rules.shields.rare_metal_cost = 0;
    let first = rules.shields.start[0].clone();
    rules.shields.start = vec![first; 3];
    let mut sim = sim_with(1, rules);
    give(&mut sim, Order::Gather { crew: 1, pile: 1 });
    run(&mut sim, WARNING_AT - 1);
    let before = sim.snapshot();
    // The shields that were there from the start do not raise the price.
    assert_eq!((before.metal, before.shield_metal_cost), (40, 10));
    let step = sim.step();
    assert_eq!(
        give(&mut sim, Order::BuildShield { x: 7, y: 8 }),
        [EventKind::ShieldPlaced {
            shield: 4,
            x: 7,
            y: 8,
            ready_at_step: step + 150
        }]
    );
    let after = sim.snapshot();
    assert_eq!((after.metal, after.shield_metal_cost), (30, 70));
    let events = run(&mut sim, 150);
    assert!(events.contains(&Event {
        step: step + 150,
        kind: EventKind::ShieldReady {
            shield: 4,
            x: 7,
            y: 8
        }
    }));
}

/// Every piece of slag is size 1, so shield damage is easy to add up.
fn rules_with_small_slag(zones: u32) -> Rules {
    let mut rules = rules_where_slag_hits_everything();
    rules.falls.largest_size = 1;
    rules.falls.first_zones = zones;
    rules.falls.first_slag = zones;
    rules.falls.extra_zones = 1;
    rules.falls.extra_slag = 1;
    rules.shields.radius = MAP_SIZE;
    rules.shields.damage_per_size = 35;
    rules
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
fn a_hit_equal_to_what_a_shield_has_left_breaks_it() {
    let mut rules = rules_with_small_slag(4);
    rules.shields.health = 70;
    let mut sim = sim_with(1, rules);
    let hits: Vec<_> = kinds(run(&mut sim, SALVAGE_AT))
        .into_iter()
        .filter_map(|kind| match kind {
            EventKind::ShieldHeld { health, .. } => Some(("held", health)),
            EventKind::ShieldFailed { damage, .. } => Some(("failed", damage)),
            _ => None,
        })
        .collect();
    assert_eq!(hits, [("held", 35), ("failed", 35)]);
}

#[test]
fn the_strongest_shield_takes_each_hit() {
    let mut rules = rules_with_small_slag(4);
    let second = rules.shields.start[0].clone();
    rules.shields.start.push(second);
    let mut sim = sim_with(1, rules);
    let hit: Vec<_> = kinds(run(&mut sim, SALVAGE_AT))
        .into_iter()
        .filter_map(|kind| match kind {
            EventKind::ShieldHeld { shield, .. } => Some(shield),
            _ => None,
        })
        .collect();
    assert_eq!(hit, [1, 2, 1, 2]);
}

/// With 100 pieces in 9 steps, many land together.
#[test]
fn nothing_more_lands_once_the_pad_is_lost() {
    let mut rules = rules_with_small_slag(100);
    rules.phases.fall_seconds = 1;
    rules.shields.start.clear();
    rules.pad.health = 1;
    let mut sim = sim_with(1, rules);
    let events = run(&mut sim, SALVAGE_AT);
    let landed = events
        .iter()
        .filter(|event| matches!(event.kind, EventKind::SlagLanded { .. }))
        .count();
    assert_eq!(landed, 1);
    let last = &events.last().unwrap().kind;
    assert!(matches!(last, EventKind::RunEnded { .. }));
}

#[test]
fn a_shield_protects_from_the_step_it_is_ready_and_not_before() {
    let mut rules = rules_with_small_slag(4);
    rules.shields.setup_seconds = 1;
    let first_hit = |moved_on: Option<u32>| {
        let mut sim = sim_with(1, rules.clone());
        loop {
            if moved_on == Some(sim.step()) {
                give(
                    &mut sim,
                    Order::MoveShield {
                        shield: 1,
                        x: 7,
                        y: 7,
                    },
                );
            }
            for event in sim.advance() {
                match event.kind {
                    EventKind::ShieldHeld { .. } => return (event.step, true),
                    EventKind::SlagLanded { .. } => return (event.step, false),
                    _ => {}
                }
            }
        }
    };
    let (step, _) = first_hit(None);
    assert_eq!(first_hit(Some(step - 10)), (step, true));
    assert_eq!(first_hit(Some(step - 9)), (step, false));
}

#[test]
fn repeating_a_shield_order_does_not_start_its_setup_again() {
    let mut sim = sim(1);
    let order = Order::MoveShield {
        shield: 1,
        x: 5,
        y: 5,
    };
    let first = give(&mut sim, order.clone());
    run(&mut sim, 149);
    assert_eq!(give(&mut sim, order), first);
    let ready = EventKind::ShieldReady {
        shield: 1,
        x: 5,
        y: 5,
    };
    assert_eq!(kinds(sim.advance()), [ready]);
}

/// The shield covers only the middle of the pad, so no slag hits it, but every blast reaches
/// the pad.
#[test]
fn a_shield_that_saves_something_from_a_blast_says_so() {
    let mut rules = rules();
    rules.shields.radius = 0;
    rules.falls.blast_radius_per_size = MAP_SIZE;
    rules.crews.start[0].x = 0;
    let mut sim = sim_with(1, rules);
    let before = sim.snapshot();
    let events = kinds(run(&mut sim, SALVAGE_AT));
    let (x, y) = (before.pad.x, before.pad.y);
    let mut saved = (0, 0);
    for event in &events {
        match *event {
            EventKind::PadSaved {
                shield: 1,
                x: at_x,
                y: at_y,
                ..
            } if (at_x, at_y) == (x, y) => saved.0 += 1,
            EventKind::CrewSaved {
                crew: 1,
                reason: SavedReason::Shield,
                shield: Some(1),
                ..
            } => saved.1 += 1,
            _ => {}
        }
    }
    assert_eq!(saved, (4, 4));
    assert_eq!(sim.snapshot().pad, before.pad);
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

#[test]
fn bad_content_is_named_in_the_error() {
    for (from, to, named) in [
        (
            "\"fall_seconds\": 30",
            "\"fall_seconds\": 0",
            "fall_seconds",
        ),
        (
            "\"zone_radius\": 768",
            "\"zone_radius\": 4097",
            "zone_radius",
        ),
        ("per_second\": 384", "per_second\": 0", "speed_per_second"),
        ("\"calm_seconds\"", "\"calm_secs\"", "calm_secs"),
        ("\"first_slag\": 8", "\"first_slag\": 3", "slag in fall 1"),
        ("\"extra_slag\": 2", "\"extra_slag\": 9", "slag in fall 2"),
        ("_percent\": 60", "_percent\": 101", "near_pad_percent"),
        ("[9, 6, 3]", "[9, 9, 3]", "rare_metal_per_size"),
        ("\"metal_cost\": 60", "\"metal_cost\": 0", "metal_cost"),
        (
            "_cost\": 30,\n    \"gather",
            "_cost\": 10001,\n    \"gather",
            "treatment_cost",
        ),
    ] {
        let text = RULES.replace(from, to);
        assert_ne!(text, RULES, "{from}");
        let error = Rules::from_json(&text).unwrap_err();
        assert!(error.contains(named), "{error}");
    }
}

#[test]
fn a_seed_comes_back_as_the_signed_number_it_was() {
    let sim = sim((-5_i64).cast_unsigned());
    assert_eq!(sim.snapshot().seed, "-5");
}

/// Clippy catches decimal sums and most ways to read the clock. This catches the rest.
#[test]
fn no_source_file_uses_decimal_types_or_the_clock() {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/src");
    let mut files = 0;
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        let text = std::fs::read_to_string(&path).unwrap();
        for banned in ["f32", "f64", "UNIX_EPOCH"] {
            assert!(!text.contains(banned), "{banned} in {path:?}");
        }
        files += 1;
    }
    assert!(files > 1);
}

#[test]
fn a_broken_shield_that_moves_does_not_say_it_is_ready() {
    let mut rules = rules_where_slag_hits_everything();
    rules.pad.damage_per_size = 0;
    rules.shields.health = 1;
    rules.shields.radius = MAP_SIZE;
    let mut sim = sim_with(1, rules);
    run(&mut sim, SALVAGE_AT);
    assert_eq!(sim.snapshot().shields[0].health, 0);
    give(
        &mut sim,
        Order::MoveShield {
            shield: 1,
            x: 5,
            y: 5,
        },
    );
    let events = kinds(run(&mut sim, 200));
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, EventKind::ShieldReady { .. })),
        "a broken shield protects nothing: {events:?}"
    );
}
