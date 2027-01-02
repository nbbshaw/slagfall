use super::{Shelf, Shelves, StoreEvent};
use crate::crews::Task;
use crate::point::Point;
use crate::questions::{QuestionEvent, QuestionRules};
use crate::{
    ChainOrder, Command, EventKind, FighterOrder, Land, MAP_SIZE, Order, Phase, RECORDINGS, Replay,
    Rules, STEPS_PER_SECOND, Sim,
};

fn recording(name: &str) -> Replay {
    let (_, text) = RECORDINGS.iter().find(|(file, _)| *file == name).unwrap();
    Replay::from_json(text).unwrap()
}

/// The recording of storehouses as soon as there is powder in one, with its id. Everything on the
/// map is in reach of its explosion.
fn with_powder(edit: impl Fn(&mut Rules)) -> (Sim, u32) {
    let mut recording = recording("stores.json");
    let stores = recording.rules.stores.as_mut().unwrap();
    stores.explosion.radius = MAP_SIZE;
    edit(&mut recording.rules);
    let mut sim = recording.start().unwrap();
    let mut commands = recording.commands.iter().peekable();
    loop {
        while let Some(command) = commands.next_if(|command| command.step == sim.step()) {
            sim.command(command);
        }
        sim.advance();
        let store = sim.store_ids().into_iter().next();
        if let Some(store) = store.filter(|&id| sim.goods_in_store(id, "powder") > 0) {
            return (sim, store);
        }
    }
}

fn blow_up(sim: &mut Sim, store: u32) -> Vec<StoreEvent> {
    sim.hit_building(store, u32::MAX);
    sim.broken_stores_explode();
    let told = sim.events.iter().filter_map(|event| match &event.kind {
        EventKind::Stores(said) => Some(said.clone()),
        _ => None,
    });
    told.collect()
}

fn crews_hurt(told: &[StoreEvent]) -> Vec<u32> {
    let hurt = told.iter().filter_map(|said| match said {
        StoreEvent::ExplosionHurtCrew { crew, .. } => Some(*crew),
        _ => None,
    });
    hurt.collect()
}

#[test]
fn the_nearest_storehouse_comes_first_and_then_the_older() {
    let shelf = |building, x, left| Shelf {
        building,
        at: Point { x, y: 0 },
        reach: 100,
        left,
    };
    let at = Point { x: 0, y: 0 };
    let mut shelves = Shelves(vec![
        shelf(1, 90, 5),
        shelf(2, 50, 5),
        shelf(3, -50, 5),
        shelf(4, 10, 4),
        shelf(5, 101, 5),
    ]);
    let taken = [(); 4].map(|()| shelves.take_near(at, 5));
    assert_eq!(taken, [Some(2), Some(3), Some(1), None]);
}

#[test]
fn a_storehouse_that_is_being_rebuilt_gives_nothing() {
    let (mut sim, store) = with_powder(|_| {});
    let at = sim.building_middle(store).unwrap();
    assert_eq!(sim.shelves("powder").take_near(at, 1), Some(store));
    sim.rebuild(store);
    assert!(sim.goods_in_store(store, "powder") > 0);
    assert_eq!(sim.shelves("powder").take_near(at, 1), None);
}

/// One stands under a shield, one is in a site that is a shelter, and one is at the pad's shelter.
#[test]
fn only_a_shelter_keeps_an_explosion_off_and_the_pad_is_never_hurt() {
    let machines = recording("machines.json").rules.machines;
    let (mut sim, store) = with_powder(|rules| rules.machines = machines.clone());
    let site = sim.half_turn_a_site();
    let (step, shield, pad) = (sim.clock.step, sim.shields[0].at, sim.pad.at);
    let places = [
        (shield, Task::Idle),
        (site, Task::Idle),
        (pad, Task::Shelter),
    ];
    for (crew, (at, task)) in sim.crews.iter_mut().zip(places) {
        crew.stop(step);
        (crew.at, crew.task) = (at, task);
    }
    assert!(sim.shield_over(shield).is_some());
    let before = sim.snapshot().pad;
    let told = blow_up(&mut sim, store);
    assert_eq!(crews_hurt(&told), [1]);
    assert_eq!(sim.snapshot().pad, before);
}

#[test]
fn a_guard_rig_in_the_open_is_hurt_and_one_at_home_is_not() {
    let (mut sim, store) = with_powder(|rules| {
        rules.fighters.as_mut().unwrap().at_start = 2;
    });
    let Point { x, y } = sim.building_middle(store).unwrap();
    let order = FighterOrder::SendFighters {
        fighters: vec![1],
        x,
        y: y + 1_024,
    };
    // In the calm they would come out again.
    sim.clock.phase = Phase::Warning;
    sim.shelter_fighters();
    sim.order_fighters(&order).unwrap();
    for _ in 0..3 * STEPS_PER_SECOND {
        sim.advance();
    }
    let health = |sim: &Sim| {
        let fighters = sim.fighters_view().unwrap().all;
        fighters.iter().map(|one| one.health).collect::<Vec<_>>()
    };
    let (before, powder) = (health(&sim), sim.goods_in_store(store, "powder"));
    let told = blow_up(&mut sim, store);
    assert_eq!(health(&sim), [before[0] - powder, before[1]]);
    let hurt =
        |said: &&StoreEvent| matches!(said, StoreEvent::ExplosionHurtFighter { fighter: 1, .. });
    assert_eq!(told.iter().filter(hurt).count(), 1);
}

/// An enemy can break a storehouse in the last step of the warning. Then neither the audit nor the
/// next calm counts it. In the fall both do.
#[test]
fn an_explosion_counts_only_while_slag_falls() {
    let questions = include_str!("../../../../game/data/questions.json");
    let questions = questions.replace("\"on\": false,", "");
    let questions: QuestionRules = serde_json::from_str(&questions).unwrap();
    for in_fall in [false, true] {
        let (mut sim, store) = with_powder(|rules| {
            rules.falls.count = 6;
            rules.questions = Some(questions.clone());
            rules.stores.as_mut().unwrap().explosion.damage_each = 1;
        });
        let fall = questions.audit.fall;
        (sim.clock.fall, sim.clock.phase) = (fall, Phase::Warning);
        for shield in &mut sim.shields {
            shield.health = 1;
        }
        sim.start_audit();
        sim.events.clear();
        if in_fall {
            sim.next_phase();
            blow_up(&mut sim, store);
            sim.watch_audit();
        } else {
            blow_up(&mut sim, store);
            sim.next_phase();
        }
        assert_eq!(sim.clock.phase, Phase::Fall);
        assert_eq!(sim.shields[0].health, 0);
        let failed = sim.events.iter().any(|event| {
            matches!(
                event.kind,
                EventKind::Questions(QuestionEvent::AuditFailed { .. })
            )
        });
        assert_eq!((failed, sim.clock.is_hard_fall()), (in_fall, in_fall));
    }
}

/// A belt that waits for the calm is not on the ground yet, so nothing cuts it.
#[test]
fn an_explosion_in_the_salvage_leaves_belts_that_wait() {
    let (mut sim, store) = with_powder(|rules| {
        rules.chains.as_mut().unwrap().belts.wait_and_move = true;
        rules.pad.health = 10_000;
        rules.falls.count = 5;
    });
    while sim.clock.phase != Phase::Salvage || sim.goods_in_store(store, "powder") == 0 {
        sim.advance();
    }
    sim.salvage.metal = 500;
    let belts = |sim: &Sim| sim.snapshot().chains.unwrap().belts;
    let laid = belts(&sim);
    assert!(laid.len() > 1);
    let first = &laid[0];
    for order in [
        ChainOrder::RemoveBelt { belt: first.id },
        ChainOrder::LayBelt {
            from: first.from,
            to: first.to,
            bend_x: None,
            bend_y: None,
        },
    ] {
        let step = sim.step();
        let order = Order::Chains(order);
        sim.command(&Command { step, order });
    }
    blow_up(&mut sim, store);
    let after = belts(&sim);
    assert!(
        after
            .iter()
            .any(|belt| !belt.waits && !belt.cuts.is_empty())
    );
    let waiting = after.iter().find(|belt| belt.waits).unwrap();
    assert_eq!(waiting.cuts, []);
    let loaded = Sim::load(&sim.save("test", Land::Flat)).unwrap().0;
    assert_eq!(loaded.checksum(), sim.checksum());

    // Nothing waits while the switch is off.
    let rules = sim.rules.chains.as_mut().unwrap();
    rules.belts.wait_and_move = false;
    let off = sim.save("test", Land::Flat);
    let why = Sim::load(&off).unwrap_err();
    assert!(format!("{why:?}").contains("a belt"), "{why:?}");
}
