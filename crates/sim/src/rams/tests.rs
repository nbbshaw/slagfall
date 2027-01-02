use slagfall_planet::Region;

use crate::paths::Ways;
use crate::point::Point;
use crate::{Land, RECORDINGS, Replay, Sim};

/// Zones can lie far behind an enemy as well as beside its way or ahead of it.
#[test]
fn a_shove_back_adds_to_what_is_left_to_walk_and_never_more_than_its_length() {
    let mut recordings = RECORDINGS.iter();
    let (_, text) = recordings.find(|(name, _)| *name == "rams.json").unwrap();
    let mut rules = Replay::from_json(text).unwrap().rules;
    rules.rams.as_mut().unwrap().shove = 768;
    let rams = rules.rams.clone().unwrap();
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
