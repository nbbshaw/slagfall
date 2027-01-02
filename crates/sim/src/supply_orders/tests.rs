//! In here, because these tests put goods, harm and places where they need them.

use serde_json::{Value, json};
use slagfall_planet::Region;

use super::{ReliefStage, ShieldOrderView, SupplyCommand, SupplyEvent, SupplyReward};
use crate::carry::CarryEvent;
use crate::crews::Task;
use crate::fetching::FetchingOrder;
use crate::hiring::{HiringEvent, HiringOrder};
use crate::lasting::Blow;
use crate::levels::{GoodsDiscount, LevelOrder, Specialist};
use crate::point::Point;
use crate::salvage::Pile;
use crate::waves::WaveEvent;
use crate::{
    ChargeOrder, Command, EventKind, FinishedReason, Food, Land, Order, Pay, Phase, RefusedReason,
    Rules, STEPS_PER_SECOND, Sim, TaskKind, Training, TrainingOrder, TruckOrder, UpgradeOrder,
};

const CALM: u32 = 60 * STEPS_PER_SECOND;
/// From one calm to the next.
const CYCLE: u32 = 120 * STEPS_PER_SECOND;

/// The shipped numbers with only these features on besides the orders, and slag that harms nobody.
fn rules(on: &[&str]) -> Rules {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../game/data");
    let rules = Rules::from_files(|name| {
        let text = std::fs::read_to_string(format!("{folder}/{name}.json")).unwrap();
        let mut file: Value = serde_json::from_str(&text).unwrap();
        if let Some(switch) = file.get_mut("on") {
            let always = ["buildings", "chains", "supply_orders"];
            *switch = (always.contains(&name) || on.contains(&name)).into();
        }
        if name == "crews" {
            file["walk_around"] = on.contains(&"roads").into();
        }
        file.to_string()
    });
    let mut rules = rules.unwrap();
    rules.salvage.old_piles = 0;
    rules.salvage.uncovered = None;
    rules.falls.rough = None;
    rules.phases.calm_seconds = vec![60];
    rules.phases.calm_percent.flat = 100;
    rules.phases.shortest_calm_seconds = 1;
    rules.phases.hard_fall_seconds = 7;
    rules.phases.warning_seconds = 20;
    rules.phases.fall_seconds = 20;
    rules.phases.salvage_seconds = 20;
    rules.crews.damage_per_size = 0;
    rules.crews.shelter_after_work = false;
    rules.pad.damage_per_size = 0;
    rules.shields.start.clear();
    rules.falls.count = 5;
    rules
}

/// The calm before the second fall has just begun, and the outpost is rich.
fn second_calm(rules: Rules) -> Sim {
    let mut sim = Sim::new(1, rules, Region::flat()).unwrap();
    run(&mut sim, CYCLE);
    assert_eq!((sim.clock.phase, sim.clock.fall), (Phase::Calm, 2));
    sim.bring_goods("powder", 20);
    (sim.salvage.metal, sim.salvage.rare_metal) = (500, 500);
    // So much that a save never holds more than was gathered.
    sim.salvage.rare_metal_gathered = 1_000;
    sim
}

fn give(sim: &mut Sim, order: Order) -> Vec<EventKind> {
    let step = sim.step();
    let events = sim.command(&Command { step, order });
    events.into_iter().map(|event| event.kind).collect()
}

fn run(sim: &mut Sim, steps: u32) -> Vec<EventKind> {
    let events = (0..steps).flat_map(|_| sim.advance());
    events.map(|event| event.kind).collect()
}

fn fill(sim: &mut Sim, reward: SupplyReward) -> Vec<EventKind> {
    give(
        sim,
        Order::Supplies(SupplyCommand::FillSupplyOrder { reward }),
    )
}

/// Crew 4 is a relief crew.
fn with_relief(rules: Rules) -> Sim {
    let mut sim = second_calm(rules);
    let events = fill(&mut sim, SupplyReward::ReliefCrew);
    assert!(matches!(
        events[1],
        EventKind::Supplies(SupplyEvent::ReliefArrived { crew: 4, .. })
    ));
    sim
}

/// To the last step before the calm in which a relief crew leaves.
fn to_the_end_of_salvage(sim: &mut Sim) -> Vec<EventKind> {
    let mut events = Vec::new();
    while sim.clock.phase != Phase::Salvage || sim.clock.step + 1 < sim.clock.phase_ends {
        events.extend(run(sim, 1));
    }
    events
}

fn supplies(events: &[EventKind]) -> Vec<SupplyEvent> {
    let only = |event: &EventKind| match event {
        EventKind::Supplies(event) => Some(event.clone()),
        _ => None,
    };
    events.iter().filter_map(only).collect()
}

fn ids(sim: &Sim) -> Vec<u32> {
    sim.snapshot().crews.iter().map(|crew| crew.id).collect()
}

fn refused(reason: RefusedReason) -> [EventKind; 1] {
    [EventKind::OrderRefused { reason }]
}

/// Puts a crew somewhere with nothing to do.
fn stand(sim: &mut Sim, id: u32, tiles_east: i32) {
    let at = Point {
        x: sim.pad.at.x + tiles_east * 256,
        y: sim.pad.at.y,
    };
    let step = sim.clock.step;
    let crew = sim.crews.iter_mut().find(|crew| crew.id == id).unwrap();
    crew.at = at;
    crew.stop(step);
}

fn knock_down(sim: &mut Sim, id: u32) {
    let step = sim.clock.step;
    let crew = sim.crews.iter_mut().find(|crew| crew.id == id).unwrap();
    crew.health = 0;
    crew.stop(step);
}

/// The run goes on from a save exactly as without one.
fn saves_well(sim: &Sim) {
    let (copy, _) = Sim::load(&sim.save("test", Land::Flat)).unwrap();
    assert_eq!(copy, *sim);
}

#[test]
fn an_order_brings_metal_at_once_and_only_one_a_fall() {
    let mut sim = Sim::new(1, rules(&[]), Region::flat()).unwrap();
    sim.bring_goods("powder", 20);
    let metal = SupplyReward::Metal;
    assert_eq!(fill(&mut sim, metal), refused(RefusedReason::TooEarly));

    let mut sim = second_calm(rules(&[]));
    assert_eq!(sim.supply_orders_view().unwrap().refused, None);
    let Point { x, y } = sim.pad.at;
    let filled = SupplyEvent::SupplyOrderFilled {
        reward: metal,
        x,
        y,
        goods: "powder".into(),
        count: 15,
        metal: 60,
    };
    assert_eq!(fill(&mut sim, metal), [EventKind::Supplies(filled)]);
    assert_eq!((sim.goods_at_pad("powder"), sim.salvage.metal), (5, 560));
    assert_eq!(ids(&sim), [1, 2, 3]);

    sim.bring_goods("powder", 15);
    for reward in [metal, SupplyReward::ReliefCrew] {
        assert_eq!(
            fill(&mut sim, reward),
            refused(RefusedReason::OneOrderAFall)
        );
    }
    run(&mut sim, CALM);
    assert_eq!(fill(&mut sim, metal), refused(RefusedReason::NotCalm));
    run(&mut sim, CYCLE - CALM);
    assert_eq!(sim.supply_orders_view().unwrap().refused, None);
    fill(&mut sim, metal);
    assert_eq!((sim.goods_at_pad("powder"), sim.salvage.metal), (5, 620));
}

#[test]
fn too_little_powder_is_refused_and_none_of_it_is_taken() {
    let mut sim = second_calm(rules(&[]));
    sim.take_goods(None, "powder", 6);
    let why = RefusedReason::NotEnoughGoods;
    assert_eq!(sim.supply_orders_view().unwrap().refused, Some(why));
    for reward in [SupplyReward::Metal, SupplyReward::ReliefCrew] {
        assert_eq!(fill(&mut sim, reward), refused(why));
    }
    assert_eq!((sim.goods_at_pad("powder"), sim.salvage.metal), (14, 500));
    assert_eq!(ids(&sim), [1, 2, 3]);
}

#[test]
fn nothing_shows_while_orders_are_off() {
    let mut rules = rules(&[]);
    rules.supply_orders = None;
    let mut sim = second_calm(rules);
    let (state, snapshot) = (
        serde_json::to_string(&sim).unwrap(),
        serde_json::to_string(&sim.snapshot()).unwrap(),
    );
    for text in [state, snapshot, sim.save("test", Land::Flat)] {
        assert!(!text.contains("supply") && !text.contains("relief"));
    }
    assert_eq!(
        fill(&mut sim, SupplyReward::Metal),
        refused(RefusedReason::SwitchedOff)
    );
}

#[test]
fn a_relief_crew_works_through_one_fall_and_says_when_it_leaves() {
    let mut sim = with_relief(rules(&[]));
    let crew = &sim.snapshot().crews[3];
    assert_eq!((crew.id, &*crew.name), (4, "Lantern"));
    assert_eq!(crew.relief, Some(ReliefStage::Here));
    let pad = sim.pad.at;
    assert_eq!((crew.x, crew.y), (pad.x, pad.y));
    assert_eq!(
        sim.crew_gathers(4, false, 1),
        sim.crew_gathers(1, false, 1),
        "ordinary speed"
    );
    saves_well(&sim);

    let mut events = Vec::new();
    while supplies(&events).is_empty() {
        events = run(&mut sim, 1);
    }
    let leaves_at_step = sim.clock.phase_ends;
    assert_eq!(leaves_at_step - sim.step(), 10 * STEPS_PER_SECOND);
    let (x, y) = (pad.x, pad.y);
    let soon = SupplyEvent::ReliefLeavesSoon {
        crew: 4,
        x,
        y,
        leaves_at_step,
    };
    assert_eq!(supplies(&events), [soon]);
    assert_eq!(
        sim.snapshot().crews[3].relief,
        Some(ReliefStage::LeavesSoon)
    );
    saves_well(&sim);
    assert_eq!(supplies(&to_the_end_of_salvage(&mut sim)), [], "once");
    assert_eq!(ids(&sim), [1, 2, 3, 4]);

    let left = SupplyEvent::ReliefLeft {
        crew: 4,
        name: "Lantern".into(),
        x,
        y,
        down: false,
    };
    assert_eq!(supplies(&run(&mut sim, 1)), [left]);
    assert_eq!(ids(&sim), [1, 2, 3]);
    saves_well(&sim);
    assert_eq!(
        give(&mut sim, Order::ShelterCrew { crew: 4 }),
        refused(RefusedReason::NoSuchCrew)
    );
}

#[test]
fn no_later_crew_gets_the_number_or_the_name_of_one_that_left() {
    let mut sim = with_relief(rules(&["hiring", "levels", "people", "carry"]));
    let level = |specialist| {
        Order::Levels(LevelOrder::BuyLevel {
            specialist,
            pay: Pay::Metal,
        })
    };
    let hire = Order::Hiring(HiringOrder::HireCrew);
    give(&mut sim, level(Specialist::Builder));
    give(&mut sim, hire.clone());
    let named = |sim: &Sim| -> Vec<(u32, String)> {
        let crews = sim.snapshot().crews.into_iter();
        crews.skip(3).map(|crew| (crew.id, crew.name)).collect()
    };
    let name = |id, name: &str| (id, name.to_owned());
    // Without the relief crew they would have had the same names.
    assert_eq!(
        named(&sim),
        [name(4, "Lantern"), name(5, "Slate"), name(6, "Comet")]
    );
    let people = sim.snapshot().people.unwrap();
    assert!(people.iter().all(|person| person.crew != 4));
    saves_well(&sim);

    to_the_end_of_salvage(&mut sim);
    run(&mut sim, 1);
    assert_eq!(named(&sim), [name(5, "Slate"), name(6, "Comet")]);
    assert_eq!(sim.specialist(5), Some(Specialist::Builder));
    saves_well(&sim);
    (sim.salvage.metal, sim.salvage.rare_metal) = (500, 500);
    sim.bring_goods("powder", 20);
    fill(&mut sim, SupplyReward::ReliefCrew);
    give(&mut sim, level(Specialist::Gatherer));
    assert_eq!(
        named(&sim),
        [
            name(5, "Slate"),
            name(6, "Comet"),
            name(7, "Willow"),
            name(8, "Drift")
        ]
    );
    assert_eq!(sim.specialist(8), Some(Specialist::Gatherer));
    saves_well(&sim);
    for _ in 0..8 {
        run(&mut sim, CYCLE / 4);
        saves_well(&sim);
    }
}

#[test]
fn a_hired_crew_still_eats_and_rests_once_a_relief_crew_has_left() {
    let mut sim = with_relief(rules(&["hiring"]));
    give(&mut sim, Order::Hiring(HiringOrder::HireCrew));
    give(
        &mut sim,
        Order::Hiring(HiringOrder::KeepCrewsFed { on: false }),
    );
    assert_eq!(sim.food(4), Food::Fed, "a relief crew eats nothing");
    let rations = sim.snapshot().hiring.unwrap();
    assert_eq!(rations.eaten_each_calm, 1);
    stand(&mut sim, 5, 8);
    sim.hiring = serde_json::from_value({
        let mut hiring = serde_json::to_value(&sim.hiring).unwrap();
        hiring["rations"] = 0.into();
        hiring
    })
    .unwrap();
    to_the_end_of_salvage(&mut sim);
    let events = run(&mut sim, 1);
    assert_eq!(ids(&sim), [1, 2, 3, 5]);
    let hungry = |event: &EventKind| {
        matches!(
            event,
            EventKind::Hiring(HiringEvent::CrewFoodChanged {
                crew: 5,
                food: Food::Hungry,
                ..
            })
        )
    };
    assert!(events.iter().any(hungry), "{events:?}");
    to_the_end_of_salvage(&mut sim);
    run(&mut sim, 1);
    assert_eq!(sim.food(5), Food::Resting);
    assert_eq!(sim.snapshot().crews[3].task, TaskKind::Shelter);
    saves_well(&sim);
}

#[test]
fn one_that_is_down_is_gone_and_costs_nothing() {
    let mut sim = with_relief(rules(&["fetching", "people", "loss"]));
    to_the_end_of_salvage(&mut sim);
    stand(&mut sim, 4, 12);
    knock_down(&mut sim, 4);
    stand(&mut sim, 1, 12);
    let fetch = Order::Fetching(FetchingOrder::FetchCrew { crew: 1, other: 4 });
    give(&mut sim, fetch);
    saves_well(&sim);
    let people = sim.snapshot().people;
    let events = run(&mut sim, 1);
    let at = sim.pad.at;
    assert_eq!(
        supplies(&events),
        [SupplyEvent::ReliefLeft {
            crew: 4,
            name: "Lantern".into(),
            x: at.x + 12 * 256,
            y: at.y,
            down: true,
        }]
    );
    let waits = |event: &EventKind| matches!(event, EventKind::CrewAwaitsTreatment { .. });
    assert!(!events.iter().any(waits));
    let stopped = |event: &EventKind| {
        let reason = FinishedReason::NobodyToFetch;
        matches!(event, EventKind::CrewFinished { crew: 1, reason: why, .. } if *why == reason)
    };
    assert!(events.iter().any(stopped), "{events:?}");
    assert_eq!(sim.snapshot().people, people);
    assert_eq!(sim.salvage.rare_metal, 500);
    saves_well(&sim);
}

/// With the first aid course, and a relief crew that is crew 4.
fn with_first_aid() -> Sim {
    let mut rules = rules(&["trainings"]);
    rules.falls.blast_radius_per_size = crate::MAP_SIZE;
    let trainings = rules.trainings.as_mut().unwrap();
    (trainings.rally, trainings.evacuation_drill) = (None, None);
    trainings.foreman_school = false;
    let mut sim = with_relief(rules);
    let learn = TrainingOrder::Train {
        training: Training::FirstAidCourse,
        pay: Pay::Metal,
    };
    give(&mut sim, Order::Trainings(learn));
    sim
}

/// Whether first aid is used up, and who gets it.
fn aid(sim: &Sim) -> (bool, Option<u32>) {
    let aid = sim.snapshot().trainings.unwrap().first_aid_course.unwrap();
    (aid.used, aid.gets_up)
}

fn enemy_downs(sim: &mut Sim, id: u32) {
    knock_down(sim, id);
    let at = sim.crews.iter().find(|crew| crew.id == id).unwrap().at;
    sim.say(EventKind::Waves(WaveEvent::EnemyHitCrew {
        enemy: 1,
        crew: id,
        x: at.x,
        y: at.y,
        damage: 100,
        health: 0,
    }));
}

#[test]
fn one_that_slag_puts_down_leaves_first_aid_to_the_others() {
    let mut sim = with_first_aid();
    // Only now, so that nobody is down from the first fall.
    sim.rules.crews.damage_per_size = 100;
    for crew in 1..=3 {
        give(&mut sim, Order::ShelterCrew { crew });
    }
    to_the_end_of_salvage(&mut sim);
    let down = sim.crews.iter().filter(|crew| crew.health == 0);
    assert_eq!(down.map(|crew| crew.id).collect::<Vec<_>>(), [4]);
    assert_eq!(aid(&sim), (false, None));
    saves_well(&sim);
    run(&mut sim, 1);
    assert_eq!(ids(&sim), [1, 2, 3]);
    saves_well(&sim);
}

#[test]
fn one_put_down_on_its_way_home_leaves_first_aid_to_the_next() {
    let mut sim = with_first_aid();
    to_the_end_of_salvage(&mut sim);
    stand(&mut sim, 4, 20);
    while sim.relief_stage(4) != Some(ReliefStage::GoesHome) {
        sim.advance();
    }
    enemy_downs(&mut sim, 4);
    sim.advance();
    assert_eq!(ids(&sim), [1, 2, 3]);
    assert_eq!(aid(&sim), (false, None));
    saves_well(&sim);

    enemy_downs(&mut sim, 2);
    sim.advance();
    assert_eq!(aid(&sim), (true, Some(2)));
    saves_well(&sim);
    let fall = sim.clock.fall;
    while sim.clock.fall == fall {
        sim.advance();
    }
    assert_eq!(sim.crews[1].health, 50);
    assert_eq!(aid(&sim), (false, None));
    saves_well(&sim);
}

#[test]
fn one_that_is_hurt_makes_no_calm_longer() {
    for (crew, seconds) in [(4, 60), (3, 67)] {
        let mut sim = with_relief(rules(&[]));
        run(&mut sim, CALM + 20 * STEPS_PER_SECOND);
        assert_eq!(sim.clock.phase, Phase::Fall);
        knock_down(&mut sim, crew);
        sim.say(EventKind::CrewHurt {
            crew,
            zone: 1,
            x: 0,
            y: 0,
            size: 1,
            damage: 1,
            health: 0,
            cover: crate::Cover::None,
            shield: None,
        });
        to_the_end_of_salvage(&mut sim);
        run(&mut sim, 1);
        assert_eq!(sim.snapshot().calm.unwrap().seconds, seconds);
    }
}

#[test]
fn the_last_one_up_does_not_leave_the_player_without_crews() {
    let mut sim = with_relief(rules(&[]));
    to_the_end_of_salvage(&mut sim);
    for crew in 1..=3 {
        knock_down(&mut sim, crew);
    }
    sim.salvage.rare_metal = 0;
    // Far enough that it is still walking home as the calm begins.
    stand(&mut sim, 4, 12);
    run(&mut sim, 1);
    assert_eq!(ids(&sim), [1, 2, 3, 4]);
    assert!(sim.crews[1..3].iter().all(|crew| crew.health == 0));
    assert!(
        sim.crews[0].health > 0,
        "one is back at once, because the relief crew takes no orders"
    );
    assert!(sim.is_leaving(4));
    saves_well(&sim);

    // At the pad it is gone before anyone asks.
    let mut sim = with_relief(rules(&[]));
    to_the_end_of_salvage(&mut sim);
    for crew in 1..=3 {
        knock_down(&mut sim, crew);
    }
    sim.salvage.rare_metal = 0;
    run(&mut sim, 1);
    assert_eq!(ids(&sim), [1, 2, 3]);
    assert!(sim.crews[0].health > 0);
}

#[test]
fn a_truck_bought_while_it_walks_home_does_not_leave_the_player_without_crews() {
    let mut sim = with_relief(rules(&["roads", "trucks"]));
    to_the_end_of_salvage(&mut sim);
    for crew in 1..=3 {
        knock_down(&mut sim, crew);
    }
    let price = sim.treatment_price(1);
    let truck = sim.rules.trucks.as_ref().unwrap().rare_metal_cost;
    sim.salvage.metal = 100;
    sim.salvage.rare_metal = truck.max(price);
    stand(&mut sim, 4, 12);
    run(&mut sim, 1);
    assert!(sim.is_leaving(4));
    assert!(sim.crews[..3].iter().all(|crew| crew.health == 0));

    give(&mut sim, Order::Trucks(TruckOrder::BuildTruck {}));
    assert!(sim.salvage.rare_metal < price, "too little to treat one");
    assert!(sim.is_leaving(4));
    assert!(sim.crews[0].health > 0, "one is back at once");
}

#[test]
fn one_that_is_out_brings_its_metal_in_and_takes_no_more_orders() {
    let mut rules = rules(&["carry", "trucks", "roads", "charges"]);
    rules.carry.as_mut().unwrap().from_fall = 2;
    for drives in [false, true] {
        let mut sim = with_relief(rules.clone());
        if drives {
            give(&mut sim, Order::Trucks(TruckOrder::BuildTruck {}));
            give(
                &mut sim,
                Order::Trucks(TruckOrder::TakeTruck { crew: 4, truck: 1 }),
            );
        }
        sim.bring_goods("powder", 15);
        give(
            &mut sim,
            Order::Charges(ChargeOrder::FetchCharge {
                crew: 4,
                building: None,
            }),
        );
        run(&mut sim, 1);
        let charge = sim.rules.charges.as_ref().unwrap().goods_each;
        assert_eq!(sim.goods_at_pad("powder"), 20 - charge);
        to_the_end_of_salvage(&mut sim);
        let powder = sim.goods_at_pad("powder");
        stand(&mut sim, 4, 12);
        sim.move_trucks();
        sim.pick_up(3, 7, 2);
        let metal = sim.salvage.metal;
        let events = run(&mut sim, 1);
        assert!(matches!(
            supplies(&events)[..],
            [SupplyEvent::ReliefGoesHome { crew: 4, .. }]
        ));
        let crew = &sim.snapshot().crews[3];
        assert_eq!(crew.relief, Some(ReliefStage::GoesHome));
        assert_eq!(crew.task, TaskKind::Shelter);
        let (x, y) = (0, 0);
        assert_eq!(
            give(&mut sim, Order::MoveCrew { crew: 4, x, y }),
            refused(RefusedReason::CrewLeaving)
        );
        if drives {
            assert_eq!(
                give(&mut sim, Order::Trucks(TruckOrder::LeaveTruck { crew: 4 })),
                refused(RefusedReason::CrewLeaving)
            );
        }
        // Another order can be filled before the last crew has gone.
        fill(&mut sim, SupplyReward::ReliefCrew);
        assert_eq!(ids(&sim), [1, 2, 3, 4, 5]);
        saves_well(&sim);

        let mut events = Vec::new();
        while sim.is_relief(4) {
            events = run(&mut sim, 1);
        }
        let brought = |event: &EventKind| {
            matches!(
                event,
                EventKind::Carry(CarryEvent::LoadDelivered {
                    crew: 4,
                    metal: 7,
                    rare_metal: 2,
                    ..
                })
            )
        };
        assert!(events.iter().any(brought), "{events:?}");
        assert_eq!(sim.salvage.metal, metal + 7);
        assert_eq!(ids(&sim), [1, 2, 3, 5]);
        assert_eq!(sim.goods_at_pad("powder"), powder - 15 + charge);
        if drives {
            let truck = &sim.snapshot().trucks.unwrap().placed[0];
            assert_eq!(truck.driver, None);
            assert!(sim.pad.at.within(
                sim.rules.pad.radius,
                Point {
                    x: truck.x,
                    y: truck.y
                }
            ));
        }
        saves_well(&sim);
        run(&mut sim, CYCLE);
        saves_well(&sim);
    }
}

#[test]
fn one_that_carries_another_crew_brings_it_home_first() {
    let mut sim = with_relief(rules(&["fetching", "people"]));
    to_the_end_of_salvage(&mut sim);
    stand(&mut sim, 4, 12);
    stand(&mut sim, 2, 12);
    knock_down(&mut sim, 2);
    // Somebody in it was hurt worst.
    let mut people = serde_json::to_value(&sim.people).unwrap();
    people[3]["down_in_fall"] = 2.into();
    sim.people = serde_json::from_value(people).unwrap();
    sim.clock.phase_ends += 2;
    let fetch = Order::Fetching(FetchingOrder::FetchCrew { crew: 4, other: 2 });
    give(&mut sim, fetch);
    run(&mut sim, 1);
    assert_eq!(sim.crews[3].task, Task::Carry { crew: 2 });
    run(&mut sim, 2);
    assert_eq!(sim.relief_stage(4), Some(ReliefStage::GoesHome));
    assert_eq!(sim.crews[3].task, Task::Carry { crew: 2 });
    while sim.is_relief(4) {
        run(&mut sim, 1);
    }
    assert!(sim.is_home(2));
    saves_well(&sim);
}

#[test]
fn nobody_leaves_after_the_last_fall() {
    let mut rules = rules(&[]);
    rules.falls.count = 2;
    let mut sim = with_relief(rules);
    let events = run(&mut sim, CYCLE);
    assert!(sim.clock.outcome.is_some());
    assert_eq!(supplies(&events), []);
    assert_eq!(ids(&sim), [1, 2, 3, 4]);
    saves_well(&sim);
}

#[test]
fn the_audit_takes_no_notice_of_it() {
    // Down: the audit goes on. The only one outside: it fails, as it would without the crew.
    for (down, outside, goes_on) in [(true, 1, true), (false, 4, false)] {
        let mut rules = rules(&["questions"]);
        let audit = &mut rules.questions.as_mut().unwrap().audit;
        (audit.fall, audit.falls) = (2, 1);
        let mut sim = with_relief(rules);
        sim.drop_question();
        sim.start_audit();
        run(&mut sim, CALM);
        for crew in (1..=4).filter(|&crew| crew != outside) {
            give(&mut sim, Order::ShelterCrew { crew });
        }
        stand(&mut sim, outside, 12);
        if down {
            knock_down(&mut sim, 4);
        }
        run(&mut sim, 20 * STEPS_PER_SECOND);
        assert_eq!(sim.clock.phase, Phase::Fall);
        let events = to_the_end_of_salvage(&mut sim);
        let questions = |event: &&EventKind| matches!(event, EventKind::Questions(_));
        let told: Vec<_> = events.iter().filter(questions).collect();
        let view = serde_json::to_string(&(told, sim.snapshot().questions)).unwrap();
        assert_eq!(view.contains("audit_passed"), goes_on, "{view}");
    }
}

#[test]
fn nothing_can_be_fitted_to_it() {
    let mut sim = with_relief(rules(&["upgrades"]));
    let upgrades = sim.snapshot().upgrades.unwrap();
    let suit = upgrades.parts.iter().map(|part| part.upgrade.clone());
    let refusals: Vec<_> = suit
        .flat_map(|upgrade| {
            give(
                &mut sim,
                Order::Upgrades(UpgradeOrder::FitUpgrade { upgrade, id: 4 }),
            )
        })
        .collect();
    assert!(refusals.contains(&refused(RefusedReason::ReliefCrew)[0]));
}

#[test]
fn it_stops_in_the_middle_of_its_work() {
    let mut rules = rules(&[]);
    rules.salvage.old_pile_metal = 10_000;
    let mut sim = with_relief(rules);
    let at = Point {
        x: sim.pad.at.x + 12 * 256,
        y: sim.pad.at.y,
    };
    let pile = sim.salvage.add_pile(Pile {
        id: 0,
        at,
        size: 0,
        metal: 10_000,
        rare_metal: 0,
        landed_on_step: 0,
        is_scrap: false,
        is_uncovered: false,
    });
    let metal = sim.salvage.metal;
    give(&mut sim, Order::Gather { crew: 4, pile });
    run(&mut sim, CALM);
    assert!(sim.salvage.metal > metal, "it works like any other");
    saves_well(&sim);
    to_the_end_of_salvage(&mut sim);
    run(&mut sim, CALM);
    assert_eq!(ids(&sim), [1, 2, 3]);
    saves_well(&sim);
}

#[test]
fn a_save_that_says_something_impossible_of_it_is_refused() {
    let mut sim = with_relief(rules(&["hiring", "levels"]));
    give(&mut sim, Order::Hiring(HiringOrder::HireCrew));
    saves_well(&sim);
    let wrong = |edit: &dyn Fn(&mut Sim)| {
        let mut bad = sim.clone();
        edit(&mut bad);
        assert!(Sim::load(&bad.save("test", Land::Flat)).is_err());
    };
    let relief = |edit: &dyn Fn(&mut super::SupplyOrders)| {
        wrong(&|sim| edit(sim.supply_orders.as_mut().unwrap()));
    };
    relief(&|all| all.filled_before_fall = None);
    relief(&|all| all.filled_before_fall = Some(3));
    relief(&|all| all.relief[0].crew = 1);
    relief(&|all| all.relief[0].crew = 5);
    relief(&|all| all.relief[0].crew = 6);
    relief(&|all| all.relief[0].before_fall = 1);
    relief(&|all| all.relief[0].stage = None);
    relief(&|all| all.relief[0].stage = Some(ReliefStage::LeavesSoon));
    relief(&|all| all.relief[0].stage = Some(ReliefStage::GoesHome));
    relief(&|all| all.relief.clear());
    relief(&|all| all.relief.push(all.relief[0]));
    wrong(&|sim| sim.supply_orders = None);
    wrong(&|sim| sim.crews[3].id = 9);
    wrong(&|sim| {
        sim.crews.swap(3, 4);
    });
}

/// It may go down in the very step in which the pad is lost, and then it stays in the list.
#[test]
fn a_run_lost_while_it_goes_home_down_still_loads() {
    let mut sim = with_relief(rules(&[]));
    to_the_end_of_salvage(&mut sim);
    stand(&mut sim, 4, 20);
    while sim.relief_stage(4) != Some(ReliefStage::GoesHome) {
        sim.advance();
    }
    saves_well(&sim);
    knock_down(&mut sim, 4);
    assert!(Sim::load(&sim.save("test", Land::Flat)).is_err());
    sim.pad.health = 0;
    sim.clock.outcome = Some(crate::Outcome::PadLost);
    saves_well(&sim);
}

fn order_shield(sim: &mut Sim, x: i32, y: i32) -> Vec<EventKind> {
    give(sim, Order::Supplies(SupplyCommand::OrderShield { x, y }))
}

/// The goods, the metal and the rare metal that the outpost has.
fn stores(sim: &Sim) -> (u32, u32, u32) {
    let salvage = &sim.salvage;
    (
        sim.goods_at_pad("powder"),
        salvage.metal,
        salvage.rare_metal,
    )
}

#[test]
fn goods_pay_the_rare_metal_of_a_new_shield() {
    let mut rules = rules(&[]);
    (rules.shields.metal_cost, rules.shields.metal_cost_rise) = (90, 60);
    (
        rules.shields.rare_metal_cost,
        rules.shields.rare_metal_cost_rise,
    ) = (30, 30);
    let mut sim = second_calm(rules);
    let view = |sim: &Sim| sim.supply_orders_view().unwrap().shield;
    let shown = ShieldOrderView {
        metal_cost: 90,
        rare_metal_saved: 30,
        refused: None,
    };
    assert_eq!(view(&sim), shown);
    let events = order_shield(&mut sim, 7_000, 8_000);
    assert!(matches!(
        events[0],
        EventKind::ShieldPlaced { shield: 1, .. }
    ));
    let ordered = EventKind::Supplies(SupplyEvent::ShieldOrdered {
        shield: 1,
        x: 7_000,
        y: 8_000,
        goods: "powder".into(),
        count: 15,
        metal: 90,
        rare_metal_saved: 30,
    });
    assert_eq!(events.last(), Some(&ordered));
    assert_eq!(stores(&sim), (5, 410, 500));
    saves_well(&sim);

    // It was this fall's order, and the next shield costs more.
    sim.bring_goods("powder", 15);
    let used = RefusedReason::OneOrderAFall;
    assert_eq!(fill(&mut sim, SupplyReward::ReliefCrew), refused(used));
    assert_eq!(order_shield(&mut sim, 7_000, 8_000), refused(used));
    let (cost, saved) = (view(&sim).metal_cost, view(&sim).rare_metal_saved);
    assert_eq!((cost, saved, view(&sim).refused), (150, 60, Some(used)));
    // The usual way still works, at the usual price.
    give(&mut sim, Order::BuildShield { x: 9_000, y: 8_000 });
    assert_eq!(stores(&sim), (20, 260, 440));
}

#[test]
fn a_shield_that_cannot_be_ordered_takes_nothing() {
    let ready = second_calm(rules(&[]));
    let metal = ready.shield_cost().0;
    let nothing = |mut sim: Sim, x: i32, why: RefusedReason| {
        let before = sim.clone();
        assert_eq!(order_shield(&mut sim, x, 8_000), refused(why));
        assert_eq!(stores(&sim), stores(&before));
        assert_eq!(
            (sim.shields, sim.supply_orders),
            (before.shields, before.supply_orders)
        );
    };
    let changed = |change: &dyn Fn(&mut Sim)| {
        let mut sim = ready.clone();
        change(&mut sim);
        sim
    };
    nothing(ready.clone(), -1, RefusedReason::OutsideMap);
    let poor = changed(&|sim| sim.salvage.metal = metal - 1);
    let shown = poor.supply_orders_view().unwrap().shield.refused;
    assert_eq!(shown, Some(RefusedReason::NotEnoughMetal));
    nothing(poor, 8_000, RefusedReason::NotEnoughMetal);
    let empty = changed(&|sim| assert!(sim.take_goods(None, "powder", 6)));
    nothing(empty, 8_000, RefusedReason::NotEnoughGoods);
    let late = changed(&|sim| {
        run(sim, CALM);
    });
    nothing(late, 8_000, RefusedReason::NotCalm);
    // No rare metal is needed for it.
    let mut sim = changed(&|sim| sim.salvage.rare_metal = 0);
    order_shield(&mut sim, 8_000, 8_000);
    assert_eq!(sim.shields.len(), 1);
}

#[test]
fn no_goods_are_taken_for_a_shield_that_is_free_of_rare_metal() {
    let mut rules = rules(&[]);
    (
        rules.shields.rare_metal_cost,
        rules.shields.rare_metal_cost_rise,
    ) = (0, 0);
    let mut sim = second_calm(rules);
    let why = RefusedReason::NoRareMetalToSave;
    let view = sim.supply_orders_view().unwrap();
    assert_eq!((view.refused, view.shield.refused), (None, Some(why)));
    assert_eq!(order_shield(&mut sim, 8_000, 8_000), refused(why));
    assert_eq!(stores(&sim), (20, 500, 500));
}

#[test]
fn a_waiting_audit_prize_is_not_spent_on_an_ordered_shield() {
    let mut rules = rules(&["questions"]);
    rules.shields.rare_metal_cost = 30;
    let audit = &mut rules.questions.as_mut().unwrap().audit;
    (audit.fall, audit.falls) = (2, 1);
    let mut sim = second_calm(rules);
    sim.drop_question();
    sim.start_audit();
    run(&mut sim, CYCLE);
    assert_eq!((sim.clock.phase, sim.clock.fall), (Phase::Calm, 3));
    assert!(sim.has_audit_prize());
    let before = stores(&sim);
    let why = RefusedReason::NoRareMetalToSave;
    assert_eq!(order_shield(&mut sim, 8_000, 8_000), refused(why));
    assert_eq!(stores(&sim), before);
    assert!(sim.has_audit_prize());
}

/// Changes a part of the state that other features keep to themselves.
fn edit<T: serde::Serialize + serde::de::DeserializeOwned>(
    part: &mut T,
    change: impl Fn(&mut Value),
) {
    let mut value = serde_json::to_value(&*part).unwrap();
    change(&mut value);
    *part = serde_json::from_value(value).unwrap();
}

#[test]
fn nothing_remembers_it_once_it_has_left() {
    let on = ["waves", "scouting", "trainings", "hive"];
    let mut sim = with_relief(rules(&on));
    let here = json!({"fall": 3, "last_stand": false, "count": 1, "to_come": 1, "next_on_step": 0,
        "wrecked_by_slag": 0, "told_to_stay": [3, 4]});
    edit(&mut sim.waves, |waves| {
        waves["here"] = here.clone();
        waves["from_shelter"] = json!([3, 4]);
    });
    edit(&mut sim.scouting, |all| {
        all["stops"] = json!([{"crew": 3, "zone": 1}, {"crew": 4, "zone": 1}]);
    });
    edit(&mut sim.trainings, |all| {
        let to = json!({"x": 0, "y": 0});
        all["drilled"] = json!([{"crew": 3, "to": to}, {"crew": 4, "to": to}]);
    });
    edit(&mut sim.hive, |hive| {
        let post = |crew: u32| json!({"crew": crew, "since": 1, "waits": false});
        hive["posts"] = json!([post(3), post(4)]);
    });
    edit(&mut sim.weather, |all| all["warned_of"] = json!([3, 4]));
    sim.relief_leaves(3);
    let waves = serde_json::to_value(&sim.waves).unwrap();
    assert_eq!(waves["here"]["told_to_stay"], json!([3]));
    assert_eq!(waves["from_shelter"], json!([3]));
    let weather = serde_json::to_value(&sim.weather).unwrap();
    assert_eq!(weather["warned_of"], json!([3]));
    let crews = |part: Value, list: &str| -> Vec<Value> {
        let list = part[list].as_array().unwrap().iter();
        list.map(|one| one["crew"].clone()).collect()
    };
    assert_eq!(
        crews(serde_json::to_value(&sim.scouting).unwrap(), "stops"),
        [3]
    );
    assert_eq!(
        crews(serde_json::to_value(&sim.trainings).unwrap(), "drilled"),
        [3]
    );
    assert_eq!(
        crews(serde_json::to_value(&sim.hive).unwrap(), "posts"),
        [3]
    );
}

#[test]
fn nobody_is_warned_of_one_that_is_down() {
    let mut sim = with_relief(rules(&[]));
    while sim.clock.phase != Phase::Salvage {
        sim.advance();
    }
    knock_down(&mut sim, 4);
    let mut events = to_the_end_of_salvage(&mut sim);
    events.extend(run(&mut sim, 1));
    assert!(matches!(
        supplies(&events)[..],
        [SupplyEvent::ReliefLeft { down: true, .. }]
    ));
}

#[test]
fn the_audit_still_needs_one_of_the_players_own_crews_outside() {
    let mut rules = rules(&["questions"]);
    let audit = &mut rules.questions.as_mut().unwrap().audit;
    (audit.fall, audit.falls) = (2, 1);
    let mut sim = with_relief(rules);
    sim.drop_question();
    sim.start_audit();
    for crew in [1, 2] {
        give(&mut sim, Order::ShelterCrew { crew });
    }
    // Crew 4 is outside too, and does not count.
    assert!(sim.audit_needs_outside(2));
    assert!(!sim.audit_needs_outside(3));
}

#[test]
fn one_that_is_down_is_not_why_a_run_was_lost() {
    for (own, cause) in [(1, "no_cover"), (2, "crews_down")] {
        let mut sim = with_relief(rules(&["lasting"]));
        let causes = &mut sim.rules.lasting.as_mut().unwrap().causes;
        (causes.crews_down, causes.big_hit_size) = (2, 9);
        for crew in (1..=own).chain([4]) {
            knock_down(&mut sim, crew);
        }
        sim.pad.health = 0;
        sim.pad_was_hit(1, Blow::Slag { size: 1 });
        let lasting = serde_json::to_value(&sim.lasting).unwrap();
        assert_eq!(lasting["lost_to"], cause);
    }
}

/// An enemy of a wave that is here, at the pad.
fn enemy_at_pad(sim: &mut Sim) {
    sim.find_wave_routes();
    let here = json!({"fall": 3, "last_stand": false, "count": 1, "to_come": 0, "next_on_step": 0,
        "wrecked_by_slag": 0, "told_to_stay": null});
    edit(&mut sim.waves, |waves| {
        waves["here"] = here.clone();
        waves["enemies"] = json!([{"id": 1, "walked": 2_000_000, "health": 100, "sight": "shown"}]);
        waves["last_id"] = json!(1);
    });
    sim.find_wave_routes();
    let at = sim.enemies_at()[0].1;
    assert!(sim.at_pad(at));
}

#[test]
fn one_that_is_leaving_does_not_turn_back_to_fight() {
    let mut sim = with_relief(rules(&["waves"]));
    to_the_end_of_salvage(&mut sim);
    stand(&mut sim, 2, 0);
    give(&mut sim, Order::ShelterCrew { crew: 2 });
    stand(&mut sim, 4, 4);
    run(&mut sim, 1);
    assert!(sim.is_leaving(4));
    // A crew that walks is never free to fight, so this one stops first.
    stand(&mut sim, 4, 3);
    enemy_at_pad(&mut sim);
    let mut events = Vec::new();
    while sim.is_leaving(4) {
        events.extend(run(&mut sim, 1));
        assert!(sim.clock.phase == Phase::Calm);
    }
    let defends = |id: u32| {
        let fits = |event: &EventKind| matches!(event, EventKind::Waves(WaveEvent::CrewDefends { crew, .. }) if *crew == id);
        events.iter().any(fits)
    };
    assert!(defends(2) && !defends(4), "{events:?}");
}

#[test]
fn a_crew_goes_back_to_the_shelter_although_one_before_it_has_left() {
    let mut sim = with_relief(rules(&["waves", "hiring"]));
    give(&mut sim, Order::Hiring(HiringOrder::HireCrew));
    to_the_end_of_salvage(&mut sim);
    run(&mut sim, 1);
    assert_eq!(ids(&sim), [1, 2, 3, 5]);
    stand(&mut sim, 5, 6);
    edit(&mut sim.waves, |waves| waves["from_shelter"] = json!([5]));
    sim.end_defence();
    assert_eq!(sim.crews[3].task, Task::Shelter);
}

#[test]
fn goods_for_a_level_take_nothing_off_its_rare_metal() {
    let mut rules = rules(&["levels"]);
    let levels = rules.levels.as_mut().unwrap();
    levels.goods_discount = Some(GoodsDiscount {
        goods: "powder".into(),
        count: 15,
        metal: 45,
    });
    (levels.prices[0].metal, levels.prices[0].rare_metal) = (90, 30);
    let mut sim = second_calm(rules);
    let level = LevelOrder::BuyLevel {
        specialist: Specialist::Builder,
        pay: Pay::Goods,
    };
    give(&mut sim, Order::Levels(level));
    assert_eq!(stores(&sim), (5, 455, 470));
}

#[test]
fn no_two_crews_have_the_same_name() {
    for other in ["crews", "hiring", "levels"] {
        let mut rules = rules(&["hiring", "levels"]);
        assert_eq!(rules.check(), Ok(()));
        let name = rules.supply_orders.as_ref().unwrap().names[0].clone();
        match other {
            "crews" => rules.crews.start[0].name = name,
            "hiring" => rules.hiring.as_mut().unwrap().names[0] = name,
            _ => rules.levels.as_mut().unwrap().names[0] = name,
        }
        assert!(rules.check().is_err(), "{other}");
    }
}
