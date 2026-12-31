use slagfall_sim::{BeaconOrder, BeaconRules, GeneratorKind, PowerEvent, PowerRules, PowerView};

use super::buildings::{place, with_buildings};
use super::upgrades::{fit, free_upgrades};
use super::*;

/// Outside the pad.
const SPOT: i32 = 32 * 256 + 128 + 2560;

/// The outpost powers one shield, and this many stand from the start.
fn power_rules(mut rules: Rules, shields: usize) -> Rules {
    rules = with_buildings(rules);
    let mut building = rules.buildings.as_ref().unwrap().kinds[0].clone();
    building.name = "power_generator".into();
    rules.power = Some(PowerRules {
        outpost_powers: 1,
        short_damage_percent: 200,
        generators: vec![GeneratorKind {
            building,
            powers: 1,
        }],
    });
    rules.shields.start = vec![rules.shields.start[0].clone(); shields];
    rules.shields.metal_cost = 1;
    rules.shields.metal_cost_rise = 0;
    rules.shields.rare_metal_cost = 0;
    rules.shields.rare_metal_cost_rise = 0;
    rules.crews.speed_per_second = MAP_SIZE;
    rules.crews.gather_per_second = 40;
    rules
}

/// Crew 1 has gathered 40 metal.
fn rich(rules: Rules) -> Sim {
    let mut sim = sim_with(1, rules);
    give(&mut sim, Order::Gather { crew: 1, pile: 1 });
    while sim.snapshot().metal < 40 {
        sim.advance();
    }
    sim
}

fn power(sim: &Sim) -> PowerView {
    sim.snapshot().power.unwrap()
}

fn view(supply: u32, needed: u32) -> PowerView {
    PowerView {
        supply,
        needed,
        is_short: needed > supply,
        short_damage_percent: 200,
    }
}

fn told(events: &[Event]) -> Vec<(u32, PowerEvent)> {
    let only = events.iter().filter_map(|event| match &event.kind {
        EventKind::Power(kind) => Some((event.step, kind.clone())),
        _ => None,
    });
    only.collect()
}

fn short(supply: u32, needed: u32) -> PowerEvent {
    PowerEvent::PowerShort { supply, needed }
}

fn back(supply: u32, needed: u32) -> PowerEvent {
    PowerEvent::PowerBack { supply, needed }
}

#[test]
fn a_shield_too_many_is_short_until_a_generator_works() {
    let mut sim = rich(power_rules(rules(), 1));
    assert_eq!(power(&sim), view(1, 1));
    let built = give(&mut sim, Order::BuildShield { x: 7, y: 8 });
    // It is built all the same, and uses power while it is being set up.
    assert!(matches!(built[0], EventKind::ShieldPlaced { .. }));
    assert_eq!(built[1..], [EventKind::Power(short(1, 2))]);
    assert_eq!(power(&sim), view(1, 2));

    let step = sim.step();
    give(&mut sim, place("power_generator", SPOT, SPOT));
    assert_eq!(power(&sim), view(1, 2), "it is not finished yet");
    let events = run(&mut sim, 50);
    assert_eq!(told(&events), [(step + 50, back(2, 2))]);

    let gone = give(
        &mut sim,
        Order::Buildings(BuildingOrder::RemoveBuilding { building: 1 }),
    );
    assert_eq!(gone.last(), Some(&EventKind::Power(short(1, 2))));
}

#[test]
fn the_warning_says_again_that_power_is_short() {
    let mut sim = sim_with(1, power_rules(rules(), 2));
    // The player sees it in the first snapshot, so it is no news before the warning.
    assert!(power(&sim).is_short);
    let events = run(&mut sim, FALL_AT - 1);
    assert_eq!(told(&events), [(WARNING_AT, short(1, 2))]);

    let mut enough = sim_with(1, power_rules(rules(), 1));
    assert_eq!(told(&run(&mut enough, FALL_AT - 1)), []);
}

#[test]
fn every_shield_loses_twice_as_much_while_power_is_short() {
    // One piece of size 1 comes down on one of the shields.
    let lost = |shields: usize, blast: bool| {
        let mut rules = power_rules(rules_with_small_slag(1), shields);
        rules.shields.health = 1000;
        if blast {
            // Every blast reaches the pad from outside the shields.
            rules.shields.blast_damage_per_size = Some(15);
            rules.shields.radius = rules.pad.radius / 2;
        }
        let mut sim = sim_with(1, rules);
        let shown = sim.snapshot().damage_per_size;
        run(&mut sim, SALVAGE_AT);
        let after = sim.snapshot();
        let health: u32 = after.shields.iter().map(|shield| shield.health).sum();
        let shown = if blast {
            shown.shield_by_blast
        } else {
            shown.shield
        };
        (shields as u32 * 1000 - health, shown)
    };
    assert_eq!(lost(1, false), (35, 35));
    assert_eq!(lost(2, false), (70, 70));
    assert_eq!(lost(1, true), (15, 15));
    assert_eq!(lost(2, true), (30, 30));
}

/// A part keeps its share, and what the snapshot says of it is what the slag then costs.
#[test]
fn a_part_helps_while_power_is_short_too() {
    for (shields, usual) in [(1, 17), (2, 34)] {
        let mut rules = free_upgrades(power_rules(rules_with_small_slag(1), shields));
        rules.shields.radius = MAP_SIZE;
        rules.shields.health = 1000;
        let mut sim = sim_with(1, rules);
        fit(&mut sim, "tuned_dome", 1);
        fit(&mut sim, "braced_dome", 1);
        let parts = sim.snapshot().upgrades.unwrap().parts;
        let part = parts.iter().find(|part| part.upgrade == "braced_dome");
        assert_eq!(part.unwrap().damage_per_size, usual);
        run(&mut sim, SALVAGE_AT);
        assert_eq!(sim.snapshot().shields[0].health, 1000 - usual);
    }
}

/// The preview counts the power that a broken shield leaves for the others.
#[test]
fn the_beacon_knows_that_power_is_short() {
    let hurts_pad = |shields: usize, blast: u32, part: Option<&str>| {
        let mut rules = free_upgrades(power_rules(rules_with_small_slag(1), shields));
        rules.beacon = Some(BeaconRules {
            metal_cost: 1,
            reach: MAP_SIZE,
            hold: 5,
        });
        rules.shields.blast_damage_per_size = Some(blast);
        // Holds against the largest slag only while there is enough power.
        rules.shields.health = 50;
        rules.pad.health = 10_000;
        let mut sim = rich(rules);
        for part in part.iter().flat_map(|part| ["tuned_dome", part]) {
            fit(&mut sim, part, 1);
        }
        let steps = WARNING_AT - sim.step();
        run(&mut sim, steps);
        let spot = sim.beacon_spot(SPOT, SPOT).unwrap();
        assert_eq!(spot.call.takes.len(), 1);
        give(
            &mut sim,
            Order::Beacon(BeaconOrder::PlaceBeacon { x: SPOT, y: SPOT }),
        );
        let steps = SALVAGE_AT - sim.step();
        let events = run(&mut sim, steps);
        let hurt = events
            .iter()
            .any(|event| matches!(event.kind, EventKind::PadDamaged { .. }));
        assert_eq!(
            spot.call.would_hurt_pad, hurt,
            "{shields}, {blast}, {part:?}"
        );
        hurt
    };
    assert!(!hurts_pad(1, 10, None), "it holds");
    assert!(
        !hurts_pad(2, 35, None),
        "one breaks, and the other has enough power"
    );
    assert!(hurts_pad(2, 50, None), "neither holds");
    assert!(
        !hurts_pad(3, 35, None),
        "two break, and the third has enough power"
    );
    // Plain shields lose 70 while power is short, and one with a brace 34.
    assert!(hurts_pad(2, 50, Some("wide_dome")), "52 is too much");
    assert!(!hurts_pad(2, 50, Some("braced_dome")), "the brace holds");
}

#[test]
fn broken_shields_and_generators_do_not_count() {
    let mut rules = power_rules(rules_with_small_slag(1), 2);
    rules.shields.health = 1;
    let mut sim = sim_with(1, rules);
    let events = run(&mut sim, SALVAGE_AT);
    let said: Vec<PowerEvent> = told(&events).into_iter().map(|(_, event)| event).collect();
    assert_eq!(said, [short(1, 2), back(1, 1)]);

    let mut rules = power_rules(rules_with_small_slag(1), 2);
    rules.shields.radius = 1;
    rules.pad.health = 10_000;
    rules.crews.damage_per_size = 0;
    let generator = &mut rules.power.as_mut().unwrap().generators[0];
    generator.building.health = 1;
    let mut sim = rich(rules);
    give(&mut sim, place("power_generator", SPOT, SPOT));
    run(&mut sim, 50);
    assert_eq!(power(&sim), view(2, 2));
    let steps = SALVAGE_AT - sim.step();
    let events = run(&mut sim, steps);
    assert_eq!(told(&events).len(), 1);
    assert_eq!(told(&events)[0].1, short(1, 2));
}

#[test]
fn power_rules_that_cannot_work_are_refused() {
    let try_with = |change: fn(&mut Rules)| {
        let mut rules = power_rules(rules(), 1);
        change(&mut rules);
        Sim::new(1, rules, Region::flat()).map(|_| ()).unwrap_err()
    };
    fn all(rules: &mut Rules) -> &mut PowerRules {
        rules.power.as_mut().unwrap()
    }
    for (error, named) in [
        (try_with(|rules| rules.buildings = None), "buildings.json"),
        (
            try_with(|rules| all(rules).short_damage_percent = 99),
            "short_damage_percent",
        ),
        (
            try_with(|rules| all(rules).generators[0].powers = 0),
            "power_generator: powers",
        ),
        (
            try_with(|rules| all(rules).generators[0].building.health = 0),
            "power_generator: health",
        ),
        (
            try_with(|rules| all(rules).generators[0].building.name = "hall".into()),
            "twice",
        ),
    ] {
        assert!(error.starts_with("power.json: "), "{error}");
        assert!(error.contains(named), "{error}");
    }
}

/// `power.json` is off, so nothing else reads what is in it.
#[test]
fn the_shipped_power_can_be_switched_on() {
    let rules = Rules::from_files(|name| {
        let text = crate::shipped::content(name);
        match name {
            "buildings" | "chains" | "power" => text.replace("\"on\": false", "\"on\": true"),
            _ => text,
        }
    });
    let sim = sim_with(1, rules.unwrap());
    assert_eq!(power(&sim), view(2, 1));
    let kinds = sim.snapshot().buildings.unwrap().kinds;
    let generator = kinds.iter().find(|kind| kind.kind == "power_generator");
    assert_eq!(generator.unwrap().powers, 1);
}
