//! Sites with old machines, which are off in the shipped rules.

use super::*;
use slagfall_sim::{BeaconEvent, BeaconOrder, BeaconRules, FogRules, WeatherRules};

/// The sites of flat land with seed 1, and where they stand.
pub(super) const SEED: u64 = 1;
pub(super) const DEPOT: (u32, i32, i32) = (4, 10_624, 3968);
const GUARD_POST: (u32, i32, i32) = (5, 7552, 3712);
pub(super) const FACTORY: (u32, i32, i32) = (7, 2432, 7296);

const START: [(u32, (u32, i32, i32)); 3] = [(1, DEPOT), (2, GUARD_POST), (3, FACTORY)];

pub(super) fn machine_rules() -> MachineRules {
    let small_site = SiteRules {
        health: 100,
        damage_per_size: 100,
        metal: 40,
        rare_metal: 0,
    };
    let factory = SiteRules {
        damage_per_size: 34,
        metal: 80,
        rare_metal: 10,
        ..small_site.clone()
    };
    MachineRules {
        break_seconds: 30,
        turn_seconds: 20,
        hit_radius: 512,
        small_site,
        factory,
    }
}

fn rules_with_machines() -> Rules {
    let mut rules = rules();
    rules.machines = Some(machine_rules());
    rules
}

/// Falls that hurt no crew and hit no site.
pub(super) fn rules_without_harm() -> Rules {
    let mut rules = rules_with_machines();
    rules.falls.blast_radius_per_size = 0;
    rules.pad.health = 10_000;
    rules.machines.as_mut().unwrap().hit_radius = 0;
    rules
}

/// Crews 1, 2 and 3 stand at the depot, the guard post and the factory.
pub(super) fn sim_at_sites(rules: Rules) -> Sim {
    let mut sim = sim_with(SEED, rules);
    for (crew, (_, x, y)) in START {
        give(&mut sim, move_crew(crew, x, y));
    }
    run(&mut sim, 500);
    for (crew, (_, (_, x, y))) in sim.snapshot().crews.iter().zip(START) {
        assert_eq!((crew.x, crew.y), (x, y));
    }
    sim
}

pub(super) fn break_site(crew: u32, (site, ..): (u32, i32, i32)) -> Order {
    Order::Machines(MachineOrder::BreakSite { crew, site })
}

pub(super) fn turn_site(crew: u32, (site, ..): (u32, i32, i32)) -> Order {
    Order::Machines(MachineOrder::TurnSite { crew, site })
}

fn site(sim: &Sim, (id, ..): (u32, i32, i32)) -> SiteView {
    let mut sites = sim.snapshot().sites.into_iter().flatten();
    sites.find(|site| site.id == id).unwrap()
}

fn refused(reason: RefusedReason) -> [EventKind; 1] {
    [EventKind::OrderRefused { reason }]
}

fn finishes(events: &[Event]) -> Vec<(u32, FinishedReason)> {
    let finish = |event: &Event| match event.kind {
        EventKind::CrewFinished { crew, reason, .. } => Some((crew, reason)),
        _ => None,
    };
    events.iter().filter_map(finish).collect()
}

/// From the start to the first step of the warning before this fall.
fn go_to_warning(sim: &mut Sim, fall: u32) {
    let steps = WARNING_AT + (fall - 1) * CYCLE - sim.step();
    run(sim, steps);
    assert_eq!(sim.snapshot().phase, Phase::Warning);
}

#[test]
fn the_shipped_game_has_no_sites() {
    let mut sim = sim(SEED);
    assert_eq!(sim.snapshot().sites, None);
    let answer = give(&mut sim, break_site(1, DEPOT));
    assert_eq!(answer, refused(RefusedReason::NoSuchSite));
}

#[test]
fn a_crew_breaks_a_site_and_brings_back_its_metal() {
    let mut sim = sim_at_sites(rules_with_machines());
    let before = sim.snapshot();
    give(&mut sim, break_site(3, FACTORY));
    run(&mut sim, 299);
    assert_eq!(site(&sim, FACTORY).state, SiteState::Working);
    let events = run(&mut sim, 1);
    assert_eq!(finishes(&events), [(3, FinishedReason::WorkDone)]);

    let after = sim.snapshot();
    assert_eq!(site(&sim, FACTORY).state, SiteState::Broken);
    assert_eq!(after.metal, before.metal + 80);
    assert_eq!(after.rare_metal, before.rare_metal + 10);
    assert_eq!(after.rare_metal_gathered, before.rare_metal_gathered + 10);
    for order in [break_site(3, FACTORY), turn_site(3, FACTORY)] {
        assert_eq!(give(&mut sim, order), refused(RefusedReason::SiteEnded));
    }
}

#[test]
fn leaving_early_loses_the_work() {
    let mut sim = sim_at_sites(rules_with_machines());
    let (_, x, y) = DEPOT;
    give(&mut sim, break_site(1, DEPOT));
    run(&mut sim, 290);
    give(&mut sim, move_crew(1, x, y));
    give(&mut sim, break_site(1, DEPOT));
    run(&mut sim, 299);
    assert_eq!(site(&sim, DEPOT).state, SiteState::Working);
    run(&mut sim, 1);
    assert_eq!(site(&sim, DEPOT).state, SiteState::Broken);
}

#[test]
fn a_second_crew_stops_when_the_site_is_gone() {
    let mut sim = sim_at_sites(rules_with_machines());
    give(&mut sim, break_site(1, DEPOT));
    give(&mut sim, break_site(2, DEPOT));
    let metal = sim.snapshot().metal;
    let events = run(&mut sim, 301);
    let ends = [
        (1, FinishedReason::WorkDone),
        (2, FinishedReason::SiteEnded),
    ];
    assert_eq!(finishes(&events), ends);
    assert_eq!(sim.snapshot().metal, metal + 40);
}

#[test]
fn turning_takes_two_visits_in_different_falls() {
    let mut sim = sim_at_sites(rules_without_harm());
    go_to_warning(&mut sim, 1);
    assert!(site(&sim, DEPOT).can_turn_now);
    give(&mut sim, turn_site(1, DEPOT));
    run(&mut sim, 200);
    let half = site(&sim, DEPOT);
    assert!(half.half_turned && !half.can_turn_now);
    assert_eq!(half.state, SiteState::Working);
    let answer = give(&mut sim, turn_site(1, DEPOT));
    assert_eq!(answer, refused(RefusedReason::TurnedThisFall));

    go_to_warning(&mut sim, 2);
    give(&mut sim, turn_site(1, DEPOT));
    run(&mut sim, 200);
    let turned = site(&sim, DEPOT);
    assert_eq!(turned.state, SiteState::Turned);
    assert!(!turned.half_turned && !turned.can_turn_now);
    let answer = give(&mut sim, break_site(1, DEPOT));
    assert_eq!(answer, refused(RefusedReason::SiteEnded));
}

#[test]
fn machines_on_guard_keep_crews_from_turning_a_site() {
    let mut sim = sim_at_sites(rules_with_machines());
    assert!(!site(&sim, DEPOT).can_turn_now);
    let answer = give(&mut sim, turn_site(1, DEPOT));
    assert_eq!(answer, refused(RefusedReason::SiteGuarded));

    // Without the guard post, nothing comes out.
    give(&mut sim, break_site(2, GUARD_POST));
    run(&mut sim, 300);
    assert!(site(&sim, DEPOT).can_turn_now);
    give(&mut sim, turn_site(1, DEPOT));
    run(&mut sim, 200);
    assert!(site(&sim, DEPOT).half_turned);
}

#[test]
fn machines_coming_out_end_the_work() {
    let mut sim = sim_at_sites(rules_without_harm());
    let steps = CYCLE - 100 - sim.step();
    run(&mut sim, steps);
    give(&mut sim, turn_site(1, DEPOT));
    let events = run(&mut sim, 101);
    assert_eq!(finishes(&events), [(1, FinishedReason::SiteGuarded)]);
    assert!(!site(&sim, DEPOT).half_turned);
}

#[test]
fn slag_hits_a_site_only_if_it_comes_down_near_it() {
    let radius = 6000;
    let (mut hits, mut misses) = (0, 0);
    for seed in 1..=8 {
        let mut rules = rules_with_machines();
        let machines = rules.machines.as_mut().unwrap();
        machines.hit_radius = radius;
        machines.small_site.damage_per_size = 1;
        machines.factory.damage_per_size = 1;
        rules.pad.health = 10_000;
        let mut sim = sim_with(seed, rules);
        let sites = sim.snapshot().sites.unwrap();
        assert_eq!(sites.len(), 4);
        for _ in 0..CYCLE {
            let events = kinds(sim.advance());
            for event in &events {
                let EventKind::SlagLanded { zone, x, y, .. } = *event else {
                    continue;
                };
                for at in &sites {
                    let (dx, dy) = (i64::from(at.x - x), i64::from(at.y - y));
                    let near = dx * dx + dy * dy <= i64::from(radius).pow(2);
                    let hit = events.iter().any(|event| {
                        matches!(event, EventKind::Machines(MachineEvent::SiteDamaged {
                            site, zone: by, ..
                        }) if *site == at.id && *by == zone)
                    });
                    assert_eq!(hit, near, "seed {seed}, zone {zone}, {at:?}");
                    if near { hits += 1 } else { misses += 1 }
                }
            }
        }
    }
    assert!(hits > 20 && misses > 20, "{hits} {misses}");
}

/// Plays the first fall, a single piece of size 1 whose blast reaches everything, with crew 1 in
/// a depot that is half turned and crew 3 in the factory, which is not.
fn fall_on_sites(change: impl Fn(&mut Rules)) -> (Sim, Vec<EventKind>) {
    let mut rules = rules_with_small_slag(1);
    rules.shields.radius = 1;
    rules.machines = Some(machine_rules());
    change(&mut rules);
    let mut sim = sim_at_sites(rules);
    go_to_warning(&mut sim, 1);
    give(&mut sim, turn_site(1, DEPOT));
    let events = kinds(run(&mut sim, SALVAGE_AT - WARNING_AT));
    (sim, events)
}

fn health_of_crews(sim: &Sim) -> Vec<u32> {
    let crews = sim.snapshot().crews;
    crews.iter().map(|crew| crew.health).collect()
}

#[test]
fn a_half_turned_site_shelters_the_crew_inside_from_a_blast() {
    let (sim, _) = fall_on_sites(|_| {});
    assert_eq!(health_of_crews(&sim), [100, 50, 50]);
    assert!(site(&sim, DEPOT).half_turned);
}

#[test]
fn slag_that_hits_a_site_hurts_the_crew_inside() {
    let everywhere = |rules: &mut Rules| {
        rules.machines.as_mut().unwrap().hit_radius = MAP_SIZE * 2;
    };
    let (sim, events) = fall_on_sites(everywhere);
    assert_eq!(health_of_crews(&sim), [50, 50, 50]);
    assert_eq!(site(&sim, DEPOT).state, SiteState::Broken);
    // One piece can hit every site near it, and only the factory stands it.
    assert_eq!(site(&sim, FACTORY).health, 66);
    assert_eq!(site(&sim, FACTORY).state, SiteState::Working);
    let broken = events.iter().filter_map(|event| match event {
        EventKind::Machines(MachineEvent::SiteBroken {
            crew,
            zone,
            metal,
            rare_metal,
            ..
        }) => Some((*crew, *zone, *metal, *rare_metal)),
        _ => None,
    });
    assert_eq!(broken.collect::<Vec<_>>(), [(None, Some(1), 0, 0); 3]);

    // Even a site that stands the hit is no shelter from it.
    let (sim, _) = fall_on_sites(|rules| {
        everywhere(rules);
        rules.machines.as_mut().unwrap().small_site.damage_per_size = 1;
    });
    assert_eq!(health_of_crews(&sim), [50, 50, 50]);
    assert!(site(&sim, DEPOT).half_turned);
}

#[test]
fn slag_that_a_shield_holds_never_hits_a_site() {
    let (sim, events) = fall_on_sites(|rules| {
        rules.shields.radius = MAP_SIZE;
        rules.machines.as_mut().unwrap().hit_radius = MAP_SIZE * 2;
    });
    let held = |event: &EventKind| matches!(event, EventKind::ShieldHeld { .. });
    assert!(events.iter().any(held));
    assert_eq!(site(&sim, DEPOT).health, 100);
}

pub(super) fn short_sight() -> ScoutingRules {
    ScoutingRules {
        pad_sight: 5,
        crew_sight: CrewSight {
            glass_desert: 3,
            slag_sea: 3,
            fungus_forest: 3,
            polar_ice: 3,
            canyon: 3,
            megastructure: 3,
            caves: 3,
        },
        building_sight: 2,
        goal_percent: 60,
    }
}

#[test]
fn a_zone_is_shown_if_it_could_hit_a_site_that_was_found_but_not_another() {
    let mut rules = rules_without_harm();
    rules.falls.near_pad_percent = 0;
    // Every zone could hit every site.
    rules.machines.as_mut().unwrap().hit_radius = MAP_SIZE * 2;
    rules.scouting = Some(short_sight());
    let hidden = |sim: &Sim| sim.snapshot().scouting.unwrap().hidden_zones;

    let mut unaware = sim_with(SEED, rules.clone());
    go_to_warning(&mut unaware, 1);
    assert_eq!(unaware.snapshot().sites, Some(Vec::new()));
    assert!(hidden(&unaware) > 0);

    let mut aware = sim_with(SEED, rules);
    let (id, x, y) = DEPOT;
    give(&mut aware, move_crew(1, x, y));
    go_to_warning(&mut aware, 1);
    assert_eq!(aware.snapshot().sites.unwrap()[0].id, id);
    assert_eq!(hidden(&aware), 0);

    // Finding one in the middle of a warning shows them at once.
    give(&mut unaware, move_crew(1, x, y));
    while unaware.snapshot().sites.unwrap().is_empty() {
        assert!(hidden(&unaware) > 0);
        run(&mut unaware, 1);
    }
    assert_eq!(unaware.snapshot().phase, Phase::Warning);
    assert_eq!(hidden(&unaware), 0);
}

#[test]
fn a_site_nobody_has_found_is_never_mentioned() {
    let mut rules = rules_with_small_slag(1);
    rules.shields.radius = 1;
    rules.machines = Some(machine_rules());
    rules.machines.as_mut().unwrap().hit_radius = MAP_SIZE * 2;
    rules.scouting = Some(short_sight());
    let mut sim = sim_with(SEED, rules);
    assert_eq!(sim.snapshot().sites, Some(Vec::new()));
    let answer = give(&mut sim, break_site(1, DEPOT));
    assert_eq!(answer, refused(RefusedReason::NoSuchSite));

    let events = kinds(run(&mut sim, SALVAGE_AT));
    let told = |event: &EventKind| matches!(event, EventKind::Machines(_));
    assert!(!events.iter().any(told));

    // The slag broke it all the same, as the crew that finds it sees.
    give(&mut sim, Order::TreatCrew { crew: 1 });
    let (id, x, y) = DEPOT;
    give(&mut sim, move_crew(1, x, y));
    let events = kinds(run(&mut sim, 500));
    let found = |event: &EventKind| matches!(event, EventKind::Machines(MachineEvent::SiteFound { site, .. }) if *site == id);
    assert_eq!(events.iter().filter(|event| found(event)).count(), 1);
    assert_eq!(site(&sim, DEPOT).state, SiteState::Broken);
}

/// The start of the fog of fall 2, with crew 1 in a depot that it half turned, crew 2 in the
/// guard post and crew 3 in the factory.
fn sim_in_fog() -> Sim {
    let mut rules = rules_without_harm();
    rules.weather = Some(WeatherRules {
        first_fall: 2,
        falls_between: 1,
        chance_percent: 100,
        acid_fog: FogRules {
            crew_damage_per_second: 3,
            crew_warned_at_seconds: 15,
        },
        ..super::weather::rules_with_fog().weather.unwrap()
    });
    // So that crews stay where the test puts them.
    rules.crews.shelter_after_work = false;
    let mut sim = sim_at_sites(rules);
    go_to_warning(&mut sim, 1);
    give(&mut sim, turn_site(1, DEPOT));
    go_to_warning(&mut sim, 2);
    sim
}

#[test]
fn a_half_turned_site_keeps_out_acid_fog() {
    let mut sim = sim_in_fog();
    run(&mut sim, 100);
    let health = health_of_crews(&sim);
    assert_eq!(health[0], 100);
    assert!(health[1] < 100 && health[2] < 100);
}

#[test]
fn a_site_shelters_only_a_crew_that_stays_in_it() {
    let mut sim = sim_in_fog();
    run(&mut sim, 7);
    // It has left, but is still on the tile of the site when the fog next hurts.
    give(&mut sim, move_crew(1, 8000, 8000));
    run(&mut sim, 3);
    let crew = sim.snapshot().crews.swap_remove(0);
    let tile = |(x, y)| (x / 256, y / 256);
    assert_eq!(tile((crew.x, crew.y)), tile((DEPOT.1, DEPOT.2)));
    assert_eq!(crew.health, 97);
}

#[test]
fn a_broken_site_shelters_nobody() {
    let mut sim = sim_in_fog();
    give(&mut sim, break_site(1, DEPOT));
    run(&mut sim, 300);
    assert_eq!(site(&sim, DEPOT).state, SiteState::Broken);
    assert_eq!(health_of_crews(&sim)[0], 100);
    run(&mut sim, 10);
    assert_eq!(health_of_crews(&sim)[0], 97);
}

#[test]
fn a_crew_done_in_a_site_during_a_warning_leaves_only_if_it_is_no_shelter() {
    let mut sim = sim_at_sites(rules_without_harm());
    go_to_warning(&mut sim, 1);
    give(&mut sim, Order::SetShelterAlone { on: true });
    give(&mut sim, turn_site(1, DEPOT));
    give(&mut sim, break_site(3, FACTORY));
    let events = run(&mut sim, 300);
    let done = [(1, FinishedReason::WorkDone), (3, FinishedReason::WorkDone)];
    assert_eq!(finishes(&events), done);
    let seeks = |event: &Event| match event.kind {
        EventKind::CrewSeeksShelter { crew, .. } => Some(crew),
        _ => None,
    };
    assert_eq!(events.iter().filter_map(seeks).collect::<Vec<_>>(), [3]);
    assert_eq!(sim.snapshot().crews[0].task, TaskKind::Idle);
}

#[test]
fn as_a_warning_begins_a_crew_with_no_work_stays_in_a_site_that_shelters_it() {
    let mut sim = sim_at_sites(rules_without_harm());
    go_to_warning(&mut sim, 1);
    give(&mut sim, turn_site(1, DEPOT));
    let events = run(&mut sim, CYCLE - 1);
    assert_eq!(finishes(&events), [(1, FinishedReason::WorkDone)]);
    give(&mut sim, Order::SetShelterAlone { on: true });
    let events = run(&mut sim, 1);
    let seeks = |event: &Event| match event.kind {
        EventKind::CrewSeeksShelter { crew, .. } => Some(crew),
        _ => None,
    };
    assert_eq!(events.iter().filter_map(seeks).collect::<Vec<_>>(), [2, 3]);
    assert_eq!(sim.snapshot().crews[0].task, TaskKind::Idle);
}

#[test]
fn a_beacon_at_a_site_brings_the_slag_down_on_it() {
    let factory_after_fall = |with_beacon: bool| {
        let mut rules = rules_with_machines();
        rules.pad.health = 10_000;
        rules.beacon = Some(BeaconRules {
            metal_cost: 1,
            reach: MAP_SIZE,
            hold: 5,
        });
        let mut sim = sim_at_sites(rules);
        // For the metal that the beacon costs.
        give(&mut sim, break_site(1, DEPOT));
        go_to_warning(&mut sim, 1);
        if with_beacon {
            let (_, x, y) = FACTORY;
            let answer = give(&mut sim, Order::Beacon(BeaconOrder::PlaceBeacon { x, y }));
            let placed = |event: &EventKind| matches!(event, EventKind::Beacon(_));
            assert!(answer.iter().all(placed), "{answer:?}");
        }
        let events = kinds(run(&mut sim, SALVAGE_AT - WARNING_AT));
        (site(&sim, FACTORY), events)
    };
    let (untouched, _) = factory_after_fall(false);
    assert_eq!(untouched.health, 100);

    let (hit, events) = factory_after_fall(true);
    let called = events.iter().find_map(|event| match event {
        EventKind::Beacon(BeaconEvent::BeaconAnswered { zone, size, .. }) => Some((*zone, *size)),
        _ => None,
    });
    let (called, size) = called.unwrap();
    assert!(size >= 3, "{size}");
    assert_eq!(hit.state, SiteState::Broken);
    let broken = |event: &EventKind| {
        matches!(event, EventKind::Machines(MachineEvent::SiteBroken { site, zone, .. })
            if *site == FACTORY.0 && *zone == Some(called))
    };
    assert!(events.iter().any(broken), "{events:?}");
}
