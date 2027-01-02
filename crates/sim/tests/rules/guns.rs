//! Guns against enemies. They need waves and buildings, and all three are off in the shipped
//! rules.

use super::buildings::place;
use super::chains::{chain_rules, chains, whole_line};
use super::waves::{on_show, rules_with_waves, until, waves, with_fog_of_war};
use super::*;
use slagfall_sim::{
    BuildingView, GunEvent, GunOrder, GunView, Land, PowderKindView, PowderRules, PowderView,
    WaveEvent,
};

pub(super) const GUN: &str = "ground_gun";

/// The shipped gun, but cheap and twice as strong, and crews that are anywhere at once and rich.
pub(super) fn rules_with_guns() -> Rules {
    let on = |name: &str| match name {
        "waves" | "guns" | "buildings" => {
            fall_loop::content(name).replacen("\"on\": false", "\"on\": true", 1)
        }
        _ => fall_loop::content(name),
    };
    let shipped = Rules::from_files(on).unwrap();
    let mut rules = rules_with_waves();
    (rules.guns, rules.buildings) = (shipped.guns, shipped.buildings);
    let gun = &mut rules.guns.as_mut().unwrap().guns[0];
    (gun.building.price.metal, gun.damage_per_second) = (1, 20);
    rules.crews.speed_per_second = MAP_SIZE;
    rules
}

/// The calm of the first wave begins. Nobody is near where the enemies walk.
fn calm_with_metal(rules: Rules) -> Sim {
    let mut sim = sim_with(1, rules);
    if sim.snapshot().scouting.is_some() {
        // The pile is on ground nobody has seen.
        let pile = sim_with(1, rules_with_guns()).snapshot().piles[0].clone();
        look_at(&mut sim, (pile.x, pile.y));
    }
    give(&mut sim, Order::Gather { crew: 1, pile: 1 });
    until(&mut sim, |now| now.fall == 3);
    for crew in 1..=3 {
        give(&mut sim, Order::ShelterCrew { crew });
    }
    run(&mut sim, 2);
    sim
}

pub(super) fn set_up(crew: u32, building: u32) -> Order {
    Order::Guns(GunOrder::SetUpBuilding { crew, building })
}

pub(super) fn move_gun(crew: u32, building: u32, (x, y): (i32, i32)) -> Order {
    Order::Guns(GunOrder::MoveBuilding {
        crew,
        building,
        x,
        y,
    })
}

fn building(sim: &Sim, id: u32) -> BuildingView {
    let mut placed = sim.snapshot().buildings.unwrap().placed.into_iter();
    placed.find(|building| building.id == id).unwrap()
}

pub(super) fn gun(sim: &Sim, id: u32) -> GunView {
    building(sim, id).gun.expect("it is a gun")
}

fn told(events: &[Event]) -> Vec<(u32, GunEvent)> {
    let only = events.iter().filter_map(|event| match &event.kind {
        EventKind::Guns(said) => Some((event.step, said.clone())),
        _ => None,
    });
    only.collect()
}

pub(super) fn finished(events: &[Event]) -> Vec<(u32, FinishedReason)> {
    let only = events.iter().filter_map(|event| match event.kind {
        EventKind::CrewFinished { crew, reason, .. } => Some((crew, reason)),
        _ => None,
    });
    only.collect()
}

fn refused(reason: RefusedReason) -> Vec<EventKind> {
    vec![EventKind::OrderRefused { reason }]
}

/// This part of the way along the last straight line to the pad, in percent, and moved aside by
/// so many units.
pub(super) fn beside_the_way(sim: &Sim, percent: i32, aside: f64) -> (i32, i32) {
    let route = waves(sim).here.unwrap().route;
    let (from, to) = (&route[route.len() - 2], &route[route.len() - 1]);
    let (dx, dy) = (f64::from(to.x - from.x), f64::from(to.y - from.y));
    let long = dx.hypot(dy);
    let along = |from: i32, to: i32| from + (to - from) * percent / 100;
    (
        along(from.x, to.x) + (-dy / long * aside) as i32,
        along(from.y, to.y) + (dx / long * aside) as i32,
    )
}

/// Places a gun and has crew 1 set it up.
pub(super) fn gun_at(sim: &mut Sim, (x, y): (i32, i32)) -> u32 {
    let answer = give(sim, place(GUN, x, y));
    let EventKind::Buildings(BuildingEvent::BuildingPlaced { building, .. }) = answer[0] else {
        panic!("{answer:?}");
    };
    give(sim, set_up(1, building));
    until(sim, |now| {
        now.crews[0].task == TaskKind::Idle || now.crews[0].task == TaskKind::Shelter
    });
    assert_eq!(gun(sim, building).setup_steps_left, 0);
    give(sim, Order::ShelterCrew { crew: 1 });
    building
}

#[test]
fn guns_that_are_off_refuse_orders() {
    let mut sim = sim(1);
    let off = refused(RefusedReason::SwitchedOff);
    assert_eq!(give(&mut sim, set_up(1, 1)), off);
    assert_eq!(give(&mut sim, move_gun(1, 1, (5, 5))), off);
    assert_eq!(sim.move_spot(1, 5, 5), None);
}

#[test]
fn guns_need_buildings_and_waves_and_a_name_of_their_own() {
    let without = |change: fn(&mut Rules)| {
        let mut rules = rules_with_guns();
        change(&mut rules);
        Sim::new(1, rules, Region::flat()).unwrap_err()
    };
    assert!(without(|rules| rules.buildings = None).contains("buildings.json must be on too"));
    assert!(without(|rules| rules.waves = None).contains("waves.json or hive.json must be on too"));
    let twice = without(|rules| {
        let gun = rules.guns.as_ref().unwrap().guns[0].building.clone();
        rules.buildings.as_mut().unwrap().kinds.push(gun);
    });
    assert!(twice.contains("ground_gun is given twice"), "{twice}");
}

#[test]
fn a_crew_sets_a_gun_up_in_ten_seconds_and_keeps_what_is_done() {
    let mut sim = calm_with_metal(rules_with_guns());
    let (x, y) = beside_the_way(&sim, 50, 900.0);
    give(&mut sim, place(GUN, x, y));
    assert_eq!(gun(&sim, 1).setup_steps_left, 100);
    give(&mut sim, set_up(1, 1));
    // It is there within a few steps, and works once a second from then on.
    run(&mut sim, 45);
    assert_eq!(gun(&sim, 1).setup_steps_left, 60);

    // Another crew goes on where it stopped, and two together are twice as fast.
    give(&mut sim, Order::ShelterCrew { crew: 1 });
    run(&mut sim, 30);
    assert_eq!(gun(&sim, 1).setup_steps_left, 60);
    give(&mut sim, set_up(2, 1));
    give(&mut sim, set_up(3, 1));
    let events = run(&mut sim, 35);
    assert_eq!(gun(&sim, 1).setup_steps_left, 0);
    let at = building(&sim, 1);
    assert_eq!(
        told(&events)[0].1,
        GunEvent::BuildingSetUp {
            building: 1,
            crew: 3,
            x: at.x,
            y: at.y
        }
    );
    let done = FinishedReason::SetUp;
    assert_eq!(finished(&events), [(2, done), (3, done)]);
    let answer = give(&mut sim, set_up(2, 1));
    assert_eq!(answer, refused(RefusedReason::AlreadySetUp));
    assert_eq!(
        give(&mut sim, set_up(2, 7)),
        refused(RefusedReason::NoSuchBuilding)
    );
}

#[test]
fn a_gun_shoots_the_nearest_enemy_once_a_second() {
    let mut sim = calm_with_metal(rules_with_guns());
    let at = beside_the_way(&sim, 80, 700.0);
    // Set up while the first enemies are still far off.
    let id = gun_at(&mut sim, at);
    let at = building(&sim, id);
    let mut shots = Vec::new();
    let mut beaten = false;
    while !beaten {
        // What it aims at in the snapshot is measured after the enemies' next steps, so the
        // enemies are looked up in the events themselves.
        let events = sim.advance();
        for event in &events {
            match event.kind {
                EventKind::Guns(GunEvent::GunFired {
                    building,
                    x,
                    y,
                    enemy,
                    enemy_x,
                    enemy_y,
                    damage,
                    loaded,
                }) => {
                    assert!(!loaded, "powder is off");
                    assert_eq!((building, x, y), (id, at.x, at.y));
                    let away = |x: i32, y: i32| f64::from(x - at.x).hypot(f64::from(y - at.y));
                    let far = away(enemy_x, enemy_y);
                    assert!(far <= 2048.0, "{far}");
                    let nearer = waves(&sim)
                        .enemies
                        .iter()
                        .any(|other| other.id != enemy && away(other.x, other.y) < far - 1.0);
                    assert!(!nearer);
                    shots.push((event.step, enemy, damage));
                }
                EventKind::Waves(WaveEvent::EnemyHurt {
                    crew,
                    zone,
                    building,
                    ..
                }) => assert_eq!((crew, zone, building), (None, None, Some(id))),
                EventKind::Waves(WaveEvent::WaveBeaten { count, .. }) => {
                    assert_eq!(count, 4);
                    beaten = true;
                }
                _ => {}
            }
        }
    }
    // Four enemies with 100 health each.
    assert_eq!(shots.len(), 20);
    assert!(
        shots
            .iter()
            .all(|&(step, _, damage)| { step.is_multiple_of(STEPS_PER_SECOND) && damage == 20 })
    );
    assert!(shots.windows(2).all(|two| two[0].0 < two[1].0));
    assert_eq!(gun(&sim, id).target, None);
}

#[test]
fn a_gun_is_silent_until_it_is_set_up_and_once_it_is_broken() {
    let mut sim = calm_with_metal(rules_with_guns());
    let (x, y) = beside_the_way(&sim, 80, 0.0);
    give(&mut sim, place(GUN, x, y));
    // The enemies come past, and strike it down.
    let events = until(&mut sim, |now| {
        now.buildings.as_ref().unwrap().placed[0].health == 0
    });
    assert_eq!(told(&events), []);
    let hits: Vec<(u32, u32)> = events
        .iter()
        .filter_map(|event| match event.kind {
            EventKind::Waves(WaveEvent::EnemyHitBuilding {
                building: 1,
                damage,
                health,
                ..
            }) => Some((damage, health)),
            _ => None,
        })
        .collect();
    let expected: Vec<(u32, u32)> = (0..8).rev().map(|left| (5, 5 * left)).collect();
    assert_eq!(hits, expected);

    // Setting it up is not enough. It has to be repaired too.
    give(&mut sim, set_up(1, 1));
    let events = until(&mut sim, |now| {
        let gun = &now.buildings.as_ref().unwrap().placed[0].gun;
        gun.as_ref().unwrap().setup_steps_left == 0
    });
    assert!(matches!(
        told(&events)[..],
        [(_, GunEvent::BuildingSetUp { .. })]
    ));
    assert_eq!(gun(&sim, 1).target, None);
}

#[test]
fn enemies_hit_a_crew_rather_than_a_building() {
    let mut rules = rules_with_guns();
    // One enemy at a time, slow enough to have both in reach for a while.
    let marching = rules.waves.as_mut().unwrap();
    (marching.first_count, marching.marcher.speed_per_second) = (1, 50);
    marching.marcher.crew_damage_per_second = 1;
    marching.marcher.building_damage_per_second = 1;
    marching.longest_wait_seconds = 1000;
    marching.crew_hits_for_per_second = 0;
    let mut sim = calm_with_metal(rules);
    let (x, y) = beside_the_way(&sim, 20, 0.0);
    give(&mut sim, place(GUN, x, y));
    give(&mut sim, move_crew(1, x, y));
    let mut hits = Vec::new();
    while !waves(&sim).enemies.iter().any(|enemy| enemy.at_pad) {
        for event in sim.advance() {
            match event.kind {
                EventKind::Waves(WaveEvent::EnemyHitBuilding { x, y, .. }) => {
                    hits.push((x, y));
                }
                EventKind::Waves(WaveEvent::EnemyHitCrew { .. }) => hits.push((0, 0)),
                _ => {}
            }
        }
    }
    // The gun is wider than the crew, so it is in reach before and after, and hit only then.
    let is_crew = |hit: &(i32, i32)| *hit == (0, 0);
    let first = hits.iter().position(is_crew).unwrap();
    let last = hits.iter().rposition(is_crew).unwrap();
    assert!(first > 0 && last > first && last + 1 < hits.len());
    assert!(hits[first..=last].iter().all(is_crew));
}

#[test]
fn a_gun_is_packed_carried_and_set_up_again() {
    let mut sim = calm_with_metal(rules_with_guns());
    let from = beside_the_way(&sim, 50, 1200.0);
    let to = beside_the_way(&sim, 80, 1200.0);
    let id = gun_at(&mut sim, from);
    let spot = sim.move_spot(id, to.0, to.1).unwrap();
    assert_eq!(spot.refused, None);
    let was = building(&sim, id);
    let metal = sim.snapshot().metal;

    give(&mut sim, move_gun(2, id, to));
    // As soon as a crew begins to pack it, it no longer shoots.
    run(&mut sim, 15);
    assert_eq!(gun(&sim, id).setup_steps_left, 10);
    let events = until(&mut sim, |now| {
        now.buildings.as_ref().unwrap().placed[0].x == spot.x
    });
    let packed = GunEvent::BuildingPacked {
        building: id,
        crew: 2,
        x: was.x,
        y: was.y,
        to_x: spot.x,
        to_y: spot.y,
    };
    assert_eq!(told(&events)[0].1, packed);
    assert_eq!(gun(&sim, id).carried_by, Some(2));
    assert_eq!(gun(&sim, id).setup_steps_left, 100);

    // A run saved with a gun on its way goes on the same.
    let mut loaded = Sim::load(&sim.save("test", Land::Flat)).unwrap().0;
    for sim in [&mut sim, &mut loaded] {
        let events = run(sim, 105);
        assert!(matches!(
            told(&events)[0].1,
            GunEvent::BuildingSetUp { crew: 2, .. }
        ));
        assert_eq!(finished(&events), [(2, FinishedReason::SetUp)]);
        assert_eq!(gun(sim, id).carried_by, None);
    }
    assert_eq!(sim, loaded);
    assert_eq!(sim.snapshot().metal, metal, "moving is free");
}

#[test]
fn a_gun_whose_crew_is_called_away_waits_at_its_new_place() {
    let mut rules = rules_with_guns();
    // Slow enough to be stopped on the way.
    rules.crews.speed_per_second = 2_000;
    let mut sim = calm_with_metal(rules);
    let from = beside_the_way(&sim, 50, 1500.0);
    let to = beside_the_way(&sim, 90, 1500.0);
    give(&mut sim, place(GUN, from.0, from.1));
    give(&mut sim, move_gun(1, 1, to));
    // It was never set up, so packing takes one second.
    until(&mut sim, |now| {
        let gun = now.buildings.as_ref().unwrap().placed[0].gun.clone();
        gun.unwrap().carried_by == Some(1)
    });
    // Nobody can set up what is not there yet.
    give(&mut sim, set_up(2, 1));
    give(&mut sim, Order::ShelterCrew { crew: 1 });
    assert_eq!(gun(&sim, 1).carried_by, None);
    let events = run(&mut sim, 200);
    assert!(matches!(
        told(&events)[0].1,
        GunEvent::BuildingSetUp { crew: 2, .. }
    ));
}

/// Two crews must not set it up while it is still on its way.
#[test]
fn a_crew_that_is_early_waits_for_the_gun() {
    let mut rules = rules_with_guns();
    rules.crews.speed_per_second = 1_000;
    let mut sim = calm_with_metal(rules);
    let from = beside_the_way(&sim, 50, 1500.0);
    let to = beside_the_way(&sim, 90, 1500.0);
    give(&mut sim, place(GUN, from.0, from.1));
    give(
        &mut sim,
        Order::MoveCrew {
            crew: 2,
            x: to.0,
            y: to.1,
        },
    );
    give(&mut sim, move_gun(1, 1, to));
    until(&mut sim, |now| {
        let gun = now.buildings.as_ref().unwrap().placed[0].gun.clone();
        gun.unwrap().carried_by == Some(1)
    });
    give(&mut sim, set_up(2, 1));
    // The same order to the crew that carries it changes nothing.
    let answer = give(&mut sim, set_up(1, 1));
    assert!(!answer.iter().any(|kind| matches!(
        kind,
        EventKind::CrewFinished { .. } | EventKind::OrderRefused { .. }
    )));
    assert_eq!(gun(&sim, 1).carried_by, Some(1));
    let mut waited = 0;
    while gun(&sim, 1).carried_by == Some(1) {
        assert_eq!(gun(&sim, 1).setup_steps_left, 100);
        let crew = &sim.snapshot().crews[1];
        waited += u32::from((crew.x, crew.y) == (building(&sim, 1).x, building(&sim, 1).y));
        run(&mut sim, 1);
    }
    assert!(waited > 10, "crew 2 was there {waited} steps before");
    assert_eq!(sim.snapshot().crews[0].task, TaskKind::MoveBuilding);
    let events = run(&mut sim, 60);
    assert!(
        told(&events)
            .iter()
            .any(|(_, event)| matches!(event, GunEvent::BuildingSetUp { .. })),
        "both crews work on it"
    );
}

#[test]
fn a_place_for_a_gun_is_refused_like_one_for_a_building() {
    let mut rules = rules_with_guns();
    let mut shed = rules.guns.as_ref().unwrap().guns[0].building.clone();
    shed.name = "shed".into();
    rules.buildings.as_mut().unwrap().kinds.push(shed);
    let mut sim = calm_with_metal(rules);
    let from = beside_the_way(&sim, 50, 1500.0);
    let to = beside_the_way(&sim, 80, 1500.0);
    give(&mut sim, place(GUN, from.0, from.1));
    give(&mut sim, place("shed", to.0, to.1));
    let at = building(&sim, 1);
    let pad = sim.snapshot().pad;
    for (place, reason) in [
        ((-5, 5), RefusedReason::OutsideMap),
        ((pad.x, pad.y), RefusedReason::TileTaken),
        (to, RefusedReason::TileTaken),
        // Where it stands already.
        ((at.x, at.y), RefusedReason::TileTaken),
    ] {
        assert_eq!(give(&mut sim, move_gun(1, 1, place)), refused(reason));
        let spot = sim.move_spot(1, place.0, place.1).unwrap();
        assert_eq!(spot.refused, Some(reason));
    }
    // One tile on, over half of its own old place.
    let near = sim.move_spot(1, at.x + 256, at.y).unwrap();
    assert_eq!(near.refused, None);
    assert_eq!(
        give(&mut sim, move_gun(1, 2, from)),
        refused(RefusedReason::CannotMove)
    );
    assert_eq!(
        give(&mut sim, set_up(1, 2)),
        refused(RefusedReason::AlreadySetUp)
    );
    assert_eq!(building(&sim, 2).gun, None);
}

/// The preview must not promise a place that the order then refuses.
#[test]
fn a_gun_is_not_moved_where_no_crew_can_walk() {
    let seed = 2;
    let region = Region::generate(seed, RegionPos { x: 0, y: 0 });
    let mut rules = rules_with_guns();
    rules.crews.walk_around = true;
    let mut sim = Sim::new(seed, rules, region).unwrap();
    give(&mut sim, Order::Gather { crew: 1, pile: 1 });
    until(&mut sim, |now| now.metal > 0);
    let places: Vec<(i32, i32)> = (0..32)
        .flat_map(|y| (0..32).map(move |x| (x * 512 + 256, y * 512 + 256)))
        .collect();
    let good = places.iter().find(|(x, y)| {
        let spot = sim.building_spot(GUN, *x, *y).unwrap();
        spot.refused.is_none()
    });
    let &(x, y) = good.unwrap();
    give(&mut sim, place(GUN, x, y));
    let mut cut_off = 0;
    for (x, y) in places {
        let spot = sim.move_spot(1, x, y).unwrap();
        // Each order is tried on a copy, so that the gun stays where it is.
        let answer = give(&mut sim.clone(), move_gun(1, 1, (x, y)));
        let expected = spot.refused.map(refused);
        assert_eq!(
            expected.is_some(),
            matches!(answer[0], EventKind::OrderRefused { .. })
        );
        if let Some(expected) = expected {
            assert_eq!(answer, expected, "{x}, {y}");
        }
        cut_off += u32::from(spot.refused == Some(RefusedReason::NoWayThere));
    }
    assert!(cut_off > 0);
}

#[test]
fn a_place_that_is_taken_while_a_gun_is_packed_stops_the_crew() {
    let mut sim = calm_with_metal(rules_with_guns());
    let from = beside_the_way(&sim, 50, 1500.0);
    let to = beside_the_way(&sim, 80, 1500.0);
    let id = gun_at(&mut sim, from);
    let was = building(&sim, id);
    give(&mut sim, move_gun(1, id, to));
    give(&mut sim, place(GUN, to.0, to.1));
    let events = run(&mut sim, 105);
    assert_eq!(finished(&events), [(1, FinishedReason::PlaceTaken)]);
    assert_eq!(told(&events), []);
    let is = building(&sim, id);
    assert_eq!((is.x, is.y), (was.x, was.y));
    assert_eq!(gun(&sim, id).setup_steps_left, 100);
}

#[test]
fn the_last_order_about_a_gun_counts() {
    let mut sim = calm_with_metal(rules_with_guns());
    let from = beside_the_way(&sim, 50, 1500.0);
    let to = beside_the_way(&sim, 80, 1500.0);
    let other = beside_the_way(&sim, 90, 1500.0);
    let stopped = |answer: &[EventKind]| -> Vec<u32> {
        let only = answer.iter().filter_map(|kind| match *kind {
            EventKind::CrewFinished { crew, reason, .. } => {
                assert_eq!(reason, FinishedReason::OtherOrder);
                Some(crew)
            }
            _ => None,
        });
        only.collect()
    };
    give(&mut sim, place(GUN, from.0, from.1));
    give(&mut sim, set_up(1, 1));
    assert_eq!(stopped(&give(&mut sim, move_gun(2, 1, to))), [1]);
    // The same place is no other order, so both pack it.
    assert!(stopped(&give(&mut sim, move_gun(3, 1, to))).is_empty());
    assert_eq!(stopped(&give(&mut sim, move_gun(1, 1, other))), [2, 3]);
    assert_eq!(stopped(&give(&mut sim, set_up(2, 1))), [1]);
}

#[test]
fn removing_or_moving_a_gun_ends_the_work_on_it() {
    let mut sim = calm_with_metal(rules_with_guns());
    let from = beside_the_way(&sim, 50, 1500.0);
    let to = beside_the_way(&sim, 80, 1500.0);
    give(&mut sim, place(GUN, from.0, from.1));
    give(&mut sim, move_gun(1, 1, to));
    give(&mut sim, move_gun(2, 1, to));
    let events = run(&mut sim, 15);
    assert_eq!(finished(&events), [(2, FinishedReason::BuildingMoved)]);

    give(&mut sim, set_up(3, 1));
    let answer = give(
        &mut sim,
        Order::Buildings(BuildingOrder::RemoveBuilding { building: 1 }),
    );
    let gone = answer.iter().filter(|kind| {
        matches!(
            kind,
            EventKind::CrewFinished {
                reason: FinishedReason::BuildingRemoved,
                ..
            }
        )
    });
    assert_eq!(gone.count(), 2);
    run(&mut sim, 50);
}

#[test]
fn a_part_makes_a_gun_stronger_and_a_crew_sets_it_up_again() {
    let mut rules = rules_with_guns();
    rules.upgrades = upgrades::shipped_parts();
    let mut sim = calm_with_metal(rules);
    let at = beside_the_way(&sim, 80, 700.0);
    // Crew 1 sets it up only once it has its part, before the wave is near.
    give(&mut sim, place(GUN, at.0, at.1));
    give(&mut sim, place(GUN, at.0 + 1000, at.1));
    run(&mut sim, STEPS_PER_SECOND);
    let built = sim.snapshot().buildings.unwrap().placed;
    let (id, plain) = (built[0].id, built[1].id);
    let refund = building(&sim, id).refund;
    let numbers = |sim: &Sim| {
        let now = building(sim, id);
        (now.health, now.max_health, gun(sim, id).reach)
    };
    assert_eq!(numbers(&sim), (40, 40, 2048));

    for (part, full, reach) in [
        ("heavy_barrel", 40, 2048),
        ("armored_mount", 120, 2048),
        ("long_barrel", 40, 2826),
    ] {
        let said = upgrades::fit(&mut sim, part, id);
        let now = sim.step();
        assert!(
            matches!(
                said[..],
                [EventKind::Upgrades(UpgradeEvent::UpgradeFitted { ready_at_step, .. })]
                    if ready_at_step == now
            ),
            "{said:?}"
        );
        // What the part adds is whole, and a weaker one leaves no more than it can have.
        assert_eq!(numbers(&sim), (full, full, reach), "{part}");
        assert_eq!(building(&sim, id).refund, refund, "nothing back for a part");
        assert_eq!(gun(&sim, id).setup_steps_left, 10 * STEPS_PER_SECOND);
        assert_eq!(gun(&sim, id).target, None);
    }
    assert_eq!(gun(&sim, plain).reach, 2048);
    give(&mut sim, set_up(1, id));
    let (mut shots, mut farthest) = (Vec::new(), 0.0_f64);
    let from = building(&sim, id);
    while waves(&sim).here.is_some() || shots.is_empty() {
        for event in sim.advance() {
            if let EventKind::Guns(GunEvent::GunFired {
                building,
                damage,
                enemy_x,
                enemy_y,
                ..
            }) = event.kind
            {
                shots.push((building, damage));
                if building == id {
                    let away = f64::from(enemy_x - from.x).hypot(f64::from(enemy_y - from.y));
                    farthest = farthest.max(away);
                }
            }
        }
    }
    assert!((2048.0..=2826.0).contains(&farthest), "{farthest}");
    assert!(shots.contains(&(id, 30)), "{shots:?}");
    assert!(shots.iter().all(|&(gun, _)| gun == id));

    let (mut loaded, _) = Sim::load(&sim.save("run", slagfall_sim::Land::Flat)).unwrap();
    assert_eq!(loaded.snapshot(), sim.snapshot());
    assert_eq!(loaded.advance(), sim.advance());
    // Its part goes with it.
    give(
        &mut sim,
        Order::Buildings(BuildingOrder::RemoveBuilding { building: id }),
    );
    assert_eq!(sim.snapshot().upgrades.unwrap().fitted, []);
}

#[test]
fn a_loaded_gun_doubles_its_stronger_shot() {
    let mut rules = rules_with_powder();
    rules.upgrades = upgrades::shipped_parts();
    let mut sim = calm_with_powder(rules);
    let at = beside_the_way(&sim, 80, 700.0);
    let id = gun_at(&mut sim, at);
    upgrades::fit(&mut sim, "heavy_barrel", id);
    give(&mut sim, set_up(1, id));
    let mut most = 0;
    while most == 0 {
        for event in sim.advance() {
            if let EventKind::Guns(GunEvent::GunFired { damage, loaded, .. }) = event.kind {
                assert!(loaded);
                most = most.max(damage);
            }
        }
    }
    assert_eq!(most, 60);
}

#[test]
fn a_gun_that_was_ready_needs_a_crew_again_after_a_part() {
    let mut rules = rules_with_guns();
    rules.upgrades = upgrades::shipped_parts();
    let mut sim = calm_with_metal(rules);
    let at = beside_the_way(&sim, 80, 700.0);
    let id = gun_at(&mut sim, at);
    let whole = 10 * STEPS_PER_SECOND;
    for part in ["heavy_barrel", "armored_mount"] {
        give(&mut sim, set_up(1, id));
        run(&mut sim, whole + 2);
        assert_eq!(gun(&sim, id).setup_steps_left, 0);
        give(&mut sim, Order::ShelterCrew { crew: 1 });
        upgrades::fit(&mut sim, part, id);
        assert_eq!(gun(&sim, id).setup_steps_left, whole, "{part}");
        run(&mut sim, 20);
        assert_eq!(gun(&sim, id).setup_steps_left, whole, "nobody works on it");
    }
}

#[test]
fn a_gun_with_a_stronger_mount_is_repaired_to_its_own_full_health() {
    let mut rules = rules_with_guns();
    rules.crews.repair_per_second = 7;
    rules.upgrades = upgrades::shipped_parts();
    let mut sim = calm_with_metal(rules);
    let at = beside_the_way(&sim, 80, 700.0);
    let id = gun_at(&mut sim, at);
    upgrades::fit(&mut sim, "heavy_barrel", id);
    upgrades::fit(&mut sim, "armored_mount", id);
    let repair = Order::Buildings(BuildingOrder::RepairBuilding {
        crew: 1,
        building: id,
    });
    assert_eq!(building(&sim, id).health, 120);
    assert_eq!(
        give(&mut sim, repair.clone()),
        refused(RefusedReason::NothingToRepair)
    );
    // As much as a plain one has when it is whole.
    let hurt = lasting::rewritten(&sim.save("test", Land::Flat), |save| {
        save["buildings"]["state"]["placed"][0]["health"] = 40.into();
    });
    let (mut sim, _) = Sim::load(&hurt).unwrap();
    assert_eq!(building(&sim, id).health, 40);
    assert!(!give(&mut sim, repair).contains(&refused(RefusedReason::NothingToRepair)[0]));
    let mut before = 40;
    for _ in 0..60 * STEPS_PER_SECOND {
        sim.advance();
        let now = building(&sim, id).health;
        assert!((before..=120).contains(&now), "{now} after {before}");
        before = now;
        if now == 120 {
            break;
        }
    }
    assert_eq!(before, 120);
}

/// Crews see far enough to place a gun, but the gun sees hardly further than its own walls.
pub(super) fn rules_with_guns_in_fog() -> Rules {
    let mut rules = with_fog_of_war(rules_with_guns(), 3);
    rules.scouting.as_mut().unwrap().building_sight = 1;
    rules
}

/// Sends a crew there and home again, because nothing can be placed on ground nobody has seen.
pub(super) fn look_at(sim: &mut Sim, (x, y): (i32, i32)) {
    give(sim, Order::MoveCrew { crew: 1, x, y });
    run(sim, STEPS_PER_SECOND);
    give(sim, Order::ShelterCrew { crew: 1 });
    run(sim, STEPS_PER_SECOND);
}

fn is_in_view(sim: &Sim, x: i32, y: i32) -> bool {
    sim.in_view()[(y / 256 * 64 + x / 256) as usize] == 1
}

#[test]
fn a_gun_shoots_as_far_in_the_fog_and_only_at_enemies_on_show() {
    let play = |rules: Rules| {
        let mut sim = calm_with_metal(rules);
        let at = beside_the_way(&sim, 50, 900.0);
        look_at(&mut sim, at);
        gun_at(&mut sim, at);
        sim
    };
    let mut open = play(rules_with_guns());
    let mut fog = play(rules_with_guns_in_fog());
    let (mut shots, mut out_of_view, mut hidden) = (0, 0, 0);
    while waves(&open).here.is_some() {
        let before = on_show(&fog);
        let (said, fog_said) = (told(&open.advance()), told(&fog.advance()));
        assert_eq!(said, fog_said);
        for (_, said) in fog_said {
            if let GunEvent::GunFired {
                enemy,
                enemy_x,
                enemy_y,
                ..
            } = said
            {
                assert!(before.contains(&enemy) || on_show(&fog).contains(&enemy));
                shots += 1;
                out_of_view += u32::from(!is_in_view(&fog, enemy_x, enemy_y));
            }
        }
        let placed = fog.snapshot().buildings.unwrap().placed;
        let target = placed[0].gun.as_ref().unwrap().target;
        assert!(target.is_none_or(|enemy| on_show(&fog).contains(&enemy)));
        hidden += waves(&open).enemies.len() - on_show(&fog).len();
    }
    assert!(shots > 0 && out_of_view > 0 && hidden > 0);
}

#[test]
fn an_enemy_that_can_hit_a_building_is_shown_until_it_is_broken() {
    let mut rules = rules_with_guns_in_fog();
    // So slow that it is still in reach once the building is broken.
    rules.waves.as_mut().unwrap().marcher.speed_per_second = 100;
    rules.waves.as_mut().unwrap().longest_wait_seconds = 600;
    let mut sim = calm_with_metal(rules);
    // It is not set up, so it shoots at nobody.
    let (x, y) = beside_the_way(&sim, 50, 600.0);
    look_at(&mut sim, (x, y));
    give(&mut sim, place(GUN, x, y));
    assert_eq!(sim.snapshot().buildings.unwrap().placed.len(), 1);
    let mut out_of_view = 0;
    loop {
        let events = sim.advance();
        assert_eq!(sim.outcome(), None);
        let hits = events.iter().filter_map(|event| match event.kind {
            EventKind::Waves(WaveEvent::EnemyHitBuilding { enemy, health, .. }) => {
                Some((enemy, health))
            }
            _ => None,
        });
        let hits: Vec<(u32, u32)> = hits.collect();
        let enemies = waves(&sim).enemies;
        for (id, health) in &hits {
            let enemy = enemies.iter().find(|enemy| enemy.id == *id);
            let enemy = enemy.expect("it is on show");
            out_of_view += u32::from(*health > 0 && !is_in_view(&sim, enemy.x, enemy.y));
        }
        if hits.iter().any(|(_, health)| *health == 0) {
            break;
        }
    }
    assert!(out_of_view > 0);
    sim.advance();
    assert!(on_show(&sim).is_empty());
}

/// The shipped powder, a line that makes it, and room for 20 on the pad.
pub(super) fn rules_with_powder() -> Rules {
    let mut rules = rules_with_guns();
    rules.chains = chain_rules().chains;
    // Long enough to set up two guns before.
    rules.waves.as_mut().unwrap().sets_off_after_seconds = 30;
    let shipped: serde_json::Value = serde_json::from_str(&fall_loop::content("guns")).unwrap();
    let mut powder = shipped["powder"].clone();
    assert_eq!(powder["on"], false, "it ships switched off");
    powder.as_object_mut().unwrap().remove("on");
    rules.guns.as_mut().unwrap().powder = Some(serde_json::from_value(powder).unwrap());
    rules.shields.start.clear();
    rules
}

fn powder_rules(rules: &mut Rules) -> &mut PowderRules {
    rules.guns.as_mut().unwrap().powder.as_mut().unwrap()
}

/// The calm of the first wave begins, and the pad is full of powder. Buildings 1 and 2 make it.
pub(super) fn calm_with_powder(rules: Rules) -> Sim {
    let mut sim = whole_line(rules);
    until(&mut sim, |now| now.fall == 3);
    assert_eq!(in_store(&sim), 20);
    // No more comes, so that the tests can count.
    for building in [1, 2] {
        give(
            &mut sim,
            Order::Buildings(BuildingOrder::RemoveBuilding { building }),
        );
    }
    for crew in 1..=3 {
        give(&mut sim, Order::ShelterCrew { crew });
    }
    run(&mut sim, 2);
    sim
}

pub(super) fn in_store(sim: &Sim) -> u32 {
    chains(sim).pad[0].count
}

pub(super) fn set_powder(building: u32, on: bool) -> Order {
    Order::Guns(GunOrder::SetGunPowder { building, on })
}

fn powder(sim: &Sim, id: u32) -> PowderView {
    gun(sim, id).powder.expect("powder is on")
}

/// Which guns got powder and which did not, and when.
fn loads(events: &[Event]) -> Vec<(u32, u32, bool)> {
    let only = told(events)
        .into_iter()
        .filter_map(|(step, event)| match event {
            GunEvent::GunLoaded { building, .. } => Some((step, building, true)),
            GunEvent::GunNotLoaded { building, .. } => Some((step, building, false)),
            _ => None,
        });
    only.collect()
}

pub(super) fn sets_off(sim: &Sim) -> u32 {
    let wave = waves(sim).here.unwrap();
    assert_eq!(wave.to_come, wave.count, "nobody has set off");
    let after = sim.snapshot().waves.unwrap();
    assert!(after.enemies.is_empty());
    let mut later = Sim::load(&sim.save("test", Land::Flat)).unwrap().0;
    until(&mut later, |now| {
        let wave = now.waves.as_ref().unwrap().here.as_ref().unwrap();
        wave.to_come < wave.count
    });
    later.step()
}

fn has_wave(now: &slagfall_sim::Snapshot) -> bool {
    now.waves.as_ref().unwrap().here.is_some()
}

#[test]
fn guns_without_powder_say_nothing_of_it() {
    let mut rules = rules_with_powder();
    rules.guns.as_mut().unwrap().powder = None;
    let mut sim = calm_with_powder(rules);
    let at = beside_the_way(&sim, 80, 700.0);
    let id = gun_at(&mut sim, at);
    assert_eq!(gun(&sim, id).powder, None);
    let answer = give(&mut sim, set_powder(id, false));
    assert_eq!(answer, refused(RefusedReason::SwitchedOff));
    let events = until(&mut sim, |now| !has_wave(now));
    assert!(loads(&events).is_empty());
    assert_eq!(in_store(&sim), 20);
}

#[test]
fn powder_needs_goods_that_the_pad_keeps() {
    let good = rules_with_powder();
    let error = |rules| Sim::new(1, rules, slagfall_planet::Region::flat()).err();
    assert_eq!(error(good.clone()), None);
    for (edit, why) in [
        (
            (|rules: &mut Rules| rules.chains = None) as fn(&mut Rules),
            "chains.json must be on too",
        ),
        (
            |rules| powder_rules(rules).goods = "sulphur".into(),
            "the pad does not keep sulphur",
        ),
        (|rules| powder_rules(rules).goods_each = 21, "goods_each"),
        (|rules| powder_rules(rules).goods_each = 0, "goods_each"),
        (
            |rules| powder_rules(rules).damage_percent = 100,
            "damage_percent",
        ),
    ] {
        let mut rules = good.clone();
        edit(&mut rules);
        let error = error(rules).unwrap();
        assert!(error.contains(why), "{error}");
        assert!(error.starts_with("guns.json: powder: "), "{error}");
    }
}

#[test]
fn a_loaded_gun_hits_twice_as_hard_until_the_wave_is_over() {
    let mut sim = calm_with_powder(rules_with_powder());
    let at = beside_the_way(&sim, 80, 700.0);
    let id = gun_at(&mut sim, at);
    let kinds = sim.snapshot().buildings.unwrap().kinds;
    let kind = kinds.into_iter().find(|kind| kind.kind == GUN).unwrap();
    assert_eq!(
        kind.gun.unwrap().powder,
        Some(PowderKindView {
            goods: "powder".into(),
            goods_each: 5,
            damage_per_second: 40
        })
    );
    let ready = PowderView {
        on: true,
        loaded: false,
        missed: false,
    };
    assert_eq!((powder(&sim, id), in_store(&sim)), (ready, 20));

    let first = sets_off(&sim);
    let events = until(&mut sim, |now| now.step == first);
    assert_eq!(loads(&events), [(first, id, true)], "as the wave sets off");
    assert!(powder(&sim, id).loaded);
    assert_eq!(in_store(&sim), 15);

    let events = until(&mut sim, |now| !has_wave(now));
    assert!(loads(&events).is_empty(), "once for each wave");
    let shots = told(&events)
        .into_iter()
        .filter_map(|(_, event)| match event {
            GunEvent::GunFired { damage, loaded, .. } => Some((damage, loaded)),
            _ => None,
        });
    // Four enemies with 100 health each: 40, 40, and the 20 that are left.
    let each = [(40, true), (40, true), (20, true)];
    assert_eq!(shots.collect::<Vec<_>>(), each.repeat(4));
    assert_eq!((powder(&sim, id), in_store(&sim)), (ready, 15));
}

/// The gun that was built first stands further away.
#[test]
fn guns_nearest_to_the_way_of_the_wave_load_first() {
    let mut rules = rules_with_powder();
    powder_rules(&mut rules).goods_each = 20;
    let mut sim = calm_with_powder(rules);
    let far = beside_the_way(&sim, 80, 1500.0);
    let near = beside_the_way(&sim, 60, 700.0);
    let far = gun_at(&mut sim, far);
    let near = gun_at(&mut sim, near);
    let first = sets_off(&sim);
    let events = until(&mut sim, |now| now.step == first);
    assert_eq!(loads(&events), [(first, near, true), (first, far, false)]);
    assert!(powder(&sim, near).loaded && !powder(&sim, far).loaded);
    assert!(!powder(&sim, near).missed && powder(&sim, far).missed);
    let events = until(&mut sim, |now| !has_wave(now));
    assert!(!powder(&sim, far).missed, "it asks again in the next one");
    for (_, event) in told(&events) {
        if let GunEvent::GunFired {
            building, loaded, ..
        } = event
        {
            assert_eq!(loaded, building == near);
        }
    }
}

#[test]
fn a_gun_that_is_not_to_take_powder_leaves_it() {
    let mut sim = calm_with_powder(rules_with_powder());
    let at = beside_the_way(&sim, 80, 700.0);
    let id = gun_at(&mut sim, at);
    let answer = give(&mut sim, set_powder(9, false));
    assert_eq!(answer, refused(RefusedReason::NoSuchBuilding));
    let set = |on| [EventKind::Guns(GunEvent::GunPowderSet { building: id, on })];
    assert_eq!(give(&mut sim, set_powder(id, false)), set(false));
    assert_eq!(give(&mut sim, set_powder(id, false)), set(false));
    assert!(!powder(&sim, id).on);
    let first = sets_off(&sim);
    let events = until(&mut sim, |now| now.step == first + 5);
    assert!(loads(&events).is_empty());
    assert_eq!(in_store(&sim), 20);
    // Once it may, it still loads for this wave, and then it keeps what it has.
    assert_eq!(give(&mut sim, set_powder(id, true)), set(true));
    assert_eq!(loads(&run(&mut sim, 1)), [(first + 6, id, true)]);
    give(&mut sim, set_powder(id, false));
    assert!(powder(&sim, id).loaded);
}

#[test]
fn only_guns_take_powder() {
    let mut sim = whole_line(rules_with_powder());
    let answer = give(&mut sim, set_powder(1, false));
    assert_eq!(answer, refused(RefusedReason::WrongGoods));
}

#[test]
fn a_gun_that_is_set_up_or_moved_during_the_wave_loads_once() {
    let mut rules = rules_with_powder();
    // Slow enough for all of this.
    rules.waves.as_mut().unwrap().marcher.speed_per_second = 200;
    let mut sim = calm_with_powder(rules);
    let at = beside_the_way(&sim, 50, 900.0);
    let to = beside_the_way(&sim, 80, 900.0);
    let first = sets_off(&sim);
    until(&mut sim, |now| now.step == first);
    give(&mut sim, place(GUN, at.0, at.1));
    let id = sim.snapshot().buildings.unwrap().placed.last().unwrap().id;
    give(&mut sim, set_up(1, id));
    let events = until(&mut sim, |now| {
        now.buildings.as_ref().unwrap().placed[0]
            .gun
            .as_ref()
            .unwrap()
            .powder
            .unwrap()
            .loaded
    });
    let set_up_at = told(&events)
        .iter()
        .find_map(|(step, event)| matches!(event, GunEvent::BuildingSetUp { .. }).then_some(*step));
    assert_eq!(loads(&events), [(set_up_at.unwrap() + 1, id, true)]);
    give(&mut sim, move_gun(1, id, to));
    let events = until(&mut sim, |now| {
        let gun = &now.buildings.as_ref().unwrap().placed[0];
        gun.x != at.0 && gun.gun.as_ref().unwrap().setup_steps_left == 0 && gun.y != at.1
    });
    assert!(loads(&events).is_empty());
    assert!(powder(&sim, id).loaded, "moving it keeps the powder");
    assert_eq!(in_store(&sim), 15);
}

#[test]
fn a_broken_gun_takes_no_powder_until_it_is_repaired() {
    let mut sim = calm_with_powder(rules_with_powder());
    let (x, y) = beside_the_way(&sim, 80, 0.0);
    give(&mut sim, place(GUN, x, y));
    let id = sim.snapshot().buildings.unwrap().placed[0].id;
    // The enemies come past, and strike it down.
    until(&mut sim, |now| {
        now.buildings.as_ref().unwrap().placed[0].health == 0
    });
    give(&mut sim, set_up(1, id));
    let events = until(&mut sim, |now| {
        let gun = &now.buildings.as_ref().unwrap().placed[0].gun;
        gun.as_ref().unwrap().setup_steps_left == 0
    });
    assert!(loads(&events).is_empty());
    run(&mut sim, 5);
    assert_eq!(in_store(&sim), 20);
    give(
        &mut sim,
        Order::Buildings(BuildingOrder::RepairBuilding {
            crew: 1,
            building: id,
        }),
    );
    let events = run(&mut sim, 30);
    assert!(matches!(loads(&events)[..], [(_, gun, true)] if gun == id));
}

/// The shipped charges, 5 powder each. Crews go to the shelter only when told to.
fn rules_with_powder_and_charges() -> Rules {
    let mut rules = rules_with_powder();
    let charges = fall_loop::content("charges").replace("\"on\": false,", "");
    rules.charges = Some(serde_json::from_str(&charges).unwrap());
    rules.crews.shelter_after_work = false;
    rules
}

fn all_charges(sim: &Sim) -> slagfall_sim::ChargesView {
    sim.snapshot().charges.unwrap()
}

/// Both want the same powder in the same step.
#[test]
fn guns_come_before_charges_as_a_wave_sets_off() {
    let mut rules = rules_with_powder_and_charges();
    powder_rules(&mut rules).goods_each = 20;
    let mut sim = calm_with_powder(rules);
    let at = beside_the_way(&sim, 80, 700.0);
    let id = gun_at(&mut sim, at);
    let first = sets_off(&sim);
    until(&mut sim, |now| now.step == first - 1);
    give(
        &mut sim,
        Order::Charges(ChargeOrder::FetchCharge {
            crew: 1,
            building: None,
        }),
    );
    let events = run(&mut sim, 50);
    assert_eq!(loads(&events), [(first, id, true)]);
    assert!(sim.snapshot().charges.unwrap().crews.is_empty());
}

/// The pad holds 20 powder, and the wave of fall 4 comes through the fall. With two guns to load,
/// three crews in the shelter get only two charges.
#[test]
fn crews_that_shelter_leave_the_powder_that_guns_need() {
    let run_with = |switched_off: bool| {
        let mut rules = rules_with_powder_and_charges();
        rules.waves.as_mut().unwrap().first_fall = 4;
        rules.falls.blast_radius_per_size = 1;
        let mut sim = calm_with_powder(rules);
        let pad = sim.snapshot().pad;
        gun_at(&mut sim, (pad.x + 1_500, pad.y));
        assert_eq!(all_charges(&sim).kept_for_guns, 5);
        let far = gun_at(&mut sim, (pad.x - 1_500, pad.y));
        assert_eq!(all_charges(&sim).kept_for_guns, 10);
        if switched_off {
            give(&mut sim, set_powder(far, false));
            assert_eq!(
                all_charges(&sim).kept_for_guns,
                5,
                "its share is free at once"
            );
        }
        for crew in 1..=3 {
            give(&mut sim, Order::ShelterCrew { crew });
        }
        until(&mut sim, |now| now.phase == Phase::Salvage);
        sim
    };
    let mut sim = run_with(false);
    assert_eq!(all_charges(&sim).crews, [1, 2]);
    assert_eq!((in_store(&sim), all_charges(&sim).kept_for_guns), (10, 10));
    // The player may still use it all.
    let order = ChargeOrder::FetchCharge {
        crew: 3,
        building: None,
    };
    give(&mut sim, Order::Charges(order));
    run(&mut sim, 1);
    assert_eq!(all_charges(&sim).crews, [1, 2, 3]);
    assert_eq!((in_store(&sim), all_charges(&sim).kept_for_guns), (5, 5));

    let sim = run_with(true);
    assert_eq!(all_charges(&sim).crews, [1, 2, 3]);
}
