//! Roads, which are off in the shipped rules.

use super::shapes::shipped_with;
use super::upgrades::{fit, free_upgrades};
use super::*;
use crate::fall_loop::content;

const ROADS: RoadRules = RoadRules {
    metal_per_tile: 2,
    speed_percent: 200,
    cut_radius_per_size: 128,
    repair_metal_per_tile: 1,
};

/// The middle of the tile that the pad stands on, on flat land.
pub const PAD: i32 = 32 * 256 + 128;

pub fn with_roads(mut rules: Rules) -> Rules {
    rules.crews.walk_around = true;
    rules.crews.gather_per_second = 40;
    rules.roads = Some(ROADS);
    rules
}

/// Flat land, and enough metal for any road here.
pub fn rich(rules: Rules) -> Sim {
    let mut sim = sim_with(1, with_roads(rules));
    let piles: Vec<u32> = sim.snapshot().piles.iter().map(|pile| pile.id).collect();
    for (crew, pile) in (1..=3).zip(piles) {
        give(&mut sim, Order::Gather { crew, pile });
    }
    run(&mut sim, 700);
    assert!(sim.snapshot().metal >= 80);
    for crew in 1..=3 {
        give(&mut sim, Order::ShelterCrew { crew });
    }
    run(&mut sim, 700);
    assert!(sim.snapshot().crews.iter().all(|crew| crew.x == PAD));
    sim
}

pub fn lay(x: i32, y: i32, to_x: i32, to_y: i32) -> Order {
    Order::Roads(RoadOrder::LayRoad {
        x,
        y,
        to_x,
        to_y,
        bend_x: None,
        bend_y: None,
    })
}

fn mend(crew: u32, x: i32, y: i32) -> Order {
    Order::Roads(RoadOrder::RepairRoad { crew, x, y })
}

pub fn refused(reason: RefusedReason) -> [EventKind; 1] {
    [EventKind::OrderRefused { reason }]
}

pub fn steps_to_arrive(sim: &mut Sim) -> usize {
    let arrived = |event: &EventKind| matches!(event, EventKind::CrewArrived { .. });
    1 + (0..5000)
        .position(|_| kinds(sim.advance()).iter().any(arrived))
        .expect("the crew arrives")
}

fn open_and_cut(sim: &Sim) -> (usize, usize) {
    let roads = sim.snapshot().roads.unwrap();
    (roads.open.len(), roads.cut.len())
}

#[test]
fn roads_ship_switched_off() {
    assert!(content("roads").contains("\"on\": false"));
    let mut sim = sim(1);
    assert_eq!(sim.snapshot().roads, None);
    assert_eq!(sim.road_plan((PAD, PAD), (0, 0), None), None);
    let answer = give(&mut sim, lay(PAD, PAD, 0, 0));
    assert_eq!(answer, refused(RefusedReason::NotUnderstood));
}

/// The shipped file is thrown away while it is off, so this checks it as if it were on.
#[test]
fn the_shipped_file_is_good_when_switched_on() {
    let on = |walk_around: &str| {
        Rules::from_files(|name| match name {
            "roads" => content(name).replace("\"on\": false", "\"on\": true"),
            "crews" => content(name).replacen('{', walk_around, 1),
            _ => content(name),
        })
    };
    assert_eq!(on("{\"walk_around\": true,").unwrap().roads, Some(ROADS));
    let error = on("{").unwrap_err();
    assert!(error.starts_with("roads.json: roads need walk_around"));
}

#[test]
fn laying_a_road_pays_for_its_new_tiles_only() {
    let mut sim = rich(rules());
    let before = sim.snapshot().metal;
    let end = PAD + 10 * 256;
    let plan = sim.road_plan((PAD, PAD), (end, PAD), None).unwrap();
    // Eight, because the pad reaches over the tile it stands on and two more.
    let tiles: Vec<usize> = (35..=42).map(|x| 32 * 64 + x).collect();
    let expected = RoadPlan {
        tiles: tiles.clone(),
        metal: 16,
        refused: None,
    };
    assert_eq!(plan, expected);

    let laid = EventKind::Roads(RoadEvent::RoadLaid {
        x: PAD,
        y: PAD,
        to_x: end,
        to_y: PAD,
        tiles: tiles.clone(),
        metal: 16,
    });
    assert_eq!(give(&mut sim, lay(PAD, PAD, end, PAD)), [laid]);
    assert_eq!(sim.snapshot().metal, before - 16);
    assert_eq!(sim.snapshot().roads.unwrap().open, tiles);

    let longer = sim.road_plan((PAD, PAD), (end + 512, PAD), None).unwrap();
    assert_eq!((longer.tiles.len(), longer.metal), (2, 4));
    let again = give(&mut sim, lay(PAD, PAD, end, PAD));
    assert_eq!(again, refused(RefusedReason::NothingToLay));
}

#[test]
fn a_road_goes_through_its_bend() {
    let mut sim = rich(rules());
    let (end, side) = (PAD + 10 * 256, PAD + 5 * 256);
    let bend = Some((PAD + 5 * 256, side));
    let plan = sim.road_plan((PAD, PAD), (end, PAD), bend).unwrap();
    assert_eq!(plan.refused, None);
    assert!(
        plan.tiles
            .contains(&((side / 256 * 64 + PAD / 256 + 5) as usize))
    );
    let order = |bend_x, bend_y| {
        Order::Roads(RoadOrder::LayRoad {
            x: PAD,
            y: PAD,
            to_x: end,
            to_y: PAD,
            bend_x,
            bend_y,
        })
    };
    let half = give(&mut sim, order(None, Some(side)));
    assert_eq!(half, refused(RefusedReason::NotUnderstood));
    let outside = give(&mut sim, order(Some(-1), Some(side)));
    assert_eq!(outside, refused(RefusedReason::OutsideMap));
    let laid = give(&mut sim, order(Some(PAD + 5 * 256), Some(side)));
    assert!(
        matches!(&laid[..], [EventKind::Roads(RoadEvent::RoadLaid { tiles, .. })] if *tiles == plan.tiles)
    );
}

/// The plan must say the same as the order, and a refusal must change nothing.
#[test]
fn a_bad_road_is_refused_with_the_reason() {
    let mut poor = sim_with(1, with_roads(rules()));
    for (x, to_x, reason) in [
        (PAD, PAD + 2560, RefusedReason::NotEnoughMetal),
        (PAD, PAD + 256, RefusedReason::NothingToLay),
        (PAD, MAP_SIZE, RefusedReason::OutsideMap),
        (-1, PAD, RefusedReason::OutsideMap),
        (i32::MIN, i32::MAX, RefusedReason::OutsideMap),
    ] {
        let state = poor.checksum();
        let plan = poor.road_plan((x, PAD), (to_x, PAD), None).unwrap();
        assert_eq!(plan.refused, Some(reason));
        assert_eq!(give(&mut poor, lay(x, PAD, to_x, PAD)), refused(reason));
        assert_eq!(poor.checksum(), state);
    }
    let answer = give(&mut poor, mend(1, 100, 100));
    assert_eq!(answer, refused(RefusedReason::NoSuchRoad));
}

#[test]
fn a_road_goes_round_what_a_crew_goes_round() {
    // The land and places of `ways.rs`.
    let rules = with_roads(rules());
    let region = Region::generate(2, RegionPos { x: 0, y: 0 });
    let sim = Sim::new(2, rules, region).unwrap();
    let pad = sim.snapshot().pad;
    let round = sim.road_plan((pad.x, pad.y), (7296, 7808), None).unwrap();
    assert!(round.tiles.len() > 20, "{}", round.tiles.len());
    let ledge = sim.road_plan((pad.x, pad.y), (10112, 9600), None).unwrap();
    assert_eq!(ledge.refused, Some(RefusedReason::NoWayThere));
}

/// A road of one tile takes no step, so finding a way alone would allow this.
#[test]
fn no_road_lies_on_molten_slag() {
    let planet = Planet::new(3, PlanetSize::Small);
    let molten = |ground: &Ground| *ground == Ground::MoltenSlag;
    let (tile, region) = (planet.size().regions())
        .find_map(|id| {
            let region = planet.region(id)?;
            Some((region.ground().iter().position(molten)? as i32, region))
        })
        .expect("a planet has molten slag");
    let sim = Sim::new(3, with_roads(rules()), region).unwrap();
    let at = (tile % 64 * 256, tile / 64 * 256);
    let plan = sim.road_plan(at, at, None).unwrap();
    assert_eq!(plan.refused, Some(RefusedReason::MoltenSlag));
    assert!(plan.tiles.is_empty());
}

#[test]
fn a_crew_is_twice_as_fast_on_a_road() {
    let far = PAD + 20 * 256;
    let mut on_foot = rich(rules());
    let mut by_road = rich(rules());
    give(&mut by_road, lay(PAD, PAD, far, PAD));
    give(&mut on_foot, move_crew(1, far, PAD));
    give(&mut by_road, move_crew(1, far, PAD));
    // 20 tiles at 1.5 a second. The first three are the pad and the step off it.
    assert_eq!(steps_to_arrive(&mut on_foot), 134);
    assert_eq!(steps_to_arrive(&mut by_road), 77);
}

/// The frame is 1.5 times as fast everywhere, and a frame fitted on the way counts from there.
#[test]
fn a_suit_is_faster_on_a_road_too() {
    let far = PAD + 20 * 256;
    let steps = |parts_before: bool| {
        let mut sim = rich(free_upgrades(rules()));
        give(&mut sim, lay(PAD, PAD, far, PAD));
        let fit_both = |sim: &mut Sim| {
            for part in ["padded_suit", "runner_frame"] {
                fit(sim, part, 1);
            }
        };
        if parts_before {
            fit_both(&mut sim);
        }
        give(&mut sim, move_crew(1, far, PAD));
        if !parts_before {
            fit_both(&mut sim);
        }
        steps_to_arrive(&mut sim)
    };
    let (before, on_the_way) = (steps(true), steps(false));
    assert!((51..=53).contains(&before), "{before}");
    assert!(on_the_way.abs_diff(before) <= 1, "{on_the_way}");
}

/// The road is a little out of the way, so it is used only for a long walk.
#[test]
fn a_crew_uses_a_road_only_where_it_saves_time() {
    let mut sim = rich(rules());
    let side = PAD + 3 * 256;
    give(&mut sim, lay(PAD, side, PAD + 20 * 256, side));
    give(&mut sim, move_crew(1, PAD + 20 * 256, PAD));
    give(&mut sim, move_crew(2, PAD + 4 * 256, PAD));
    let crews = sim.snapshot().crews;
    assert!(crews[0].route.iter().any(|corner| corner.y == side));
    assert_eq!(crews[1].route.len(), 1);
}

#[test]
fn a_crew_already_walking_takes_a_new_road() {
    let far = PAD + 20 * 256;
    let mut sim = rich(rules());
    give(&mut sim, move_crew(1, far, PAD));
    run(&mut sim, 20);
    let before = sim.snapshot().crews.swap_remove(0);
    give(&mut sim, lay(PAD, PAD, far, PAD));
    let after = sim.snapshot().crews.swap_remove(0);
    assert_eq!((before.x, before.y), (after.x, after.y));
    // 17 tiles are left.
    assert_eq!(steps_to_arrive(&mut sim), 57);
}

/// A road covered in slag of a size that is known, at the end of its first fall.
fn road_after_a_fall(shield_radius: i32) -> Sim {
    let mut all = rules();
    all.falls.largest_size = 1;
    all.falls.first_zones = 40;
    all.falls.first_slag = 40;
    all.falls.extra_zones = 1;
    all.falls.extra_slag = 1;
    all.falls.near_pad_percent = 100;
    all.falls.blast_radius_per_size = 0;
    all.shields.radius = shield_radius;
    all.shields.health = 10_000;
    all.shields.damage_per_size = 1;
    let mut sim = rich(all);
    for (x, y) in [(-10, 0), (10, 0), (0, -10), (0, 10)] {
        let (to_x, to_y) = (PAD + x * 256, PAD + y * 256);
        give(&mut sim, lay(PAD, PAD, to_x, to_y));
    }
    run(&mut sim, SALVAGE_AT - 1400);
    sim
}

#[test]
fn slag_that_lands_on_a_road_cuts_it_and_a_shield_prevents_that() {
    let sim = road_after_a_fall(0);
    let (open, cut) = open_and_cut(&sim);
    assert_eq!(open + cut, 32);
    assert!(cut > 0);
    assert_eq!(open_and_cut(&road_after_a_fall(MAP_SIZE)), (32, 0));
}

#[test]
fn one_order_mends_a_gap_and_pays_for_each_tile() {
    let mut sim = road_after_a_fall(0);
    let before = sim.snapshot();
    let roads = before.roads.unwrap();
    let place = |tile: usize| ((tile % 64) as i32 * 256, (tile / 64) as i32 * 256);
    let (x, y) = place(roads.open[0]);
    let nothing = refused(RefusedReason::NothingToRepair);
    assert_eq!(give(&mut sim, mend(1, x, y)), nothing);

    let (x, y) = place(roads.cut[0]);
    give(&mut sim, mend(1, x, y));
    assert_eq!(sim.snapshot().crews[0].task, TaskKind::RepairRoad);
    let mut mended = 0;
    let mut last = (x + 128, y + 128);
    let finished = (0..2000).any(|_| {
        kinds(sim.advance()).into_iter().any(|event| match event {
            EventKind::Roads(RoadEvent::RoadRepaired { x, y, metal: 1, .. }) => {
                // One piece of this size cuts tiles at most a tile's width apart.
                let (dx, dy) = (x - last.0, y - last.1);
                assert!(dx * dx + dy * dy <= 256 * 256, "{last:?} to {x} {y}");
                last = (x, y);
                mended += 1;
                false
            }
            EventKind::CrewFinished { crew, reason, .. } => {
                assert_eq!((crew, reason), (1, FinishedReason::Repaired));
                true
            }
            _ => false,
        })
    });
    assert!(finished && mended > 0);
    let after = sim.snapshot();
    assert_eq!(after.metal, before.metal - mended);
    let cut = after.roads.unwrap().cut;
    assert_eq!(cut.len(), roads.cut.len() - mended as usize);
    assert!(!cut.is_empty(), "there is another gap further off");
    // Only cuts that one piece of this size could not have made together are left.
    let crew = &after.crews[0];
    for (x, y) in cut.into_iter().map(place) {
        let (dx, dy) = (x + 128 - crew.x, y + 128 - crew.y);
        assert!(dx * dx + dy * dy > 256 * 256, "{x} {y}");
    }
}

/// With kinds of fall, a piece can be larger than those of an ordinary fall, and so can its gap.
#[test]
fn one_order_mends_the_whole_gap_of_a_hammer() {
    let mut all = with_roads(rules());
    all.falls.largest_size = 1;
    all.falls.first_slag = all.falls.first_zones;
    all.falls.extra_slag = all.falls.extra_zones;
    all.pad.health = 10_000;
    all.shields.start.clear();
    all.shapes = shipped_with("shapes").shapes;
    all.shapes.as_mut().unwrap().kinds = vec![slagfall_sim::FallKind::Hammer];
    // A piece of size 1 would leave no two tiles so close that one order mends both.
    all.roads.as_mut().unwrap().cut_radius_per_size = 100;
    let mut gaps = 0;
    for seed in 0..40 {
        let mut sim = sim_with(seed, all.clone());
        give(&mut sim, Order::Gather { crew: 1, pile: 1 });
        run(&mut sim, 1400);
        for (x, y) in [(-10, 0), (10, 0), (0, -10), (0, 10)] {
            give(&mut sim, lay(PAD, PAD, PAD + x * 256, PAD + y * 256));
        }
        run(&mut sim, CYCLE + SALVAGE_AT - 1400);
        let cut = sim.snapshot().roads.unwrap().cut;
        let Some(two) = cut.windows(2).find(|two| two[1] == two[0] + 1) else {
            continue;
        };
        let (x, y) = ((two[0] % 64) as i32 * 256, (two[0] / 64) as i32 * 256);
        give(&mut sim, move_crew(1, x, y));
        give(&mut sim, mend(1, x, y));
        run(&mut sim, 550);
        let left = sim.snapshot().roads.unwrap().cut;
        if left.contains(&two[0]) {
            // The crew is down, or has no metal.
            continue;
        }
        assert!(!left.contains(&two[1]), "seed {seed}");
        gaps += 1;
    }
    assert!(gaps > 0);
}

#[test]
fn a_cut_road_is_walked_at_the_usual_speed_and_never_blocks() {
    let mut rules = rules();
    // One piece is enough to cut every road.
    rules.falls.blast_radius_per_size = 0;
    rules.shields.radius = 0;
    let mut with_cut = with_roads(rules);
    with_cut.roads = Some(RoadRules {
        cut_radius_per_size: MAP_SIZE,
        ..ROADS
    });
    let mut sim = sim_with(1, with_cut);
    let pile = sim.snapshot().piles[0].id;
    give(&mut sim, Order::Gather { crew: 1, pile });
    run(&mut sim, 700);
    give(&mut sim, Order::ShelterCrew { crew: 1 });
    run(&mut sim, 700);
    let far = PAD + 15 * 256;
    give(&mut sim, lay(PAD, PAD, far, PAD));
    run(&mut sim, SALVAGE_AT - 1400);
    assert_eq!(open_and_cut(&sim).0, 0);
    give(&mut sim, move_crew(1, far, PAD));
    assert_eq!(steps_to_arrive(&mut sim), 100);
}
