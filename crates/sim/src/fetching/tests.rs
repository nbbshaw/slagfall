use slagfall_planet::Region;

use super::{Fetching, FetchingOrder, FetchingRules, Home};
use crate::crews::{Crew, Task};
use crate::save::Land;
use crate::{Command, EventKind, Order, Phase, RECORDINGS, Replay, Sim, TaskKind, UpgradeOrder};

const USUAL: u32 = 30;
const CHEAPER: u32 = 20;

fn sim_with(edit: impl FnOnce(&mut crate::Rules)) -> Sim {
    let (_, text) = RECORDINGS[0];
    let mut rules = Replay::from_json(text).unwrap().rules;
    rules.crews.treatment_cost = USUAL;
    rules.fetching = Some(FetchingRules {
        fetched_treatment_cost: CHEAPER,
        carry_speed_percent: 50,
    });
    edit(&mut rules);
    Sim::new(1, rules, Region::flat()).unwrap()
}

/// Crew 1 is down, away from the pad.
fn one_down() -> Sim {
    let mut sim = sim_with(|_| {});
    sim.crews[0].health = 0;
    assert_ne!(sim.crews[0].at, sim.pad.at);
    sim
}

fn home(crew: u32) -> Home {
    Home {
        crew,
        before_calm: false,
    }
}

fn give(sim: &mut Sim, order: Order) {
    let step = sim.step();
    let events = sim.command(&Command { step, order });
    let refused = |kind: &EventKind| matches!(kind, EventKind::OrderRefused { .. });
    assert!(!events.iter().any(|event| refused(&event.kind)));
}

#[test]
fn a_crew_lifted_at_the_pad_can_be_saved_after_any_order() {
    let mut sim = one_down();
    let pad = sim.pad.at;
    for index in [0, 1] {
        let health = sim.crews[index].health;
        sim.crews[index] = Crew::new(index as u32 + 1, pad, health);
        sim.crews[index].stop(0);
    }
    let (crew, other) = (2, 1);
    give(
        &mut sim,
        Order::Fetching(FetchingOrder::FetchCrew { crew, other }),
    );
    sim.advance();
    assert_eq!(sim.snapshot().crews[1].task, TaskKind::Carry);
    give(&mut sim, Order::ShelterCrew { crew: 3 });
    assert!(sim.crews[1].arrived_on_step.is_some());

    let (mut copy, _) = Sim::load(&sim.save("test", Land::Flat)).unwrap();
    assert_eq!(copy, sim);
    assert_eq!(copy.advance(), sim.advance());
    assert_eq!(copy, sim);
    assert!(sim.is_home(1));
}

#[test]
fn a_crew_comes_back_free_only_when_none_can_be_paid_for() {
    // Crew 2 is home, or nobody is.
    for (home_crew, enough) in [(Some(2), CHEAPER), (None, USUAL)] {
        for (rare_metal, back) in [(enough, false), (enough - 1, true)] {
            let mut sim = sim_with(|_| {});
            sim.crews.iter_mut().for_each(|crew| crew.health = 0);
            sim.salvage.rare_metal = rare_metal;
            sim.fetching = Some(Fetching {
                home: home_crew.map(home).into_iter().collect(),
            });
            assert_eq!(sim.clock.phase, Phase::Calm);
            sim.care_for_crews();
            let up = sim.crews.iter().any(|crew| crew.health > 0);
            assert_eq!(up, back, "{rare_metal} rare metal, home: {home_crew:?}");
        }
    }
}

#[test]
fn even_the_slowest_crew_moves_while_it_carries() {
    let sim = sim_with(|rules| rules.crews.speed_per_second = 1);
    assert_eq!(sim.walking_speed(1, Task::Carry { crew: 1 }), 1);
}

#[test]
fn a_suit_changes_how_fast_a_crew_carries() {
    let recorded = |(name, _): &&(&str, &str)| *name == "upgrades.json";
    let (_, text) = RECORDINGS.iter().find(recorded).unwrap();
    let mut upgrades = Replay::from_json(text).unwrap().rules.upgrades;
    for part in &mut upgrades.as_mut().unwrap().parts {
        (part.metal, part.rare_metal) = (0, 0);
    }
    let mut sim = sim_with(|rules| {
        rules.upgrades = upgrades;
        rules.crews.speed_per_second = 400;
    });
    sim.crews[1] = Crew::new(2, sim.pad.at, 100);
    for upgrade in ["padded_suit", "runner_frame"] {
        let upgrade = upgrade.to_owned();
        let fit = UpgradeOrder::FitUpgrade { upgrade, id: 2 };
        give(&mut sim, Order::Upgrades(fit));
    }
    let carry = Task::Carry { crew: 1 };
    assert_eq!(sim.walking_speed(3, carry), 200);
    assert_eq!(sim.walking_speed(2, carry), 300);
    assert_eq!(sim.walking_speed(2, Task::Move), 600);
}

#[test]
fn bad_rules_are_refused() {
    let mut rules = sim_with(|_| {}).rules;
    rules.fetching.as_mut().unwrap().carry_speed_percent = 0;
    let why = Sim::new(1, rules, Region::flat()).unwrap_err();
    assert!(why.to_string().contains("carry_speed_percent"), "{why}");
}

/// Each edit breaks one thing in a state that is fine without it.
#[test]
fn every_part_of_a_saved_fetch_is_checked() {
    let fine = |sim: &Sim, edit: &dyn Fn(&mut Sim)| {
        let mut sim = sim.clone();
        edit(&mut sim);
        sim.check_saved_fetching().is_ok() && sim.check_saved_crews().is_ok()
    };
    let set_off = |sim: &mut Sim, index: usize, task: Task| {
        let target = match task {
            Task::Fetch { .. } => sim.crews[0].at,
            _ => sim.pad.at,
        };
        sim.crews[index].task = task;
        assert!(sim.send_on(index, target));
    };

    let mut fetches = one_down();
    set_off(&mut fetches, 1, Task::Fetch { crew: 1 });
    assert!(fine(&fetches, &|_| {}));
    assert!(!fine(&fetches, &|sim| set_off(
        sim,
        2,
        Task::Fetch { crew: 1 }
    )));
    assert!(!fine(&fetches, &|sim| sim.crews[1].target.x += 1));
    assert!(!fine(&fetches, &|sim| sim.crews[0].health = 1));
    assert!(!fine(&fetches, &|sim| {
        sim.rules.fetching = None;
        sim.fetching = None;
    }));
    assert!(!fine(&fetches, &|sim| sim.fetching = None));

    let mut carries = one_down();
    carries.crews[1].at = carries.crews[0].at;
    set_off(&mut carries, 1, Task::Carry { crew: 1 });
    assert!(fine(&carries, &|_| {}));
    assert!(!fine(&carries, &|sim| sim.crews[1].target.x += 1));
    assert!(!fine(&carries, &|sim| sim.crews[1].at.x += 1));

    let mut at_home = one_down();
    at_home.crews[0].at = at_home.pad.at;
    at_home.crews[0].target = at_home.pad.at;
    at_home.fetching = Some(Fetching {
        home: vec![home(1)],
    });
    assert!(fine(&at_home, &|_| {}));
    let homes = |sim: &mut Sim, crews: &[u32]| {
        sim.fetching = Some(Fetching {
            home: crews.iter().copied().map(home).collect(),
        });
    };
    assert!(!fine(&at_home, &|sim| homes(sim, &[1, 1])));
    assert!(!fine(&at_home, &|sim| homes(sim, &[4])));
    assert!(!fine(&at_home, &|sim| sim.crews[0].health = 1));
    assert!(!fine(&at_home, &|sim| {
        sim.crews[0].at.x += 1;
        sim.crews[0].target.x += 1;
    }));
    assert!(!fine(&at_home, &|sim| set_off(
        sim,
        1,
        Task::Fetch { crew: 1 }
    )));
}
