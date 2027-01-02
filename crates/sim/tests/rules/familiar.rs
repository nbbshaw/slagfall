//! Familiar face: somebody from the last run is there again, with a padded suit for their crew.

use std::collections::BTreeSet;

use super::handover::{choices, only};
use super::lasting::{start, to_the_end, with_lasting};
use super::people::with_people;
use super::trainings::with_trainings;
use super::*;
use crate::shipped::shipped_rules;
use slagfall_sim::{
    Carried, Face, Land, LastingUpgrade, PersonView, PickRefused, Record, Training, UpgradeTarget,
};

use LastingUpgrade::{FamiliarFace, HandoverNotes, LongerForm};

/// Nothing ever harms the pad, and there is nothing to pick but these and Familiar face.
fn rules_with(upgrades: &[LastingUpgrade]) -> Rules {
    let mut rules = with_people(only(upgrades));
    rules.upgrades = shipped_rules().upgrades;
    let face = with_lasting(rules.clone()).lasting.unwrap().familiar_face;
    rules.lasting.as_mut().unwrap().familiar_face = face;
    rules
}

fn people(sim: &Sim) -> Vec<PersonView> {
    sim.snapshot().people.unwrap()
}

fn face(person: &PersonView) -> Face {
    Face {
        given_name: person.given_name,
        family_name: person.family_name,
        job: person.job,
        reason: person.reason,
        habit: person.habit,
    }
}

fn played(record: &Record, seed: u64, rules: &Rules) -> Sim {
    let mut sim = start(seed, rules.clone(), record.carry(rules, 0).unwrap());
    to_the_end(&mut sim);
    sim
}

/// After a run on this seed, with the upgrade picked.
fn with_face(seed: u64) -> (Record, Sim) {
    let rules = rules_with(&[]);
    let mut record = Record::default();
    let sim = played(&record, seed, &rules);
    assert!(record.count(&rules, &sim));
    record.pick(&rules, FamiliarFace).unwrap();
    (record, sim)
}

#[test]
fn somebody_from_the_last_run_comes_back_with_a_suit_for_their_crew() {
    let rules = rules_with(&[]);
    let mut from = BTreeSet::new();
    for seed in 0..40 {
        let (record, last) = with_face(seed);
        let back = record.view(&rules).unwrap().familiar_face.unwrap();
        let before = people(&last);
        let person = before.iter().find(|person| face(person) == back).unwrap();
        from.insert(person.id);
        let sim = start(seed + 100, rules.clone(), record.carry(&rules, 0).unwrap());

        let now = people(&sim);
        assert_eq!(face(&now[0]), back);
        assert_eq!((now[0].id, now[0].crew), (1, 1));
        // What happened in the last run is over.
        assert!(now[0].moments.is_empty() && !now[0].hurt_worst);
        // The others still share nothing with them.
        let names: BTreeSet<u32> = now.iter().map(|person| person.given_name).collect();
        assert_eq!(names.len(), 9, "seed {seed}");

        let view = sim.snapshot().lasting.unwrap().familiar_face.unwrap();
        assert_eq!((view.person, view.crew), (1, 1));
        assert_eq!(view.upgrade.as_deref(), Some("padded_suit"));
        let fitted = sim.snapshot().upgrades.unwrap().fitted;
        assert_eq!(fitted.len(), 1);
        assert_eq!((fitted[0].on, fitted[0].id), (UpgradeTarget::Crew, 1));
        assert_eq!(fitted[0].upgrade, "padded_suit");

        let (loaded, _) = Sim::load(&sim.save("test", Land::Flat)).unwrap();
        assert_eq!(loaded, sim);
        assert!(loaded.plays_by(&rules));
        assert_eq!(Record::load(&record.save("test")), Ok(record));
    }
    // Anybody can, whichever crew they were in.
    assert!(from.len() > 7, "{from:?}");
}

#[test]
fn nobody_who_died_comes_back() {
    let mut rules = rules_with(&[]);
    // Slag hits everything, and nobody is ever brought home.
    rules.falls.blast_radius_per_size = MAP_SIZE;
    rules.shields.start.clear();
    rules.crews.damage_per_size = 1_000;
    rules.crews.treatment_cost = 10_000;
    rules.buildings = super::loss::no_buildings();
    rules.loss = serde_json::from_str(&content("loss").replacen("\"on\": false,", "", 1)).unwrap();
    let mut dead = 0;
    for seed in 0..40 {
        let mut record = Record::default();
        let mut sim = start(seed, rules.clone(), record.carry(&rules, 0).unwrap());
        while sim.step() < WARNING_AT - 1 {
            sim.advance();
        }
        // Out in the open, so that a second fall finds them there.
        for (crew, x) in [(1, 2_000), (2, 8_000), (3, 14_000)] {
            give(&mut sim, move_crew(crew, x, 2_000));
        }
        to_the_end(&mut sim);
        let alive = people(&sim);
        dead += 9 - alive.len();
        assert!(record.count(&rules, &sim));
        record.pick(&rules, FamiliarFace).unwrap();
        let back = record.carry(&rules, 0).unwrap().face.unwrap();
        assert!(alive.iter().any(|person| face(person) == back));
    }
    assert!(dead > 40, "{dead}");
}

#[test]
fn it_needs_people_with_names() {
    let named = rules_with(&[LongerForm]);
    let mut nameless = named.clone();
    nameless.people = None;
    let mut record = Record::default();
    record.count(&named, &played(&record, 1, &nameless));
    assert_eq!(choices(&record, &named), [LongerForm]);
    assert_eq!(
        record.pick(&named, FamiliarFace),
        Err(PickRefused::NotOffered)
    );
    record.pick(&named, LongerForm).unwrap();

    record.count(&named, &played(&record, 2, &named));
    // A build without names has nothing to offer, and one with names has it again.
    assert!(choices(&record, &nameless).is_empty());
    assert_eq!(choices(&record, &named), [FamiliarFace]);
    record.pick(&named, FamiliarFace).unwrap();
    assert!(record.carry(&named, 0).unwrap().face.is_some());
    assert_eq!(record.carry(&nameless, 0).unwrap().face, None);
    assert_eq!(record.view(&nameless).unwrap().familiar_face, None);

    // Nor does anybody come whose name the lists do not have.
    let mut shorter = named.clone();
    let words = shorter.people.as_mut().unwrap();
    (words.given_names, words.family_names) = (1, 1);
    let carried = record.carry(&shorter, 0).unwrap();
    assert!(carried.face.is_none_or(|face| face.given_name == 1));
    // The last run was played without names, so nobody is left to come.
    record.count(&named, &played(&record, 3, &nameless));
    assert_eq!(record.carry(&named, 0).unwrap().face, None);
}

#[test]
fn no_more_picks_wait_than_each_run_can_fill() {
    let named = rules_with(&[]);
    let mut nameless = named.clone();
    nameless.people = None;
    let mut record = Record::default();
    // Nothing at all to offer after such a run.
    record.count(&named, &played(&record, 1, &nameless));
    assert_eq!(record.view(&named).unwrap().picks_waiting, 0);
    for seed in [2, 3] {
        record.count(&named, &played(&record, seed, &named));
        assert_eq!(record.view(&named).unwrap().picks_waiting, 1);
    }
}

#[test]
fn a_person_that_cannot_come_back_is_refused() {
    let rules = rules_with(&[HandoverNotes]);
    let fine = Face {
        given_name: 1,
        family_name: 40,
        job: 20,
        reason: 12,
        habit: 16,
    };
    let refused = |upgrade, face| {
        let carried = Carried {
            run: Some(1),
            upgrades: [(upgrade, 1)].into(),
            face: Some(face),
            ..Carried::default()
        };
        Sim::start_with(1, rules.clone(), Region::flat(), carried).is_err()
    };
    assert!(!refused(FamiliarFace, fine));
    assert!(refused(HandoverNotes, fine));
    assert!(refused(
        FamiliarFace,
        Face {
            given_name: 0,
            ..fine
        }
    ));
    assert!(refused(FamiliarFace, Face { habit: 17, ..fine }));
}

#[test]
fn without_upgrades_they_come_without_a_suit() {
    let (record, _) = with_face(1);
    let mut rules = rules_with(&[]);
    for part in &mut rules.upgrades.as_mut().unwrap().parts {
        part.on = false;
    }
    let mut none = rules.clone();
    none.upgrades = None;
    for rules in [rules, none] {
        let sim = start(2, rules.clone(), record.carry(&rules, 0).unwrap());
        let view = sim.snapshot().lasting.unwrap().familiar_face.unwrap();
        assert_eq!(view.upgrade, None);
        let fitted = sim.snapshot().upgrades.map(|all| all.fitted);
        assert!(fitted.unwrap_or_default().is_empty());
    }
}

#[test]
fn a_part_that_is_no_first_step_for_crews_is_refused() {
    for name in ["plated_suit", "tuned_dome", "no_such_part"] {
        let mut rules = rules_with(&[]);
        rules.lasting.as_mut().unwrap().familiar_face[0].part = name.to_owned();
        let error = Sim::new(1, rules, Region::flat()).unwrap_err();
        assert!(error.starts_with("lasting.json: "), "{error}");
    }
}

/// Progress switches names on for good, so they must not change today's game in any way.
#[test]
fn names_alone_change_nothing_in_the_game_as_it_ships() {
    let mut nameless = with_trainings(with_lasting(shipped_rules()));
    nameless.people = None;
    let named = with_people(nameless.clone());
    let carried = Carried {
        run: Some(1),
        upgrades: LastingUpgrade::ALL.map(|upgrade| (upgrade, 1)).into(),
        danger: 3,
        trainings: vec![Training::Rally],
        face: None,
    };
    let mut hurt = 0;
    for seed in 0..12 {
        let begin = |rules: &Rules| start(seed, rules.clone(), carried.clone());
        let (mut one, mut other) = (begin(&nameless), begin(&named));
        while one.outcome().is_none() {
            let step = one.step();
            if step.is_multiple_of(70) {
                let now = one.snapshot();
                let number = u64::from(step / 70) + seed;
                let crew = (number % 3) as u32 + 1;
                let pile = now.piles.get(number as usize % now.piles.len().max(1));
                let order = match pile {
                    Some(pile) if number % 4 > 0 => Order::Gather {
                        crew,
                        pile: pile.id,
                    },
                    _ => move_crew(crew, 1_000 + (number as i32 * 977) % 14_000, 9_000),
                };
                assert_eq!(give(&mut one, order.clone()), give(&mut other, order));
            }
            let events = one.advance();
            let mut with_names = other.advance();
            let before = with_names.len();
            with_names.retain(|event| !matches!(event.kind, EventKind::People(_)));
            hurt += before - with_names.len();
            assert_eq!(events, with_names, "seed {seed}");
            let mut now = other.snapshot();
            assert!(now.people.take().is_some());
            assert_eq!(one.snapshot(), now, "seed {seed}");
        }
    }
    assert!(hurt > 10, "names were hardly used: {hurt}");
}

#[test]
fn their_crew_works_half_as_fast_again_and_no_other_does() {
    let mut rules = rules_with(&[]);
    rules.falls.blast_radius_per_size = MAP_SIZE;
    rules.pad.health = 10_000;
    rules.pad.damage_per_size = 100;
    rules.shields.start.clear();
    rules.crews.damage_per_size = 0;
    rules.crews.speed_per_second = MAP_SIZE;
    rules.crews.gather_per_second = 2;
    rules.crews.repair_metal_per_second = 0;
    let (record, _) = with_face(1);
    let carried = record.carry(&rules, 0).unwrap();
    // What a crew gathers and repairs in six seconds.
    let works = |carried: &Carried, crew: u32| {
        let mut sim = start(2, rules.clone(), carried.clone());
        let pile = sim.snapshot().piles[0].clone();
        give(&mut sim, move_crew(crew, pile.x, pile.y));
        run(&mut sim, 20);
        let metal = sim.snapshot().metal;
        give(
            &mut sim,
            Order::Gather {
                crew,
                pile: pile.id,
            },
        );
        run(&mut sim, 60);
        let gathered = sim.snapshot().metal - metal;
        super::trainings::run_to(&mut sim, SALVAGE_AT);
        give(&mut sim, move_crew(crew, 8_320, 8_320));
        run(&mut sim, 20);
        let health = sim.snapshot().pad.health;
        give(&mut sim, Order::RepairPad { crew });
        run(&mut sim, 60);
        (gathered, sim.snapshot().pad.health - health)
    };
    let nobody = Carried {
        run: Some(1),
        ..Carried::default()
    };
    let rate = rules.crews.repair_per_second;
    assert_eq!(works(&nobody, 1), (12, 6 * rate));
    assert_eq!(works(&carried, 2), (12, 6 * rate));
    // A second of building and repairs is a whole number of steps, so 6 instead of 10.
    assert_eq!(works(&carried, 1), (18, 10 * rate));
    let sim = start(2, rules.clone(), carried.clone());
    let view = sim.snapshot().lasting.unwrap().familiar_face.unwrap();
    assert_eq!(view.work_percent, 150);
}
