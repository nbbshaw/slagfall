use slagfall_sim::{
    BeltRoute, Blueprint, BlueprintBelt, BlueprintBuilding, BlueprintOrder, BlueprintRules,
    BuildingSpot, Land,
};

use super::chains::{chain_rules, place, rich, whole_line_on};
use super::*;
use crate::shipped::content;

/// The middle between the drill and the workshop of `whole_line_on`.
const HERE: (i32, i32) = (39 * 256, 31 * 256);

fn blueprint_rules() -> Rules {
    let mut rules = chain_rules();
    let text = content("blueprints").replace("\"on\": false,", "");
    rules.blueprints = Some(serde_json::from_str(&text).unwrap());
    rules
}

fn part(kind: &str, x: i32, y: i32) -> BlueprintBuilding {
    let kind = kind.into();
    BlueprintBuilding { kind, x, y }
}

fn belt(from: u32, to: Option<u32>) -> BlueprintBelt {
    BlueprintBelt { from, to }
}

/// A drill, a workshop, and both belts to the pad.
fn whole_line() -> Blueprint {
    Blueprint {
        buildings: vec![
            part("sulphur_drill", 512, 0),
            part("powder_workshop", -512, 0),
        ],
        belts: vec![belt(0, Some(1)), belt(1, None)],
    }
}

fn put(blueprint: &Blueprint, (x, y): (i32, i32)) -> Order {
    let blueprint = blueprint.clone();
    Order::Blueprints(BlueprintOrder::PlaceBlueprint { x, y, blueprint })
}

/// Checks that the order is refused as the preview says, and that nothing changes.
fn refuses(sim: &mut Sim, blueprint: &Blueprint, at: (i32, i32), reason: RefusedReason) {
    let spot = sim.blueprint_spot(blueprint, at.0, at.1).unwrap();
    assert_eq!(spot.refused, Some(reason));
    let before = sim.clone();
    let events = give(sim, put(blueprint, at));
    assert_eq!(events, [EventKind::OrderRefused { reason }]);
    assert_eq!(*sim, before);
}

#[test]
fn blueprints_ship_switched_off() {
    assert!(content("blueprints").contains("\"on\": false"));
    assert_eq!(shipped_rules().blueprints, None);
    let mut sim = rich(chain_rules());
    let reason = RefusedReason::SwitchedOff;
    let events = give(&mut sim, put(&whole_line(), HERE));
    assert_eq!(events, [EventKind::OrderRefused { reason }]);
    assert_eq!(sim.blueprint_spot(&whole_line(), HERE.0, HERE.1), None);
    let sim = whole_line_on(1, chain_rules());
    assert_eq!(sim.blueprint_of(&[1, 2]), None);
}

#[test]
fn a_blueprint_does_the_same_as_its_parts_one_by_one() {
    let mut one_by_one = whole_line_on(1, blueprint_rules());
    let mut at_once = rich(blueprint_rules());
    // It goes on whole tiles.
    let near = (HERE.0 + 100, HERE.1 - 100);
    let events = give(&mut at_once, put(&whole_line(), near));
    assert_eq!(at_once, one_by_one);
    assert_eq!(events.len(), 4);
    assert!(matches!(
        events[3],
        EventKind::Chains(ChainEvent::BeltLaid { belt: 2, .. })
    ));
    for _ in 0..3000 {
        assert_eq!(at_once.advance(), one_by_one.advance());
    }
    assert_eq!(at_once, one_by_one);
    assert!(at_once.snapshot().chains.unwrap().pad[0].count > 0);
}

#[test]
fn the_preview_shows_where_everything_goes_and_the_price() {
    let mut sim = rich(blueprint_rules());
    let before = sim.clone();
    let spot = sim.blueprint_spot(&whole_line(), HERE.0, HERE.1).unwrap();
    assert_eq!(sim, before);
    assert_eq!(spot.refused, None);
    let metal = sim.snapshot().metal;
    give(&mut sim, put(&whole_line(), HERE));
    let after = sim.snapshot();
    assert_eq!(metal - after.metal, spot.metal);
    assert_eq!(
        before.snapshot().rare_metal - after.rare_metal,
        spot.rare_metal
    );
    let mut parts = rich(blueprint_rules());
    for building in &whole_line().buildings {
        let at = (HERE.0 + building.x, HERE.1 + building.y);
        give(&mut parts, place(&building.kind, at));
    }
    let alone = [(1, Some(2)), (2, None)].map(|(from, to)| parts.belt_route(from, to, None));
    assert_eq!(alone.map(Option::unwrap).as_slice(), spot.belts);
    let placed = after.buildings.unwrap().placed;
    let places = placed.iter().map(|building| (building.x, building.y));
    let shown = spot.buildings.iter().map(|spot| (spot.x, spot.y));
    assert_eq!(shown.collect::<Vec<_>>(), places.collect::<Vec<_>>());
    for (belt, route) in after.chains.unwrap().belts.iter().zip(&spot.belts) {
        assert_eq!((&belt.route, belt.tiles), (&route.route, route.tiles));
    }
}

#[test]
fn it_is_all_or_nothing_for_the_whole_price() {
    let rules = blueprint_rules();
    let sim = rich(rules.clone());
    let price = sim
        .blueprint_spot(&whole_line(), HERE.0, HERE.1)
        .unwrap()
        .metal;
    // Two buildings for 4 each, and a belt or more.
    assert!(price > 9, "{price}");
    // Exactly enough is enough. With one less, all the parts but one could be paid for.
    let mut rules = rules;
    let have = rich(rules.clone()).snapshot().metal;
    let kinds = &mut rules.chains.as_mut().unwrap().kinds;
    kinds[0].building.price.metal += have - price;
    let mut sim = rich(rules.clone());
    give(&mut sim, put(&whole_line(), HERE));
    assert_eq!(sim.snapshot().metal, 0);
    assert_eq!(sim.snapshot().buildings.unwrap().placed.len(), 2);
    rules.chains.as_mut().unwrap().kinds[0].building.price.metal += 1;
    let reason = RefusedReason::NotEnoughMetal;
    refuses(&mut rich(rules), &whole_line(), HERE, reason);
}

#[test]
fn one_part_that_does_not_fit_stops_them_all() {
    let mut sim = rich(blueprint_rules());
    // Nothing to dig there. The workshop fits, and the preview still shows it.
    let away = (HERE.0, HERE.1 + 10 * 256);
    refuses(&mut sim, &whole_line(), away, RefusedReason::NoDeposit);
    let spot = sim.blueprint_spot(&whole_line(), away.0, away.1).unwrap();
    let fits = |spot: &BuildingSpot| spot.refused.is_none();
    assert_eq!(
        spot.buildings.iter().map(fits).collect::<Vec<_>>(),
        [false, true]
    );
    let reasons = spot.belts.iter().map(|belt: &BeltRoute| belt.refused);
    let missing = Some(RefusedReason::NoSuchBuilding);
    assert_eq!(reasons.collect::<Vec<_>>(), [missing, None]);

    // Two parts in the same place.
    let mut twice = whole_line();
    twice.buildings.push(part("powder_workshop", -512, 0));
    refuses(&mut sim, &twice, HERE, RefusedReason::TileTaken);

    let mut unknown = whole_line();
    unknown.buildings[1].kind = "castle".into();
    refuses(&mut sim, &unknown, HERE, RefusedReason::NoSuchKind);

    // Sulphur does not go to the pad.
    let mut wrong = whole_line();
    wrong.belts[0].to = None;
    refuses(&mut sim, &wrong, HERE, RefusedReason::WrongGoods);

    for far in [(i32::MIN, i32::MAX), (i32::MAX, i32::MIN)] {
        refuses(&mut sim, &whole_line(), far, RefusedReason::OutsideMap);
    }
}

#[test]
fn belts_wait_for_the_calm_but_buildings_do_not() {
    let mut sim = rich(blueprint_rules());
    while sim.snapshot().phase != Phase::Fall {
        sim.advance();
    }
    refuses(&mut sim, &whole_line(), HERE, RefusedReason::NotNow);
    let mut without = whole_line();
    without.belts.clear();
    let events = give(&mut sim, put(&without, HERE));
    assert!(matches!(
        events[0],
        EventKind::Buildings(BuildingEvent::BuildingPlaced { .. })
    ));
}

#[test]
fn a_blueprint_that_makes_no_sense_is_not_understood() {
    let mut rules = blueprint_rules();
    rules.blueprints = Some(BlueprintRules { most_parts: 4 });
    let mut sim = rich(rules);
    let mut too_many = whole_line();
    too_many.buildings.push(part("powder_workshop", 0, 2000));
    let mut empty = whole_line();
    empty.buildings.clear();
    empty.belts.clear();
    let mut from_nowhere = whole_line();
    from_nowhere.belts[0].from = 2;
    let mut to_nowhere = whole_line();
    to_nowhere.belts[0].to = Some(u32::MAX);
    let reason = RefusedReason::NotUnderstood;
    for bad in [too_many, empty, from_nowhere, to_nowhere] {
        assert_eq!(sim.blueprint_spot(&bad, HERE.0, HERE.1), None);
        let events = give(&mut sim, put(&bad, HERE));
        assert_eq!(events, [EventKind::OrderRefused { reason }]);
    }
    assert!(sim.blueprint_spot(&whole_line(), HERE.0, HERE.1).is_some());
}

#[test]
fn what_stands_can_be_copied() {
    let mut sim = whole_line_on(1, blueprint_rules());
    assert_eq!(sim.blueprint_of(&[2, 1, 2]), Some(whole_line()));
    // Belts to what was left out are left out too.
    let drill = sim.blueprint_of(&[1]).unwrap();
    assert_eq!(drill.buildings.len(), 1);
    assert!(drill.belts.is_empty());
    assert_eq!(sim.blueprint_of(&[2]).unwrap().belts, [belt(0, None)]);
    assert_eq!(sim.blueprint_of(&[]), None);
    assert_eq!(sim.blueprint_of(&[1, 9]), None);

    // Taken down and placed again, it stands where it stood.
    let copy = sim.blueprint_of(&[1, 2]).unwrap();
    let places = |sim: &Sim| -> Vec<_> {
        let placed = sim.snapshot().buildings.unwrap().placed;
        placed
            .iter()
            .map(|building| (building.x, building.y))
            .collect()
    };
    let before = places(&sim);
    for building in [1, 2] {
        give(
            &mut sim,
            Order::Buildings(BuildingOrder::RemoveBuilding { building }),
        );
    }
    let events = give(&mut sim, put(&copy, HERE));
    assert_eq!(events.len(), 4, "{events:?}");
    assert_eq!(places(&sim), before);
}

#[test]
fn a_preview_of_a_run_that_is_over_says_so() {
    let mut sim = rich(blueprint_rules());
    while sim.outcome().is_none() {
        sim.advance();
    }
    refuses(&mut sim, &whole_line(), HERE, RefusedReason::RunOver);
}

#[test]
fn a_saved_run_keeps_its_blueprint_rules() {
    let sim = whole_line_on(1, blueprint_rules());
    let (loaded, _) = Sim::load(&sim.save("test", Land::Flat)).unwrap();
    assert_eq!(loaded, sim);
}
