use slagfall_planet::Region;

use super::{Mender, MenderJob};
use crate::save::Land;
use crate::{RECORDINGS, Replay, Sim};

/// Its work can end on the very step in which it flies over the pad.
#[test]
fn one_that_is_home_as_its_work_ends_gets_its_health_back() {
    let (_, text) = (RECORDINGS.iter())
        .find(|(file, _)| *file == "menders.json")
        .unwrap();
    let rules = Replay::from_json(text).unwrap().rules;
    let full = rules.menders.as_ref().unwrap().health;
    let mut sim = Sim::new(1, rules, Region::flat()).unwrap();
    let home = sim.pad.at;
    let mut away = home;
    away.x += 1_000;
    sim.menders.as_mut().unwrap().all.push(Mender {
        id: 1,
        at: home,
        health: full - 1,
        job: Some(MenderJob::Belts),
        // There is no such belt any more.
        mends: Some(super::Mends::Belt(1)),
        target: away,
        set_off_from: home,
        set_off_on_step: 0,
        arrived_on_step: None,
        lacks_metal: false,
        down: false,
    });
    sim.check_saved_menders().unwrap();
    sim.menders_work();
    let mender = &sim.all_menders()[0];
    assert!(mender.is_sheltered());
    assert_eq!(mender.health, full);
    Sim::load(&sim.save("test", Land::Flat)).unwrap();
}
