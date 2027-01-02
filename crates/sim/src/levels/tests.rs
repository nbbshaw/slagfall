use slagfall_planet::Region;

use super::{LevelOrder, LevelPrice, LevelRules, Specialist, SpecialistRules};
use crate::crews::Task;
use crate::point::Point;
use crate::upgrades::Changes;
use crate::{Phase, RECORDINGS, RefusedReason, Replay, Rules, STEPS_PER_SECOND, Sim, UpgradeOrder};

fn recorded(name: &str) -> Rules {
    let (_, text) = RECORDINGS.iter().find(|(file, _)| *file == name).unwrap();
    Replay::from_json(text).unwrap().rules
}

/// Crew 4 is a gatherer, crew 5 a builder, and there is no level after that.
fn with_both(edit: impl Fn(&mut Rules)) -> Sim {
    let mut rules = recorded("platform_check.json");
    let price = |metal, rare_metal| LevelPrice { metal, rare_metal };
    let specialist = |gather_percent, build_percent| SpecialistRules {
        gather_percent,
        build_percent,
    };
    rules.levels = Some(LevelRules {
        goods_discount: None,
        prices: vec![price(3, 0), price(5, 7)],
        gatherer: specialist(200, 50),
        builder: specialist(50, 200),
        names: Vec::new(),
    });
    edit(&mut rules);
    let mut sim = Sim::new(1, rules, Region::flat()).unwrap();
    (sim.salvage.metal, sim.salvage.rare_metal) = (100, 100);
    for specialist in Specialist::ALL {
        buy(&mut sim, specialist).unwrap();
    }
    sim
}

fn buy(sim: &mut Sim, specialist: Specialist) -> Result<(), RefusedReason> {
    sim.order_level(&LevelOrder::BuyLevel {
        specialist,
        pay: crate::Pay::Metal,
    })
}

#[test]
fn each_task_is_building_or_not() {
    let sim = with_both(|_| {});
    let (usual, fast, slow) = (STEPS_PER_SECOND, STEPS_PER_SECOND / 2, STEPS_PER_SECOND * 2);
    let to = Point { x: 0, y: 0 };
    let building = [
        Task::RepairPad,
        Task::RepairShield { shield: 1 },
        Task::RepairBuilding { building: 1 },
        Task::RepairBelt { belt: 1 },
        Task::RepairRoad { tile: 1 },
        Task::RepairTruck { truck: 1 },
        Task::RepairMender { mender: 1 },
        Task::BuildMemorial { memorial: 1 },
        Task::RaiseWall {
            side: 1,
            may_trap: false,
        },
        Task::SetUpGun { building: 1 },
        Task::PackGun { building: 1, to },
        Task::CarryGun { building: 1 },
    ];
    let other = [
        Task::Idle,
        Task::Move,
        Task::Defend,
        Task::Shelter,
        Task::Gather { pile: 1 },
        Task::Fetch { crew: 1 },
        Task::Carry { crew: 1 },
        Task::BreakSite { site: 1 },
        Task::TurnSite { site: 1 },
        Task::BreakNest { nest: 1 },
        Task::BreakPods,
        Task::TakeTruck {
            truck: 1,
            job: None,
        },
        Task::FetchCharge { building: None },
        Task::Deliver { then: None },
    ];
    let paces = |task: Task| [1, 4, 5].map(|crew| sim.steps_of_work(crew, task));
    for task in building {
        assert_eq!(paces(task), [usual, slow, fast], "{task:?}");
    }
    for task in other {
        assert_eq!(paces(task), [usual; 3], "{task:?}");
    }
}

#[test]
fn both_metals_are_paid_and_the_top_comes_before_the_phase() {
    let mut sim = with_both(|_| {});
    assert_eq!((sim.salvage.metal, sim.salvage.rare_metal), (92, 93));
    sim.clock.phase = Phase::Warning;
    assert_eq!(
        buy(&mut sim, Specialist::Builder),
        Err(RefusedReason::TopLevel)
    );
}

#[test]
fn a_hot_cutter_multiplies_what_a_specialist_gathers() {
    let mut sim = with_both(|rules| {
        let mut upgrades = recorded("upgrades.json").upgrades.unwrap();
        upgrades.parts.truncate(1);
        let part = &mut upgrades.parts[0];
        (part.on, part.needs, part.metal, part.rare_metal) = (true, None, 0, 0);
        part.name = "cutter".into();
        part.changes = Changes::Crew {
            speed_percent: 100,
            damage_percent: 100,
            hot_gather_percent: 150,
        };
        rules.upgrades = Some(upgrades);
        rules.crews.gather_per_second = 1;
    });
    for id in [4, 5] {
        let upgrade = "cutter".into();
        sim.order_upgrade(&UpgradeOrder::FitUpgrade { upgrade, id })
            .unwrap();
    }
    let in_twenty_seconds = |crew: u32, hot: bool| -> u32 {
        (1..=20)
            .map(|second| sim.crew_gathers(crew, hot, second))
            .sum()
    };
    assert_eq!(
        [1, 4, 5].map(|crew| in_twenty_seconds(crew, false)),
        [20, 40, 10]
    );
    assert_eq!(
        [1, 4, 5].map(|crew| in_twenty_seconds(crew, true)),
        [20, 60, 15]
    );
}
