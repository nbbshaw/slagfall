//! Mines on the way of a wave. Slag does no harm here unless a test says so.

use super::chains::{chain_rules, chains, refused, whole_line};
use super::enemy_kinds::{calm_with, only};
use super::waves::{
    calm_behind_a_wall, on_show, rules_with_walls, rules_with_waves, until, waves, with_fog_of_war,
};
use super::*;
use slagfall_planet::RegionPos;
use slagfall_sim::{
    EnemyKind, FighterOrder, FighterRules, LevelOrder, LevelRules, MineEvent, MineOrder, MineRules,
    MinesView, Pay, ShieldStart, Specialist, WaveEvent,
};

fn shipped_mines() -> MineRules {
    let text = content("mines");
    assert!(text.contains("\"on\": false"));
    serde_json::from_str(&text.replace("\"on\": false,", "")).unwrap()
}

/// Mines that cost only powder, and wreck a marcher at once.
fn strong_mines() -> MineRules {
    MineRules {
        metal: 0,
        goods_each: 5,
        damage: 100,
        ..shipped_mines()
    }
}

/// Strong mines, but free, and crews that are anywhere at once.
fn free_mines() -> Rules {
    let mut rules = rules_with_waves();
    rules.mines = Some(MineRules {
        goods_each: 0,
        ..strong_mines()
    });
    rules.crews.speed_per_second = MAP_SIZE;
    rules
}

fn mine_rules(rules: &mut Rules) -> &mut MineRules {
    rules.mines.as_mut().unwrap()
}

/// Strong mines at 5 powder each, and a pad that is full of powder. No more comes, so
/// that the tests can count.
fn with_powder(change: fn(&mut Rules)) -> Sim {
    let mut rules = rules_with_waves();
    let goods = chain_rules();
    (rules.chains, rules.buildings) = (goods.chains, goods.buildings);
    rules.mines = Some(strong_mines());
    change(&mut rules);
    let mut sim = whole_line(rules);
    until(&mut sim, |now| now.fall == 2);
    assert_eq!(powder(&sim), 20);
    for building in [1, 2] {
        give(
            &mut sim,
            Order::Buildings(BuildingOrder::RemoveBuilding { building }),
        );
    }
    sim
}

fn powder(sim: &Sim) -> u32 {
    chains(sim).pad[0].count
}

fn sim_in_fall(rules: Rules, fall: u32) -> Sim {
    let mut sim = sim_with(1, rules);
    until(&mut sim, |now| now.fall == fall);
    sim
}

fn mines(sim: &Sim) -> MinesView {
    sim.snapshot().mines.expect("mines are on")
}

/// A place this far from the pad, on the last straight line of the way of the next wave.
fn on_the_way(sim: &Sim, from_pad: i32) -> (i32, i32) {
    let waves = waves(sim);
    let route = waves.here.or(waves.coming).unwrap().route;
    let (from, to) = (route[route.len() - 2], route[route.len() - 1]);
    let (dx, dy) = (f64::from(from.x - to.x), f64::from(from.y - to.y));
    let part = f64::from(from_pad) / dx.hypot(dy);
    let along = |to: i32, way: f64| to + (way * part) as i32;
    (along(to.x, dx), along(to.y, dy))
}

fn lay(crew: u32, (x, y): (i32, i32)) -> Order {
    Order::Mines(MineOrder::LayMine { crew, x, y })
}

fn dig_up(crew: u32, mine: u32) -> Order {
    Order::Mines(MineOrder::DigUpMine { crew, mine })
}

/// Crew 1 lays a mine, which takes it a bit more than the 3 seconds of work, and then shelters.
fn lay_at(sim: &mut Sim, from_pad: i32) -> u32 {
    let at = on_the_way(sim, from_pad);
    let answer = give(sim, lay(1, at));
    assert!(
        matches!(answer[0], EventKind::CrewOrdered { .. }),
        "{answer:?}"
    );
    let events = run(sim, 50);
    give(sim, Order::ShelterCrew { crew: 1 });
    match told(&events)[..] {
        [MineEvent::MineLaid { mine, .. }] => mine,
        ref other => panic!("{other:?}"),
    }
}

fn told(events: &[Event]) -> Vec<MineEvent> {
    let only = |event: &Event| match &event.kind {
        EventKind::Mines(said) => Some(said.clone()),
        _ => None,
    };
    events.iter().filter_map(only).collect()
}

/// What set off which mine, as the enemy or the zone.
fn set_off(events: &[Event]) -> Vec<(u32, Option<u32>, Option<u32>)> {
    let only = |event| match event {
        MineEvent::MineSetOff {
            mine, enemy, zone, ..
        } => Some((mine, enemy, zone)),
        _ => None,
    };
    told(events).into_iter().filter_map(only).collect()
}

/// The enemies that a mine wrecked, with the mine.
fn wrecked(events: &[Event]) -> Vec<(u32, u32)> {
    let only = |event: &Event| match event.kind {
        EventKind::Waves(WaveEvent::EnemyWrecked {
            enemy,
            mine: Some(mine),
            crew: None,
            zone: None,
            building: None,
            ..
        }) => Some((enemy, mine)),
        _ => None,
    };
    events.iter().filter_map(only).collect()
}

fn finished(events: &[Event]) -> Vec<(u32, FinishedReason)> {
    let only = |event: &Event| match event.kind {
        EventKind::CrewFinished { crew, reason, .. } => Some((crew, reason)),
        _ => None,
    };
    events.iter().filter_map(only).collect()
}

#[test]
fn mines_ship_switched_off() {
    shipped_mines();
    let mut sim = sim_in_fall(rules_with_waves(), 2);
    assert_eq!(sim.snapshot().mines, None);
    let off = refused(RefusedReason::SwitchedOff);
    let at = on_the_way(&sim, 2000);
    assert_eq!(give(&mut sim, lay(1, at)), off);
    assert_eq!(give(&mut sim, dig_up(1, 1)), off);
}

#[test]
fn numbers_that_make_no_sense_are_refused() {
    let error = |change: fn(&mut Rules)| {
        let mut rules = free_mines();
        rules.chains = chain_rules().chains;
        rules.buildings = chain_rules().buildings;
        mine_rules(&mut rules).goods_each = 5;
        change(&mut rules);
        Sim::new(1, rules, Region::flat()).err().unwrap_or_default()
    };
    assert_eq!(error(|_| {}), "");
    // With a price in metal, mines need no supply line.
    assert_eq!(
        error(|rules| {
            rules.chains = None;
            (mine_rules(rules).goods_each, mine_rules(rules).metal) = (0, 10);
        }),
        ""
    );
    for (change, named) in [
        (
            (|rules| rules.waves = None) as fn(&mut Rules),
            "waves.json must be on",
        ),
        (|rules| rules.chains = None, "chains.json must be on"),
        (
            |rules| mine_rules(rules).goods = "sulphur".into(),
            "the pad does not keep sulphur",
        ),
        (|rules| mine_rules(rules).goods_each = 21, "goods_each"),
        (|rules| mine_rules(rules).bury_seconds = 0, "bury_seconds"),
        (|rules| mine_rules(rules).most = 0, "most"),
        (|rules| mine_rules(rules).hurts_most = 0, "hurts_most"),
        (
            |rules| mine_rules(rules).trigger_distance = 3,
            "trigger_distance",
        ),
    ] {
        let error = error(change);
        assert!(error.starts_with("mines.json: "), "{error}");
        assert!(error.contains(named), "{error}");
    }
}

/// As a wave walks, its machines are a bit more than two tiles apart.
#[test]
fn the_first_machine_sets_it_off_and_two_are_wrecked() {
    let mut sim = sim_in_fall(free_mines(), 2);
    let mine = lay_at(&mut sim, 2000);
    let before = health_of_crews(&sim);
    let events = until(&mut sim, |now| now.mines.as_ref().unwrap().laid.is_empty());
    assert_eq!(set_off(&events), [(mine, Some(1), None)]);
    assert_eq!(wrecked(&events), [(1, mine), (2, mine)]);
    assert_eq!(health_of_crews(&sim), before);
}

#[test]
fn a_mine_goes_on_the_way_itself_and_costs_powder_once_it_lies_there() {
    let mut sim = with_powder(|_| {});
    let at = on_the_way(&sim, 2000);
    let answer = give(&mut sim, lay(1, (at.0 + 60, at.1 - 60)));
    let EventKind::CrewOrdered { task, x, y, .. } = answer[0] else {
        panic!("{answer:?}");
    };
    assert_eq!(task, TaskKind::LayMine);
    assert!((x - at.0).abs() < 90 && (y - at.1).abs() < 90);
    let arrived = until(&mut sim, |now| (now.crews[0].x, now.crews[0].y) == (x, y));
    assert!(told(&arrived).is_empty());
    assert!(told(&run(&mut sim, 29)).is_empty());
    assert_eq!(powder(&sim), 20);
    let events = run(&mut sim, 1);
    let laid = MineEvent::MineLaid {
        mine: 1,
        crew: 1,
        x,
        y,
        metal: 0,
        count: 5,
        ready: 1,
    };
    assert_eq!(told(&events), [laid]);
    assert_eq!(finished(&events), [(1, FinishedReason::MineLaid)]);
    assert_eq!(powder(&sim), 15);
    let [ref mine] = mines(&sim).laid[..] else {
        panic!("there is one");
    };
    assert_eq!((mine.id, mine.x, mine.y), (1, x, y));
}

/// A change to the shipped numbers must be meant.
#[test]
fn shipped_mines_cost_metal_and_powder_and_two_wreck_a_marcher() {
    let mut sim = with_powder(|rules| rules.mines = Some(shipped_mines()));
    let metal = sim.snapshot().metal;
    let (first, second) = (lay_at(&mut sim, 2000), lay_at(&mut sim, 1300));
    assert_eq!(metal - sim.snapshot().metal, 2 * 15);
    assert_eq!(powder(&sim), 20 - 2);
    let events = until(&mut sim, |now| now.mines.as_ref().unwrap().laid.is_empty());
    let set_off_by_first = [(first, Some(1), None), (second, Some(1), None)];
    assert_eq!(set_off(&events), set_off_by_first);
    assert_eq!(wrecked(&events), [(1, second), (2, second)]);
}

#[test]
fn a_price_in_metal_is_paid_and_given_back() {
    let mut rules = free_mines();
    mine_rules(&mut rules).metal = 10;
    let mut sim = sim_in_fall(rules, 2);
    let at = on_the_way(&sim, 2000);
    let poor = refused(RefusedReason::NotEnoughMetal);
    assert_eq!(give(&mut sim, lay(1, at)), poor);
    let pile = sim.snapshot().piles[0].id;
    give(&mut sim, Order::Gather { crew: 1, pile });
    until(&mut sim, |now| now.metal >= 10);
    give(&mut sim, Order::ShelterCrew { crew: 1 });
    let metal = sim.snapshot().metal;
    let mine = lay_at(&mut sim, 2000);
    assert_eq!(sim.snapshot().metal, metal - 10);
    give(&mut sim, dig_up(1, mine));
    run(&mut sim, 50);
    assert_eq!(sim.snapshot().metal, metal);
}

#[test]
fn a_bad_place_is_refused_and_named() {
    let mut early = sim_with(1, free_mines());
    let pad = early.snapshot().pad;
    let unknown = refused(RefusedReason::NoWaveAnnounced);
    assert_eq!(give(&mut early, lay(1, (pad.x, pad.y))), unknown);

    let mut sim = sim_in_fall(free_mines(), 2);
    let way = on_the_way(&sim, 2000);
    let opposite = (2 * pad.x - way.0, 2 * pad.y - way.1);
    for (at, reason) in [
        ((-1, 0), RefusedReason::OutsideMap),
        (opposite, RefusedReason::NotOnTheWay),
        (on_the_way(&sim, 600), RefusedReason::TooCloseToPad),
    ] {
        assert_eq!(give(&mut sim, lay(1, at)), refused(reason));
    }
    assert_eq!(
        give(&mut sim, dig_up(1, 1)),
        refused(RefusedReason::NoSuchMine)
    );
    lay_at(&mut sim, 2000);
    let taken = refused(RefusedReason::TileTaken);
    assert_eq!(give(&mut sim, lay(1, way)), taken);
}

/// Crews that are on their way to bury one count, or they would walk for nothing.
#[test]
fn there_are_never_more_than_the_rules_allow() {
    let mut sim = sim_in_fall(free_mines(), 2);
    assert_eq!(mines(&sim).most, 3);
    lay_at(&mut sim, 1500);
    for (crew, from_pad) in [(2, 2000), (3, 2500)] {
        let at = on_the_way(&sim, from_pad);
        assert!(matches!(
            give(&mut sim, lay(crew, at))[0],
            EventKind::CrewOrdered { .. }
        ));
    }
    let at = on_the_way(&sim, 3000);
    let many = refused(RefusedReason::TooManyMines);
    assert_eq!(give(&mut sim, lay(1, at)), many);
    // One of the two may still go elsewhere.
    assert_ne!(give(&mut sim, lay(3, at)), many);
    run(&mut sim, 50);
    assert_eq!(mines(&sim).laid.len(), 3);
    assert_eq!(give(&mut sim, lay(1, on_the_way(&early(), 2500))), many);
}

/// Only to ask where the way is.
fn early() -> Sim {
    sim_in_fall(free_mines(), 2)
}

#[test]
fn each_crew_needs_powder_of_its_own() {
    let mut sim = with_powder(|rules| mine_rules(rules).goods_each = 11);
    let (first, second) = (on_the_way(&sim, 2000), on_the_way(&sim, 3000));
    give(&mut sim, lay(1, first));
    let too_little = refused(RefusedReason::NotEnoughGoods);
    assert_eq!(give(&mut sim, lay(2, second)), too_little);
    run(&mut sim, 50);
    assert_eq!(powder(&sim), 9);
    assert_eq!(give(&mut sim, lay(2, second)), too_little);
}

#[test]
fn a_crew_stops_if_the_powder_goes_elsewhere() {
    let mut sim = with_powder(|rules| {
        let charges = content("charges").replace("\"on\": false,", "");
        rules.charges = Some(serde_json::from_str(&charges).unwrap());
        rules.charges.as_mut().unwrap().goods_each = 10;
        mine_rules(rules).goods_each = 11;
    });
    let at = on_the_way(&sim, 2000);
    give(&mut sim, lay(1, at));
    run(&mut sim, 20);
    give(
        &mut sim,
        Order::Charges(ChargeOrder::FetchCharge {
            crew: 2,
            building: None,
        }),
    );
    let events = run(&mut sim, 40);
    assert!(finished(&events).contains(&(1, FinishedReason::NoGoods)));
    assert!(mines(&sim).laid.is_empty());
}

#[test]
fn digging_one_up_gives_the_powder_back() {
    let mut sim = with_powder(|_| {});
    let mine = lay_at(&mut sim, 2000);
    assert_eq!(powder(&sim), 15);
    for crew in [1, 2] {
        give(&mut sim, dig_up(crew, mine));
    }
    let events = run(&mut sim, 50);
    assert!(
        matches!(
            told(&events)[..],
            [MineEvent::MineDugUp {
                mine: 1,
                count: 5,
                ..
            }]
        ),
        "{events:?}"
    );
    let reasons: Vec<_> = finished(&events).into_iter().map(|(_, why)| why).collect();
    assert_eq!(
        reasons,
        [FinishedReason::MineDugUp, FinishedReason::MineGone]
    );
    assert_eq!(powder(&sim), 20);
    assert!(mines(&sim).laid.is_empty());
}

/// Burying counts as building, so a builder takes half the 3 seconds and a gatherer twice as long.
#[test]
fn a_builder_buries_one_faster_and_a_gatherer_more_slowly() {
    let mut rules = free_mines();
    let levels = content("levels").replace("\"on\": false,", "");
    let mut levels: LevelRules = serde_json::from_str(&levels).unwrap();
    levels.goods_discount = None;
    for price in &mut levels.prices {
        (price.metal, price.rare_metal) = (0, 0);
    }
    rules.levels = Some(levels);
    let mut sim = sim_in_fall(rules, 2);
    let specialists = [Specialist::Builder, Specialist::Gatherer];
    for (specialist, steps, from_pad) in [(specialists[0], 15, 2000), (specialists[1], 60, 3000)] {
        give(
            &mut sim,
            Order::Levels(LevelOrder::BuyLevel {
                specialist,
                pay: Pay::Metal,
            }),
        );
        let crew = sim.snapshot().crews.last().unwrap().id;
        let at = on_the_way(&sim, from_pad);
        give(&mut sim, lay(crew, at));
        until(&mut sim, |now| {
            let crew = now.crews.last().unwrap();
            (crew.x, crew.y) == (crew.target_x, crew.target_y)
        });
        assert!(told(&run(&mut sim, steps - 1)).is_empty());
        assert_eq!(told(&run(&mut sim, 1)).len(), 1);
    }
}

/// Two in one blast: what the first wrecks can't set off the second, which waits for the next.
#[test]
fn a_mine_sets_off_no_other() {
    let mut sim = sim_in_fall(free_mines(), 2);
    let near = lay_at(&mut sim, 2000);
    let far = lay_at(&mut sim, 2300);
    let first = until(&mut sim, |now| now.mines.as_ref().unwrap().laid.len() == 1);
    assert_eq!(set_off(&first), [(far, Some(1), None)]);
    let events = until(&mut sim, |now| now.mines.as_ref().unwrap().laid.is_empty());
    assert_eq!(set_off(&events), [(near, Some(3), None)]);
}

/// Held up by a wall, the machines of a wave stand on one spot, and walk on together.
#[test]
fn a_mine_behind_a_wall_wrecks_only_three_of_the_stack() {
    let mut rules = rules_with_walls();
    rules.mines = free_mines().mines;
    rules.waves.as_mut().unwrap().first_count = 6;
    let (mut sim, side, _) = calm_behind_a_wall(rules, 0);
    let mine = lay_at(&mut sim, 700);
    let events = until(&mut sim, |now| now.mines.as_ref().unwrap().laid.is_empty());
    assert_eq!(sim.snapshot().walls.unwrap().sides[side as usize].health, 0);
    assert!(matches!(set_off(&events)[..], [(by, Some(_), None)] if by == mine));
    assert_eq!(wrecked(&events).len(), 3);
    let at = on_the_way(&sim, 700);
    let left = waves(&sim).enemies;
    assert_eq!(left.len(), 3);
    for one in left {
        let (dx, dy) = (f64::from(one.x - at.0), f64::from(one.y - at.1));
        assert!(dx.hypot(dy) < 600.0, "it was in the blast too");
    }
}

/// Two mines beside each other go off in one step, and the second hurts only what still stands.
#[test]
fn two_mines_wreck_six_that_a_fighter_held_up() {
    let mut rules = free_mines();
    rules.waves.as_mut().unwrap().first_count = 7;
    let fighters = content("fighters").replace("\"on\": false,", "");
    let mut fighters: FighterRules = serde_json::from_str(&fighters).unwrap();
    // It holds them up, and does nothing else.
    (
        fighters.at_start,
        fighters.health,
        fighters.damage_per_second,
    ) = (1, 10_000, 0);
    rules.fighters = Some(fighters);
    let mut sim = sim_in_fall(rules, 3);
    let tile = |(x, y): (i32, i32)| (x / 256, y / 256);
    let edge =
        (900..1200).find(|away| tile(on_the_way(&sim, *away)) != tile(on_the_way(&sim, away + 8)));
    let edge = edge.unwrap();
    let mines = [lay_at(&mut sim, edge), lay_at(&mut sim, edge + 8)];
    let send = |sim: &mut Sim, (x, y): (i32, i32)| {
        let fighters = vec![1];
        give(
            sim,
            Order::Fighters(FighterOrder::SendFighters { fighters, x, y }),
        );
    };
    let post = on_the_way(&sim, 2000);
    send(&mut sim, post);
    until(&mut sim, |now| {
        now.waves.as_ref().unwrap().enemies.len() == 7
    });
    let held = run(&mut sim, 200);
    assert!(set_off(&held).is_empty());
    let pad = sim.snapshot().pad;
    send(&mut sim, (MAP_SIZE - pad.x / 4, pad.y / 4));
    let events = until(&mut sim, |now| now.mines.as_ref().unwrap().laid.is_empty());
    let steps: Vec<u32> = (events.iter())
        .filter(|event| matches!(event.kind, EventKind::Mines(MineEvent::MineSetOff { .. })))
        .map(|event| event.step)
        .collect();
    assert_eq!(steps[0], steps[1]);
    let wrecked = wrecked(&events);
    for mine in mines {
        assert_eq!(wrecked.iter().filter(|(_, by)| *by == mine).count(), 3);
    }
    assert_eq!(waves(&sim).enemies.len(), 1);
}

/// It walks 52 in a step, and a mine catches what comes within 32. None may step over one,
/// wherever in its step the mine lies, and the second of a pair is still in the blast.
#[test]
fn a_climber_never_steps_over_a_mine() {
    for further in (0..52).step_by(4) {
        let mut rules = only(EnemyKind::Climber, |_| {});
        rules.mines = free_mines().mines;
        mine_rules(&mut rules).slag_reach = 0;
        rules.crews.speed_per_second = MAP_SIZE;
        // So that the climbers come first.
        rules.waves.as_mut().unwrap().marcher.speed_per_second = 10;
        let (mut sim, _) = calm_with(rules);
        let mine = lay_at(&mut sim, 2000 + further);
        let events = until(&mut sim, |now| now.mines.as_ref().unwrap().laid.is_empty());
        let kinds = events.iter().filter_map(|event| match event.kind {
            EventKind::Waves(WaveEvent::EnemyWrecked { kind, mine: by, .. }) => Some((kind, by)),
            _ => None,
        });
        let climber = (EnemyKind::Climber, Some(mine));
        assert_eq!(kinds.collect::<Vec<_>>(), [climber; 2], "{further}");
    }
}

/// A mine in a corner of the way, where the step of an enemy goes round it.
#[test]
fn nobody_cuts_a_corner_past_a_mine() {
    let mut rules = free_mines();
    rules.waves.as_mut().unwrap().marcher.speed_per_second = 5_000;
    mine_rules(&mut rules).trigger_distance = 4;
    mine_rules(&mut rules).slag_reach = 0;
    let mut corners = 0;
    for seed in 1..9 {
        let canyon = Region::generate(seed, RegionPos { x: 0, y: 0 });
        let mut sim = Sim::new(seed, rules.clone(), canyon).unwrap();
        until(&mut sim, |now| now.fall == 2);
        let route = waves(&sim).coming.unwrap().route;
        if route.len() < 3 {
            continue;
        }
        corners += 1;
        let corner = route[route.len() - 2];
        give(&mut sim, lay(1, (corner.x, corner.y)));
        run(&mut sim, 50);
        assert_eq!(mines(&sim).laid.len(), 1);
        let events = until(&mut sim, |now| now.mines.as_ref().unwrap().laid.is_empty());
        assert!(
            matches!(set_off(&events)[..], [(1, Some(1), None)]),
            "{seed}"
        );
    }
    assert!(corners > 0);
}

/// Otherwise crews could bury one after another under machines that a wall holds up.
#[test]
fn nobody_buries_one_with_machines_in_its_blast() {
    let mut sim = sim_in_fall(free_mines(), 3);
    until(&mut sim, |now| {
        now.waves
            .as_ref()
            .unwrap()
            .enemies
            .iter()
            .any(|one| one.at_pad)
    });
    let at = on_the_way(&sim, 1000);
    let near = refused(RefusedReason::EnemyNear);
    assert_eq!(give(&mut sim, lay(1, at)), near);

    // The same if they come while the crew is at work. Before that it may try.
    let mut sim = sim_in_fall(free_mines(), 3);
    let at = on_the_way(&sim, 2000);
    until(&mut sim, |now| {
        let enemies = &now.waves.as_ref().unwrap().enemies;
        enemies.iter().any(|one| {
            let (dx, dy) = (f64::from(one.x - at.0), f64::from(one.y - at.1));
            dx.hypot(dy) < 900.0
        })
    });
    assert!(matches!(
        give(&mut sim, lay(1, at))[0],
        EventKind::CrewOrdered { .. }
    ));
    let events = run(&mut sim, 30);
    assert_eq!(finished(&events), [(1, FinishedReason::EnemyNear)]);
    assert!(told(&events).is_empty());
}

/// One mine wrecks the only machine of its wave, and the other waits for a later wave.
#[test]
fn a_mine_stays_after_its_wave() {
    let mut rules = free_mines();
    mine_rules(&mut rules).slag_reach = 0;
    rules.waves.as_mut().unwrap().first_count = 1;
    let mut sim = sim_in_fall(rules, 2);
    let near = lay_at(&mut sim, 1500);
    let far = lay_at(&mut sim, 2500);
    let events = until(&mut sim, |now| now.fall == 5);
    assert_eq!(set_off(&events), [(far, Some(1), None)]);
    assert_eq!(wrecked(&events), [(1, far)]);
    let [ref left] = mines(&sim).laid[..] else {
        panic!("there is one");
    };
    assert_eq!(left.id, near);
}

/// Slag that comes down anywhere is near enough here, and the first to land sets them all off.
fn rules_with_slag_near_every_mine() -> Rules {
    let mut rules = free_mines();
    mine_rules(&mut rules).slag_reach = MAP_SIZE;
    rules.shields.start.clear();
    rules
}

#[test]
fn slag_sets_mines_off_and_harms_nobody_with_them() {
    let mut sim = sim_in_fall(rules_with_slag_near_every_mine(), 2);
    lay_at(&mut sim, 1500);
    lay_at(&mut sim, 2000);
    let at = on_the_way(&sim, 1500);
    give(&mut sim, move_crew(2, at.0, at.1));
    let before = health_of_crews(&sim);
    let events = until(&mut sim, |now| now.phase == Phase::Salvage);
    let gone = set_off(&events);
    let ids: Vec<u32> = gone.iter().map(|(mine, ..)| *mine).collect();
    assert_eq!(ids, [1, 2]);
    assert!(
        gone.iter()
            .all(|(_, enemy, zone)| enemy.is_none() && zone.is_some())
    );
    assert_eq!(health_of_crews(&sim), before);
}

#[test]
fn slag_that_a_shield_stops_sets_off_nothing() {
    let mut rules = rules_with_slag_near_every_mine();
    rules.shields.radius = MAP_SIZE;
    rules.shields.health = 10_000;
    rules.shields.start = vec![ShieldStart { x: 0, y: 0 }];
    let mut sim = sim_in_fall(rules, 2);
    lay_at(&mut sim, 1500);
    let events = until(&mut sim, |now| now.phase == Phase::Salvage);
    let held = |event: &Event| matches!(event.kind, EventKind::ShieldHeld { .. });
    assert!(events.iter().any(held));
    assert!(set_off(&events).is_empty());
}

/// The wave marches through the fall, and slag comes down as it passes.
#[test]
fn a_mine_that_slag_sets_off_still_wrecks_machines() {
    let mut rules = rules_with_slag_near_every_mine();
    mine_rules(&mut rules).blast_radius = MAP_SIZE;
    rules.waves.as_mut().unwrap().through_a_fall_every = 1;
    let mut sim = sim_in_fall(rules, 3);
    let mine = lay_at(&mut sim, 1000);
    let events = until(&mut sim, |now| now.phase == Phase::Salvage);
    let [(by, None, Some(_))] = set_off(&events)[..] else {
        panic!("{:?}", set_off(&events));
    };
    assert_eq!(by, mine);
    assert!(!wrecked(&events).is_empty());
}

/// On ground that nobody watches, the blast itself shows what it hits.
#[test]
fn the_player_sees_what_a_mine_hits_on_hidden_ground() {
    let mut rules = with_fog_of_war(free_mines(), 5);
    mine_rules(&mut rules).damage = 40;
    let mut sim = sim_in_fall(rules, 2);
    let mine = lay_at(&mut sim, 5000);
    let mut events = Vec::new();
    while set_off(&events).is_empty() {
        assert!(on_show(&sim).is_empty(), "nothing shows them before");
        events = sim.advance();
    }
    assert_eq!(set_off(&events), [(mine, Some(1), None)]);
    let said = |event: &Event| match event.kind {
        EventKind::Waves(WaveEvent::EnemyAppeared { enemy, .. }) => Some((enemy, None)),
        EventKind::Waves(WaveEvent::EnemyHurt {
            enemy,
            mine: Some(_),
            health,
            ..
        }) => Some((enemy, Some(health))),
        _ => None,
    };
    let said: Vec<_> = events.iter().filter_map(said).collect();
    assert_eq!(said, [(1, None), (2, None), (1, Some(60)), (2, Some(60))]);
    run(&mut sim, 1);
    assert!(on_show(&sim).is_empty());
}
