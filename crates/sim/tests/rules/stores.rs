//! Storehouses, which are off in the shipped rules. In these tests they hold less powder, so that
//! they fill up quickly.

use super::chains::{DRILL, SHOP, chain_rules, chains, lay, place, refused, rich};
use super::guns::{gun_at, rules_with_powder};
use super::waves::{until, waves};
use super::*;
use slagfall_sim::{
    AuditFailure, AuditRules, BeaconOrder, BeaconRules, GunEvent, Land, Question, QuestionEvent,
    QuestionOrder, QuestionRules, ShieldStart, StoreEvent, StoreRules, WaveEvent,
};

pub(super) const STORE: &str = "storehouse";
/// Out by the slag, 12 tiles from the pad.
pub(super) const FAR: (i32, i32) = (44 * 256, 37 * 256);

/// The shipped storehouse, but cheap, and full at 10 powder.
pub(super) fn with_stores(mut rules: Rules) -> Rules {
    let shipped = content("stores").replace("\"on\": false,", "");
    let mut stores: StoreRules = serde_json::from_str(&shipped).unwrap();
    let kind = &mut stores.kinds[0];
    (kind.building.price.metal, kind.holds) = (4, 10);
    rules.stores = Some(stores);
    rules
}

pub(super) fn store_rules(rules: &mut Rules) -> &mut StoreRules {
    rules.stores.as_mut().unwrap()
}

pub(super) fn with_charges(mut rules: Rules) -> Rules {
    let charges = content("charges").replace("\"on\": false,", "");
    rules.charges = Some(serde_json::from_str(&charges).unwrap());
    rules.crews.shelter_after_work = false;
    rules
}

pub(super) fn accept(sim: &mut Sim, order: Order) {
    let events = give(sim, order);
    let is_refused = matches!(events[0], EventKind::OrderRefused { .. });
    assert!(!is_refused, "{events:?}");
}

/// Drill 1 feeds workshop 2, which feeds storehouse 3.
fn line_to_store(rules: Rules, at: (i32, i32)) -> Sim {
    let mut sim = rich(rules);
    accept(&mut sim, place("sulphur_drill", DRILL));
    accept(&mut sim, place("powder_workshop", SHOP));
    accept(&mut sim, place(STORE, at));
    accept(&mut sim, lay(1, Some(2)));
    accept(&mut sim, lay(2, Some(3)));
    sim
}

/// The storehouse is full, and no more powder comes, so that the tests can count.
fn full_store(rules: Rules, at: (i32, i32)) -> Sim {
    let mut sim = line_to_store(rules, at);
    until(&mut sim, |now| {
        let stock = &now.chains.as_ref().unwrap().stores.as_ref().unwrap()[0].stocks[0];
        stock.count == stock.holds
    });
    for building in [1, 2] {
        accept(&mut sim, remove(building));
    }
    sim
}

fn remove(building: u32) -> Order {
    Order::Buildings(BuildingOrder::RemoveBuilding { building })
}

pub(super) fn fetch(crew: u32, building: u32) -> Order {
    let building = Some(building);
    Order::Charges(ChargeOrder::FetchCharge { crew, building })
}

/// How much powder is in storehouse 3.
fn in_store(sim: &Sim) -> u32 {
    let stores = chains(sim).stores.unwrap();
    let store = stores.iter().find(|store| store.building == 3).unwrap();
    store.stocks[0].count
}

fn at_pad(sim: &Sim) -> u32 {
    chains(sim).pad[0].count
}

pub(super) fn told(events: &[Event]) -> Vec<StoreEvent> {
    let only = events.iter().filter_map(|event| match &event.kind {
        EventKind::Stores(said) => Some(said.clone()),
        _ => None,
    });
    only.collect()
}

/// Which guns got powder, and from which storehouse if it was not the pad.
fn loads(events: &[Event]) -> Vec<(u32, Option<u32>)> {
    let only = events.iter().filter_map(|event| match event.kind {
        EventKind::Guns(GunEvent::GunLoaded {
            building,
            storehouse,
            ..
        }) => Some((building, storehouse)),
        _ => None,
    });
    only.collect()
}

/// Until slag breaks the storehouse, which is the weakest there is. Blasts reach everything, and
/// no shield is in the way.
pub(super) fn slag_breaks(mut rules: Rules, before: impl Fn(&mut Sim)) -> (Sim, Vec<Event>) {
    rules.falls = rules_with_small_slag(1).falls;
    rules.falls.near_pad_percent = 0;
    store_rules(&mut rules).kinds[0].building.health = 1;
    let mut sim = full_store(rules, FAR);
    before(&mut sim);
    let broken = |now: &slagfall_sim::Snapshot| {
        let mut placed = now.buildings.as_ref().unwrap().placed.iter();
        placed.all(|one| one.kind != STORE || one.health == 0)
    };
    let events = until(&mut sim, broken);
    (sim, events)
}

#[test]
fn storehouses_ship_switched_off() {
    assert!(content("stores").contains("\"on\": false"));
    let mut sim = rich(chain_rules());
    assert_eq!(chains(&sim).stores, None);
    let text = serde_json::to_string(&sim.snapshot()).unwrap();
    assert!(!text.contains("store"), "{text}");
    assert_eq!(
        give(&mut sim, place(STORE, FAR)),
        refused(RefusedReason::NoSuchKind)
    );
}

/// Whoever builds none plays the same run.
#[test]
fn a_run_without_a_storehouse_is_the_same_run() {
    let play = |rules| {
        let mut sim = super::chains::whole_line(rules);
        let pad = sim.snapshot().pad;
        let mut events = until(&mut sim, |now| now.fall == 3);
        gun_at(&mut sim, (pad.x + 1_500, pad.y));
        events.extend(until(&mut sim, |now| now.fall == 4));
        assert!(!loads(&events).is_empty());
        events
    };
    let rules = with_charges(rules_with_powder());
    assert_eq!(play(rules.clone()), play(with_stores(rules)));
}

#[test]
fn a_belt_fills_a_storehouse_and_stops() {
    let mut sim = line_to_store(with_stores(chain_rules()), FAR);
    assert!(sim.belt_ends(2).contains(&Some(3)));
    assert!(sim.belt_ends(3).is_empty());
    // No belt begins at one.
    for to in [None, Some(2)] {
        let wrong = refused(RefusedReason::WrongGoods);
        assert_eq!(give(&mut sim, lay(3, to)), wrong);
    }
    assert_eq!(in_store(&sim), 0);
    until(&mut sim, |now| {
        let works = &now.chains.as_ref().unwrap().works;
        works[1].state == WorkState::Stopped
    });
    assert_eq!((in_store(&sim), at_pad(&sim)), (10, 0));
    assert_eq!(chains(&sim).belts[1].goods_an_hour, 0);
}

/// A gun that is this far from a full storehouse, while the pad has nothing. Gives where it got
/// powder from, and what the storehouse has left.
fn gun_beside_a_store(distance: i32) -> (Vec<Option<u32>>, u32) {
    let mut rules = with_stores(rules_with_powder());
    store_rules(&mut rules).kinds[0].reach = 1_024;
    let mut sim = full_store(rules, FAR);
    until(&mut sim, |now| now.fall == 3);
    gun_at(&mut sim, (FAR.0 + distance, FAR.1));
    assert_eq!(at_pad(&sim), 0);
    let events = until(&mut sim, |now| now.fall == 4);
    let from = loads(&events).into_iter().map(|(_, store)| store);
    (from.collect(), in_store(&sim))
}

#[test]
fn a_gun_in_reach_loads_from_a_storehouse() {
    assert_eq!(gun_beside_a_store(1_024), (vec![Some(3)], 5));
    assert_eq!(gun_beside_a_store(1_280), (vec![], 10));
}

/// Three guns in reach of a storehouse and the pad, which have enough for one each.
#[test]
fn guns_load_from_the_pad_first_and_never_take_half_a_load() {
    let mut rules = with_stores(rules_with_powder());
    // Time to set up all three.
    rules.waves.as_mut().unwrap().sets_off_after_seconds = 90;
    rules.chains.as_mut().unwrap().pad.holds = 9;
    let kind = &mut store_rules(&mut rules).kinds[0];
    (kind.reach, kind.holds) = (MAP_SIZE, 9);
    let mut sim = line_to_store(rules, FAR);
    accept(&mut sim, lay(2, None));
    until(&mut sim, |now| now.fall == 3);
    assert_eq!((in_store(&sim), at_pad(&sim)), (9, 9));
    for building in [1, 2] {
        accept(&mut sim, remove(building));
    }
    for x in [1_000, 2_000, 3_000] {
        gun_at(&mut sim, (FAR.0 + x, FAR.1));
    }
    let events = until(&mut sim, |now| now.fall == 4);
    let from: Vec<_> = loads(&events).into_iter().map(|(_, store)| store).collect();
    assert_eq!(from, [None, Some(3)]);
    assert_eq!((in_store(&sim), at_pad(&sim)), (4, 4));
}

#[test]
fn a_storehouse_can_be_set_to_get_only_what_is_left_over() {
    let play = |only_leftovers| {
        let mut rules = with_stores(chain_rules());
        store_rules(&mut rules).kinds[0].only_leftovers = only_leftovers;
        let mut sim = line_to_store(rules, FAR);
        accept(&mut sim, lay(2, None));
        until(&mut sim, |now| {
            now.chains.as_ref().unwrap().pad[0].count == 6
        });
        let before = in_store(&sim);
        let (loaded, _) = Sim::load(&sim.save("test", Land::Flat)).unwrap();
        assert_eq!(loaded, sim);
        until(&mut sim, |now| {
            let stores = now.chains.as_ref().unwrap().stores.as_ref().unwrap();
            stores[0].stocks[0].count == 10
        });
        (before, at_pad(&sim))
    };
    let pad_is_full = chain_rules().chains.unwrap().pad.holds;
    assert_eq!(play(true), (0, pad_is_full));
    let (shared, at_pad) = play(false);
    assert!(shared > 3 && at_pad < pad_is_full, "{shared}, {at_pad}");
}

#[test]
fn a_crew_fetches_a_charge_at_a_storehouse() {
    let mut sim = full_store(with_stores(with_charges(chain_rules())), FAR);
    accept(&mut sim, fetch(2, 3));
    let events = run(&mut sim, 5);
    let (x, y) = FAR;
    let taken = EventKind::Charges(ChargeEvent::ChargeTaken {
        crew: 2,
        building: Some(3),
        x,
        y,
    });
    assert!(events.iter().any(|event| event.kind == taken), "{events:?}");
    assert_eq!((in_store(&sim), at_pad(&sim)), (5, 0));
    assert_eq!(sim.snapshot().crews[1].task, TaskKind::Idle);
}

/// The pad holds only what a gun needs for the wave of fall 4, which comes through the fall.
#[test]
fn sheltering_crews_look_in_a_storehouse_in_reach_of_the_pad() {
    let play = |reach: i32| {
        let mut rules = with_stores(with_charges(rules_with_powder()));
        rules.waves.as_mut().unwrap().first_fall = 4;
        rules.falls.blast_radius_per_size = 1;
        rules.chains.as_mut().unwrap().pad.holds = 5;
        store_rules(&mut rules).kinds[0].reach = reach;
        // 896 and 128 units from the middle of the pad, so 905 in a straight line.
        let mut sim = line_to_store(rules, (36 * 256, 33 * 256));
        let works_stop = |now: &slagfall_sim::Snapshot| {
            now.chains.as_ref().unwrap().works[1].state == WorkState::Stopped
        };
        until(&mut sim, |now| works_stop(now) && now.phase == Phase::Calm);
        let belt = ChainOrder::RemoveBelt { belt: 2 };
        accept(&mut sim, Order::Chains(belt));
        accept(&mut sim, lay(2, None));
        until(&mut sim, |now| {
            now.chains.as_ref().unwrap().pad[0].count == 5
        });
        for building in [1, 2] {
            accept(&mut sim, remove(building));
        }
        until(&mut sim, |now| now.fall == 3);
        gun_at(&mut sim, (8_320, 9_600));
        assert_eq!(sim.snapshot().charges.unwrap().kept_for_guns, 5);
        for crew in 1..=3 {
            give(&mut sim, Order::ShelterCrew { crew });
        }
        until(&mut sim, |now| now.phase == Phase::Salvage);
        let charges = sim.snapshot().charges.unwrap().crews;
        (charges, in_store(&sim), at_pad(&sim))
    };
    assert_eq!(play(906), (vec![1, 2], 0, 5));
    assert_eq!(play(905), (vec![], 10, 5));
}

/// No gun needs any, so the pad can spare its powder, and the storehouse is for later.
#[test]
fn sheltering_crews_take_from_the_pad_first() {
    let mut rules = with_stores(with_charges(chain_rules()));
    rules.falls.blast_radius_per_size = 1;
    rules.chains.as_mut().unwrap().pad.holds = 5;
    let mut sim = full_store(rules, (36 * 256, 33 * 256));
    accept(&mut sim, place("sulphur_drill", DRILL));
    accept(&mut sim, place("powder_workshop", SHOP));
    accept(&mut sim, lay(4, Some(5)));
    accept(&mut sim, lay(5, None));
    until(&mut sim, |now| {
        now.chains.as_ref().unwrap().pad[0].count == 5
    });
    accept(&mut sim, remove(4));
    accept(&mut sim, remove(5));
    accept(&mut sim, Order::ShelterCrew { crew: 1 });
    let events = until(&mut sim, |now| now.phase == Phase::Salvage);
    let taken = events.iter().filter_map(|event| match event.kind {
        EventKind::Charges(ChargeEvent::ChargeTaken { crew, building, .. }) => {
            Some((crew, building))
        }
        _ => None,
    });
    assert_eq!(taken.collect::<Vec<_>>(), [(1, None)]);
    assert_eq!((in_store(&sim), at_pad(&sim)), (10, 0));
}

/// Beside it stand a whole gun, another storehouse, a shield and a crew. The crew further away, the
/// pad and a shed out of reach are not hurt by it.
#[test]
fn a_broken_storehouse_takes_its_powder_along() {
    let mut rules = with_stores(rules_with_powder());
    rules.crews.damage_per_size = 0;
    rules.pad.damage_per_size = 0;
    rules.guns.as_mut().unwrap().guns[0]
        .building
        .damage_per_size = 0;
    rules.shields.damage_per_size = 0;
    rules.shields.radius = 1;
    rules.shields.start = vec![ShieldStart {
        x: FAR.0 - 32 * 256 - 128,
        y: FAR.1 - 600 - 32 * 256 - 128,
    }];
    store_rules(&mut rules).explosion.radius = 1_024;
    let (sim, events) = slag_breaks(rules, |sim| {
        let (x, y) = FAR;
        accept(sim, place("ground_gun", (x + 512, y)));
        accept(sim, place(STORE, (x - 768, y)));
        accept(sim, move_crew(1, x, y + 600));
        accept(sim, move_crew(2, x, y + 1_100));
    });
    let told = told(&events);
    let (x, y) = FAR;
    let StoreEvent::StoreLost { building: 3, .. } = told[0] else {
        panic!("{told:?}");
    };
    assert_eq!(
        told[1],
        StoreEvent::StoreExploded {
            building: 3,
            x,
            y,
            goods: "powder".into(),
            count: 10,
            radius: 1_024,
            damage: 10,
        }
    );
    let [
        StoreEvent::ExplosionHurtCrew {
            crew: 1,
            damage: 10,
            ..
        },
        StoreEvent::ExplosionHurtBuilding {
            other: 4,
            damage: 10,
            health,
            ..
        },
        StoreEvent::ExplosionHurtShield { damage: 10, .. },
    ] = told[2..]
    else {
        panic!("{told:?}");
    };
    assert!(health > 0);
    assert_eq!(in_store(&sim), 0);
    let hurts_pad =
        |event: &Event| matches!(event.kind, EventKind::PadDamaged { damage, .. } if damage > 0);
    assert!(!events.iter().any(hurts_pad));
}

#[test]
fn an_explosion_cuts_belts() {
    let (sim, events) = slag_breaks(with_stores(chain_rules()), |sim| {
        accept(sim, place("sulphur_drill", DRILL));
        accept(sim, place("powder_workshop", SHOP));
        // It is full again at once, so that it explodes all the same.
        accept(sim, lay(5, Some(3)));
    });
    let cut = told(&events)
        .into_iter()
        .filter(|said| matches!(said, StoreEvent::ExplosionCutBelt { building: 3, .. }));
    assert_eq!(cut.count(), 1);
    assert!(!chains(&sim).belts[0].cuts.is_empty());
}

#[test]
fn an_empty_or_removed_storehouse_does_not_explode() {
    let rules = with_stores(with_charges(chain_rules()));
    let (_, events) = slag_breaks(rules.clone(), |sim| {
        for crew in 1..=2 {
            accept(sim, fetch(crew, 3));
        }
        run(sim, 5);
        assert_eq!(in_store(sim), 0);
    });
    let is_broken = |event: &Event| {
        matches!(
            event.kind,
            EventKind::Buildings(BuildingEvent::BuildingDamaged {
                building: 3,
                health: 0,
                ..
            })
        )
    };
    assert!(events.iter().any(is_broken), "{events:?}");
    assert!(told(&events).is_empty());

    let mut sim = full_store(rules, FAR);
    let answer = give(&mut sim, remove(3));
    assert!(matches!(
        answer[..],
        [EventKind::Buildings(BuildingEvent::BuildingRemoved {
            building: 3,
            metal: 2,
            ..
        })]
    ));
    assert!(told(&run(&mut sim, 20)).is_empty());
    assert_eq!(at_pad(&sim), 0, "the powder is gone");
}

/// It stands on the way of the wave, and hurts those that broke it.
#[test]
fn enemies_break_a_storehouse_and_are_hurt() {
    let mut rules = with_stores(rules_with_powder());
    let building = &mut store_rules(&mut rules).kinds[0].building;
    (building.health, building.damage_per_size) = (1, 0);
    store_rules(&mut rules).explosion.radius = 3_000;
    let mut first = sim_with(1, rules.clone());
    until(&mut first, |now| now.fall == 3);
    let route = waves(&first).here.unwrap().route;
    let (from, to) = (&route[route.len() - 2], &route[route.len() - 1]);
    let at = ((from.x + 3 * to.x) / 4, (from.y + 3 * to.y) / 4);
    rules.falls.blast_radius_per_size = 1;
    let mut sim = full_store(rules, at);
    for crew in 1..=3 {
        give(&mut sim, Order::ShelterCrew { crew });
    }
    let events = until(&mut sim, |now| now.fall == 4);
    let said = told(&events);
    assert!(
        matches!(said[1], StoreEvent::StoreExploded { damage: 10, .. }),
        "{said:?}"
    );
    let hurt = |event: &Event| {
        matches!(
            event.kind,
            EventKind::Waves(WaveEvent::EnemyHurt {
                building: Some(3),
                damage: 10,
                ..
            })
        )
    };
    assert!(events.iter().any(hurt));
}

/// Enemies break it in the calm, when crews are treated. Everyone is near and weak.
#[test]
fn a_crew_that_an_explosion_downs_is_cared_for() {
    let mut rules = with_stores(rules_with_powder());
    let stores = store_rules(&mut rules);
    (
        stores.kinds[0].building.health,
        stores.kinds[0].building.damage_per_size,
    ) = (1, 0);
    (stores.explosion.radius, stores.explosion.damage_each) = (MAP_SIZE, 20);
    rules.guns.as_mut().unwrap().guns[0].building.health = 1_000;
    rules.falls.blast_radius_per_size = 1;
    let mut first = sim_with(1, rules.clone());
    until(&mut first, |now| now.fall == 3);
    let route = waves(&first).here.unwrap().route;
    let (from, to) = (&route[route.len() - 2], &route[route.len() - 1]);
    let at = ((from.x + 3 * to.x) / 4, (from.y + 3 * to.y) / 4);
    let mut sim = full_store(rules, at);
    until(&mut sim, |now| now.fall == 3);
    // Two in the shelter, and one outside at the far end of the map.
    for crew in 2..=3 {
        give(&mut sim, Order::ShelterCrew { crew });
    }
    accept(&mut sim, move_crew(1, 500, 500));
    let downed = |event: &Event| {
        matches!(
            event.kind,
            EventKind::Stores(StoreEvent::ExplosionHurtCrew {
                crew: 1,
                health: 0,
                ..
            })
        )
    };
    let mut events = Vec::new();
    while !events.iter().any(downed) {
        events = sim.advance();
        assert_eq!(sim.snapshot().phase, Phase::Calm);
    }
    let hurt = told(&events);
    let crews = |said: &&StoreEvent| matches!(said, StoreEvent::ExplosionHurtCrew { .. });
    assert_eq!(hurt.iter().filter(crews).count(), 1, "the others shelter");
    let asked = |event: &Event| {
        matches!(
            event.kind,
            EventKind::CrewAwaitsTreatment { crew: 1, .. }
                | EventKind::CrewRecovered { crew: 1, .. }
        )
    };
    assert!(events.iter().any(asked), "{events:?}");
}

#[test]
fn bad_storehouse_numbers_are_named() {
    let good = with_stores(with_charges(rules_with_powder()));
    let error = |rules| Sim::new(1, rules, Region::flat()).err();
    assert_eq!(error(good.clone()), None);
    for (edit, why) in [
        (
            (|rules| {
                (rules.chains, rules.charges) = (None, None);
                rules.guns.as_mut().unwrap().powder = None;
            }) as fn(&mut Rules),
            "chains.json must be on too",
        ),
        (
            |rules| store_rules(rules).kinds[0].building.name = "ground_gun".into(),
            "the kind ground_gun is given twice",
        ),
        (
            |rules| store_rules(rules).kinds[0].goods = vec!["tea".into()],
            "no goods called tea",
        ),
        (
            |rules| store_rules(rules).explosion.goods = "tea".into(),
            "no goods called tea",
        ),
        (
            |rules| store_rules(rules).kinds[0].goods.push("powder".into()),
            "keeps powder twice",
        ),
        (|rules| store_rules(rules).kinds[0].goods.clear(), "goods"),
        (|rules| store_rules(rules).kinds.clear(), "kinds"),
        // Less than one charge.
        (|rules| store_rules(rules).kinds[0].holds = 4, "holds"),
        (|rules| store_rules(rules).kinds[0].reach = -1, "reach"),
        (|rules| store_rules(rules).explosion.radius = -1, "radius"),
        // 10 powder would take 40.
        (
            |rules| store_rules(rules).explosion.damage_each = 4,
            "breaks a gun with 40 health",
        ),
    ] {
        let mut rules = good.clone();
        edit(&mut rules);
        let error = error(rules).unwrap();
        assert!(error.contains(why), "{error}");
        assert!(error.starts_with("stores.json: "), "{error}");
    }
}

/// A crew that stands beside it goes down, and nothing else is harmed.
#[test]
fn the_calm_is_longer_after_an_explosion_puts_a_crew_down() {
    let seconds = |x: i32| {
        let mut rules = with_stores(chain_rules());
        rules.crews.damage_per_size = 0;
        rules.pad.damage_per_size = 0;
        rules.shields.damage_per_size = 0;
        rules.phases.hard_fall_seconds = 7;
        rules.crews.speed_per_second = MAP_SIZE;
        rules.crews.shelter_after_work = false;
        store_rules(&mut rules).explosion.damage_each = 100;
        let (mut sim, events) = slag_breaks(rules, |sim| {
            accept(sim, move_crew(1, x, FAR.1 + 300));
        });
        let hurt = told(&events);
        let down =
            |said: &StoreEvent| matches!(said, StoreEvent::ExplosionHurtCrew { health: 0, .. });
        let is_down = hurt.iter().any(down);
        until(&mut sim, |now| now.phase == Phase::Calm);
        let added = sim.snapshot().calm.unwrap().hard_fall_seconds;
        assert_eq!(added > 0, is_down);
        added
    };
    assert_eq!((seconds(FAR.0), seconds(FAR.0 + 2_000)), (7, 0));
}

#[test]
fn a_shield_that_an_explosion_breaks_fails_the_audit() {
    let mut rules = with_stores(chain_rules());
    rules.falls = rules_with_small_slag(1).falls;
    (rules.falls.near_pad_percent, rules.falls.count) = (0, 6);
    rules.crews.damage_per_size = 0;
    rules.pad.damage_per_size = 0;
    rules.shields.damage_per_size = 0;
    rules.shields.radius = 1;
    rules.shields.start = vec![ShieldStart {
        x: FAR.0 - 32 * 256 - 128,
        y: FAR.1 + 300 - 32 * 256 - 128,
    }];
    let stores = store_rules(&mut rules);
    stores.kinds[0].building.health = 1;
    stores.explosion.damage_each = 10_000;
    rules.questions = Some(QuestionRules {
        audit: AuditRules {
            fall: 2,
            falls: 1,
            stake_metal: 1,
        },
    });
    let mut sim = rich(rules);
    until(&mut sim, |now| now.fall == 2);
    let (question, answer) = (Question::Audit, "stake".into());
    accept(
        &mut sim,
        Order::Questions(QuestionOrder::AnswerQuestion { question, answer }),
    );
    accept(&mut sim, place("sulphur_drill", DRILL));
    accept(&mut sim, place("powder_workshop", SHOP));
    accept(&mut sim, place(STORE, FAR));
    accept(&mut sim, lay(1, Some(2)));
    accept(&mut sim, lay(2, Some(3)));
    accept(&mut sim, move_crew(1, 500, 500));
    let events = until(&mut sim, |now| now.fall == 3);
    let failed = events.iter().find_map(|event| match &event.kind {
        EventKind::Questions(QuestionEvent::AuditFailed { reason, shield, .. }) => {
            Some((event.step, *reason, *shield))
        }
        _ => None,
    });
    let broke = events.iter().find(|event| {
        let EventKind::Stores(said) = &event.kind else {
            return false;
        };
        matches!(said, StoreEvent::ExplosionHurtShield { health: 0, .. })
    });
    let broke = broke.expect("it stands beside the storehouse").step;
    assert_eq!(failed, Some((broke, AuditFailure::ShieldFailed, Some(1))));
}

/// The shield over the pad holds against the slag, but not against the powder.
#[test]
fn the_beacon_knows_that_powder_breaks_shields() {
    let hurts_pad = |is_full: bool| {
        let mut rules = with_stores(chain_rules());
        rules.falls = rules_with_small_slag(1).falls;
        rules.beacon = Some(BeaconRules {
            metal_cost: 1,
            reach: MAP_SIZE,
            hold: 5,
        });
        rules.pad.health = 10_000;
        rules.crews.damage_per_size = 0;
        rules.shields.radius = rules.pad.radius;
        rules.shields.health = 1_000;
        rules.shields.blast_damage_per_size = Some(1);
        rules.shields.start = vec![ShieldStart { x: 0, y: 0 }];
        for kind in &mut rules.chains.as_mut().unwrap().kinds {
            kind.building.damage_per_size = 0;
        }
        let stores = store_rules(&mut rules);
        stores.kinds[0].building.health = 1;
        (stores.explosion.radius, stores.explosion.damage_each) = (MAP_SIZE, 1_000);
        let mut sim = if is_full {
            full_store(rules, FAR)
        } else {
            let mut sim = rich(rules);
            accept(&mut sim, place(STORE, FAR));
            sim
        };
        until(&mut sim, |now| now.phase == Phase::Warning);
        let (x, y) = (FAR.0 + 600, FAR.1);
        let warned = sim.beacon_spot(x, y).unwrap().call.would_hurt_pad;
        accept(&mut sim, Order::Beacon(BeaconOrder::PlaceBeacon { x, y }));
        let events = until(&mut sim, |now| now.phase == Phase::Salvage);
        let hurt = |event: &Event| matches!(event.kind, EventKind::PadDamaged { .. });
        assert_eq!(warned, events.iter().any(hurt), "{is_full}");
        warned
    };
    assert!(hurts_pad(true));
    assert!(!hurts_pad(false));
}
