use super::*;
use crate::fall_loop::content;

/// The middle of the pad, which stands on tile 32, 32 of flat land.
const PAD: i32 = 32 * 256 + 128;
/// Outside the starting shield and clear of the pad.
pub(super) const FAR: i32 = PAD + 2560;

fn kind(name: &str, width: i32, depth: i32) -> BuildingKind {
    BuildingKind {
        name: name.into(),
        width,
        depth,
        price: Price {
            metal: 1,
            rare_metal: 0,
        },
        build_seconds: 5,
        health: 100,
        damage_per_size: 10,
    }
}

pub(super) fn with_buildings(mut rules: Rules) -> Rules {
    rules.buildings = Some(BuildingRules {
        refund_percent: 50,
        steepest: 192,
        kinds: vec![kind("shed", 1, 1), kind("hall", 3, 2)],
    });
    rules
}

/// Crew 1 has gathered 40 metal. Everything else is as at the start.
fn rich(rules: Rules) -> Sim {
    let mut rules = with_buildings(rules);
    rules.crews.speed_per_second = MAP_SIZE;
    rules.crews.gather_per_second = 40;
    let mut sim = sim_with(1, rules);
    give(&mut sim, Order::Gather { crew: 1, pile: 1 });
    while sim.snapshot().metal < 40 {
        sim.advance();
    }
    sim
}

pub(super) fn place(kind: &str, x: i32, y: i32) -> Order {
    Order::Buildings(BuildingOrder::PlaceBuilding {
        kind: kind.into(),
        x,
        y,
    })
}

fn remove(building: u32) -> Order {
    Order::Buildings(BuildingOrder::RemoveBuilding { building })
}

fn repair(crew: u32, building: u32) -> Order {
    Order::Buildings(BuildingOrder::RepairBuilding { crew, building })
}

fn refused(reason: RefusedReason) -> Vec<EventKind> {
    vec![EventKind::OrderRefused { reason }]
}

#[test]
fn buildings_ship_switched_off() {
    assert!(content("buildings").contains("\"on\": false"));
    let mut sim = sim(1);
    assert_eq!(sim.snapshot().buildings, None);
    assert_eq!(sim.building_spot("shed", FAR, FAR), None);
    let no_kind = refused(RefusedReason::NoSuchKind);
    assert_eq!(give(&mut sim, place("shed", FAR, FAR)), no_kind);
    let no_building = refused(RefusedReason::NoSuchBuilding);
    assert_eq!(give(&mut sim, remove(1)), no_building);
    assert_eq!(give(&mut sim, repair(1, 1)), no_building);
}

/// The shipped file is thrown away while it is off, so this checks it as if it were on.
#[test]
fn the_shipped_file_is_good_when_switched_on() {
    let rules = Rules::from_files(|name| match name {
        "buildings" => content(name).replace("\"on\": false", "\"on\": true"),
        _ => content(name),
    });
    assert!(rules.unwrap().buildings.is_some());
}

#[test]
fn a_building_goes_on_the_nearest_whole_tiles() {
    let sim = rich(rules());
    let spot = |kind: &str, x, y| {
        let spot = sim.building_spot(kind, x, y).unwrap();
        (spot.tile_x, spot.tile_y, spot.x, spot.y)
    };
    // One tile wide: the tile under the finger.
    assert_eq!(spot("shed", 10 * 256, 11 * 256 - 1), (10, 10, 2688, 2688));
    assert_eq!(spot("shed", 11 * 256 - 1, 10 * 256), (10, 10, 2688, 2688));
    // Three wide keeps that tile in the middle. Two deep takes the nearer neighbour.
    assert_eq!(spot("hall", 2688, 2570), (9, 9, 2688, 2560));
    assert_eq!(spot("hall", 2688, 2800), (9, 10, 2688, 2816));
}

#[test]
fn placing_pays_at_once_and_is_ready_later() {
    let mut sim = rich(rules());
    let ready_at_step = sim.step() + 50;
    let placed = EventKind::Buildings(BuildingEvent::BuildingPlaced {
        building: 1,
        kind: "shed".into(),
        x: FAR,
        y: FAR,
        ready_at_step,
    });
    assert_eq!(give(&mut sim, place("shed", FAR + 9, FAR - 9)), [placed]);
    assert_eq!(sim.snapshot().metal, 39);
    let ready = EventKind::Buildings(BuildingEvent::BuildingReady {
        building: 1,
        x: FAR,
        y: FAR,
    });
    let events = run(&mut sim, 60);
    let mut found = events.iter().filter(|event| event.kind == ready);
    assert_eq!(found.next().unwrap().step, ready_at_step);
    assert_eq!(found.next(), None);
}

/// The spot must say the same as the order, and a refusal must change nothing.
#[test]
fn a_bad_place_is_refused_with_the_reason() {
    let mut sim = rich(rules());
    give(&mut sim, place("hall", FAR, FAR));
    for (kind, x, y, reason) in [
        ("shed", -1, FAR, RefusedReason::OutsideMap),
        ("shed", i32::MAX, i32::MIN, RefusedReason::OutsideMap),
        // The middle is on the map, but the west side is not.
        ("hall", 0, FAR, RefusedReason::OutsideMap),
        ("hall", MAP_SIZE - 1, FAR, RefusedReason::OutsideMap),
        ("shed", FAR + 256, FAR, RefusedReason::TileTaken),
        ("shed", PAD, PAD, RefusedReason::TileTaken),
        ("shed", PAD + 512, PAD, RefusedReason::TileTaken),
    ] {
        let before = sim.checksum();
        let spot = sim.building_spot(kind, x, y).unwrap();
        assert_eq!(spot.refused, Some(reason), "{kind} at {x}, {y}");
        assert_eq!(give(&mut sim, place(kind, x, y)), refused(reason));
        assert_eq!(before, sim.checksum());
    }
    for (kind, x, y) in [("shed", FAR + 512, FAR), ("shed", PAD + 768, PAD)] {
        assert_eq!(sim.building_spot(kind, x, y).unwrap().refused, None);
        assert_eq!(give(&mut sim, place(kind, x, y)).len(), 1);
    }
}

#[test]
fn a_player_who_cannot_pay_is_told_what_is_missing() {
    let mut rules = with_buildings(rules());
    let poor = sim_with(1, rules.clone()).building_spot("shed", FAR, FAR);
    assert_eq!(poor.unwrap().refused, Some(RefusedReason::NotEnoughMetal));
    rules.crews.speed_per_second = MAP_SIZE;
    rules.crews.gather_per_second = 40;
    rules.buildings.as_mut().unwrap().kinds[0].price.rare_metal = 1;
    let mut sim = sim_with(1, rules);
    give(&mut sim, Order::Gather { crew: 1, pile: 1 });
    run(&mut sim, 40);
    assert_eq!(sim.snapshot().metal, 40);
    let no_rare = refused(RefusedReason::NotEnoughRareMetal);
    assert_eq!(give(&mut sim, place("shed", FAR, FAR)), no_rare);
}

#[test]
fn steep_or_molten_ground_carries_nothing() {
    let steepness = |region: &Region, spot: &slagfall_sim::BuildingSpot| {
        let tiles = (spot.tile_y..spot.tile_y + spot.depth)
            .flat_map(|y| (spot.tile_x..spot.tile_x + spot.width).map(move |x| y * 64 + x));
        let heights: Vec<i16> = tiles.map(|at| region.heights()[at as usize]).collect();
        i32::from(*heights.iter().max().unwrap()) - i32::from(*heights.iter().min().unwrap())
    };
    let region = Region::generate(3, RegionPos { x: 0, y: 0 });
    let sim = Sim::new(3, with_buildings(rules()), region.clone()).unwrap();
    let (mut good, mut bad) = (0, 0);
    for index in 0..64 * 64 {
        let (x, y) = (index % 64 * 256 + 128, index / 64 * 256 + 128);
        let spot = sim.building_spot("hall", x, y).unwrap();
        match spot.refused {
            Some(RefusedReason::TooSteep) => {
                assert!(steepness(&region, &spot) > 192);
                bad += 1;
            }
            // Nobody has any metal yet, which comes after the ground.
            Some(RefusedReason::NotEnoughMetal) => {
                assert!(steepness(&region, &spot) <= 192);
                good += 1;
            }
            _ => {}
        }
    }
    assert!(good > 100 && bad > 100, "{good} good, {bad} bad");
}

#[test]
fn slag_breaks_a_building_and_a_crew_repairs_it() {
    let mut rules = rules_where_slag_hits_everything();
    rules.shields.start.clear();
    rules.pad.health = 10_000;
    rules.crews.damage_per_size = 0;
    rules.crews.repair_per_second = 50;
    rules.crews.repair_metal_per_second = 1;
    let mut sim = rich(rules);
    give(&mut sim, place("shed", FAR, FAR));
    let whole = refused(RefusedReason::NothingToRepair);
    assert_eq!(give(&mut sim, repair(1, 1)), whole);

    let mut health = 100;
    let steps = SALVAGE_AT - sim.step();
    for event in run(&mut sim, steps) {
        if let EventKind::Buildings(BuildingEvent::BuildingDamaged {
            size,
            damage,
            health: left,
            cover,
            shield,
            ..
        }) = event.kind
        {
            assert_eq!((damage, left), (size * 10, health - size * 10));
            assert_eq!((cover, shield), (Cover::None, None));
            health = left;
        }
    }
    // The first fall weighs 8.
    assert_eq!(health, 20);
    let metal = sim.snapshot().metal;
    give(&mut sim, repair(2, 1));
    let events = kinds(run(&mut sim, 40));
    let repairs: Vec<u32> = events
        .iter()
        .filter_map(|event| match event {
            EventKind::Buildings(BuildingEvent::BuildingRepaired { health, .. }) => Some(*health),
            _ => None,
        })
        .collect();
    assert_eq!(repairs, [70, 100]);
    assert_eq!(sim.snapshot().metal, metal - 2);
    assert!(events.iter().any(|event| matches!(
        event,
        EventKind::CrewFinished {
            crew: 2,
            reason: FinishedReason::Repaired,
            ..
        }
    )));
}

#[test]
fn a_shield_over_the_middle_saves_a_building() {
    let mut rules = rules_where_slag_hits_everything();
    rules.shields.damage_per_size = 0;
    rules.shields.radius = 2560;
    // Slag that comes down on the shield itself burns up and has no blast.
    rules.falls.near_pad_percent = 0;
    let mut sim = rich(rules);
    // One is exactly at the edge of the shield, and the other a tile further.
    give(&mut sim, place("shed", PAD + 2560, PAD));
    give(&mut sim, place("shed", PAD + 2816, PAD));
    let (mut saved, mut hurt) = (0, 0);
    let steps = SALVAGE_AT - sim.step();
    for event in run(&mut sim, steps) {
        match event.kind {
            EventKind::Buildings(BuildingEvent::BuildingSaved {
                building, shield, ..
            }) => {
                assert_eq!((building, shield), (1, 1));
                saved += 1;
            }
            EventKind::Buildings(BuildingEvent::BuildingDamaged { building, .. }) => {
                assert_eq!(building, 2);
                hurt += 1;
            }
            _ => {}
        }
    }
    assert!(saved > 0 && saved == hurt, "{saved} saved, {hurt} hurt");
}

#[test]
fn removing_gives_back_metal_but_never_rare_metal() {
    let mut rules = rules_where_slag_hits_everything();
    rules.shields.start.clear();
    rules.pad.health = 10_000;
    rules.crews.damage_per_size = 0;
    rules.crews.repair_per_second = 1;
    let mut rules = with_buildings(rules);
    rules.crews.speed_per_second = MAP_SIZE;
    rules.crews.gather_per_second = 40;
    let kind = &mut rules.buildings.as_mut().unwrap().kinds[0];
    kind.price.metal = 20;
    let mut sim = sim_with(1, rules);
    give(&mut sim, Order::Gather { crew: 1, pile: 1 });
    run(&mut sim, 40);
    let removed = |building, metal| {
        EventKind::Buildings(BuildingEvent::BuildingRemoved {
            building,
            x: FAR,
            y: FAR,
            metal,
        })
    };
    // Unharmed: half the price.
    give(&mut sim, place("shed", FAR, FAR));
    assert_eq!(give(&mut sim, remove(1)), [removed(1, 10)]);
    assert_eq!(sim.snapshot().metal, 30);
    // Its id is not used again. With 20 of 100 health left it gives a fifth of that.
    give(&mut sim, place("shed", FAR, FAR));
    let steps = SALVAGE_AT - sim.step();
    run(&mut sim, steps);
    give(&mut sim, repair(2, 2));
    let events = give(&mut sim, remove(2));
    assert_eq!(events[0], removed(2, 2));
    // The crew on its way there is told to stop, and nothing is left behind.
    assert!(matches!(
        events[1],
        EventKind::CrewFinished {
            crew: 2,
            reason: FinishedReason::BuildingRemoved,
            ..
        }
    ));
    assert_eq!(events.len(), 2);
    assert_eq!(sim.snapshot().rare_metal, 0);
    assert!(sim.snapshot().buildings.unwrap().placed.is_empty());
    assert_eq!(
        give(&mut sim, remove(2)),
        refused(RefusedReason::NoSuchBuilding)
    );
}

#[test]
fn rare_metal_spent_on_a_building_is_gone() {
    let named = |(name, _): &&(&str, &str)| *name == "buildings.json";
    let (_, text) = RECORDINGS.iter().find(named).unwrap();
    let recording = Replay::from_json(text).unwrap();
    let mut late = None;
    // The last step before the end of the run, when taking everything down would tempt a player.
    let see = |sim: &Sim, _: &[Event]| {
        if sim.step() == recording.steps - 1 {
            late = Some(sim.clone());
        }
    };
    recording.watch(see).unwrap();
    let mut sim = late.unwrap();
    let before = sim.snapshot();
    let hall = before.buildings.unwrap().placed.pop().unwrap();
    assert_eq!(hall.kind, "long_hall");
    assert_eq!(give(&mut sim, remove(hall.id)).len(), 1);
    assert_eq!(sim.snapshot().rare_metal, before.rare_metal);
}

#[test]
fn bad_numbers_are_named() {
    let try_with = |change: fn(&mut BuildingRules)| {
        let mut rules = with_buildings(rules());
        change(rules.buildings.as_mut().unwrap());
        Sim::new(1, rules, Region::flat()).unwrap_err()
    };
    for (error, named) in [
        (try_with(|all| all.refund_percent = 101), "refund_percent"),
        (try_with(|all| all.steepest = -1), "steepest"),
        (try_with(|all| all.kinds[1].width = 0), "hall: width"),
        (try_with(|all| all.kinds[0].price.metal = 0), "price metal"),
        (try_with(|all| all.kinds[0].health = 0), "shed: health"),
        (try_with(|all| all.kinds[0].name = "A b".into()), "name"),
        (try_with(|all| all.kinds[0].name = "hall".into()), "twice"),
    ] {
        assert!(error.starts_with("buildings.json: "), "{error}");
        assert!(error.contains(named), "{error}");
    }
}

#[test]
fn nothing_stands_on_molten_slag() {
    let tiles = (0..6).flat_map(|face| [(face, 0, 0), (face, 0, 1), (face, 1, 0), (face, 1, 1)]);
    let places = tiles.map(|(face, x, y)| RegionId { face, x, y });
    let mut seas = (1..20).flat_map(|seed| {
        let planet = Planet::new(seed, PlanetSize::Small);
        let sea = move |&id: &RegionId| planet.kind(id) == Some(RegionKind::SlagSea);
        places.clone().filter(sea).map(move |id| (seed, id))
    });
    let (seed, id) = seas.next().unwrap();
    let region = Planet::new(seed, PlanetSize::Small).region(id).unwrap();
    let sim = Sim::new(3, with_buildings(rules()), region.clone()).unwrap();
    let mut molten = 0;
    for (index, ground) in (0..).zip(region.ground()) {
        if *ground == Ground::MoltenSlag {
            let (x, y) = (index % 64 * 256 + 128, index / 64 * 256 + 128);
            let spot = sim.building_spot("shed", x, y).unwrap();
            assert_eq!(spot.refused, Some(RefusedReason::MoltenSlag));
            molten += 1;
        }
    }
    assert!(molten > 100);
}

/// The second calm, with every crew down. A shed costs 1 rare metal.
pub(super) fn all_down_in_calm(rules: Rules, treatment_cost: u32) -> Sim {
    let mut rules = with_buildings(rules);
    rules.shields.start.clear();
    rules.pad.health = 10_000;
    rules.crews.treatment_cost = treatment_cost;
    rules.buildings.as_mut().unwrap().kinds[0].price.rare_metal = 1;
    let mut sim = sim_with(1, rules);
    give(&mut sim, Order::ShelterCrew { crew: 1 });
    run(&mut sim, SALVAGE_AT);
    let pile = sim.snapshot().piles.pop().unwrap().id;
    give(&mut sim, Order::Gather { crew: 1, pile });
    run(&mut sim, 2 * CYCLE - SALVAGE_AT);
    sim
}

/// The last crew comes back free if the player spends what a treatment would have cost.
#[test]
fn a_building_never_leaves_the_player_without_a_way_out() {
    let second_calm = |cost| all_down_in_calm(rules_where_slag_hits_everything(), cost);
    let held = second_calm(10_000).snapshot().rare_metal;
    let mut sim = second_calm(held);
    assert!(sim.snapshot().crews.iter().all(|crew| crew.health == 0));
    let events = give(&mut sim, place("shed", FAR, FAR));
    let free = |event: &EventKind| {
        matches!(
            event,
            EventKind::CrewRecovered {
                crew: 1,
                rare_metal_paid: 0,
                ..
            }
        )
    };
    assert!(events.iter().any(free), "{events:?}");
}

#[test]
fn a_blast_that_reaches_only_the_edge_does_harm() {
    let (mut edge, mut missed) = (0, 0);
    for seed in 0..12 {
        let mut rules = rules();
        rules.shields.start.clear();
        rules.pad.health = 10_000;
        rules.crews.speed_per_second = MAP_SIZE;
        rules.crews.gather_per_second = 40;
        rules.falls.near_pad_percent = 100;
        let blast_per_size = rules.falls.blast_radius_per_size;
        let mut rules = with_buildings(rules);
        rules.buildings.as_mut().unwrap().kinds[1].health = 1000;
        let mut sim = sim_with(seed, rules);
        give(&mut sim, Order::Gather { crew: 1, pile: 1 });
        run(&mut sim, 40);
        assert_eq!(give(&mut sim, place("hall", PAD + 1280, PAD)).len(), 1);
        let hall = sim.snapshot().buildings.unwrap().placed.remove(0);
        let away = |at: i32, tile: i32, length: i32| {
            i64::from(at - at.clamp(tile * 256, (tile + length) * 256 - 1))
        };
        let steps = SALVAGE_AT - sim.step();
        let events = kinds(run(&mut sim, steps));
        let hurt_by = |zone: u32| {
            events.iter().any(|event| {
                matches!(event, EventKind::Buildings(BuildingEvent::BuildingDamaged {
                    zone: by, ..
                }) if *by == zone)
            })
        };
        for event in &events {
            let EventKind::SlagLanded {
                zone, x, y, size, ..
            } = *event
            else {
                continue;
            };
            let blast = i64::from(size as i32 * blast_per_size).pow(2);
            let nearest = away(x, hall.tile_x, 3).pow(2) + away(y, hall.tile_y, 2).pow(2);
            let middle = i64::from(x - hall.x).pow(2) + i64::from(y - hall.y).pow(2);
            assert_eq!(hurt_by(zone), nearest <= blast, "seed {seed}: {event:?}");
            edge += u32::from(nearest <= blast && middle > blast);
            missed += u32::from(nearest > blast);
        }
    }
    assert!(
        edge > 0 && missed > 0,
        "{edge} at the edge, {missed} missed"
    );
}

#[test]
fn a_broken_building_takes_no_more_harm_and_is_never_ready() {
    let mut rules = rules_where_slag_hits_everything();
    rules.shields.start.clear();
    rules.pad.health = 10_000;
    rules.crews.damage_per_size = 0;
    // The first hit breaks it, long before it is finished.
    let mut rules = with_buildings(rules);
    let shed = &mut rules.buildings.as_mut().unwrap().kinds[0];
    (shed.health, shed.build_seconds) = (1, 60);
    rules.crews.speed_per_second = MAP_SIZE;
    rules.crews.gather_per_second = 40;
    let mut sim = sim_with(1, rules);
    give(&mut sim, Order::Gather { crew: 1, pile: 1 });
    run(&mut sim, FALL_AT - 1);
    give(&mut sim, place("shed", FAR, FAR));
    let steps = 2 * CYCLE - sim.step();
    let events = kinds(run(&mut sim, steps));
    let breaks = events.iter().filter(|event| {
        matches!(
            event,
            EventKind::Buildings(BuildingEvent::BuildingDamaged { health: 0, .. })
        )
    });
    assert_eq!(breaks.count(), 1);
    assert!(!events.iter().any(|event| {
        matches!(
            event,
            EventKind::Buildings(BuildingEvent::BuildingReady { .. })
        )
    }));
}

#[test]
fn nothing_can_be_built_after_the_run() {
    let mut rules = rules_where_slag_hits_everything();
    rules.shields.start.clear();
    rules.pad.health = 1;
    let mut sim = rich(rules);
    let steps = SALVAGE_AT - sim.step();
    run(&mut sim, steps);
    assert_eq!(sim.outcome(), Some(Outcome::PadLost));
    let spot = sim.building_spot("shed", FAR, FAR).unwrap();
    assert_eq!(spot.refused, Some(RefusedReason::RunOver));
}
