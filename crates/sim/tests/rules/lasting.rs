use std::collections::BTreeMap;

use super::property::with_guns;
use super::trainings::{run_to, trainings, with_trainings};
use super::*;
use slagfall_sim::{
    AidRules, Carried, Cause, CauseRules, GraceRules, GunEvent, Land, LastingEvent, LastingRules,
    LastingUpgrade, LastingView, LoadError, Pay, PickRefused, PropertyRules, RECORDINGS, Record,
    Replay, Training, TrainingEvent, TrainingOrder, WaveEvent, WaveRules,
};

use LastingUpgrade::{CheckedTwice, GracePeriod, LongerForm, LostProperty};

const SPARED_STEPS: u32 = 10 * STEPS_PER_SECOND;

fn shipped_lasting() -> LastingRules {
    let text = content("lasting").replacen("\"on\": false,", "", 1);
    serde_json::from_str(&text).unwrap()
}

/// As shipped, but Grace period lasts long enough to see that nothing harms the pad in it, and can
/// be picked after every run.
pub(super) fn lasting() -> LastingRules {
    LastingRules {
        grace_period: vec![GraceRules {
            health_percent: 10,
            spared_seconds: SPARED_STEPS / STEPS_PER_SECOND,
        }],
        grace_from_loss: 0,
        ..shipped_lasting()
    }
}

pub(super) fn with_lasting(mut rules: Rules) -> Rules {
    rules.lasting = Some(lasting());
    rules
}

/// The pad is lost in the first fall that it is not saved from.
fn deadly() -> Rules {
    let mut rules = with_lasting(rules_where_slag_hits_everything());
    rules.pad.health = 20;
    rules.shields.start.clear();
    rules
}

/// Nothing ever harms the pad.
pub(super) fn harmless() -> Rules {
    let mut rules = with_lasting(rules());
    rules.pad.damage_per_size = 0;
    rules
}

fn having(upgrades: &[LastingUpgrade]) -> Carried {
    Carried {
        run: Some(1),
        upgrades: upgrades.iter().map(|&upgrade| (upgrade, 1)).collect(),
        danger: 0,
        trainings: Vec::new(),
        face: None,
    }
}

pub(super) fn start(seed: u64, rules: Rules, carried: Carried) -> Sim {
    Sim::start_with(seed, rules, Region::flat(), carried).unwrap()
}

fn view(sim: &Sim) -> LastingView {
    sim.snapshot().lasting.unwrap()
}

pub(super) fn to_the_end(sim: &mut Sim) -> Vec<Event> {
    let mut events = Vec::new();
    while sim.outcome().is_none() {
        events.extend(sim.advance());
    }
    events
}

fn lost_to(events: &[Event]) -> Option<Cause> {
    match events.last().unwrap().kind {
        EventKind::RunEnded { lost_to, .. } => lost_to,
        ref other => panic!("the run ended with {other:?}"),
    }
}

/// A record that has counted these runs.
fn record_of(runs: &[fn(&Record) -> Sim]) -> Record {
    let mut record = Record::default();
    for run in runs {
        let sim = run(&record);
        assert!(record.count(&harmless(), &sim));
    }
    record
}

fn won(record: &Record) -> Sim {
    let rules = harmless();
    let carried = record.carry(&rules, 0).unwrap();
    let mut sim = start(5, rules, carried);
    to_the_end(&mut sim);
    assert_eq!(sim.outcome(), Some(Outcome::Survived));
    sim
}

#[test]
fn while_it_is_off_nothing_of_it_shows_and_nothing_is_carried() {
    let plain = sim(4);
    let mut rules = rules();
    rules.lasting = None;
    let carrying = start(4, rules.clone(), having(&[GracePeriod]));
    assert_eq!(carrying.checksum(), plain.checksum());
    assert!(plain.snapshot().lasting.is_none());
    let record = Record::default();
    assert_eq!(record.view(&rules), None);
    assert_eq!(record.carry(&rules, 9), Ok(Carried::default()));

    // Nor in how a run ends.
    let mut rules = deadly();
    rules.lasting = None;
    let mut over = start(4, rules.clone(), having(&[GracePeriod]));
    let events = to_the_end(&mut over);
    for rules in [&rules, &harmless()] {
        assert!(!Record::default().count(rules, &over));
    }
    assert!(
        !serde_json::to_string(&events.last())
            .unwrap()
            .contains("lost_to")
    );
}

#[test]
fn without_upgrades_a_run_goes_as_it_always_did() {
    let mut with = sim_with(4, with_lasting(rules()));
    let mut without = sim(4);
    for _ in 0..CYCLE * 2 {
        assert_eq!(with.advance(), without.advance());
    }
    let mut now = with.snapshot();
    now.lasting = None;
    assert_eq!(now, without.snapshot());
}

#[test]
fn grace_period_saves_the_outpost_once_and_then_nothing_harms_it_for_a_while() {
    let mut sim = start(4, deadly(), having(&[GracePeriod]));
    assert!(view(&sim).can_spare_outpost);
    let events = to_the_end(&mut sim);
    let spared: Vec<_> = (events.iter())
        .filter_map(|event| match event.kind {
            EventKind::Lasting(LastingEvent::OutpostSpared {
                health, until_step, ..
            }) => Some((event.step, health, until_step)),
            _ => None,
        })
        .collect();
    let [(step, health, until)] = spared[..] else {
        panic!("{spared:?}");
    };
    // A tenth of 20.
    assert_eq!((health, until), (2, step + SPARED_STEPS));
    for event in &events {
        if let EventKind::PadDamaged { damage, health, .. } = event.kind
            && (step + 1..=until).contains(&event.step)
        {
            assert_eq!((damage, health), (0, 2));
        }
    }
    assert_eq!(sim.outcome(), Some(Outcome::PadLost));
    assert!(events.last().unwrap().step > until);
    let now = view(&sim);
    assert!(!now.can_spare_outpost && now.spared_until_step.is_none());
}

#[test]
fn the_shipped_grace_period_leaves_one_health_for_one_second() {
    let mut rules = deadly();
    rules.pad.health = 100;
    rules.lasting = Some(shipped_lasting());
    let events = to_the_end(&mut start(4, rules, having(&[GracePeriod])));
    let spared = events.iter().find_map(|event| match event.kind {
        EventKind::Lasting(LastingEvent::OutpostSpared {
            health, until_step, ..
        }) => Some((health, until_step - event.step)),
        _ => None,
    });
    assert_eq!(spared, Some((1, STEPS_PER_SECOND)));
}

#[test]
fn the_snapshot_shows_how_long_the_outpost_is_spared() {
    let mut sim = start(4, deadly(), having(&[GracePeriod]));
    while view(&sim).spared_until_step.is_none() {
        sim.advance();
    }
    assert!(!view(&sim).can_spare_outpost);
    assert_eq!(sim.snapshot().pad.health, 2);
    run(&mut sim, SPARED_STEPS);
    assert!(view(&sim).spared_until_step.is_some());
    assert_eq!(sim.snapshot().pad.health, 2);
    sim.advance();
    assert!(view(&sim).spared_until_step.is_none());
}

pub(super) fn with_waves(mut rules: Rules) -> Rules {
    let text = content("waves").replacen("\"on\": false,", "", 1);
    let mut waves: WaveRules = serde_json::from_str(&text).unwrap();
    waves.first_fall = 2;
    waves.idle_crews_defend = false;
    waves.marcher.pad_damage_per_second = 50;
    rules.waves = Some(waves);
    // Only the enemies harm anything.
    rules.pad.damage_per_size = 0;
    rules.crews.damage_per_size = 0;
    rules
}

#[test]
fn grace_period_also_holds_against_enemies_and_their_harm_is_named() {
    let mut sim = start(4, with_waves(harmless()), having(&[GracePeriod]));
    let events = to_the_end(&mut sim);
    let spared = events.iter().find_map(|event| match event.kind {
        EventKind::Lasting(LastingEvent::OutpostSpared { until_step, .. }) => {
            Some((event.step, until_step))
        }
        _ => None,
    });
    let (step, until) = spared.unwrap();
    let hits = events.iter().filter_map(|event| match event.kind {
        EventKind::Waves(WaveEvent::EnemyHitPad { damage, .. }) => Some((event.step, damage)),
        _ => None,
    });
    let hits: Vec<_> = hits
        .filter(|(at, _)| (step + 1..=until).contains(at))
        .collect();
    assert!(!hits.is_empty() && hits.iter().all(|&(_, damage)| damage == 0));
    assert_eq!(lost_to(&events), Some(Cause::Machines));

    // It comes first, also when there was too little metal.
    let mut rules = with_waves(harmless());
    let causes = &mut rules.lasting.as_mut().unwrap().causes;
    causes.no_metal_seconds = 1;
    let events = to_the_end(&mut sim_with(4, rules));
    assert_eq!(lost_to(&events), Some(Cause::Machines));
}

#[test]
fn longer_form_adds_a_choice_to_training_cards() {
    let rules = with_lasting(rules());
    let choices =
        |has: &[LastingUpgrade]| view(&start(1, rules.clone(), having(has))).more_training_choices;
    assert_eq!((choices(&[]), choices(&[LongerForm])), (0, 1));

    let mut rules = with_trainings(rules);
    rules.trainings.as_mut().unwrap().choices = 1;
    let card = |has: &[LastingUpgrade]| {
        let mut sim = start(1, rules.clone(), having(has));
        run_to(&mut sim, CYCLE);
        trainings(&sim).card.len()
    };
    assert_eq!((card(&[]), card(&[LongerForm])), (1, 2));
}

#[test]
fn with_longer_form_the_first_training_that_is_bought_is_free() {
    let mut rules = with_trainings(harmless());
    rules.chains = super::chains::chain_rules().chains;
    rules.buildings = super::chains::chain_rules().buildings;
    let prices = rules.trainings.as_mut().unwrap();
    (prices.metal, prices.rare_metal) = (1, vec![0, 20, 30]);
    prices.first_aid_course = Some(AidRules { health_percent: 50 });
    let price = |sim: &Sim| {
        let now = trainings(sim);
        let goods = now.instead_of_metal.is_some();
        (now.metal_cost, now.rare_metal_cost, goods)
    };
    for (passed_on, notes) in [(vec![], 0), (vec![Training::Rally], 1)] {
        let mut carried = having(&[LongerForm]);
        if notes > 0 {
            carried.upgrades.insert(LastingUpgrade::HandoverNotes, 1);
        }
        carried.trainings = passed_on;
        let mut sim = start(1, rules.clone(), carried.clone());
        assert_eq!(price(&sim), (0, Some(0), false));
        run_to(&mut sim, CYCLE);
        let before = sim.snapshot();
        let one = trainings(&sim).card[0];
        // Goods are not taken either.
        let pay = if notes > 0 { Pay::Goods } else { Pay::Metal };
        let answer = give(
            &mut sim,
            Order::Trainings(TrainingOrder::Train { training: one, pay }),
        );
        let paid = answer.iter().find_map(|event| match event {
            EventKind::Trainings(TrainingEvent::Trained {
                metal,
                rare_metal,
                goods,
                ..
            }) => Some((*metal, *rare_metal, goods.is_some())),
            _ => None,
        });
        assert_eq!(paid, Some((0, 0, false)));
        assert_eq!(sim.snapshot().metal, before.metal);
        assert_eq!(view(&sim).did[&LongerForm], 1);
        let brought = view(&sim).did.get(&LastingUpgrade::HandoverNotes).copied();
        assert_eq!(brought, (notes > 0).then_some(1));
        // The next one costs what it always does, by how many the run has.
        let next = Some([20, 30][notes]);
        assert_eq!(price(&sim), (1, next, true));

        carried.upgrades.remove(&LongerForm);
        let plain = start(1, rules.clone(), carried);
        assert_eq!(price(&plain), (1, Some([0, 20][notes]), true));
    }
}

#[test]
fn what_cost_the_run_is_the_first_that_is_true() {
    let cause = |change: fn(&mut Rules, &mut CauseRules)| {
        let mut rules = deadly();
        // So that only what a case asks for can be the cause.
        rules.crews.damage_per_size = 0;
        rules.falls.first_slag = 4;
        let mut causes = lasting().causes;
        causes.no_metal_seconds = 3600;
        change(&mut rules, &mut causes);
        rules.lasting.as_mut().unwrap().causes = causes;
        lost_to(&to_the_end(&mut sim_with(4, rules)))
    };
    // Four pieces of size 1, and the second takes the last of its health.
    assert_eq!(cause(|_, _| {}), Some(Cause::NoCover));
    assert_eq!(
        cause(|_, causes| causes.big_hit_size = 1),
        Some(Cause::BigHit)
    );
    assert_eq!(
        cause(|rules, causes| {
            causes.big_hit_size = 1;
            causes.no_metal_seconds = 1;
            rules.pad.health = 31;
        }),
        Some(Cause::NoMetal)
    );
    assert_eq!(
        cause(|rules, causes| {
            causes.no_metal_seconds = 1;
            rules.crews.damage_per_size = 1_000;
        }),
        Some(Cause::CrewsDown)
    );
}

#[test]
fn only_harm_from_the_last_two_falls_is_what_cost_the_run() {
    // Enemies do most of the harm, all of it in the second fall, and slag takes the rest.
    let lost_with = |health: u32| {
        let mut rules = with_waves(with_lasting(rules_with_small_slag(4)));
        let waves = rules.waves.as_mut().unwrap();
        waves.marcher.pad_damage_per_second = 1;
        waves.falls_between = 50;
        waves.first_count = 1;
        waves.extra_count = 0;
        waves.last_stand_extra = 0;
        rules.falls.count = 9;
        rules.pad.health = health;
        rules.pad.damage_per_size = 4;
        let mut sim = sim_with(4, rules);
        let events = to_the_end(&mut sim);
        let (mut fall, mut by_enemies, mut by_slag) = (1, Vec::new(), 0);
        for event in &events {
            match event.kind {
                EventKind::PhaseStarted { fall: now, .. } => fall = now,
                EventKind::Waves(WaveEvent::EnemyHitPad { damage, .. }) => {
                    by_enemies.push((fall, damage));
                }
                EventKind::PadDamaged { damage, .. } => by_slag += damage,
                _ => {}
            }
        }
        let all: u32 = by_enemies.iter().map(|(_, damage)| damage).sum();
        assert!(all > by_slag, "{all} and {by_slag}");
        assert!(by_enemies.iter().all(|&(fall, _)| fall == 2));
        (fall, lost_to(&events))
    };
    assert_eq!(
        lost_with(260),
        (3, Some(Cause::Machines)),
        "the fall before counts"
    );
    let (fall, cause) = lost_with(280);
    assert_eq!(fall, 4);
    assert_ne!(cause, Some(Cause::Machines), "it is too long ago");
}

#[test]
fn a_run_gives_one_pick_however_often_it_is_counted() {
    let mut record = Record::default();
    let sim = won(&record);
    assert!(record.count(&harmless(), &sim));
    let once = record.clone();
    assert!(!record.count(&harmless(), &sim));
    assert_eq!(record, once);
    // The next run has the next number, also if it began while the pick still waits.
    assert!(record.count(&harmless(), &won(&once)));
    assert_eq!(record.view(&harmless()).unwrap().picks_waiting, 2);
}

#[test]
fn only_runs_that_got_somewhere_count() {
    // Nobody can lose before the first fall, so a loss in it is the soonest.
    let record = Record::default();
    let mut early = start(4, deadly(), record.carry(&deadly(), 0).unwrap());
    to_the_end(&mut early);
    assert_eq!(early.snapshot().fall, 1);
    assert!(!Record::default().count(&harmless(), &early));

    let mut sim = start(4, harmless(), record.carry(&harmless(), 0).unwrap());
    run(&mut sim, 2 * CYCLE - 1);
    assert_eq!(sim.snapshot().fall, 2);
    assert!(
        !Record::default().count(&harmless(), &sim),
        "given up too early"
    );
    sim.advance();
    let mut record = Record::default();
    assert!(record.count(&harmless(), &sim));
    let offer = record.view(&harmless()).unwrap().offer.unwrap();
    assert_eq!(offer.cause, Some(Cause::GivenUp));

    // A loss counts from the second fall on.
    let mut rules = deadly();
    rules.pad.health = 130;
    let mut late = start(4, rules, having(&[]));
    to_the_end(&mut late);
    assert_eq!(
        (late.snapshot().fall, late.outcome()),
        (2, Some(Outcome::PadLost))
    );
    assert!(Record::default().count(&harmless(), &late));

    // A run that was started without the record never does.
    let mut unnumbered = start(5, harmless(), Carried::default());
    to_the_end(&mut unnumbered);
    assert!(!Record::default().count(&harmless(), &unnumbered));
}

#[test]
fn a_pick_stays_for_every_later_run_until_nothing_is_left() {
    let rules = harmless();
    let mut record = Record::default();
    for picked in 1..=4 {
        record.count(&harmless(), &won(&record));
        let offer = record.view(&rules).unwrap().offer.unwrap();
        assert_eq!(offer.cause, Some(Cause::Won));
        assert_eq!(offer.choices.len(), (5 - picked).min(3));
        assert!(offer.choices.iter().all(|choice| !choice.fits));
        let upgrade = offer.choices[0].upgrade;
        record.pick(&rules, upgrade).unwrap();
        assert_eq!(
            record.pick(&rules, upgrade),
            Err(PickRefused::NoPickWaiting)
        );
        let now = record.view(&rules).unwrap();
        assert_eq!(now.upgrades[&upgrade], 1);
        assert_eq!((now.most_danger, now.picks_waiting), (picked as u32, 0));
    }
    assert!(
        record.count(&harmless(), &won(&record)),
        "the run still counts"
    );
    assert_eq!(record.view(&rules).unwrap().offer, None);
}

#[test]
fn one_choice_fits_what_cost_the_run_and_comes_first() {
    let mut rules = deadly();
    rules.pad.health = 130;
    rules.crews.damage_per_size = 0;
    rules.falls.largest_size = 3;
    let causes = &mut rules.lasting.as_mut().unwrap().causes;
    causes.no_metal_seconds = 3600;
    causes.big_hit_size = 1;
    let mut counted = 0;
    for seed in 0..20 {
        let mut record = Record::default();
        let mut sim = start(seed, rules.clone(), record.carry(&rules, 0).unwrap());
        to_the_end(&mut sim);
        if !record.count(&harmless(), &sim) {
            continue;
        }
        let offer = record.view(&rules).unwrap().offer.unwrap();
        assert_eq!(offer.cause, Some(Cause::BigHit));
        let fits: Vec<_> = offer.choices.iter().map(|choice| choice.fits).collect();
        assert_eq!(fits, [true, false, false]);
        assert_eq!(offer.choices[0].upgrade, GracePeriod);
        assert_eq!(record.view(&rules).unwrap().offer, Some(offer), "it stays");
        counted += 1;
    }
    assert!(counted > 5, "{counted}");
}

#[test]
fn too_little_metal_offers_lost_property_first() {
    let mut rules = deadly();
    rules.pad.health = 130;
    rules.crews.damage_per_size = 0;
    rules.lasting.as_mut().unwrap().causes.no_metal_seconds = 1;
    let mut record = Record::default();
    let mut sim = start(4, rules.clone(), record.carry(&rules, 0).unwrap());
    to_the_end(&mut sim);
    assert!(record.count(&rules, &sim));
    let offer = record.view(&rules).unwrap().offer.unwrap();
    assert_eq!(offer.cause, Some(Cause::NoMetal));
    assert_eq!(offer.choices[0].upgrade, LostProperty);
    assert!(offer.choices[0].fits);
}

#[test]
fn no_more_picks_wait_than_there_are_upgrades_left() {
    let mut record = record_of(&[won, won, won, won, won, won]);
    let waiting = |record: &Record| record.view(&harmless()).unwrap().picks_waiting;
    assert_eq!(waiting(&record), 4);
    // None of these runs had a training to pass on.
    for _ in 0..4 {
        let offer = record.view(&harmless()).unwrap().offer.unwrap();
        let upgrade = offer.choices[0].upgrade;
        record.pick(&harmless(), upgrade).unwrap();
    }
    assert_eq!(waiting(&record), 0);

    // The run began before an update that brought something new.
    let old_run = won(&record);
    let mut updated = harmless();
    let versions = &mut updated.lasting.as_mut().unwrap().longer_form;
    versions.push(versions[0].clone());
    assert!(record.count(&updated, &old_run));
    let now = record.view(&updated).unwrap();
    assert_eq!(now.picks_waiting, 1);
    assert_eq!(now.offer.unwrap().choices[0].version, 2);
}

#[test]
fn grace_period_is_offered_from_the_second_lost_run_on() {
    let mut rules = harmless();
    let all = rules.lasting.as_mut().unwrap();
    all.grace_from_loss = 2;
    all.longer_form.clear();
    all.lost_property.clear();
    // Given up in the third calm, so it counts and is lost.
    let lose = |record: &mut Record, seed| {
        let mut sim = start(seed, rules.clone(), record.carry(&rules, 0).unwrap());
        run_to(&mut sim, 2 * CYCLE);
        assert!(record.count(&rules, &sim));
    };
    let choices = |record: &Record| -> Vec<LastingUpgrade> {
        let offer = record.view(&rules).unwrap().offer;
        let choices = offer.into_iter().flat_map(|offer| offer.choices);
        choices.map(|choice| choice.upgrade).collect()
    };
    let mut record = Record::default();
    lose(&mut record, 1);
    assert_eq!(choices(&record), [CheckedTwice]);
    record.count(&rules, &won(&record));
    // Nothing would be left for the win once the first pick is made.
    assert_eq!(record.view(&rules).unwrap().picks_waiting, 1);
    lose(&mut record, 2);
    // The pick that waits stays the same.
    assert_eq!(record.view(&rules).unwrap().picks_waiting, 2);
    assert_eq!(choices(&record), [CheckedTwice]);
    let (mut saved, text) = (record.clone(), record.save("test"));
    assert_eq!(Record::load(&text).unwrap(), record);
    saved.pick(&rules, CheckedTwice).unwrap();
    assert_eq!(choices(&saved), [GracePeriod]);
    saved.pick(&rules, GracePeriod).unwrap();
    assert_eq!(saved.view(&rules).unwrap().offer, None);
}

#[test]
fn the_end_of_a_run_can_say_what_each_upgrade_did() {
    let mut most = BTreeMap::new();
    for (name, text) in RECORDINGS {
        if !name.starts_with("lasting") {
            continue;
        }
        let (mut spared, mut told, mut shots, mut gathered, mut fetched) = (0, 0, 0, 0, false);
        let mut last = None;
        let replay: Replay = serde_json::from_str(text).unwrap();
        replay
            .watch(|sim, events| {
                for event in events {
                    match event.kind {
                        EventKind::Lasting(LastingEvent::OutpostSpared { .. }) => spared += 1,
                        EventKind::Lasting(LastingEvent::LargestZoneChecked(_)) => told += 1,
                        EventKind::Lasting(LastingEvent::LostPropertyFetched { .. }) => {
                            fetched = true;
                        }
                        EventKind::Guns(GunEvent::GunFired { building: 1, .. }) if fetched => {
                            shots += 1;
                        }
                        EventKind::MetalGathered {
                            crew: 1,
                            metal,
                            rare_metal,
                            ..
                        } => gathered += metal + rare_metal,
                        _ => {}
                    }
                }
                last = Some(view(sim));
            })
            .unwrap();
        let now = last.unwrap();
        assert!(now.did.keys().eq(now.upgrades.keys()), "{name}");
        let back = if now.familiar_face.is_some() {
            gathered
        } else {
            0
        };
        for (upgrade, expected) in [
            (GracePeriod, spared),
            (CheckedTwice, told),
            (LostProperty, shots),
            (LastingUpgrade::FamiliarFace, back),
        ] {
            let Some(&did) = now.did.get(&upgrade) else {
                continue;
            };
            assert_eq!(did, expected, "{name}: {upgrade:?}");
            let most = most.entry(upgrade).or_insert(0);
            *most = did.max(*most);
        }
    }
    assert!(
        most.len() == 4 && most.values().all(|&did| did > 0),
        "{most:?}"
    );
}

#[test]
fn a_second_version_is_offered_once_the_first_is_owned() {
    let mut rules = with_guns(harmless());
    let all = rules.lasting.as_mut().unwrap();
    all.checked_twice.clear();
    all.grace_period.clear();
    all.longer_form.clear();
    all.lost_property.push(PropertyRules {
        gun: "ground_gun".into(),
        least_tiles_away: 12,
        gone_after_fall: 3,
    });
    let mut record = record_of(&[won, won]);
    for version in [1, 2] {
        let choices = record.view(&rules).unwrap().offer.unwrap().choices;
        assert_eq!(choices.len(), 1);
        assert_eq!(
            (choices[0].upgrade, choices[0].version),
            (LostProperty, version)
        );
        assert_eq!(
            record.pick(&rules, GracePeriod),
            Err(PickRefused::NotOffered)
        );
        record.pick(&rules, LostProperty).unwrap();
    }
    let sim = start(1, rules.clone(), record.carry(&rules, 2).unwrap());
    let now = view(&sim);
    assert_eq!(now.danger, 2);
    assert_eq!(now.lost_property.unwrap().gone_after_fall, 3);

    // A build with fewer versions counts only those it has, and takes nothing away.
    let fewer = record.carry(&harmless(), 0).unwrap();
    assert_eq!(fewer.upgrades, BTreeMap::from([(LostProperty, 1)]));
    assert_eq!(record.carry(&rules, 0).unwrap().upgrades[&LostProperty], 2);
}

#[test]
fn the_danger_goes_no_higher_than_the_picks_allow() {
    let rules = harmless();
    let mut record = record_of(&[won]);
    assert!(record.carry(&rules, 1).is_err());
    record.pick(&rules, LongerForm).unwrap();
    assert_eq!(record.carry(&rules, 1).unwrap().danger, 1);
    assert!(record.carry(&rules, 2).is_err());

    let started = |carried| Sim::start_with(1, harmless(), Region::flat(), carried);
    let mut carried = having(&[LongerForm]);
    carried.danger = 1;
    assert!(started(carried.clone()).is_ok());
    carried.danger = 2;
    assert!(started(carried.clone()).is_err());
    for version in [0, 2] {
        carried.upgrades.insert(LongerForm, version);
        assert!(started(carried.clone()).is_err(), "version {version}");
    }
}

#[test]
fn after_two_wins_in_a_row_one_step_more_is_suggested() {
    let rules = harmless();
    let mut record = record_of(&[won]);
    let suggested = |record: &Record| record.view(&rules).unwrap().suggested_danger;
    record.pick(&rules, LongerForm).unwrap();
    assert_eq!(suggested(&record), None, "one win is not enough");
    record.count(&harmless(), &won(&record));
    assert_eq!(suggested(&record), Some(1));

    // It waits until the player may choose that much.
    let mut harder = start(5, harmless(), record.carry(&rules, 1).unwrap());
    to_the_end(&mut harder);
    assert!(record.count(&harmless(), &harder));
    assert_eq!(suggested(&record), None);
    record.pick(&rules, GracePeriod).unwrap();
    assert_eq!(suggested(&record), Some(2));
    assert_eq!(Record::load(&record.save("test")), Ok(record.clone()));

    // A run that does not count changes nothing. One that is not won begins again from none.
    let mut given_up = start(5, harmless(), record.carry(&rules, 0).unwrap());
    assert!(!record.count(&harmless(), &given_up));
    assert_eq!(suggested(&record), Some(2));
    run(&mut given_up, 2 * CYCLE);
    assert!(record.count(&harmless(), &given_up));
    assert_eq!(suggested(&record), None);
    record.count(&harmless(), &won(&record));
    assert_eq!(suggested(&record), None);
}

#[test]
fn a_record_outlives_rules_and_names_that_change() {
    let rules = harmless();
    let mut record = record_of(&[won, won]);
    record.pick(&rules, GracePeriod).unwrap();
    let text = record.save("test");
    assert_eq!(Record::load(&text).as_ref(), Ok(&record));

    // An upgrade of another build stays in the file.
    let newer = rewritten(&text, |body| {
        body["progress"]["state"]["upgrades"]["from_later"] = 1.into();
    });
    let mut known = Record::load(&newer).unwrap();
    let now = known.view(&rules).unwrap();
    assert_eq!(now.upgrades, BTreeMap::from([(GracePeriod, 1)]));
    assert_eq!(now.most_danger, 1);
    known.pick(&rules, LongerForm).unwrap();
    assert!(known.save("test").contains("from_later"));
}

/// Changes a record that is fine, and works out its checksum again.
pub(super) fn rewritten(text: &str, change: impl Fn(&mut serde_json::Value)) -> String {
    let (header, body) = text.split_once('\n').unwrap();
    let mut body: serde_json::Value = serde_json::from_str(body).unwrap();
    change(&mut body);
    let body = body.to_string();
    // 64-bit FNV-1a, as in checksum.rs.
    let hash = body.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
    });
    let mut header: serde_json::Value = serde_json::from_str(header).unwrap();
    header["checksum"] = format!("{hash:016x}").into();
    format!("{header}\n{body}")
}

#[test]
fn a_cause_from_another_build_still_gives_its_pick() {
    let rules = harmless();
    let text = rewritten(&record_of(&[won]).save("test"), |body| {
        body["progress"]["state"]["owed"][0]["cause"] = "from_later".into();
    });
    let mut record = Record::load(&text).unwrap();
    assert!(record.save("test").contains("from_later"));
    let offer = record.view(&rules).unwrap().offer.unwrap();
    assert_eq!(offer.cause, None);
    assert_eq!(offer.choices.len(), 3);
    assert!(offer.choices.iter().all(|choice| !choice.fits));
    assert_eq!(record.pick(&rules, GracePeriod), Ok(()));
}

#[test]
fn a_record_that_is_damaged_or_from_a_later_version_is_told_apart() {
    let text = record_of(&[won, won]).save("test");
    for end in 0..text.len() {
        assert!(
            matches!(Record::load(&text[..end]), Err(LoadError::Damaged(_))),
            "cut at {end}"
        );
    }
    let changed = |change: fn(&mut serde_json::Value)| {
        Record::load(&rewritten(&text, |body| change(&mut body["progress"])))
    };
    assert!(changed(|_| {}).is_ok());
    assert!(matches!(
        changed(|all| all["version"] = 2.into()),
        Err(LoadError::OtherVersion(_))
    ));
    for (what, change) in [
        (
            "a pick for a run that is still to come",
            (|all| all["state"]["runs"] = 1.into()) as fn(&mut serde_json::Value),
        ),
        ("one run twice", |all| {
            all["state"]["owed"][1]["run"] = 1.into()
        }),
        ("more wins than runs", |all| {
            all["state"]["wins_in_a_row"] = 3.into();
        }),
        ("a danger that nobody can reach", |all| {
            all["state"]["danger"] = u32::MAX.into();
        }),
        ("no version", |all| {
            all["state"]["upgrades"]["grace_period"] = 0.into();
        }),
        ("more than can be added up", |all| {
            all["state"]["upgrades"]["grace_period"] = u32::MAX.into();
        }),
    ] {
        assert!(
            matches!(changed(change), Err(LoadError::Damaged(_))),
            "{what}"
        );
    }
    // A run's save is no record, and the other way round.
    assert!(Record::load(&sim(1).save("test", Land::Flat)).is_err());
    assert!(Sim::load(&text).is_err());
}

/// Written by the first build that had a record. Never renew it: players have files like this.
#[test]
fn a_record_of_the_first_version_still_opens() {
    let text = include_str!("../saves/progress_1.txt");
    let now = Record::load(text).unwrap().view(&harmless()).unwrap();
    assert_eq!(
        now.upgrades,
        BTreeMap::from([(GracePeriod, 1), (LostProperty, 1)])
    );
    assert_eq!((now.most_danger, now.picks_waiting), (2, 8));
    // One of each way that a run could end.
    let causes = [
        Cause::NoMetal,
        Cause::Won,
        Cause::GivenUp,
        Cause::NotSecured,
        Cause::Machines,
        Cause::CrewsDown,
        Cause::BigHit,
        Cause::NoCover,
    ];
    for (made, cause) in causes.into_iter().enumerate() {
        let later = rewritten(text, |body| {
            let owed = body["progress"]["state"]["owed"].as_array_mut();
            owed.unwrap().drain(..made);
        });
        let now = Record::load(&later).unwrap().view(&harmless()).unwrap();
        let offer = now.offer.unwrap();
        assert_eq!(offer.cause, Some(cause));
        let mut left: Vec<_> = offer.choices.iter().map(|one| one.upgrade).collect();
        if cause == Cause::NoCover {
            assert_eq!(left[0], CheckedTwice, "it fits");
        }
        left.sort();
        assert_eq!(left, [CheckedTwice, LongerForm]);
    }
}

#[test]
fn numbers_out_of_range_are_refused() {
    for change in [
        (|all| all.most_choices = 0) as fn(&mut LastingRules),
        |all| all.wins_before_harder = 0,
        |all| all.danger.waves_percent = 101,
        |all| all.danger.rare_metal_percent = 101,
        |all| all.danger.steps_for_slag = 0,
        // Six versions make six steps, which may add 200 together.
        |all| all.danger.waves_percent = 34,
        |all| all.causes.crews_down = 0,
        |all| all.familiar_face[0].work_percent = 99,
        |all| all.grace_period[0].health_percent = 0,
        |all| all.grace_period[0].health_percent = 101,
        |all| all.handover_notes[0].trainings = 0,
        |all| all.longer_form[0].more_choices = 0,
        |all| all.lost_property[0].gun = "no_gun".into(),
        |all| all.lost_property[0].gone_after_fall = 0,
        |all| all.lost_property = vec![all.lost_property[0].clone(); 11],
    ] {
        let mut rules = with_guns(with_lasting(rules()));
        change(rules.lasting.as_mut().unwrap());
        let error = Sim::new(1, rules, Region::flat()).unwrap_err();
        assert!(error.starts_with("lasting.json: "), "{error}");
    }
}
