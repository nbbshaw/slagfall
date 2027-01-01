use slagfall_planet::{Planet, PlanetSize, RegionId, RegionKind};
use slagfall_sim::{MachineSiteKind, ProvingReason, Stage, StageEvent, StageOrder, StageRules};

use super::machines::{
    DEPOT, FACTORY, SEED, break_site, rules_without_harm, short_sight, sim_at_sites, turn_site,
};
use super::weather::rules_with_fog;
use super::*;

const CALL: Order = Order::Stages(StageOrder::CallProvingFall);

/// Everything is seen, so the first step already leads to the secure stage.
fn staged(last_fall: u32) -> Sim {
    let mut rules = rules();
    rules.stages = Some(StageRules {
        falls_to_call: 3,
        last_fall,
        waves_to_call: 0,
        player_calls: true,
    });
    rules.pad.damage_per_size = 0;
    sim_with(3, rules)
}

fn refused(reason: RefusedReason) -> Vec<EventKind> {
    vec![EventKind::OrderRefused { reason }]
}

fn started(events: &[EventKind]) -> Vec<Stage> {
    let stage = |event: &EventKind| match event {
        EventKind::Stages(StageEvent::StageStarted { stage, .. }) => Some(*stage),
        _ => None,
    };
    events.iter().filter_map(stage).collect()
}

fn called(fall: u32, reason: ProvingReason) -> EventKind {
    EventKind::Stages(StageEvent::ProvingFallCalled { fall, reason })
}

#[test]
fn without_stages_there_is_nothing_to_call() {
    let mut sim = sim(1);
    assert_eq!(give(&mut sim, CALL), refused(RefusedReason::NotSecuredYet));
    let snapshot = serde_json::to_value(sim.snapshot()).unwrap();
    assert!(snapshot.get("stages").is_none());
}

#[test]
fn seeing_enough_ground_ends_the_scouting() {
    let mut rules = fall_loop_rules();
    rules.scouting = serde_json::from_str(&crate::fall_loop::content("scouting").replacen(
        "\"on\": false,",
        "",
        1,
    ))
    .unwrap();
    rules.stages = Some(StageRules {
        falls_to_call: 3,
        last_fall: 12,
        waves_to_call: 0,
        player_calls: true,
    });
    let mut sim = sim_with(1, rules);
    let mut reached = None;
    for (x, y) in [
        (2000, 2000),
        (2000, 14000),
        (14000, 14000),
        (14000, 2000),
        (2000, 2000),
    ] {
        give(&mut sim, move_crew(1, x, y));
        for _ in 0..400 {
            let events = kinds(sim.advance());
            let view = sim.snapshot();
            let scouted = view.scouting.unwrap();
            let is_scouted = scouted.seen_percent >= scouted.goal_percent;
            let stages = started(&events);
            if !stages.is_empty() {
                assert_eq!(stages, [Stage::Secure]);
                assert!(reached.is_none(), "told once");
                reached = Some(view.step);
            }
            assert_eq!(reached.is_some(), is_scouted, "step {}", view.step);
        }
    }
    assert!(reached.is_some());
}

#[test]
fn the_run_ends_after_the_fall_the_player_calls() {
    let mut sim = staged(5);
    assert_eq!(give(&mut sim, CALL), refused(RefusedReason::NotSecuredYet));
    let events = kinds(run(&mut sim, CYCLE + 1));
    assert_eq!(started(&events), [Stage::Secure]);
    let before = sim.snapshot();
    assert_eq!((before.fall, before.last_fall), (2, 3));
    assert!(before.stages.unwrap().can_call_proving_fall);

    let answer = vec![called(2, ProvingReason::Order)];
    assert_eq!(give(&mut sim, CALL), answer);
    let state = sim.checksum();
    assert_eq!(give(&mut sim, CALL), answer, "the same again is safe");
    assert_eq!(state, sim.checksum());
    let after = sim.snapshot();
    assert_eq!(after.last_fall, 2);
    let stages = after.stages.unwrap();
    assert_eq!(stages.proving_fall, Some(2));
    assert!(!stages.can_call_proving_fall);

    let events = run(&mut sim, CYCLE);
    let settled = events.iter().find(|event| {
        let stage = Stage::Settle;
        event.kind == EventKind::Stages(StageEvent::StageStarted { stage, fall: 2 })
    });
    assert_eq!(settled.unwrap().step, CYCLE + SALVAGE_AT);
    assert_eq!(sim.outcome(), Some(Outcome::Survived));
    assert_eq!(sim.step(), 2 * CYCLE);
}

#[test]
fn the_proving_fall_can_be_called_only_in_calm() {
    let mut sim = staged(5);
    run(&mut sim, WARNING_AT);
    assert!(!sim.snapshot().stages.unwrap().can_call_proving_fall);
    assert_eq!(give(&mut sim, CALL), refused(RefusedReason::NotCalm));
}

#[test]
fn a_player_who_waits_gets_the_proving_fall_anyway() {
    let mut sim = staged(12);
    let events = run(&mut sim, 3 * CYCLE);
    let calls: Vec<_> = events
        .iter()
        .filter(|event| {
            let kind = &event.kind;
            matches!(
                kind,
                EventKind::Stages(StageEvent::ProvingFallCalled { .. })
            )
        })
        .collect();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].step, 2 * CYCLE);
    assert_eq!(calls[0].kind, called(3, ProvingReason::Waited));
    assert_eq!(sim.outcome(), Some(Outcome::Survived));
}

#[test]
fn losing_the_pad_in_the_proving_fall_does_not_settle_the_region() {
    let mut rules = rules_where_slag_hits_everything();
    rules.stages = Some(StageRules {
        falls_to_call: 1,
        last_fall: 1,
        waves_to_call: 0,
        player_calls: true,
    });
    rules.shields.start.clear();
    rules.pad.health = 1;
    let mut sim = sim_with(1, rules);
    let events = kinds(run(&mut sim, CYCLE));
    assert!(events.contains(&called(1, ProvingReason::Waited)));
    assert_eq!(sim.outcome(), Some(Outcome::PadLost));
    assert!(!started(&events).contains(&Stage::Settle));
}

/// Nobody scouts, so secure begins only when the ground around a walking crew has been seen.
fn slow_scouting(last_fall: u32) -> Sim {
    let mut rules = rules();
    rules.scouting = serde_json::from_value(serde_json::json!({
        "pad_sight": 1,
        "crew_sight": {
            "glass_desert": 5, "slag_sea": 5, "fungus_forest": 5, "polar_ice": 5,
            "canyon": 5, "megastructure": 5, "caves": 5
        },
        "building_sight": 1,
        "goal_percent": 8,
        "stops_for_slag": true
    }))
    .unwrap();
    rules.stages = Some(StageRules {
        falls_to_call: 3,
        last_fall,
        waves_to_call: 0,
        player_calls: true,
    });
    rules.pad.damage_per_size = 0;
    rules.crews.damage_per_size = 0;
    sim_with(3, rules)
}

#[test]
fn falls_to_choose_from_are_counted_from_the_secure_stage() {
    // In calm the coming fall counts. Later it is too late to call that one.
    for (at, by) in [(CYCLE + 10, 4), (CYCLE + WARNING_AT + 10, 5)] {
        let mut sim = slow_scouting(12);
        run(&mut sim, at);
        assert_eq!(sim.snapshot().stages.unwrap().prove_by, None);
        assert_eq!(sim.snapshot().last_fall, 12);
        give(&mut sim, move_crew(1, 1000, 1000));
        run(&mut sim, 400);
        let now = sim.snapshot();
        assert_eq!(now.stages.unwrap().prove_by, Some(by));
        assert_eq!(now.last_fall, by);
    }
}

#[test]
fn a_region_that_is_never_ready_is_not_taken() {
    let mut sim = slow_scouting(2);
    let events = kinds(run(&mut sim, 2 * CYCLE));
    assert!(started(&events).is_empty());
    assert_eq!(sim.outcome(), Some(Outcome::NotSecured));

    // Secured during the last fall, which is too late to prove anything.
    let mut sim = slow_scouting(2);
    run(&mut sim, CYCLE + WARNING_AT + 10);
    give(&mut sim, move_crew(1, 1000, 1000));
    let events = kinds(run(&mut sim, CYCLE));
    assert_eq!(started(&events), [Stage::Secure]);
    assert_eq!(sim.outcome(), Some(Outcome::NotSecured));
}

#[test]
fn a_slag_sea_has_nothing_to_clear() {
    let sea = |planet: &Planet| {
        let mut regions = planet.size().regions();
        regions.find(|&at| planet.kind(at) == Some(RegionKind::SlagSea))
    };
    let mut planets = (0..).map(|seed| Planet::new(seed, PlanetSize::Small));
    let land = planets
        .find_map(|planet| planet.region(sea(&planet)?))
        .unwrap();
    let mut rules = rules();
    rules.stages = Some(StageRules {
        falls_to_call: 3,
        last_fall: 12,
        waves_to_call: 0,
        player_calls: true,
    });
    // Nor does the hive live there.
    for hive in [None, Some(super::hive::hive_rules())] {
        let rules = Rules {
            hive,
            ..rules.clone()
        };
        let mut sim = Sim::new(1, rules, land.clone()).unwrap();
        assert_eq!(started(&kinds(sim.advance())), [Stage::Secure]);
    }
}

/// The other islands are out of reach on foot.
#[test]
fn only_ground_that_crews_can_reach_has_to_be_scouted() {
    let (seed, at) = (
        0,
        RegionId {
            face: 0,
            x: 0,
            y: 0,
        },
    );
    let planet = Planet::new(seed, PlanetSize::Small);
    assert_eq!(planet.kind(at), Some(RegionKind::SlagSea));
    let land = planet.region(at).unwrap();
    let mut rules = held_by_a_factory();
    rules.scouting = Some(short_sight());
    rules.crews.walk_around = true;
    let mut sim = Sim::new(seed, rules, land.clone()).unwrap();
    let in_reach = land.reachable_from(land.landing_site());
    let in_reach = (0..64 * 64).filter(|&tile| in_reach[tile]);
    let mut stages = Vec::new();
    for tile in in_reach.step_by(10) {
        assert_eq!(stage(&sim), Stage::Scout);
        let middle = |tile: usize| tile as i32 * 256 + 128;
        give(&mut sim, move_crew(1, middle(tile % 64), middle(tile / 64)));
        stages = started(&kinds(run(&mut sim, 200)));
        if !stages.is_empty() {
            break;
        }
    }
    assert_eq!(stages, [Stage::Secure]);
    let seen = sim.seen().iter().filter(|&&seen| seen == 1).count();
    assert!(seen < 4096 / 5);
}

fn held_by_a_factory() -> Rules {
    let mut rules = rules_without_harm();
    rules.stages = Some(StageRules {
        falls_to_call: 3,
        last_fall: 12,
        waves_to_call: 0,
        player_calls: true,
    });
    rules
}

fn stage(sim: &Sim) -> Stage {
    sim.snapshot().stages.unwrap().stage
}

#[test]
fn finding_the_factory_ends_the_scouting() {
    let mut rules = held_by_a_factory();
    rules.scouting = Some(ScoutingRules {
        goal_percent: 1,
        stops_for_slag: true,
        ..short_sight()
    });
    let mut sim = sim_with(SEED, rules);
    run(&mut sim, 10);
    let scouted = sim.snapshot().scouting.unwrap();
    assert!(scouted.seen_percent >= scouted.goal_percent);
    assert_eq!(stage(&sim), Stage::Scout, "seen ground is not enough");
    let (_, x, y) = FACTORY;
    give(&mut sim, move_crew(1, x, y));
    let events = kinds(run(&mut sim, 500));
    let found = |event: &EventKind| {
        let kind = MachineSiteKind::Factory;
        matches!(event, EventKind::Machines(MachineEvent::SiteFound { kind: is, .. }) if *is == kind)
    };
    assert!(events.iter().any(found));
    assert_eq!(started(&events), [Stage::Clear]);
}

/// Otherwise the region could never be taken.
#[test]
fn finding_the_wreck_of_the_factory_clears_the_region_at_once() {
    let mut rules = held_by_a_factory();
    rules.scouting = Some(short_sight());
    let machines = rules.machines.as_mut().unwrap();
    (machines.hit_radius, machines.factory.damage_per_size) = (16_384, 100);
    rules.waves = super::waves::rules_with_waves().waves;
    rules.stages.as_mut().unwrap().waves_to_call = 2;
    let mut sim = sim_with(SEED, rules);
    let events = kinds(run(&mut sim, CYCLE));
    assert_eq!(started(&events), [], "nobody has found it");
    let (_, x, y) = FACTORY;
    give(&mut sim, move_crew(1, x, y));
    let events = kinds(run(&mut sim, 500));
    assert_eq!(started(&events), [Stage::Clear, Stage::Secure]);
    // No wave is over yet, but the factory was enough of a fight.
    assert_eq!(sim.snapshot().stages.unwrap().waves_before_call, 0);
}

#[test]
fn a_region_is_cleared_once_its_factory_is_broken() {
    let mut sim = sim_at_sites(held_by_a_factory());
    give(&mut sim, break_site(1, DEPOT));
    let events = kinds(run(&mut sim, 310));
    assert_eq!(started(&events), [], "the other sites do not hold it");
    assert_eq!(stage(&sim), Stage::Clear);
    give(&mut sim, break_site(3, FACTORY));
    let events = kinds(run(&mut sim, 310));
    assert_eq!(started(&events), [Stage::Secure]);
}

#[test]
fn a_region_is_cleared_once_its_factory_is_turned() {
    let mut rules = held_by_a_factory();
    // Nobody guards the sites outside calm.
    rules.phases.salvage_seconds = 60;
    let mut sim = sim_at_sites(rules);
    let mut secure_after = Vec::new();
    for _ in 0..2 {
        while sim.snapshot().phase != Phase::Salvage {
            sim.advance();
        }
        give(&mut sim, turn_site(3, FACTORY));
        run(&mut sim, 210);
        secure_after.push(stage(&sim) == Stage::Secure);
        while sim.snapshot().phase != Phase::Calm {
            sim.advance();
        }
    }
    assert_eq!(secure_after, [false, true], "it takes two visits");
}

/// The numbers for falls say how long a run without stages is, so they must not cut the weather.
#[test]
fn weather_comes_only_in_falls_the_region_still_has() {
    let mut rules = rules();
    rules.falls.count = 1;
    rules.stages = Some(StageRules {
        falls_to_call: 3,
        last_fall: 12,
        waves_to_call: 0,
        player_calls: true,
    });
    rules.weather = rules_with_fog().weather;
    let weather = rules.weather.as_mut().unwrap();
    (weather.first_fall, weather.falls_between) = (2, 1);
    let mut sim = sim_with(3, rules);
    sim.advance();
    assert_eq!(sim.snapshot().weather.unwrap().fall, 2);
    give(&mut sim, CALL);
    assert_eq!(sim.snapshot().weather, None, "the region ends before it");
}

#[test]
fn a_player_who_may_not_call_gets_the_proving_fall_by_itself() {
    let mut rules = staged(5).rules().clone();
    let stages = rules.stages.as_mut().unwrap();
    (stages.player_calls, stages.falls_to_call) = (false, 5);
    let mut sim = sim_with(1, rules);
    let events = kinds(run(&mut sim, CYCLE + 1));
    assert_eq!(started(&events), [Stage::Secure]);
    let now = sim.snapshot().stages.unwrap();
    assert!(!now.can_call_proving_fall && !now.player_calls);
    assert_eq!(now.prove_by, Some(5));
    assert_eq!(give(&mut sim, CALL), refused(RefusedReason::SwitchedOff));
    let events = kinds(run(&mut sim, 3 * CYCLE));
    assert!(events.contains(&called(5, ProvingReason::Waited)));
}
