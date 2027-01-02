//! Mortars against enemies that stand close together. They need waves, buildings and goods, and
//! are off in the shipped rules.

use super::buildings::place;
use super::chains::{chains, lay, whole_line};
use super::guns::{beside_the_way, finished, move_gun, rules_with_powder, set_powder, set_up};
use super::stores::{FAR, STORE, accept, store_rules, with_charges, with_stores};
use super::waves::{on_show, until, waves, with_fog_of_war};
use super::*;
use slagfall_sim::{
    ChainEvent, ChainOrder, EnemyKind, EnemyKindsRules, GunEvent, Land, LobberRules, LobberView,
    MortarEvent, MortarRules, MortarView, SplitRules, WallOrder, WaveEvent,
};

fn shipped() -> MortarRules {
    let on = |name: &str| match name {
        "mortars" | "waves" | "buildings" | "chains" => {
            content(name).replacen("\"on\": false", "\"on\": true", 1)
        }
        _ => content(name),
    };
    Rules::from_files(on).unwrap().mortars.unwrap()
}

/// The shipped mortar, but cheap, and no gun, and crews that are anywhere at once and rich.
pub(super) fn rules_with_mortars() -> Rules {
    let mut rules = rules_with_powder();
    rules.guns = None;
    rules.mortars = Some(shipped());
    mortars(&mut rules).building.price.metal = 1;
    // Of their own, so that tuning the game never changes what tests expect.
    (mortars(&mut rules).goods_each, mortars(&mut rules).holds) = (2, 10);
    rules.waves.as_mut().unwrap().crew_hits_for_per_second = 0;
    rules
}

fn mortars(rules: &mut Rules) -> &mut MortarRules {
    rules.mortars.as_mut().unwrap()
}

/// The calm of the first wave begins, and the pad and the workshop are full of powder.
fn calm_with_line(rules: Rules) -> Sim {
    let mut sim = whole_line(rules);
    until(&mut sim, |now| now.fall == 3);
    for crew in 1..=3 {
        give(&mut sim, Order::ShelterCrew { crew });
    }
    run(&mut sim, 2);
    assert_eq!(at_pad(&sim), 20);
    sim
}

fn at_pad(sim: &Sim) -> u32 {
    chains(sim).pad[0].count
}

/// Places a mortar, fills it over a belt from the workshop and has crew 1 set it up. Then the drill
/// and the workshop go, so that no more powder comes and the tests can count.
fn mortar_at(sim: &mut Sim, at: (i32, i32)) -> u32 {
    let building = mortar_on_a_belt(sim, at);
    until(sim, |now| {
        let placed = &now.buildings.as_ref().unwrap().placed;
        let mortar = placed.iter().find(|one| one.id == building).unwrap();
        let goods = &now.chains.as_ref().unwrap().works[1].stocks;
        mortar.mortar.as_ref().unwrap().powder == 10 || goods[1].count == 0
    });
    for building in [1, 2] {
        remove(sim, building);
    }
    building
}

fn remove(sim: &mut Sim, building: u32) {
    let order = Order::Buildings(BuildingOrder::RemoveBuilding { building });
    give(sim, order);
}

/// The same with the line still at work.
fn mortar_on_a_belt(sim: &mut Sim, (x, y): (i32, i32)) -> u32 {
    let answer = give(sim, place("mortar", x, y));
    let EventKind::Buildings(BuildingEvent::BuildingPlaced { building, .. }) = answer[0] else {
        panic!("{answer:?}");
    };
    let laid = give(sim, lay(2, Some(building)));
    assert!(
        matches!(laid[0], EventKind::Chains(ChainEvent::BeltLaid { to, .. }) if to == Some(building)),
        "{laid:?}"
    );
    give(sim, set_up(1, building));
    let events = run(sim, 120);
    assert!(finished(&events).contains(&(1, FinishedReason::SetUp)));
    give(sim, Order::ShelterCrew { crew: 1 });
    building
}

fn mortar(sim: &Sim, id: u32) -> MortarView {
    let placed = sim.snapshot().buildings.unwrap().placed;
    let building = placed.into_iter().find(|building| building.id == id);
    building.unwrap().mortar.expect("it is a mortar")
}

fn told(events: &[Event]) -> Vec<(u32, MortarEvent)> {
    let only = events.iter().filter_map(|event| match &event.kind {
        EventKind::Mortars(said) => Some((event.step, said.clone())),
        _ => None,
    });
    only.collect()
}

/// The steps in which it shot.
fn shots(events: &[Event]) -> Vec<u32> {
    let fired = |(step, said)| matches!(said, MortarEvent::MortarFired { .. }).then_some(step);
    told(events).into_iter().filter_map(fired).collect()
}

fn away((x, y): (i32, i32), (to_x, to_y): (i32, i32)) -> f64 {
    f64::from(x - to_x).hypot(f64::from(y - to_y))
}

fn wave_is_over(now: &slagfall_sim::Snapshot) -> bool {
    now.waves.as_ref().unwrap().here.is_none()
}

#[test]
fn a_shell_lands_where_a_walking_machine_is_by_then() {
    let mut sim = calm_with_line(rules_with_mortars());
    let at = beside_the_way(&sim, 100, -1500.0);
    let id = mortar_at(&mut sim, at);
    let mine = sim.snapshot().buildings.unwrap().placed[0].clone();
    let (mut fired, mut landed, mut pairs) = (Vec::new(), 0, 0);
    while !wave_is_over(&sim.snapshot()) {
        let store = mortar(&sim, id).powder;
        let events = sim.advance();
        for (step, said) in told(&events) {
            match said {
                MortarEvent::MortarFired {
                    building,
                    x,
                    y,
                    target_x,
                    target_y,
                    lands_at_step,
                    count,
                    storehouse,
                } => {
                    assert_eq!((building, x, y), (id, mine.x, mine.y));
                    assert_eq!(storehouse, None);
                    assert_eq!((lands_at_step, count), (step + 20, 2));
                    assert_eq!(mortar(&sim, id).powder, store - 2);
                    assert_eq!(at_pad(&sim), 20, "the pad gives it nothing");
                    let far = away((x, y), (target_x, target_y));
                    assert!((1024.0..=3584.0).contains(&far), "{far}");
                    let shell = sim.snapshot().mortars.unwrap().shells[0].clone();
                    assert_eq!((shell.x, shell.y), (target_x, target_y));
                    assert_eq!(shell.lands_at_step, lands_at_step);
                    assert_eq!(mortar(&sim, id).loaded_at_step, step + 60);
                    fired.push((step, target_x, target_y));
                }
                MortarEvent::ShellLanded { x, y, .. } => {
                    assert_eq!(fired.last(), Some(&(step - 20, x, y)));
                    landed += 1;
                    // Exactly those in the blast. What it was meant for is right in its middle, or
                    // two of them are equally far from it.
                    let hits = events.iter().filter_map(|event| match event.kind {
                        EventKind::Waves(WaveEvent::EnemyHurt {
                            building,
                            x: enemy_x,
                            y: enemy_y,
                            damage,
                            ..
                        }) => {
                            assert!(building == Some(id) && damage <= 40);
                            Some(away((x, y), (enemy_x, enemy_y)))
                        }
                        _ => None,
                    });
                    let hits: Vec<f64> = hits.collect();
                    assert!(hits.iter().all(|far| *far <= 384.0));
                    let is_pair = |a: f64| hits.iter().filter(|b| (a - *b).abs() < 2.0).count() > 1;
                    let is_aimed = |far: &f64| *far == 0.0 || is_pair(*far);
                    assert!(hits.iter().any(is_aimed), "{hits:?}");
                    pairs += u32::from(hits.len() == 2 && !hits.contains(&0.0));
                }
                MortarEvent::MortarEmpty { .. } => {}
            }
        }
    }
    // They walk 576 apart, so only a shell between two hits both.
    assert!(landed > 2 && pairs > 0);
    assert!(fired.windows(2).all(|two| two[1].0 - two[0].0 >= 60));
}

#[test]
fn it_aims_at_a_faster_kind_by_that_ones_own_speed() {
    let mut rules = rules_with_mortars();
    let on = content("enemies").replace("\"on\": false,", "");
    let mut kinds: EnemyKindsRules = serde_json::from_str(&on).unwrap();
    (kinds.roofback, kinds.lobber) = (None, None);
    kinds.points_percent = 100;
    let marcher = &mut rules.waves.as_mut().unwrap().marcher;
    // The first wave is all marchers, and the mortar has to be done with them.
    marcher.health = 1;
    let climber = kinds.climber.as_mut().unwrap();
    climber.numbers.speed_per_second = 2 * marcher.speed_per_second;
    // Too far apart for one shell to hit two that walk.
    climber.gap_seconds = 2;
    // So that they come in any wave.
    climber.comes_through_a_fall = true;
    rules.enemies = Some(kinds);
    let mut sim = calm_with_line(rules);
    let at = beside_the_way(&sim, 100, -1500.0);
    let id = mortar_on_a_belt(&mut sim, at);
    until(&mut sim, |now| {
        let here = &now.waves.as_ref().unwrap().here;
        let mut kinds = here.iter().flat_map(|wave| &wave.kinds);
        kinds.any(|one| one.kind == EnemyKind::Climber)
    });
    let mut in_the_middle = 0;
    while !wave_is_over(&sim.snapshot()) {
        let before = waves(&sim).enemies;
        let events = sim.advance();
        for (_, said) in told(&events) {
            let MortarEvent::ShellLanded { x, y, .. } = said else {
                continue;
            };
            let hits = events.iter().filter_map(|event| match event.kind {
                EventKind::Waves(WaveEvent::EnemyHurt {
                    building,
                    enemy,
                    x: enemy_x,
                    y: enemy_y,
                    ..
                }) if building == Some(id) => Some((enemy, (enemy_x, enemy_y))),
                _ => None,
            });
            for (enemy, _) in hits.filter(|(_, place)| *place == (x, y)) {
                let enemy = before.iter().find(|one| one.id == enemy).unwrap();
                let walks = !enemy.at_pad && enemy.at_wall.is_none();
                in_the_middle += u32::from(walks && enemy.kind == EnemyKind::Climber);
            }
        }
    }
    assert!(in_the_middle > 0);
}

#[test]
fn it_knows_that_machines_under_a_roof_walk_slower() {
    let mut rules = rules_with_mortars();
    let on = content("enemies").replace("\"on\": false,", "");
    let mut kinds: EnemyKindsRules = serde_json::from_str(&on).unwrap();
    (kinds.climber, kinds.lobber) = (None, None);
    // No slag hits the mortar while they come, and nobody else breaks it.
    let wave = rules.waves.as_mut().unwrap();
    (wave.through_a_fall_every, wave.gap_seconds) = (0, 3);
    let marcher = &mut wave.marcher;
    marcher.building_damage_per_second = 0;
    let roofback = kinds.roofback.as_mut().unwrap();
    roofback.numbers.building_damage_per_second = 0;
    // So far behind it that only a shell between the two hits both.
    roofback.roof.as_mut().unwrap().keeps_apart = 500;
    // The first wave is all marchers, and the mortar has to be done with it.
    marcher.health = 1;
    rules.enemies = Some(kinds);
    let mut sim = calm_with_line(rules);
    let at = beside_the_way(&sim, 100, -1500.0);
    let id = mortar_on_a_belt(&mut sim, at);
    until(&mut sim, |now| {
        let enemies = &now.waves.as_ref().unwrap().enemies;
        enemies.iter().any(|one| one.covered)
    });
    let mut covered = 0;
    while !wave_is_over(&sim.snapshot()) {
        let before = waves(&sim).enemies;
        let events = sim.advance();
        for (_, said) in told(&events) {
            let MortarEvent::ShellLanded { x, y, .. } = said else {
                continue;
            };
            let hits = events.iter().filter_map(|event| match event.kind {
                EventKind::Waves(WaveEvent::EnemyHurt {
                    building,
                    enemy,
                    x: enemy_x,
                    y: enemy_y,
                    ..
                }) if building == Some(id) => Some((enemy, away((x, y), (enemy_x, enemy_y)))),
                _ => None,
            });
            let hits: Vec<(u32, f64)> = hits.collect();
            // Right on one of them, or halfway between two.
            let is_pair = |a: f64| hits.iter().filter(|(_, b)| (a - b).abs() < 2.0).count() > 1;
            let is_aimed = |far: f64| far == 0.0 || is_pair(far);
            for (enemy, far) in &hits {
                let enemy = before.iter().find(|one| one.id == *enemy).unwrap();
                covered += u32::from(enemy.covered && !enemy.at_pad && is_aimed(*far));
            }
        }
    }
    assert!(covered > 0);
}

#[test]
fn it_aims_where_it_hits_the_most() {
    let mut rules = rules_with_mortars();
    // All come at once and stop at a wall, where they bunch up.
    let walls = content("walls").replacen("\"on\": false,", "", 1);
    let walls = walls.replacen("\"on\": true,", "", 1);
    rules.walls = Some(serde_json::from_str(&walls).unwrap());
    let walls = rules.walls.as_mut().unwrap();
    (walls.health, walls.metal_per_second, walls.health_per_metal) = (1000, 1, 1000);
    walls.slag_reach = 0;
    let mut sim = calm_with_line(rules);
    for side in 0..8 {
        give(
            &mut sim,
            Order::Walls(WallOrder::RaiseWall { crew: 2, side }),
        );
        run(&mut sim, 20);
    }
    // Across the pad from where they come.
    let (x, y) = beside_the_way(&sim, 100, 0.0);
    let (from_x, from_y) = beside_the_way(&sim, 90, 0.0);
    let far = away((x, y), (from_x, from_y));
    let beyond = |to: i32, from: i32| to + (f64::from(to - from) / far * 1000.0) as i32;
    let id = mortar_at(&mut sim, (beyond(x, from_x), beyond(y, from_y)));
    let events = until(&mut sim, wave_is_over);
    let hits_of = |step: u32| {
        let hurt = events.iter().filter(|event| {
            event.step == step
                && matches!(event.kind, EventKind::Waves(WaveEvent::EnemyHurt { building, .. })
                    if building == Some(id))
        });
        hurt.count()
    };
    let landed: Vec<usize> = shots(&events)
        .iter()
        .map(|step| hits_of(step + 20))
        .collect();
    assert!(landed.contains(&4), "{landed:?}");
}

#[test]
fn it_cannot_hit_what_is_close() {
    let mut rules = rules_with_mortars();
    mortars(&mut rules).nearest = 3584;
    mortars(&mut rules).reach = 3585;
    let mut sim = calm_with_line(rules);
    let at = beside_the_way(&sim, 100, -800.0);
    mortar_at(&mut sim, at);
    until(&mut sim, |now| {
        now.waves
            .as_ref()
            .unwrap()
            .enemies
            .iter()
            .any(|one| one.at_pad)
    });
    let events = until(&mut sim, |now| {
        let enemies = &now.waves.as_ref().unwrap().enemies;
        enemies.iter().filter(|one| one.at_pad).count() == 4
    });
    // All four are at the pad, well inside its blind spot.
    let after = run(&mut sim, 100);
    assert!(shots(&after).is_empty(), "{:?}", shots(&events));
    assert_eq!(waves(&sim).enemies.len(), 4);
}

#[test]
fn without_powder_it_is_silent_and_says_so_once() {
    let mut rules = rules_with_mortars();
    mortars(&mut rules).goods_each = 10;
    mortars(&mut rules).damage = 1;
    let mut sim = calm_with_line(rules);
    let at = beside_the_way(&sim, 100, -1500.0);
    let id = mortar_at(&mut sim, at);
    assert!(mortar(&sim, id).has_powder);
    // The next wave comes before this one is beaten.
    let events = until(&mut sim, |now| {
        now.waves.as_ref().unwrap().here.as_ref().unwrap().fall > 3
    });
    let said: Vec<MortarEvent> = told(&events).into_iter().map(|(_, said)| said).collect();
    assert!(
        matches!(
            said[..],
            [
                MortarEvent::MortarFired { count: 10, .. },
                MortarEvent::ShellLanded { .. },
                MortarEvent::MortarEmpty { building, .. },
            ] if building == id
        ),
        "{said:?}"
    );
    let now = mortar(&sim, id);
    assert!(!now.has_powder && now.powder == 0);
    assert_eq!(at_pad(&sim), 20, "it never takes what the pad has");
}

/// Mortar 3 and storehouse 4 are full, and no more powder comes. What each shot of a wave took,
/// and from which storehouse, until the mortar said that it was empty.
fn shots_beside_a_store(reach: i32) -> Vec<(u32, Option<u32>)> {
    let mut rules = with_stores(rules_with_mortars());
    store_rules(&mut rules).kinds[0].reach = reach;
    // Room for two shells, or both are not full in time.
    mortars(&mut rules).holds = 4;
    // Or the wave is over before the powder is.
    mortars(&mut rules).damage = 1;
    rules.pad.health = 10_000;
    let mut sim = calm_with_line(rules);
    let (x, y) = beside_the_way(&sim, 100, -1500.0);
    let id = mortar_on_a_belt(&mut sim, (x, y));
    let placed = give(&mut sim, place(STORE, x, y + 768));
    assert!(
        matches!(
            placed[0],
            EventKind::Buildings(BuildingEvent::BuildingPlaced { building: 4, .. })
        ),
        "{placed:?}"
    );
    give(&mut sim, lay(2, Some(4)));
    let in_store = |now: &slagfall_sim::Snapshot| {
        now.chains.as_ref().unwrap().stores.as_ref().unwrap()[0].stocks[0].count
    };
    let powder = |now: &slagfall_sim::Snapshot| {
        let placed = &now.buildings.as_ref().unwrap().placed;
        let mortar = placed.iter().find(|one| one.id == id).unwrap();
        let mortar = mortar.mortar.as_ref().unwrap();
        (mortar.powder, mortar.has_powder)
    };
    until(&mut sim, |now| {
        let wave = now.waves.as_ref().unwrap();
        assert!(wave.enemies.is_empty(), "it has to be full in time");
        powder(now).0 == 4 && in_store(now) == 10
    });
    for building in [1, 2] {
        remove(&mut sim, building);
    }
    assert!(mortar(&sim, id).has_powder);
    let (mut shots, mut is_empty) = (Vec::new(), false);
    let events = until(&mut sim, |now| {
        if (1..10).contains(&in_store(now)) {
            assert_eq!(powder(now), (0, true));
        }
        wave_is_over(now)
    });
    for (_, said) in told(&events) {
        match said {
            MortarEvent::MortarFired {
                count, storehouse, ..
            } => {
                assert!(!is_empty);
                shots.push((count, storehouse));
            }
            MortarEvent::MortarEmpty { .. } => is_empty = true,
            MortarEvent::ShellLanded { .. } => {}
        }
    }
    let from_store = shots.iter().filter(|(_, store)| store.is_some()).count();
    assert_eq!(
        in_store(&sim.snapshot()),
        10 - 2 * u32::try_from(from_store).unwrap()
    );
    assert_eq!(at_pad(&sim), 20, "it never takes what the pad has");
    assert!(is_empty && !mortar(&sim, id).has_powder);
    shots
}

#[test]
fn a_storehouse_in_reach_feeds_it_once_its_own_powder_is_gone() {
    let shots = shots_beside_a_store(768);
    let own = [(2, None); 2];
    assert_eq!(shots, [own.to_vec(), vec![(2, Some(4)); 5]].concat());
    assert_eq!(shots_beside_a_store(767), own);
}

#[test]
fn an_explosion_may_not_break_a_whole_mortar() {
    let mut rules = with_stores(rules_with_mortars());
    store_rules(&mut rules).explosion.damage_each = 4;
    let error = Sim::new(1, rules, Region::flat()).err().unwrap();
    assert!(error.contains("breaks a mortar with 40 health"), "{error}");
}

#[test]
fn it_says_so_again_when_a_wave_follows_one_that_was_not_beaten() {
    let mut rules = rules_with_mortars();
    mortars(&mut rules).goods_each = 10;
    mortars(&mut rules).damage = 1;
    let mut sim = calm_with_line(rules);
    let at = beside_the_way(&sim, 100, -1500.0);
    let id = mortar_at(&mut sim, at);
    let empty_in = |sim: &mut Sim, fall: u32| {
        let of_fall = |now: &slagfall_sim::Snapshot| {
            let here = now.waves.as_ref().unwrap().here.as_ref();
            here.expect("one wave follows another").fall == fall
        };
        let events = until(sim, |now| !of_fall(now));
        let said = told(&events).into_iter();
        said.filter(|(_, said)| matches!(said, MortarEvent::MortarEmpty { .. }))
            .count()
    };
    assert_eq!(empty_in(&mut sim, 3), 1);
    let next = waves(&sim).here.unwrap().fall;
    assert_eq!(empty_in(&mut sim, next), 1);
    assert!(mortar(&sim, id).powder == 0 && sim.outcome().is_none());
}

#[test]
fn the_player_can_keep_it_from_taking_powder() {
    let mut sim = calm_with_line(rules_with_mortars());
    let at = beside_the_way(&sim, 100, -1500.0);
    let id = mortar_at(&mut sim, at);
    let set = |on| vec![EventKind::Guns(GunEvent::GunPowderSet { building: id, on })];
    assert_eq!(give(&mut sim, set_powder(id, false)), set(false));
    assert!(!mortar(&sim, id).powder_on);
    until(&mut sim, |now| {
        !now.waves.as_ref().unwrap().enemies.is_empty()
    });
    let events = run(&mut sim, 60);
    assert_eq!(told(&events), []);
    assert_eq!(mortar(&sim, id).powder, 10);
    assert_eq!(give(&mut sim, set_powder(id, true)), set(true));
    let events = until(&mut sim, wave_is_over);
    assert!(!shots(&events).is_empty() && mortar(&sim, id).powder < 10);
}

#[test]
fn a_shell_spares_crews_and_buildings() {
    let mut rules = rules_with_mortars();
    mortars(&mut rules).blast_radius = MAP_SIZE;
    // Nobody but the shells could do any harm.
    let marcher = &mut rules.waves.as_mut().unwrap().marcher;
    (
        marcher.crew_damage_per_second,
        marcher.building_damage_per_second,
    ) = (0, 0);
    let mut sim = calm_with_line(rules);
    let at = beside_the_way(&sim, 100, -1500.0);
    let id = mortar_at(&mut sim, at);
    let (x, y) = beside_the_way(&sim, 50, 300.0);
    give(&mut sim, move_crew(2, x, y));
    let health = health_of_crews(&sim);
    let events = until(&mut sim, wave_is_over);
    assert!(!shots(&events).is_empty());
    assert_eq!(health_of_crews(&sim), health);
    let placed = sim.snapshot().buildings.unwrap().placed;
    assert!(
        placed
            .iter()
            .all(|one| one.id == id && one.health == one.max_health)
    );
}

#[test]
fn it_is_silent_until_it_is_set_up_again_after_a_move() {
    let mut sim = calm_with_line(rules_with_mortars());
    let at = beside_the_way(&sim, 100, -1500.0);
    let id = mortar_at(&mut sim, at);
    until(&mut sim, |now| {
        !now.mortars.as_ref().unwrap().shells.is_empty()
    });
    let to = beside_the_way(&sim, 100, -2600.0);
    assert_eq!(sim.move_spot(id, to.0, to.1).unwrap().refused, None);
    let powder = mortar(&sim, id).powder;
    give(&mut sim, move_gun(1, id, to));
    let steps_left = |now: &slagfall_sim::Snapshot| {
        let mortar = now.buildings.as_ref().unwrap().placed[0].mortar.clone();
        mortar.unwrap().setup_steps_left
    };
    let mut events = until(&mut sim, |now| steps_left(now) > 0);
    events.extend(until(&mut sim, |now| steps_left(now) == 0));
    // The shell in the air still lands.
    assert!(matches!(
        told(&events)[..],
        [(_, MortarEvent::ShellLanded { .. })]
    ));
    assert!(events.iter().any(|event| matches!(
        event.kind,
        EventKind::Guns(GunEvent::BuildingPacked { building, .. }) if building == id
    )));
    assert_eq!(mortar(&sim, id).powder, powder, "what is inside stays");
}

#[test]
fn a_belt_fills_it_while_it_may_take_powder() {
    let mut sim = calm_with_line(rules_with_mortars());
    assert_eq!(sim.belt_ends(1), [Some(2)]);
    let at = beside_the_way(&sim, 100, -1500.0);
    let id = mortar_on_a_belt(&mut sim, at);
    assert_eq!(sim.belt_ends(1), [Some(2)], "it takes no sulphur");
    assert_eq!(sim.belt_ends(2), [Some(id), None]);
    let before = mortar(&sim, id).powder;
    assert!(before < 10);
    give(&mut sim, set_powder(id, false));
    run(&mut sim, 20);
    assert_eq!(mortar(&sim, id).powder, before);
    give(&mut sim, set_powder(id, true));
    run(&mut sim, 20);
    assert!(mortar(&sim, id).powder > before);

    // Carrying it away takes its belt, and no other.
    let to = beside_the_way(&sim, 100, -2600.0);
    give(&mut sim, move_gun(1, id, to));
    let events = until(&mut sim, |now| now.chains.as_ref().unwrap().belts.len() < 3);
    let gone = events.iter().filter_map(|event| match event.kind {
        EventKind::Chains(ChainEvent::BeltRemoved { belt, .. }) => Some(belt),
        _ => None,
    });
    assert_eq!(gone.collect::<Vec<_>>(), [3]);
    let packed =
        |event: &Event| matches!(event.kind, EventKind::Guns(GunEvent::BuildingPacked { .. }));
    assert!(events.iter().any(packed));
    let laid = give(&mut sim, lay(2, Some(id)));
    assert!(
        matches!(laid[0], EventKind::Chains(ChainEvent::BeltLaid { .. })),
        "{laid:?}"
    );
    let (sim, _) = Sim::load(&sim.save("test", Land::Flat)).unwrap();
    assert_eq!(chains(&sim).belts[2].to, Some(id));
}

/// The Mortar gets nothing either way, so it loses nothing.
#[test]
fn no_place_slows_a_mortar_that_gets_nothing() {
    let mut rules = with_charges(with_stores(rules_with_mortars()));
    mortars(&mut rules).holds = 200;
    let mut sim = calm_with_line(rules);
    accept(&mut sim, place(STORE, FAR.0, FAR.1));
    accept(&mut sim, lay(2, Some(3)));
    let at = beside_the_way(&sim, 100, -1500.0);
    let id = mortar_on_a_belt(&mut sim, at);
    let places = |sim: &Sim| missed(sim).iter().map(|one| one.0).collect::<Vec<_>>();
    assert_eq!(places(&sim), [None, Some(2), Some(3)]);
    // What is left in the workshop still goes there.
    remove(&mut sim, 1);
    while !missed(&sim).is_empty() {
        run(&mut sim, 1);
    }
    let now = mortar(&sim, id).powder;
    assert!(now < 200);
    run(&mut sim, 50);
    assert_eq!(mortar(&sim, id).powder, now);
}

/// The places, and what is missed there.
fn missed(sim: &Sim) -> Vec<(Option<u32>, u32, u32)> {
    let places = sim.snapshot().charges.unwrap().mortars_need.unwrap();
    let all = places.iter();
    all.map(|one| (one.building, one.mortars, one.count))
        .collect()
}

#[test]
fn it_says_where_taking_powder_slows_its_supply() {
    let mut rules = with_charges(rules_with_mortars());
    rules.splits = Some(SplitRules { metal: 1 });
    mortars(&mut rules).holds = 200;
    let mut sim = calm_with_line(rules);
    assert_eq!(missed(&sim), [], "there is none yet");
    let at = beside_the_way(&sim, 100, -1500.0);
    let id = mortar_on_a_belt(&mut sim, at);
    let lacks = 200 - mortar(&sim, id).powder;
    assert!(lacks > 0);
    let both = [(None, 1, lacks), (Some(2), 1, lacks)];
    assert_eq!(missed(&sim), both);

    give(&mut sim, set_powder(id, false));
    assert_eq!(missed(&sim), [], "it takes none now");
    give(&mut sim, set_powder(id, true));
    assert_eq!(missed(&sim), both);

    let first = |on| Order::Chains(ChainOrder::SetBeltFirst { belt: 3, on });
    give(&mut sim, first(true));
    assert_eq!(missed(&sim), both[1..], "the pad gets only what it leaves");
    give(&mut sim, first(false));

    // Of two belts to it, one that comes first is enough.
    give(&mut sim, lay(2, Some(id)));
    assert_eq!(missed(&sim).len(), 2);
    give(&mut sim, first(true));
    run(&mut sim, 200);
    assert_eq!(missed(&sim).len(), 1, "{:?}", missed(&sim));
    give(&mut sim, first(false));
    give(&mut sim, Order::Chains(ChainOrder::RemoveBelt { belt: 4 }));
    let lacks = 200 - mortar(&sim, id).powder;
    let both = [(None, 1, lacks), (Some(2), 1, lacks)];
    assert_eq!(missed(&sim), both);

    // Without the belt home, the pad has nothing to do with it.
    let take_up = |belt| Order::Chains(ChainOrder::RemoveBelt { belt });
    give(&mut sim, take_up(2));
    assert_eq!(missed(&sim), both[1..]);
    give(&mut sim, lay(2, None));
    assert_eq!(missed(&sim), both[1..], "nor while it is being laid");
    give(&mut sim, take_up(3));
    assert_eq!(missed(&sim), [], "nothing comes anyway");
}

#[test]
fn a_full_mortar_misses_nothing() {
    let mut sim = calm_with_line(with_charges(rules_with_mortars()));
    let at = beside_the_way(&sim, 100, -1500.0);
    let id = mortar_on_a_belt(&mut sim, at);
    until(&mut sim, |now| {
        let placed = &now.buildings.as_ref().unwrap().placed;
        let one = placed.iter().find(|one| one.id == id).unwrap();
        one.mortar.as_ref().unwrap().powder == 10
    });
    assert_eq!(missed(&sim), []);
}

#[test]
fn a_storehouse_on_the_same_workshop_counts_and_mortars_add_up() {
    let mut rules = with_charges(with_stores(rules_with_mortars()));
    mortars(&mut rules).holds = 200;
    let mut sim = calm_with_line(rules);
    accept(&mut sim, place(STORE, FAR.0, FAR.1));
    accept(&mut sim, lay(2, Some(3)));
    let near = beside_the_way(&sim, 100, -1500.0);
    let one = mortar_on_a_belt(&mut sim, near);
    let far = beside_the_way(&sim, 100, -2600.0);
    let other = mortar_on_a_belt(&mut sim, far);
    let lacks = 400 - mortar(&sim, one).powder - mortar(&sim, other).powder;
    let places = [None, Some(2), Some(3)];
    assert_eq!(missed(&sim), places.map(|place| (place, 2, lacks)));
}

#[test]
fn a_shell_lands_although_the_mortar_is_gone() {
    let mut sim = calm_with_line(rules_with_mortars());
    let at = beside_the_way(&sim, 100, -1500.0);
    let id = mortar_at(&mut sim, at);
    until(&mut sim, |now| {
        !now.mortars.as_ref().unwrap().shells.is_empty()
    });
    remove(&mut sim, id);
    let (mut sim, _) = Sim::load(&sim.save("test", Land::Flat)).unwrap();
    let events = until(&mut sim, wave_is_over);
    assert!(matches!(
        told(&events)[..],
        [(_, MortarEvent::ShellLanded { building, .. })] if building == id
    ));
}

#[test]
fn it_never_aims_at_what_the_player_cannot_see() {
    let play = |rules: Rules| {
        let mut sim = calm_with_line(rules);
        let at = beside_the_way(&sim, 100, -1200.0);
        mortar_at(&mut sim, at);
        sim
    };
    let mut rules = rules_with_mortars();
    mortars(&mut rules).reach = MAP_SIZE;
    let mut open = play(rules.clone());
    // Less than any wave has to walk.
    rules = with_fog_of_war(rules, 14);
    let mut fog = play(rules);
    let first = |sim: &mut Sim| {
        let events = until(sim, |now| !now.mortars.as_ref().unwrap().shells.is_empty());
        shots(&events)[0]
    };
    let early = first(&mut open);
    let mut unseen = 0;
    while fog.snapshot().mortars.unwrap().shells.is_empty() {
        let before = on_show(&fog);
        let events = fog.advance();
        if !shots(&events).is_empty() {
            assert!(!before.is_empty() || !on_show(&fog).is_empty());
        } else if on_show(&fog).is_empty() {
            unseen += 1;
        }
    }
    assert!(unseen > 0 && fog.step() > early);
}

#[test]
fn what_it_needs_is_named_in_the_error() {
    let refusal = |off: &str, place: &str, value: serde_json::Value| {
        Rules::from_files(|name| {
            let mut file: serde_json::Value = serde_json::from_str(&content(name)).unwrap();
            if ["mortars", "waves", "buildings", "chains", "guns"].contains(&name) {
                // Guns need waves too, and would complain first.
                file["on"] = (name != off && (name != "guns" || off != "waves")).into();
            }
            if name == "guns" {
                file["powder"]["on"] = false.into();
            }
            if name == "mortars" && !place.is_empty() {
                *file.pointer_mut(place).unwrap() = value.clone();
            }
            file.to_string()
        })
        .err()
    };
    assert_eq!(refusal("", "", 0.into()), None);
    assert_eq!(refusal("guns", "", 0.into()), None, "it needs no gun");
    for (off, place, value, named) in [
        ("waves", "", 0.into(), "waves.json"),
        ("chains", "", 0.into(), "chains.json"),
        ("", "/goods", "plates".into(), "plates"),
        ("", "/building/name", "ground_gun".into(), "given twice"),
        ("", "/nearest", 3585.into(), "nearest"),
        ("", "/flight_seconds", 0.into(), "flight_seconds"),
        ("", "/goods_each", 21.into(), "goods_each"),
        ("", "/holds", 0.into(), "holds"),
    ] {
        let error = refusal(off, place, value).unwrap();
        assert!(
            error.starts_with("mortars.json: ") && error.contains(named),
            "{error}"
        );
    }
}

/// Of the shells shot while every lobber stood to throw, or while every one walked away: how many
/// there were, and how many landed right on one.
fn shells_on_lobbers(shells: u32, is_so: fn(&LobberView) -> bool) -> (u32, u32) {
    let mut rules = rules_with_mortars();
    let on = content("enemies").replace("\"on\": false,", "");
    let mut kinds: EnemyKindsRules = serde_json::from_str(&on).unwrap();
    (kinds.roofback, kinds.climber) = (None, None);
    kinds.points_percent = 100;
    // The mortar has to be done with the marchers, but not with these.
    kinds.lobber.as_mut().unwrap().numbers.health = 1_000;
    rules.waves.as_mut().unwrap().marcher.health = 1;
    rules.enemies = Some(kinds);
    let on = content("lobbers").replacen("\"on\": false,", "", 1);
    let mut lobbers: LobberRules = serde_json::from_str(&on).unwrap();
    (lobbers.shells, lobbers.throws_every_seconds) = (shells, 1);
    rules.lobbers = Some(lobbers);
    // It stands beyond the pad, has to outlast the falls and needs powder until they leave.
    mortars(&mut rules).reach = 6_000;
    mortars(&mut rules).building.health = 10_000;
    mortars(&mut rules).goods_each = 1;
    let mut sim = calm_with_line(rules);
    let at = beside_the_way(&sim, 100, -1500.0);
    mortar_on_a_belt(&mut sim, at);
    until(&mut sim, |now| {
        let here = &now.waves.as_ref().unwrap().here;
        let mut kinds = here.iter().flat_map(|wave| &wave.kinds);
        kinds.any(|one| one.kind == EnemyKind::Lobber)
    });
    let (mut lands_at, mut shot, mut right) = (None, 0, 0);
    while !wave_is_over(&sim.snapshot()) {
        let events = sim.advance();
        let now = sim.snapshot();
        let (enemies, lobbers) = (now.waves.unwrap().enemies, now.lobbers.unwrap().all);
        for (step, said) in told(&events) {
            match said {
                MortarEvent::MortarFired { lands_at_step, .. } if lobbers.iter().all(is_so) => {
                    shot += 1;
                    lands_at = Some(lands_at_step);
                }
                MortarEvent::ShellLanded { x, y, .. } if lands_at == Some(step) => {
                    right += u32::from(enemies.iter().any(|one| (one.x, one.y) == (x, y)));
                }
                _ => {}
            }
        }
    }
    (shot, right)
}

#[test]
fn it_aims_at_a_lobber_where_it_stands_to_throw() {
    let (shot, right) = shells_on_lobbers(100, |lobber| lobber.stands);
    assert!(shot > 0);
    assert_eq!(right, shot);
}

#[test]
fn it_aims_at_a_lobber_that_walks_away_where_it_will_be() {
    let (shot, right) = shells_on_lobbers(1, |lobber| lobber.shells == 0);
    assert!(shot > 0);
    // None was shot at one that had left before the shell came down.
    assert_eq!(right, shot);
}
