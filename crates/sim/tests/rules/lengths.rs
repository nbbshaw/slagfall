use std::collections::BTreeSet;

use super::*;
use slagfall_sim::{
    HeavyFallRules, HeavySizes, Land, LengthKind, LengthRules, MapRules, Question, QuestionEvent,
    QuestionRules, StageOrder, StageRules,
};

const SHORT: u32 = 2;
const NORMAL: u32 = 3;
const HARD: u32 = 5;

/// Nothing can end these runs early. The count in the file for falls must not matter.
fn rules_with_lengths() -> Rules {
    let mut rules = rules();
    set_lengths(&mut rules, SHORT, NORMAL, HARD);
    rules.falls.count = 4;
    rules.pad.damage_per_size = 0;
    rules
}

/// The hard map grows twice as fast.
fn set_lengths(rules: &mut Rules, short: u32, normal: u32, hard: u32) {
    let map = |falls, times| MapRules {
        falls,
        extra_zones: times,
        extra_slag: 2 * times,
    };
    rules.lengths = Some(LengthRules {
        short: map(short, 1),
        normal: map(normal, 1),
        hard: map(hard, 2),
        heavy_falls: None,
    });
}

fn with_stages() -> Rules {
    let mut rules = rules_with_lengths();
    rules.stages = Some(StageRules {
        falls_to_call: 1,
        last_fall: 9,
        waves_to_call: 0,
        player_calls: true,
    });
    rules
}

/// One seed for each length, with the falls it must have.
fn one_of_each(rules: &Rules) -> [(u64, u32); 3] {
    [
        (LengthKind::Short, SHORT),
        (LengthKind::Normal, NORMAL),
        (LengthKind::Hard, HARD),
    ]
    .map(|(kind, falls)| {
        let is_it = |seed: &u64| rules.run_length(*seed).unwrap().kind == kind;
        ((0..100).find(is_it).unwrap(), falls)
    })
}

fn end_of(sim: &mut Sim) -> (u32, Outcome) {
    loop {
        for event in sim.advance() {
            if let EventKind::RunEnded { outcome, fall, .. } = event.kind {
                return (fall, outcome);
            }
        }
    }
}

#[test]
fn a_run_has_the_length_that_was_told_before_it() {
    for rules in [rules_with_lengths(), with_stages()] {
        for (seed, falls) in one_of_each(&rules) {
            let told = rules.run_length(seed).unwrap();
            assert_eq!(told.falls, falls);
            let mut sim = sim_with(seed, rules.clone());
            let now = sim.snapshot();
            assert_eq!((now.length, now.last_fall), (Some(told), falls));
            assert_eq!(end_of(&mut sim), (falls, Outcome::Survived));
            assert_eq!(sim.snapshot().length, Some(told));
        }
    }
}

#[test]
fn each_length_comes_about_as_often() {
    let rules = rules_with_lengths();
    let mut counts = [0; 3];
    for seed in 0..3000 {
        counts[rules.run_length(seed).unwrap().kind as usize] += 1;
    }
    assert!(
        counts.iter().all(|count| (900..1100).contains(count)),
        "{counts:?}"
    );
}

#[test]
fn the_last_stand_waits_for_the_last_fall_unless_the_player_calls_it() {
    let rules = with_stages();
    let (seed, falls) = one_of_each(&rules)[2];
    let mut sim = sim_with(seed, rules);
    run(&mut sim, 10);
    assert_eq!(sim.snapshot().stages.unwrap().prove_by, Some(falls));

    run(&mut sim, CYCLE);
    let call = Order::Stages(StageOrder::CallProvingFall);
    give(&mut sim, call);
    assert_eq!(end_of(&mut sim), (2, Outcome::Survived));
}

#[test]
fn without_lengths_every_run_is_as_long_as_the_file_says() {
    let mut rules = rules_with_lengths();
    rules.lengths = None;
    assert_eq!(rules.run_length(1), None);
    let now = sim_with(1, rules).snapshot();
    assert_eq!((now.length, now.last_fall), (None, 4));
    assert!(serde_json::to_value(now).unwrap().get("length").is_none());
}

/// The game refuses to go on with a run once its own rules have changed.
#[test]
fn a_loaded_run_still_plays_by_the_rules_it_was_started_with() {
    let rules = with_stages();
    let mut other = rules.clone();
    other.lengths.as_mut().unwrap().hard.extra_slag += 1;
    for (seed, _) in one_of_each(&rules) {
        let sim = sim_with(seed, rules.clone());
        let (loaded, _) = Sim::load(&sim.save("test", Land::Flat)).unwrap();
        assert_eq!(loaded, sim);
        assert!(loaded.plays_by(&rules));
        assert!(!loaded.plays_by(&other));
    }
}

#[test]
fn lengths_must_make_sense_together_and_with_the_other_files() {
    let refused = |change: fn(&mut Rules)| {
        let mut rules = rules_with_lengths();
        change(&mut rules);
        Sim::new(1, rules, Region::flat()).unwrap_err()
    };
    for change in [
        (|rules| set_lengths(rules, 0, 3, 5)) as fn(&mut Rules),
        |rules| set_lengths(rules, 4, 3, 5),
        |rules| set_lengths(rules, 2, 6, 5),
        |rules| set_lengths(rules, 2, 3, 101),
    ] {
        assert!(refused(change).starts_with("lengths.json"));
    }
    // Whatever the seed, every map must fit the other files.
    let too_much = refused(|rules| {
        rules.lengths.as_mut().unwrap().hard.extra_slag = 9;
    });
    assert!(
        too_much.starts_with("lengths.json: hard: falls.json: the total slag in fall 3"),
        "{too_much}"
    );
}

#[test]
fn a_hard_map_adds_more_zones_and_more_slag_with_every_fall() {
    let rules = rules_with_lengths();
    for (seed, falls) in one_of_each(&rules) {
        let more = if falls == HARD { 2 } else { 1 };
        let mut sim = sim_with(seed, rules.clone());
        for fall in 1..=falls {
            run(&mut sim, WARNING_AT + 10);
            let zones = sim.snapshot().zones;
            assert_eq!(zones.len() as u32, 4 + more * (fall - 1));
            let slag: u32 = zones.iter().map(|zone| zone.likely_size).sum();
            assert_eq!(slag, 8 + 2 * more * (fall - 1));
            run(&mut sim, CYCLE - WARNING_AT - 10);
        }
    }
}

/// `slag` is how much more on a short, a normal and a hard map.
fn with_heavy_falls(last_falls: u32, slag: [u32; 3]) -> Rules {
    let [short, normal, hard] = slag;
    let mut rules = rules_with_lengths();
    rules.lengths.as_mut().unwrap().heavy_falls = Some(HeavyFallRules {
        last_falls,
        extra_slag: HeavySizes {
            short,
            normal,
            hard,
        },
    });
    rules
}

/// The sizes of each fall of the run, added up.
fn slag_of_run(sim: &mut Sim) -> Vec<u32> {
    let mut falls = Vec::new();
    while sim.outcome().is_none() {
        run(sim, WARNING_AT + 10);
        falls.push(sim.snapshot().zones.iter().map(|one| one.likely_size).sum());
        run(sim, CYCLE - WARNING_AT - 10);
    }
    falls
}

#[test]
fn the_last_falls_are_as_heavy_as_the_file_says_for_each_length() {
    let rules = with_heavy_falls(2, [0, 3, 4]);
    for ((seed, _), (slag, heavy_from)) in one_of_each(&rules).into_iter().zip([
        (vec![8, 10], None),
        (vec![8, 13, 15], Some(2)),
        (vec![8, 12, 16, 24, 28], Some(4)),
    ]) {
        let told = rules.run_length(seed).unwrap();
        assert_eq!(told.heavy_from, heavy_from);
        let mut sim = sim_with(seed, rules.clone());
        assert_eq!(sim.snapshot().length, Some(told));
        assert_eq!(slag_of_run(&mut sim), slag);
    }
}

#[test]
fn heavy_falls_bring_no_more_than_their_zones_can_hold() {
    let rules = with_heavy_falls(2, [0, 0, 10_000]);
    let (seed, _) = one_of_each(&rules)[2];
    let slag = slag_of_run(&mut sim_with(seed, rules));
    assert_eq!(slag, [8, 12, 16, 3 * 10, 3 * 12]);
}

#[test]
fn a_run_with_heavy_falls_goes_on_from_its_save() {
    let rules = with_heavy_falls(2, [0, 3, 4]);
    let mut other = rules.clone();
    other.lengths.as_mut().unwrap().heavy_falls = None;
    for (seed, falls) in one_of_each(&rules) {
        let mut sim = sim_with(seed, rules.clone());
        run(&mut sim, CYCLE + 10);
        let (mut loaded, _) = Sim::load(&sim.save("test", Land::Flat)).unwrap();
        assert_eq!(loaded, sim);
        assert!(loaded.plays_by(&rules) && !loaded.plays_by(&other));
        assert_eq!(end_of(&mut loaded), (falls, Outcome::Survived));
    }
}

#[test]
fn heavy_falls_ship_switched_off_and_nothing_tells_of_them() {
    let rules = crate::shipped::shipped_rules();
    assert_eq!(rules.lengths.as_ref().unwrap().heavy_falls, None);
    for seed in 0..20 {
        let told = serde_json::to_value(rules.run_length(seed)).unwrap();
        assert!(told.get("heavy_from").is_none());
    }
}

/// As the design has them: falls 6 to 8 of 8 and 10 to 12 of 12, and none of 5.
#[test]
fn the_heavy_falls_in_the_file_are_the_last_three_of_maps_with_eight_or_twelve() {
    let rules = Rules::from_files(|name| {
        let text = crate::shipped::shipped_content(name);
        match name {
            "lengths" => text.replace("\"on\": false", "\"on\": true"),
            _ => text,
        }
    })
    .unwrap();
    for seed in 0..20 {
        let told = rules.run_length(seed).unwrap();
        let from = [(5, None), (8, Some(6)), (12, Some(10))];
        assert!(from.contains(&(told.falls, told.heavy_from)), "{told:?}");
    }
}

#[test]
fn heavy_falls_out_of_range_are_refused() {
    for (last_falls, slag, named) in [
        (0, [0, 1, 1], "last_falls for short"),
        (101, [0, 0, 0], "last_falls for short"),
        (3, [1, 1, 1], "last_falls for short"),
        (4, [0, 1, 1], "last_falls for normal"),
        (6, [0, 0, 1], "last_falls for hard"),
        (2, [10_001, 1, 1], "extra_slag for short"),
        (2, [0, 1, 10_001], "extra_slag for hard"),
    ] {
        let rules = with_heavy_falls(last_falls, slag);
        let error = Sim::new(1, rules, Region::flat()).unwrap_err();
        assert!(
            error.starts_with("lengths.json: ") && error.contains(named),
            "{error}"
        );
    }
}

/// The audit usually counts falls 4 and 5. Its prize needs a fall after them.
#[test]
fn the_audit_comes_earlier_on_a_map_that_would_end_too_soon_for_it() {
    for (falls, first) in [(3, None), (5, Some(3)), (6, Some(4)), (8, Some(4))] {
        let mut rules = rules();
        set_lengths(&mut rules, falls, falls, falls);
        rules.pad.damage_per_size = 0;
        let audit = serde_json::json!({"audit": {"fall": 4, "falls": 2, "stake_metal": 1}});
        rules.questions = Some(serde_json::from_value::<QuestionRules>(audit).unwrap());
        if falls == 3 {
            assert!(
                Sim::new(1, rules, Region::flat()).is_err(),
                "no fall is early enough"
            );
            continue;
        }
        let mut sim = sim_with(1, rules);
        let asked = |event: &Event| {
            matches!(
                event.kind,
                EventKind::Questions(QuestionEvent::QuestionAsked {
                    question: Question::Audit,
                    ..
                })
            )
        };
        while !sim.advance().iter().any(asked) {
            assert_eq!(sim.outcome(), None, "it was never offered in {falls} falls");
        }
        assert_eq!(Some(sim.snapshot().fall), first);
    }
}

/// Waves ask how long the run is, and the largest one belongs to its last fall.
#[test]
fn the_wave_of_the_last_stand_comes_with_the_last_fall_of_each_map() {
    let mut rules = rules_with_lengths();
    let waves = crate::fall_loop::content("waves").replacen("\"on\": false,", "", 1);
    rules.waves = Some(serde_json::from_str(&waves).unwrap());
    rules.pad.health = 10_000;
    for (seed, falls) in one_of_each(&rules) {
        let mut sim = Sim::new(seed, rules.clone(), Region::flat()).unwrap();
        let mut last = BTreeSet::new();
        while sim.outcome().is_none() {
            run(&mut sim, 10);
            let waves = sim.snapshot().waves.unwrap();
            let told = waves.coming.iter().chain(&waves.here);
            last.extend(told.filter(|wave| wave.last_stand).map(|wave| wave.fall));
        }
        assert_eq!(last, BTreeSet::from([falls]));
        assert_eq!(sim.outcome(), Some(Outcome::Survived));
    }
}
