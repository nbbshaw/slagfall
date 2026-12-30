//! The sample saves in `tests/saves/`, one file for each recording.

use std::collections::BTreeSet;
use std::fs;
use std::io::ErrorKind;

use serde_json::Value;
use slagfall_sim::{Event, RECORDINGS, Replay, Sim};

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
