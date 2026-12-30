use serde_json::Value;
use slagfall_planet::Region;

use super::{Land, LoadError, with_header};
use crate::random::Random;
use crate::stages::{StageOrder, StageRules};
use crate::{
    BeaconOrder, BuildingOrder, Command, MAP_SIZE, Order, Phase, Question, QuestionOrder,
    RECORDINGS, Replay, Sim,
};

const BUILD: &str = "test";

fn load(text: &str) -> Result<Sim, LoadError> {
    Sim::load(text).map(|(sim, land)| {
        assert_eq!(land, land_of(&sim));
        sim
    })
}

fn land_of(sim: &Sim) -> Land {
    if *sim.region() == Region::flat() {
        Land::Flat
    } else {
        Land::Generated
    }
}

fn reload(sim: &Sim) -> Sim {
    load(&sim.save(BUILD, land_of(sim))).unwrap_or_else(|why| panic!("step {}: {why}", sim.step()))
}

fn recordings() -> impl Iterator<Item = Replay> {
    RECORDINGS
        .map(|(_, text)| Replay::from_json(text).unwrap())
        .into_iter()
}

fn start() -> Sim {
    recordings().next().unwrap().start().unwrap()
}

/// Between them, the recordings have every kind of order and event. Saving before each order and
/// each step, and going on from the copy, must change nothing up to the end.
#[test]
fn a_run_reloaded_at_every_step_is_the_same_run() {
    for replay in recordings() {
        let mut original = Vec::new();
        replay
            .watch(|sim, events| original.push((sim.checksum(), events.to_vec())))
            .unwrap();
        let mut original = original.into_iter();
        let mut same = |sim: &Sim, events| {
            assert_eq!(Some((sim.checksum(), events)), original.next());
        };

        let mut sim = replay.start().unwrap();
        same(&sim, Vec::new());
        let mut commands = replay.commands.iter().peekable();
        loop {
            while let Some(command) = commands.next_if(|command| command.step == sim.step()) {
                sim = reload(&sim);
                let events = sim.command(command);
                same(&sim, events);
            }
            if sim.step() == replay.steps || sim.outcome().is_some() {
                break;
            }
            sim = reload(&sim);
            let events = sim.advance();
            same(&sim, events);
        }
        assert_eq!(reload(&sim), sim);
        assert_eq!(original.next(), None);
    }
}

#[test]
fn damage_is_noticed_wherever_it_is_cut_or_changed() {
    let text = start().save(BUILD, Land::Flat);
    let damaged = |text: &str| matches!(load(text), Err(LoadError::Damaged(_)));
    for end in 0..text.len() {
        assert!(damaged(&text[..end]), "cut at {end}");
    }
    let changed = text.replace("\"step\":0", "\"step\":1");
    assert_ne!(changed, text);
    assert!(damaged(&changed));
    assert!(damaged(&text.replace("slagfall-save", "other")));
}

#[test]
fn other_versions_and_land_are_told_apart_from_damage() {
    let sim = start();
    let text = sim.save(BUILD, Land::Flat);
    let other = |result| matches!(result, Err(LoadError::OtherVersion(_)));
    assert_eq!(
        load(&text.replace("\"build\":\"test\"", "\"build\":\"older\"")),
        Ok(start())
    );

    let mut elsewhere = body(&sim);
    elsewhere["core"]["state"]["land"] = "generated".into();
    assert!(other(
        load(&with_header(&elsewhere.to_string(), BUILD)).map(|_| ())
    ));

    let mut newer = body(&sim);
    newer["crews"]["version"] = 99.into();
    assert!(other(
        load(&with_header(&newer.to_string(), BUILD)).map(|_| ())
    ));

    let mut before = body(&sim);
    before.as_object_mut().unwrap().remove("crews");
    assert!(other(
        load(&with_header(&before.to_string(), BUILD)).map(|_| ())
    ));

    let mut unknown = body(&sim);
    unknown["trains"] = unknown["crews"].clone();
    assert!(other(
        load(&with_header(&unknown.to_string(), BUILD)).map(|_| ())
    ));
}

/// One wrong number of the clock at a time, because random edits seldom find these.
#[test]
fn a_clock_that_cannot_be_is_refused() {
    let Replay { mut rules, .. } = recordings().next().unwrap();
    // A calm after a hard fall is longer than everything before it, but no fall here is hard.
    rules.phases.hard_fall_seconds = 3600;
    rules.pad.damage_per_size = 0;
    rules.crews.damage_per_size = 0;
    rules.shields.damage_per_size = 0;
    let mut sim = Sim::new(1, rules, Region::flat()).unwrap();
    let refused = |save: &Value| load(&with_header(&save.to_string(), BUILD)).is_err();

    // Some way into the calm, so that the step fits it even if the calm is a little off.
    for _ in 0..10 {
        sim.advance();
    }
    let good = body(&sim);
    assert!(!refused(&good));
    for change in [-1, 1] {
        let mut save = good.clone();
        let ends = &mut save["clock"]["state"]["phase_ends"];
        *ends = (ends.as_i64().unwrap() + change).into();
        assert!(refused(&save), "the calm ends {change} steps late");
    }
    let hard = |sim: &Sim| {
        let mut save = body(sim);
        let hard_fall = &mut save["clock"]["state"]["hard_fall"];
        assert_eq!(*hard_fall, false);
        *hard_fall = true.into();
        save
    };
    while sim.clock.phase == Phase::Calm {
        sim.advance();
    }
    assert!(refused(&hard(&sim)), "a hard fall before the first");

    while sim.clock.fall == 1 {
        sim.advance();
    }
    assert!(!refused(&body(&sim)));
    assert!(refused(&hard(&sim)), "a calm that began before the run");
}

#[test]
fn a_crew_on_its_way_to_where_no_way_leads_is_refused() {
    let find = |(name, _): &&(&str, &str)| *name == "walk_around.json";
    let (_, text) = RECORDINGS.iter().find(find).unwrap();
    let replay = Replay::from_json(text).unwrap();
    let mut sim = replay.start().unwrap();
    sim.command(&replay.commands[0]);
    let mut save = body(&sim);
    assert!(load(&with_header(&save.to_string(), BUILD)).is_ok());

    // A ledge that nobody can climb.
    save["crews"]["state"][0]["target"] = serde_json::json!({ "x": 10_112, "y": 9600 });
    let refused = load(&with_header(&save.to_string(), BUILD));
    let why = "the save makes no sense: where a crew is going";
    assert_eq!(refused, Err(LoadError::Damaged(why.into())));
}

#[test]
fn scouting_that_makes_no_sense_is_refused() {
    let recording = recordings()
        .find(|recording| recording.rules.scouting.is_some())
        .unwrap();
    let mut sim = Sim::new(
        recording.seed.cast_unsigned(),
        recording.rules,
        Region::flat(),
    )
    .unwrap();
    while sim.snapshot().zones.is_empty() {
        sim.advance();
    }
    let edited = |change: fn(&mut Vec<Value>, &mut Vec<Value>)| {
        let mut save = body(&sim);
        let state = &mut save["scouting"]["state"];
        let mut rows = state["rows"].as_array().unwrap().clone();
        let mut shown = state["shown_zones"].as_array().unwrap().clone();
        change(&mut rows, &mut shown);
        state["rows"] = rows.into();
        state["shown_zones"] = shown.into();
        load(&with_header(&save.to_string(), BUILD))
    };
    assert!(edited(|_, _| {}).is_ok());
    let refused = |result| matches!(result, Err(LoadError::Damaged(_)));
    assert!(refused(edited(|_, shown| shown.push(shown[0].clone()))));
    assert!(refused(edited(|_, shown| shown.push(99.into()))));
    assert!(refused(edited(|rows, _| drop(rows.pop()))));
    assert!(refused(edited(|rows, _| rows.push(0.into()))));
}

#[test]
fn stages_that_make_no_sense_are_refused() {
    let mut recording = recordings()
        .find(|recording| recording.rules.stages.is_some())
        .unwrap();
    // Without scouting, a region is ready to be secured at once.
    recording.rules.scouting = None;
    recording.rules.stages = Some(StageRules {
        falls_to_call: 3,
        last_fall: 5,
    });
    recording.rules.pad.health = 10_000;
    let mut sim = Sim::new(1, recording.rules, Region::flat()).unwrap();
    let scout = body(&sim);
    sim.advance();
    let secure = body(&sim);
    sim.command(&Command {
        step: sim.step(),
        order: Order::Stages(StageOrder::CallProvingFall),
    });
    while sim.snapshot().phase != Phase::Salvage {
        sim.advance();
    }
    let settle = body(&sim);
    while sim.outcome().is_none() {
        sim.advance();
    }
    let ended = body(&sim);

    let proving = "the proving fall";
    let outcome = "the step or the outcome does not fit the phase";
    for (good, section, field, value, why) in [
        (&scout, "stages", "prove_by", 3.into(), proving),
        (&scout, "stages", "proving_fall", 1.into(), proving),
        (&secure, "stages", "prove_by", Value::Null, proving),
        // There is no fall 6, and fall 1 would have been called by now.
        (&secure, "stages", "prove_by", 6.into(), proving),
        (&secure, "stages", "prove_by", 1.into(), proving),
        // Only the coming fall can be the proving fall.
        (&secure, "stages", "proving_fall", 2.into(), proving),
        (&secure, "stages", "stage", "settle".into(), "the stage"),
        (&settle, "stages", "stage", "secure".into(), "the stage"),
        (&ended, "clock", "outcome", "not_secured".into(), outcome),
    ] {
        assert!(load(&with_header(&good.to_string(), BUILD)).is_ok());
        let mut save = good.clone();
        let state = save[section]["state"].as_object_mut().unwrap();
        assert!(state.contains_key(field), "no {field}");
        state.insert(field.into(), value);
        let refused = load(&with_header(&save.to_string(), BUILD));
        let why = format!("the save makes no sense: {why}");
        assert_eq!(refused, Err(LoadError::Damaged(why)), "{field}");
    }
}

/// Before the stages are checked, the clock must not count up to a fall that only they allow.
#[test]
fn a_fall_that_only_the_stages_in_a_save_allow_is_refused_at_once() {
    let mut recording = recordings()
        .find(|recording| recording.rules.stages.is_some())
        .unwrap();
    recording.rules.scouting = None;
    let mut sim = Sim::new(1, recording.rules, Region::flat()).unwrap();
    sim.advance();
    for field in ["prove_by", "proving_fall"] {
        let mut save = body(&sim);
        save["stages"]["state"][field] = u32::MAX.into();
        save["clock"]["state"]["fall"] = 100_000_000.into();
        let refused = load(&with_header(&save.to_string(), BUILD));
        let why = "the save makes no sense: the fall is not one of this run's";
        assert_eq!(refused, Err(LoadError::Damaged(why.into())));
    }
}

/// Calling the proving fall ends an audit that comes too late to pay, so no save holds both.
#[test]
fn an_audit_that_cannot_pay_is_refused() {
    let mut rules = recordings().find_map(|recording| {
        recording
            .rules
            .questions
            .is_some()
            .then_some(recording.rules)
    });
    let rules = rules.as_mut().unwrap();
    rules.stages = Some(StageRules {
        falls_to_call: 8,
        last_fall: 12,
    });
    let questions = rules.questions.as_mut().unwrap();
    questions.house_vote.fall = 4;
    questions.audit.fall = 2;
    questions.audit.falls = 1;
    questions.audit.stake_metal = 1;
    rules.pad.health = 10_000;
    let mut sim = Sim::new(1, rules.clone(), Region::flat()).unwrap();
    while sim.snapshot().questions.unwrap().open.is_none() {
        sim.advance();
    }
    let open = body(&sim);
    sim.salvage.metal = 1;
    sim.command(&Command {
        step: sim.step(),
        order: Order::Questions(QuestionOrder::AnswerQuestion {
            question: Question::Audit,
            answer: "stake".into(),
        }),
    });
    assert!(sim.snapshot().questions.unwrap().audit.is_some());
    for mut save in [open, body(&sim)] {
        assert!(load(&with_header(&save.to_string(), BUILD)).is_ok());
        save["stages"]["state"]["proving_fall"] = 2.into();
        let refused = load(&with_header(&save.to_string(), BUILD));
        let why = "the save makes no sense: a question";
        assert_eq!(refused, Err(LoadError::Damaged(why.into())));
    }
}

#[test]
fn a_beacon_that_misremembers_what_it_called_is_refused() {
    let mut falling = 0;
    for replay in recordings() {
        replay
            .watch(|sim, _| {
                let mut save = body(sim);
                let called = &mut save["beacon"]["state"]["standing"]["called_size"];
                let Some(size @ 1..) = called.as_u64() else {
                    return;
                };
                *called = (size + 1).into();
                let result = load(&with_header(&save.to_string(), BUILD));
                assert!(matches!(result, Err(LoadError::Damaged(_))));
                falling += 1;
            })
            .unwrap();
    }
    assert!(falling > 0);
}

/// Changes numbers in good saves and gives them a good checksum. Each must be refused or be
/// playable to the end. Overflow panics in tests, so this finds that too.
#[test]
fn an_edited_save_never_causes_a_crash() {
    const EDITS: u32 = 1000;
    let mut saves = Vec::new();
    for replay in recordings() {
        replay
            .watch(|sim, _| {
                if sim.step().is_multiple_of(97) {
                    saves.push(body(sim));
                }
            })
            .unwrap();
    }
    let mut random = Random::for_fall(5, 5);
    let mut accepted = 0;
    for _ in 0..EDITS {
        let mut save = saves[random.below(saves.len() as u32) as usize].clone();
        for _ in 0..=random.below(2) {
            change_a_number(&mut save, &mut random);
        }
        if let Ok(mut sim) = load(&with_header(&save.to_string(), BUILD)) {
            accepted += 1;
            for _ in 0..12_000 {
                play_at_random(&mut sim, &mut random);
            }
            sim.snapshot();
        }
    }
    assert!(accepted > EDITS / 20, "only {accepted} were accepted");
}

/// What a save says of the vote and the audit must fit the moment it was made.
#[test]
fn a_question_that_does_not_fit_the_moment_is_refused() {
    let mut replay = recordings().find(|r| r.rules.questions.is_some()).unwrap();
    // Nothing is hurt, so the run gets through every fall by itself.
    replay.rules.falls.blast_radius_per_size = 0;
    replay.rules.pad.radius = 0;
    replay.rules.falls.count = 6;
    let audit = &mut replay.rules.questions.as_mut().unwrap().audit;
    (audit.fall, audit.falls) = (4, 2);
    let mut sim = Sim::new(1, replay.rules, Region::flat()).unwrap();
    let (vote, audit) = (Some("house_vote"), Some("audit"));
    let walls = Some("walls_first");
    for (fall, phase, open, rule, bet, fits) in [
        (1, Phase::Calm, vote, None, "Nothing", false),
        (1, Phase::Calm, None, walls, "Nothing", false),
        (2, Phase::Calm, vote, None, "Nothing", true),
        (2, Phase::Calm, audit, None, "Nothing", false),
        (2, Phase::Calm, vote, walls, "Nothing", false),
        (2, Phase::Calm, None, walls, "Nothing", true),
        (2, Phase::Calm, None, Some("other"), "Nothing", false),
        (2, Phase::Warning, vote, None, "Nothing", false),
        (3, Phase::Salvage, None, None, "Running", false),
        (4, Phase::Calm, audit, None, "Nothing", true),
        (4, Phase::Calm, audit, None, "Running", false),
        (4, Phase::Calm, None, None, "Running", true),
        (4, Phase::Warning, audit, None, "Nothing", false),
        (4, Phase::Salvage, None, None, "Running", true),
        (4, Phase::Salvage, None, None, "PrizeWaiting", false),
        (5, Phase::Fall, None, None, "Running", true),
        (5, Phase::Fall, None, None, "PrizeWaiting", false),
        (5, Phase::Salvage, None, None, "Running", false),
        (5, Phase::Salvage, None, None, "PrizeWaiting", true),
        (6, Phase::Calm, None, None, "Running", false),
        (6, Phase::Calm, None, None, "PrizeWaiting", true),
    ] {
        while (sim.clock.fall, sim.clock.phase) != (fall, phase) {
            assert_eq!(sim.outcome(), None, "before fall {fall}");
            sim.advance();
        }
        let mut save = body(&sim);
        let state = &mut save["questions"]["state"];
        state["open"] = open.into();
        state["house_rule"] = rule.into();
        state["audit"] = bet.into();
        let result = load(&with_header(&save.to_string(), BUILD));
        let refused = matches!(&result, Err(LoadError::Damaged(why)) if why.contains("a question"));
        let case = format!("fall {fall}, {phase:?}, {open:?}, {rule:?}, {bet}");
        assert_eq!((result.is_ok(), refused), (fits, !fits), "{case}");
    }
}

#[test]
fn a_save_with_impossible_warnings_about_fog_is_refused() {
    let (_, text) = RECORDINGS
        .iter()
        .find(|(name, _)| *name == "weather.json")
        .unwrap();
    let mut clear = None;
    let mut foggy = None;
    Replay::from_json(text)
        .unwrap()
        .watch(|sim, _| {
            if let Some(weather) = sim.snapshot().weather {
                let save = if weather.is_here {
                    &mut foggy
                } else {
                    &mut clear
                };
                save.get_or_insert_with(|| body(sim));
            }
        })
        .unwrap();
    let accepts = |save: &Option<Value>, warned_of: &[u32]| {
        let mut save = save.clone().unwrap();
        save["weather"]["state"]["warned_of"] = warned_of.into();
        match load(&with_header(&save.to_string(), BUILD)) {
            Ok(_) => true,
            Err(LoadError::Damaged(_)) => false,
            Err(why) => panic!("{why}"),
        }
    };
    assert!(accepts(&foggy, &[]) && accepts(&foggy, &[1, 2]));
    assert!(!accepts(&foggy, &[4]), "there is no crew 4");
    assert!(!accepts(&foggy, &[1, 1]) && !accepts(&foggy, &[2, 1]));
    assert!(accepts(&clear, &[]) && !accepts(&clear, &[1]));
}

fn body(sim: &Sim) -> Value {
    let text = sim.save(BUILD, land_of(sim));
    serde_json::from_str(text.split_once('\n').unwrap().1).unwrap()
}

fn change_a_number(save: &mut Value, random: &mut Random) {
    let mut numbers = Vec::new();
    find_numbers(save, &mut numbers);
    let pick = random.below(numbers.len() as u32) as usize;
    let old = numbers[pick].as_i64().unwrap_or(0);
    *numbers[pick] = match random.below(9) {
        0 => 0.into(),
        1 => 1.into(),
        2 => (-1).into(),
        3 => u32::MAX.into(),
        4 => i32::MAX.into(),
        5 => old.wrapping_add(1).into(),
        6 => old.wrapping_sub(1).into(),
        7 => old.wrapping_mul(2).into(),
        _ => random.below(20_000).into(),
    };
}

fn find_numbers<'a>(value: &'a mut Value, found: &mut Vec<&'a mut Value>) {
    match value {
        Value::Number(_) => found.push(value),
        Value::Array(items) => items.iter_mut().for_each(|item| find_numbers(item, found)),
        Value::Object(fields) => fields
            .values_mut()
            .for_each(|field| find_numbers(field, found)),
        _ => {}
    }
}

fn play_at_random(sim: &mut Sim, random: &mut Random) {
    if random.below(20) == 0 {
        let crew = 1 + random.below(3);
        let shield = 1 + random.below(3);
        let pile = 1 + random.below(20);
        let x = random.between(0, MAP_SIZE - 1);
        let y = random.between(0, MAP_SIZE - 1);
        let (question, answer) = [
            (Question::HouseVote, "walls_first"),
            (Question::Audit, "stake"),
        ][random.below(2) as usize];
        let answer = answer.to_owned();
        let building = 1 + random.below(5);
        let kind = ["shed", "long_hall"][random.below(2) as usize].to_owned();
        let order = match random.below(15) {
            0 => Order::MoveCrew { crew, x, y },
            1 => Order::ShelterCrew { crew },
            2 => Order::TreatCrew { crew },
            3 => Order::RepairPad { crew },
            4 => Order::RepairShield { crew, shield },
            5 => Order::BuildShield { x, y },
            6 => Order::MoveShield { shield, x, y },
            7 => Order::Buildings(BuildingOrder::PlaceBuilding { kind, x, y }),
            8 => Order::Buildings(BuildingOrder::RepairBuilding { crew, building }),
            9 => Order::Buildings(BuildingOrder::RemoveBuilding { building }),
            12 => Order::Stages(StageOrder::CallProvingFall),
            10 => Order::Beacon(BeaconOrder::PlaceBeacon { x, y }),
            11 => Order::Questions(QuestionOrder::AnswerQuestion { question, answer }),
            _ => Order::Gather { crew, pile },
        };
        let step = sim.step();
        sim.command(&Command { step, order });
    }
    sim.advance();
}
