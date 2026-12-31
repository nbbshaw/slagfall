use slagfall_planet::{Region, RegionPos};

use super::{Death, LossEvent};
use crate::crews::Task;
use crate::falls::Zone;
use crate::shields::Toll;
use crate::{Cover, EventKind, FinishedReason, Phase, RECORDINGS, Replay, Rules, Sim};

fn rules_of(file: &str) -> Rules {
    let found = RECORDINGS.iter().find(|(name, _)| *name == file);
    Replay::from_json(found.unwrap().1).unwrap().rules
}

/// The rules of `loss.json`, and what `edit` adds to them.
fn sim_with(edit: impl FnOnce(&mut Rules)) -> Sim {
    let mut rules = rules_of("loss.json");
    edit(&mut rules);
    // Land with machine sites, as in `machines.json`.
    let land = if rules.machines.is_some() {
        Region::generate(5, RegionPos { x: 0, y: 0 })
    } else {
        Region::flat()
    };
    Sim::new(5, rules, land).unwrap()
}

/// The warning after the fall in which crew 1 lost somebody.
fn grieving(edit: impl FnOnce(&mut Rules)) -> Sim {
    let mut sim = sim_with(edit);
    sim.loss.as_mut().unwrap().deaths.push(Death {
        person: 1,
        crew: 1,
        fall: 2,
        given_name: 1,
        family_name: 1,
        sent_out: false,
        replaced: false,
    });
    sim.clock.fall = 3;
    sim.clock.phase = Phase::Warning;
    assert!(sim.grieves(1) && !sim.grieves(2));
    sim
}

#[test]
fn a_grieving_crew_shelters_after_work_also_if_the_player_turned_that_off() {
    let mut sim = grieving(|_| {});
    sim.shelter_alone = Some(false);
    for index in [0, 1] {
        sim.crews[index].task = Task::RepairPad;
        sim.finish(index, FinishedReason::Repaired);
    }
    assert_eq!(sim.crews[0].task, Task::Shelter);
    assert_eq!(sim.crews[1].task, Task::Idle);
}

#[test]
fn a_grieving_crew_stays_in_a_site_that_shelters_it() {
    let mut sim = grieving(|rules| rules.machines = rules_of("machines.json").machines);
    let at = sim.half_turn_a_site();
    sim.crews[0].at = at;
    sim.crews[0].target = at;
    sim.crews[0].arrived_on_step = Some(0);
    sim.crews[0].task = Task::Idle;
    sim.grieving_crews_shelter();
    assert_eq!(sim.crews[0].task, Task::Idle);
    sim.crews[0].arrived_on_step = None;
    sim.grieving_crews_shelter();
    assert_eq!(sim.crews[0].task, Task::Shelter);
}

/// Slag of size 1 comes down beyond a wall, and other walls make it hit as size 3.
#[test]
fn a_wall_pays_only_for_somebody_who_could_die_and_the_event_has_the_real_size() {
    let mut sim = sim_with(|rules| {
        rules.walls = rules_of("walls.json").walls;
        rules.shields.start.clear();
    });
    let at = sim.crews[0].at;
    let distance = sim.rules.walls.as_ref().unwrap().distance;
    assert!(sim.pad.at.within(distance, at), "behind the walls");
    sim.walls.as_mut().unwrap().health = [1; 8];
    let mut lands_at = sim.pad.at;
    lands_at.x += 2 * distance;
    let zone = Zone {
        id: 1,
        centre: lands_at,
        likely_size: 3,
        lands_at,
        lands_on_step: 0,
        size: 3,
    };
    let hurt = EventKind::CrewHurt {
        crew: 1,
        zone: 1,
        x: at.x,
        y: at.y,
        size: 3,
        damage: 100,
        health: 0,
        cover: Cover::None,
        shield: None,
    };
    sim.crews[0].health = 0;
    sim.clock.fall = 1;
    sim.say(hurt);

    // In the fall that put it down.
    let mut toll = Toll::of(1);
    sim.events.clear();
    sim.hit_lying(1, at, &zone, &mut toll);
    assert_eq!(sim.events, []);
    assert_eq!(sim.walls.as_ref().unwrap().health, [1; 8]);
    assert!(toll.past_wall.is_none());

    sim.clock.fall = 2;
    sim.hit_lying(1, at, &zone, &mut toll);
    assert_eq!(sim.walls.as_ref().unwrap().health[0], 0);
    let died = sim.events.iter().find_map(|event| match event.kind {
        EventKind::Loss(LossEvent::PersonDied { size, .. }) => Some(size),
        _ => None,
    });
    assert_eq!(died, Some(1));
}
