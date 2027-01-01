use slagfall_planet::Region;

use super::HiringRules;
use crate::crews::{Crew, Task};
use crate::fetching::FetchingRules;
use crate::machines::{MachineEvent, MachineRules};
use crate::{EventKind, Food, HiringOrder, RECORDINGS, Replay, Sim, TaskKind};

const SITE_SECONDS: u32 = 20;

fn recorded(name: &str) -> crate::Rules {
    let (_, text) = RECORDINGS.iter().find(|(file, _)| *file == name).unwrap();
    Replay::from_json(text).unwrap().rules
}

/// Crew 4 is hired. The first calm is long enough for everything here.
fn hired(machines: Option<MachineRules>) -> Sim {
    let mut rules = recorded("platform_check.json");
    rules.phases.calm_seconds = vec![600];
    rules.machines = machines;
    rules.fetching = Some(FetchingRules {
        fetched_treatment_cost: 1,
        carry_speed_percent: 50,
    });
    rules.hiring = Some(HiringRules {
        rations_at_start: 0,
        rations_each_calm: 0,
        hungry_work_percent: 50,
        hungry_calms: 1,
        rations_per_crew: 1,
        ration_metal_cost: 1,
        ..recorded("hiring.json").hiring.unwrap()
    });
    let mut sim = Sim::new(1, rules, Region::flat()).unwrap();
    (sim.salvage.metal, sim.salvage.rare_metal) = (1_000, 1_000);
    sim.order_hiring(&HiringOrder::HireCrew).unwrap();
    sim.order_hiring(&HiringOrder::KeepCrewsFed { on: false })
        .unwrap();
    (sim.salvage.metal, sim.salvage.rare_metal) = (1, 0);
    sim.events.clear();
    sim
}

/// How many steps a crew needs for a machine site if its food changes after some of them.
fn steps_at_a_site(hungry_first: bool, change_after: Option<u32>) -> u32 {
    let machines = recorded("machines.json").machines.unwrap();
    let mut sim = hired(Some(MachineRules {
        break_seconds: SITE_SECONDS,
        ..machines
    }));
    if hungry_first {
        sim.feed(true);
        assert_eq!(sim.food(4), Food::Hungry);
    }
    let site = &sim.snapshot().sites.unwrap()[0];
    let at = crate::point::Point {
        x: site.x,
        y: site.y,
    };
    let mut crew = Crew::new(4, at, sim.rules.crews.health);
    crew.task = Task::BreakSite { site: site.id };
    crew.arrived_on_step = Some(sim.clock.step);
    sim.crews[3] = crew;
    for step in 0..1_000 {
        if Some(step) == change_after {
            if hungry_first {
                let buy = HiringOrder::BuyRations { amount: 1 };
                sim.order_hiring(&buy).unwrap();
                assert_eq!(sim.food(4), Food::Fed);
            } else {
                sim.feed(true);
                assert_eq!(sim.food(4), Food::Hungry);
            }
        }
        let broken =
            |kind: &EventKind| matches!(kind, EventKind::Machines(MachineEvent::SiteBroken { .. }));
        if sim.advance().iter().any(|event| broken(&event.kind)) {
            return step + 1;
        }
    }
    panic!("it never ends");
}

#[test]
fn what_a_crew_has_done_stays_done_when_its_food_changes() {
    assert_eq!(steps_at_a_site(false, None), 200);
    assert_eq!(steps_at_a_site(true, None), 400);
    // 15 seconds of work, and 5 at half speed.
    assert_eq!(steps_at_a_site(false, Some(150)), 150 + 100);
    // 10 seconds of work, and 10 more.
    assert_eq!(steps_at_a_site(true, Some(200)), 200 + 100);
    // A second that has begun ends as it began.
    assert_eq!(steps_at_a_site(false, Some(151)), 160 + 80);
    assert_eq!(steps_at_a_site(true, Some(201)), 220 + 90);
    // A change before any work was done.
    assert_eq!(steps_at_a_site(true, Some(0)), 200);
    assert_eq!(steps_at_a_site(false, Some(0)), 400);
}

#[test]
fn a_crew_that_has_to_rest_first_brings_home_whom_it_carries() {
    let mut sim = hired(None);
    let far = crate::point::Point {
        x: sim.pad.at.x + 2_000,
        y: sim.pad.at.y,
    };
    sim.crews[0] = Crew::new(1, far, 0);
    sim.crews[3] = Crew::new(4, far, sim.rules.crews.health);
    assert!(sim.send_crew(3, Task::Fetch { crew: 1 }, far));
    while sim.crews[3].task.kind() != TaskKind::Carry {
        sim.advance();
        assert!(sim.step() < 100);
    }
    sim.feed(true);
    sim.feed(true);
    assert_eq!(sim.food(4), Food::Resting);
    sim.advance();
    assert_eq!(sim.crews[3].task.kind(), TaskKind::Carry);
    while !sim.is_home(1) {
        sim.advance();
        assert!(sim.step() < 1_000);
    }
    sim.advance();
    assert_eq!(sim.crews[3].task, Task::Shelter);
}

#[test]
fn a_hungry_crew_heals_as_fast_as_any_other() {
    let healed = |hungry: bool| {
        let mut sim = hired(None);
        let mut crew = Crew::new(4, sim.pad.at, 1);
        crew.task = Task::Shelter;
        crew.arrived_on_step = Some(sim.clock.step);
        sim.crews[3] = crew;
        if hungry {
            sim.feed(true);
            assert_eq!(sim.food(4), Food::Hungry);
        }
        for _ in 0..40 {
            sim.advance();
        }
        sim.crews[3].health
    };
    assert!(healed(false) > 1);
    assert_eq!(healed(true), healed(false));
}

#[test]
fn hunger_is_foretold_only_if_a_calm_follows() {
    // The run may last longer or less long than the falls that have rules of their own.
    for (last_fall, falls) in [(4, 2), (2, 6)] {
        let mut sim = hired(None);
        sim.rules.falls.count = falls;
        sim.rules.stages = recorded("stages.json").stages;
        sim.rules.stages.as_mut().unwrap().last_fall = last_fall;
        for fall in 1..=last_fall {
            sim.clock.fall = fall;
            sim.events.clear();
            sim.warn_of_hunger(4);
            let follows = fall < last_fall;
            assert_eq!(sim.events.len(), usize::from(follows), "fall {fall}");
            assert_eq!(sim.runs_out_for(4), follows, "fall {fall}");
            assert_eq!(sim.snapshot().crews[3].food_runs_out, Some(follows));
        }
    }
}

#[test]
fn the_outpost_buys_as_many_rations_as_it_has_metal_for() {
    let mut sim = hired(None);
    (sim.salvage.metal, sim.salvage.rare_metal) = (1_000, 1_000);
    sim.order_hiring(&HiringOrder::HireCrew).unwrap();
    sim.order_hiring(&HiringOrder::KeepCrewsFed { on: true })
        .unwrap();
    let rules = sim.rules.hiring.as_mut().unwrap();
    (rules.rations_per_crew, rules.ration_metal_cost) = (2, 10);
    // Two crews eat four, and there is metal for three.
    sim.salvage.metal = 35;
    sim.feed_crews();
    assert_eq!(sim.salvage.metal, 5);
    assert_eq!((sim.food(4), sim.food(5)), (Food::Fed, Food::Hungry));
    assert_eq!(sim.hiring_view().unwrap().rations, 1);
}
