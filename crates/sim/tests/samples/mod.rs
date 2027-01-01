//! The sample saves in `tests/saves/`, one file for each recording, and one of a settled region.

use std::collections::BTreeSet;
use std::fs;
use std::io::ErrorKind;

use serde_json::Value;
use slagfall_sim::{Event, Priority, RECORDINGS, Replay, Settled, Sim};

/// Where a sample is, and the saves that this version makes for it.
pub fn samples() -> impl Iterator<Item = (String, Vec<String>)> {
    RECORDINGS.iter().map(|(name, text)| {
        let recording = Replay::from_json(text).expect(name);
        let mut seen = BTreeSet::new();
        let mut saves = Vec::new();
        let see = |sim: &Sim, events: &[Event]| {
            // Looking at every step takes long, and most things change with an event.
            if events.is_empty() && !sim.step().is_multiple_of(10) {
                return;
            }
            let save = sim.save("sample", recording.land);
            let before = seen.len();
            seen.extend(contents(&save));
            if seen.len() > before {
                saves.push(save);
            }
        };
        recording.watch(see).expect(name);
        let name = name.trim_end_matches(".json");
        let path = format!("{}/tests/saves/{name}.save", env!("CARGO_MANIFEST_DIR"));
        (path, saves)
    })
}

/// The same for a settled region. It is the one in the recording of belts, once it is won.
pub fn settled_samples() -> (String, Vec<String>) {
    let find = |(name, _): &&(&str, &str)| *name == "chains.json";
    let (_, text) = RECORDINGS.iter().find(find).expect("belts are recorded");
    let mut recording = Replay::from_json(text).expect("it is a recording");
    // Whatever ships, so that tuning it never changes the sample.
    let rules = r#"{"mending_waits_seconds":30,"seconds_between_belts":20,"goods_sent_a_fall":10,"empty_deposit_percent":25,"goods_a_growth_point":5,"most_growth_points":10,"supply":{"goods_sent_percent":150,"goods_grown_percent":0,"metal_a_fall":5,"metal_saved":0},"grow":{"goods_sent_percent":50,"goods_grown_percent":50,"metal_a_fall":10,"metal_saved":0},"fortify":{"goods_sent_percent":100,"goods_grown_percent":0,"metal_a_fall":10,"metal_saved":30}}"#;
    recording.rules.settled = Some(serde_json::from_str(rules).expect("these are rules"));
    recording.rules.pad.health = 10_000;
    let shields = r#"[{"x":2000,"y":2000}]"#;
    recording.rules.shields.start = serde_json::from_str(shields).expect("these are places");
    let mut sim = recording.start().expect("it starts");
    let mut commands = recording.commands.iter().peekable();
    while sim.outcome().is_none() {
        while let Some(command) = commands.next_if(|command| command.step == sim.step()) {
            sim.command(command);
        }
        sim.advance();
    }
    let mut region = sim.settle().expect("it is won");
    let mut saves = vec![region.save("sample", recording.land)];
    let begins = region.step() + 50;
    region.set_priority(Priority::Grow);
    region.expect_fall(9, begins).expect("it fits");
    saves.push(region.save("sample", recording.land));
    // In the middle of a fall, when the administrator has metal.
    region.advance_to(begins + 100);
    saves.push(region.save("sample", recording.land));
    let path = format!("{}/tests/saves/settled.save", env!("CARGO_MANIFEST_DIR"));
    (path, saves)
}

/// The saves in a file. Each is two lines.
pub fn kept(path: &str) -> Vec<String> {
    let text = match fs::read_to_string(path) {
        Err(why) if why.kind() == ErrorKind::NotFound => String::new(),
        read => read.expect(path),
    };
    let lines: Vec<&str> = text.lines().collect();
    lines.chunks(2).map(|save| save.join("\n")).collect()
}

/// The version of every part of the saves in a file. They are the same all through a run.
pub fn versions(saves: &[String]) -> Vec<(String, Value)> {
    let Some(save) = saves.first() else {
        return Vec::new();
    };
    let (header, body) = parts(save);
    let sections = body.as_object().expect("the sections have names");
    let mut versions = vec![("save".to_owned(), header["version"].clone())];
    versions.extend(
        sections
            .iter()
            .map(|(name, section)| (name.clone(), section["version"].clone())),
    );
    versions
}

/// Whether a save opens, and still means the same. Saving it again shows a field that it lacks.
pub fn opens(save: &str) -> Result<Sim, String> {
    let (sim, land) = Sim::load(save).map_err(|why| why.to_string())?;
    if sim.save("sample", land) == save {
        Ok(sim)
    } else {
        Err("it is not the same when it is saved again".to_owned())
    }
}

/// The same as [`opens`], for a settled region.
pub fn settled_opens(save: &str) -> Result<Settled, String> {
    let (region, land) = Settled::load(save).map_err(|why| why.to_string())?;
    if region.save("sample", land) == save {
        Ok(region)
    } else {
        Err("it is not the same when it is saved again".to_owned())
    }
}

/// Every name and kind of value in the saves, and where it stands. Numbers all count as one.
pub fn all_contents(saves: &[String]) -> BTreeSet<String> {
    saves.iter().flat_map(|save| contents(save)).collect()
}

fn contents(save: &str) -> BTreeSet<String> {
    fn add(value: &Value, at: &str, to: &mut BTreeSet<String>) {
        match value {
            Value::Object(fields) => {
                for (name, value) in fields {
                    add(value, &format!("{at}/{name}"), to);
                }
            }
            Value::Array(items) => {
                for item in items {
                    add(item, &format!("{at}/-"), to);
                }
            }
            Value::String(text) => drop(to.insert(format!("{at}={text}"))),
            Value::Number(_) => drop(to.insert(format!("{at}=number"))),
            Value::Bool(_) => drop(to.insert(format!("{at}=yes or no"))),
            Value::Null => drop(to.insert(format!("{at}=nothing"))),
        }
    }
    let mut all = BTreeSet::new();
    add(&parts(save).1, "", &mut all);
    all
}

fn parts(save: &str) -> (Value, Value) {
    let (header, body) = save.split_once('\n').expect("a save has two lines");
    let read = |text| serde_json::from_str(text).expect("a save is JSON");
    (read(header), read(body))
}
