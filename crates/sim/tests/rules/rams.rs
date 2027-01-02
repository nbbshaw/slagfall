//! Rams, which players know as ram rigs. Slag does no harm here unless a test says so.

use super::fighters::{fighter, fighters, on_the_way, rules_with_fighters, send, with_metal};
use super::waves::{until, waves};
use super::ways::SEED;
use super::*;
use slagfall_sim::{FighterEvent, Land, RamEvent, RamOrder, RoughRules, WaveEvent, ZoneView};

/// Numbers of their own, so that tuning the game never changes what tests expect.
fn rules_with_rams() -> Rules {
    let mut rules = rules_with_fighters();
    let on = |name: &str| match name {
        "rams" | "fighters" | "waves" => content(name).replacen("\"on\": false", "\"on\": true", 1),
        _ => content(name),
    };
    rules.rams = Rules::from_files(on).unwrap().rams;
    let rams = rules.rams.as_mut().unwrap();
    rams.metal_cost = 30;
    rams.health = 200;
    rams.reach = 512;
    rams.shove = 768;
    rams.shove_every_seconds = 4;
    rams.again_after_seconds = 6;
    rams.damage = 20;
    rams.zone_within = 1280;
    // Only rams do anything to enemies here, and the free fighter stays out of their way.
    rules.fighters.as_mut().unwrap().damage_per_second = 0;
    rules.fighters.as_mut().unwrap().speed_per_second = 2000;
    rules
}

fn buy(sim: &mut Sim) -> Vec<EventKind> {
    give(sim, Order::Rams(RamOrder::BuyRam))
}

fn told(events: &[Event]) -> Vec<(u32, RamEvent)> {
    let only = events.iter().filter_map(|event| match &event.kind {
        EventKind::Rams(said) => Some((event.step, said.clone())),
        _ => None,
    });
    only.collect()
}

/// The calm of the first wave, with this many rams on its way, this far from the outpost. They
/// are fighters 2 and 3.
fn calm_with_rams(rules: Rules, count: u32, away: i32) -> Sim {
    let mut sim = with_metal(rules);
    for _ in 0..count {
        buy(&mut sim);
    }
    until(&mut sim, |now| (now.fall, now.phase) == (3, Phase::Calm));
    let (x, y) = on_the_way(&sim, &waves(&sim).here.unwrap(), away);
    for id in 2..2 + count {
        send(&mut sim, &[id], x, y);
    }
    sim
}

fn far(from: (i32, i32), to: (i32, i32)) -> f64 {
    f64::from(from.0 - to.0).hypot(f64::from(from.1 - to.1))
}

#[test]
fn without_the_feature_there_are_none() {
    let mut sim = sim_with(1, rules_with_fighters());
    assert_eq!(sim.snapshot().rams, None);
    let reason = RefusedReason::SwitchedOff;
    assert_eq!(buy(&mut sim), [EventKind::OrderRefused { reason }]);
}

#[test]
fn they_need_fighters_and_numbers_that_make_sense() {
    let mut rules = rules_with_rams();
    rules.fighters = None;
    assert!(Sim::new(1, rules, Region::flat()).is_err());
    for (from, to, named) in [
        ("\"metal_cost\": 90", "\"metal_cost\": 0", "metal_cost is 0"),
        ("\"health\": 200", "\"health\": 29", "health is 29"),
        ("\"shove\": 768", "\"shove\": 0", "shove is 0"),
        ("every_seconds\": 4", "every_seconds\": 0", "every_seconds"),
        ("after_seconds\": 6", "after_seconds\": 0", "after_seconds"),
    ] {
        assert!(content("rams").contains(from), "no {from}");
        let error = Rules::from_files(|name| match name {
            "waves" | "fighters" => content(name).replacen("\"on\": false", "\"on\": true", 1),
            "rams" => content(name)
                .replacen("\"on\": false", "\"on\": true", 1)
                .replacen(from, to, 1),
            _ => content(name),
        })
        .unwrap_err();
        assert!(error.starts_with("rams.json: "), "{error}");
        assert!(error.contains(named), "{error}");
    }
}

#[test]
fn one_is_bought_like_a_fighter_and_takes_a_place_among_them() {
    let mut sim = with_metal(rules_with_rams());
    let pad = sim.snapshot().pad;
    let ready_at_step = sim.step() + 50;
    let bought = RamEvent::RamBought {
        metal: 30,
        x: pad.x,
        y: pad.y,
        ready_at_step,
    };
    assert_eq!(buy(&mut sim), [EventKind::Rams(bought)]);
    assert_eq!(sim.snapshot().metal, 70);
    let view = |sim: &Sim| sim.snapshot().rams.unwrap();
    assert_eq!(view(&sim).ready_at_steps, [ready_at_step]);
    // The free fighter, the ram on order and one more are all there can be.
    give(
        &mut sim,
        Order::Fighters(slagfall_sim::FighterOrder::BuyFighter),
    );
    let reason = RefusedReason::TooManyFighters;
    assert_eq!(buy(&mut sim), [EventKind::OrderRefused { reason }]);
    let events = run(&mut sim, 50);
    let ready = told(&events);
    assert!(
        matches!(ready[..], [(step, RamEvent::RamReady { .. })] if step == ready_at_step),
        "{ready:?}"
    );
    // The fighter that was ordered in the same step comes first.
    assert_eq!(view(&sim).all.len(), 1);
    assert_eq!(view(&sim).all[0].fighter, 3);
    let health = fighters(&sim).all.into_iter().map(|one| one.health);
    assert_eq!(health.collect::<Vec<_>>(), [100, 100, 200]);
}

#[test]
fn it_shoves_an_enemy_back_along_its_way() {
    let mut sim = calm_with_rams(rules_with_rams(), 1, 2500);
    let wave = waves(&sim).here.unwrap();
    let first = loop {
        let events = sim.advance();
        if let Some(first) = told(&events).into_iter().next() {
            // It hits as it shoves, and where the enemy ends up.
            let RamEvent::EnemyShoved { to_x, to_y, .. } = first.1 else {
                panic!("{first:?}");
            };
            let hurt = events.iter().any(|event| {
                matches!(event.kind, EventKind::Waves(WaveEvent::EnemyHurt {
                    fighter: Some(2), damage: 20, health: 80, x, y, ..
                }) if (x, y) == (to_x, to_y))
            });
            assert!(hurt, "{events:?}");
            break first;
        }
    };
    let (step, shoved) = first;
    let RamEvent::EnemyShoved {
        fighter: ram,
        x,
        y,
        enemy,
        from_x,
        from_y,
        to_x,
        to_y,
        zone,
    } = shoved
    else {
        panic!("{shoved:?}");
    };
    assert_eq!((ram, zone), (2, None));
    let one = fighter(&sim, 2);
    assert_eq!((one.x, one.y), (x, y));
    assert!(far((x, y), (from_x, from_y)) <= 512.0);
    // Flat land, so the way is one line.
    let start = (wave.route[0].x, wave.route[0].y);
    let (before, after) = (far(start, (from_x, from_y)), far(start, (to_x, to_y)));
    assert!((before - after - 768.0).abs() < 3.0, "{before} {after}");
    let shown = waves(&sim).enemies.into_iter().find(|one| one.id == enemy);
    assert_eq!(shown.map(|one| (one.x, one.y)), Some((to_x, to_y)));
    // It can shove again after four seconds, and this enemy comes back meanwhile.
    let next = sim.snapshot().rams.unwrap().all[0].shoves_from_step;
    assert_eq!(next, step + 40);
    let events = run(&mut sim, 60);
    let steps: Vec<u32> = told(&events).iter().map(|(step, _)| *step).collect();
    assert_eq!(steps[0], step + 40);
}

/// Two rams that took turns with one enemy would hold it away for ever.
#[test]
fn no_ram_shoves_the_same_enemy_again_too_soon() {
    let mut rules = rules_with_rams();
    rules.waves.as_mut().unwrap().first_count = 1;
    rules.rams.as_mut().unwrap().damage = 0;
    rules.fighters.as_mut().unwrap().wreck_metal = 0;
    let mut sim = calm_with_rams(rules, 2, 2500);
    let mut shoves = Vec::new();
    while shoves.len() < 5 {
        for (step, said) in told(&sim.advance()) {
            if let RamEvent::EnemyShoved { enemy, fighter, .. } = said {
                shoves.push((step, enemy, fighter));
            }
        }
    }
    for pair in shoves.windows(2) {
        assert_eq!(pair[0].1, pair[1].1, "{shoves:?}");
        assert!(pair[1].0 - pair[0].0 >= 60, "{shoves:?}");
    }
    assert!(shoves.iter().any(|shove| shove.2 == 2));
}

#[test]
fn an_enemy_stops_for_it_and_it_mends_up_to_its_own_health() {
    let mut rules = rules_with_rams();
    let waves_rules = rules.waves.as_mut().unwrap();
    waves_rules.marcher.crew_damage_per_second = 45;
    let mut sim = calm_with_rams(rules, 1, 2500);
    let home = until(&mut sim, |now| {
        now.fighters.as_ref().unwrap().all[1].home.is_some()
    });
    let hits = home.iter().filter(|event| {
        matches!(
            event.kind,
            EventKind::Fighters(FighterEvent::EnemyHitFighter { fighter: 2, .. })
        )
    });
    // 200 health, and it goes home under 30.
    assert_eq!((hits.count(), fighter(&sim, 2).health), (4, 20));
    until(&mut sim, |now| {
        let ram = &now.fighters.as_ref().unwrap().all[1];
        ram.home.is_none()
    });
    assert_eq!(fighter(&sim, 2).health, 200);
}

/// Every step in which a ram shoves towards a zone, over a few runs with slag among the enemies:
/// the zones the player saw before it, the event, and whether any ram was credited.
fn shoves_to_zones(rules: &Rules) -> (Vec<(Vec<ZoneView>, RamEvent)>, u32) {
    let (mut shoves, mut credits) = (Vec::new(), 0);
    for seed in 1..40 {
        let mut rules = rules.clone();
        rules.crews.speed_per_second = MAP_SIZE;
        rules.crews.gather_per_second = 100;
        rules.salvage.old_pile_metal = 100;
        rules.waves.as_mut().unwrap().through_a_fall_every = 1;
        let mut sim = sim_with(seed, rules);
        give(&mut sim, Order::Gather { crew: 1, pile: 1 });
        until(&mut sim, |now| now.metal >= 30);
        buy(&mut sim);
        until(&mut sim, |now| (now.fall, now.phase) == (3, Phase::Fall));
        let (x, y) = on_the_way(&sim, &waves(&sim).here.unwrap(), 2000);
        send(&mut sim, &[2], x, y);
        while sim.snapshot().phase == Phase::Fall {
            let zones = sim.snapshot().zones;
            let events = sim.advance();
            for (_, said) in told(&events) {
                match said {
                    RamEvent::EnemyShoved { zone: Some(_), .. } => {
                        shoves.push((zones.clone(), said));
                    }
                    RamEvent::ShovedEnemyWrecked { enemy, .. } => {
                        credits += 1;
                        assert!(events.iter().any(|event| {
                            matches!(event.kind, EventKind::Waves(WaveEvent::EnemyWrecked {
                                enemy: wrecked, zone: Some(_), ..
                            }) if wrecked == enemy)
                        }));
                    }
                    _ => {}
                }
            }
        }
    }
    (shoves, credits)
}

fn rules_with_slag_on_enemies() -> Rules {
    let mut rules = rules_with_rams();
    rules.falls.blast_radius_per_size = 512;
    rules.crews.damage_per_size = 0;
    rules.pad.damage_per_size = 0;
    rules.fighters.as_mut().unwrap().damage_per_size = 0;
    rules.waves.as_mut().unwrap().marcher.damage_per_size = 100;
    // None at the pad, so that no zone is covered.
    rules.shields.start.clear();
    rules
}

/// Checks one shove against what the snapshot said of the zone it names, and gives that zone.
fn check_aim<'a>(zones: &'a [ZoneView], shove: &RamEvent) -> &'a ZoneView {
    let RamEvent::EnemyShoved {
        from_x,
        from_y,
        to_x,
        to_y,
        zone: Some(zone),
        ..
    } = *shove
    else {
        panic!("{shove:?}");
    };
    let aim = zones.iter().find(|one| one.zone == zone).unwrap();
    let (from, to, middle) = ((from_x, from_y), (to_x, to_y), (aim.x, aim.y));
    assert!(far(from, middle) <= 1281.0, "{shove:?}");
    // Straight towards the middle that the player sees, and no further than that.
    let expected = (far(from, middle) - 768.0).max(0.0);
    assert!(
        (far(to, middle) - expected).abs() < 3.0,
        "{shove:?} {aim:?}"
    );
    aim
}

#[test]
fn it_shoves_towards_a_landing_zone_that_is_near() {
    let (shoves, credits) = shoves_to_zones(&rules_with_slag_on_enemies());
    assert!(shoves.len() > 5, "only {}", shoves.len());
    assert!(credits > 0);
    for (zones, shove) in &shoves {
        let aim = check_aim(zones, shove);
        let RamEvent::EnemyShoved { from_x, from_y, .. } = *shove else {
            unreachable!();
        };
        let nearest = zones
            .iter()
            .map(|one| far((from_x, from_y), (one.x, one.y)));
        let nearest = nearest.fold(f64::MAX, f64::min);
        assert!(far((from_x, from_y), (aim.x, aim.y)) - nearest < 2.0);
    }
}

/// It knows no more than the player, and takes a rough area only if nothing exact is in reach.
#[test]
fn it_goes_by_what_the_player_knows_of_a_rough_area() {
    let mut rules = rules_with_slag_on_enemies();
    rules.falls.rough = Some(RoughRules {
        first_fall: 1,
        radius: 1536,
        exact_seconds: 10,
    });
    let (shoves, _) = shoves_to_zones(&rules);
    let (mut rough, mut exact) = (0, 0);
    for (zones, shove) in &shoves {
        let aim = zones.iter().find(|one| {
            matches!(*shove, RamEvent::EnemyShoved { zone: Some(zone), .. } if zone == one.zone)
        });
        let aim = aim.unwrap();
        if !aim.rough {
            exact += 1;
            check_aim(zones, shove);
            continue;
        }
        rough += 1;
        let RamEvent::EnemyShoved { from_x, from_y, .. } = *shove else {
            unreachable!();
        };
        let near = |one: &&ZoneView| far((from_x, from_y), (one.x, one.y)) < 1279.0;
        let mut others = zones.iter().filter(|one| !one.rough).filter(near);
        assert_eq!(others.next(), None, "{shove:?}");
    }
    assert!(rough > 0 && exact > 0, "{rough} {exact}");
}

/// The places that a walker comes past on a straight line, one unit apart.
fn line(from: (i32, i32), to: (i32, i32)) -> impl Iterator<Item = (i32, i32)> {
    let length = far(from, to).max(1.0);
    (0..=length as i32).map(move |gone| {
        let part = f64::from(gone) / length;
        let at = |from: i32, to: i32| from + (f64::from(to - from) * part) as i32;
        (at(from.0, to.0), at(from.1, to.1))
    })
}

/// On land with cliffs and molten slag, no shove crosses either, and every enemy finds its way
/// back.
#[test]
fn it_never_shoves_an_enemy_where_it_could_not_walk() {
    let mut rules = rules_with_rams();
    rules.fighters.as_mut().unwrap().speed_per_second = 10_000;
    rules.fighters.as_mut().unwrap().damage_per_size = 0;
    let rams = rules.rams.as_mut().unwrap();
    (rams.shove_every_seconds, rams.again_after_seconds) = (1, 1);
    (rams.damage, rams.health, rams.zone_within) = (0, 10_000, 5000);
    rules.waves.as_mut().unwrap().through_a_fall_every = 1;
    rules.crews.speed_per_second = MAP_SIZE;
    rules.crews.gather_per_second = 100;
    rules.salvage.old_pile_metal = 100;
    rules.shields.start.clear();
    let mut to_zones = 0;
    for seed in [SEED, 3, 5, 8, 13, 21] {
        let region = Land::Generated.region(seed);
        let mut sim = Sim::new(seed, rules.clone(), region.clone()).unwrap();
        let pile = sim.snapshot().piles[0].id;
        give(&mut sim, Order::Gather { crew: 1, pile });
        until(&mut sim, |now| now.metal >= 30);
        buy(&mut sim);
        until(&mut sim, |now| (now.fall, now.phase) == (3, Phase::Fall));
        while sim.snapshot().phase == Phase::Fall {
            // After the first enemy, wherever it is.
            if let Some(enemy) = waves(&sim).enemies.first()
                && sim.step().is_multiple_of(5)
            {
                send(&mut sim, &[2], enemy.x, enemy.y);
            }
            let before = sim.snapshot().waves.unwrap().enemies;
            let events = sim.advance();
            for (_, said) in told(&events) {
                let RamEvent::EnemyShoved {
                    from_x,
                    from_y,
                    to_x,
                    to_y,
                    zone,
                    ..
                } = said
                else {
                    continue;
                };
                // Back along a bent way is no straight line.
                if zone.is_some() {
                    to_zones += 1;
                    assert_line_is_open(&region, (from_x, from_y), (to_x, to_y));
                }
            }
            let was_shoved = |id: u32| {
                told(&events).iter().any(
                    |(_, said)| matches!(said, RamEvent::EnemyShoved { enemy, .. } if *enemy == id),
                )
            };
            for enemy in waves(&sim).enemies {
                let was = before.iter().find(|one| one.id == enemy.id);
                if let Some(was) = was.filter(|_| !was_shoved(enemy.id)) {
                    assert_line_is_open(&region, (was.x, was.y), (enemy.x, enemy.y));
                }
            }
        }
    }
    assert!(to_zones > 10, "only {to_zones}");
}

fn assert_line_is_open(region: &Region, from: (i32, i32), to: (i32, i32)) {
    let tile = |at: (i32, i32)| slagfall_planet::TilePos {
        x: (at.0 / 256) as usize,
        y: (at.1 / 256) as usize,
    };
    let mut at = tile(from);
    for next in line(from, to).map(tile) {
        // Through a corner, either tile beside it will do for this check.
        let is_open = if at.x == next.x || at.y == next.y {
            at == next || region.can_step(at, next)
        } else {
            let (one, other) = (
                slagfall_planet::TilePos { x: at.x, y: next.y },
                slagfall_planet::TilePos { x: next.x, y: at.y },
            );
            [one, other]
                .into_iter()
                .any(|by| region.can_step(at, by) && region.can_step(by, next))
        };
        assert!(is_open, "{from:?} to {to:?} crosses {at:?} {next:?}");
        at = next;
    }
}

/// An enemy inside the ring of walls stays inside, and one outside is not helped in.
#[test]
fn it_never_shoves_an_enemy_through_a_wall() {
    let mut rules = rules_with_rams();
    rules.walls = shipped_rules().walls;
    let walls = rules.walls.as_mut().unwrap();
    (walls.health, walls.metal_per_second) = (1000, 1000);
    (walls.health_per_metal, walls.health_per_slag_metal) = (1000, 1000);
    walls.traps_from_health = 1000;
    walls.crumbles = 0;
    rules.rams.as_mut().unwrap().health = 10_000;
    rules.pad.health = 10_000;
    let distance = f64::from(walls.distance);
    let mut sim = calm_with_rams(rules, 1, 0);
    // Once one stands at the pad, a crew raises a wall behind it.
    until(&mut sim, |now| {
        let enemies = &now.waves.as_ref().unwrap().enemies;
        enemies.iter().any(|enemy| enemy.at_pad)
    });
    let pad = sim.snapshot().pad;
    for side in 0..8 {
        let crew = side % 3 + 1;
        give(&mut sim, Order::Walls(WallOrder::RaiseWall { crew, side }));
        run(&mut sim, 11);
    }
    let sides = sim.snapshot().walls.unwrap().sides;
    assert!(sides.iter().filter(|side| side.health > 0).count() >= 7);
    let mut inside = 0;
    for (_, said) in told(&run(&mut sim, 100)) {
        if let RamEvent::EnemyShoved {
            from_x,
            from_y,
            to_x,
            to_y,
            ..
        } = said
        {
            let is_in = |at| far((pad.x, pad.y), at) <= distance;
            assert_eq!(is_in((from_x, from_y)), is_in((to_x, to_y)), "{said:?}");
            inside += u32::from(is_in((from_x, from_y)));
        }
    }
    assert!(inside > 0);
}
