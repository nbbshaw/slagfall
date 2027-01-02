//! Handover notes: a run begins with a training of the last one.

use super::lasting::{rewritten, start, to_the_end, with_lasting, with_waves};
use super::trainings::{train, trainings, with_trainings};
use super::*;
use slagfall_sim::{Carried, Cause, Land, LastingUpgrade, PickRefused, Record, Training};

use LastingUpgrade::{
    CheckedTwice, FamiliarFace, GracePeriod, HandoverNotes, LongerForm, LostProperty,
};
use Training::{EvacuationDrill, Rally};

/// Trainings are free, and nothing ever harms the pad.
fn handing_over() -> Rules {
    let mut rules = with_lasting(with_trainings(rules()));
    rules.pad.damage_per_size = 0;
    rules
}

/// A whole run that takes these trainings, one in each calm from the second on.
fn taking(record: &Record, seed: u64, wanted: &[Training]) -> Sim {
    let rules = handing_over();
    let mut sim = start(seed, rules.clone(), record.carry(&rules, 0).unwrap());
    for &one in wanted {
        while !trainings(&sim).card.contains(&one) {
            sim.advance();
        }
        train(&mut sim, one);
        assert!(trainings(&sim).taken.contains(&one));
    }
    to_the_end(&mut sim);
    sim
}

/// The same with nothing to pick but these and Handover notes.
pub(super) fn only(upgrades: &[LastingUpgrade]) -> Rules {
    let mut rules = handing_over();
    let all = rules.lasting.as_mut().unwrap();
    let gone = |upgrade| !upgrades.contains(&upgrade);
    if gone(CheckedTwice) {
        all.checked_twice.clear();
    }
    if gone(FamiliarFace) {
        all.familiar_face.clear();
    }
    if gone(GracePeriod) {
        all.grace_period.clear();
    }
    if gone(LongerForm) {
        all.longer_form.clear();
    }
    if gone(LostProperty) {
        all.lost_property.clear();
    }
    rules
}

pub(super) fn choices(record: &Record, rules: &Rules) -> Vec<LastingUpgrade> {
    let offer = record.view(rules).unwrap().offer;
    let choices = offer.into_iter().flat_map(|offer| offer.choices);
    choices.map(|choice| choice.upgrade).collect()
}

fn with_notes() -> Record {
    let rules = only(&[]);
    let mut record = Record::default();
    assert!(record.count(&rules, &taking(&record, 1, &[Rally])));
    record.pick(&rules, HandoverNotes).unwrap();
    record
}

#[test]
fn the_next_run_begins_with_a_training_of_the_last() {
    let (rules, record) = (handing_over(), with_notes());
    assert_eq!(record.view(&rules).unwrap().to_pass_on, [Rally]);
    let mut sim = start(2, rules.clone(), record.carry(&rules, 0).unwrap());
    assert_eq!(trainings(&sim).taken, [Rally]);
    assert_eq!(sim.snapshot().lasting.unwrap().passed_on, [Rally]);

    // It is the first of the run, and no card offers it again.
    while trainings(&sim).card.is_empty() {
        sim.advance();
    }
    assert_eq!(trainings(&sim).card, [EvacuationDrill]);
    train(&mut sim, EvacuationDrill);
    assert_eq!(trainings(&sim).taken, [Rally, EvacuationDrill]);

    let (loaded, _) = Sim::load(&sim.save("test", Land::Flat)).unwrap();
    assert_eq!(loaded, sim);
    assert!(loaded.plays_by(&rules));
}

#[test]
fn it_fills_one_of_the_places_and_the_next_costs_as_a_second() {
    let record = with_notes();
    let mut rules = handing_over();
    rules.trainings.as_mut().unwrap().rare_metal = vec![1, 2];
    let sim = start(2, rules.clone(), record.carry(&rules, 0).unwrap());
    assert_eq!(trainings(&sim).rare_metal_cost, Some(2));
    assert_eq!(trainings(&sim).most, 2);
    rules.trainings.as_mut().unwrap().rare_metal = vec![1];
    let sim = start(2, rules.clone(), record.carry(&rules, 0).unwrap());
    assert_eq!(trainings(&sim).rare_metal_cost, None);
}

#[test]
fn which_one_is_passed_on_follows_from_the_seed_of_the_run_that_had_it() {
    let rules = handing_over();
    let passed = |seed| {
        let mut record = with_notes();
        let sim = taking(&record, seed, &[EvacuationDrill]);
        assert!(record.count(&rules, &sim));
        let now = record.view(&rules).unwrap().to_pass_on;
        assert_eq!(record.carry(&rules, 0).unwrap().trainings, now);
        assert_eq!(Record::load(&record.save("test")).as_ref(), Ok(&record));
        assert_eq!(now.len(), 1);
        now[0]
    };
    let all: Vec<_> = (1..=12).map(passed).collect();
    assert!(all.contains(&Rally) && all.contains(&EvacuationDrill));
    assert_eq!(passed(3), all[2]);
}

#[test]
fn only_what_the_next_run_can_have_is_passed_on() {
    let record = with_notes();
    let begins_with = |rules: &Rules| record.carry(rules, 0).unwrap().trainings;
    assert_eq!(begins_with(&handing_over()), [Rally]);
    let mut rules = handing_over();
    rules.trainings.as_mut().unwrap().rally = None;
    assert!(begins_with(&rules).is_empty());
    rules.trainings = None;
    assert!(begins_with(&rules).is_empty());

    // Without the upgrade nothing is, however much the last run had.
    let mut record = Record::default();
    record.count(&handing_over(), &taking(&record, 1, &[Rally]));
    assert!(
        record
            .carry(&handing_over(), 0)
            .unwrap()
            .trainings
            .is_empty()
    );

    let refused = |upgrades: &[LastingUpgrade], trainings: &[Training]| {
        let carried = Carried {
            run: Some(1),
            upgrades: upgrades.iter().map(|&upgrade| (upgrade, 1)).collect(),
            danger: 0,
            trainings: trainings.to_vec(),
            face: None,
        };
        Sim::start_with(1, handing_over(), Region::flat(), carried).is_err()
    };
    assert!(!refused(&[HandoverNotes], &[Rally]));
    assert!(!refused(&[HandoverNotes], &[]));
    assert!(refused(&[GracePeriod], &[Rally]));
    assert!(refused(&[HandoverNotes], &[Rally, EvacuationDrill]));
}

#[test]
fn a_run_without_a_training_ends_what_is_passed_on() {
    let (rules, mut record) = (handing_over(), with_notes());
    // Trainings were off in it, so there was none to pass on.
    let mut none = rules.clone();
    none.trainings = None;
    let mut sim = start(2, none.clone(), record.carry(&none, 0).unwrap());
    to_the_end(&mut sim);
    assert!(record.count(&rules, &sim));
    assert!(record.view(&rules).unwrap().to_pass_on.is_empty());
}

#[test]
fn notes_are_offered_only_after_a_run_that_had_a_training() {
    let rules = only(&[LongerForm]);
    let mut record = Record::default();
    record.count(&rules, &taking(&record, 1, &[]));
    assert_eq!(choices(&record, &rules), [LongerForm]);
    // Another run does not change what this pick offers.
    record.count(&rules, &taking(&record, 1, &[Rally]));
    assert_eq!(choices(&record, &rules), [LongerForm]);
    assert_eq!(
        record.pick(&rules, HandoverNotes),
        Err(PickRefused::NotOffered)
    );
    record.pick(&rules, LongerForm).unwrap();
    assert_eq!(choices(&record, &rules), [HandoverNotes]);
    record.pick(&rules, HandoverNotes).unwrap();
    assert_eq!(record.view(&rules).unwrap().picks_waiting, 0);
}

#[test]
fn a_pick_that_notes_cannot_fill_keeps_none_from_the_player() {
    let rules = only(&[LongerForm]);
    let mut record = Record::default();
    record.count(&rules, &taking(&record, 1, &[Rally]));
    record.count(&rules, &taking(&record, 1, &[]));
    assert_eq!(record.view(&rules).unwrap().picks_waiting, 2);
    // No third, because there are only two to pick.
    record.count(&rules, &taking(&record, 1, &[Rally]));
    assert_eq!(record.view(&rules).unwrap().picks_waiting, 2);
    // Now the run without a training has nothing left to offer.
    record.pick(&rules, LongerForm).unwrap();
    assert_eq!(choices(&record, &rules), [] as [LastingUpgrade; 0]);
    // So the next one that had a training gives a pick again.
    record.count(&rules, &taking(&record, 1, &[Rally]));
    assert_eq!(choices(&record, &rules), [HandoverNotes]);
}

#[test]
fn a_run_with_a_training_that_was_lost_to_machines_offers_notes_first() {
    let rules = with_waves(handing_over());
    let carried = Carried {
        run: Some(1),
        upgrades: [(HandoverNotes, 1)].into(),
        trainings: vec![Rally],
        ..Carried::default()
    };
    let mut sim = start(4, rules.clone(), carried);
    to_the_end(&mut sim);
    let mut record = Record::default();
    assert!(record.count(&rules, &sim));
    let offer = record.view(&rules).unwrap().offer.unwrap();
    assert_eq!(offer.cause, Some(Cause::Machines));
    assert_eq!(offer.choices[0].upgrade, HandoverNotes);
    assert!(offer.choices[0].fits);
    assert!(offer.choices[1..].iter().all(|choice| !choice.fits));
}

#[test]
fn a_training_from_another_build_waits_and_none_is_passed_on_twice() {
    let mut rules = handing_over();
    rules.lasting.as_mut().unwrap().handover_notes[0].trainings = 2;
    let begins_with = |names: &[&str]| {
        let text = rewritten(&with_notes().save("test"), |body| {
            body["progress"]["state"]["trainings"] = names.into();
        });
        let record = Record::load(&text).unwrap();
        for name in names {
            assert!(record.save("test").contains(name));
        }
        record.carry(&rules, 0).unwrap().trainings
    };
    assert_eq!(begins_with(&["from_later", "rally"]), [Rally]);
    assert_eq!(
        begins_with(&["rally", "rally", "evacuation_drill"]),
        [Rally, EvacuationDrill]
    );
}
