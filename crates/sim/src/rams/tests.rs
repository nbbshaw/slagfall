use slagfall_planet::Region;

use crate::paths::Ways;
use crate::point::Point;
use crate::{EventKind, Land, LobberEvent, RECORDINGS, Replay, Sim};

/// A run on flat land without any ram yet, its first enemy, which has come more than 3,000, and how
/// far it has come. Nothing else is near it.
fn with_an_enemy() -> (Sim, u32, u32) {
    let mut recordings = RECORDINGS.iter();
    let (_, text) = recordings.find(|(name, _)| *name == "rams.json").unwrap();
    let mut rules = Replay::from_json(text).unwrap().rules;
    rules.rams.as_mut().unwrap().shove = 768;
    let mut sim = Sim::new(1, rules, Region::flat()).unwrap();
    let walked = |sim: &Sim| {
        let (id, _) = *sim.enemies_at().first()?;
        Some((id, sim.walked_by(id)))
    };
    let (enemy, come) = loop {
        sim.advance();
        match walked(&sim) {
            Some(found) if found.1 > 3000 => break found,
            _ => assert!(sim.outcome().is_none()),
        }
    };
    sim.zones.clear();
    (sim, enemy, come)
}

/// Zones can lie far behind an enemy as well as beside its way or ahead of it.
#[test]
fn a_shove_back_adds_to_what_is_left_to_walk_and_never_more_than_its_length() {
    let (mut sim, enemy, come) = with_an_enemy();
    let rams = sim.rules.rams.clone().unwrap();
    let ways = Ways::new(&sim.region);
    let on_way = sim.on_way(enemy, 0).unwrap();
    let mut shoves = 0;
    for dx in (-3000..=3000).step_by(500) {
        for dy in (-3000..=3000).step_by(500) {
            let at = Point {
                x: on_way.x + dx,
                y: on_way.y + dy,
            };
            if at == on_way || !crate::save::is_on_map(at) || sim.at_pad(at) {
                continue;
            }
            sim.put_enemy(enemy, at, 0);
            let Some(shove) = sim.shove(&rams, &ways, enemy) else {
                continue;
            };
            shoves += 1;
            let back_to = sim.on_way(enemy, shove.back).unwrap();
            let was = at.distance(on_way);
            let left = shove.to.distance(back_to) + i64::from(shove.back);
            assert!((was + 1..=was + 768).contains(&left), "{dx} {dy}");
            // Flat land, so the way is one line, and further back is further away. But nothing is
            // further back than its start.
            let pad = sim.pad.at;
            let is_further = shove.to.distance(pad) > at.distance(pad);
            assert!(is_further || was + 768 > i64::from(come), "{dx} {dy}");
        }
    }
    assert!(shoves > 100, "{shoves}");
}

/// Rams would stop shoving after a load without it.
#[test]
fn a_loaded_run_still_knows_where_enemies_can_walk() {
    let (_, text) = RECORDINGS
        .iter()
        .find(|(name, _)| *name == "rams.json")
        .unwrap();
    for walk_around in [false, true] {
        let mut rules = Replay::from_json(text).unwrap().rules;
        rules.crews.walk_around = walk_around;
        let sim = Sim::new(1, rules, Region::flat()).unwrap();
        let (loaded, _) = Sim::load(&sim.save("test", Land::Flat)).unwrap();
        for sim in [&sim, &loaded] {
            // One copy is enough.
            assert_eq!(sim.ram_ways.is_some(), !walk_around);
            assert_eq!(sim.ways.is_some(), walk_around);
        }
        assert_eq!(sim.ram_ways, loaded.ram_ways);
    }
}

/// Mortars aim at where it will be, and mines ask where it walked.
#[test]
fn what_looks_ahead_or_back_follows_an_enemy_beside_its_way() {
    let (mut sim, enemy, _) = with_an_enemy();
    let on_way = sim.on_way(enemy, 0).unwrap();
    let at = Point {
        x: on_way.x + 300,
        y: on_way.y - 200,
    };
    sim.put_enemy(enemy, at, 0);
    let (mut steps_aside, mut steps_back_on_its_way) = (0, 0);
    while steps_back_on_its_way < 5 {
        let aimed_at = sim.seen_enemies_after(3)[0];
        let (from, _) = sim.enemy_there(enemy);
        let mut later = sim.clone();
        for _ in 0..3 {
            later.advance();
        }
        assert_eq!(later.enemy_there(enemy).0, aimed_at);
        let was_aside = sim.is_aside(enemy) == Some(true);
        sim.advance();
        let (to, _) = sim.enemy_there(enemy);
        // As it comes back to its way, only the place where it is then counts.
        if sim.is_aside(enemy) == Some(was_aside) {
            let halfway = from.towards(to, from.distance(to) / 2);
            assert_eq!(sim.nearest_to_come_by(halfway, 2), Some(enemy));
        }
        if was_aside {
            steps_aside += 1;
        } else {
            steps_back_on_its_way += 1;
        }
    }
    assert!(steps_aside > 5, "{steps_aside}");
}

/// It would slide along beside its way, and then be gone all at once.
#[test]
fn a_lobber_without_shells_first_comes_back_to_its_way_and_then_leaves() {
    let rules = |name: &str| {
        let mut recordings = RECORDINGS.iter();
        let (_, text) = recordings.find(|(one, _)| *one == name).unwrap();
        Replay::from_json(text).unwrap().rules
    };
    let mut all = rules("lobbers.json");
    all.rams = rules("rams.json").rams;
    all.waves.as_mut().unwrap().longest_wait_seconds = 100;
    let speed = all.enemies.as_ref().unwrap().lobber.as_ref().unwrap();
    let most = i64::from(speed.numbers.speed_per_second / crate::STEPS_PER_SECOND) + 2;
    let mut sim = Sim::new(1, all, Region::flat()).unwrap();
    let turned = |event: &crate::Event| match event.kind {
        EventKind::Lobbers(LobberEvent::LobberTurned { enemy, .. }) => Some(enemy),
        _ => None,
    };
    let enemy = loop {
        if let Some(enemy) = sim.advance().iter().find_map(turned) {
            break enemy;
        }
        assert!(sim.outcome().is_none());
    };
    let (on_way, come) = (sim.on_way(enemy, 0).unwrap(), sim.walked_by(enemy));
    let start = sim.on_way(enemy, come).unwrap();
    let at = Point {
        x: on_way.x + 600,
        y: on_way.y - 400,
    };
    sim.put_enemy(enemy, at, 0);
    let (mut from, mut steps_aside) = (at, 0);
    loop {
        sim.advance();
        let Some(is_aside) = sim.is_aside(enemy) else {
            break;
        };
        let (to, _) = sim.enemy_there(enemy);
        assert!(from.distance(to) <= most, "{from:?} {to:?}");
        if is_aside {
            steps_aside += 1;
            assert_eq!(sim.walked_by(enemy), come);
        }
        from = to;
    }
    assert!(steps_aside > 2, "{steps_aside}");
    assert!(from.distance(start) <= most, "{from:?} {start:?}");
}
