//! Guns against the hive, the burrowers that answer them, and the brittle shells that guns are
//! good against.

use super::guns::{gun, gun_at, rules_with_guns};
use super::hive::{EAST, FIRST, Place, SEED, break_nest, go_to, hive_rules, knows, nest, news};
use super::hive::{hive, short_sight};
use super::*;
use slagfall_sim::{HiveEvent, HiveOrder, Land, Tactic};

/// Every shot takes one point off a nest. Enemies come only in the last fall, and slag hurts
/// nothing.
fn rules_with_both() -> Rules {
    let mut rules = rules_with_guns();
    rules.hive = Some(hive_rules());
    let hive = rules.hive.as_mut().unwrap();
    (hive.crew_damage_per_second, hive.slag_damage_per_size) = (0, 0);
    let waves = rules.waves.as_mut().unwrap();
    (waves.first_fall, waves.last_stand_extra) = (8, 0);
    rules.falls.count = 8;
    rules.falls.blast_radius_per_size = 0;
    rules.pad.health = 10_000;
    // The guns last, wherever slag comes down.
    for gun in &mut rules.guns.as_mut().unwrap().guns {
        gun.building.health = 10_000;
    }
    rules
}

/// With enough metal for a few guns.
fn with_metal(rules: Rules) -> Sim {
    let mut sim = sim_with(SEED, rules);
    let pile = sim.snapshot().piles[0].id;
    give(&mut sim, Order::Gather { crew: 1, pile });
    while sim.snapshot().metal < 5 {
        sim.advance();
    }
    give(&mut sim, Order::ShelterCrew { crew: 1 });
    sim
}

fn beside((_, x, y): Place) -> (i32, i32) {
    (x + 1024, y)
}

/// Each shot at a nest: the step, the gun, and what the nest has left.
fn shots(events: &[Event]) -> Vec<(u32, u32, u32)> {
    let shot = |event: &Event| match event.kind {
        EventKind::Hive(HiveEvent::NestShot {
            building, health, ..
        }) => Some((event.step, building, health)),
        _ => None,
    };
    events.iter().filter_map(shot).collect()
}

fn to_next_calm(sim: &mut Sim) -> Vec<Event> {
    let left = CYCLE - sim.step() % CYCLE;
    run(sim, left)
}

#[test]
fn a_gun_shoots_by_itself_at_a_nest_in_reach_once_a_second() {
    let mut sim = with_metal(rules_with_both());
    let id = gun_at(&mut sim, beside(EAST));
    assert_eq!(gun(&sim, id).nest, Some(EAST.0));
    let before = nest(&sim, EAST).health;
    let fired = shots(&run(&mut sim, 5 * STEPS_PER_SECOND));
    let left: Vec<u32> = fired.iter().map(|&(.., left)| before - left).collect();
    assert_eq!(left, [1, 2, 3, 4, 5]);
    assert!(
        fired
            .windows(2)
            .all(|two| two[1].0 - two[0].0 == STEPS_PER_SECOND)
    );

    // The rule can be off, and then a gun has nothing to do here.
    let mut rules = rules_with_both();
    rules.hive.as_mut().unwrap().gun_percent = 0;
    let mut sim = with_metal(rules);
    let id = gun_at(&mut sim, beside(EAST));
    assert_eq!(gun(&sim, id).nest, None);
    assert_eq!(shots(&run(&mut sim, 50)), []);
}

#[test]
fn a_gun_shoots_at_an_enemy_rather_than_at_a_nest() {
    let mut rules = rules_with_both();
    rules.waves.as_mut().unwrap().first_fall = 2;
    // So that both are in reach wherever the gun stands.
    rules.guns.as_mut().unwrap().guns[0].reach = MAP_SIZE;
    let mut sim = with_metal(rules);
    let id = gun_at(&mut sim, beside(EAST));
    let (mut at_enemies, mut at_nests) = (0, 0);
    while sim.snapshot().fall < 4 {
        let events = sim.advance();
        let at_enemy = events
            .iter()
            .any(|event| matches!(event.kind, EventKind::Guns(_)));
        let at_nest = !shots(&events).is_empty();
        assert!(!(at_enemy && at_nest), "one shot a second");
        at_enemies += u32::from(at_enemy);
        at_nests += u32::from(at_nest);
        let view = gun(&sim, id);
        assert!(view.target.is_none() || view.nest.is_none());
        let here = sim.snapshot().waves.unwrap().here;
        let enemies = here.map_or(0, |_| sim.snapshot().waves.unwrap().enemies.len());
        assert!(enemies == 0 || view.nest.is_none());
    }
    assert!(at_enemies > 0 && at_nests > 0);
}

#[test]
fn a_gun_gives_no_nest_away_that_nobody_has_found() {
    let mut rules = rules_with_both();
    rules.scouting = Some(short_sight());
    rules.guns.as_mut().unwrap().guns[0].reach = MAP_SIZE;
    let mut sim = with_metal(rules);
    let pad = sim.snapshot().pad;
    let id = gun_at(&mut sim, (pad.x + 1024, pad.y));
    assert!(hive(&sim).nests.is_empty());
    assert_eq!(gun(&sim, id).nest, None);
    assert_eq!(shots(&run(&mut sim, 50)), []);
    give(&mut sim, go_to(2, EAST));
    assert!(!shots(&run(&mut sim, 50)).is_empty());
    assert_eq!(gun(&sim, id).nest, Some(EAST.0));
}

#[test]
fn a_nest_that_a_gun_breaks_leaves_its_metal_on_the_ground() {
    let mut rules = rules_with_both();
    rules.hive.as_mut().unwrap().small_nest.health = 3;
    let mut sim = with_metal(rules);
    let id = gun_at(&mut sim, beside(EAST));
    let metal = sim.snapshot().metal;
    let pile = sim.snapshot().piles.last().unwrap().id + 1;
    let events = news(run(&mut sim, 50));
    let (nest, x, y) = EAST;
    let broken = HiveEvent::NestBroken {
        nest,
        crew: None,
        zone: None,
        building: Some(id),
        x,
        y,
        pile: Some(pile),
        metal: 40,
        rare_metal: 0,
    };
    assert!(events.contains(&broken), "{events:?}");
    assert_eq!(sim.snapshot().metal, metal);
    let left = sim.snapshot().piles.pop().unwrap();
    assert_eq!((left.id, left.x, left.y, left.metal), (pile, x, y, 40));
    assert_eq!(gun(&sim, id).nest, None);
}

#[test]
fn broken_pods_announce_nothing() {
    let mut rules = rules_with_both();
    let hive = rules.hive.as_mut().unwrap();
    hive.small_nest.health = 10_000;
    let mut sim = with_metal(rules);
    gun_at(&mut sim, beside(EAST));
    to_next_calm(&mut sim);
    let coming = |sim: &Sim, tactic| knows(sim, tactic).map(|view| view.percent_once_hatched);
    assert_eq!(coming(&sim, Tactic::Guns), Some(Some(50)));
    assert_eq!(coming(&sim, Tactic::Breaking), Some(Some(150)));

    give(&mut sim, Order::Hive(HiveOrder::BreakPods { crew: 2 }));
    while hive_pods(&sim) {
        run(&mut sim, 1);
    }
    assert_eq!(coming(&sim, Tactic::Guns), Some(None));
    // Nobody broke a nest, and nothing is coming any more.
    assert_eq!(coming(&sim, Tactic::Breaking), None);
}

fn hive_pods(sim: &Sim) -> bool {
    sim.snapshot().hive.unwrap().pods.is_some()
}

/// The hive learns guns in one fall and answers them in the next, and then crews break its nests
/// faster than ever.
#[test]
fn burrowers_hide_from_guns_and_leave_nests_weaker_against_crews() {
    let mut rules = rules_with_both();
    rules.hive.as_mut().unwrap().small_nest.health = 10_000;
    let mut sim = with_metal(rules);
    gun_at(&mut sim, beside(EAST));
    let learned = news(to_next_calm(&mut sim));
    let growing = HiveEvent::HiveGrowing {
        tactic: Tactic::Guns,
        hatches_after_fall: 2,
    };
    assert!(learned.contains(&growing), "{learned:?}");
    // Nothing counts before the pods hatch, but the player hears what will.
    let percent = |sim: &Sim, tactic| {
        let view = knows(sim, tactic).unwrap();
        (view.harm_percent, view.percent_once_hatched)
    };
    assert_eq!(percent(&sim, Tactic::Guns), (100, Some(50)));
    assert_eq!(percent(&sim, Tactic::Breaking), (100, Some(150)));
    // The gun did the most again, so the answer is there already and nothing grows.
    let learned = news(to_next_calm(&mut sim));
    let tactic = Tactic::Guns;
    let nothing = HiveEvent::HiveGrowsNothing {
        tactic,
        answered: true,
    };
    assert!(learned.contains(&nothing), "{learned:?}");
    assert!(hive(&sim).pods.is_none() && knows(&sim, tactic).unwrap().grows_nothing);
    assert_eq!(percent(&sim, Tactic::Guns), (50, None));

    // The player hears both halves, though no crew has broken anything yet.
    assert_eq!(knows(&sim, Tactic::Guns).unwrap().harm_percent, 50);
    let breaking = knows(&sim, Tactic::Breaking).unwrap();
    assert_eq!((breaking.last_share, breaking.harm_percent), (0, 150));

    let before = nest(&sim, EAST).health;
    run(&mut sim, 4 * STEPS_PER_SECOND);
    assert_eq!(before - nest(&sim, EAST).health, 2);

    let before = nest(&sim, FIRST).health;
    give(&mut sim, break_nest(2, FIRST));
    let worked = |events: Vec<Event>| {
        let works = |event: &Event| {
            matches!(
                event.kind,
                EventKind::Hive(HiveEvent::NestWorked { crew: 2, .. })
            )
        };
        events.into_iter().filter(works).count() as u32
    };
    let seconds = worked(run(&mut sim, 10 * STEPS_PER_SECOND));
    // 3 a second, and half as much again.
    let harm = before - nest(&sim, FIRST).health;
    assert!(seconds > 5);
    assert_eq!(harm, seconds * 9 / 2);
}

/// Guns, then crews, then guns again. Each answer takes the place of the one before.
#[test]
fn the_answer_follows_the_player_there_and_back() {
    let mut rules = rules_with_both();
    let hive_rules = rules.hive.as_mut().unwrap();
    hive_rules.small_nest.health = 10_000;
    hive_rules.watcher.stopped_within = 0;
    let mut sim = with_metal(rules);
    gun_at(&mut sim, beside(EAST));
    let mut hatched = Vec::new();
    for fall in 1..=6 {
        // One crew does far more than one gun, until it is called away.
        if fall == 3 {
            give(&mut sim, break_nest(2, EAST));
        } else if fall == 5 {
            give(&mut sim, go_to(2, FIRST));
        }
        for event in news(to_next_calm(&mut sim)) {
            if let HiveEvent::HiveHatched { tactic } = event {
                hatched.push((fall, tactic));
            }
        }
        let tactics = hive(&sim).tactics;
        assert!(tactics.iter().filter(|view| view.answered).count() <= 1);
    }
    let (guns, crews) = (Tactic::Guns, Tactic::Breaking);
    assert_eq!(hatched, [(2, guns), (4, crews), (6, guns)]);
}

/// The other way round: the hive learns crews in one fall, and the thick shells that it answers
/// with are brittle.
#[test]
fn thick_shells_stop_crews_and_leave_nests_weaker_against_guns() {
    let mut rules = rules_with_both();
    rules.hive.as_mut().unwrap().small_nest.health = 10_000;
    let mut sim = with_metal(rules);
    give(&mut sim, break_nest(2, EAST));
    to_next_calm(&mut sim);
    let percent = |sim: &Sim, tactic| {
        let view = knows(sim, tactic).unwrap();
        (
            view.last_share,
            view.harm_percent,
            view.percent_once_hatched,
        )
    };
    // The player hears of it before the pods hatch, though no gun has ever fired.
    assert_eq!(percent(&sim, Tactic::Breaking), (100, 100, Some(50)));
    assert_eq!(percent(&sim, Tactic::Guns), (0, 100, Some(150)));
    to_next_calm(&mut sim);
    assert_eq!(percent(&sim, Tactic::Breaking), (100, 50, None));
    assert_eq!(percent(&sim, Tactic::Guns), (0, 150, None));

    give(&mut sim, Order::ShelterCrew { crew: 2 });
    gun_at(&mut sim, beside(EAST));
    let before = nest(&sim, EAST).health;
    run(&mut sim, 4 * STEPS_PER_SECOND);
    assert_eq!(before - nest(&sim, EAST).health, 6);
}

#[test]
fn a_save_made_while_a_gun_shoots_at_a_nest_goes_on_the_same() {
    let mut sim = with_metal(rules_with_both());
    gun_at(&mut sim, beside(EAST));
    run(&mut sim, 7);
    let mut twin = Sim::load(&sim.save("test", Land::Flat)).unwrap().0;
    assert_eq!(run(&mut sim, 2 * CYCLE), run(&mut twin, 2 * CYCLE));
}

/// A region that the hive holds may have no waves, and the guns are still of use there.
#[test]
fn guns_shoot_at_nests_without_any_waves() {
    let mut rules = rules_with_both();
    rules.waves = None;
    let mut sim = with_metal(rules);
    gun_at(&mut sim, beside(EAST));
    let before = nest(&sim, EAST).health;
    run(&mut sim, 5 * STEPS_PER_SECOND);
    assert_eq!(before - nest(&sim, EAST).health, 5);

    let mut twin = Sim::load(&sim.save("test", Land::Flat)).unwrap().0;
    assert_eq!(run(&mut sim, 2 * CYCLE), run(&mut twin, 2 * CYCLE));
}
