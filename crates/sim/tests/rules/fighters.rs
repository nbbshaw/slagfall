//! Fighters, which players know as guard rigs. Slag does no harm here unless a test says so.

use super::scouting::hiding_rules;
use super::waves::{rules_with_waves, until, waves};
use super::ways::{BEHIND_CLIFF, LEDGE, SEED};
use super::*;
use slagfall_sim::{
    EnemyView, FighterEvent, FighterOrder, FighterView, FightersView, HomeReason, Land, LevelOrder,
    LevelRules, Pay, RoughEvent, RoughRules, Specialist, WaveEvent, WaveView,
};

/// Numbers of their own, so that tuning the game never changes what tests expect.
pub(super) fn rules_with_fighters() -> Rules {
    let mut rules = rules_with_waves();
    let on = |name: &str| match name {
        "fighters" | "waves" => content(name).replacen("\"on\": false", "\"on\": true", 1),
        _ => content(name),
    };
    rules.fighters = Rules::from_files(on).unwrap().fighters;
    let fighters = rules.fighters.as_mut().unwrap();
    fighters.at_start = 1;
    (fighters.metal_cost, fighters.metal_cost_rise) = (20, 0);
    fighters.ready_seconds = 5;
    fighters.most_by_level = vec![1, 3];
    fighters.health = 100;
    fighters.speed_per_second = 400;
    fighters.reach = 512;
    fighters.damage_per_second = 10;
    fighters.damage_per_size = 50;
    fighters.mends_per_second = 5;
    fighters.goes_home_under = 30;
    fighters.wreck_metal = 25;
    fighters.enemy_wreck_metal = 10;
    fighters.crew_hits_for_per_second = 2;
    let marcher = &mut rules.waves.as_mut().unwrap().marcher;
    (marcher.health, marcher.crew_damage_per_second) = (100, 5);
    (marcher.speed_per_second, marcher.reach) = (288, 384);
    rules
}

/// A run in which crew 1 has brought in metal for a few of them, before the first warning.
pub(super) fn with_metal(mut rules: Rules) -> Sim {
    rules.crews.speed_per_second = MAP_SIZE;
    rules.crews.gather_per_second = 100;
    rules.salvage.old_pile_metal = 100;
    let mut sim = sim_with(1, rules);
    give(&mut sim, Order::Gather { crew: 1, pile: 1 });
    until(&mut sim, |now| now.metal == 100);
    sim
}

pub(super) fn fighters(sim: &Sim) -> FightersView {
    sim.snapshot().fighters.expect("fighters are on")
}

pub(super) fn fighter(sim: &Sim, id: u32) -> FighterView {
    let mut all = fighters(sim).all.into_iter();
    all.find(|one| one.id == id).unwrap()
}

pub(super) fn send(sim: &mut Sim, fighters: &[u32], x: i32, y: i32) -> Vec<EventKind> {
    let fighters = fighters.to_vec();
    give(
        sim,
        Order::Fighters(FighterOrder::SendFighters { fighters, x, y }),
    )
}

fn buy(sim: &mut Sim) -> Vec<EventKind> {
    give(sim, Order::Fighters(FighterOrder::BuyFighter))
}

fn refused(reason: RefusedReason) -> Vec<EventKind> {
    vec![EventKind::OrderRefused { reason }]
}

fn told(events: &[Event]) -> Vec<FighterEvent> {
    let only = events.iter().filter_map(|event| match &event.kind {
        EventKind::Fighters(said) => Some(said.clone()),
        _ => None,
    });
    only.collect()
}

/// The point of the announced way that is this far from the middle of the outpost.
pub(super) fn on_the_way(sim: &Sim, wave: &WaveView, away: i32) -> (i32, i32) {
    let pad = sim.snapshot().pad;
    let from = &wave.route[wave.route.len() - 2];
    let (dx, dy) = (f64::from(from.x - pad.x), f64::from(from.y - pad.y));
    let part = f64::from(away) / dx.hypot(dy);
    let at = |pad: i32, way: f64| pad + (way * part) as i32;
    (at(pad.x, dx), at(pad.y, dy))
}

fn enemies(sim: &Sim) -> Vec<EnemyView> {
    waves(sim).enemies
}

/// The calm of the first wave, with fighter 1 on its way, this far from the outpost.
fn calm_with_a_guard(rules: Rules, away: i32) -> Sim {
    let mut sim = sim_with(1, rules);
    until(&mut sim, |now| (now.fall, now.phase) == (3, Phase::Calm));
    let (x, y) = on_the_way(&sim, &waves(&sim).here.unwrap(), away);
    send(&mut sim, &[1], x, y);
    sim
}

/// The warning of the first fall, with slag that reaches everything and `shield` as its radius.
fn warning_of_heavy_slag(shield: i32) -> Sim {
    let mut rules = rules_with_small_slag(4);
    let with = rules_with_fighters();
    (rules.fighters, rules.waves) = (with.fighters, with.waves);
    rules.fighters.as_mut().unwrap().damage_per_size = 10;
    rules.shields.radius = shield;
    rules.shields.health = 10_000;
    let mut sim = sim_with(1, rules);
    run(&mut sim, WARNING_AT);
    sim
}

#[test]
fn without_the_feature_there_are_none() {
    let mut sim = sim_with(1, rules_with_waves());
    assert_eq!(sim.snapshot().fighters, None);
    assert_eq!(buy(&mut sim), refused(RefusedReason::SwitchedOff));
    let answer = send(&mut sim, &[1], 100, 100);
    assert_eq!(answer, refused(RefusedReason::SwitchedOff));
}

#[test]
fn they_need_something_to_fight() {
    let mut rules = rules_with_fighters();
    rules.waves = None;
    assert!(Sim::new(1, rules, Region::flat()).is_err());
}

#[test]
fn numbers_out_of_range_are_refused() {
    for (from, to, named) in [
        ("\"at_start\": 1", "\"at_start\": 7", "at_start is 7"),
        ("[2, 4, 6]", "[]", "length of most_by_level"),
        ("[2, 4, 6]", "[2, 0, 6]", "most_by_level is 0"),
        ("[2, 4, 6]", "[2, 4, 3]", "most_by_level gets smaller"),
        ("\"metal_cost\": 90", "\"metal_cost\": 0", "metal_cost is 0"),
        ("_under\": 30", "_under\": 151", "goes_home_under is 151"),
        ("_second\": 2,", "_second\": 0,", "mends_per_second is 0"),
    ] {
        assert!(content("fighters").contains(from), "no {from}");
        let error = Rules::from_files(|name| match name {
            "waves" => content(name).replacen("\"on\": false", "\"on\": true", 1),
            "fighters" => content(name)
                .replacen("\"on\": false", "\"on\": true", 1)
                .replacen(from, to, 1),
            _ => content(name),
        })
        .unwrap_err();
        assert!(error.starts_with("fighters.json: "), "{error}");
        assert!(error.contains(named), "{error}");
    }
}

#[test]
fn one_is_bought_and_comes_later() {
    let mut sim = with_metal(rules_with_fighters());
    let (pad, metal) = (sim.snapshot().pad, sim.snapshot().metal);
    let first = fighter(&sim, 1);
    assert_eq!((first.x, first.y, first.health), (pad.x, pad.y, 100));
    assert_eq!((first.home, first.sheltered), (None, false));
    let ready_at_step = sim.step() + 50;
    let bought = FighterEvent::FighterBought {
        metal: 20,
        x: pad.x,
        y: pad.y,
        ready_at_step,
    };
    assert_eq!(buy(&mut sim), [EventKind::Fighters(bought)]);
    assert_eq!(sim.snapshot().metal, metal - 20);
    assert_eq!(fighters(&sim).ready_at_steps, [ready_at_step]);
    assert_eq!(told(&run(&mut sim, 49)), []);
    // Beside the first one, so that both can be seen.
    let ready = FighterEvent::FighterReady {
        fighter: 2,
        x: pad.x + 256,
        y: pad.y,
    };
    assert_eq!(told(&run(&mut sim, 1)), [ready]);
    assert_eq!(fighters(&sim).ready_at_steps, [0; 0]);
    assert_eq!(fighter(&sim, 2).health, 100);
}

#[test]
fn there_is_a_most_and_a_price() {
    let mut rules = rules_with_fighters();
    let mut sim = with_metal(rules.clone());
    // Those on order count, and so does the free one.
    buy(&mut sim);
    buy(&mut sim);
    assert_eq!(fighters(&sim).most, 3);
    assert_eq!(buy(&mut sim), refused(RefusedReason::TooManyFighters));
    run(&mut sim, 60);
    assert_eq!(fighters(&sim).all.len(), 3);
    assert_eq!(buy(&mut sim), refused(RefusedReason::TooManyFighters));

    rules.fighters.as_mut().unwrap().metal_cost = 101;
    let mut sim = with_metal(rules);
    assert_eq!(buy(&mut sim), refused(RefusedReason::NotEnoughMetal));
    assert_eq!(sim.snapshot().metal, 100);
}

/// The levels add one to what the start allows, then nothing, as the list ends.
#[test]
fn each_one_after_the_second_costs_more_until_one_is_lost() {
    let mut rules = rules_with_fighters();
    let fighter_rules = rules.fighters.as_mut().unwrap();
    (fighter_rules.metal_cost_rise, fighter_rules.at_start) = (7, 0);
    fighter_rules.most_by_level = vec![4];
    (fighter_rules.health, fighter_rules.goes_home_under) = (1, 0);
    let mut sim = with_metal(rules);
    // Each of them counts from the moment it is paid for.
    for (price, left) in [(20, 80), (20, 60), (27, 33)] {
        assert_eq!(fighters(&sim).metal_cost, price);
        let told = buy(&mut sim);
        assert!(
            matches!(told[..], [EventKind::Fighters(FighterEvent::FighterBought { metal, .. })] if metal == price),
            "{told:?}"
        );
        assert_eq!(sim.snapshot().metal, left);
    }
    assert_eq!(fighters(&sim).metal_cost, 34);
    assert_eq!(buy(&mut sim), refused(RefusedReason::NotEnoughMetal));
    until(&mut sim, |now| {
        now.fighters.as_ref().is_some_and(|all| all.all.len() == 3)
    });
    assert_eq!(fighters(&sim).metal_cost, 34);
    // The first wave wrecks the one in its way.
    until(&mut sim, |now| {
        now.waves
            .as_ref()
            .is_some_and(|waves| !waves.enemies.is_empty())
    });
    let enemy = enemies(&sim)[0].clone();
    send(&mut sim, &[1], enemy.x, enemy.y);
    until(&mut sim, |now| {
        now.fighters.as_ref().is_some_and(|all| all.all.len() == 2)
    });
    assert_eq!(fighters(&sim).metal_cost, 27);
}

#[test]
fn each_level_of_the_command_center_allows_more() {
    let mut rules = rules_with_fighters();
    let on = content("levels").replace("\"on\": false,", "");
    let mut levels: LevelRules = serde_json::from_str(&on).unwrap();
    levels.goods_discount = None;
    for price in &mut levels.prices {
        (price.metal, price.rare_metal) = (1, 0);
    }
    rules.levels = Some(levels);
    let fighter_rules = rules.fighters.as_mut().unwrap();
    fighter_rules.metal_cost = 1;
    fighter_rules.most_by_level = vec![1, 2];
    let mut sim = with_metal(rules.clone());
    for most in [1, 2, 2] {
        assert_eq!(fighters(&sim).most, most);
        for _ in 1..most {
            buy(&mut sim);
        }
        assert_eq!(buy(&mut sim), refused(RefusedReason::TooManyFighters));
        let count = fighters(&sim).all.len() + fighters(&sim).ready_at_steps.len();
        assert_eq!(count, most as usize);
        let save = sim.save("test", Land::Flat);
        assert_eq!(Sim::load(&save).unwrap().0, sim);
        let specialist = Specialist::Builder;
        give(
            &mut sim,
            Order::Levels(LevelOrder::BuyLevel {
                specialist,
                pay: Pay::Metal,
            }),
        );
    }

    // The free ones must fit the first level.
    rules.fighters.as_mut().unwrap().at_start = 2;
    let error = Sim::new(1, rules, Region::flat()).unwrap_err();
    assert!(format!("{error:?}").contains("at_start is 2"), "{error:?}");
}

#[test]
fn a_group_goes_together_and_stands_apart() {
    let mut sim = with_metal(rules_with_fighters());
    buy(&mut sim);
    run(&mut sim, 50);
    let pad = sim.snapshot().pad;
    let (x, y) = (pad.x - 2000, pad.y);
    let answer = send(&mut sim, &[2, 1], x, y);
    let ordered = |fighter, x| EventKind::Fighters(FighterEvent::FighterOrdered { fighter, x, y });
    assert_eq!(answer, [ordered(2, x), ordered(1, x + 256)]);
    run(&mut sim, 10);
    let one = fighter(&sim, 1);
    assert_eq!((one.x, one.y), (pad.x - 400, pad.y));
    assert_eq!(
        (one.target_x, one.post_x, one.route.len()),
        (x + 256, x + 256, 1)
    );
    // The same order again changes nothing on the way.
    send(&mut sim, &[2, 1], x, y);
    let events = told(&run(&mut sim, 60));
    let arrived = |fighter, x| FighterEvent::FighterArrived {
        fighter,
        x,
        y,
        sheltered: false,
    };
    assert_eq!(events, [arrived(1, x + 256), arrived(2, x)]);
    assert!(fighter(&sim, 1).route.is_empty());
}

#[test]
fn an_order_that_makes_no_sense_changes_nothing() {
    let mut sim = sim_with(1, rules_with_fighters());
    let before = sim.snapshot();
    for (ids, x, reason) in [
        (vec![], 100, RefusedReason::NotUnderstood),
        (vec![1, 1], 100, RefusedReason::NotUnderstood),
        (vec![1, 2], 100, RefusedReason::NoSuchFighter),
        (vec![1], -1, RefusedReason::OutsideMap),
        (vec![1], MAP_SIZE, RefusedReason::OutsideMap),
    ] {
        assert_eq!(send(&mut sim, &ids, x, 100), refused(reason), "{ids:?} {x}");
    }
    assert_eq!(sim.snapshot(), before);
}

#[test]
fn it_drives_around_what_a_crew_cannot_cross() {
    let mut rules = rules_with_fighters();
    rules.crews.walk_around = true;
    let mut sim = Sim::new(SEED, rules, Land::Generated.region(SEED)).unwrap();
    let (x, y) = LEDGE;
    let before = sim.snapshot();
    let answer = send(&mut sim, &[1], x, y);
    assert_eq!(answer, refused(RefusedReason::NoWayThere));
    assert_eq!(sim.snapshot(), before);

    let (x, y) = BEHIND_CLIFF;
    send(&mut sim, &[1], x, y);
    let one = fighter(&sim, 1);
    assert!(one.route.len() > 1, "{one:?}");
    until(&mut sim, |now| {
        now.fighters.as_ref().unwrap().all[0].route.is_empty()
    });
    let one = fighter(&sim, 1);
    assert_eq!((one.x, one.y), (x, y));
    // Home and back again around the same cliff.
    let events = told(&until(&mut sim, |now| now.fall == 2));
    let arrivals = events
        .iter()
        .filter(|said| matches!(said, FighterEvent::FighterArrived { .. }));
    assert_eq!(arrivals.count(), 2);
    let one = fighter(&sim, 1);
    assert_eq!((one.x, one.y, one.home), (x, y, None));
}

#[test]
fn enemies_stop_for_it_and_go_on_once_it_leaves() {
    let mut rules = rules_with_fighters();
    rules.fighters.as_mut().unwrap().damage_per_second = 0;
    let mut sim = calm_with_a_guard(rules, 1500);
    until(&mut sim, |now| {
        now.fighters.as_ref().unwrap().all[0].health < 100
    });
    let guard = fighter(&sim, 1);
    let first = enemies(&sim)[0].clone();
    let away = f64::from(first.x - guard.x).hypot(f64::from(first.y - guard.y));
    assert!((355.0..=384.0).contains(&away), "{away}");
    let events = run(&mut sim, 10);
    let now = enemies(&sim)[0].clone();
    assert_eq!((now.x, now.y), (first.x, first.y), "it stands still");
    let hits: Vec<(u32, u32)> = (told(&events).iter())
        .filter_map(|said| match *said {
            FighterEvent::EnemyHitFighter { enemy, damage, .. } => Some((enemy, damage)),
            _ => None,
        })
        .collect();
    assert_eq!(hits, [(1, 5)]);
    // It is called back, and the way is free.
    let pad = sim.snapshot().pad;
    send(&mut sim, &[1], MAP_SIZE - pad.x / 4, pad.y / 4);
    run(&mut sim, 40);
    let now = enemies(&sim)[0].clone();
    assert_ne!((now.x, now.y), (first.x, first.y));
}

#[test]
fn enemies_go_on_once_it_is_lost() {
    let mut rules = rules_with_fighters();
    rules.salvage.old_pile_metal = 100;
    let fighters = rules.fighters.as_mut().unwrap();
    (fighters.damage_per_second, fighters.goes_home_under) = (0, 0);
    let mut sim = calm_with_a_guard(rules, 1500);
    give(&mut sim, Order::Gather { crew: 1, pile: 1 });
    let events = until(&mut sim, |now| {
        now.fighters.as_ref().unwrap().all.is_empty()
    });
    let (Some(FighterEvent::FighterLost { x, y, .. }), Some(wreck)) = (
        told(&events).iter().rev().nth(1).cloned(),
        told(&events).last().cloned(),
    ) else {
        panic!("{:?}", told(&events).last());
    };
    let FighterEvent::WreckLeft {
        pile,
        x: wreck_x,
        y: wreck_y,
        metal: 25,
    } = wreck
    else {
        panic!("{wreck:?}");
    };
    assert_eq!((wreck_x, wreck_y), (x, y));
    let piles = sim.snapshot().piles;
    let left = piles.iter().find(|one| one.id == pile).unwrap();
    assert_eq!((left.x, left.y, left.metal, left.rare_metal), (x, y, 25, 0));
    // Its place can be bought again, with an id of its own.
    buy(&mut sim);
    let events = run(&mut sim, 50);
    let ready = |said: &FighterEvent| matches!(said, FighterEvent::FighterReady { fighter: 2, .. });
    assert!(told(&events).iter().any(ready));
    until(&mut sim, |now| {
        let waves = now.waves.as_ref().unwrap();
        waves.enemies.iter().any(|enemy| enemy.at_pad)
    });
}

#[test]
fn it_shoots_the_nearest_enemy_once_a_second() {
    let mut rules = rules_with_fighters();
    rules.fighters.as_mut().unwrap().health = 1000;
    let mut sim = calm_with_a_guard(rules, 1500);
    let events = until(&mut sim, |now| {
        let here = &now.waves.as_ref().unwrap().here;
        here.as_ref().unwrap().left < 4
    });
    let mut shots = Vec::new();
    for event in &events {
        if let EventKind::Fighters(FighterEvent::FighterFired { enemy, damage, .. }) = event.kind {
            shots.push((event.step, enemy, damage));
        }
    }
    let first = shots[0].0;
    let all: Vec<(u32, u32, u32)> = (0..10).map(|shot| (first + 10 * shot, 1, 10)).collect();
    assert_eq!(shots, all);
    let hurt = events.iter().filter(|event| {
        matches!(
            event.kind,
            EventKind::Waves(
                WaveEvent::EnemyHurt {
                    fighter: Some(1),
                    crew: None,
                    ..
                } | WaveEvent::EnemyWrecked {
                    fighter: Some(1),
                    crew: None,
                    ..
                }
            )
        )
    });
    assert_eq!(hurt.count(), 11, "ten shots, and then it is wrecked");
    // Its wreck has metal.
    let wrecks = told(&events);
    let wrecks = wrecks
        .iter()
        .filter(|said| matches!(said, FighterEvent::WreckLeft { metal: 10, .. }));
    assert_eq!(wrecks.count(), 1);
}

#[test]
fn it_also_shoots_while_it_drives() {
    let mut rules = rules_with_fighters();
    rules.fighters.as_mut().unwrap().speed_per_second = 20;
    let mut sim = calm_with_a_guard(rules, 3000);
    until(&mut sim, |now| {
        let fighter = &now.fighters.as_ref().unwrap().all[0];
        fighter.enemy.is_some() && !fighter.route.is_empty()
    });
    let events = told(&run(&mut sim, 10));
    let fired = |said: &FighterEvent| matches!(said, FighterEvent::FighterFired { .. });
    assert!(events.iter().any(fired), "{events:?}");
}

/// The reach of a fighter is shorter than the outpost is wide.
#[test]
fn one_at_the_outpost_guards_all_of_it() {
    let mut rules = rules_with_fighters();
    rules.fighters.as_mut().unwrap().reach = 400;
    let mut sim = sim_with(1, rules);
    until(&mut sim, |now| (now.fall, now.phase) == (3, Phase::Calm));
    // At the far side from where they come.
    let (x, y) = on_the_way(&sim, &waves(&sim).here.unwrap(), -600);
    send(&mut sim, &[1], x, y);
    let pad = sim.snapshot().pad.health;
    until(&mut sim, |now| {
        now.waves
            .as_ref()
            .unwrap()
            .enemies
            .iter()
            .any(|one| one.at_pad)
    });
    let events = run(&mut sim, 10);
    let said = told(&events);
    assert!(
        said.iter()
            .any(|one| matches!(one, FighterEvent::FighterFired { .. }))
    );
    assert!(
        said.iter()
            .any(|one| matches!(one, FighterEvent::EnemyHitFighter { .. }))
    );
    assert_eq!(sim.snapshot().pad.health, pad, "they hit the fighter first");
    // One outside leaves the outpost to them.
    send(&mut sim, &[1], 100, 100);
    run(&mut sim, 60);
    assert!(sim.snapshot().pad.health < pad);
}

#[test]
fn it_comes_before_a_crew_and_crews_hit_for_less() {
    let mut rules = rules_with_fighters();
    rules.fighters.as_mut().unwrap().damage_per_second = 0;
    rules.crews.speed_per_second = MAP_SIZE;
    rules.waves.as_mut().unwrap().first_count = 1;
    let mut sim = calm_with_a_guard(rules, 1500);
    until(&mut sim, |now| {
        now.fighters.as_ref().unwrap().all[0].health < 100
    });
    let first = enemies(&sim)[0].clone();
    give(&mut sim, move_crew(1, first.x, first.y));
    let events = run(&mut sim, 20);
    let said: Vec<&WaveEvent> = (events.iter())
        .filter_map(|event| match &event.kind {
            EventKind::Waves(said) => Some(said),
            _ => None,
        })
        .collect();
    assert!(
        !said
            .iter()
            .any(|one| matches!(one, WaveEvent::EnemyHitCrew { .. }))
    );
    let crew_hit = |one: &&&WaveEvent| {
        matches!(
            one,
            WaveEvent::EnemyHurt {
                crew: Some(1),
                damage: 2,
                ..
            }
        )
    };
    assert_eq!(said.iter().filter(crew_hit).count(), 2);
    assert_eq!(waves(&sim).crew_hits_for_per_second, 2);
}

#[test]
fn a_hurt_one_goes_home_and_comes_back_mended() {
    let mut rules = rules_with_fighters();
    rules.fighters.as_mut().unwrap().damage_per_second = 0;
    rules.fighters.as_mut().unwrap().speed_per_second = 2000;
    rules.waves.as_mut().unwrap().first_count = 1;
    rules.waves.as_mut().unwrap().marcher.speed_per_second = 20;
    let mut sim = calm_with_a_guard(rules, 2000);
    let post = (fighter(&sim, 1).post_x, fighter(&sim, 1).post_y);
    // An order to be somewhere else than where the enemy is, as it walks slowly.
    let route = waves(&sim).here.unwrap().route;
    until(&mut sim, |now| {
        !now.waves.as_ref().unwrap().enemies.is_empty()
    });
    send(&mut sim, &[1], route[0].x, route[0].y);
    let events = until(&mut sim, |now| {
        now.fighters.as_ref().unwrap().all[0].home.is_some()
    });
    let pad = sim.snapshot().pad;
    let home = FighterEvent::FighterGoesHome {
        fighter: 1,
        reason: HomeReason::Damage,
        x: pad.x,
        y: pad.y,
    };
    assert!(told(&events).contains(&home));
    let health = fighter(&sim, 1).health;
    assert!(health < 30, "{health}");
    let events = until(&mut sim, |now| {
        now.fighters.as_ref().unwrap().all[0].home.is_none()
    });
    let said = told(&events);
    let place = |one: &FighterEvent| said.iter().position(|said| said == one);
    let arrived = place(&FighterEvent::FighterArrived {
        fighter: 1,
        x: pad.x,
        y: pad.y,
        sheltered: true,
    });
    let mended = place(&FighterEvent::FighterMended {
        fighter: 1,
        x: pad.x,
        y: pad.y,
    });
    let returns = place(&FighterEvent::FighterReturns {
        fighter: 1,
        x: route[0].x,
        y: route[0].y,
    });
    assert!(
        arrived.unwrap() < mended.unwrap() && mended < returns,
        "{said:?}"
    );
    assert_eq!(fighter(&sim, 1).health, 100);
    assert_ne!(post, (route[0].x, route[0].y));
}

#[test]
fn a_hurt_one_that_is_sent_out_again_stays_out() {
    let mut rules = rules_with_fighters();
    rules.fighters.as_mut().unwrap().damage_per_second = 0;
    let mut sim = calm_with_a_guard(rules, 1500);
    until(&mut sim, |now| {
        now.fighters.as_ref().unwrap().all[0].home.is_some()
    });
    let (x, y) = on_the_way(&sim, &waves(&sim).here.unwrap(), 1500);
    send(&mut sim, &[1], x, y);
    let events = until(&mut sim, |now| {
        now.fighters.as_ref().unwrap().all.is_empty()
    });
    let goes = |said: &FighterEvent| matches!(said, FighterEvent::FighterGoesHome { .. });
    assert!(!told(&events).iter().any(goes));
}

#[test]
fn they_hide_from_slag_and_go_back_after_it() {
    let mut sim = with_metal(rules_with_fighters());
    let pad = sim.snapshot().pad;
    let (x, y) = (pad.x + 1000, pad.y);
    send(&mut sim, &[1], x, y);
    let events = until(&mut sim, |now| now.phase == Phase::Warning);
    let home = FighterEvent::FighterGoesHome {
        fighter: 1,
        reason: HomeReason::Slag,
        x: pad.x,
        y: pad.y,
    };
    assert!(told(&events).contains(&home));
    until(&mut sim, |now| now.phase == Phase::Fall);
    assert!(fighter(&sim, 1).sheltered);
    // One that comes now comes into the shelter.
    buy(&mut sim);
    run(&mut sim, 50);
    assert!(fighter(&sim, 2).sheltered);
    until(&mut sim, |now| now.phase == Phase::Salvage);
    let events = run(&mut sim, 1);
    let said = told(&events);
    assert!(said.contains(&FighterEvent::FighterReturns { fighter: 1, x, y }));
    assert!(
        said.iter()
            .any(|one| matches!(one, FighterEvent::FighterReturns { fighter: 2, .. }))
    );
    run(&mut sim, 40);
    assert_eq!((fighter(&sim, 1).x, fighter(&sim, 1).home), (x, None));
}

#[test]
fn an_order_during_the_warning_keeps_it_out_or_in() {
    let mut sim = sim_with(1, rules_with_fighters());
    run(&mut sim, WARNING_AT);
    let pad = sim.snapshot().pad;
    send(&mut sim, &[1], pad.x + 1000, pad.y);
    run(&mut sim, 30);
    let one = fighter(&sim, 1);
    assert_eq!(
        (one.x, one.home, one.sheltered),
        (pad.x + 1000, None, false)
    );
    // To the outpost means into its shelter.
    send(&mut sim, &[1], pad.x + 300, pad.y);
    run(&mut sim, 30);
    let one = fighter(&sim, 1);
    assert_eq!(
        (one.x, one.home, one.sheltered),
        (pad.x, Some(HomeReason::Slag), true)
    );
    until(&mut sim, |now| now.phase == Phase::Salvage);
    run(&mut sim, 20);
    assert_eq!(fighter(&sim, 1).x, pad.x + 300);
}

#[test]
fn slag_hurts_one_outside_and_none_in_the_shelter() {
    for stays_out in [false, true] {
        let mut sim = warning_of_heavy_slag(0);
        let pad = sim.snapshot().pad;
        if stays_out {
            send(&mut sim, &[1], pad.x + 1000, pad.y);
        }
        let events = told(&until(&mut sim, |now| now.phase == Phase::Salvage));
        let hurts = events.iter().filter(|said| {
            matches!(
                said,
                FighterEvent::FighterHurt {
                    damage: 10,
                    cover: Cover::None,
                    ..
                }
            )
        });
        let saved = events.iter().any(|said| {
            matches!(
                said,
                FighterEvent::FighterSaved {
                    reason: SavedReason::Shelter,
                    ..
                }
            )
        });
        assert_eq!(hurts.count(), if stays_out { 4 } else { 0 });
        assert_eq!(saved, !stays_out);
        assert_eq!(fighter(&sim, 1).health, if stays_out { 60 } else { 100 });
    }
}

/// It waits in the middle of a zone that lies on ground nobody has seen.
#[test]
fn slag_that_hurts_one_was_always_forecast() {
    let mut told = 0;
    for seed in 0..20 {
        let mut rules = rules_with_fighters();
        let fighters = rules.fighters.as_mut().unwrap();
        (fighters.speed_per_second, fighters.health) = (10_000, 10_000);
        fighters.goes_home_under = 0;
        rules.falls = super::rules().falls;
        let mut open = sim_with(seed, rules.clone());
        rules.scouting = hiding_rules().scouting;
        let mut sim = sim_with(seed, rules);
        run(&mut sim, WARNING_AT);
        run(&mut open, WARNING_AT);
        let known = sim.snapshot().zones;
        let hidden = open.snapshot().zones;
        let Some(zone) = hidden.iter().find(|zone| !known.contains(zone)) else {
            continue;
        };
        let mut events = send(&mut sim, &[1], zone.x, zone.y);
        assert!(
            !forecast(&events, zone.zone),
            "seed {seed}: it is not there yet"
        );
        while sim.snapshot().phase != Phase::Salvage {
            events.extend(sim.advance().into_iter().map(|event| event.kind));
        }
        for event in &events {
            let EventKind::Fighters(FighterEvent::FighterHurt { zone: id, .. }) = event else {
                continue;
            };
            let was_known = known.iter().any(|zone| zone.zone == *id);
            assert!(
                was_known || forecast(&events, *id),
                "seed {seed}: {event:?}"
            );
            told += u32::from(*id == zone.zone);
        }
    }
    assert!(told > 0);
}

/// One waits beside a shield and one under it.
#[test]
fn one_out_in_the_open_is_told_when_it_stands_in_an_exact_zone() {
    let (mut told, mut spared) = (0, 0);
    for seed in 0..40 {
        let mut rules = rules_with_fighters();
        rules.falls = super::rules().falls;
        rules.falls.rough = Some(RoughRules {
            first_fall: 1,
            radius: 1_536,
            exact_seconds: 10,
            narrows: None,
        });
        let fighters = rules.fighters.as_mut().unwrap();
        (fighters.at_start, fighters.health) = (2, 10_000);
        rules.shields.health = 10_000;
        let mut sim = sim_with(seed, rules);
        run(&mut sim, WARNING_AT);
        let pad = sim.snapshot().pad;
        send(&mut sim, &[1], pad.x + 1_500, pad.y);
        send(&mut sim, &[2], pad.x + 800, pad.y);
        while sim.snapshot().phase != Phase::Salvage {
            let events = sim.advance();
            let all = fighters_out(&sim);
            for event in &events {
                let EventKind::Rough(RoughEvent::ZoneExact(zone)) = &event.kind else {
                    continue;
                };
                for one in &all {
                    let was_told = events.iter().any(|event| {
                        matches!(event.kind, EventKind::Fighters(FighterEvent::FighterInZone {
                            fighter, zone: id, x, y, lands_at_step,
                        }) if (fighter, id, x, y) == (one.id, zone.zone, one.x, one.y)
                            && lands_at_step == event.step + 100)
                    });
                    let reach = zone.radius + zone.blast_radius;
                    let in_it = (one.x - zone.x).pow(2) + (one.y - zone.y).pow(2) <= reach.pow(2);
                    let shields = sim.snapshot().shields;
                    let covered = shields.iter().any(|shield| {
                        let (dx, dy) = (one.x - shield.x, one.y - shield.y);
                        dx.pow(2) + dy.pow(2) <= shield.radius.pow(2)
                    });
                    assert_eq!(was_told, in_it && !covered, "seed {seed}: {one:?}");
                    told += u32::from(was_told);
                    spared += u32::from(in_it && covered);
                }
            }
        }
    }
    assert!(told > 10 && spared > 10, "{told} {spared}");
}

fn fighters_out(sim: &Sim) -> Vec<FighterView> {
    let mut all = fighters(sim).all;
    all.retain(|one| !one.sheltered);
    all
}

fn forecast(events: &[EventKind], id: u32) -> bool {
    let of = |event: &EventKind| matches!(event, EventKind::ZoneForecast(zone) if zone.zone == id);
    events.iter().any(of)
}

#[test]
fn a_shield_keeps_slag_off_it() {
    let mut sim = warning_of_heavy_slag(1500);
    let pad = sim.snapshot().pad;
    send(&mut sim, &[1], pad.x + 1000, pad.y);
    let events = told(&until(&mut sim, |now| now.phase == Phase::Salvage));
    let saved = |said: &FighterEvent| {
        matches!(
            said,
            FighterEvent::FighterSaved {
                reason: SavedReason::Shield,
                shield: Some(_),
                ..
            }
        )
    };
    assert!(events.iter().any(saved), "{events:?}");
    assert_eq!(fighter(&sim, 1).health, 100);
}

#[test]
fn one_part_is_for_all_of_them_and_for_those_that_come_later() {
    for (part, full, reach) in [("extra_plates", 300, 512), ("long_gun", 100, 768)] {
        let mut rules = rules_with_fighters();
        rules.upgrades = upgrades::shipped_parts();
        let mut sim = with_metal(rules);
        let numbers = |sim: &Sim, id| {
            let now = fighter(sim, id);
            (now.health, now.max_health, now.reach)
        };
        let fit = upgrades::fit;
        // Nobody has to be home, and it is not for one alone.
        let pad = sim.snapshot().pad;
        send(&mut sim, &[1], pad.x + 2000, pad.y);
        run(&mut sim, 100);
        assert_eq!(
            fit(&mut sim, part, 1),
            refused(RefusedReason::NoSuchFighter)
        );
        let events = fit(&mut sim, part, 0);
        assert!(
            matches!(
                events[..],
                [EventKind::Upgrades(
                    slagfall_sim::UpgradeEvent::UpgradeFitted {
                        on: UpgradeTarget::Fighter,
                        id: 0,
                        ..
                    }
                )]
            ),
            "{events:?}"
        );
        assert_eq!(numbers(&sim, 1), (full, full, reach), "{part}");
        buy(&mut sim);
        run(&mut sim, 50);
        assert_eq!(numbers(&sim, 2), (full, full, reach), "{part}");
        // One choice for the whole run.
        for other in ["extra_plates", "long_gun"] {
            let again = fit(&mut sim, other, 0);
            assert_eq!(again, refused(RefusedReason::AlreadyFitted), "{other}");
        }
    }
}

#[test]
fn a_part_adds_health_but_heals_nothing() {
    let mut rules = rules_with_fighters();
    rules.upgrades = upgrades::shipped_parts();
    rules.fighters.as_mut().unwrap().damage_per_second = 0;
    rules.fighters.as_mut().unwrap().goes_home_under = 0;
    let mut sim = sim_with(1, rules);
    until(&mut sim, |now| (now.fall, now.phase) == (3, Phase::Calm));
    let from = waves(&sim).here.or(waves(&sim).coming).unwrap().route[0];
    send(&mut sim, &[1], from.x, from.y);
    until(&mut sim, |now| {
        let one = &now.fighters.as_ref().unwrap().all[0];
        one.health < one.max_health && now.phase == Phase::Calm
    });
    let before = fighter(&sim, 1);
    assert!(before.health > 0, "{before:?}");
    upgrades::fit(&mut sim, "extra_plates", 0);
    let after = fighter(&sim, 1);
    assert_eq!((before.max_health, after.max_health), (100, 300));
    assert_eq!(300 - after.health, 100 - before.health);
}

#[test]
fn a_part_is_fitted_only_in_the_calm() {
    let mut rules = rules_with_fighters();
    rules.upgrades = upgrades::shipped_parts();
    let mut sim = sim_with(1, rules);
    until(&mut sim, |now| now.phase == Phase::Warning);
    assert_eq!(
        upgrades::fit(&mut sim, "extra_plates", 0),
        refused(RefusedReason::NotCalm)
    );
}

#[test]
fn one_with_a_part_mends_to_its_own_full_health_before_it_goes_out() {
    let mut rules = rules_with_fighters();
    rules.upgrades = upgrades::shipped_parts();
    rules.fighters.as_mut().unwrap().damage_per_second = 0;
    rules.fighters.as_mut().unwrap().speed_per_second = 2000;
    rules.waves.as_mut().unwrap().first_count = 1;
    rules.waves.as_mut().unwrap().marcher.speed_per_second = 20;
    let mut sim = sim_with(1, rules);
    until(&mut sim, |now| (now.fall, now.phase) == (3, Phase::Calm));
    upgrades::fit(&mut sim, "extra_plates", 0);
    // Where the enemy comes from, so that it has left that place once the fighter is back.
    let from = waves(&sim).here.unwrap().route[0];
    until(&mut sim, |now| {
        !now.waves.as_ref().unwrap().enemies.is_empty()
    });
    send(&mut sim, &[1], from.x, from.y);
    let is_home = |now: &slagfall_sim::Snapshot| now.fighters.as_ref().unwrap().all[0].home;
    until(&mut sim, |now| is_home(now).is_some());
    let mut before = fighter(&sim, 1).health;
    assert!(before < 30, "{before}");
    let events = until(&mut sim, |now| is_home(now).is_none());
    let said = told(&events);
    let mended = said
        .iter()
        .filter(|one| matches!(one, FighterEvent::FighterMended { .. }));
    assert_eq!(mended.count(), 1);
    before = fighter(&sim, 1).health;
    assert_eq!((before, fighter(&sim, 1).max_health), (300, 300));
}

#[test]
fn a_long_gun_shoots_further_and_the_part_outlasts_a_lost_one() {
    let mut rules = rules_with_fighters();
    rules.upgrades = upgrades::shipped_parts();
    rules.fighters.as_mut().unwrap().goes_home_under = 0;
    // A gun far from the fight, with the same id.
    let with = guns::rules_with_guns();
    (rules.guns, rules.buildings) = (with.guns, with.buildings);
    rules.crews.speed_per_second = MAP_SIZE;
    let mut sim = sim_with(1, rules);
    give(&mut sim, Order::Gather { crew: 1, pile: 1 });
    until(&mut sim, |now| now.metal > 0);
    give(&mut sim, Order::ShelterCrew { crew: 1 });
    let pad = sim.snapshot().pad;
    assert_eq!(guns::gun_at(&mut sim, (pad.x, pad.y + 1500)), 1);
    upgrades::fit(&mut sim, "heavy_barrel", 1);
    upgrades::fit(&mut sim, "long_gun", 0);
    until(&mut sim, |now| now.fall == 3);
    let wave = waves(&sim).coming.or(waves(&sim).here).unwrap();
    let (x, y) = on_the_way(&sim, &wave, 1500);
    send(&mut sim, &[1], x, y);
    let mut first = None;
    while !fighters(&sim).all.is_empty() {
        for said in told(&sim.advance()) {
            if let FighterEvent::FighterFired {
                x,
                y,
                enemy_x,
                enemy_y,
                ..
            } = said
            {
                first.get_or_insert(f64::from(enemy_x - x).hypot(f64::from(enemy_y - y)));
            }
        }
        if sim.step().is_multiple_of(50) {
            let (loaded, _) = Sim::load(&sim.save("run", Land::Flat)).unwrap();
            assert_eq!(loaded.snapshot(), sim.snapshot());
        }
    }
    let first = first.unwrap();
    assert!((650.0..=768.0).contains(&first), "{first}");
    let left = sim.snapshot().upgrades.unwrap().fitted;
    let left: Vec<_> = left.iter().map(|one| (one.on, one.id)).collect();
    let both = [(UpgradeTarget::Building, 1), (UpgradeTarget::Fighter, 0)];
    assert_eq!(left, both);
}

#[test]
fn a_run_goes_on_the_same_after_loading() {
    let mut rules = rules_with_fighters();
    rules.falls.blast_radius_per_size = 512;
    let mut sim = sim_with(1, rules);
    buy(&mut sim);
    let mut held = false;
    while sim.outcome().is_none() {
        let step = sim.step();
        if step.is_multiple_of(290) {
            let all: Vec<u32> = fighters(&sim).all.iter().map(|one| one.id).collect();
            let wave = waves(&sim).here.or(waves(&sim).coming);
            if let Some(wave) = wave
                && !all.is_empty()
            {
                let (x, y) = on_the_way(&sim, &wave, 1400);
                send(&mut sim, &all, x, y);
            }
            buy(&mut sim);
        }
        held |= enemies(&sim).iter().any(|one| !one.at_pad)
            && fighters(&sim).all.iter().any(|one| one.enemy.is_some());
        if step.is_multiple_of(97) {
            let (mut loaded, _) = Sim::load(&sim.save("run", Land::Flat)).unwrap();
            assert_eq!(loaded.snapshot(), sim.snapshot(), "step {step}");
            for _ in 0..40 {
                assert_eq!(loaded.advance(), sim.advance());
            }
            assert_eq!(loaded.snapshot(), sim.snapshot(), "after step {step}");
        } else {
            sim.advance();
        }
    }
    assert!(held);
}
