use serde_json::Value;
use slagfall_planet::Region;

use super::{FORMAT, Land, LoadError};
use crate::blueprints::{Blueprint, BlueprintBelt, BlueprintBuilding, BlueprintOrder};
use crate::buildings::Tiles;
use crate::crews::Task;
use crate::falls::Area;
use crate::levels::{LevelOrder, Specialist};
use crate::paths::centre_of;
use crate::point::Point;
use crate::random::Random;
use crate::stages::{StageOrder, StageRules};
use crate::{
    BeaconOrder, BuildingOrder, ChainOrder, ChargeOrder, Command, FetchingOrder, FighterOrder,
    GunOrder, HiringOrder, HiveOrder, LossOrder, MAP_SIZE, MachineOrder, MenderJob, MenderOrder,
    MineOrder, Order, Pay, Phase, Question, QuestionOrder, RECORDINGS, RamOrder, Replay, RoadOrder,
    Rules, Sim, SupplyCommand, SupplyReward, TaskKind, Training, TrainingOrder, TruckOrder,
    UpgradeOrder, WallOrder,
};

const BUILD: &str = "test";

fn with_header(body: &str, build: &str) -> String {
    super::with_header(FORMAT, super::VERSION, body, build)
}

/// The version of each file of rules is the one that the save of a run gives its section.
#[test]
fn every_file_of_rules_has_the_version_of_its_section() {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../game/data");
    // A region holds one of these two, never both.
    for off in ["hive", "machines"] {
        let rules = Rules::from_files(|name| {
            let text = std::fs::read_to_string(format!("{folder}/{name}.json")).unwrap();
            let mut file: Value = serde_json::from_str(&text).unwrap();
            if let Some(on) = file.get_mut("on") {
                *on = (name != off).into();
            }
            if name == "crews" {
                // Roads need it.
                file["walk_around"] = true.into();
            }
            if name == "enemies" {
                // Lobbers need it.
                file["lobber"]["on"] = true.into();
            }
            if name == "falls" {
                // Masts need it.
                file["rough"]["on"] = true.into();
            }
            file.to_string()
        });
        let sim = Sim::new(1, rules.unwrap(), Region::flat()).unwrap();
        let save = body(&sim);
        for name in Rules::FILES.into_iter().filter(|&name| name != off) {
            // The one feature that is not called like its file.
            let section = if name == "phases" { "clock" } else { name };
            let version = &save[section]["version"];
            assert_eq!(*version, Value::from(super::version_of(name)), "{name}");
        }
    }
}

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
fn a_part_belongs_to_one_crew_or_shield_that_exists() {
    let mut saved = None;
    for replay in recordings() {
        replay
            .watch(|sim, _| {
                let fitted = sim.snapshot().upgrades.map_or(0, |all| all.fitted.len());
                if saved.is_none() && fitted == 2 {
                    saved = Some(body(sim));
                }
            })
            .unwrap();
    }
    let saved = saved.expect("a recording fits two parts");
    let with = |edit: fn(&mut Value)| {
        let mut save = saved.clone();
        edit(&mut save["upgrades"]["state"]["fitted"]);
        load(&with_header(&save.to_string(), BUILD))
    };
    assert!(with(|_| {}).is_ok());
    let edits: [fn(&mut Value); 3] = [
        |fitted| fitted[0]["id"] = 99.into(),
        |fitted| fitted[1]["id"] = 99.into(),
        |fitted| fitted[1] = fitted[0].clone(),
    ];
    for edit in edits {
        let why = with(edit).err();
        assert!(matches!(why, Some(LoadError::Damaged(_))), "{why:?}");
    }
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
    let with_stops = |stops: &[(u32, Value)]| {
        let mut save = body(&sim);
        let state = &mut save["scouting"]["state"];
        let stop = |(crew, zone): &(u32, Value)| serde_json::json!({"crew": crew, "zone": zone});
        state["stops"] = stops.iter().map(stop).collect();
        load(&with_header(&save.to_string(), BUILD))
    };
    let zone = body(&sim)["scouting"]["state"]["shown_zones"][0].clone();
    assert!(with_stops(&[(1, zone.clone()), (2, zone.clone())]).is_ok());
    assert!(refused(with_stops(&[(99, zone.clone())])));
    assert!(refused(with_stops(&[(1, 99.into())])));
    assert!(refused(with_stops(&[(1, zone.clone()), (1, zone)])));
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
        waves_to_call: 0,
        player_calls: true,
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
        waves_to_call: 0,
        player_calls: true,
    });
    let questions = rules.questions.as_mut().unwrap();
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

#[test]
fn walls_that_cannot_be_are_refused() {
    let replay = recordings().find(|r| r.rules.walls.is_some()).unwrap();
    let most = replay.rules.walls.as_ref().unwrap().health;
    let sim = Sim::new(1, replay.rules, Region::flat()).unwrap();
    let accepts = |change: &dyn Fn(&mut Value)| {
        let mut save = body(&sim);
        change(&mut save["walls"]["state"]);
        match load(&with_header(&save.to_string(), BUILD)) {
            Ok(_) => true,
            Err(LoadError::Damaged(_)) => false,
            Err(why) => panic!("{why}"),
        }
    };
    assert!(accepts(&|walls| walls["health"][7] = most.into()));
    assert!(!accepts(&|walls| walls["health"][7] = (most + 1).into()));
    assert!(accepts(&|walls| walls["leans_to"] = 7.into()));
    assert!(!accepts(&|walls| walls["leans_to"] = 8.into()));
    assert!(!accepts(&|walls| *walls = Value::Null));
    // No wave is here to wait for.
    assert!(!accepts(&|walls| {
        walls["health"][7] = most.into();
        walls["to_crumble"][7] = 1.into();
    }));
}

#[test]
fn walls_that_wait_for_a_wave_lose_no_more_than_they_have() {
    let replay = recordings().find(|r| r.rules.walls.is_some() && r.rules.waves.is_some());
    let mut save = None;
    let waits = |sim: &Sim| sim.walls.as_ref().unwrap().to_crumble[5] > 0;
    replay
        .unwrap()
        .watch(|sim, _| {
            if save.is_none() && waits(sim) {
                save = Some(body(sim));
            }
        })
        .unwrap();
    let save = save.expect("a wall waits in that run");
    let loads = |less: u32| {
        let mut save = save.clone();
        save["walls"]["state"]["to_crumble"][5] = less.into();
        load(&with_header(&save.to_string(), BUILD)).is_ok()
    };
    assert!(loads(40));
    assert!(!loads(41));
}

/// The run of `chains.json` when a drill, a workshop and the belt between them stand.
fn with_a_belt(change: impl Fn(&mut Rules)) -> Value {
    let mut replay = recordings().find(|r| r.rules.chains.is_some()).unwrap();
    change(&mut replay.rules);
    let mut save = None;
    replay
        .watch(|sim, _| {
            let laid = sim
                .snapshot()
                .chains
                .is_some_and(|all| !all.belts.is_empty());
            if laid && save.is_none() {
                save = Some(body(sim));
            }
        })
        .unwrap();
    save.expect("the recording lays a belt")
}

/// The checks of slag and of chains ask for the numbers of a part before that of upgrades looks
/// whether it exists.
#[test]
fn a_part_that_does_not_exist_is_refused() {
    let save = with_a_belt(|rules| {
        rules.upgrades = recordings().find_map(|r| r.rules.upgrades);
        rules.beacon = recordings().find_map(|r| r.rules.beacon);
    });
    assert!(load(&with_header(&save.to_string(), BUILD)).is_ok());
    for (on, id) in [("beacon", 0), ("building", 1), ("building", 2)] {
        let mut save = save.clone();
        let fitted = serde_json::json!({"on": on, "id": id, "part": 99});
        save["upgrades"]["state"]["fitted"] = Value::Array(vec![fitted]);
        let why = "the save makes no sense: an upgrade";
        let refused = load(&with_header(&save.to_string(), BUILD)).map(|_| ());
        assert_eq!(refused, Err(LoadError::Damaged(why.into())), "{on} {id}");
    }
}

#[test]
fn chains_on_land_that_is_not_all_there_are_refused() {
    let scouting = recordings().find_map(|r| r.rules.scouting);
    let mut save = with_a_belt(|rules| {
        rules.scouting = scouting.clone();
        rules.scouting.as_mut().unwrap().pad_sight = 64;
    });
    assert!(load(&with_header(&save.to_string(), BUILD)).is_ok());
    save["scouting"]["state"]["rows"] = Value::Array(Vec::new());
    let why = "the save makes no sense: the seen ground";
    let refused = load(&with_header(&save.to_string(), BUILD)).map(|_| ());
    assert_eq!(refused, Err(LoadError::Damaged(why.into())));
}

/// Drills may stand on any slope, but not off the map.
#[test]
fn a_drill_off_the_map_is_refused() {
    let save = with_a_belt(|_| {});
    for place in [i32::MAX, i32::MIN, 1 << 24, -1, 63, 64] {
        for side in ["x", "y"] {
            let mut save = save.clone();
            let drill = &mut save["buildings"]["state"]["placed"][0];
            assert_eq!(drill["tiles"]["width"], 2);
            drill["tiles"][side] = Value::from(place);
            let why = "the save makes no sense: where a building stands";
            let refused = load(&with_header(&save.to_string(), BUILD)).map(|_| ());
            assert_eq!(
                refused,
                Err(LoadError::Damaged(why.into())),
                "{side} {place}"
            );
        }
    }
}

/// Each change makes a good save say something about splits that no run can.
#[test]
fn impossible_splits_are_refused() {
    let replay = recordings().find(|r| r.rules.splits.is_some()).unwrap();
    let mut good = None;
    replay
        .watch(|sim, _| {
            let belts = sim.snapshot().chains.map_or(0, |all| all.belts.len());
            // Once both are finished, so that a cut is the only thing that stops one.
            if belts == 2 && sim.step() == 300 {
                good = Some(body(sim));
            }
        })
        .unwrap();
    let good = good.expect("the recording splits a belt");
    let why = |change: &dyn Fn(&mut Value)| {
        let mut save = good.clone();
        change(&mut save);
        match load(&with_header(&save.to_string(), BUILD)) {
            Ok(_) => String::new(),
            Err(LoadError::Damaged(why)) => why,
            Err(other) => panic!("{other:?}"),
        }
    };
    assert_eq!(why(&|_| {}), "");
    let split = good["chains"]["state"]["belts"][1]["split"].clone();
    assert_eq!(split["belt"], 1);
    let place = split["place"].as_u64().unwrap();
    let wrong = "the save makes no sense: where a belt splits";
    for (belt, place) in [
        (9, place),
        (1, 0),
        (1, place + 1),
        (1, u64::from(u32::MAX)),
        // It leaves itself.
        (2, 1),
    ] {
        let found = why(&|save| {
            save["chains"]["state"]["belts"][1]["split"] =
                serde_json::json!({"belt": belt, "place": place});
        });
        assert_eq!(found, wrong, "{belt} {place}");
    }
    // Each leaves the other.
    let found = why(&|save| {
        let tiles = save["chains"]["state"]["belts"][1]["line"]["tiles"].clone();
        let belt = &mut save["chains"]["state"]["belts"][0];
        let line = belt["line"]["tiles"].as_array_mut().unwrap();
        line.splice(..place as usize, [tiles[1].clone()]);
        belt["split"] = serde_json::json!({"belt": 2, "place": 1});
        save["chains"]["state"]["belts"][1]["split"]["place"] = 1.into();
    });
    assert_eq!(found, wrong);
    // A cut before the split stops both.
    let found = why(&|save| {
        save["chains"]["state"]["belts"][0]["line"]["cuts"] = serde_json::json!([1]);
        save["chains"]["state"]["flows"]["belts"][0]["cut"] = true.into();
        save["chains"]["state"]["flows"]["belts"][0]["now"] = 0.into();
        // The workshop that it fed has nothing to work with.
        save["chains"]["state"]["flows"]["sites"][2]["work"]["now"] = 0.into();
    });
    assert_eq!(found, "the save makes no sense: which belts are open");
    let found = why(&|save| {
        save.as_object_mut().unwrap().remove("splits");
    });
    assert_eq!(found, "the save makes no sense: belts that split");
}

/// Something in the flows that is nowhere on the map could close a loop with a belt laid later.
#[test]
fn flows_with_more_in_them_than_the_map_are_refused() {
    let save = with_a_belt(|_| {});
    assert!(load(&with_header(&save.to_string(), BUILD)).is_ok());
    for list in ["sites", "belts"] {
        let mut save = save.clone();
        let list = save["chains"]["state"]["flows"][list].as_array_mut();
        let list = list.unwrap();
        let hidden = list.iter().rfind(|one| !one.is_null()).unwrap().clone();
        list.push(hidden);
        let why = "the save makes no sense: what the flows join";
        let refused = load(&with_header(&save.to_string(), BUILD)).map(|_| ());
        assert_eq!(refused, Err(LoadError::Damaged(why.into())));
    }
}

/// A truck is where its driver is, and each crew drives at most one.
#[test]
fn a_save_with_an_impossible_truck_is_refused() {
    let find = |(name, _): &&(&str, &str)| *name == "trucks.json";
    let (_, text) = RECORDINGS.iter().find(find).unwrap();
    let mut driving = None;
    let replay = Replay::from_json(text).unwrap();
    replay
        .watch(|sim, _| {
            let save = body(sim);
            let placed = save["trucks"]["state"]["placed"].as_array().unwrap();
            if placed.iter().any(|truck| !truck["driver"].is_null()) {
                driving.get_or_insert(save);
            }
        })
        .unwrap();
    let good = driving.expect("a crew drives a truck");
    assert!(load(&with_header(&good.to_string(), BUILD)).is_ok());
    let refused_for = |change: &dyn Fn(&mut Vec<Value>, usize), why: &str| {
        let mut save = good.clone();
        let placed = save["trucks"]["state"]["placed"].as_array_mut().unwrap();
        let driven = placed.iter().position(|truck| !truck["driver"].is_null());
        change(placed, driven.unwrap());
        let why = format!("the save makes no sense: {why}");
        let refused = load(&with_header(&save.to_string(), BUILD));
        assert_eq!(refused, Err(LoadError::Damaged(why)));
    };
    refused_for(&|all, one| all[one]["id"] = 9.into(), "a truck");
    refused_for(&|all, one| all[one]["health"] = 0.into(), "a truck");
    refused_for(&|all, one| all[one]["health"] = 10_000.into(), "a truck");
    refused_for(&|all, one| all[one]["driver"] = 9.into(), "a truck");
    refused_for(&|all, one| all[one]["at"]["x"] = (-1).into(), "a truck");
    refused_for(&|all, one| all[one]["at"]["x"] = 1.into(), "a truck");
    let twice = |all: &mut Vec<Value>, one: usize| {
        let mut second = all[one].clone();
        second["id"] = (all.len() + 1).into();
        all.push(second);
    };
    refused_for(&twice, "a truck");
    let crowd = |all: &mut Vec<Value>, one: usize| {
        let mut parked = all[one].clone();
        parked["driver"] = Value::Null;
        for id in all.len() + 1..=10_001 {
            parked["id"] = id.into();
            all.push(parked.clone());
        }
    };
    refused_for(&crowd, "the number of trucks");
}

/// The largest numbers there are must not overflow, neither on loading nor later.
#[test]
fn a_save_with_an_impossible_load_is_refused() {
    let find = |(name, _): &&(&str, &str)| *name == "carry.json";
    let (_, text) = RECORDINGS.iter().find(find).unwrap();
    let replay = Replay::from_json(text).unwrap();
    let (mut early, mut late, mut full) = (None, None, None);
    replay
        .watch(|sim, _| {
            let now = sim.snapshot();
            let holds = |crew: &crate::CrewView| crew.load.as_ref().map(|load| load.metal > 0);
            match holds(&now.crews[0]) {
                None => early.get_or_insert_with(|| body(sim)),
                Some(false) => late.get_or_insert_with(|| body(sim)),
                Some(true) => full.get_or_insert_with(|| body(sim)),
            };
        })
        .unwrap();
    let refused_for = |good: &Value, change: &dyn Fn(&mut Value), why: &str| {
        assert!(load(&with_header(&good.to_string(), BUILD)).is_ok());
        let mut save = good.clone();
        change(&mut save);
        let why = format!("the save makes no sense: {why}");
        let refused = load(&with_header(&save.to_string(), BUILD));
        assert_eq!(refused, Err(LoadError::Damaged(why)));
    };
    let (early, late, full) = (early.unwrap(), late.unwrap(), full.unwrap());
    let holds = |metal: u32, rare_metal: u32| {
        move |save: &mut Value| {
            let first = &mut save["carry"]["state"][0];
            first["metal"] = metal.into();
            first["rare_metal"] = rare_metal.into();
        }
    };
    refused_for(&early, &holds(1, 0), "a load");
    refused_for(&early, &holds(u32::MAX, u32::MAX), "a load");
    refused_for(&late, &holds(u32::MAX, u32::MAX), "a load");
    refused_for(&full, &holds(10_000, 0), "a load");
    let last_pile = |save: &mut Value| {
        save["salvage"]["state"]["last_pile"] = u32::MAX.into();
    };
    refused_for(&late, &last_pile, "the number of piles");
}

/// Roads are found by searching a sorted list, and a crew mends the tile it stands on.
#[test]
fn a_save_with_an_impossible_road_is_refused() {
    let find = |(name, _): &&(&str, &str)| *name == "roads.json";
    let (_, text) = RECORDINGS.iter().find(find).unwrap();
    let mut mending = None;
    let replay = Replay::from_json(text).unwrap();
    replay
        .watch(|sim, _| {
            let mut crews = sim.crews.iter();
            if crews.any(|crew| matches!(crew.task, Task::RepairRoad { .. })) {
                mending.get_or_insert_with(|| body(sim));
            }
        })
        .unwrap();
    let good = mending.expect("a crew mends the road");
    assert!(load(&with_header(&good.to_string(), BUILD)).is_ok());
    let refused_for = |save: Value, why: &str| {
        let why = format!("the save makes no sense: {why}");
        let refused = load(&with_header(&save.to_string(), BUILD));
        assert_eq!(refused, Err(LoadError::Damaged(why)));
    };

    let tiles = |save: &mut Value, change: &dyn Fn(&mut Vec<Value>)| {
        change(save["roads"]["state"]["tiles"].as_array_mut().unwrap());
    };
    let mut save = good.clone();
    tiles(&mut save, &|tiles| tiles.swap(0, 1));
    refused_for(save, "where a road lies");
    let mut save = good.clone();
    tiles(&mut save, &|tiles| {
        tiles.last_mut().unwrap()["tile"] = 4096.into();
    });
    refused_for(save, "where a road lies");

    let mending = |save: &mut Value, tile: usize, moves: bool| {
        for crew in save["crews"]["state"].as_array_mut().unwrap() {
            if crew["task"]["RepairRoad"].is_null() {
                continue;
            }
            crew["task"]["RepairRoad"]["tile"] = tile.into();
            if moves {
                let Point { x, y } = centre_of(tile);
                crew["at"] = serde_json::json!({ "x": x, "y": y });
                crew["target"] = crew["at"].clone();
            }
        }
    };
    // A tile in a corner of the map, which has no road.
    let mut save = good.clone();
    mending(&mut save, 0, true);
    refused_for(save, "a crew");
    // A tile with a road, but not the one that the crew goes to.
    let mut save = good;
    let last = save["roads"]["state"]["tiles"].as_array().unwrap().last();
    let last = last.unwrap()["tile"].as_u64().unwrap() as usize;
    mending(&mut save, last, false);
    refused_for(save, "a crew");
}

#[test]
fn a_save_that_is_wrong_about_masts_is_refused() {
    let replay = recordings().find(|r| r.rules.masts.is_some()).unwrap();
    let mut save = None;
    replay
        .watch(|sim, _| {
            let now = body(sim);
            if save.is_none() && now["masts"]["state"]["shown"][0].is_object() {
                save = Some(now);
            }
        })
        .unwrap();
    let save = save.expect("the mast shows a zone");
    let refused = |save: &Value| load(&with_header(&save.to_string(), BUILD)).map(|_| ());
    assert_eq!(refused(&save), Ok(()));
    let shown = save["masts"]["state"]["shown"][0].clone();
    // Of no fall, beyond the last zone, and twice the same.
    let of = |zone: u32| {
        let mut other = shown.clone();
        other["zone"] = zone.into();
        other
    };
    let mut by_nobody = shown.clone();
    by_nobody["mast"] = 0.into();
    for wrong in [
        vec![of(0)],
        vec![of(99)],
        vec![shown.clone(), shown.clone()],
        vec![by_nobody],
    ] {
        let mut save = save.clone();
        save["masts"]["state"]["shown"] = wrong.into();
        let why = "the save makes no sense: the zones that a mast has shown";
        assert_eq!(refused(&save), Err(LoadError::Damaged(why.into())));
    }

    let damaged = |save: &Value| match refused(save) {
        Err(LoadError::Damaged(why)) => why,
        other => panic!("{other:?}"),
    };
    // On by the rules and off in the run, or the other way around.
    for half in ["rules", "state"] {
        let mut save = save.clone();
        save["masts"][half] = Value::Null;
        assert!(damaged(&save).contains("masts: invalid type: null"));
    }
    // The largest number there is must not crash the check of the masts.
    let mut endless = save.clone();
    endless["falls"]["rules"]["rough"]["exact_seconds"] = u32::MAX.into();
    assert!(damaged(&endless).contains("rough exact_seconds"));
    let mut calm = None;
    replay
        .watch(|sim, _| {
            if calm.is_none() && sim.snapshot().phase == Phase::Calm {
                calm = Some(body(sim));
            }
        })
        .unwrap();
    let mut calm = calm.unwrap();
    assert_eq!(refused(&calm), Ok(()));
    calm["masts"]["state"]["shown"] = vec![shown].into();
    assert!(damaged(&calm).contains("a mast sees slag in a quiet phase"));
}

/// The player would miss the next change if the save were wrong about what they last heard.
#[test]
fn a_save_that_is_wrong_about_power_is_refused() {
    let replay = recordings().find(|r| r.rules.power.is_some()).unwrap();
    let mut seen = [false; 2];
    replay
        .watch(|sim, _| {
            let is_short = sim.snapshot().power.unwrap().is_short;
            if seen[usize::from(is_short)] || sim.outcome().is_some() {
                return;
            }
            seen[usize::from(is_short)] = true;
            let mut save = body(sim);
            assert_eq!(save["power"]["state"]["told_short"], is_short);
            save["power"]["state"]["told_short"] = (!is_short).into();
            let why = "the save makes no sense: the power for shields";
            let refused = load(&with_header(&save.to_string(), BUILD)).map(|_| ());
            assert_eq!(refused, Err(LoadError::Damaged(why.into())));
        })
        .unwrap();
    assert_eq!(seen, [true; 2]);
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

/// The first save of any recording in which `when` holds.
fn save_when(when: impl Fn(&Sim) -> bool) -> Value {
    let mut found = None;
    for replay in recordings() {
        replay
            .watch(|sim, _| {
                if found.is_none() && when(sim) {
                    found = Some(body(sim));
                }
            })
            .unwrap();
    }
    found.expect("no recording gets there")
}

fn is_refused(good: &Value, edit: impl Fn(&mut Value)) -> bool {
    let mut bad = good.clone();
    edit(&mut bad);
    assert_ne!(bad, *good, "the edit changed nothing");
    let result = load(&with_header(&bad.to_string(), BUILD));
    matches!(result, Err(LoadError::Damaged(_)))
}

#[test]
fn impossible_people_are_refused() {
    let good = save_when(|sim| {
        let snapshot = sim.snapshot();
        let mut people = snapshot.people.iter().flatten();
        snapshot.fall == 2 && people.any(|person| person.hurt_worst)
    });
    let people = good["people"]["state"].as_array().unwrap();
    let hurt = |person: &Value| !person["down_in_fall"].is_null();
    let down = people.iter().position(hurt).unwrap();
    // The crews are three each, in order.
    let mate = if down.is_multiple_of(3) {
        down + 1
    } else {
        down - 1
    };
    let edit = |change: &dyn Fn(&mut Value)| {
        is_refused(&good, |save| change(&mut save["people"]["state"]))
    };
    let hits = |falls: &[u32]| -> Value {
        falls
            .iter()
            .map(|fall| serde_json::json!({"type": "hit", "fall": fall}))
            .collect()
    };

    assert!(edit(&|people| people[down]["down_in_fall"] = Value::Null));
    assert!(edit(&|people| people[mate]["down_in_fall"] = 1.into()));
    assert!(edit(&|people| people[down]["down_in_fall"] = 3.into()));
    assert!(edit(&|people| people[mate]["moments"] = hits(&[3])));
    assert!(edit(&|people| people[mate]["moments"] = hits(&[2, 1])));
    assert!(edit(&|people| people[mate]["moments"] = hits(&[1; 11])));
    assert!(edit(
        &|people| people[mate]["moments"] =
            serde_json::json!([{"type": "carried_other", "fall": 1, "crew": 4}])
    ));
    assert!(!edit(&|people| people[mate]["moments"] = hits(&[2])));
}

#[test]
fn impossible_fetching_is_refused() {
    let carries = |sim: &Sim| {
        let crews = sim.snapshot().crews;
        crews.iter().position(|crew| crew.task == TaskKind::Carry)
    };
    let good = save_when(|sim| carries(sim).is_some());
    let crews = good["crews"]["state"].as_array().unwrap();
    let carried = |crew: &Value| crew["task"]["Carry"]["crew"].as_u64();
    let carrier = crews
        .iter()
        .position(|crew| carried(crew).is_some())
        .unwrap();
    let other = carried(&crews[carrier]).unwrap() as usize - 1;

    assert!(is_refused(
        &good,
        |save| save["crews"]["state"][other]["health"] = 1.into()
    ));
    assert!(is_refused(&good, |save| {
        save["crews"]["state"][carrier]["task"]["Carry"]["crew"] = (carrier + 1).into();
    }));
    assert!(is_refused(&good, |save| {
        let x = save["crews"]["state"][other]["at"]["x"].as_i64().unwrap() + 1;
        for place in ["at", "target"] {
            save["crews"]["state"][other][place]["x"] = x.into();
        }
    }));
    let home = |crew: usize| serde_json::json!({"crew": crew + 1, "before_calm": false});
    // It cannot be home and on the way there, nor home and standing.
    for crew in [other, carrier] {
        assert!(is_refused(&good, |save| {
            save["fetching"]["state"]["home"] = serde_json::json!([home(crew)]);
        }));
    }
}

#[test]
fn impossible_charges_are_refused() {
    let fetches = |task| matches!(task, Task::FetchCharge { building: Some(_) });
    let good = save_when(|sim| sim.crews.iter().any(|crew| fetches(crew.task)));
    assert!(load(&with_header(&good.to_string(), BUILD)).is_ok());
    let packs = |save: &mut Value, change: &dyn Fn(&mut Vec<Value>)| {
        change(save["charges"]["state"]["crews"].as_array_mut().unwrap());
    };
    assert!(is_refused(&good, |save| packs(save, &|all| {
        all.pop();
    })));
    for pile in [0, 9999] {
        assert!(is_refused(&good, |save| packs(save, &|all| {
            all[0]["opened"] = pile.into();
        })));
    }
    // Before any crew fetches one, which would need the rules anyway.
    let early = save_when(|sim| sim.rules.charges.is_some());
    for part in ["rules", "state"] {
        assert!(early["charges"][part].is_object());
        assert!(is_refused(&early, |save| save["charges"][part] = Value::Null));
    }
    // On its way to the workshop, and yet it wants a charge from the pad.
    assert!(is_refused(&good, |save| {
        for crew in save["crews"]["state"].as_array_mut().unwrap() {
            if !crew["task"]["FetchCharge"].is_null() {
                crew["task"]["FetchCharge"]["building"] = Value::Null;
            }
        }
    }));
}

#[test]
fn impossible_storehouses_are_refused() {
    let good = save_when(|sim| {
        let stores = sim.store_views().into_iter().flatten();
        let mut stocks = stores.flat_map(|store| store.stocks);
        stocks.any(|stock| stock.count > 0)
    });
    assert!(load(&with_header(&good.to_string(), BUILD)).is_ok());
    assert!(is_refused(&good, |save| save["stores"]["rules"] = Value::Null));
    let stores = |save: &mut Value, change: &dyn Fn(&mut Vec<Value>)| {
        let state = &mut save["chains"]["state"]["stores"];
        change(state.as_array_mut().unwrap());
    };
    // One that is missing, one too many, and one that is the workshop.
    assert!(is_refused(&good, |save| stores(save, &|all| {
        all.pop();
    })));
    assert!(is_refused(&good, |save| stores(save, &|all| {
        all.push(all[0].clone());
    })));
    assert!(is_refused(&good, |save| stores(save, &|all| {
        all[0]["building"] = 2.into();
    })));
    // The goods of another building.
    for flow in 0..3 {
        assert!(is_refused(&good, |save| stores(save, &|all| {
            all[0]["flow"] = flow.into();
        })));
    }
    // More or less room than the rules give it.
    let flow = good["chains"]["state"]["stores"][0]["flow"]
        .as_u64()
        .unwrap() as usize;
    for factor in [1, 3] {
        assert!(is_refused(&good, |save| {
            let site = &mut save["chains"]["state"]["flows"]["sites"][flow];
            let room = &mut site["stocks"][0]["room"];
            *room = (room.as_u64().unwrap() / 2 * factor).into();
        }));
    }
}

#[test]
fn impossible_mines_are_refused() {
    let lies = |sim: &Sim| sim.mines_view().is_some_and(|all| !all.laid.is_empty());
    let good = save_when(|sim| {
        lies(sim) && (sim.crews.iter()).any(|crew| matches!(crew.task, Task::DigUpMine { .. }))
    });
    assert!(load(&with_header(&good.to_string(), BUILD)).is_ok());
    let edits: [fn(&mut Value); 5] = [
        |mines| mines["laid"][0]["id"] = 99.into(),
        |mines| mines["laid"][0]["at"]["x"] = (-1).into(),
        |mines| mines["laid"] = Value::Array(Vec::new()),
        |mines| mines["last_id"] = u32::MAX.into(),
        |mines| {
            let mut second = mines["laid"][0].clone();
            second["id"] = (second["id"].as_u64().unwrap() + 1).into();
            mines["last_id"] = second["id"].clone();
            mines["laid"].as_array_mut().unwrap().push(second);
        },
    ];
    for (index, edit) in edits.iter().enumerate() {
        let refused = is_refused(&good, |save| edit(&mut save["mines"]["state"]));
        assert!(refused, "edit {index}");
    }
    for part in ["rules", "state"] {
        assert!(is_refused(&good, |save| save["mines"][part] = Value::Null));
    }
    // One more than there can be: a crew that buries one counts too.
    let laying = save_when(|sim| sim.crews.iter().any(|crew| crew.task == Task::LayMine));
    assert!(is_refused(&laying, |save| {
        save["mines"]["rules"]["most"] = 1.into();
        save["mines"]["state"] = serde_json::json!({
            "laid": [{"id": 1, "at": {"x": 1, "y": 1}}], "last_id": 1
        });
    }));
}

/// What a save says of the audit must fit the moment it was made.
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
    let audit = Some("audit");
    for (fall, phase, open, bet, fits) in [
        (1, Phase::Calm, audit, "Nothing", false),
        (1, Phase::Calm, None, "Nothing", true),
        (3, Phase::Calm, audit, "Nothing", false),
        (3, Phase::Salvage, None, "Running", false),
        (4, Phase::Calm, audit, "Nothing", true),
        (4, Phase::Calm, audit, "Running", false),
        (4, Phase::Calm, None, "Running", true),
        (4, Phase::Warning, audit, "Nothing", false),
        (4, Phase::Salvage, None, "Running", true),
        (4, Phase::Salvage, None, "PrizeWaiting", false),
        (5, Phase::Fall, None, "Running", true),
        (5, Phase::Fall, None, "PrizeWaiting", false),
        (5, Phase::Salvage, None, "Running", false),
        (5, Phase::Salvage, None, "PrizeWaiting", true),
        (6, Phase::Calm, None, "Running", false),
        (6, Phase::Calm, None, "PrizeWaiting", true),
    ] {
        while (sim.clock.fall, sim.clock.phase) != (fall, phase) {
            assert_eq!(sim.outcome(), None, "before fall {fall}");
            sim.advance();
        }
        let mut save = body(&sim);
        let state = &mut save["questions"]["state"];
        state["open"] = open.into();
        state["audit"] = bet.into();
        let result = load(&with_header(&save.to_string(), BUILD));
        let refused = matches!(&result, Err(LoadError::Damaged(why)) if why.contains("a question"));
        let case = format!("fall {fall}, {phase:?}, {open:?}, {bet}");
        assert_eq!((result.is_ok(), refused), (fits, !fits), "{case}");
    }
}

#[test]
fn a_save_with_impossible_cracked_or_dusted_slag_is_refused() {
    let recording = |wanted: &str| {
        let (_, text) = RECORDINGS.iter().find(|(name, _)| *name == wanted).unwrap();
        Replay::from_json(text).unwrap()
    };
    let accepts = |save: &Value, cracked: &[u32]| {
        let mut save = save.clone();
        save["weather"]["state"]["cracked"] = cracked.into();
        match load(&with_header(&save.to_string(), BUILD)) {
            Ok(_) => true,
            Err(LoadError::Damaged(_)) => false,
            Err(why) => panic!("{why}"),
        }
    };
    let mut seen = None;
    let watched = recording("cold_snap.json").watch(|sim, _| {
        if sim.weather.cracked_piles().len() > 1 {
            seen.get_or_insert_with(|| (body(sim), sim.weather.cracked_piles().to_vec()));
        }
    });
    watched.unwrap();
    let (save, piles) = seen.unwrap();
    assert!(accepts(&save, &piles) && accepts(&save, &piles[..1]) && accepts(&save, &[]));
    assert!(!accepts(&save, &[piles[0], piles[0]]) && !accepts(&save, &[piles[1], piles[0]]));
    assert!(!accepts(&save, &[1]), "pile 1 is no slag");
    assert!(!accepts(&save, &[1_000]), "there is no such pile");

    let mut seen = None;
    let watched = recording("dust_storm.json").watch(|sim, _| {
        if let Some(&pile) = sim.weather.dusted_piles().first() {
            seen.get_or_insert_with(|| (body(sim), pile));
        }
    });
    watched.unwrap();
    let (mut save, pile) = seen.unwrap();
    assert!(
        accepts(&save, &[]) && !accepts(&save, &[pile]),
        "dust is no cold"
    );
    save["weather"]["state"]["dusted"] = [1].into();
    assert!(!accepts(&save, &[]), "pile 1 is no slag");

    // In a run that only has fog, no slag can have cracked.
    let mut last = None;
    let watched = recording("weather.json").watch(|sim, _| {
        if let Some(slag) = sim.salvage.piles.iter().find(|pile| pile.size > 0) {
            last = Some((body(sim), slag.id));
        }
    });
    watched.unwrap();
    let (save, slag) = last.unwrap();
    assert!(accepts(&save, &[]) && !accepts(&save, &[slag]));
}

#[test]
fn a_save_that_tells_a_size_in_a_dust_storm_is_refused() {
    let (_, text) = RECORDINGS
        .iter()
        .find(|(name, _)| *name == "dust_storm.json")
        .unwrap();
    let mut seen = None;
    let watched = Replay::from_json(text).unwrap().watch(|sim, _| {
        if sim.hides_sizes(sim.clock.fall) && !sim.zones.is_empty() {
            seen.get_or_insert_with(|| body(sim));
        }
    });
    watched.unwrap();
    let mut save = seen.unwrap();
    let mut accepts = |size: u32| {
        save["falls"]["state"][0]["likely_size"] = size.into();
        load(&with_header(&save.to_string(), BUILD)).is_ok()
    };
    assert!(accepts(3) && !accepts(2) && !accepts(1));
}

/// The warning of the first fall with a gale, with scouting and beacons.
fn warned_of_a_gale(seed: u64) -> Sim {
    let rules_of = |wanted: &str| {
        let (_, text) = RECORDINGS.iter().find(|(name, _)| *name == wanted).unwrap();
        let sim = Replay::from_json(text).unwrap().start().unwrap();
        sim.rules.clone()
    };
    let mut rules = rules_of("gale.json");
    rules.beacon = rules_of("beacon.json").beacon;
    rules.scouting = rules_of("scouting.json").scouting;
    let mut sim = Sim::new(seed, rules, Region::flat()).unwrap();
    let blows = |sim: &Sim| sim.furthest_downwind(&Area::spot(sim.pad.at)).is_some();
    while !blows(&sim) || sim.clock.phase != Phase::Warning {
        sim.advance();
        assert!(sim.clock.outcome.is_none());
    }
    sim
}

/// Two runs that differ only in how far the wind carries slag look the same until some lands.
#[test]
fn nothing_tells_how_far_a_gale_carries_slag() {
    let mut compared = 0;
    for seed in 0..30 {
        let mut sim = warned_of_a_gale(seed);
        let beacon = sim.zones[0].centre;
        sim.salvage.metal = 100;
        let Point { x, y } = beacon;
        let step = sim.step();
        let order = Order::Beacon(BeaconOrder::PlaceBeacon { x, y });
        sim.command(&Command { step, order });
        let carried = |far: bool| {
            let mut save = body(&sim);
            for (index, zone) in sim.zones.iter().enumerate() {
                let end = sim.furthest_downwind(&sim.known_area(zone)).unwrap();
                let to = if far { end } else { zone.centre };
                let lands_at = &mut save["falls"]["state"][index]["lands_at"];
                *lands_at = serde_json::json!({"x": to.x, "y": to.y});
            }
            load(&with_header(&save.to_string(), BUILD)).unwrap()
        };
        let (mut near, mut far) = (carried(false), carried(true));
        assert_ne!(near.zones[0].lands_at, far.zones[0].lands_at);
        for crew in 1..=3 {
            // They uncover ground on the way.
            let (x, y) = (3_000 * crew as i32, 1_500);
            for sim in [&mut near, &mut far] {
                let step = sim.step();
                let order = Order::MoveCrew { crew, x, y };
                sim.command(&Command { step, order });
            }
        }
        let first = near.zones.iter().map(|zone| zone.lands_on_step).min();
        while near.step() + 1 < first.unwrap() {
            let (one, other) = (near.advance(), far.advance());
            assert_eq!(one, other, "seed {seed}");
            assert_eq!(near.snapshot(), far.snapshot(), "seed {seed}");
            compared += 1;
        }
    }
    assert!(compared > 1_000, "{compared}");
}

#[test]
fn a_called_piece_that_the_gale_did_not_carry_there_is_refused() {
    let mut sim = warned_of_a_gale(1);
    sim.salvage.metal = 100;
    let shown = sim.snapshot().zones[0].clone();
    let step = sim.step();
    let order = Order::Beacon(BeaconOrder::PlaceBeacon {
        x: shown.x,
        y: shown.y,
    });
    sim.command(&Command { step, order });
    while sim.clock.phase == Phase::Warning {
        sim.advance();
    }
    let good = body(&sim);
    let called = sim.zones.iter().position(|zone| sim.is_called(zone.id));
    let called = called.expect("the beacon called nothing");
    assert!(is_refused(&good, |save| {
        let x = &mut save["falls"]["state"][called]["lands_at"]["x"];
        *x = (x.as_i64().unwrap() + 1).into();
    }));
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

#[test]
fn impossible_losses_are_refused() {
    let good = save_when(|sim| sim.snapshot().memorials.is_some_and(|all| !all.is_empty()));
    let death = |key: &'static str, value: u32| {
        is_refused(&good, |save| {
            save["loss"]["state"]["deaths"][0][key] = value.into()
        })
    };
    let person = good["loss"]["state"]["deaths"][0]["person"]
        .as_u64()
        .unwrap() as u32;
    let crew = good["loss"]["state"]["deaths"][0]["crew"].as_u64().unwrap() as u32;
    // Nobody dies in the first fall, or later than now.
    assert!(death("fall", 1) && death("fall", 3));
    assert!(death("person", person + 1));
    assert!(death("crew", crew % 3 + 1));
    for name in ["given_name", "family_name"] {
        assert!(death(name, 0) && death(name, 41), "{name}");
    }
    // Hurt before that death, somebody else could die in the same fall.
    assert!(is_refused(&good, |save| {
        let people = save["people"]["state"].as_array_mut().unwrap();
        let worst = people
            .iter_mut()
            .find(|one| one["crew"] == crew && !one["down_in_fall"].is_null());
        worst.unwrap()["down_in_fall"] = 1.into();
    }));
    let edit =
        |change: &dyn Fn(&mut Value)| is_refused(&good, |save| change(&mut save["loss"]["state"]));
    assert!(edit(&|loss| loss["deaths"][0]["replaced"] = true.into()));
    assert!(edit(&|loss| loss["deaths"] = Value::Array(Vec::new())));
    assert!(edit(&|loss| loss["memorials"] = Value::Array(Vec::new())));
    // Nobody works on one that has no place.
    assert!(edit(&|loss| loss["memorials"][0]["done"] = 1.into()));
    let place = |x: i32, y: i32, width: i32| {
        edit(&|loss| {
            loss["memorials"][0]["tiles"] =
                serde_json::json!({ "x": x, "y": y, "width": width, "depth": width });
        })
    };
    assert!(!place(20, 20, 2));
    assert!(place(20, 20, 3), "too large");
    assert!(place(32, 32, 2), "on the pad");
    assert!(place(63, 20, 2), "off the map");
    let done = |seconds: u32| {
        edit(&|loss| {
            loss["memorials"][0] = serde_json::json!({
                "id": 1, "fall": 2, "done": seconds,
                "tiles": { "x": 20, "y": 20, "width": 2, "depth": 2 },
            });
        })
    };
    assert!(!done(5) && done(6), "too much work");

    // Wild numbers must not overflow, also while a crew is at work there.
    let building = save_when(|sim| {
        let crews = sim.snapshot().crews;
        crews.iter().any(|one| one.task == TaskKind::BuildMemorial)
    });
    for side in ["x", "y", "width", "depth"] {
        for wild in [i32::MAX, i32::MIN] {
            assert!(is_refused(&building, |save| {
                save["loss"]["state"]["memorials"][0]["tiles"][side] = wild.into();
            }));
        }
    }
    assert!(is_refused(&building, |save| {
        save["loss"]["state"]["memorials"][0]["tiles"]["x"] = 20.into();
    }));
}

#[test]
fn a_memorial_on_a_belt_or_a_building_is_refused() {
    let with_loss = recordings().find(|r| r.rules.loss.is_some()).unwrap().rules;
    let save = with_a_belt(|rules| {
        rules.people = with_loss.people.clone();
        rules.loss = with_loss.loss.clone();
        rules.crews.damage_per_size = 0;
        rules.pad.damage_per_size = 0;
        rules.falls.count = 4;
    });
    let mut sim = load(&with_header(&save.to_string(), BUILD)).unwrap();
    while sim.snapshot().fall < 3 {
        assert_eq!(sim.outcome(), None);
        sim.advance();
    }
    let good = body(&sim);
    // Crew 1 lost its first person in fall 2, and crew 2 its first in fall 3.
    let remember_both = |tiles: Tiles, others: Option<Tiles>| {
        is_refused(&good, |save| {
            let people = save["people"]["state"].as_array_mut().unwrap();
            people.retain(|person| person["id"] != 1 && person["id"] != 4);
            let death = |person: u32, crew: u32, fall: u32| {
                serde_json::json!({
                    "person": person, "crew": crew, "fall": fall,
                    "given_name": 1, "family_name": 1, "sent_out": false, "replaced": false,
                })
            };
            save["loss"]["state"] = serde_json::json!({
                "deaths": [death(1, 1, 2), death(4, 2, 3)],
                "memorials": [
                    { "id": 1, "fall": 2, "tiles": tiles, "done": 0 },
                    { "id": 2, "fall": 3, "tiles": others, "done": 0 },
                ],
            });
        })
    };
    let remember = |tiles: Tiles| remember_both(tiles, None);
    let places = || {
        let all = (0..63).flat_map(|y| (0..63).map(move |x| (x, y)));
        all.map(|(x, y)| Tiles {
            x,
            y,
            width: 2,
            depth: 2,
        })
        .filter(|&tiles| sim.could_stand(tiles))
    };
    let built_on = |tiles: &Tiles| sim.something_stands_on(*tiles);
    let belt_on = |tiles: &Tiles| sim.belt_lies_on(*tiles);
    let only_belt = places().find(|tiles| belt_on(tiles) && !built_on(tiles));
    let only_building = places().find(|tiles| built_on(tiles) && !belt_on(tiles));
    let free = places().find(|tiles| !built_on(tiles) && !belt_on(tiles));
    assert!(!remember(free.unwrap()));
    let mut free = places().filter(|tiles| !built_on(tiles) && !belt_on(tiles));
    let first = free.next().unwrap();
    let apart = free.find(|tiles| !tiles.overlaps(first)).unwrap();
    assert!(!remember_both(first, Some(apart)));
    assert!(remember_both(first, Some(first)), "both on the same tiles");
    assert!(remember(only_belt.unwrap()));
    assert!(remember(only_building.unwrap()));
}

#[test]
fn questions_without_their_rules_or_the_other_way_round_are_refused() {
    let replay = recordings().find(|r| r.rules.questions.is_some()).unwrap();
    let sim = Sim::new(1, replay.rules, Region::flat()).unwrap();
    for part in ["rules", "state"] {
        let mut save = body(&sim);
        assert!(save["questions"][part].is_object());
        save["questions"][part] = Value::Null;
        let result = load(&with_header(&save.to_string(), BUILD));
        assert!(
            matches!(&result, Err(LoadError::Damaged(why)) if why.contains("the other way round")),
            "without {part}"
        );
    }
}

#[test]
fn impossible_hiring_is_refused() {
    let good = save_when(|sim| sim.snapshot().crews.len() == 5);
    let edit = |change: &dyn Fn(&mut Value)| {
        is_refused(&good, |save| change(&mut save["hiring"]["state"]))
    };
    assert!(!edit(&|hiring| hiring["rations"] = 7.into()));
    assert!(edit(&|hiring| hiring["crews"] = Value::Array(Vec::new())));
    // Only the crews after the first three can be hired, and each only once.
    for crew in [0, 3, 5, 6] {
        assert!(edit(&|hiring| hiring["crews"][0]["crew"] = crew.into()));
    }
    // The last can only break the limit, not the order.
    assert!(edit(&|hiring| hiring["crews"][1]["crew"] = 6.into()));
    // It has not seen that many calms.
    let fall = good["clock"]["state"]["fall"].clone();
    assert!(edit(
        &|hiring| hiring["crews"][0]["calms_without"] = fall.clone()
    ));
    // More than a second of work in a second, or work that began or ends too late.
    let step = good["clock"]["state"]["step"].as_u64().unwrap();
    let done = |arrived: u64, seconds: u32, until: u64| {
        edit(&|hiring| {
            hiring["crews"][0]["done"] = serde_json::json!({
                "arrived_on_step": arrived, "seconds": seconds, "until_step": until
            });
        })
    };
    assert!(!done(step - 20, 2, step));
    assert!(done(step - 20, 3, step));
    assert!(done(step + 1, 0, step + 1));
    assert!(done(step, 0, step - 1));
    assert!(done(step, 1, step + 1_000));
    // Time in which no second ended.
    assert!(done(step - 5, 0, step + 1));
}

#[test]
fn impossible_levels_are_refused() {
    let good = save_when(|sim| sim.snapshot().levels.is_some() && sim.snapshot().crews.len() == 6);
    let edit = |change: &dyn Fn(&mut Value)| {
        is_refused(&good, |save| change(&mut save["levels"]["state"]))
    };
    assert!(!edit(
        &|levels| levels["crews"][0]["specialist"] = "gatherer".into()
    ));
    assert!(edit(&|levels| levels["crews"] = Value::Array(Vec::new())));
    // One of the start, a hired one, one that came with the other level, and one that is not there.
    for crew in [3, 5, 6, 7] {
        assert!(edit(&|levels| levels["crews"][0]["crew"] = crew.into()));
    }
    assert!(edit(&|levels| levels["crews"][1]["crew"] = 7.into()));
    // More levels than there are.
    assert!(is_refused(&good, |save| {
        save["levels"]["rules"]["prices"]
            .as_array_mut()
            .unwrap()
            .pop();
    }));
}

fn body(sim: &Sim) -> Value {
    let text = sim.save(BUILD, land_of(sim));
    serde_json::from_str(text.split_once('\n').unwrap().1).unwrap()
}

pub(crate) fn change_a_number(save: &mut Value, random: &mut Random) {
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
        let crew = 1 + random.below(sim.crews.len() as u32);
        let shield = 1 + random.below(3);
        let pile = 1 + random.below(20);
        let x = random.between(0, MAP_SIZE - 1);
        let y = random.between(0, MAP_SIZE - 1);
        let question = Question::Audit;
        let answer = "stake".to_owned();
        let building = 1 + random.below(5);
        let truck = 1 + random.below(3);
        let upgrade = [
            "tuned_dome",
            "wide_dome",
            "braced_dome",
            "padded_suit",
            "runner_frame",
            "plated_suit",
            "hot_cutter",
        ][random.below(7) as usize]
            .to_owned();
        let site = 1 + random.below(12);
        let kinds = [
            "shed",
            "long_hall",
            "sulphur_drill",
            "powder_workshop",
            "power_generator",
            "ground_gun",
            "mortar",
            "watch_mast",
        ];
        let kind = kinds[random.below(8) as usize].to_owned();
        let belt = 1 + random.below(3);
        let to = 1 + random.below(5);
        let lay = ChainOrder::LayBelt {
            from: building,
            to: (random.below(2) == 0).then_some(to),
            bend_x: None,
            bend_y: None,
        };
        // Most runs are over soon, so those with blueprints try them often.
        let pick = if sim.rules.blueprints.is_some() && random.below(3) == 0 {
            30
        } else if sim.rules.splits.is_some() && random.below(3) == 0 {
            53 + random.below(2)
        } else if sim.rules.supply_orders.is_some() && random.below(3) == 0 {
            55 + random.below(3)
        } else if sim.rules.rams.is_some() && random.below(16) == 0 {
            58
        } else if sim.rules.trainings.is_some() && random.below(16) == 0 {
            59
        } else {
            random.below(53)
        };
        let order = match pick {
            0 => Order::MoveCrew { crew, x, y },
            1 => Order::ShelterCrew { crew },
            2 => Order::TreatCrew { crew },
            3 => Order::RepairPad { crew },
            4 => Order::RepairShield { crew, shield },
            5 => Order::BuildShield { x, y },
            6 => Order::MoveShield { shield, x, y },
            7 => Order::Buildings(BuildingOrder::PlaceBuilding { kind, x, y }),
            8 => Order::Buildings(BuildingOrder::RepairBuilding { crew, building }),
            16 => {
                let (to_x, to_y) = (sim.pad.at.x, sim.pad.at.y);
                Order::Roads(RoadOrder::LayRoad {
                    x,
                    y,
                    to_x,
                    to_y,
                    bend_x: None,
                    bend_y: None,
                })
            }
            17 => {
                let cut = sim
                    .roads_view()
                    .and_then(|roads| roads.cut.first().copied());
                let Point { x, y } = cut.map_or(Point { x, y }, centre_of);
                Order::Roads(RoadOrder::RepairRoad { crew, x, y })
            }
            9 => Order::Buildings(BuildingOrder::RemoveBuilding { building }),
            10 => Order::Fetching(FetchingOrder::FetchCrew {
                crew,
                other: 1 + random.below(3),
            }),
            18 => Order::Questions(QuestionOrder::AnswerQuestion { question, answer }),
            11 | 12 => Order::Chains(lay),
            13 => Order::Chains(ChainOrder::RepairBelt { crew, belt }),
            14 => Order::Chains(ChainOrder::RemoveBelt { belt }),
            15 => Order::Beacon(BeaconOrder::PlaceBeacon { x, y }),
            19 => Order::Machines(MachineOrder::BreakSite { crew, site }),
            20 => Order::Machines(MachineOrder::TurnSite { crew, site }),
            21 | 22 => Order::Upgrades(UpgradeOrder::FitUpgrade { upgrade, id: crew }),
            23 => Order::Stages(StageOrder::CallProvingFall),
            24 => Order::Walls(WallOrder::RaiseWall {
                crew,
                side: random.below(9),
            }),
            25 => Order::Trucks(TruckOrder::BuildTruck {}),
            26 => Order::Trucks(TruckOrder::TakeTruck { crew, truck }),
            27 => Order::Trucks(TruckOrder::LeaveTruck { crew }),
            28 => Order::Trucks(TruckOrder::RepairTruck { crew, truck }),
            29 => Order::Charges(ChargeOrder::FetchCharge {
                crew,
                building: (random.below(2) == 0).then_some(building),
            }),
            30 => {
                let part = |kind: &str, x| BlueprintBuilding {
                    kind: kind.to_owned(),
                    x,
                    y: 0,
                };
                // Either next to the first deposit, or two sheds anywhere.
                let (x, y, parts, belts) = if random.below(2) == 0 {
                    let parts = ["sulphur_drill", "powder_workshop"];
                    let belt = BlueprintBelt {
                        from: 0,
                        to: Some(1),
                    };
                    (sim.pad.at.x + 1536, sim.pad.at.y - 512, parts, vec![belt])
                } else {
                    (x, y, ["shed"; 2], vec![])
                };
                let blueprint = Blueprint {
                    buildings: vec![part(parts[0], 512), part(parts[1], -512)],
                    belts,
                };
                Order::Blueprints(BlueprintOrder::PlaceBlueprint { x, y, blueprint })
            }
            31 => Order::Loss(LossOrder::BuildMemorial {
                crew,
                memorial: 1 + random.below(2),
            }),
            32 => Order::Loss(LossOrder::PlaceMemorial {
                memorial: 1 + random.below(2),
                x,
                y,
            }),
            33 => Order::Hiring(match random.below(4) {
                0 => HiringOrder::BuyRations { amount: 1 },
                1 => HiringOrder::KeepCrewsFed {
                    on: random.below(2) == 0,
                },
                _ => HiringOrder::HireCrew,
            }),
            34 | 35 => Order::Guns(GunOrder::SetUpBuilding { crew, building }),
            36 => Order::Guns(GunOrder::MoveBuilding {
                crew,
                building,
                x,
                y,
            }),
            41 => Order::Guns(GunOrder::SetGunPowder {
                building,
                on: random.below(3) > 0,
            }),
            42 => Order::Levels(LevelOrder::BuyLevel {
                specialist: Specialist::ALL[random.below(2) as usize],
                pay: Pay::Metal,
            }),
            43 => Order::Fighters(FighterOrder::BuyFighter),
            44 => Order::Fighters(FighterOrder::SendFighters {
                fighters: sim.fighter_ids(),
                x,
                y,
            }),
            58 => Order::Rams(RamOrder::BuyRam),
            59 => Order::Trainings(TrainingOrder::MarkEnemy {
                enemy: (random.below(4) > 0).then_some(building),
            }),
            45 => Order::Trainings(TrainingOrder::Train {
                training: Training::ALL[random.below(5) as usize],
                pay: Pay::Metal,
            }),
            46 => Order::Trainings(TrainingOrder::Rally),
            47 => Order::Menders(MenderOrder::BuyMender {
                job: MenderJob::Belts,
            }),
            48 => Order::Menders(MenderOrder::SetMenderJob {
                mender: truck,
                job: [
                    None,
                    Some(MenderJob::Belts),
                    Some(MenderJob::Guns),
                    Some(MenderJob::Walls),
                ][random.below(4) as usize],
            }),
            49 => Order::Menders(MenderOrder::RepairMender {
                crew,
                mender: truck,
            }),
            50 => Order::Mines(MineOrder::LayMine { crew, x, y }),
            51 => Order::Mines(MineOrder::DigUpMine { crew, mine: truck }),
            54 => Order::Chains(ChainOrder::SetBeltFirst {
                belt,
                on: random.below(4) > 0,
            }),
            53 => Order::Chains(ChainOrder::SplitBelt {
                belt,
                x,
                y,
                to: (random.below(4) > 0).then_some(to),
                bend_x: None,
                bend_y: None,
            }),
            52 => Order::Trainings(TrainingOrder::SchoolCrew {
                crew,
                specialist: Specialist::ALL[random.below(2) as usize],
            }),
            55 => Order::Supplies(SupplyCommand::FillSupplyOrder {
                reward: SupplyReward::Metal,
            }),
            56 => Order::Supplies(SupplyCommand::FillSupplyOrder {
                reward: SupplyReward::ReliefCrew,
            }),
            57 => Order::Levels(LevelOrder::BuyLevel {
                specialist: Specialist::Builder,
                pay: Pay::Goods,
            }),
            37 => Order::Hive(HiveOrder::BreakNest { crew, nest: site }),
            38 => Order::Hive(HiveOrder::BreakPods { crew }),
            _ => Order::Gather { crew, pile },
        };
        let step = sim.step();
        sim.command(&Command { step, order });
    }
    sim.advance();
}

/// Each change makes a good save say something about machine sites that no run can.
#[test]
fn a_save_with_impossible_machine_sites_is_refused() {
    let (_, text) = RECORDINGS
        .iter()
        .find(|(name, _)| *name == "machines.json")
        .unwrap();
    let mut good = None;
    Replay::from_json(text)
        .unwrap()
        .watch(|sim, _| {
            let sites = sim.snapshot().sites.unwrap();
            if good.is_none() && sites.iter().any(|site| site.half_turned) {
                good = Some((body(sim), sites));
            }
        })
        .unwrap();
    let (good, sites) = good.expect("a site is half turned in the recording");
    let half = sites.iter().find(|site| site.half_turned).unwrap().id;
    let all = good["machines"]["state"]["sites"].as_array().unwrap();
    let place = |fits: &dyn Fn(&serde_json::Value) -> bool| all.iter().position(fits).unwrap();
    let half = place(&|site| site["id"] == half);
    let unknown = place(&|site| site["found"] == false);
    let fall = good["clock"]["state"]["fall"].as_u64().unwrap();
    let load = |save: &serde_json::Value| load(&with_header(&save.to_string(), BUILD));
    assert!(load(&good).is_ok());

    let site = |index: usize, field: &str, value: serde_json::Value| {
        let mut save = good.clone();
        save["machines"]["state"]["sites"][index][field] = value;
        save
    };
    let mut fewer = good.clone();
    let list = fewer["machines"]["state"]["sites"].as_array_mut();
    list.unwrap().pop();
    let mut blind = good.clone();
    blind["scouting"]["state"]["rows"] = serde_json::json!([]);
    for (what, save) in [
        ("one site is missing", fewer),
        ("no row of seen ground", blind),
        ("another id", site(half, "id", 99.into())),
        ("another kind", site(half, "kind", "other".into())),
        (
            "another place",
            site(half, "at", serde_json::json!({ "x": 1, "y": 1 })),
        ),
        ("too much health", site(half, "health", 101.into())),
        (
            "a visit in fall 0",
            site(half, "visits", serde_json::json!([0])),
        ),
        (
            "a visit still to come",
            site(half, "visits", serde_json::json!([fall + 1])),
        ),
        (
            "two visits in one fall",
            site(half, "visits", serde_json::json!([fall, fall])),
        ),
        (
            "three visits",
            site(half, "visits", serde_json::json!([1, 2, 3])),
        ),
        ("visited but not found", site(half, "found", false.into())),
        (
            "found on unseen ground",
            site(unknown, "found", true.into()),
        ),
    ] {
        assert!(matches!(load(&save), Err(LoadError::Damaged(_))), "{what}");
    }
}

/// Each change makes a good save say something about waves that no run can.
#[test]
fn a_save_with_an_impossible_wave_is_refused() {
    let (_, text) = RECORDINGS
        .iter()
        .find(|(name, _)| *name == "waves.json")
        .unwrap();
    let (mut before, mut here) = (None, None);
    Replay::from_json(text)
        .unwrap()
        .watch(|sim, _| {
            let view = sim.snapshot().waves.unwrap();
            if view.here.is_none() && view.enemies.is_empty() {
                before.get_or_insert_with(|| body(sim));
            }
            let still = view.here.as_ref().is_some_and(|wave| wave.to_come > 0);
            if still && view.enemies.len() == 2 {
                here.get_or_insert_with(|| body(sim));
            }
        })
        .unwrap();
    let before = before.expect("no wave at first");
    let here = here.expect("a wave is on its way in the recording");
    let load = |save: &Value| load(&with_header(&save.to_string(), BUILD));
    assert!(load(&before).is_ok() && load(&here).is_ok());

    let change = |good: &Value, path: &str, value: Value| {
        let mut save = good.clone();
        *save["waves"]["state"].pointer_mut(path).unwrap() = value;
        save
    };
    let last_stand_of = |fall: u32| {
        let save = change(&here, "/here/last_stand", true.into());
        change(&save, "/here/fall", fall.into())
    };
    let state = &here["waves"]["state"];
    let number = |path: &str| state.pointer(path).unwrap().as_u64().unwrap();
    let step = here["clock"]["state"]["step"].as_u64().unwrap();
    let health = here["waves"]["rules"]["marcher"]["health"]
        .as_u64()
        .unwrap();
    for (what, save) in [
        ("sent before any", change(&before, "/last_id", 1.into())),
        (
            "too many sent",
            change(&before, "/last_id", u32::MAX.into()),
        ),
        (
            "enemies without a wave",
            change(&here, "/here", Value::Null),
        ),
        (
            "one more sent than came",
            change(&here, "/last_id", (number("/last_id") + 1).into()),
        ),
        (
            "a fall to come",
            change(&here, "/here/fall", (number("/here/fall") + 1).into()),
        ),
        ("another size", change(&here, "/here/count", 1000.into())),
        (
            "found, but not here",
            change(&here, "/factory_found_in", 1.into()),
        ),
        (
            "ended, but not here",
            change(&here, "/factory_ended_in", 1.into()),
        ),
        (
            "a last stand",
            change(&here, "/here/last_stand", true.into()),
        ),
        ("the last stand of no fall", last_stand_of(0)),
        ("the last stand of a fall far off", last_stand_of(u32::MAX)),
        (
            "too many to come",
            change(&here, "/here/to_come", 1000.into()),
        ),
        (
            "one that came late",
            change(&here, "/here/next_on_step", step.into()),
        ),
        (
            "one that never comes",
            change(&here, "/here/next_on_step", (step + 100_000).into()),
        ),
        (
            "more wrecks than enemies",
            change(&here, "/here/wrecked_by_slag", 1000.into()),
        ),
        ("no health", change(&here, "/enemies/0/health", 0.into())),
        (
            "too much health",
            change(&here, "/enemies/0/health", (health + 1).into()),
        ),
        (
            "beyond the pad",
            change(&here, "/enemies/0/walked", u32::MAX.into()),
        ),
        (
            "the same id twice",
            change(&here, "/enemies/0/id", state["enemies"][1]["id"].clone()),
        ),
        (
            "held up for ever",
            change(&here, "/held_steps", u32::MAX.into()),
        ),
        (
            "waited too long",
            change(&here, "/waited_steps", 1_000_000.into()),
        ),
    ] {
        assert!(matches!(load(&save), Err(LoadError::Damaged(_))), "{what}");
    }
}

/// The same for a wave with other kinds than the marcher.
#[test]
fn a_save_with_impossible_kinds_of_enemies_is_refused() {
    let replay = recordings().find(|r| r.rules.enemies.is_some()).unwrap();
    let mut mixed = None;
    replay
        .watch(|sim, _| {
            let save = body(sim);
            let state = &save["waves"]["state"];
            let other = |enemy: &Value| enemy["kind"] != Value::Null;
            let enemies = state["enemies"].as_array().unwrap();
            if enemies.iter().any(other) && !enemies.iter().all(other) {
                mixed.get_or_insert(save);
            }
        })
        .unwrap();
    let good = mixed.expect("a wave with two kinds is on its way in the recording");
    let load = |save: &Value| load(&with_header(&save.to_string(), BUILD));
    assert!(load(&good).is_ok());
    let enemies = good["waves"]["state"]["enemies"].as_array().unwrap();
    let marcher = enemies.iter().position(|one| one["kind"] == Value::Null);
    let other = enemies.iter().position(|one| one["kind"] != Value::Null);
    let (marcher, other) = (marcher.unwrap(), other.unwrap());
    let kind = enemies[other]["kind"].clone();
    let line_up = &good["waves"]["state"]["here"]["line_up"];
    let all_marchers = vec!["marcher"; line_up.as_array().unwrap().len()];
    for (what, path, value) in [
        (
            "a marcher changed",
            format!("/enemies/{marcher}/kind"),
            kind,
        ),
        (
            "another became a marcher",
            format!("/enemies/{other}/kind"),
            "marcher".into(),
        ),
        (
            "only marchers were sent",
            "/here/line_up".to_owned(),
            all_marchers.into(),
        ),
        (
            "nothing was sent",
            "/here/line_up".to_owned(),
            Vec::<Value>::new().into(),
        ),
    ] {
        let mut save = good.clone();
        let (holder, key) = path.rsplit_once('/').unwrap();
        save["waves"]["state"].pointer_mut(holder).unwrap()[key] = value;
        assert!(matches!(load(&save), Err(LoadError::Damaged(_))), "{what}");
    }
    // The rules themselves, without which no other kind could have come.
    let mut save = good.clone();
    save.as_object_mut().unwrap().remove("enemies");
    assert!(matches!(load(&save), Err(LoadError::Damaged(_))));
}

/// The same for one that climbs a wall.
#[test]
fn a_save_with_an_impossible_climb_is_refused() {
    let climbs = |r: &Replay| r.rules.enemies.as_ref()?.climber.as_ref()?.climb_seconds;
    let replay = recordings().find(|r| climbs(r).is_some()).unwrap();
    let mut on_a_wall = None;
    replay
        .watch(|sim, _| {
            let save = body(sim);
            let enemies = save["waves"]["state"]["enemies"].as_array().unwrap();
            if let Some(place) =
                (enemies.iter()).position(|one| one["on_wall_steps"] != Value::Null)
            {
                on_a_wall.get_or_insert((save, place));
            }
        })
        .unwrap();
    let (good, place) = on_a_wall.expect("one climbs in the recording");
    let load = |save: &Value| load(&with_header(&save.to_string(), BUILD));
    assert!(load(&good).is_ok());
    let marcher = good["waves"]["state"]["enemies"].as_array().unwrap();
    let marcher = (marcher.iter()).position(|one| one["kind"] == Value::Null);
    for (what, enemy, steps) in [
        ("longer than it takes", place, 11),
        ("a marcher climbs", marcher.unwrap(), 1),
    ] {
        let mut save = good.clone();
        save["waves"]["state"]["enemies"][enemy]["on_wall_steps"] = steps.into();
        assert!(matches!(load(&save), Err(LoadError::Damaged(_))), "{what}");
    }
}

/// The same for the powder in them.
#[test]
fn a_save_with_impossible_powder_is_refused() {
    let (_, text) = RECORDINGS
        .iter()
        .find(|(name, _)| *name == "powder.json")
        .unwrap();
    let (mut before, mut loaded) = (None, None);
    Replay::from_json(text)
        .unwrap()
        .watch(|sim, _| {
            let guns = sim.building_ids().count() == 5;
            if guns && !sim.wave_is_on_its_way() && before.is_none() {
                before = Some(body(sim));
            } else if sim.wave_is_on_its_way() && loaded.is_none() {
                loaded = Some(body(sim));
            }
        })
        .unwrap();
    let (before, loaded) = (before.unwrap(), loaded.unwrap());
    let loads = |save: &Value| load(&with_header(&save.to_string(), BUILD)).is_ok();
    assert!(loads(&before) && loads(&loaded));
    let states = loaded["guns"]["state"]["guns"].as_array().unwrap();
    let states: Vec<&str> = states
        .iter()
        .map(|gun| gun["powder"]["load"].as_str().unwrap())
        .collect();
    assert_eq!(states, ["without", "loaded", "unasked"]);
    let with = |save: &Value, change: fn(&mut Value)| {
        let mut save = save.clone();
        change(&mut save["guns"]["state"]["guns"][0]);
        loads(&save)
    };
    assert!(with(&loaded, |gun| gun["powder"]["load"] = "loaded".into()));
    for load in ["loaded", "without"] {
        let mut save = before.clone();
        save["guns"]["state"]["guns"][0]["powder"]["load"] = load.into();
        assert!(!loads(&save), "{load} and no wave is on its way");
    }
    assert!(!with(&before, |gun| gun["powder"] = Value::Null));
    // Powder that is off leaves none in the guns.
    let mut off = before.clone();
    off["guns"]["rules"]["powder"] = Value::Null;
    assert!(!loads(&off));
}

/// Each change makes a good save say something about guns that no run can.
#[test]
fn a_save_with_impossible_guns_is_refused() {
    // Nobody moves a gun in the recording against the hive.
    let moved = |r: &crate::replay::Replay| r.rules.guns.is_some() && r.rules.hive.is_none();
    let replay = recordings().find(moved).unwrap();
    // One save while a crew packs the first gun up, and one while it is on its way with it.
    let (mut packing, mut carrying) = (None, None);
    replay
        .watch(|sim, _| match sim.crews[2].task {
            Task::PackGun { .. } if packing.is_none() => packing = Some(body(sim)),
            Task::CarryGun { .. } if carrying.is_none() => carrying = Some(body(sim)),
            _ => {}
        })
        .unwrap();
    let (packing, carrying) = (packing.unwrap(), carrying.unwrap());
    let loads = |save: &Value| load(&with_header(&save.to_string(), BUILD)).is_ok();
    assert!(loads(&packing) && loads(&carrying));
    let with = |save: &Value, path: &str, value: Value| {
        let mut save = save.clone();
        *save.pointer_mut(path).expect(path) = value;
        loads(&save)
    };
    let setup = replay.rules.guns.as_ref().unwrap().guns[0].setup_seconds;
    let new_x = packing.pointer("/crews/state/2/task/PackGun/to/x");
    let new_x = new_x.unwrap().as_i64().unwrap();
    assert!(with(&packing, "/guns/state/guns/0/set_up", 0.into()));
    assert!(with(&packing, "/guns/state/guns/0/set_up", setup.into()));
    for (what, save, path, value) in [
        (
            "set up twice",
            &packing,
            "/guns/state/guns/0/set_up",
            (setup + 1).into(),
        ),
        (
            "no such building",
            &packing,
            "/guns/state/guns/0/building",
            9.into(),
        ),
        (
            "a gun is missing",
            &packing,
            "/guns/state/guns",
            Value::Array(vec![]),
        ),
        (
            "off the map",
            &packing,
            "/crews/state/2/task/PackGun/to/x",
            (-1).into(),
        ),
        (
            "not the middle of its new place",
            &packing,
            "/crews/state/2/task/PackGun/to/x",
            (new_x + 1).into(),
        ),
        (
            "another gun",
            &packing,
            "/crews/state/2/task/PackGun/building",
            2.into(),
        ),
        (
            "no gun to carry",
            &carrying,
            "/crews/state/2/task/CarryGun/building",
            9.into(),
        ),
        ("guns are off", &carrying, "/guns/state", Value::Null),
    ] {
        assert!(!with(save, path, value), "{what}");
    }
}

/// Each change makes a good save say something about fighters that no run can.
#[test]
fn a_save_with_impossible_fighters_is_refused() {
    let replay = recordings().find(|r| r.rules.fighters.is_some()).unwrap();
    // One save while the first drives somewhere, and one while another is on order.
    let (mut driving, mut ordered) = (None, None);
    replay
        .watch(|sim, _| {
            let view = sim.snapshot().fighters.unwrap();
            let drives = |one: &crate::FighterView| !one.route.is_empty() && one.home.is_none();
            if driving.is_none() && view.all.first().is_some_and(drives) {
                driving = Some(body(sim));
            }
            if ordered.is_none() && !view.all.is_empty() && !view.ready_at_steps.is_empty() {
                ordered = Some(body(sim));
            }
        })
        .unwrap();
    let (driving, ordered) = (driving.unwrap(), ordered.unwrap());
    let loads = |save: &Value| load(&with_header(&save.to_string(), BUILD)).is_ok();
    assert!(loads(&driving) && loads(&ordered));
    let with = |save: &Value, path: &str, value: Value| {
        let mut save = save.clone();
        let path = format!("/fighters/state{path}");
        *save.pointer_mut(&path).expect(&path) = value;
        loads(&save)
    };
    let most = replay.rules.fighters.as_ref().unwrap().health;
    assert!(with(&driving, "/all/0/health", most.into()));
    let step = ordered["clock"]["state"]["step"].as_u64().unwrap();
    for (what, save, path, value) in [
        ("no health", &driving, "/all/0/health", 0.into()),
        ("too healthy", &driving, "/all/0/health", (most + 1).into()),
        ("an id not given yet", &driving, "/all/0/id", 99.into()),
        ("off the map", &driving, "/all/0/post/x", (-1).into()),
        (
            "not on its way to its post",
            &driving,
            "/all/0/post/x",
            1.into(),
        ),
        (
            "home, but going elsewhere",
            &driving,
            "/all/0/home",
            "slag".into(),
        ),
        (
            "there before it is there",
            &driving,
            "/all/0/arrived",
            true.into(),
        ),
        (
            "sets off later",
            &driving,
            "/all/0/set_off_on_step",
            9999.into(),
        ),
        ("came already", &ordered, "/on_order/0", step.into()),
        (
            "comes too late",
            &ordered,
            "/on_order/0",
            (step + 9999).into(),
        ),
        ("too many given out", &ordered, "/last_id", 9999.into()),
        ("fighters are off", &driving, "", Value::Null),
    ] {
        assert!(!with(save, path, value), "{what}");
    }
}

/// Each change makes a good save say something about rams that no run can.
#[test]
fn a_save_with_impossible_rams_is_refused() {
    let replay = recordings().find(|r| r.rules.rams.is_some()).unwrap();
    // One save while a ram is on order, and one while an enemy walks back to its way.
    let (mut ordered, mut aside) = (None, None);
    replay
        .watch(|sim, _| {
            if !sim.rams_on_order().is_empty() {
                ordered = Some(body(sim));
            }
            let mut enemies = 1..=sim.enemies_sent();
            if enemies.any(|enemy| sim.is_aside(enemy) == Some(true)) {
                aside = Some(body(sim));
            }
        })
        .unwrap();
    let (ordered, aside) = (ordered.unwrap(), aside.unwrap());
    let loads = |save: &Value| load(&with_header(&save.to_string(), BUILD)).is_ok();
    assert!(loads(&ordered) && loads(&aside));
    let with = |save: &Value, path: &str, value: Value| {
        let mut save = save.clone();
        *save.pointer_mut(path).expect(path) = value;
        loads(&save)
    };
    let ram = (aside["fighters"]["state"]["all"].as_array().unwrap())
        .iter()
        .position(|one| one["id"] == aside["rams"]["state"]["all"][0]["fighter"])
        .unwrap();
    let health = format!("/fighters/state/all/{ram}/health");
    let most = replay.rules.rams.as_ref().unwrap().health;
    assert!(with(&aside, &health, most.into()));
    let enemies = aside["waves"]["state"]["enemies"].as_array().unwrap();
    let enemy = enemies.iter().position(|one| one.get("aside").is_some());
    let enemy = format!("/waves/state/enemies/{}/aside", enemy.unwrap());
    let step = ordered["clock"]["state"]["step"].as_u64().unwrap();
    for (what, save, path, value) in [
        ("too healthy", &aside, &health[..], (most + 1).into()),
        ("no fighter", &aside, "/rams/state/all/0/fighter", 99.into()),
        (
            "rests too long",
            &aside,
            "/rams/state/all/0/shoves_from_step",
            9999.into(),
        ),
        (
            "an enemy not sent yet",
            &aside,
            "/rams/state/shoved/0/enemy",
            99.into(),
        ),
        (
            "shoved by nobody",
            &aside,
            "/rams/state/shoved/0/fighter",
            0.into(),
        ),
        (
            "safe too long",
            &aside,
            "/rams/state/shoved/0/again_from_step",
            9999.into(),
        ),
        (
            "off the map",
            &aside,
            &format!("{enemy}/from/x"),
            (-1).into(),
        ),
        (
            "back already",
            &aside,
            &format!("{enemy}/walked"),
            1_000_000.into(),
        ),
        (
            "came already",
            &ordered,
            "/rams/state/on_order/0",
            step.into(),
        ),
        ("rams are off", &aside, "/rams/state", Value::Null),
    ] {
        assert!(!with(save, path, value), "{what}");
    }
}

/// Each change makes a good save say something about mortars that no run can.
#[test]
fn a_save_with_impossible_mortars_is_refused() {
    let replay = recordings().find(|r| r.rules.mortars.is_some()).unwrap();
    let mut flying = None;
    replay
        .watch(|sim, _| {
            let shells = sim.snapshot().mortars.unwrap().shells;
            if flying.is_none() && !shells.is_empty() {
                flying = Some(body(sim));
            }
        })
        .unwrap();
    let flying = flying.unwrap();
    let loads = |save: &Value| load(&with_header(&save.to_string(), BUILD)).is_ok();
    assert!(loads(&flying));
    let step = flying["clock"]["state"]["step"].as_u64().unwrap();
    for (what, path, value) in [
        ("set up twice", "/mortars/0/set_up", 3.into()),
        ("no such building", "/mortars/0/building", 9.into()),
        (
            "loaded too late",
            "/mortars/0/loaded_on_step",
            (step + 21).into(),
        ),
        ("a mortar is missing", "/mortars", Value::Array(vec![])),
        ("landed already", "/shells/0/lands_on_step", step.into()),
        (
            "lands too late",
            "/shells/0/lands_on_step",
            (step + 11).into(),
        ),
        ("off the map", "/shells/0/at/x", (-1).into()),
        ("mortars are off", "", Value::Null),
    ] {
        let mut save = flying.clone();
        let path = format!("/mortars/state{path}");
        *save.pointer_mut(&path).expect(&path) = value;
        assert!(!loads(&save), "{what}");
    }
    let flow = flying["chains"]["state"]["magazines"][0]["flow"].clone();
    for (what, path, value) in [
        ("no magazine", "/magazines", Value::Array(vec![])),
        ("of no mortar", "/magazines/0/building", 2.into()),
        (
            "the store of the pad",
            "/magazines/0/flow",
            flying["chains"]["state"]["pad"].clone(),
        ),
        (
            "it takes nothing",
            &format!("/flows/sites/{flow}/stopped"),
            true.into(),
        ),
    ] {
        let mut save = flying.clone();
        let path = format!("/chains/state{path}");
        *save.pointer_mut(&path).expect(&path) = value;
        assert!(!loads(&save), "{what}");
    }
}

/// Each change makes a good save say something about trainings that no run can.
#[test]
fn a_save_with_impossible_trainings_is_refused() {
    let replay = recordings().find(|r| r.rules.trainings.is_some()).unwrap();
    // One save while there is a card with both, and one during the rally.
    let (mut choosing, mut rallying) = (None, None);
    replay
        .watch(|sim, _| {
            let view = sim.snapshot().trainings.unwrap();
            if choosing.is_none() && view.card.len() == 2 {
                choosing = Some(body(sim));
            }
            let is_fast = |rally: crate::RallyView| rally.ends_at_step.is_some();
            if rallying.is_none() && view.rally.is_some_and(is_fast) {
                rallying = Some(body(sim));
            }
        })
        .unwrap();
    // The card is gone again in the step after it came, because the recording takes one at once.
    let (choosing, rallying) = (choosing.unwrap(), rallying.unwrap());
    let loads = |save: &Value| load(&with_header(&save.to_string(), BUILD)).is_ok();
    assert!(loads(&choosing) && loads(&rallying));
    let with = |save: &Value, path: &str, value: Value| {
        let mut save = save.clone();
        let path = format!("/trainings/state{path}");
        *save.pointer_mut(&path).expect(&path) = value;
        loads(&save)
    };
    assert!(with(&choosing, "/card", serde_json::json!(["rally"])));
    let step = rallying["clock"]["state"]["step"].as_u64().unwrap();
    for (what, save, path, value) in [
        (
            "one twice",
            &choosing,
            "/card",
            serde_json::json!(["rally", "rally"]),
        ),
        (
            "has one on offer",
            &choosing,
            "/taken",
            serde_json::json!(["rally"]),
        ),
        (
            "a card in the fall",
            &rallying,
            "/card",
            serde_json::json!(["rally"]),
        ),
        (
            "rallies untrained",
            &rallying,
            "/taken",
            serde_json::json!([]),
        ),
        (
            "the drill took one twice",
            &rallying,
            "/drilled",
            serde_json::json!([{"crew": 2, "to": {"x": 1, "y": 1}}, {"crew": 2, "to": {"x": 1, "y": 1}}]),
        ),
        (
            "the drill took nobody we know",
            &rallying,
            "/drilled",
            serde_json::json!([{"crew": 99, "to": {"x": 1, "y": 1}}]),
        ),
        (
            "used the drill untrained",
            &rallying,
            "/taken",
            serde_json::json!(["rally"]),
        ),
        (
            "used in calm",
            &choosing,
            "/rally_used",
            serde_json::json!(true),
        ),
        (
            "rested already",
            &rallying,
            "/rally/rested_on_step",
            serde_json::json!(step),
        ),
        (
            "ends too late",
            &rallying,
            "/rally/rested_on_step",
            serde_json::json!(step + 99_999),
        ),
        ("trainings are off", &rallying, "", Value::Null),
    ] {
        assert!(!with(save, path, value), "{what}");
    }
}

#[test]
fn a_save_with_impossible_first_aid_is_refused() {
    let went = |command: &Command| {
        let training = Training::FirstAidCourse;
        matches!(&command.order, Order::Trainings(TrainingOrder::Train { training: one, .. }) if *one == training)
    };
    let replay = recordings().find(|one| one.commands.iter().any(went));
    let mut save = None;
    replay
        .unwrap()
        .watch(|sim, _| {
            let view = sim.snapshot().trainings.unwrap();
            if view.first_aid_course.is_some_and(|aid| aid.used) {
                save.get_or_insert_with(|| body(sim));
            }
        })
        .unwrap();
    let save = save.unwrap();
    let with = |path: &str, value: Value| {
        let mut save = save.clone();
        *save.pointer_mut(path).expect(path) = value;
        load(&with_header(&save.to_string(), BUILD)).map(|_| ())
    };
    let crew = "/trainings/state/first_down";
    assert_eq!(with(crew, 2.into()), Ok(()));
    for (what, path, value) in [
        ("nobody we know", crew, 99.into()),
        (
            "never trained",
            "/trainings/state/taken",
            serde_json::json!([]),
        ),
    ] {
        let refused = with(path, value).expect_err(what).to_string();
        assert!(refused.contains("gets first aid"), "{what}: {refused}");
    }
}

#[test]
fn a_save_with_an_impossible_mark_is_refused() {
    let went = |command: &Command| {
        let order = &command.order;
        matches!(order, Order::Trainings(TrainingOrder::MarkEnemy { .. }))
    };
    let replay = recordings().find(|one| one.commands.iter().any(went));
    let mut save = None;
    replay
        .unwrap()
        .watch(|sim, _| {
            if sim.marked_enemy().is_some() {
                save.get_or_insert_with(|| body(sim));
            }
        })
        .unwrap();
    let save = save.unwrap();
    let with = |path: &str, value: Value| {
        let mut save = save.clone();
        *save.pointer_mut(path).expect(path) = value;
        load(&with_header(&save.to_string(), BUILD)).map(|_| ())
    };
    let marked = "/trainings/state/marked";
    assert_eq!(with(marked, Value::Null), Ok(()));
    for (what, path, value) in [
        ("nobody", marked, 99.into()),
        (
            "never trained",
            "/trainings/state/taken",
            serde_json::json!([]),
        ),
    ] {
        let refused = with(path, value).expect_err(what).to_string();
        assert!(refused.contains("the marked enemy"), "{what}: {refused}");
    }
}

#[test]
fn a_save_with_an_impossible_schooling_is_refused() {
    let went = |command: &Command| {
        let order = &command.order;
        matches!(order, Order::Trainings(TrainingOrder::SchoolCrew { .. }))
    };
    let replay = recordings().find(|one| one.commands.iter().any(went));
    let mut save = None;
    replay
        .unwrap()
        .watch(|sim, _| save = Some(body(sim)))
        .unwrap();
    let save = save.unwrap();
    let with = |path: &str, value: Value| {
        let mut save = save.clone();
        *save.pointer_mut(path).expect(path) = value;
        load(&with_header(&save.to_string(), BUILD)).map(|_| ())
    };
    let crew = "/trainings/state/schooled/crew";
    // Another crew of the start could have gone as well.
    assert_eq!(with(crew, 2.into()), Ok(()));
    let hired = save["crews"]["rules"]["start"].as_array().unwrap().len() + 1;
    for (what, path, value) in [
        ("not from the start", crew, hired.into()),
        ("nobody", crew, 0.into()),
        (
            "never trained",
            "/trainings/state/taken",
            serde_json::json!([]),
        ),
    ] {
        let refused = with(path, value).expect_err(what).to_string();
        assert!(refused.contains("went to school"), "{what}: {refused}");
    }
}

/// Parts of guns and fighters raise the most health there can be, and belong to what is there.
#[test]
fn a_save_with_impossible_parts_of_guns_and_fighters_is_refused() {
    let of = |name: &str| {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../game/data");
        let text = std::fs::read_to_string(format!("{folder}/{name}.json")).unwrap();
        serde_json::from_str::<Value>(&text).unwrap()
    };
    let mut file = of("upgrades");
    for part in file["parts"].as_array_mut().unwrap() {
        part["on"] = true.into();
        (part["metal"], part["rare_metal"]) = (0.into(), 0.into());
    }
    file.as_object_mut().unwrap().remove("on");
    let mut rules = recordings().find_map(|r| r.rules.fighters.is_some().then_some(r.rules));
    let rules = rules.as_mut().unwrap();
    let with_guns = recordings().find(|r| r.rules.guns.is_some() && r.rules.hive.is_none());
    let with_guns = with_guns.unwrap().rules;
    (rules.guns, rules.buildings) = (with_guns.guns, with_guns.buildings);
    rules.waves = with_guns.waves;
    rules.upgrades = Some(serde_json::from_value(file).unwrap());
    let guns = &mut rules.guns.as_mut().unwrap().guns;
    let gun_health = guns[0].building.health;
    let price = guns[0].building.price.clone();
    let kind = guns[0].building.name.clone();
    let most = rules.fighters.as_ref().unwrap().health;
    let mut sim = Sim::new(1, rules.clone(), Region::flat()).unwrap();
    // Just enough for the gun, because a save may not hold more metal than there was.
    sim.salvage.metal = price.metal;
    sim.salvage.rare_metal = price.rare_metal;
    let give = |sim: &mut Sim, order| {
        let step = sim.step();
        let said = sim.command(&Command { step, order });
        assert!(!format!("{said:?}").contains("OrderRefused"), "{said:?}");
    };
    let (x, y) = (MAP_SIZE / 2 + 2000, MAP_SIZE / 2);
    give(
        &mut sim,
        Order::Buildings(BuildingOrder::PlaceBuilding { kind, x, y }),
    );
    while sim.snapshot().buildings.unwrap().placed[0].ready_at_step > sim.step() {
        sim.advance();
    }
    for (upgrade, id) in [
        ("heavy_barrel", 1),
        ("armored_mount", 1),
        ("extra_plates", 0),
    ] {
        let upgrade = upgrade.to_owned();
        give(
            &mut sim,
            Order::Upgrades(UpgradeOrder::FitUpgrade { upgrade, id }),
        );
    }
    let good = body(&sim);
    assert_eq!(load(&with_header(&good.to_string(), BUILD)).err(), None);
    assert_eq!(
        good["buildings"]["state"]["placed"][0]["health"],
        3 * gun_health
    );
    assert_eq!(good["fighters"]["state"]["all"][0]["health"], 3 * most);
    let edits: [fn(&mut Value); 7] = [
        |save| add_one(&mut save["buildings"]["state"]["placed"][0]["health"]),
        |save| add_one(&mut save["fighters"]["state"]["all"][0]["health"]),
        // Without the part it has too much.
        |save| drop(fitted_in(save).remove(0)),
        |save| drop(fitted_in(save).remove(1)),
        // For a gun and a fighter that are not there, and for the wrong one of the two.
        |save| fitted_in(save)[0]["id"] = 9.into(),
        |save| fitted_in(save)[1]["id"] = 9.into(),
        |save| {
            let part = fitted_in(save)[0]["part"].clone();
            fitted_in(save)[1]["part"] = part;
        },
    ];
    for (index, edit) in edits.into_iter().enumerate() {
        assert!(is_refused(&good, edit), "edit {index}");
    }
}

fn add_one(number: &mut Value) {
    *number = (number.as_u64().unwrap() + 1).into();
}

fn fitted_in(save: &mut Value) -> &mut Vec<Value> {
    let fitted = &mut save["upgrades"]["state"]["fitted"];
    fitted.as_array_mut().unwrap()
}

/// Each change makes a good save say something about lobbers that no run can.
#[test]
fn a_save_with_impossible_lobbers_is_refused() {
    let replay = recordings().find(|r| r.rules.lobbers.is_some()).unwrap();
    let mut throwing = None;
    replay
        .watch(|sim, _| {
            let view = sim.snapshot().lobbers.unwrap();
            if throwing.is_none() && view.all.len() > 1 && view.shells.len() > 1 {
                throwing = Some(body(sim));
            }
        })
        .unwrap();
    let save = throwing.unwrap();
    let loads = |save: &Value| load(&with_header(&save.to_string(), BUILD)).is_ok();
    assert!(loads(&save));
    let with = |path: &str, value: Value| {
        let mut save = save.clone();
        let path = format!("/lobbers/state{path}");
        *save.pointer_mut(&path).expect(&path) = value;
        loads(&save)
    };
    assert!(with("/all/0/shells", 1.into()));
    let step = save["clock"]["state"]["step"].as_u64().unwrap();
    let aimed = |kind: &str, id: u32| serde_json::json!({ kind: id });
    assert!(with("/shells/0/aimed_at", aimed("crew", 1)));
    for (what, path, value) in [
        ("more shells than it gets", "/all/0/shells", 99.into()),
        ("stands without shells", "/all/0/shells", 0.into()),
        ("another enemy", "/all/0/enemy", 99.into()),
        ("none for an enemy", "/all", Value::Array(Vec::new())),
        (
            "throws too late",
            "/all/0/throws_on_step",
            (step + 9999).into(),
        ),
        ("got away from a wave so small", "/got_away", 99.into()),
        ("landed already", "/shells/0/lands_on_step", step.into()),
        (
            "lands too late",
            "/shells/1/lands_on_step",
            (step + 9990).into(),
        ),
        (
            "lands between two seconds",
            "/shells/0/lands_on_step",
            (step + 5).into(),
        ),
        ("off the map", "/shells/0/at/x", (-1).into()),
        ("thrown by nobody", "/shells/0/enemy", 0.into()),
        ("no such crew", "/shells/0/aimed_at", aimed("crew", 99)),
        ("no such wall", "/shells/0/aimed_at", aimed("wall", 8)),
        ("lobbers are off", "", Value::Null),
    ] {
        assert!(!with(path, value), "{what}");
    }
}

/// The recording has every lasting upgrade, and its pad is spared once before it is lost.
#[test]
fn impossible_lasting_upgrades_are_refused() {
    let lasting = |sim: &Sim| sim.snapshot().lasting;
    let spared = save_when(|sim| lasting(sim).is_some_and(|all| !all.can_spare_outpost));
    let lost = save_when(|sim| lasting(sim).is_some() && sim.outcome().is_some());
    let edit = |good: &Value, change: &dyn Fn(&mut Value)| {
        is_refused(good, |save| change(&mut save["lasting"]["state"]))
    };
    let step = spared["clock"]["state"]["step"].as_u64().unwrap();
    // The danger is in the rules of the run too, and both must fit.
    for danger in [0, 2, 4, u32::MAX] {
        assert!(edit(&spared, &|all| all["carried"]["danger"] = danger.into()));
    }
    for (rules, number) in [
        ("falls", "danger_slag"),
        ("salvage", "danger_rare_metal_percent"),
    ] {
        for wrong in [0, 2, u32::MAX] {
            assert!(is_refused(&spared, |save| {
                save[rules]["rules"][number] = wrong.into();
            }));
        }
    }
    // The same without danger, so that the upgrades alone are wrong below.
    let mut spared = spared;
    spared["lasting"]["state"]["carried"]["danger"] = 0.into();
    spared["falls"]["rules"]["danger_slag"] = 0.into();
    spared["salvage"]["rules"]["danger_rare_metal_percent"] = 0.into();
    spared["salvage"]["state"]["piles"] = Value::Array(Vec::new());
    assert!(!edit(&spared, &|all| all["property"]["found"] = false.into()));
    assert!(!edit(&spared, &|all| all["spared_until"] = step.into()));
    for change in [
        (|all| all["carried"]["danger"] = 4.into()) as fn(&mut Value),
        |all| all["carried"]["upgrades"]["grace_period"] = 2.into(),
        |all| all["carried"]["upgrades"]["grace_period"] = 0.into(),
        |all| all["carried"]["upgrades"]["lost_property"] = 0.into(),
        |all| all["spared_until"] = 9_000.into(),
        |all| all["spared_until"] = 1.into(),
        |all| all["property"]["pile"] = 10.into(),
        |all| all["lost_to"] = "no_metal".into(),
        |all| all["troubles"][0]["fall"] = 2.into(),
        |all| all["troubles"][0]["fall"] = 0.into(),
        |all| all["troubles"][0]["by_slag"] = u32::MAX.into(),
        |all| all["troubles"][0]["steps_without_metal"] = 9_000.into(),
        |all| {
            let first = all["troubles"][0].clone();
            all["troubles"].as_array_mut().unwrap().push(first);
        },
        // Spared or with property, but without the upgrade for it.
        |all| {
            all["carried"]["upgrades"]
                .as_object_mut()
                .unwrap()
                .remove("grace_period");
        },
        |all| {
            all["carried"]["upgrades"]
                .as_object_mut()
                .unwrap()
                .remove("lost_property");
        },
    ] {
        assert!(edit(&spared, &change));
    }
    assert!(edit(&lost, &|all| all["lost_to"] = Value::Null));
    // Property that should be gone by now.
    let late = save_when(|sim| {
        sim.snapshot().fall == 2 && lasting(sim).is_some_and(|all| all.lost_property.is_some())
    });
    assert!(is_refused(&late, |save| {
        save["lasting"]["rules"]["lost_property"][0]["gone_after_fall"] = 1.into();
    }));
    assert!(is_refused(&spared, |save| {
        save["lasting"]["rules"] = Value::Null
    }));
    // Trainings that were passed on, but not taken, and the other way round.
    let passed = save_when(|sim| lasting(sim).is_some_and(|all| !all.passed_on.is_empty()));
    for change in [
        (|save| save["trainings"]["state"]["taken"] = serde_json::json!([])) as fn(&mut Value),
        |save| save["trainings"]["state"]["taken"] = serde_json::json!(["evacuation_drill"]),
        |save| {
            save["lasting"]["state"]["carried"]["trainings"] =
                serde_json::json!(["rally", "rally"]);
        },
        |save| save["lasting"]["rules"]["handover_notes"] = serde_json::json!([]),
    ] {
        assert!(is_refused(&passed, change));
    }
    // Somebody other than the one who came back, or somebody who cannot.
    for change in [
        (|save| save["people"]["state"][0]["job"] = 1.into()) as fn(&mut Value),
        |save| save["lasting"]["state"]["carried"]["face"]["job"] = 1.into(),
        |save| save["lasting"]["rules"]["familiar_face"] = serde_json::json!([]),
        |save| {
            save["people"]["state"][0]["job"] = 99.into();
            save["lasting"]["state"]["carried"]["face"]["job"] = 99.into();
        },
    ] {
        assert!(is_refused(&passed, change));
    }
    // A zone that Tally checks.
    let checks = save_when(|sim| {
        sim.snapshot()
            .zones
            .iter()
            .any(|zone| zone.by_check.is_some())
    });
    for change in [
        (|save| save["lasting"]["state"]["checked"] = 0.into()) as fn(&mut Value),
        |save| save["lasting"]["state"]["checked"] = 99.into(),
        |save| save["lasting"]["rules"]["checked_twice"] = serde_json::json!([]),
    ] {
        assert!(is_refused(&checks, change));
    }
    let calm = save_when(|sim| lasting(sim).is_some());
    assert!(is_refused(&calm, |save| {
        save["lasting"]["state"]["checked"] = checks["lasting"]["state"]["checked"].clone();
    }));
}

#[test]
fn a_save_with_impossible_uncovered_metal_is_refused() {
    let is_there = |sim: &Sim| sim.salvage.piles.iter().any(|pile| pile.is_uncovered);
    let good = save_when(is_there);
    let piles = good["salvage"]["state"]["piles"].as_array().unwrap();
    let uncovered = piles.iter().position(|pile| pile["is_uncovered"] == true);
    let uncovered = uncovered.unwrap();
    let edit = |name: &'static str, value: Value| {
        move |save: &mut Value| {
            save["salvage"]["state"]["piles"][uncovered][name] = value.clone();
        }
    };
    assert!(is_refused(&good, edit("metal", 41.into())));
    assert!(is_refused(&good, edit("rare_metal", 1.into())));
    assert!(is_refused(&good, edit("size", 1.into())));
    assert!(is_refused(&good, edit("is_scrap", true.into())));
    // More piles than the falls so far can have left.
    let most = |save: &Value| save["salvage"]["state"]["last_pile"].as_u64().unwrap();
    assert!(is_refused(&good, |save| {
        save["salvage"]["state"]["last_pile"] = (most(&good) + 100).into();
    }));
    // Without the rule there is none at all.
    assert!(is_refused(&good, |save| {
        let rules = save["salvage"]["rules"].as_object_mut().unwrap();
        rules.remove("uncovered");
        rules["old_piles"] = 1_000.into();
    }));
}

#[test]
fn a_save_with_impossible_vents_is_refused() {
    let open = |sim: &Sim| sim.vents_view().is_some_and(|vents| vents.pile.is_some());
    let good = save_when(open);
    let pile = good["salvage"]["state"]["vents"]["pile"].clone();
    let piles = good["salvage"]["state"]["piles"].as_array().unwrap();
    let held = piles.iter().position(|one| one["id"] == pile).unwrap();
    let edit = |name: &'static str, value: Value| {
        move |save: &mut Value| save["salvage"]["state"]["piles"][held][name] = value.clone()
    };
    assert!(is_refused(&good, edit("metal", 1.into())));
    assert!(is_refused(&good, edit("rare_metal", 31.into())));
    assert!(is_refused(&good, edit("is_scrap", true.into())));
    assert!(is_refused(&good, edit("at", piles[0]["at"].clone())));
    // It lies at the right distance from the pad, and nowhere else.
    assert!(is_refused(&good, |save| {
        save["salvage"]["state"]["vents"]["places"][0] = save["pad"]["state"]["at"].clone();
        save["salvage"]["state"]["piles"][held]["at"] = save["pad"]["state"]["at"].clone();
    }));
    assert!(is_refused(&good, |save| {
        save["salvage"]["state"]["vents"]["pile"] = 1_000.into();
    }));
    assert!(is_refused(&good, |save| {
        let rules = save["salvage"]["rules"].as_object_mut().unwrap();
        rules.remove("vents");
    }));
    // It holds something only during salvage.
    let closed = save_when(|sim| sim.vents_view().is_some_and(|vents| vents.pile.is_none()));
    assert!(is_refused(&closed, |save| {
        save["salvage"]["state"]["vents"]["pile"] = 1.into();
    }));
}

/// Each change makes a good save say something about menders that no run can.
#[test]
fn a_save_with_impossible_menders_is_refused() {
    let replay = recordings().find(|r| r.rules.menders.is_some()).unwrap();
    // One save while one is on order, and one each while it works, is at home and is down.
    let (mut ordered, mut working, mut home, mut down) = (None, None, None, None);
    replay
        .watch(|sim, _| {
            let view = sim.snapshot().menders.unwrap();
            if ordered.is_none() && !view.on_order.is_empty() {
                ordered = Some(body(sim));
            }
            let Some(one) = view.all.first() else {
                return;
            };
            let is_there = (one.x, one.y) == (one.target_x, one.target_y);
            if working.is_none() && one.mends.is_some() && is_there {
                working = Some(body(sim));
            }
            if home.is_none() && one.sheltered {
                home = Some(body(sim));
            }
            if down.is_none() && one.down {
                down = Some(body(sim));
            }
        })
        .unwrap();
    let [ordered, working, home, down] =
        [ordered, working, home, down].map(|save| save.expect("the recording has one"));
    let loads = |save: &Value| load(&with_header(&save.to_string(), BUILD)).is_ok();
    for save in [&ordered, &working, &home, &down] {
        assert!(loads(save));
    }
    let with = |save: &Value, path: &str, value: Value| {
        let mut save = save.clone();
        let path = format!("/menders/state{path}");
        *save.pointer_mut(&path).expect(&path) = value;
        loads(&save)
    };
    let most = replay.rules.menders.as_ref().unwrap().health;
    assert!(with(&working, "/all/0/health", 1.into()));
    assert!(with(&working, "/all/0/job", Value::Null));
    let step = ordered["clock"]["state"]["step"].as_u64().unwrap();
    let first = "/on_order/0/ready_at_step";
    for (what, save, path, value) in [
        ("no health", &working, "/all/0/health", 0.into()),
        ("too healthy", &working, "/all/0/health", (most + 1).into()),
        ("hurt at home", &home, "/all/0/health", 1.into()),
        ("whole, but down", &down, "/all/0/health", most.into()),
        (
            "no health, but not down",
            &down,
            "/all/0/down",
            false.into(),
        ),
        ("another id", &working, "/all/0/id", 2.into()),
        ("off the map", &working, "/all/0/at/x", (-1).into()),
        ("not where it is", &working, "/all/0/target/x", 1.into()),
        (
            "there later",
            &working,
            "/all/0/arrived_on_step",
            9999.into(),
        ),
        (
            "sets off later",
            &working,
            "/all/0/set_off_on_step",
            9999.into(),
        ),
        (
            "lacks metal at home",
            &home,
            "/all/0/lacks_metal",
            true.into(),
        ),
        (
            "nothing to mend out there",
            &working,
            "/all/0/mends",
            Value::Null,
        ),
        ("came already", &ordered, first, step.into()),
        ("comes too late", &ordered, first, (step + 9999).into()),
        ("menders are off", &working, "", Value::Null),
    ] {
        assert!(!with(save, path, value), "{what}");
    }
}
