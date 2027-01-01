//! The hive's hold on a region, which is off in the shipped rules.

use slagfall_sim::{
    Answer, AuditRules, BeaconOrder, BeaconRules, CarryEvent, FlightView, Food, HiringOrder,
    HiringRules, HiveEvent, HiveOrder, HiveRules, HiveView, Land, LearningRules, NestRules,
    NestView, Question, QuestionOrder, QuestionRules, Share, Stage, StageRules, Tactic, TacticView,
    WatcherRules, WatcherState,
};

use super::*;

pub(super) type Place = (u32, i32, i32);

/// The nests of flat land with seed 1, and where they stand.
pub(super) const SEED: u64 = 1;
const NORTH: Place = (4, 10_624, 3968);
const MIDDLE: Place = (5, 7552, 3712);
pub(super) const EAST: Place = (6, 13_440, 8576);
pub(super) const FIRST: Place = (7, 2432, 7296);

/// The numbers here are fixed, so that tuning the shipped ones breaks no test.
pub(super) fn hive_rules() -> HiveRules {
    HiveRules {
        small_nest: NestRules {
            health: 300,
            metal: 40,
            rare_metal: 0,
        },
        first_nest: NestRules {
            health: 450,
            metal: 80,
            rare_metal: 10,
        },
        heal_each_calm: 20,
        breaking_per_second: 3,
        gun_percent: 5,
        crew_damage_per_second: 2,
        crew_stops_at: 20,
        pod_health: 45,
        hit_radius: 512,
        slag_damage_per_size: 60,
        beacon_within: 640,
        beacon_reach: 3584,
        eats_after_seconds: 20,
        eats_percent: 25,
        watcher: WatcherRules {
            nearest: 1536,
            furthest: 2560,
            speed_per_second: 256,
            home_before_fall_seconds: 10,
            stopped_within: 256,
        },
        learning: LearningRules {
            old_parts: 3,
            partly_from: 45,
            fully_from: 70,
            partly_until: 30,
            fully_until: 55,
            partly_percent: 67,
            fully_percent: 50,
            hollow_partly_percent: 133,
            hollow_fully_percent: 150,
            brittle_partly_percent: 133,
            brittle_fully_percent: 150,
        },
    }
}

/// Slag hurts nobody and nothing but nests.
fn rules_with_hive() -> Rules {
    let mut rules = rules();
    rules.hive = Some(hive_rules());
    rules.falls.blast_radius_per_size = 0;
    rules.pad.health = 10_000;
    rules
}

/// The hive learns everything from one fall, and working there does no harm.
fn quick_rules() -> Rules {
    let mut rules = rules_with_hive();
    let hive = rules.hive.as_mut().unwrap();
    hive.learning.old_parts = 0;
    hive.crew_damage_per_second = 0;
    hive.small_nest.health = 10_000;
    hive.first_nest.health = 10_000;
    // Slag that comes down there by chance would spoil the sums.
    hive.slag_damage_per_size = 0;
    rules
}

pub(super) fn break_nest(crew: u32, (nest, ..): Place) -> Order {
    Order::Hive(HiveOrder::BreakNest { crew, nest })
}

pub(super) fn go_to(crew: u32, (_, x, y): Place) -> Order {
    move_crew(crew, x, y)
}

pub(super) fn hive(sim: &Sim) -> HiveView {
    sim.snapshot().hive.unwrap()
}

pub(super) fn nest(sim: &Sim, (id, ..): Place) -> NestView {
    let mut nests = hive(sim).nests.into_iter();
    nests.find(|nest| nest.id == id).unwrap()
}

pub(super) fn knows(sim: &Sim, tactic: Tactic) -> Option<TacticView> {
    let mut known = hive(sim).tactics.into_iter();
    known.find(|known| known.tactic == tactic)
}

/// What was said about the hive, apart from what comes every second.
pub(super) fn news(events: Vec<Event>) -> Vec<HiveEvent> {
    let told = |kind| match kind {
        EventKind::Hive(
            HiveEvent::NestWorked { .. }
            | HiveEvent::HivePodsWorked { .. }
            | HiveEvent::HiveHurtCrew { .. },
        ) => None,
        EventKind::Hive(event) => Some(event),
        _ => None,
    };
    kinds(events).into_iter().filter_map(told).collect()
}

/// Up to this step, counted from the start of this fall's calm.
fn go_on(sim: &mut Sim, fall: u32, step: u32) -> Vec<Event> {
    let steps = (fall - 1) * CYCLE + step - sim.step();
    run(sim, steps)
}

fn all_breaking() -> HiveEvent {
    HiveEvent::HiveLearned {
        shares: vec![Share {
            tactic: Tactic::Breaking,
            percent: 100,
        }],
    }
}

#[test]
fn the_shipped_game_has_no_hive() {
    let mut sim = sim(SEED);
    assert_eq!(sim.snapshot().hive, None);
    for order in [
        break_nest(1, FIRST),
        Order::Hive(HiveOrder::BreakPods { crew: 1 }),
    ] {
        let reason = RefusedReason::NoSuchSite;
        assert_eq!(give(&mut sim, order), [EventKind::OrderRefused { reason }]);
    }
}

/// The shipped numbers and pace, with the hive switched on.
fn shipped_with_hive() -> Rules {
    let rules = Rules::from_files(|name| match name {
        "hive" => shipped::shipped_content(name).replace("\"on\": false", "\"on\": true"),
        _ => shipped::shipped_content(name),
    });
    let rules = rules.unwrap();
    assert!(rules.hive.is_some());
    rules
}

#[test]
fn with_the_shipped_numbers_the_watcher_is_home_before_every_fall() {
    for seed in 1..=20 {
        let mut rules = shipped_with_hive();
        rules.pad.health = 10_000;
        let ahead = 10
            * rules
                .hive
                .as_ref()
                .unwrap()
                .watcher
                .home_before_fall_seconds;
        let generated = Region::generate(seed, RegionPos { x: 0, y: 0 });
        for region in [Region::flat(), generated] {
            let mut sim = Sim::new(seed, rules.clone(), region).unwrap();
            for crew in 1..=3 {
                give(&mut sim, Order::ShelterCrew { crew });
            }
            let mut falls = 0;
            while falls < 3 {
                let now = sim.snapshot();
                assert_eq!(now.outcome, None, "seed {seed}");
                if now.phase == Phase::Warning && now.step + ahead == now.phase_ends_at_step {
                    let watcher = now.hive.unwrap().watcher.unwrap();
                    assert_eq!(watcher.state, WatcherState::Home, "seed {seed}");
                    falls += 1;
                }
                sim.advance();
            }
        }
    }
}

#[test]
fn a_region_holds_machines_or_the_hive() {
    let small_site = SiteRules {
        health: 100,
        damage_per_size: 100,
        metal: 40,
        rare_metal: 0,
    };
    let mut rules = rules_with_hive();
    rules.machines = Some(MachineRules {
        break_seconds: 30,
        turn_seconds: 20,
        hit_radius: 512,
        factory: small_site.clone(),
        small_site,
    });
    let error = Sim::new(SEED, rules, Region::flat()).unwrap_err();
    assert!(error.contains("hive.json"), "{error}");
}

#[test]
fn nests_stand_where_machines_would() {
    let nests = hive(&sim_with(SEED, rules_with_hive())).nests;
    let places: Vec<(Place, bool, u32)> = nests
        .iter()
        .map(|nest| ((nest.id, nest.x, nest.y), nest.first, nest.health))
        .collect();
    let small = |place| (place, false, 300);
    let expected = [small(NORTH), small(MIDDLE), small(EAST), (FIRST, true, 450)];
    assert_eq!(places, expected);
}

#[test]
fn work_on_a_nest_adds_up_over_visits() {
    let mut rules = rules_with_hive();
    rules.hive.as_mut().unwrap().small_nest.health = 60;
    let mut sim = sim_with(SEED, rules);
    give(&mut sim, go_to(1, MIDDLE));
    run(&mut sim, 200);
    give(&mut sim, break_nest(1, MIDDLE));
    run(&mut sim, 100);
    assert_eq!(nest(&sim, MIDDLE).health, 30);
    assert_eq!(health_of_crews(&sim)[0], 80);
    give(&mut sim, go_to(1, MIDDLE));
    run(&mut sim, 95);
    assert_eq!(nest(&sim, MIDDLE).health, 30);

    give(&mut sim, break_nest(1, MIDDLE));
    let metal = sim.snapshot().metal;
    let pile = sim.snapshot().piles.last().unwrap().id + 1;
    let (nest_id, x, y) = MIDDLE;
    let broken = HiveEvent::NestBroken {
        nest: nest_id,
        crew: Some(1),
        zone: None,
        building: None,
        x,
        y,
        pile: Some(pile),
        metal: 40,
        rare_metal: 0,
    };
    assert_eq!(news(run(&mut sim, 100)), [broken]);
    // The metal lies there, until somebody gathers it.
    assert_eq!(sim.snapshot().metal, metal);
    let left = sim.snapshot().piles.pop().unwrap();
    assert_eq!((left.id, left.x, left.y), (pile, x, y));
    assert_eq!((left.size, left.metal, left.heat), (0, 40, 0));
    let reason = RefusedReason::SiteEnded;
    let answer = give(&mut sim, break_nest(1, MIDDLE));
    assert_eq!(answer, [EventKind::OrderRefused { reason }]);

    give(&mut sim, Order::Gather { crew: 1, pile });
    run(&mut sim, 400);
    assert_eq!(sim.snapshot().metal, metal + 40);
    assert!(sim.snapshot().piles.iter().all(|left| left.id != pile));
}

#[test]
fn a_weak_crew_stops_and_goes_on_only_if_sent_back() {
    let mut sim = sim_with(SEED, rules_with_hive());
    give(&mut sim, go_to(1, FIRST));
    run(&mut sim, 200);
    give(&mut sim, break_nest(1, FIRST));
    let events = kinds(run(&mut sim, 400));
    let (_, x, y) = FIRST;
    let stopped = EventKind::CrewFinished {
        crew: 1,
        reason: FinishedReason::TooHurt,
        x,
        y,
    };
    assert_eq!(events.last(), Some(&stopped));
    assert_eq!(health_of_crews(&sim)[0], 20);
    assert_eq!(nest(&sim, FIRST).health, 330);

    give(&mut sim, break_nest(1, FIRST));
    run(&mut sim, 99);
    assert_eq!(health_of_crews(&sim)[0], 2);
    run(&mut sim, 1);
    let crew = sim.snapshot().crews.remove(0);
    assert_eq!((crew.health, crew.task), (0, TaskKind::Idle));
}

#[test]
fn only_a_nest_left_alone_heals() {
    let mut sim = sim_with(SEED, quick_rules());
    give(&mut sim, break_nest(1, MIDDLE));
    run(&mut sim, 500);
    give(&mut sim, go_to(1, MIDDLE));
    let hurt = nest(&sim, MIDDLE).health;
    assert!(hurt < 10_000);
    go_on(&mut sim, 2, 0);
    assert_eq!(nest(&sim, MIDDLE).health, hurt);
    go_on(&mut sim, 3, 0);
    assert_eq!(nest(&sim, MIDDLE).health, hurt + 20);
}

#[test]
fn the_hive_answers_what_hurts_it_and_forgets_when_that_stops() {
    let mut rules = quick_rules();
    let hive_rules = rules.hive.as_mut().unwrap();
    hive_rules.slag_damage_per_size = 60;
    hive_rules.beacon_reach = MAP_SIZE;
    rules.beacon = Some(easy_beacon());
    let mut sim = sim_with(SEED, rules);
    give(&mut sim, break_nest(1, MIDDLE));
    let pile = sim.snapshot().piles[0].id;
    give(&mut sim, Order::Gather { crew: 3, pile });
    assert_eq!(news(go_on(&mut sim, 1, FALL_AT)), [all_breaking()]);
    let known = knows(&sim, Tactic::Breaking).unwrap();
    assert_eq!((known.memory, known.answer), (100, Answer::None));

    let events = news(go_on(&mut sim, 2, 0));
    let growing = HiveEvent::HiveGrowing {
        tactic: Tactic::Breaking,
        answer: Answer::Fully,
        hatches_after_fall: 2,
    };
    assert_eq!(events.last(), Some(&growing));
    assert!(hive(&sim).pods.is_some());

    // Until the pods hatch, breaking works as before.
    let breaking = knows(&sim, Tactic::Breaking).unwrap();
    assert_eq!(breaking.harm_percent, 100);
    assert_eq!(breaking.percent_once_hatched, Some(50));
    let before = nest(&sim, MIDDLE).health;
    run(&mut sim, 100);
    assert_eq!(nest(&sim, MIDDLE).health, before - 30);
    let events = news(go_on(&mut sim, 2, SALVAGE_AT));
    let hatched = HiveEvent::HiveHatched {
        tactic: Tactic::Breaking,
        answer: Answer::Fully,
    };
    assert_eq!(events.last(), Some(&hatched));
    assert_eq!(hive(&sim).pods, None);
    assert_eq!(knows(&sim, Tactic::Breaking).unwrap().harm_percent, 50);
    let before = nest(&sim, MIDDLE).health;
    run(&mut sim, 100);
    assert_eq!(nest(&sim, MIDDLE).health, before - 15);

    // Another tactic takes its place, and lures are never answered.
    give(&mut sim, go_to(1, MIDDLE));
    go_on(&mut sim, 3, FALL_AT);
    go_on(&mut sim, 4, WARNING_AT + 10);
    set_beacon(&mut sim, MIDDLE);
    go_on(&mut sim, 5, WARNING_AT);
    let events = news(go_on(&mut sim, 5, FALL_AT));
    let lures = Share {
        tactic: Tactic::Lures,
        percent: 100,
    };
    let forgot = HiveEvent::HiveForgot {
        tactic: Tactic::Breaking,
        answer: Answer::None,
    };
    let learned = HiveEvent::HiveLearned {
        shares: vec![lures],
    };
    assert_eq!(events, [learned, forgot]);
    go_on(&mut sim, 6, 0);
    assert_eq!(hive(&sim).pods, None);
    assert_eq!(knows(&sim, Tactic::Lures).unwrap().harm_percent, 100);
}

#[test]
fn an_answer_weakens_work_by_exactly_its_percentage() {
    let mut rules = quick_rules();
    rules.hive.as_mut().unwrap().learning.fully_percent = 67;
    let mut sim = sim_with(SEED, rules);
    give(&mut sim, break_nest(1, MIDDLE));
    go_on(&mut sim, 2, SALVAGE_AT);
    let before = nest(&sim, MIDDLE).health;
    // 100 seconds at 3 a second. In whole points, it would be 200.
    run(&mut sim, 1000);
    assert_eq!(nest(&sim, MIDDLE).health, before - 201);
}

#[test]
fn broken_pods_hatch_nothing_but_come_back() {
    let mut sim = sim_with(SEED, quick_rules());
    give(&mut sim, break_nest(1, MIDDLE));
    let break_pods = Order::Hive(HiveOrder::BreakPods { crew: 1 });
    let reason = RefusedReason::NoSuchSite;
    let answer = give(&mut sim, break_pods.clone());
    assert_eq!(answer, [EventKind::OrderRefused { reason }]);
    go_on(&mut sim, 2, 0);
    let pods = hive(&sim).pods.unwrap();
    let (_, x, y) = FIRST;
    assert_eq!((pods.x - x).abs() + (pods.y - y).abs(), 768);
    assert_eq!(pods.health, 45);

    give(&mut sim, break_pods);
    let events = news(run(&mut sim, 400));
    let broken = HiveEvent::HivePodsBroken {
        crew: 1,
        x: pods.x,
        y: pods.y,
    };
    assert_eq!(events, [broken]);
    assert_eq!(hive(&sim).pods, None);
    // Out of the way of the watcher.
    give(&mut sim, go_to(1, MIDDLE));
    let events = news(go_on(&mut sim, 3, 0));
    let hatched = |event: &HiveEvent| matches!(event, HiveEvent::HiveHatched { .. });
    assert!(!events.iter().any(hatched));
    // Breaking them was breaking too, so the hive has not forgotten.
    assert!(events.contains(&all_breaking()));
    assert!(hive(&sim).pods.is_some());
}

#[test]
fn a_crew_that_catches_the_watcher_keeps_the_hive_from_learning() {
    let mut sim = sim_with(SEED, quick_rules());
    give(&mut sim, break_nest(1, FIRST));
    go_on(&mut sim, 1, WARNING_AT - 200);
    let watcher = hive(&sim).watcher.unwrap();
    assert_eq!(watcher.state, WatcherState::Watching);
    give(&mut sim, move_crew(2, watcher.x, watcher.y));
    let events = news(go_on(&mut sim, 1, FALL_AT));
    let [HiveEvent::HiveWatcherStopped { crew: 2, x, y }] = events[..] else {
        panic!("{events:?}");
    };
    // It was caught as it took off.
    assert!((x - watcher.x).abs() + (y - watcher.y).abs() < 256);
    assert_eq!(hive(&sim).watcher, None);
    assert_eq!(knows(&sim, Tactic::Breaking), None);
    let events = news(go_on(&mut sim, 2, 0));
    assert_eq!(events, []);
    assert!(hive(&sim).watcher.is_some());
}

#[test]
fn nobody_can_stop_the_watcher_if_no_distance_is_near_enough() {
    let unstoppable = || {
        let mut sim = sheltering(|rules| rules.hive.as_mut().unwrap().watcher.stopped_within = 0);
        give(&mut sim, break_nest(1, FIRST));
        sim
    };
    // A first run shows a place that the watcher flies over, and there the crew stands in the
    // second one. Where it takes off nobody can stop it anyway.
    let mut sim = unstoppable();
    while hive(&sim).watcher.unwrap().state != WatcherState::FlyingHome {
        run(&mut sim, 1);
    }
    run(&mut sim, 20);
    let watcher = hive(&sim).watcher.unwrap();
    assert_eq!(watcher.state, WatcherState::FlyingHome);

    let mut sim = unstoppable();
    assert_eq!(hive(&sim).watcher.unwrap().stopped_within, 0);
    give(&mut sim, move_crew(2, watcher.x, watcher.y));
    let events = news(go_on(&mut sim, 1, WARNING_AT + 1));
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, HiveEvent::HiveCrewWaits { .. })),
        "{events:?}"
    );
    assert_eq!(task_of(&sim, 2), TaskKind::Shelter);
    // Sent out again, it still only watches.
    give(&mut sim, move_crew(2, watcher.x, watcher.y));
    let events = news(go_on(&mut sim, 2, 0));
    assert!(events.contains(&all_breaking()), "{events:?}");
}

#[test]
fn the_watcher_is_home_just_before_the_fall() {
    for seed in 1..=20 {
        let mut sim = sim_with(seed, rules_with_hive());
        let watcher = hive(&sim).watcher.unwrap();
        let pad = sim.snapshot().pad;
        let far = i64::from(watcher.x - pad.x).pow(2) + i64::from(watcher.y - pad.y).pow(2);
        assert!((1536 * 1536..=2560 * 2560).contains(&far), "seed {seed}");
        // Nobody is in its way, not even where it flies over the pad.
        for crew in 1..=3 {
            give(&mut sim, Order::ShelterCrew { crew });
        }
        run(&mut sim, FALL_AT - 101);
        assert_eq!(hive(&sim).watcher.unwrap().state, WatcherState::FlyingHome);
        run(&mut sim, 1);
        let home = hive(&sim).watcher.unwrap();
        assert_eq!(home.state, WatcherState::Home);
        let nests = hive(&sim).nests;
        let first = nests.iter().find(|nest| nest.first).unwrap();
        assert_eq!((home.x, home.y), (first.x, first.y));
        assert_eq!(
            news(run(&mut sim, 100)),
            [HiveEvent::HiveSawNothing],
            "seed {seed}"
        );
    }
}

/// Calls everything, for little.
fn easy_beacon() -> BeaconRules {
    BeaconRules {
        metal_cost: 1,
        reach: 1500,
        hold: 20,
    }
}

fn set_beacon(sim: &mut Sim, (_, x, y): Place) {
    let events = give(sim, Order::Beacon(BeaconOrder::PlaceBeacon { x, y }));
    assert!(matches!(events[0], EventKind::Beacon(_)), "{events:?}");
}

/// In the warning of the first fall, with metal for a beacon.
fn warned(mut rules: Rules) -> Sim {
    rules.beacon = Some(easy_beacon());
    rules.salvage.old_piles = 100;
    let mut sim = sim_with(SEED, rules);
    let pile = sim.snapshot().piles[0].id;
    give(&mut sim, Order::Gather { crew: 3, pile });
    run(&mut sim, WARNING_AT);
    assert!(sim.snapshot().metal > 0);
    sim
}

#[test]
fn a_nest_eats_the_slag_that_hits_it_and_the_hive_learns_who_called_it() {
    let mut rules = rules_with_hive();
    let hive_rules = rules.hive.as_mut().unwrap();
    hive_rules.beacon_reach = MAP_SIZE;
    hive_rules.small_nest.health = 10_000;
    let mut sim = warned(rules);
    let (id, x, y) = MIDDLE;
    let spot = sim.beacon_spot(x + 640, y).unwrap();
    assert_eq!(spot.reach, MAP_SIZE);
    assert_eq!(sim.beacon_spot(x + 641, y).unwrap().reach, 1500);
    // Further away than slag that comes down by itself could be to hit it.
    assert!(hive(&sim).hit_radius < 640);
    set_beacon(&mut sim, (id, x + 640, y));
    let events = news(go_on(&mut sim, 1, SALVAGE_AT));
    let hits: Vec<(u32, u32, bool, u32)> = events
        .iter()
        .filter_map(|event| match *event {
            HiveEvent::NestHitBySlag {
                nest,
                size,
                called,
                health,
                ..
            } => Some((nest, size, called, health)),
            _ => None,
        })
        .collect();
    let [(nest_id, size, true, health)] = hits[..] else {
        panic!("{hits:?}");
    };
    assert_eq!((nest_id, health), (id, 10_000 - 60 * size));
    assert!(events.contains(&HiveEvent::NestAte {
        nest: Some(id),
        pile: 101,
        x: x + 640,
        y,
        size
    }));
    assert!(sim.snapshot().piles.iter().all(|pile| pile.size == 0));

    go_on(&mut sim, 2, FALL_AT);
    assert_eq!(knows(&sim, Tactic::Lures).unwrap().last_share, 100);
}

#[test]
fn only_a_standing_nest_that_was_found_helps_a_beacon() {
    let mut rules = quick_rules();
    rules.beacon = Some(easy_beacon());
    rules.scouting = Some(short_sight());
    rules.hive.as_mut().unwrap().first_nest.health = 3;
    let mut sim = sim_with(SEED, rules);
    let (_, x, y) = FIRST;
    let reach = |sim: &Sim| sim.beacon_spot(x, y).unwrap().reach;
    // A longer reach would give its place away.
    assert_eq!(reach(&sim), 1500);
    give(&mut sim, go_to(1, FIRST));
    run(&mut sim, 200);
    assert_eq!(reach(&sim), 3584);
    give(&mut sim, break_nest(1, FIRST));
    run(&mut sim, 20);
    assert_eq!(nest(&sim, FIRST).health, 0);
    assert_eq!(reach(&sim), 1500);
}

#[test]
fn a_beacon_outside_the_map_is_refused_near_the_hive_too() {
    let mut rules = rules_with_hive();
    rules.beacon = Some(easy_beacon());
    let sim = sim_with(SEED, rules);
    for (x, y) in [(i32::MIN, 0), (0, i32::MAX), (-1, 0)] {
        let spot = sim.beacon_spot(x, y).unwrap();
        assert_eq!(spot.refused, Some(RefusedReason::OutsideMap));
        assert_eq!(spot.reach, 1500);
    }
}

#[test]
fn the_watcher_shows_where_it_will_fly_but_not_where_a_hidden_nest_is() {
    let (id, x, y) = FIRST;
    let flight = |sim: &Sim| hive(sim).watcher.unwrap().flight;
    let to_first = Some(FlightView {
        nest: Some(id),
        x,
        y,
    });
    let mut sim = sim_with(SEED, rules_with_hive());
    assert_eq!(flight(&sim), to_first);
    for crew in 1..=3 {
        give(&mut sim, Order::ShelterCrew { crew });
    }
    run(&mut sim, FALL_AT - 101);
    assert_eq!(flight(&sim), to_first);
    run(&mut sim, 1);
    assert_eq!(flight(&sim), None);

    let mut rules = rules_with_hive();
    rules.scouting = Some(short_sight());
    let mut sim = sim_with(SEED, rules);
    let watcher = hive(&sim).watcher.unwrap();
    let hint = watcher.flight.unwrap();
    assert_eq!(hint.nest, None);
    let (dx, dy) = (hint.x - watcher.x, hint.y - watcher.y);
    let long = dx * dx + dy * dy;
    assert!((250 * 250..=256 * 256).contains(&long), "{hint:?}");
    // It points at the nest: the two directions agree.
    let (nest_x, nest_y) = (x - watcher.x, y - watcher.y);
    let across = i64::from(dx) * i64::from(nest_y) - i64::from(dy) * i64::from(nest_x);
    let along = i64::from(dx) * i64::from(nest_x) + i64::from(dy) * i64::from(nest_y);
    assert!(across.abs() * 50 < along, "{hint:?}");
    give(&mut sim, go_to(1, FIRST));
    run(&mut sim, 200);
    assert_eq!(flight(&sim), to_first);
}

#[test]
fn an_edited_save_with_an_impossible_hive_does_not_open() {
    let mut sim = sim_with(SEED, quick_rules());
    give(&mut sim, break_nest(1, MIDDLE));
    // Pods grow in the second calm, and the watcher flies in the warning after it.
    for (step, edits) in [
        (
            CYCLE + 100,
            &[
                ("\"pods\":{\"at\"", "\"pods\":null,\"was\":{\"at\""),
                ("\"health\":45}", "\"health\":46}"),
                ("\"health\":45}", "\"health\":0}"),
                ("\"last_shares\":[100,", "\"last_shares\":[99,"),
                ("\"watcher\":{\"Watching\"", "\"watcher\":{\"Stopped\""),
            ][..],
        ),
        (
            CYCLE + WARNING_AT + 10,
            &[
                ("\"until\":4700", "\"until\":4801"),
                ("\"until\":4700", "\"until\":0"),
            ][..],
        ),
    ] {
        let steps = step - sim.step();
        run(&mut sim, steps);
        let saved = sim.save("test", Land::Flat);
        assert_eq!(Sim::load(&saved).unwrap().0, sim);
        for (old, new) in edits {
            assert_eq!(saved.matches(old).count(), 1, "{old} in {saved}");
            let edited = saved.replace(old, new);
            assert!(Sim::load(&edited).is_err(), "{new}");
        }
    }
}

#[test]
fn a_run_can_be_saved_after_a_nest_ate_slag_that_the_weather_changed() {
    for mut rules in [weather::rules_with_cold(), weather::rules_with_dust()] {
        let mut hive_rules = hive_rules();
        hive_rules.hit_radius = 2 * MAP_SIZE;
        hive_rules.slag_damage_per_size = 0;
        rules.hive = Some(hive_rules);
        let mut sim = sim_with(SEED, rules);
        // The weather comes in fall 3.
        let events = news(go_on(&mut sim, 3, SALVAGE_AT));
        let ate = |event: &HiveEvent| matches!(event, HiveEvent::NestAte { .. });
        assert!(events.iter().any(ate));
        let saved = sim.save("test", Land::Flat);
        assert_eq!(Sim::load(&saved).unwrap().0, sim);
    }
}

#[test]
fn slag_that_nobody_called_teaches_nothing() {
    let mut rules = rules_with_hive();
    let hive_rules = rules.hive.as_mut().unwrap();
    hive_rules.hit_radius = 2 * MAP_SIZE;
    hive_rules.small_nest.health = 10_000;
    hive_rules.first_nest.health = 10_000;
    let mut sim = sim_with(SEED, rules);
    let events = news(go_on(&mut sim, 2, FALL_AT));
    let lost = 10_000 - nest(&sim, FIRST).health;
    assert!(lost > 0 && lost.is_multiple_of(60));
    let nothing = |event: &&HiveEvent| **event == HiveEvent::HiveSawNothing;
    assert_eq!(events.iter().filter(nothing).count(), 2);
    assert_eq!(hive(&sim).tactics, []);
}

#[test]
fn nests_eat_a_part_of_the_fall_unless_a_crew_is_there_first() {
    let (mut eaten, mut saved) = (0, 0);
    for seed in 1..=20 {
        let mut sim = sim_with(seed, rules_with_hive());
        go_on(&mut sim, 1, SALVAGE_AT + 1);
        let wanted: Vec<u32> = hive(&sim)
            .nests
            .iter()
            .filter_map(|nest| nest.eats_pile)
            .collect();
        let now = sim.snapshot();
        let mut again = sim.clone();
        let meal = |events: Vec<Event>| -> Vec<(u32, u32)> {
            let meal = |event| match event {
                HiveEvent::NestAte { pile, size, .. } => Some((pile, size)),
                _ => None,
            };
            news(events).into_iter().filter_map(meal).collect()
        };
        assert_eq!(meal(run(&mut sim, 198)), []);
        let meals = meal(run(&mut sim, 1));
        let piles: Vec<u32> = meals.iter().map(|&(pile, _)| pile).collect();
        assert_eq!(piles, wanted, "seed {seed}");
        // A quarter of the 8 slag that fell.
        let size: u32 = meals.iter().map(|&(_, size)| size).sum();
        assert!(size <= 2, "seed {seed}");
        eaten += size;
        assert_eq!(meal(run(&mut sim, 400)), []);

        // The same salvage, with a crew that hurries there.
        let Some(&pile) = wanted.first() else {
            continue;
        };
        let at = now.piles.iter().find(|other| other.id == pile).unwrap();
        let near = now.crews.iter().find(|crew| {
            let (x, y) = (i64::from(at.x - crew.x), i64::from(at.y - crew.y));
            (x * x + y * y).isqrt() < 19 * 384
        });
        if let Some(crew) = near {
            let crew = crew.id;
            give(&mut again, Order::Gather { crew, pile });
            let meals = meal(run(&mut again, 199));
            assert!(meals.iter().all(|&(other, _)| other != pile));
            saved += 1;
        }
    }
    assert!(eaten > 20 && saved > 5, "{eaten} {saved}");
}

#[test]
fn another_nest_takes_the_place_of_the_first_and_without_nests_the_hive_is_gone() {
    let mut rules = quick_rules();
    let hive_rules = rules.hive.as_mut().unwrap();
    hive_rules.first_nest.health = 3;
    hive_rules.small_nest.health = 300;
    let mut sim = sim_with(SEED, rules);
    give(&mut sim, break_nest(1, FIRST));
    run(&mut sim, 200);
    give(&mut sim, go_to(1, MIDDLE));
    // Out of the way of the watcher.
    for crew in 2..=3 {
        give(&mut sim, Order::ShelterCrew { crew });
    }
    go_on(&mut sim, 1, FALL_AT - 50);
    let watcher = hive(&sim).watcher.unwrap();
    // The one with the lowest number.
    assert_eq!((watcher.x, watcher.y), (NORTH.1, NORTH.2));
    go_on(&mut sim, 2, 0);
    assert!(hive(&sim).pods.is_some_and(|pods| pods.y > NORTH.2));

    for (crew, place) in [(1, NORTH), (2, MIDDLE), (3, EAST)] {
        give(&mut sim, break_nest(crew, place));
    }
    run(&mut sim, 1400);
    let gone = hive(&sim);
    assert!(gone.nests.iter().all(|nest| nest.health == 0));
    assert_eq!((gone.watcher, gone.pods), (None, None));
    assert_eq!(news(go_on(&mut sim, 4, 0)), []);
}

#[test]
fn the_hive_changes_no_forecast() {
    let forecasts = |rules| {
        let events = run(&mut sim_with(SEED, rules), 2 * CYCLE);
        let zones = |event: &EventKind| matches!(event, EventKind::ZoneForecast { .. });
        let zones: Vec<EventKind> = kinds(events).into_iter().filter(zones).collect();
        assert!(zones.len() > 8);
        zones
    };
    let mut without = rules_with_hive();
    without.hive = None;
    assert_eq!(forecasts(rules_with_hive()), forecasts(without));
}

pub(super) fn short_sight() -> ScoutingRules {
    let sight = 3;
    ScoutingRules {
        pad_sight: 11,
        crew_sight: CrewSight {
            glass_desert: sight,
            slag_sea: sight,
            fungus_forest: sight,
            polar_ice: sight,
            canyon: sight,
            megastructure: sight,
            caves: sight,
        },
        building_sight: 2,
        goal_percent: 60,
        stops_for_slag: true,
    }
}

#[test]
fn a_region_is_scouted_with_the_first_nest_and_clear_without_nests() {
    let mut rules = quick_rules();
    let hive_rules = rules.hive.as_mut().unwrap();
    hive_rules.first_nest.health = 3;
    hive_rules.small_nest.health = 3;
    rules.scouting = Some(short_sight());
    rules.stages = Some(StageRules {
        falls_to_call: 3,
        last_fall: 12,
        waves_to_call: 2,
        player_calls: true,
    });
    rules.waves = super::waves::rules_with_waves().waves;
    rules.phases.calm_seconds = vec![1000];
    let mut sim = sim_with(SEED, rules);
    let stage = |sim: &Sim| sim.snapshot().stages.unwrap().stage;
    // Any other nest, or half the map, is not enough.
    for (place, after) in [
        (MIDDLE, Stage::Scout),
        (FIRST, Stage::Clear),
        (NORTH, Stage::Clear),
        (EAST, Stage::Secure),
    ] {
        give(&mut sim, go_to(1, place));
        run(&mut sim, 600);
        give(&mut sim, break_nest(1, place));
        run(&mut sim, 20);
        assert_eq!(nest(&sim, place).health, 0);
        assert_eq!(stage(&sim), after, "{place:?}");
    }
    // No wave is over yet, but the nests were enough of a fight.
    let stages = sim.snapshot().stages.unwrap();
    assert_eq!(stages.waves_before_call, 0);
}

#[test]
fn nobody_hears_of_a_nest_out_of_sight() {
    let mut rules = rules_with_hive();
    rules.scouting = Some(short_sight());
    rules.hive.as_mut().unwrap().hit_radius = 2 * MAP_SIZE;
    let mut sim = sim_with(SEED, rules);
    assert_eq!(hive(&sim).nests, []);
    let reason = RefusedReason::NoSuchSite;
    let answer = give(&mut sim, break_nest(1, FIRST));
    assert_eq!(answer, [EventKind::OrderRefused { reason }]);
    for event in news(run(&mut sim, SALVAGE_AT + 250)) {
        let kept = matches!(
            event,
            HiveEvent::HiveSawNothing | HiveEvent::NestAte { nest: None, .. }
        );
        assert!(kept, "{event:?}");
    }

    give(&mut sim, go_to(1, FIRST));
    let (id, x, y) = FIRST;
    let found = HiveEvent::NestFound {
        nest: id,
        first: true,
        x,
        y,
    };
    assert!(news(run(&mut sim, 200)).contains(&found));
    assert!(nest(&sim, FIRST).health < 450);
}

#[test]
fn nests_eat_once_when_a_wave_holds_up_the_end_of_the_run() {
    let mut rules = quick_rules();
    rules.falls.count = 2;
    let hive_rules = rules.hive.as_mut().unwrap();
    hive_rules.eats_after_seconds = rules.phases.salvage_seconds;
    // Slag stays hot, so that there is always more to eat.
    rules.salvage.cooling_step_seconds = 3600;
    rules.waves = waves::rules_with_waves().waves;
    let mut sim = sim_with(SEED, rules);
    let mut meals = Vec::new();
    while sim.outcome().is_none() {
        for event in sim.advance() {
            if matches!(event.kind, EventKind::Hive(HiveEvent::NestAte { .. })) {
                meals.push(event.step);
            }
        }
    }
    meals.dedup();
    assert!(sim.step() > 2 * CYCLE, "no wave held up the end");
    assert_eq!(meals, [sim.step()]);
}

#[test]
fn a_crew_that_the_hive_puts_down_is_no_longer_in_its_truck() {
    let mut rules = rules_with_hive();
    rules.hive.as_mut().unwrap().crew_damage_per_second = 100;
    let mut sim = roads::rich(trucks::with_trucks(rules));
    give(&mut sim, trucks::build());
    give(&mut sim, Order::ShelterCrew { crew: 1 });
    run(&mut sim, 100);
    give(&mut sim, trucks::take(1, 1));
    let nest = hive(&sim).nests.swap_remove(0);
    give(&mut sim, break_nest(1, (nest.id, nest.x, nest.y)));
    let driver = |sim: &Sim| sim.snapshot().trucks.unwrap().placed[0].driver;
    assert_eq!(driver(&sim), Some(1));
    while health_of_crews(&sim)[0] > 0 {
        sim.advance();
    }
    assert_eq!(driver(&sim), None);
    assert!(Sim::load(&sim.save("test", Land::Flat)).is_ok());
}

#[test]
fn a_crew_that_the_hive_puts_down_drops_its_load_beside_the_nest() {
    let mut rules = carry::with_carrying(rules_with_hive());
    rules.hive.as_mut().unwrap().crew_damage_per_second = 100;
    let mut sim = sim_with(SEED, rules);
    let pile = sim.snapshot().piles[0].id;
    give(&mut sim, Order::Gather { crew: 1, pile });
    let load = |sim: &Sim| sim.snapshot().crews[0].load.as_ref().unwrap().metal;
    while load(&sim) == 0 {
        sim.advance();
    }
    let nest = hive(&sim).nests.swap_remove(0);
    give(&mut sim, break_nest(1, (nest.id, nest.x, nest.y)));
    let had = load(&sim);
    let mut events = Vec::new();
    while health_of_crews(&sim)[0] > 0 {
        events = sim.advance();
    }
    assert_eq!(load(&sim), 0);
    let dropped = carry::carried(&events);
    assert!(
        matches!(dropped[..], [(_, &CarryEvent::LoadDropped { crew: 1, metal, .. })] if metal == had)
    );
    assert!(Sim::load(&sim.save("test", Land::Flat)).is_ok());
}

/// A run in which crews go to the shelter by themselves, as in the shipped game.
fn sheltering(rules: impl FnOnce(&mut Rules)) -> Sim {
    let mut all = quick_rules();
    all.crews.shelter_after_work = true;
    rules(&mut all);
    sim_with(SEED, all)
}

fn waits(sim: &Sim, crew: u32, back_in_time: bool) -> HiveEvent {
    let crew = sim.snapshot().crews.swap_remove(crew as usize - 1);
    HiveEvent::HiveCrewWaits {
        crew: crew.id,
        x: crew.x,
        y: crew.y,
        back_in_time,
    }
}

fn task_of(sim: &Sim, crew: u32) -> TaskKind {
    sim.snapshot().crews[crew as usize - 1].task
}

/// Halfway between where the watcher sits and where it will fly.
fn halfway(sim: &Sim) -> (i32, i32) {
    let watcher = hive(sim).watcher.unwrap();
    let flight = watcher.flight.unwrap();
    ((watcher.x + flight.x) / 2, (watcher.y + flight.y) / 2)
}

#[test]
fn a_crew_sent_to_wait_for_the_watcher_stays_until_it_is_stopped() {
    let mut sim = sheltering(|_| {});
    let (x, y) = halfway(&sim);
    give(&mut sim, move_crew(1, x, y));
    // Far from the way of the watcher.
    let pad = sim.snapshot().pad;
    give(&mut sim, move_crew(2, 2 * pad.x - x, 2 * pad.y - y));
    let events = run(&mut sim, WARNING_AT);
    let said = |events: &[Event], crew| {
        events.iter().any(
            |event| matches!(event.kind, EventKind::CrewSeeksShelter { crew: id, .. } if id == crew),
        )
    };
    assert!(said(&events, 2) && !said(&events, 1));
    assert_eq!(news(events), [waits(&sim, 1, true)]);

    // A save made meanwhile goes on the same.
    let mut twin = Sim::load(&sim.save("test", Land::Flat)).unwrap().0;
    let events = run(&mut sim, FALL_AT - WARNING_AT);
    assert_eq!(events, run(&mut twin, FALL_AT - WARNING_AT));
    let step = |wanted: fn(&EventKind) -> bool| {
        let mut events = events.iter();
        events.find(|event| wanted(&event.kind)).unwrap().step
    };
    let stopped = step(|kind| {
        matches!(
            kind,
            EventKind::Hive(HiveEvent::HiveWatcherStopped { crew: 1, .. })
        )
    });
    let left = step(|kind| matches!(kind, EventKind::CrewSeeksShelter { crew: 1, .. }));
    assert_eq!(stopped, left);
    // It said that it would be back in time, and is.
    let crew = sim.snapshot().crews.swap_remove(0);
    assert_eq!(
        (crew.task, crew.x, crew.y),
        (TaskKind::Shelter, pad.x, pad.y)
    );
}

#[test]
fn a_crew_that_finished_work_where_the_watcher_flies_does_not_wait() {
    // On the first landing place of old metal, wherever the watcher flies.
    let mut sim = sheltering(|rules| {
        rules.hive.as_mut().unwrap().watcher.stopped_within = MAP_SIZE;
        rules.salvage.old_pile_metal = 1;
    });
    let pile = sim.snapshot().piles[0].clone();
    give(
        &mut sim,
        Order::Gather {
            crew: 1,
            pile: pile.id,
        },
    );
    // The same place, but only sent there.
    give(&mut sim, move_crew(2, pile.x, pile.y));
    let events = run(&mut sim, WARNING_AT);
    assert_eq!(task_of(&sim, 1), TaskKind::Shelter);
    assert_eq!(task_of(&sim, 2), TaskKind::Idle);
    let events = news(events);
    let [HiveEvent::HiveCrewWaits { crew: 2, .. }] = events[..] else {
        panic!("{events:?}");
    };
}

#[test]
fn a_crew_at_the_first_nest_waits_and_says_if_it_will_be_late() {
    let mut sim = sheltering(|_| {});
    give(&mut sim, go_to(1, FIRST));
    // The watcher comes 10 s before the fall, and the pad is further than that.
    let events = news(run(&mut sim, WARNING_AT));
    assert_eq!(events, [waits(&sim, 1, false)]);
    let events = news(run(&mut sim, FALL_AT - WARNING_AT));
    assert!(matches!(
        events[..],
        [HiveEvent::HiveWatcherStopped { crew: 1, .. }]
    ));
    let pad = sim.snapshot().pad;
    let crew = sim.snapshot().crews.swap_remove(0);
    assert_eq!(crew.task, TaskKind::Shelter);
    assert_ne!((crew.x, crew.y), (pad.x, pad.y));
}

#[test]
fn a_waiting_crew_takes_orders_and_one_sent_in_the_warning_waits_too() {
    let mut sim = sheltering(|_| {});
    let (x, y) = halfway(&sim);
    give(&mut sim, move_crew(1, x, y));
    run(&mut sim, WARNING_AT);
    give(&mut sim, Order::ShelterCrew { crew: 1 });
    assert_eq!(news(run(&mut sim, 10)), []);
    assert_eq!(task_of(&sim, 1), TaskKind::Shelter);
    give(&mut sim, move_crew(1, x, y));
    let events = news(run(&mut sim, 100));
    assert!(
        matches!(events[0], HiveEvent::HiveCrewWaits { crew: 1, .. }),
        "{events:?}"
    );

    // One that the player told to stay out anyway has nothing to say.
    let mut sim = sheltering(|rules| rules.crews.shelter_after_work = false);
    give(&mut sim, move_crew(1, x, y));
    assert_eq!(news(run(&mut sim, WARNING_AT)), []);
}

/// A crew gets to its post in one step, and only there sees the slag that will come down on it.
#[test]
fn a_crew_that_slag_stops_just_before_its_post_does_not_wait_there() {
    for stops in [true, false] {
        let hiding = |seed, hidden: bool| {
            let mut rules = rules_with_hive();
            rules.hive.as_mut().unwrap().watcher.stopped_within = MAP_SIZE;
            rules.crews.shelter_after_work = true;
            rules.crews.speed_per_second = MAP_SIZE;
            rules.falls.blast_radius_per_size = 100;
            (rules.falls.first_zones, rules.falls.first_slag) = (1, 2);
            rules.falls.near_pad_percent = 0;
            rules.scouting = hidden.then(|| ScoutingRules {
                stops_for_slag: stops,
                ..short_sight()
            });
            sim_with(seed, rules)
        };
        let found = (0..).find_map(|seed| {
            let (mut sim, mut open) = (hiding(seed, true), hiding(seed, false));
            run(&mut open, WARNING_AT);
            let zone = open.snapshot().zones.swap_remove(0);
            // Less than a step away, and too far to see it.
            let x = zone.x + if zone.x < MAP_SIZE / 2 { 1600 } else { -1600 };
            give(&mut sim, move_crew(1, x, zone.y));
            run(&mut sim, WARNING_AT);
            sim.snapshot().zones.is_empty().then_some((sim, zone))
        });
        let (mut sim, zone) = found.unwrap();
        give(&mut sim, move_crew(1, zone.x, zone.y));
        let events = sim.advance();
        let stopped = events.iter().any(|event| {
            let reason = FinishedReason::SlagAhead;
            matches!(event.kind, EventKind::CrewFinished { reason: why, .. } if why == reason)
        });
        assert_eq!(stopped, stops);
        let waits = |event: &HiveEvent| matches!(event, HiveEvent::HiveCrewWaits { .. });
        assert_eq!(news(events).iter().any(waits), !stops);
        // It stays at the edge, or at its post.
        let crew = sim.snapshot().crews.swap_remove(0);
        assert_eq!((crew.x, crew.y) == (zone.x, zone.y), !stops);
    }
}

#[test]
fn a_crew_that_the_hive_puts_down_in_calm_can_be_treated_at_once() {
    let mut rules = rules_with_hive();
    rules.hive.as_mut().unwrap().crew_damage_per_second = 100;
    let mut sim = sim_with(SEED, rules);
    give(&mut sim, break_nest(1, FIRST));
    let events = kinds(run(&mut sim, 400));
    let asks = |event: &EventKind| matches!(event, EventKind::CrewAwaitsTreatment { crew: 1, .. });
    assert_eq!(events.iter().filter(|event| asks(event)).count(), 1);
}

#[test]
fn a_watcher_with_no_time_to_fly_is_refused() {
    let mut rules = rules_with_hive();
    rules.phases.warning_seconds = 10;
    assert!(Sim::new(SEED, rules.clone(), Region::flat()).is_err());
    rules.phases.warning_seconds = 11;
    assert!(Sim::new(SEED, rules, Region::flat()).is_ok());
}

/// The same run with and without the hive, so that any other zone on show is there for a nest.
#[test]
fn a_zone_shows_if_the_gale_could_carry_its_slag_onto_a_nest_that_is_known() {
    let (mut shown, mut only_by_wind) = (0, 0);
    for seed in 1..=40 {
        let mut rules = quick_rules();
        rules.weather = weather::rules_with_gale().weather;
        let all = hive(&sim_with(seed, rules.clone())).nests;
        let first = all.iter().find(|nest| nest.first).unwrap();
        let first = (first.id, first.x, first.y);
        rules.scouting = Some(short_sight());
        let mut without = rules.clone();
        without.hive = None;
        let to_hit = rules.falls.zone_radius + rules.hive.as_ref().unwrap().hit_radius;

        for finds_it in [false, true] {
            let mut sims = [&rules, &without].map(|rules| sim_with(seed, rules.clone()));
            let [with, without] = sims.each_mut().map(|sim| {
                if finds_it {
                    give(sim, go_to(1, first));
                    run(sim, 900);
                    give(sim, Order::ShelterCrew { crew: 1 });
                }
                // The warning of fall 3, which has the gale.
                run(sim, 2 * CYCLE + WARNING_AT - sim.step());
                sim.snapshot().zones
            });
            let found = hive(&sims[0]).nests;
            if !finds_it {
                // One near enough to be seen from the pad would prove nothing.
                let known: Vec<u32> = found.iter().map(|nest| nest.id).collect();
                if known.is_empty() {
                    assert_eq!(with, without, "seed {seed}");
                }
                continue;
            }
            assert!(found.iter().any(|nest| nest.id == first.0), "seed {seed}");
            assert!(without.iter().all(|zone| with.contains(zone)));
            for zone in with.iter().filter(|zone| !without.contains(zone)) {
                shown += 1;
                let far = |nest: &NestView| {
                    let (x, y) = (i64::from(nest.x - zone.x), i64::from(nest.y - zone.y));
                    x * x + y * y > i64::from(to_hit).pow(2)
                };
                only_by_wind += u32::from(found.iter().all(far));
            }
        }
    }
    assert!(
        only_by_wind > 0,
        "{shown} zones, and the wind was needed for none"
    );
}

/// What a hired crew does at a nest in its second calm: the steps it takes, and what it tells.
fn work_of_a_hired_crew(rations: u32) -> (u32, Vec<HiveEvent>) {
    let mut rules = quick_rules();
    let hive_rules = rules.hive.as_mut().unwrap();
    hive_rules.first_nest.health = 60;
    hive_rules.crew_damage_per_second = 2;
    rules.falls.count = 6;
    rules.hiring = Some(HiringRules {
        metal_cost: 1,
        metal_cost_rise: 0,
        rare_metal_cost: 0,
        rare_metal_cost_rise: 0,
        rare_metal_cost_before_carrying: 0,
        rare_metal_cost_rise_before_carrying: 0,
        rations_at_start: rations,
        rations_each_calm: 0,
        rations_per_crew: 1,
        ration_metal_cost: 1,
        hungry_work_percent: 50,
        hungry_calms: 5,
        names: Vec::new(),
    });
    let mut sim = sim_with(SEED, rules);
    give(
        &mut sim,
        Order::Hiring(HiringOrder::KeepCrewsFed { on: false }),
    );
    let pile = sim.snapshot().piles[0].id;
    give(&mut sim, Order::Gather { crew: 1, pile });
    while sim.snapshot().metal == 0 {
        sim.advance();
    }
    give(&mut sim, Order::Hiring(HiringOrder::HireCrew));
    let left = CYCLE - sim.step();
    run(&mut sim, left);
    let hired = sim.snapshot().crews.pop().unwrap();
    let food = if rations > 0 { Food::Fed } else { Food::Hungry };
    assert_eq!((hired.id, hired.food), (4, Some(food)));
    give(&mut sim, break_nest(4, FIRST));
    let mut told = Vec::new();
    while nest(&sim, FIRST).health > 0 {
        assert!(sim.step() < CYCLE + WARNING_AT, "it takes too long");
        for event in sim.advance() {
            if let EventKind::Hive(said) = event.kind {
                told.push((event.step, said));
            }
        }
    }
    let steps = told.last().unwrap().0 - told[0].0;
    (steps, told.into_iter().map(|(_, said)| said).collect())
}

#[test]
fn a_hungry_crew_does_the_same_work_for_the_same_harm_but_more_slowly() {
    let (fed_steps, fed) = work_of_a_hired_crew(10);
    let (hungry_steps, hungry) = work_of_a_hired_crew(0);
    assert!(
        fed.iter()
            .any(|said| matches!(said, HiveEvent::HiveHurtCrew { .. }))
    );
    assert_eq!(fed, hungry);
    assert_eq!(hungry_steps, 2 * fed_steps);
}

#[test]
fn a_crew_that_waits_for_the_watcher_is_not_the_one_the_audit_keeps_outside() {
    for waiter in [1, 3] {
        for alone in [false, true] {
            let mut sim = sheltering(|rules| {
                rules.falls.count = 6;
                rules.questions = Some(QuestionRules {
                    audit: AuditRules {
                        fall: 2,
                        falls: 1,
                        stake_metal: 1,
                    },
                });
            });
            let pile = sim.snapshot().piles[0].id;
            give(&mut sim, Order::Gather { crew: 1, pile });
            let left = CYCLE - sim.step();
            run(&mut sim, left);
            let stake = QuestionOrder::AnswerQuestion {
                question: Question::Audit,
                answer: "stake".into(),
            };
            let events = give(&mut sim, Order::Questions(stake));
            assert!(
                matches!(events[..], [EventKind::Questions(_)]),
                "{events:?}"
            );

            let (x, y) = halfway(&sim);
            let pad = sim.snapshot().pad;
            for crew in 1..=3 {
                if crew == waiter {
                    give(&mut sim, move_crew(crew, x, y));
                } else if alone {
                    give(&mut sim, Order::ShelterCrew { crew });
                } else {
                    give(&mut sim, move_crew(crew, pad.x + 300, pad.y));
                }
            }
            let left = CYCLE + WARNING_AT - sim.step();
            let told = news(run(&mut sim, left));
            // Alone it has to stay out for the audit, so it must not say that it will be back.
            let tells = told.contains(&waits(&sim, waiter, true));
            assert_eq!(tells, !alone, "{told:?}");

            let events = run(&mut sim, FALL_AT - WARNING_AT);
            let stopped = |event: &HiveEvent| matches!(event, HiveEvent::HiveWatcherStopped { crew, .. } if *crew == waiter);
            assert!(news(events).iter().any(stopped));
            let outside: Vec<u32> = (1..=3)
                .filter(|&crew| task_of(&sim, crew) != TaskKind::Shelter)
                .collect();
            let stays = match (alone, waiter) {
                (true, _) => waiter,
                (false, 1) => 3,
                (false, _) => 2,
            };
            assert_eq!(outside, [stays]);
        }
    }
}
