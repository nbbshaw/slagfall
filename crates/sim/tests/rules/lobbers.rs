//! Lobbers, which stop out of reach and throw. Marchers hardly move here, so that what happens is
//! the lobber's doing.

use super::buildings::place;
use super::enemy_kinds::{calm_with, only};
use super::fighters::rules_with_fighters;
use super::guns::{GUN, gun_at, rules_with_guns};
use super::waves::{until, waves};
use super::*;
use slagfall_sim::{
    Carried, EnemyKind, EnemyTarget, EnemyView, FighterEvent, FighterOrder, GunOrder, Land,
    LastingUpgrade, LobberEvent, LobberRules, LobbersView, WallEvent, WaveEvent,
};

fn lobber_rules() -> LobberRules {
    let text = content("lobbers").replacen("\"on\": false,", "", 1);
    let mut rules: LobberRules = serde_json::from_str(&text).unwrap();
    // Of their own, so that tuning the game never changes what tests expect.
    rules.shells = 8;
    rules
}

/// The calm of fall 7 brings one lobber, and lasts until the wave is beaten.
pub(super) fn rules_with_lobbers() -> Rules {
    let mut rules = only(EnemyKind::Lobber, |lobber| {
        lobber.numbers.speed_per_second = 600;
    });
    rules.lobbers = Some(lobber_rules());
    let waves = rules.waves.as_mut().unwrap();
    waves.marcher.speed_per_second = 10;
    waves.longest_wait_seconds = 120;
    rules
}

pub(super) fn lobbers(sim: &Sim) -> LobbersView {
    sim.snapshot().lobbers.expect("lobbers are on")
}

pub(super) fn lobber(sim: &Sim) -> Option<EnemyView> {
    let mut enemies = waves(sim).enemies.into_iter();
    enemies.find(|one| one.kind == EnemyKind::Lobber)
}

pub(super) fn told(events: &[Event]) -> Vec<(u32, LobberEvent)> {
    let only = events.iter().filter_map(|event| match &event.kind {
        EventKind::Lobbers(said) => Some((event.step, said.clone())),
        _ => None,
    });
    only.collect()
}

fn stands(sim: &Sim) -> bool {
    lobbers(sim).all.iter().any(|one| one.stands)
}

pub(super) fn until_it_stands(sim: &mut Sim) -> Vec<Event> {
    let mut events = Vec::new();
    while !stands(sim) {
        events.extend(sim.advance());
    }
    events
}

/// Until it is out of sight for good.
fn until_it_is_gone(sim: &mut Sim) -> Vec<Event> {
    let mut events = Vec::new();
    while lobber(sim).is_some() || !lobbers(sim).shells.is_empty() {
        events.extend(sim.advance());
    }
    events
}

fn until_it_ends(sim: &mut Sim) -> Vec<Event> {
    let mut events = Vec::new();
    while sim.outcome().is_none() {
        events.extend(sim.advance());
    }
    events
}

fn distance((x, y): (i32, i32), (to_x, to_y): (i32, i32)) -> f64 {
    f64::from(x - to_x).hypot(f64::from(y - to_y))
}

/// The place on the straight line from the lobber to the pad that is this far from the lobber.
fn towards_pad(sim: &Sim, away: f64) -> (i32, i32) {
    let (one, pad) = (lobber(sim).unwrap(), sim.snapshot().pad);
    let part = away / distance((one.x, one.y), (pad.x, pad.y));
    let at = |from: i32, to: i32| from + (f64::from(to - from) * part) as i32;
    (at(one.x, pad.x), at(one.y, pad.y))
}

fn hits_on_pad(events: &[Event]) -> Vec<u32> {
    let hit = events.iter().filter_map(|event| match event.kind {
        EventKind::Waves(WaveEvent::EnemyHitPad { damage, .. }) => Some(damage),
        _ => None,
    });
    hit.collect()
}

fn landed(events: &[Event]) -> Vec<bool> {
    let landed = told(events).into_iter().filter_map(|(_, said)| match said {
        LobberEvent::LobberShellLanded { hit, .. } => Some(hit),
        _ => None,
    });
    landed.collect()
}

#[test]
fn it_is_off_in_the_shipped_game_and_needs_its_kind() {
    assert_eq!(Rules::from_files(content).unwrap().lobbers, None);
    let mut rules = rules_with_lobbers();
    rules.enemies = None;
    let why = Sim::new(1, rules, Region::flat()).expect_err("refused");
    assert!(
        why.starts_with("lobbers.json: the lobber in enemies.json"),
        "{why}"
    );
}

#[test]
fn numbers_out_of_range_are_refused() {
    for (text, change) in [
        ("stops_within", &|all: &mut LobberRules| {
            all.stops_within = 800
        }),
        ("shells", &|all| all.shells = 0),
        ("throws_every_seconds", &|all| all.throws_every_seconds = 0),
        ("flight_seconds", &|all| all.flight_seconds = 0),
        ("damage", &|all| all.damage = u32::MAX),
        ("pad_damage", &|all| all.pad_damage = 0),
        ("hits_within", &|all| all.hits_within = -1),
    ] as [(&str, &dyn Fn(&mut LobberRules)); 7]
    {
        // Its walls stand 768 from the pad, and it walks 60 in a step.
        let mut rules = with_gun_and_walls();
        change(rules.lobbers.as_mut().unwrap());
        let why = Sim::new(1, rules, Region::flat()).expect_err("refused");
        assert!(why.starts_with(&format!("lobbers.json: {text}")), "{why}");
    }
}

#[test]
fn one_left_alone_throws_all_its_shells_and_leaves() {
    let (mut sim, _) = calm_with(rules_with_lobbers());
    let pad = sim.snapshot().pad;
    let mut events = until_it_stands(&mut sim);
    let first = lobbers(&sim).all[0].throws_at_step;
    let stopped = lobber(&sim).unwrap();
    let away = distance((stopped.x, stopped.y), (pad.x, pad.y));
    // A plain gun at the pad reaches 2,048.
    assert!((2500.0..=2560.0).contains(&away), "{away}");
    events.extend(until_it_is_gone(&mut sim));
    let said = told(&events);
    let (stopped_on, LobberEvent::LobberStopped { throws_at_step, .. }) = said[0].clone() else {
        panic!("{:?}", said[0]);
    };
    assert_eq!(throws_at_step, (stopped_on + 40).next_multiple_of(10));
    assert_eq!(first, Some(throws_at_step));
    let mut thrown = Vec::new();
    for (step, said) in &said {
        if let LobberEvent::LobberThrew {
            x,
            y,
            target_x,
            target_y,
            lands_at_step,
            shells,
            ..
        } = *said
        {
            assert_eq!((x, y), (stopped.x, stopped.y), "it never comes nearer");
            assert_eq!((target_x, target_y), (pad.x, pad.y));
            assert_eq!(lands_at_step, step + 20);
            assert!(!thrown.is_empty() || *step == throws_at_step);
            thrown.push((*step, shells));
        }
    }
    assert_eq!(
        thrown.iter().map(|one| one.1).collect::<Vec<_>>(),
        [7, 6, 5, 4, 3, 2, 1, 0]
    );
    assert!(thrown.windows(2).all(|two| two[1].0 - two[0].0 == 40));
    assert!((throws_at_step..throws_at_step + 10).contains(&thrown[0].0));
    assert_eq!(hits_on_pad(&events), [3; 8]);
    let ends = said.iter().filter_map(|(step, said)| match said {
        LobberEvent::LobberTurned { .. } => Some((*step, "turned")),
        LobberEvent::LobberLeft { .. } => Some((*step, "left")),
        _ => None,
    });
    let ends: Vec<(u32, &str)> = ends.collect();
    assert_eq!((ends[0], ends[1].1), ((thrown[7].0, "turned"), "left"));
    let wrecked =
        |event: &Event| matches!(event.kind, EventKind::Waves(WaveEvent::EnemyWrecked { .. }));
    assert!(!events.iter().any(wrecked));
}

#[test]
fn a_wave_that_one_got_away_from_is_over_but_not_beaten() {
    let mut rules = rules_with_lobbers();
    rules.waves.as_mut().unwrap().marcher.health = 1;
    rules.waves.as_mut().unwrap().marcher.speed_per_second = 600;
    rules.waves.as_mut().unwrap().crew_hits_for_per_second = 1;
    rules.waves.as_mut().unwrap().idle_crews_defend = true;
    let (mut sim, _) = calm_with(rules);
    let events = until(&mut sim, |now| now.waves.as_ref().unwrap().here.is_none());
    let (step, last) = events
        .iter()
        .rev()
        .find_map(|event| match &event.kind {
            EventKind::Waves(
                said @ (WaveEvent::WaveLeft { .. } | WaveEvent::WaveBeaten { .. }),
            ) => Some((event.step, said.clone())),
            _ => None,
        })
        .unwrap();
    assert_eq!(last, WaveEvent::WaveLeft { fall: 7, left: 1 });
    let rest = sim.rules().waves.as_ref().unwrap().rest_seconds;
    assert!(sim.snapshot().phase_ends_at_step >= step + rest * 10);
}

#[test]
fn while_slag_threatens_it_waits_and_keeps_its_shells() {
    let mut rules = rules_with_lobbers();
    rules.waves.as_mut().unwrap().longest_wait_seconds = 0;
    let (mut sim, _) = calm_with(rules);
    until(&mut sim, |now| now.phase == Phase::Warning);
    until_it_stands(&mut sim);
    let shells = lobbers(&sim).all[0].shells;
    assert!(shells > 0);
    let events = until(&mut sim, |now| now.phase == Phase::Salvage);
    let threw = |(_, said): &(u32, LobberEvent)| matches!(said, LobberEvent::LobberThrew { .. });
    assert!(!told(&events).iter().any(threw));
    assert_eq!(lobbers(&sim).all[0].shells, shells);
    let next = lobbers(&sim).all[0].throws_at_step.unwrap();
    let events = run(&mut sim, 10);
    let first = told(&events).into_iter().find(threw).unwrap();
    assert_eq!(first.0, next);
}

/// A standing lobber, once crews and fighters are where they can do nothing.
fn standing(rules: Rules) -> Sim {
    let (mut sim, _) = calm_with(rules);
    until_it_stands(&mut sim);
    sim
}

fn send_rig(sim: &mut Sim, (x, y): (i32, i32)) {
    let fighters = vec![1];
    give(
        sim,
        Order::Fighters(FighterOrder::SendFighters { fighters, x, y }),
    );
}

fn harm_to_rig(events: &[Event]) -> u32 {
    let harm = events.iter().filter_map(|event| match event.kind {
        EventKind::Fighters(FighterEvent::EnemyHitFighter { damage, .. }) => Some(damage),
        _ => None,
    });
    harm.sum()
}

fn with_rig() -> Rules {
    let mut rules = rules_with_lobbers();
    rules.fighters = rules_with_fighters().fighters;
    rules.fighters.as_mut().unwrap().speed_per_second = 2_000;
    rules
}

#[test]
fn a_rig_that_comes_for_it_is_hit_first_and_can_wreck_it() {
    let mut sim = standing(with_rig());
    let place = towards_pad(&sim, 450.0);
    send_rig(&mut sim, place);
    let events = until_it_is_gone(&mut sim);
    let harm = harm_to_rig(&events);
    assert!(harm > 0 && harm.is_multiple_of(8), "{harm}");
    assert!(events.iter().any(|event| matches!(
        event.kind,
        EventKind::Waves(WaveEvent::EnemyWrecked {
            kind: EnemyKind::Lobber,
            fighter: Some(1),
            ..
        })
    )));
}

#[test]
fn a_rig_with_a_longer_gun_is_hit_first_from_further_away() {
    for has_long_gun in [false, true] {
        let mut rules = with_rig();
        rules.fighters.as_mut().unwrap().damage_per_second = 1;
        rules.upgrades = upgrades::shipped_parts();
        for part in &mut rules.upgrades.as_mut().unwrap().parts {
            (part.metal, part.rare_metal) = (0, 0);
        }
        let (mut sim, _) = calm_with(rules);
        if has_long_gun {
            upgrades::fit(&mut sim, "extra_plates", 1);
            upgrades::fit(&mut sim, "long_gun", 1);
        }
        until_it_stands(&mut sim);
        // A plain one reaches 512, and this one twice as far.
        let place = towards_pad(&sim, 900.0);
        send_rig(&mut sim, place);
        let harm = harm_to_rig(&until_it_is_gone(&mut sim));
        assert_eq!(harm > 0, has_long_gun, "{harm}");
    }
}

#[test]
fn a_shell_misses_what_has_moved_away() {
    let mut rules = with_rig();
    rules.fighters.as_mut().unwrap().damage_per_second = 1;
    let mut sim = standing(rules);
    let (near, far) = (towards_pad(&sim, 450.0), towards_pad(&sim, 2000.0));
    send_rig(&mut sim, near);
    let at_rig = |sim: &Sim| {
        let (shells, rig) = (lobbers(sim).shells, sim.snapshot().fighters.unwrap());
        let rig = &rig.all[0];
        shells.iter().any(|one| (one.x, one.y) == (rig.x, rig.y))
    };
    while !at_rig(&sim) {
        sim.advance();
    }
    send_rig(&mut sim, far);
    let events = run(&mut sim, 20);
    assert!(landed(&events).contains(&false));
    assert_eq!(harm_to_rig(&events), 0);
}

#[test]
fn a_crew_that_fights_it_is_hit_but_one_at_work_is_not() {
    let harm_to = |works: bool| {
        let mut rules = with_gun_and_walls();
        // Setting it up takes as long as the test.
        rules.guns.as_mut().unwrap().guns[0].setup_seconds = 60;
        let mut sim = rich_calm(rules);
        until_it_stands(&mut sim);
        let (x, y) = towards_pad(&sim, 300.0);
        let task = if works {
            let placed = give(&mut sim, place(GUN, x, y));
            let EventKind::Buildings(BuildingEvent::BuildingPlaced { building, .. }) = placed[0]
            else {
                panic!("{placed:?}");
            };
            let crew = 1;
            let set_up = GunOrder::SetUpBuilding { crew, building };
            give(&mut sim, Order::Guns(set_up));
            TaskKind::SetUpBuilding
        } else {
            give(&mut sim, move_crew(1, x, y));
            TaskKind::Idle
        };
        let mut events = run(&mut sim, 20);
        for _ in 0..80 {
            assert_eq!(sim.snapshot().crews[0].task, task);
            events.extend(sim.advance());
        }
        assert!(landed(&events).contains(&true));
        let hit = |event: &&Event| {
            matches!(
                event.kind,
                EventKind::Waves(WaveEvent::EnemyHitCrew { crew: 1, .. })
            )
        };
        events.iter().filter(hit).count()
    };
    assert!(harm_to(false) > 0);
    assert_eq!(harm_to(true), 0);
}

fn with_gun_and_walls() -> Rules {
    let (mut rules, guns) = (rules_with_lobbers(), rules_with_guns());
    (rules.guns, rules.buildings) = (guns.guns, guns.buildings);
    rules.crews.speed_per_second = MAP_SIZE;
    let text = content("walls").replacen("\"on\": false,", "", 1);
    rules.walls = Some(serde_json::from_str(&text).unwrap());
    rules
}

/// The calm of fall 7 with metal in store.
pub(super) fn rich_calm(rules: Rules) -> Sim {
    let mut sim = sim_with(1, rules);
    give(&mut sim, Order::Gather { crew: 1, pile: 1 });
    until(&mut sim, |now| (now.fall, now.phase) == (7, Phase::Calm));
    for crew in 1..=3 {
        give(&mut sim, Order::ShelterCrew { crew });
    }
    sim
}

#[test]
fn walls_come_first_then_guns_then_the_pad() {
    let mut rules = with_gun_and_walls();
    rules.walls.as_mut().unwrap().health = 12;
    let gun_kind = &mut rules.guns.as_mut().unwrap().guns[0];
    (gun_kind.damage_per_second, gun_kind.building.health) = (1, 12);
    let mut sim = rich_calm(rules);
    // Off to the side of the way, where no wall is planned.
    let (route, pad) = (waves(&sim).here.unwrap().route, sim.snapshot().pad);
    let from = route[route.len() - 2];
    let part = 700.0 / distance((from.x, from.y), (pad.x, pad.y));
    let (dx, dy) = (f64::from(from.x - pad.x), f64::from(from.y - pad.y));
    let at = |pad: i32, away: f64| pad + (away * part) as i32;
    let way = (at(pad.x, dx), at(pad.y, dy));
    let gun = (at(pad.x, dx - dy), at(pad.y, dy + dx));
    let sides = sim.snapshot().walls.unwrap().sides;
    let side = (0..sides.len())
        .min_by_key(|&side| distance((sides[side].x, sides[side].y), way) as i32)
        .unwrap();
    let gun = gun_at(&mut sim, gun);
    let raise = WallOrder::RaiseWall {
        crew: 2,
        side: side as u32,
    };
    give(&mut sim, Order::Walls(raise));
    until(&mut sim, |now| now.crews[1].task == TaskKind::Idle);
    give(&mut sim, Order::ShelterCrew { crew: 2 });
    let health = sim.snapshot().walls.unwrap().sides[side].health;
    until_it_stands(&mut sim);
    let events = until_it_is_gone(&mut sim);
    let hits: Vec<(&str, u32)> = (events.iter())
        .filter_map(|event| match event.kind {
            EventKind::Walls(WallEvent::WallStruck { damage, .. }) => Some(("wall", damage)),
            EventKind::Waves(WaveEvent::EnemyHitBuilding {
                building, damage, ..
            }) if building == gun => Some(("gun", damage)),
            EventKind::Waves(WaveEvent::EnemyHitPad { damage, .. }) => Some(("pad", damage)),
            _ => None,
        })
        .collect();
    assert_eq!(health, 12);
    let pad = [("pad", 3); 4];
    let others = [("wall", 8), ("wall", 4), ("gun", 8), ("gun", 4)];
    assert_eq!(hits, [others, pad].concat());
}

#[test]
fn a_gun_far_out_stops_it_early_and_it_goes_on_once_that_is_broken() {
    let mut rules = with_gun_and_walls();
    rules.guns.as_mut().unwrap().guns[0].damage_per_second = 1;
    rules.guns.as_mut().unwrap().guns[0].building.health = 16;
    let mut sim = rich_calm(rules);
    let (route, pad) = (waves(&sim).here.unwrap().route, sim.snapshot().pad);
    let from = route[route.len() - 2];
    let part = 3000.0 / distance((from.x, from.y), (pad.x, pad.y));
    let at = |from: i32, to: i32| to + (f64::from(from - to) * part) as i32;
    let gun = gun_at(&mut sim, (at(from.x, pad.x), at(from.y, pad.y)));
    let first = until_it_stands(&mut sim);
    let stop = lobber(&sim).unwrap();
    assert!(distance((stop.x, stop.y), (pad.x, pad.y)) > 5000.0);
    let events = [first, until_it_is_gone(&mut sim)].concat();
    let broken = |event: &Event| matches!(event.kind, EventKind::Waves(WaveEvent::EnemyHitBuilding { building, health: 0, .. }) if building == gun);
    assert!(events.iter().any(broken));
    let stops = told(&events).into_iter();
    let stops = stops.filter(|(_, said)| matches!(said, LobberEvent::LobberStopped { .. }));
    assert_eq!(stops.count(), 2);
    // Its shells are not filled up again. One was in the air when the gun broke.
    let shells = landed(&events);
    assert_eq!(shells.len(), 8);
    let on_pad = hits_on_pad(&events);
    assert!(on_pad.len() <= 6 && on_pad.iter().all(|&damage| damage == 3));
}

#[test]
fn its_shells_land_even_if_it_is_wrecked() {
    let mut rules = with_rig();
    let rigs = rules.fighters.as_mut().unwrap();
    (rigs.damage_per_second, rigs.speed_per_second) = (1000, 10_000);
    let mut sim = standing(rules);
    while lobbers(&sim).shells.is_empty() {
        sim.advance();
    }
    let place = towards_pad(&sim, 300.0);
    send_rig(&mut sim, place);
    while lobber(&sim).is_some() {
        sim.advance();
    }
    assert!(lobbers(&sim).all.is_empty());
    assert_eq!(lobbers(&sim).shells.len(), 1);
    let events = run(&mut sim, 20);
    assert_eq!(landed(&events), [true]);
    assert_eq!(hits_on_pad(&events), [3]);
}

#[test]
fn a_run_goes_on_the_same_after_loading() {
    let mut rules = with_rig();
    let guns = with_gun_and_walls();
    (rules.guns, rules.buildings, rules.walls) = (guns.guns, guns.buildings, guns.walls);
    let mut sim = rich_calm(rules);
    let pad = sim.snapshot().pad;
    gun_at(&mut sim, (pad.x + 1024, pad.y));
    let mut in_air = 0;
    for _ in 0..90 {
        let (mut loaded, _) = Sim::load(&sim.save("lobbers", Land::Flat)).unwrap();
        assert_eq!(loaded.snapshot(), sim.snapshot());
        in_air += lobbers(&sim).shells.len();
        for _ in 0..13 {
            assert_eq!(loaded.advance(), sim.advance());
        }
        assert_eq!(loaded.checksum(), sim.checksum());
    }
    assert!(in_air > 0);
}

#[test]
fn grace_period_also_holds_against_shells() {
    let mut rules = rules_with_lobbers();
    let text = content("lasting").replacen("\"on\": false,", "", 1);
    rules.lasting = Some(serde_json::from_str(&text).unwrap());
    rules.pad.damage_per_size = 0;
    let health = rules.pad.health;
    rules.lobbers.as_mut().unwrap().pad_damage = health / 2;
    let carried = Carried {
        run: Some(1),
        upgrades: [(LastingUpgrade::GracePeriod, 1)].into(),
        danger: 0,
        trainings: vec![],
    };
    let mut sim = Sim::start_with(1, rules, Region::flat(), carried).unwrap();
    let events = until_it_ends(&mut sim);
    let shells: Vec<u32> = (events.windows(2))
        .filter(|two| {
            let said = &two[0].kind;
            matches!(
                said,
                EventKind::Lobbers(LobberEvent::LobberShellLanded { .. })
            )
        })
        .flat_map(|two| hits_on_pad(&two[1..]))
        .collect();
    // Marchers hit it a little as well. It is spared for 10 seconds, with a shell every 4.
    assert!(shells.starts_with(&[health / 2]), "{shells:?}");
    assert_eq!(shells[2..4], [0, 0], "{shells:?}");
    assert_eq!(sim.outcome(), Some(Outcome::PadLost));
}

#[test]
fn a_run_cannot_be_ended_while_a_shell_is_in_the_air() {
    let mut rules = rules_with_lobbers();
    rules.falls.count = 7;
    let lobbing = rules.lobbers.as_mut().unwrap();
    (lobbing.shells, lobbing.flight_seconds) = (1, 30);
    let strong = rules.waves.as_mut().unwrap();
    strong.longest_wait_seconds = 0;
    (strong.marcher.health, strong.marcher.speed_per_second) = (1, 600);
    strong.idle_crews_defend = true;
    let mut sim = sim_with(1, rules);
    until(&mut sim, |now| {
        let is_over = now.waves.as_ref().unwrap().here.is_none();
        (now.fall, now.phase) == (7, Phase::Salvage) && is_over
    });
    assert_eq!(lobbers(&sim).shells.len(), 1);
    assert!(!sim.snapshot().can_finish);
    while !lobbers(&sim).shells.is_empty() {
        sim.advance();
    }
    assert!(sim.snapshot().can_finish);
}

#[test]
fn it_throws_nothing_once_the_run_is_over() {
    let mut rules = rules_with_lobbers();
    let lobbing = rules.lobbers.as_mut().unwrap();
    (lobbing.shells, lobbing.throws_every_seconds) = (100, 1);
    rules.waves.as_mut().unwrap().marcher.speed_per_second = 600;
    let (mut sim, _) = calm_with(rules.clone());
    // Both harm the pad in the same second, and from then on in every one.
    while {
        let events = sim.advance();
        let threw =
            |(_, said): &(u32, LobberEvent)| matches!(said, LobberEvent::LobberThrew { .. });
        !(told(&events).iter().any(threw) && hits_on_pad(&events).contains(&1))
    } {}
    // The same run again, with so little health that the next blow takes the last of it.
    let pad = sim.snapshot().pad;
    rules.pad.health = pad.max_health - pad.health + 1;
    let (mut sim, _) = calm_with(rules);
    let events = until_it_ends(&mut sim);
    assert!(told(&events).len() > 1);
    assert_eq!(hits_on_pad(&events).last(), Some(&1));
    let last = events.last().unwrap();
    assert!(matches!(last.kind, EventKind::RunEnded { .. }), "{last:?}");
}

#[test]
fn it_does_not_stop_for_a_gun_that_it_ignores() {
    let stops_at = |ignores: bool| {
        let mut rules = with_gun_and_walls();
        if ignores {
            let lobber = rules.enemies.as_mut().unwrap().lobber.as_mut().unwrap();
            lobber.ignores.push(EnemyTarget::Building);
        }
        rules.guns.as_mut().unwrap().guns[0].damage_per_second = 1;
        let mut sim = rich_calm(rules);
        let (route, pad) = (waves(&sim).here.unwrap().route, sim.snapshot().pad);
        let from = route[route.len() - 2];
        let part = 1500.0 / distance((from.x, from.y), (pad.x, pad.y));
        let at = |from: i32, to: i32| to + (f64::from(from - to) * part) as i32;
        gun_at(&mut sim, (at(from.x, pad.x), at(from.y, pad.y)));
        until_it_stands(&mut sim);
        let one = lobber(&sim).unwrap();
        distance((one.x, one.y), (pad.x, pad.y))
    };
    assert!(stops_at(false) > 2600.0);
    assert!(stops_at(true) <= 2560.0);
}

#[test]
fn the_player_sees_one_that_can_throw_even_in_the_dark() {
    let mut rules = rules_with_lobbers();
    rules.scouting = super::waves::rules_with_fog_of_war(1).scouting;
    let (mut sim, _) = calm_with(rules);
    let threw = |(_, said): &(u32, LobberEvent)| matches!(said, LobberEvent::LobberThrew { .. });
    while !told(&sim.advance()).iter().any(threw) {}
    assert!(stands(&sim) && lobber(&sim).is_some());
}

#[test]
fn a_solar_flare_stops_one_that_walks_away_too() {
    let mut rules = rules_with_lobbers();
    let flare = super::weather::rules_with_flare(1);
    (rules.weather, rules.power) = (flare.weather, flare.power);
    (rules.buildings, rules.shields) = (flare.buildings, flare.shields);
    rules.weather.as_mut().unwrap().first_fall = 7;
    rules.waves.as_mut().unwrap().longest_wait_seconds = 0;
    rules.lobbers.as_mut().unwrap().shells = 1;
    // So slow that it is on its way back as the fall begins.
    let lobber_kind = rules.enemies.as_mut().unwrap().lobber.as_mut().unwrap();
    lobber_kind.numbers.speed_per_second = 70;
    let (mut sim, _) = calm_with(rules);
    let events = until(&mut sim, |now| now.phase == Phase::Fall);
    let turned = |(_, said): &(u32, LobberEvent)| matches!(said, LobberEvent::LobberTurned { .. });
    assert!(told(&events).iter().any(turned));
    let place = |sim: &Sim| lobber(sim).map(|one| (one.x, one.y)).unwrap();
    let before = place(&sim);
    run(&mut sim, 200);
    assert_eq!(place(&sim), before);
    until(&mut sim, |now| now.phase == Phase::Salvage);
    run(&mut sim, 20);
    assert_ne!(place(&sim), before);
}
