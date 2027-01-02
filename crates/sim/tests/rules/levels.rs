use slagfall_sim::{
    HiringOrder, HiringRules, Land, LevelEvent, LevelOrder, LevelPrice, LevelRules, Pay,
    Specialist, SpecialistRules,
};

use super::*;

/// Slag that harms nobody but the pad, and crews that gather quickly.
pub(super) fn levels(edit: impl Fn(&mut Rules)) -> Sim {
    let mut rules = rules_with_small_slag(1);
    rules.crews.damage_per_size = 0;
    rules.crews.gather_per_second = 4;
    rules.crews.speed_per_second = 4_000;
    rules.pad.health = 10_000;
    rules.pad.damage_per_size = 100;
    rules.salvage.old_pile_metal = 200;
    rules.shields.start.clear();
    let price = |metal, rare_metal| LevelPrice { metal, rare_metal };
    let percents = |gather_percent, build_percent| SpecialistRules {
        gather_percent,
        build_percent,
    };
    rules.levels = Some(LevelRules {
        goods_discount: None,
        prices: vec![price(10, 0), price(20, 0)],
        gatherer: percents(200, 50),
        builder: percents(50, 200),
        names: vec!["Slate".into(), "Comet".into()],
    });
    edit(&mut rules);
    let mut sim = sim_with(1, rules);
    let pile = sim.snapshot().piles[0].id;
    give(&mut sim, Order::Gather { crew: 1, pile });
    while sim.snapshot().metal < 50 {
        run(&mut sim, 1);
        assert!(sim.step() < WARNING_AT - 300);
    }
    // Back to the pad, where the crews of the levels come.
    give(&mut sim, Order::ShelterCrew { crew: 1 });
    run(&mut sim, 50);
    sim
}

fn buy(sim: &mut Sim, specialist: Specialist) -> Vec<EventKind> {
    give(
        sim,
        Order::Levels(LevelOrder::BuyLevel {
            specialist,
            pay: Pay::Metal,
        }),
    )
}

fn refused(reason: RefusedReason) -> [EventKind; 1] {
    [EventKind::OrderRefused { reason }]
}

fn hiring() -> HiringRules {
    HiringRules {
        metal_cost: 1,
        metal_cost_rise: 1,
        rare_metal_cost: 0,
        rare_metal_cost_rise: 0,
        rare_metal_cost_before_carrying: 0,
        rare_metal_cost_rise_before_carrying: 0,
        rations_at_start: 0,
        rations_each_calm: 0,
        rations_per_crew: 1,
        ration_metal_cost: 1,
        hungry_work_percent: 50,
        hungry_calms: 1,
        names: vec!["Drift".into()],
    }
}

fn seconds_of(events: &[EventKind], crew: u32) -> usize {
    let works = |event: &&EventKind| match event {
        EventKind::PadRepaired { crew: one, .. } => *one == crew,
        _ => false,
    };
    events.iter().filter(works).count()
}

#[test]
fn each_level_brings_the_crew_that_was_picked() {
    let mut sim = levels(|_| {});
    let before = sim.snapshot();
    let view = before.levels.unwrap();
    assert_eq!((view.level, view.top_level), (1, 3));
    assert_eq!(view.next.unwrap().metal_cost, 10);
    assert!(before.crews.iter().all(|crew| crew.specialist.is_none()));
    let events = buy(&mut sim, Specialist::Builder);
    assert_eq!(
        events,
        [EventKind::Levels(LevelEvent::LevelBought {
            level: 2,
            crew: 4,
            name: "Slate".into(),
            specialist: Specialist::Builder,
            x: before.pad.x,
            y: before.pad.y,
            metal: 10,
            rare_metal: 0,
            goods: None,
        })]
    );
    buy(&mut sim, Specialist::Gatherer);
    let now = sim.snapshot();
    assert_eq!(now.metal, before.metal - 30);
    let view = now.levels.unwrap();
    assert_eq!((view.level, view.next), (3, None));
    let crews: Vec<_> = now.crews[3..]
        .iter()
        .map(|crew| (crew.id, &*crew.name, crew.specialist))
        .collect();
    assert_eq!(
        crews,
        [
            (4, "Slate", Some(Specialist::Builder)),
            (5, "Comet", Some(Specialist::Gatherer))
        ]
    );
    assert!(matches!(
        give(&mut sim, move_crew(5, before.pad.x + 1000, before.pad.y))[..],
        [EventKind::CrewOrdered { crew: 5, .. }]
    ));
    assert_eq!(
        buy(&mut sim, Specialist::Gatherer),
        refused(RefusedReason::TopLevel)
    );
}

#[test]
fn a_level_must_be_paid_for_during_calm() {
    let price = |metal, rare_metal| vec![LevelPrice { metal, rare_metal }];
    for (prices, reason) in [
        (price(1_000, 0), RefusedReason::NotEnoughMetal),
        (price(1, 1), RefusedReason::NotEnoughRareMetal),
    ] {
        let mut sim = levels(|rules| rules.levels.as_mut().unwrap().prices = prices.clone());
        let before = sim.snapshot();
        assert_eq!(buy(&mut sim, Specialist::Builder), refused(reason));
        assert_eq!(sim.snapshot(), before);
    }
    let mut sim = levels(|_| {});
    let left = WARNING_AT - sim.step();
    run(&mut sim, left);
    for _ in [WARNING_AT, FALL_AT, SALVAGE_AT] {
        assert_ne!(sim.snapshot().phase, Phase::Calm);
        assert_eq!(
            buy(&mut sim, Specialist::Builder),
            refused(RefusedReason::NotCalm)
        );
        run(&mut sim, 400);
    }
}

#[test]
fn a_gatherer_gathers_twice_as_much_and_a_builder_half() {
    let mut sim = levels(|rules| rules.crews.gather_per_second = 1);
    buy(&mut sim, Specialist::Gatherer);
    buy(&mut sim, Specialist::Builder);
    let pile = sim.snapshot().piles[0].id;
    for crew in [1, 4, 5] {
        give(&mut sim, Order::Gather { crew, pile });
    }
    let mut gathered = [0; 6];
    let mut events = 0;
    let mut arrived = 0;
    for _ in 0..200 {
        if arrived == 3 {
            break;
        }
        for event in kinds(run(&mut sim, 1)) {
            arrived += usize::from(matches!(event, EventKind::CrewArrived { .. }));
        }
    }
    assert_eq!(arrived, 3);
    for event in kinds(run(&mut sim, 80)) {
        if let EventKind::MetalGathered { crew, metal, .. } = event {
            assert!(metal > 0);
            gathered[crew as usize] += metal;
            events += 1;
        }
    }
    assert_eq!([gathered[1], gathered[4], gathered[5]], [8, 16, 4]);
    assert_eq!(events, 8 + 8 + 4);
}

#[test]
fn a_builder_repairs_twice_as_fast_for_the_same_metal() {
    let mut sim = levels(|rules| rules.crews.repair_per_second = 4);
    buy(&mut sim, Specialist::Gatherer);
    buy(&mut sim, Specialist::Builder);
    let left = CYCLE - sim.step();
    run(&mut sim, left);
    assert!(sim.snapshot().pad.health < 9_950);
    let mut spent = Vec::new();
    for (crew, seconds) in [(1, 2), (4, 1), (5, 4)] {
        give(&mut sim, Order::ShelterCrew { crew });
        run(&mut sim, 5);
        let before = sim.snapshot();
        give(&mut sim, Order::RepairPad { crew });
        let events = kinds(run(&mut sim, 20));
        give(&mut sim, Order::ShelterCrew { crew });
        assert_eq!(seconds_of(&events, crew), seconds, "crew {crew}");
        let now = sim.snapshot();
        assert_eq!(now.pad.health - before.pad.health, 4 * seconds as u32);
        spent.push((before.metal - now.metal) / seconds as u32);
    }
    assert!(spent[0] > 0 && spent.iter().all(|&metal| metal == spent[0]));
}

#[test]
fn a_specialist_is_no_faster_at_a_machine_site() {
    let machines = MachineRules {
        break_seconds: 20,
        ..recorded_machines()
    };
    let took = |specialist: Option<Specialist>| {
        let mut sim = levels(|rules| rules.machines = Some(machines.clone()));
        let crew = specialist.map_or(1, |specialist| {
            buy(&mut sim, specialist);
            4
        });
        let site = sim.snapshot().sites.unwrap()[0].id;
        give(
            &mut sim,
            Order::Machines(MachineOrder::BreakSite { crew, site }),
        );
        let events = run(&mut sim, 400);
        let at = |wanted: fn(&EventKind) -> bool| {
            let event = events.iter().find(|event| wanted(&event.kind));
            event.expect("it gets there and is done").step
        };
        at(|kind| matches!(kind, EventKind::Machines(MachineEvent::SiteBroken { .. })))
            - at(|kind| matches!(kind, EventKind::CrewArrived { .. }))
    };
    assert_eq!(took(None), 200);
    assert_eq!(took(Some(Specialist::Builder)), 200);
    assert_eq!(took(Some(Specialist::Gatherer)), 200);
}

fn recorded_machines() -> MachineRules {
    let (_, text) = RECORDINGS
        .iter()
        .find(|(name, _)| *name == "machines.json")
        .unwrap();
    Replay::from_json(text).unwrap().rules.machines.unwrap()
}

/// Crews 4 and 6 are hired, and crews 5 and 7 come with a level.
#[test]
fn only_hired_crews_eat_and_only_they_raise_the_price_of_hiring() {
    let mut sim = levels(|rules| rules.hiring = Some(hiring()));
    let price = |sim: &Sim| sim.snapshot().hiring.unwrap().metal_cost;
    let hire = |sim: &mut Sim| give(sim, Order::Hiring(HiringOrder::HireCrew));
    give(
        &mut sim,
        Order::Hiring(HiringOrder::KeepCrewsFed { on: false }),
    );
    hire(&mut sim);
    assert_eq!(price(&sim), 2);
    buy(&mut sim, Specialist::Builder);
    assert_eq!(price(&sim), 2);
    hire(&mut sim);
    buy(&mut sim, Specialist::Gatherer);
    assert_eq!(sim.snapshot().hiring.unwrap().eaten_each_calm, 2);

    let left = CYCLE - sim.step();
    run(&mut sim, left);
    let save = sim.save("test", Land::Flat);
    let (mut loaded, _) = Sim::load(&save).unwrap();
    for sim in [&mut sim, &mut loaded] {
        let crews = sim.snapshot().crews;
        let hungry: Vec<_> = crews.iter().map(|crew| crew.food.is_some()).collect();
        assert_eq!(hungry, [false, false, false, true, false, true, false]);
        let names: Vec<_> = crews[3..].iter().map(|crew| &*crew.name).collect();
        assert_eq!(names[..3], ["Slate", "Comet", "Drift"]);
        run(sim, 500);
    }
    assert_eq!(loaded.checksum(), sim.checksum());
}

#[test]
fn nothing_shows_while_levels_are_off() {
    let mut sim = sim(1);
    assert_eq!(
        buy(&mut sim, Specialist::Builder),
        refused(RefusedReason::SwitchedOff)
    );
    let snapshot = serde_json::to_string(&sim.snapshot()).unwrap();
    assert!(!snapshot.contains("level") && !snapshot.contains("specialist"));
    assert!(!sim.save("test", Land::Flat).contains("levels"));
}

#[test]
fn impossible_levels_are_refused() {
    let wrong = |change: fn(&mut LevelRules)| {
        let mut rules = rules();
        let content = content("levels").replace("\"on\": false,", "");
        let levels: LevelRules = serde_json::from_str(&content).unwrap();
        rules.levels = Some(LevelRules {
            goods_discount: None,
            ..levels
        });
        assert!(Sim::new(1, rules.clone(), Region::flat()).is_ok());
        change(rules.levels.as_mut().unwrap());
        Sim::new(1, rules, Region::flat()).err().unwrap()
    };
    assert!(wrong(|all| all.prices.clear()).contains("levels.json"));
    assert!(wrong(|all| all.builder.build_percent = 1_001).contains("build_percent"));
    assert!(wrong(|all| all.gatherer.gather_percent = 0).contains("gather_percent"));
}
