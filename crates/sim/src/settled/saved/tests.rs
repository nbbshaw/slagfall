use serde_json::{Value, json};

use super::{FORMAT, Settled};
use crate::point::Point;
use crate::random::Random;
use crate::save::{self, change_a_number};
use crate::settled::Priority;
use crate::{Land, LoadError, RECORDINGS, Replay, Sim};

/// The recording of belts, won after its first fall. A small fall, so that it is won.
fn settled() -> Settled {
    let mut region = settled_from("chains.json");
    region.shields.push(Point { x: 9000, y: 9000 });
    region
}

fn settled_from(name: &str) -> Settled {
    let (_, text) = RECORDINGS.iter().find(|(other, _)| *other == name).unwrap();
    let mut recording = Replay::from_json(text).unwrap();
    recording.rules.falls.count = 1;
    recording.rules.pad.health = 10_000;
    recording.rules.chains.as_mut().unwrap().deposits[0].holds = 5000;
    let rules = include_str!("../../../../../game/data/settled.json");
    let rules = rules.replace("\"on\": false,", "");
    recording.rules.settled = Some(serde_json::from_str(&rules).unwrap());
    let mut sim: Sim = recording.start().unwrap();
    let mut commands = recording.commands.iter().peekable();
    while sim.outcome().is_none() {
        while let Some(command) = commands.next_if(|command| command.step == sim.step()) {
            sim.command(command);
        }
        sim.advance();
    }
    sim.settle().unwrap()
}

/// At every kind of moment: before a fall, during one with the next already known, and while
/// belts are mended.
fn moments() -> Vec<Settled> {
    let mut region = settled();
    let mut all = vec![region.clone()];
    let mut begins = region.step() + 50;
    region.expect_fall(2, begins).unwrap();
    all.push(region.clone());
    let priorities = [Priority::Supply, Priority::Fortify, Priority::Grow];
    for fall in 3..12 {
        region.set_priority(priorities[fall as usize % 3]);
        region.advance_to(begins + 20);
        all.push(region.clone());
        begins += 900;
        region.expect_fall(fall, begins).unwrap();
        all.push(region.clone());
        for step in [880, 600, 300, 100] {
            region.advance_to(begins - step);
            all.push(region.clone());
        }
    }
    assert!(all.iter().any(|region| region.landings.len() > 4));
    assert!(all.iter().any(|region| region.next_mending.is_some()));
    assert!(all.iter().any(|region| region.saved_metal > 0));
    assert!(all.iter().any(|region| region.grown > 0));
    all
}

fn body(region: &Settled) -> Value {
    let text = region.save("test", Land::Flat);
    serde_json::from_str(text.split_once('\n').unwrap().1).unwrap()
}

fn load(body: &Value) -> Result<Settled, LoadError> {
    let text = save::with_header(FORMAT, save::VERSION, &body.to_string(), "test");
    Settled::load(&text).map(|(region, land)| {
        assert_eq!(land, Land::Flat);
        region
    })
}

/// Goes through many falls, to find anything that a bad state could break.
fn play(region: &mut Settled) {
    for fall in 1..30 {
        let begins = region
            .step()
            .max(region.fall_ends)
            .saturating_add(1 + fall * 97);
        // Refused if one is known already, or if it is too far away to count.
        let _ = region.expect_fall(fall, begins);
        region.advance_to(region.step().saturating_add(700));
    }
}

#[test]
fn a_loaded_region_goes_on_as_the_saved_one() {
    for mut region in moments() {
        let mut loaded = load(&body(&region)).unwrap();
        assert_eq!(loaded, region);
        play(&mut region);
        play(&mut loaded);
        assert_eq!(loaded, region);
    }
}

#[test]
fn an_edited_region_never_causes_a_crash() {
    const EDITS: u32 = 4000;
    let good: Vec<_> = moments().iter().map(body).collect();
    let mut random = Random::for_fall(7, 7);
    let mut accepted = 0;
    for _ in 0..EDITS {
        let mut edited = good[random.below(good.len() as u32) as usize].clone();
        for _ in 0..=random.below(2) {
            change_a_number(&mut edited, &mut random);
        }
        if let Ok(mut region) = load(&edited) {
            accepted += 1;
            play(&mut region);
        }
    }
    assert!(accepted > EDITS / 20, "only {accepted} were accepted");
}

#[test]
fn states_that_make_no_sense_are_refused() {
    let falling = moments()
        .into_iter()
        .find(|region| region.landings.len() > 1 && region.fall_starts.is_some())
        .unwrap();
    let good = body(&falling);
    assert!(load(&good).is_ok());
    let step = falling.step();
    let zone = good["settled"]["state"]["landings"][0].clone();
    let many = vec![zone; 1000];
    let landings = |change: &dyn Fn(&mut Vec<Value>)| {
        let mut landings = good["settled"]["state"]["landings"].clone();
        change(landings.as_array_mut().unwrap());
        landings
    };
    let backwards = landings(&|all| all.reverse());
    let past = landings(&|all| all[0]["lands_on_step"] = json!(step));
    for (field, value, why) in [
        ("step", json!(step - 1), "the time of the flows"),
        ("last_fall", json!(0), "the fall it was settled after"),
        ("last_fall", json!(2), "the fall it was settled after"),
        ("shields", json!([{ "x": -1, "y": 0 }]), "a shield"),
        ("fall_starts", json!(step), "the time of a fall"),
        ("fall_starts", json!(u32::MAX), "the time of a fall"),
        ("fall_ends", json!(step), "the time of a fall"),
        ("landings", json!(many), "a landing zone"),
        ("landings", backwards, "a landing zone"),
        ("landings", past, "a landing zone"),
        ("metal", json!(11), "the mending"),
        ("saved_metal", json!(31), "the mending"),
        ("grown", json!(51), "what it grew from"),
        ("next_mending", json!(step), "the mending"),
        ("next_mending", json!(u32::MAX), "the mending"),
    ] {
        let mut edited = good.clone();
        let state = edited["settled"]["state"].as_object_mut().unwrap();
        assert!(state.insert(field.into(), value).is_some(), "no {field}");
        let why = LoadError::Damaged(format!("the save makes no sense: {why}"));
        assert_eq!(load(&edited), Err(why), "{field}");
    }
}

type Edit = fn(&mut Value);

#[test]
fn chains_that_make_no_sense_are_refused() {
    let good = body(&settled());
    let edits: [(&str, Edit); 12] = [
        ("what is left in the ground", |chains| {
            chains["left"].as_array_mut().unwrap().clear();
        }),
        ("a drill or workshop", |chains| {
            chains["works"][1]["flow"] = chains["works"][0]["flow"].clone();
        }),
        ("a drill or workshop", |chains| {
            chains["works"][0]["deposit"] = json!(99);
        }),
        ("a belt", |chains| {
            chains["belts"][1]["flow"] = chains["belts"][0]["flow"].clone();
        }),
        ("a belt", |chains| {
            chains["belts"][0]["ready_on_step"] = json!(u32::MAX);
        }),
        // Its flow says otherwise.
        ("which belts are open", |chains| {
            chains["belts"][0]["line"]["cuts"] = json!([1]);
        }),
        ("a belt", |chains| {
            chains["belts"][0]["to"] = Value::Null;
        }),
        ("a belt", |chains| {
            chains["belts"][1]["from"] = chains["belts"][0]["from"].clone();
        }),
        ("what the pad keeps", |chains| {
            // Then nothing may flow into it either.
            chains["flows"]["sites"][0]["stopped"] = json!(true);
            for belt in chains["flows"]["belts"].as_array_mut().unwrap() {
                belt["now"] = json!(0);
            }
            for site in &mut chains["flows"]["sites"].as_array_mut().unwrap()[1..] {
                site["work"]["now"] = json!(0);
            }
        }),
        ("belts that split", |chains| {
            chains["flows"]["ends_once"] = json!(true);
        }),
        ("the number of belts", |chains| {
            chains["last_belt"] = json!(u32::MAX);
        }),
        ("what the flows join", |chains| {
            chains["belts"].as_array_mut().unwrap().pop();
        }),
    ];
    for (why, edit) in edits {
        let mut edited = good.clone();
        edit(&mut edited["settled"]["state"]["chains"]);
        assert_ne!(edited, good);
        let expected = LoadError::Damaged(format!("the save makes no sense: {why}"));
        assert_eq!(load(&edited), Err(expected));
    }
}

#[test]
fn other_versions_and_other_saves_are_told_apart_from_damage() {
    let region = settled();
    let good = body(&region);
    let other = |edited: &Value| matches!(load(edited), Err(LoadError::OtherVersion(_)));
    // Rules count too: chains that changed cannot be read here either.
    for name in ["core", "phases", "chains", "settled"] {
        let mut newer = good.clone();
        newer[name]["version"] = json!(99);
        assert!(other(&newer), "{name}");
    }
    let mut unknown = good.clone();
    unknown["trains"] = unknown["pad"].clone();
    assert!(other(&unknown));
    let mut elsewhere = good.clone();
    elsewhere["core"]["state"]["land"] = json!("generated");
    assert!(other(&elsewhere));

    let mut without = good.clone();
    without.as_object_mut().unwrap().remove("settled");
    assert!(matches!(load(&without), Err(LoadError::Damaged(_))));

    let mut junk = good.clone();
    junk["pad"]["state"] = json!(5);
    assert!(matches!(load(&junk), Err(LoadError::Damaged(_))));

    let text = region.save("test", Land::Flat);
    assert!(matches!(Sim::load(&text), Err(LoadError::Damaged(_))));
    let half = &text[..text.len() / 2];
    assert!(matches!(Settled::load(half), Err(LoadError::Damaged(_))));
}

/// A belt ends at a storehouse, and never starts there.
#[test]
fn storehouses_that_cannot_be_are_refused() {
    let refused = |why: &str| {
        let why = format!("the save makes no sense: {why}");
        Err(LoadError::Damaged(why))
    };
    let region = settled_from("stores.json");
    let good = body(&region);
    assert!(load(&good).is_ok());
    let chains = &good["settled"]["state"]["chains"];
    let store = chains["stores"][0].clone();
    let belts = chains["belts"].as_array().unwrap();
    let to_store = belts
        .iter()
        .position(|belt| belt["to"] == store["building"]);
    let to_store = to_store.expect("a belt ends there");

    // The flows allow a belt from the storehouse to the pad.
    let mut onwards = good.clone();
    let chains = &mut onwards["settled"]["state"]["chains"];
    let flow = chains["belts"][to_store]["flow"].as_u64().unwrap() as usize;
    chains["belts"][to_store]["from"] = store["building"].clone();
    chains["belts"][to_store]["to"] = Value::Null;
    let pad = chains["pad"].clone();
    let belt = &mut chains["flows"]["belts"][flow];
    (belt["from"], belt["to"]) = (json!([store["flow"], 0]), json!([pad, 0]));
    assert_eq!(load(&onwards), refused("a belt"));

    let mut roomy = good.clone();
    let site = store["flow"].as_u64().unwrap() as usize;
    let sites = &mut roomy["settled"]["state"]["chains"]["flows"]["sites"];
    let room = &mut sites[site]["stocks"][0]["room"];
    *room = (room.as_u64().unwrap() * 2).into();
    assert_eq!(load(&roomy), refused("a storehouse"));
}
