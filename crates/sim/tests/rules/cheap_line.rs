//! What makes a supply line worth it: the first drill and the first workshop of a run cost less,
//! and powder pays part of a level.

use super::blueprints;
use super::chains::{DRILL, SHOP, chain_rules, chains, lay, place, refused, rich, whole_line};
use super::*;
use crate::shipped::shipped_content;
use slagfall_sim::{
    FirstPrice, GoodsDiscount, GoodsPrice, KindView, Land, LevelEvent, LevelGoodsView, LevelOrder,
    LevelPrice, LevelRules, Pay, Specialist,
};

const SECOND_SHOP: (i32, i32) = (37 * 256, 36 * 256);

/// Each costs 4, and the first of each kind 2.
fn first_price(mut rules: Rules) -> Rules {
    rules.chains.as_mut().unwrap().first_price = Some(FirstPrice {
        metal: 2,
        kinds: vec!["sulphur_drill".into(), "powder_workshop".into()],
    });
    rules
}

fn kind(sim: &Sim, name: &str) -> KindView {
    let kinds = sim.snapshot().buildings.unwrap().kinds;
    kinds.into_iter().find(|kind| kind.kind == name).unwrap()
}

/// The metal of one more now, and of every later one if that is more.
fn price(sim: &Sim, name: &str) -> (u32, Option<u32>) {
    let view = kind(sim, name);
    (view.price.metal, view.usual_metal)
}

fn refunds(sim: &Sim) -> Vec<u32> {
    let placed = sim.snapshot().buildings.unwrap().placed;
    placed.iter().map(|building| building.refund).collect()
}

fn remove(sim: &mut Sim, building: u32) -> Vec<EventKind> {
    give(
        sim,
        Order::Buildings(BuildingOrder::RemoveBuilding { building }),
    )
}

fn saved(sim: &Sim) -> String {
    sim.save("test", Land::Flat)
}

#[test]
fn only_the_first_of_each_kind_is_cheaper() {
    let mut sim = rich(first_price(chain_rules()));
    let metal = sim.snapshot().metal;
    for name in ["sulphur_drill", "powder_workshop"] {
        assert_eq!(price(&sim, name), (2, Some(4)));
    }
    give(&mut sim, place("powder_workshop", SHOP));
    assert_eq!(sim.snapshot().metal, metal - 2);
    assert_eq!(price(&sim, "powder_workshop"), (4, None));
    assert_eq!(price(&sim, "sulphur_drill"), (2, Some(4)), "one of each");
    give(&mut sim, place("powder_workshop", SECOND_SHOP));
    assert_eq!(sim.snapshot().metal, metal - 6);
    // Half of what was paid for each.
    assert_eq!(refunds(&sim), [1, 2]);

    let (loaded, _) = Sim::load(&saved(&sim)).unwrap();
    assert_eq!(loaded, sim);
}

#[test]
fn the_next_one_costs_the_usual_price_if_the_first_is_gone() {
    let mut sim = rich(first_price(chain_rules()));
    give(&mut sim, place("powder_workshop", SHOP));
    let metal = sim.snapshot().metal;
    assert!(matches!(
        remove(&mut sim, 1)[0],
        EventKind::Buildings(BuildingEvent::BuildingRemoved { metal: 1, .. })
    ));
    assert_eq!(price(&sim, "powder_workshop"), (4, None));
    let (mut sim, _) = Sim::load(&saved(&sim)).unwrap();
    give(&mut sim, place("powder_workshop", SHOP));
    assert_eq!(sim.snapshot().metal, metal + 1 - 4);
    assert_eq!(refunds(&sim), [2]);
}

#[test]
fn metal_for_the_first_price_is_enough_once() {
    let mut rules = chain_rules();
    for kind in &mut rules.chains.as_mut().unwrap().kinds {
        kind.building.price.metal = 1_000;
    }
    let refuses = |sim: &mut Sim| {
        let spot = sim.building_spot("powder_workshop", SHOP.0, SHOP.1);
        assert_eq!(
            spot.unwrap().refused,
            Some(RefusedReason::NotEnoughMetal),
            "the preview"
        );
        let events = give(sim, place("powder_workshop", SHOP));
        assert_eq!(events, refused(RefusedReason::NotEnoughMetal));
    };
    refuses(&mut rich(rules.clone()));
    let mut sim = rich(first_price(rules));
    give(&mut sim, place("powder_workshop", SECOND_SHOP));
    assert_eq!(refunds(&sim), [1]);
    refuses(&mut sim);
}

#[test]
fn a_blueprint_counts_the_first_price_once() {
    let price = |rules: Rules| {
        let sim = rich(rules);
        let line = blueprints::whole_line();
        let here = ((DRILL.0 + SHOP.0) / 2, DRILL.1);
        sim.blueprint_spot(&line, here.0, here.1).unwrap().metal
    };
    let usual = blueprints::blueprint_rules();
    assert_eq!(price(first_price(usual.clone())), price(usual) - 4);
}

#[test]
fn a_first_price_that_makes_no_sense_is_refused() {
    let wrong = |change: fn(&mut FirstPrice)| {
        let mut rules = first_price(chain_rules());
        change(rules.chains.as_mut().unwrap().first_price.as_mut().unwrap());
        Sim::new(1, rules, Region::flat()).err().unwrap()
    };
    assert!(wrong(|first| first.metal = 5).contains("metal of first_price"));
    assert!(wrong(|first| first.metal = 0).contains("metal of first_price"));
    assert!(wrong(|first| first.kinds.push("shed".into())).contains("no shed"));
    assert!(wrong(|first| first.kinds.push("sulphur_drill".into())).contains("twice"));
}

/// A level costs 35, or 10 with 3 powder, and the next one 30, or 5 with powder, and 5 rare metal.
fn with_levels(mut rules: Rules, discount: bool) -> Rules {
    let text = content("levels").replacen("\"on\": false,", "", 1);
    let mut levels: LevelRules = serde_json::from_str(&text).unwrap();
    assert_eq!(levels.goods_discount, None, "off with the shipped numbers");
    levels.prices = vec![
        LevelPrice {
            metal: 35,
            rare_metal: 0,
        },
        LevelPrice {
            metal: 30,
            rare_metal: 5,
        },
    ];
    levels.goods_discount = discount.then(|| GoodsDiscount {
        goods: "powder".into(),
        count: 3,
        metal: 25,
    });
    rules.levels = Some(levels);
    rules
}

fn buy(sim: &mut Sim, pay: Pay) -> Vec<EventKind> {
    let specialist = Specialist::Builder;
    give(sim, Order::Levels(LevelOrder::BuyLevel { specialist, pay }))
}

fn powder(sim: &Sim) -> u32 {
    chains(sim).pad[0].count
}

/// Long enough for some powder.
fn with_powder(rules: Rules) -> Sim {
    let mut sim = whole_line(rules);
    while powder(&sim) < 3 {
        assert!(sim.step() < WARNING_AT, "still calm");
        run(&mut sim, 1);
    }
    sim
}

#[test]
fn powder_takes_the_place_of_some_of_the_metal_of_a_level() {
    let mut sim = with_powder(with_levels(chain_rules(), true));
    let before = sim.snapshot();
    let next = before.levels.unwrap().next.unwrap();
    assert_eq!((next.metal_cost, next.rare_metal_cost), (35, 0));
    let with_goods = LevelGoodsView {
        metal_cost: 10,
        goods: "powder".into(),
        goods_cost: 3,
    };
    assert_eq!(next.with_goods, Some(with_goods));
    assert!((10..35).contains(&before.metal), "{}", before.metal);
    let no_metal = refused(RefusedReason::NotEnoughMetal);
    assert_eq!(buy(&mut sim, Pay::Metal), no_metal);

    let events = buy(&mut sim, Pay::Goods);
    let paid = GoodsPrice {
        goods: "powder".into(),
        count: 3,
    };
    let EventKind::Levels(LevelEvent::LevelBought {
        level: 2,
        metal: 10,
        rare_metal: 0,
        goods,
        ..
    }) = &events[0]
    else {
        panic!("{events:?}");
    };
    assert_eq!(goods.as_ref(), Some(&paid));
    assert_eq!((powder(&sim), sim.snapshot().metal), (0, before.metal - 10));

    // The rare metal of the next level stays as it is.
    let next = sim.snapshot().levels.unwrap().next.unwrap();
    assert_eq!(next.rare_metal_cost, 5);
    let (loaded, _) = Sim::load(&saved(&sim)).unwrap();
    assert_eq!(loaded, sim);
}

#[test]
fn nothing_is_taken_for_a_level_that_cannot_be_paid() {
    let mut sim = with_powder(with_levels(chain_rules(), true));
    buy(&mut sim, Pay::Goods);
    let metal = sim.snapshot().metal;
    while sim.snapshot().metal >= 10 && powder(&sim) < 3 {
        run(&mut sim, 1);
    }
    let have = powder(&sim);
    let why = if metal < 10 {
        RefusedReason::NotEnoughMetal
    } else {
        RefusedReason::NotEnoughRareMetal
    };
    assert_eq!(buy(&mut sim, Pay::Goods), refused(why));
    assert_eq!((powder(&sim), sim.snapshot().metal), (have, metal));

    // And too little powder takes no metal.
    let mut sim = whole_line(with_levels(chain_rules(), true));
    let metal = sim.snapshot().metal;
    let no_powder = refused(RefusedReason::NotEnoughGoods);
    assert_eq!(buy(&mut sim, Pay::Goods), no_powder);
    assert_eq!(sim.snapshot().metal, metal);
}

#[test]
fn powder_pays_for_no_level_while_that_is_off() {
    let mut sim = with_powder(with_levels(chain_rules(), false));
    let snapshot = serde_json::to_string(&sim.snapshot().levels).unwrap();
    assert!(!snapshot.contains("goods"), "{snapshot}");
    assert_eq!(
        buy(&mut sim, Pay::Goods),
        refused(RefusedReason::WrongGoods)
    );
    assert!(!saved(&sim).contains("discount"));
}

#[test]
fn a_discount_that_makes_no_sense_is_refused() {
    let wrong = |change: fn(&mut Rules)| {
        let mut rules = with_levels(chain_rules(), true);
        change(&mut rules);
        Sim::new(1, rules, Region::flat()).err().unwrap()
    };
    fn discount(rules: &mut Rules) -> &mut GoodsDiscount {
        let levels = rules.levels.as_mut().unwrap();
        levels.goods_discount.as_mut().unwrap()
    }
    assert!(wrong(|rules| discount(rules).metal = 31).contains("goods_discount"));
    assert!(wrong(|rules| discount(rules).count = 21).contains("goods_discount"));
    assert!(wrong(|rules| discount(rules).goods = "tea".into()).contains("tea"));
    assert!(wrong(|rules| rules.chains = None).contains("chains.json"));
}

/// The commands of a player from before this rule have no `pay`, and still mean metal.
#[test]
fn a_level_is_paid_in_metal_unless_the_player_says_otherwise() {
    let text = r#"{"step":1,"type":"buy_level","specialist":"builder"}"#;
    let command: Command = serde_json::from_str(text).unwrap();
    let Order::Levels(LevelOrder::BuyLevel { pay, .. }) = command.order else {
        panic!("{command:?}");
    };
    assert_eq!(pay, Pay::Metal);
    assert_eq!(serde_json::to_string(&command).unwrap(), text);
}

/// Each is switched off in the game's own files, and a switch of its own turns it on.
#[test]
fn all_three_ship_switched_off() {
    let shipped = shipped_rules();
    assert_eq!(shipped.chains.unwrap().first_price, None);
    assert_eq!(shipped.supply_orders, None);
    assert_eq!(shipped.levels.unwrap().goods_discount, None);
    let on = |file: &str| {
        Rules::from_files(|name| match name {
            _ if name == file => shipped_content(name).replace("\"on\": false", "\"on\": true"),
            _ => shipped_content(name),
        })
        .unwrap()
    };
    let first = on("chains").chains.unwrap().first_price.unwrap();
    assert_eq!((first.metal, first.kinds.len()), (20, 2));
    let discount = on("levels").levels.unwrap().goods_discount.unwrap();
    assert_eq!((discount.count, discount.metal), (15, 45));
    let orders = on("supply_orders").supply_orders.unwrap();
    assert_eq!((orders.count, orders.metal, orders.first_fall), (15, 60, 2));
    let only_orders = on("supply_orders");
    assert_eq!(only_orders.chains.unwrap().first_price, None);
    assert_eq!(only_orders.levels.unwrap().goods_discount, None);
}

#[test]
fn a_line_with_the_first_price_works_like_any_other() {
    let mut sim = rich(first_price(chain_rules()));
    for order in [
        place("sulphur_drill", DRILL),
        place("powder_workshop", SHOP),
        lay(1, Some(2)),
        lay(2, None),
    ] {
        give(&mut sim, order);
    }
    while powder(&sim) == 0 {
        assert!(sim.step() < WARNING_AT);
        run(&mut sim, 1);
    }
}
