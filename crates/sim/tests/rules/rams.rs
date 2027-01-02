//! Rams, which players know as ram rigs. Slag does no harm here unless a test says so.

use super::climber::{
    calm_behind_a_wall, climbers, climbs, rules_with_climbers, until_on_the_wall,
};
use super::enemy_kinds::{kinds_of, only};
use super::fighters::{fighter, fighters, on_the_way, rules_with_fighters, send, with_metal};
use super::lobbers::{
    lobber, lobbers, rich_calm, rules_with_lobbers, told as told_of_lobbers, until_it_stands,
};
use super::waves::{loads, until, waves};
use super::ways::SEED;
use super::weather::rules_with_gale;
use super::*;
use slagfall_sim::{
    Corner, EnemyKind, FighterEvent, FighterOrder, Land, LobberEvent, RamEvent, RamOrder,
    RoughRules, WaveEvent, ZoneView,
};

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
        ("every_seconds\": 2", "every_seconds\": 0", "every_seconds"),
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
    give(&mut sim, Order::Fighters(FighterOrder::BuyFighter));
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

/// The free fighters count too, as `each_one_after_the_second_costs_more_until_one_is_lost` checks.
#[test]
fn it_shares_the_rising_price_with_guard_rigs() {
    let mut rules = rules_with_rams();
    let fighter_rules = rules.fighters.as_mut().unwrap();
    (fighter_rules.metal_cost_rise, fighter_rules.at_start) = (7, 0);
    fighter_rules.most_by_level = vec![5];
    let mut sim = with_metal(rules);
    let prices = |sim: &Sim| {
        (
            fighters(sim).metal_cost,
            sim.snapshot().rams.unwrap().metal_cost,
        )
    };
    // All of them count from the moment they are paid for.
    for (is_ram, before, left) in [
        (true, (20, 30), 70),
        (false, (20, 30), 50),
        (true, (27, 37), 13),
    ] {
        assert_eq!(prices(&sim), before);
        let told = if is_ram {
            buy(&mut sim)
        } else {
            give(&mut sim, Order::Fighters(FighterOrder::BuyFighter))
        };
        let paid = match told[..] {
            [EventKind::Rams(RamEvent::RamBought { metal, .. })] if is_ram => metal,
            [EventKind::Fighters(FighterEvent::FighterBought { metal, .. })] if !is_ram => metal,
            _ => panic!("{told:?}"),
        };
        assert_eq!(paid, if is_ram { before.1 } else { before.0 });
        assert_eq!(sim.snapshot().metal, left);
    }
    assert_eq!(prices(&sim), (34, 44));
    let reason = RefusedReason::NotEnoughMetal;
    assert_eq!(buy(&mut sim), [EventKind::OrderRefused { reason }]);
    until(&mut sim, |now| {
        now.fighters.as_ref().is_some_and(|all| all.all.len() == 3)
    });
    assert_eq!(prices(&sim), (34, 44));
}

/// It falls off, and has to climb for the whole time again.
#[test]
fn it_shoves_a_climber_off_the_wall() {
    let mut rules = rules_with_climbers();
    let climber = kinds_of(&mut rules).climber.as_mut().unwrap();
    climber.climb_seconds = Some(8);
    let with_rams = rules_with_rams();
    (rules.fighters, rules.rams) = (with_rams.fighters, with_rams.rams);
    let rams = rules.rams.as_mut().unwrap();
    // Each enemy is shoved once.
    (rams.metal_cost, rams.again_after_seconds, rams.damage) = (1, 3600, 0);
    let (mut sim, side) = calm_behind_a_wall(rules);
    buy(&mut sim);
    until_on_the_wall(&mut sim);
    run(&mut sim, 20);
    let on_wall = climbers(&sim)[0].clone();
    assert_eq!(on_wall.on_wall, Some(side));
    let ram = sim.snapshot().rams.unwrap().all[0].fighter;
    send(&mut sim, &[ram], on_wall.x, on_wall.y);
    let was_shoved = |events: &[Event]| {
        let mut all = told(events).into_iter();
        all.any(
            |(_, said)| matches!(said, RamEvent::EnemyShoved { enemy, .. } if enemy == on_wall.id),
        )
    };
    while !was_shoved(&sim.advance()) {
        let now = climbers(&sim)[0].clone();
        assert_eq!(now.on_wall, Some(side), "it got over first");
    }
    let find = |sim: &Sim| climbers(sim).into_iter().find(|one| one.id == on_wall.id);
    let shoved = find(&sim).unwrap();
    assert_eq!(shoved.on_wall, None);
    assert!(far((shoved.x, shoved.y), (on_wall.x, on_wall.y)) > 700.0);
    // Out of its way, so that the climber comes back.
    let pad = sim.snapshot().pad;
    send(&mut sim, &[ram], pad.x, pad.y);
    let (mut climbs_again, mut steps) = (0, 0);
    loop {
        let events = sim.advance();
        climbs_again += climbs(&events)
            .iter()
            .filter(|one| one.1 == on_wall.id)
            .count();
        let now = find(&sim).unwrap();
        if now.on_wall.is_some() {
            steps += 1;
        } else if climbs_again > 0 {
            break;
        }
    }
    assert_eq!((climbs_again, steps), (1, 8 * STEPS_PER_SECOND));
}

#[test]
fn a_roof_that_dropped_stays_down_when_a_ram_shoves_it_off_the_pad() {
    let mut rules = only(EnemyKind::Roofback, |_| {});
    let with_rams = rules_with_rams();
    (rules.fighters, rules.rams) = (with_rams.fighters, with_rams.rams);
    let rams = rules.rams.as_mut().unwrap();
    (rams.metal_cost, rams.damage, rams.health) = (1, 0, 10_000);
    let mut sim = with_metal(rules);
    until(&mut sim, |now| (now.fall, now.phase) == (7, Phase::Calm));
    buy(&mut sim);
    let find = |sim: &Sim| {
        let mut all = waves(sim).enemies.into_iter();
        all.find(|one| one.kind == EnemyKind::Roofback)
    };
    until(&mut sim, |now| {
        let enemies = &now.waves.as_ref().unwrap().enemies;
        enemies.iter().any(|one| one.roof_dropped)
    });
    let roof = find(&sim).unwrap();
    assert!(roof.at_pad);
    let ram = sim.snapshot().rams.unwrap().all[0].fighter;
    send(&mut sim, &[ram], roof.x, roof.y);
    let (mut off_the_pad, mut comes_back, mut dropped) = (0, 0, 0);
    while let Some(roof) = find(&sim)
        && comes_back < 2
    {
        for event in sim.advance() {
            match event.kind {
                EventKind::Waves(WaveEvent::RoofDropped { .. }) => dropped += 1,
                EventKind::Waves(WaveEvent::EnemyReachedPad { enemy, .. }) => {
                    comes_back += u32::from(enemy == roof.id);
                }
                _ => {}
            }
        }
        let now = waves(&sim).enemies;
        assert!(now.iter().all(|one| !one.covered));
        if let Some(roof) = find(&sim) {
            assert!(roof.roof_dropped);
            if !roof.at_pad && off_the_pad == 0 {
                let (loaded, _) = Sim::load(&sim.save("run", Land::Flat)).unwrap();
                assert_eq!(loaded.snapshot(), sim.snapshot());
            }
            off_the_pad += u32::from(!roof.at_pad);
        }
    }
    assert!(off_the_pad > 10, "{off_the_pad}");
    assert_eq!((comes_back, dropped), (2, 0));
}

/// What a part says it does is true of a guard rig only.
#[test]
fn parts_for_guard_rigs_do_not_fit_it() {
    let mut rules = rules_with_rams();
    rules.upgrades = upgrades::shipped_parts();
    let mut sim = with_metal(rules);
    buy(&mut sim);
    run(&mut sim, 50);
    let (ram, metal) = (2, sim.snapshot().metal);
    assert_eq!(sim.snapshot().rams.unwrap().all[0].fighter, ram);
    let reason = RefusedReason::NoSuchFighter;
    assert_eq!(
        upgrades::fit(&mut sim, "extra_plates", ram),
        [EventKind::OrderRefused { reason }]
    );
    assert_eq!(sim.snapshot().metal, metal);
    upgrades::fit(&mut sim, "extra_plates", 0);
    let health = |id| (fighter(&sim, id).health, fighter(&sim, id).max_health);
    assert_eq!((health(1), health(ram)), ((300, 300), (200, 200)));
}

/// The ram shoves each enemy once here, and nothing hurts the lobber.
#[test]
fn a_lobber_that_it_shoves_out_of_reach_comes_back_and_waits_before_it_throws() {
    let mut rules = rules_with_lobbers();
    let with_rams = rules_with_rams();
    (rules.fighters, rules.rams) = (with_rams.fighters, with_rams.rams);
    let rams = rules.rams.as_mut().unwrap();
    (rams.metal_cost, rams.again_after_seconds, rams.damage) = (1, 3600, 0);
    let mut sim = rich_calm(rules);
    buy(&mut sim);
    until_it_stands(&mut sim);
    until(&mut sim, |now| !now.rams.as_ref().unwrap().all.is_empty());
    let stood = lobber(&sim).unwrap();
    let ram = sim.snapshot().rams.unwrap().all[0].fighter;
    send(&mut sim, &[ram], stood.x, stood.y);
    let is_shove = |said: &(u32, RamEvent)| matches!(said.1, RamEvent::EnemyShoved { enemy, .. } if enemy == stood.id);
    while !told(&sim.advance()).iter().any(is_shove) {}
    let shoved = lobber(&sim).unwrap();
    assert!(far((shoved.x, shoved.y), (stood.x, stood.y)) > 700.0);
    sim.advance();
    let view = lobbers(&sim).all;
    assert!(view.iter().all(|one| !one.stands), "{view:?}");

    let events = until_it_stands(&mut sim);
    let threw = |said: &LobberEvent| matches!(said, LobberEvent::LobberThrew { .. });
    let said = told_of_lobbers(&events);
    assert!(!said.iter().any(|(_, said)| threw(said)), "{said:?}");
    let Some((step, LobberEvent::LobberStopped { throws_at_step, .. })) = said.last() else {
        panic!("{said:?}");
    };
    assert!(throws_at_step - step > 3 * STEPS_PER_SECOND);
    // The ram stands close enough to shove it, so it throws at the ram.
    let (rig, now) = (fighter(&sim, ram), lobber(&sim).unwrap());
    assert!(far((rig.x, rig.y), (now.x, now.y)) <= 512.0);
    let first = loop {
        let said = told_of_lobbers(&sim.advance());
        if let Some(found) = said.into_iter().find(|(_, said)| threw(said)) {
            break found;
        }
    };
    assert!(
        matches!(first, (step, LobberEvent::LobberThrew { target_x, target_y, .. })
            if step == *throws_at_step && (target_x, target_y) == (rig.x, rig.y)),
        "{first:?}"
    );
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
        let mut sim = fall_with_a_ram(seed, rules, 2000);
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

/// Where a ram shoves enemies to. In a gale that is the middle of the strip, kept on the map.
fn middle_of(zone: &ZoneView) -> (i32, i32) {
    let end = zone.drifts_to.unwrap_or(Corner {
        x: zone.x,
        y: zone.y,
    });
    let middle = |from: i32, to: i32| i32::midpoint(from, to).clamp(0, MAP_SIZE - 1);
    (middle(zone.x, end.x), middle(zone.y, end.y))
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
    let (from, to, middle) = ((from_x, from_y), (to_x, to_y), middle_of(aim));
    assert!(far(from, middle) <= 1380.0, "{shove:?}");
    // Straight towards the middle that the player sees, and no further than that.
    let expected = (far(from, middle) - 768.0).max(0.0);
    // The middle of a strip is one of the places along it that the game looks at.
    let slack = if aim.drifts_to.is_some() { 100.0 } else { 3.0 };
    assert!(
        (far(to, middle) - expected).abs() < slack,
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
        narrows: None,
    });
    let (shoves, _) = shoves_to_zones(&rules);
    let (mut rough, mut exact) = (0, 0);
    for (zones, shove) in &shoves {
        // A rough area too is told with its own middle, never that of the zone inside it.
        let aim = check_aim(zones, shove);
        if !aim.rough {
            exact += 1;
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

/// A run in which slag falls among the first wave, as that fall begins. Ram 2 stands this far from
/// the outpost on the way of the wave, or at its start if that is nearer.
fn fall_with_a_ram(seed: u64, rules: &Rules, away: i32) -> Sim {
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
    let wave = waves(&sim).here.unwrap();
    let (pad, start) = (sim.snapshot().pad, &wave.route[0]);
    let to = if far((pad.x, pad.y), (start.x, start.y)) < f64::from(away) {
        (start.x, start.y)
    } else {
        on_the_way(&sim, &wave, away)
    };
    send(&mut sim, &[2], to.0, to.1);
    sim
}

/// The strip of a gale can go past the edge of the map, and an enemy there could not be saved.
#[test]
fn it_never_shoves_an_enemy_off_the_map() {
    let mut rules = rules_with_slag_on_enemies();
    rules.weather = rules_with_gale().weather;
    rules.weather.as_mut().unwrap().gale.most_drift = 1800;
    rules.falls.rough = Some(RoughRules {
        first_fall: 1,
        radius: 1536,
        exact_seconds: 1,
        narrows: None,
    });
    let marcher = &mut rules.waves.as_mut().unwrap().marcher;
    (marcher.damage_per_size, marcher.speed_per_second) = (0, 1500);
    let rams = rules.rams.as_mut().unwrap();
    // Far enough to get to the edge from wherever an enemy is.
    (rams.damage, rams.shove, rams.zone_within) = (0, MAP_SIZE, MAP_SIZE);
    rams.reach = 200;
    (rams.shove_every_seconds, rams.again_after_seconds) = (1, 1);
    let on_map = |at: (i32, i32)| (0..MAP_SIZE).contains(&at.0) && (0..MAP_SIZE).contains(&at.1);
    let strip_middle = |zone: &ZoneView| {
        let end = zone.drifts_to.unwrap();
        (i32::midpoint(zone.x, end.x), i32::midpoint(zone.y, end.y))
    };
    // Less than a tile past the north or west edge, where rounding takes it for the first tile.
    let just_off = |at: (i32, i32)| (-255..0).contains(&at.0.min(at.1));
    let mut past_the_edge = 0;
    for seed in 1..50 {
        let mut sim = fall_with_a_ram(seed, &rules, 3000);
        let zones = sim.snapshot().zones;
        let Some(aim) = zones.iter().map(strip_middle).find(|&at| just_off(at)) else {
            continue;
        };
        // Where on the way of the enemies no other zone is as near.
        let wave = waves(&sim).here.unwrap();
        let places = (1000..11_000).step_by(100);
        let places = places.map(|away| on_the_way(&sim, &wave, away));
        let (x, y) = places
            .filter(|&at| on_map(at))
            .min_by_key(|&at| {
                let others = zones.iter().map(strip_middle).filter(|&other| other != aim);
                let nearest = others.map(|other| far(at, other)).fold(f64::MAX, f64::min);
                (far(at, aim) - nearest) as i32
            })
            .unwrap();
        send(&mut sim, &[2], x, y);
        while sim.snapshot().phase == Phase::Fall {
            let zones = sim.snapshot().zones;
            for (_, said) in told(&sim.advance()) {
                let RamEvent::EnemyShoved {
                    to_x,
                    to_y,
                    zone: Some(zone),
                    ..
                } = said
                else {
                    continue;
                };
                assert!(on_map((to_x, to_y)), "seed {seed}: {said:?}");
                let aim = zones.iter().find(|one| one.zone == zone).unwrap();
                if just_off(strip_middle(aim)) {
                    past_the_edge += 1;
                    loads(&sim);
                }
            }
        }
    }
    assert!(past_the_edge > 0);
}

/// In a gale slag most likely lands in the middle of the strip.
#[test]
fn in_a_gale_it_aims_at_the_middle_of_the_strip() {
    let mut rules = rules_with_slag_on_enemies();
    rules.weather = rules_with_gale().weather;
    let (shoves, _) = shoves_to_zones(&rules);
    let mut long = 0;
    for (zones, shove) in &shoves {
        let aim = check_aim(zones, shove);
        long += u32::from(far(middle_of(aim), (aim.x, aim.y)) > 300.0);
    }
    assert!(long > 3, "{long}");
}

/// Also one that is still beside its way. And no shove brings an enemy to the outpost.
#[test]
fn a_shove_back_never_helps_an_enemy() {
    let mut rules = rules_with_slag_on_enemies();
    rules.waves.as_mut().unwrap().marcher.damage_per_size = 0;
    let rams = rules.rams.as_mut().unwrap();
    (rams.shove_every_seconds, rams.again_after_seconds) = (1, 1);
    (rams.damage, rams.health, rams.zone_within) = (0, 10_000, 4000);
    // So that it still reaches one that it shoved far towards a zone, once the slag is down.
    rams.reach = 4000;
    let (mut aside, mut near_pad) = (0, 0);
    for seed in 1..40 {
        // By itself, far out and close to the outpost.
        for away in [4000, 1200] {
            let mut sim = fall_with_a_ram(seed, &rules, away);
            let (pad, radius) = (sim.snapshot().pad, f64::from(rules.pad.radius));
            let wave = waves(&sim).here.unwrap();
            let start = (wave.route[0].x, wave.route[0].y);
            let whole = far(start, (pad.x, pad.y));
            // Once all slag is down, every shove is back.
            while sim.snapshot().phase != Phase::Calm {
                for (_, said) in told(&sim.advance()) {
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
                    let (from, to) = ((from_x, from_y), (to_x, to_y));
                    let pad = (pad.x, pad.y);
                    let (was, is) = (far(pad, from), far(pad, to));
                    assert!(was <= radius || is > radius, "seed {seed}: {said:?}");
                    near_pad += u32::from(was > radius && was < radius + 768.0 && zone.is_some());
                    if zone.is_none() {
                        assert!(is > was, "seed {seed}: {said:?}");
                        // Beside the line from the start to the outpost, which is its way here.
                        aside += u32::from(far(start, from) + was > whole + 30.0);
                    }
                }
            }
        }
    }
    assert!(aside > 5 && near_pad > 5, "{aside} {near_pad}");
}

#[test]
fn it_does_not_shoot() {
    let mut rules = rules_with_rams();
    rules.fighters.as_mut().unwrap().damage_per_second = 10;
    rules.rams.as_mut().unwrap().damage = 0;
    let mut sim = calm_with_rams(rules, 1, 2500);
    let (mut fired, mut shoved) = (0, false);
    while fired == 0 {
        for event in sim.advance() {
            match event.kind {
                EventKind::Fighters(FighterEvent::FighterFired { fighter, .. }) => {
                    assert_eq!(fighter, 1);
                    fired += 1;
                }
                EventKind::Rams(RamEvent::EnemyShoved { .. }) => shoved = true,
                _ => {}
            }
        }
    }
    assert!(shoved);
}

/// The shield would hold the slag, so the enemy only goes back along its way.
#[test]
fn it_leaves_out_zones_under_a_working_shield() {
    let mut rules = rules_with_slag_on_enemies();
    rules.shields = rules_with_rams().shields;
    (rules.shields.radius, rules.shields.health) = (MAP_SIZE, 10_000);
    let mut back = 0;
    for seed in 1..10 {
        let mut sim = fall_with_a_ram(seed, &rules, 2000);
        while sim.snapshot().phase == Phase::Fall {
            for (_, said) in told(&sim.advance()) {
                if let RamEvent::EnemyShoved { zone, .. } = said {
                    assert_eq!(zone, None);
                    back += 1;
                }
            }
        }
    }
    assert!(back > 0);
}

/// An enemy at the pad stays where a shove left it, and slag may come much later.
#[test]
fn a_ram_gets_no_credit_long_after_its_shove() {
    let mut rules = rules_with_slag_on_enemies();
    let marcher = &mut rules.waves.as_mut().unwrap().marcher;
    (marcher.speed_per_second, marcher.reach) = (1500, 50);
    rules.pad.radius = 1024;
    rules.pad.health = 10_000;
    let rams = rules.rams.as_mut().unwrap();
    (rams.damage, rams.shove, rams.zone_within) = (0, 400, 5000);
    (rams.shove_every_seconds, rams.again_after_seconds) = (600, 1);
    let mut late = 0;
    for seed in 1..60 {
        let mut sim = fall_with_a_ram(seed, &rules, -1200);
        // From the far side, so that the first shove is of an enemy at the pad.
        let mut sent = false;
        let mut shoved = None;
        while sim.snapshot().phase == Phase::Fall {
            if !sent && waves(&sim).enemies.iter().any(|one| one.at_pad) {
                let (x, y) = on_the_way(&sim, &waves(&sim).here.unwrap(), 1200);
                send(&mut sim, &[2], x, y);
                sent = true;
            }
            let events = sim.advance();
            let credited = |enemy: u32| {
                told(&events).iter().any(|(_, said)| {
                    matches!(said, RamEvent::ShovedEnemyWrecked { enemy: one, .. } if *one == enemy)
                })
            };
            for event in &events {
                match event.kind {
                    EventKind::Rams(RamEvent::EnemyShoved { enemy, .. }) => {
                        let mut enemies = waves(&sim).enemies.into_iter();
                        let at_pad = enemies.any(|one| one.id == enemy && one.at_pad);
                        shoved = at_pad.then_some((event.step, enemy));
                    }
                    EventKind::Waves(WaveEvent::EnemyWrecked {
                        enemy,
                        zone: Some(_),
                        ..
                    }) if let Some((step, one)) = shoved
                        && one == enemy =>
                    {
                        let is_late = event.step >= step + 10;
                        assert_eq!(credited(enemy), !is_late, "seed {seed}");
                        late += u32::from(is_late);
                    }
                    _ => {}
                }
            }
        }
    }
    assert!(late > 0);
}

/// Nor does an enemy that was shoved towards a zone walk back through one.
#[test]
fn walls_hold_while_it_shoves_towards_zones() {
    let mut rules = rules_with_slag_on_enemies();
    let marcher = &mut rules.waves.as_mut().unwrap().marcher;
    (
        marcher.damage_per_size,
        marcher.speed_per_second,
        marcher.reach,
    ) = (0, 800, 50);
    rules.walls = shipped_rules().walls;
    let walls = rules.walls.as_mut().unwrap();
    (walls.health, walls.metal_per_second) = (10_000, 1000);
    (walls.health_per_metal, walls.health_per_slag_metal) = (10_000, 10_000);
    walls.traps_from_health = 10_000;
    walls.crumbles = 0;
    let walls_at = walls.distance;
    let distance = f64::from(walls_at);
    rules.pad.health = 10_000;
    let rams = rules.rams.as_mut().unwrap();
    (rams.damage, rams.health, rams.zone_within) = (0, 10_000, 5000);
    (rams.shove_every_seconds, rams.again_after_seconds) = (1, 1);
    let (mut inside, mut outside) = (0, 0);
    for seed in 1..20 {
        // The first wave is at the outpost when crews raise the walls, and the next one is not.
        let mut sim = fall_with_a_ram(seed, &rules, -walls_at - 100);
        until(&mut sim, |now| now.phase == Phase::Salvage);
        for side in 0..8 {
            let crew = side % 3 + 1;
            give(&mut sim, Order::Walls(WallOrder::RaiseWall { crew, side }));
            run(&mut sim, 11);
        }
        let pad = sim.snapshot().pad;
        let is_in = |x: i32, y: i32| far((pad.x, pad.y), (x, y)) <= distance;
        // A fighter shelters in a fall unless it is sent out in it.
        let mut sent_in = 0;
        while (sim.snapshot().fall, sim.snapshot().phase) != (5, Phase::Salvage) {
            let now = sim.snapshot();
            assert!(now.walls.unwrap().sides.iter().all(|side| side.health > 0));
            if now.phase == Phase::Fall && sent_in != now.fall {
                let wave = waves(&sim).here.unwrap();
                let (x, y) = on_the_way(&sim, &wave, walls_at + 100);
                send(&mut sim, &[2], x, y);
                sent_in = now.fall;
            }
            let before = waves(&sim).enemies;
            let events = sim.advance();
            for (_, said) in told(&events) {
                let RamEvent::EnemyShoved {
                    from_x,
                    from_y,
                    zone: Some(_),
                    ..
                } = said
                else {
                    continue;
                };
                *(if is_in(from_x, from_y) {
                    &mut inside
                } else {
                    &mut outside
                }) += 1;
            }
            for enemy in waves(&sim).enemies {
                if let Some(was) = before.iter().find(|one| one.id == enemy.id) {
                    let (was, is) = (is_in(was.x, was.y), is_in(enemy.x, enemy.y));
                    assert_eq!(was, is, "seed {seed}: {enemy:?}");
                }
            }
        }
    }
    assert!(inside > 0 && outside > 0, "{inside} {outside}");
}
