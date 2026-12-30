//! The sample saves in `tests/saves/`, one file for each recording.

use std::fs;
use std::io::ErrorKind;

use serde_json::Value;
use slagfall_sim::{Land, RECORDINGS, Replay};

/// Far enough apart to keep the files small.
const EVERY: u32 = 1111;

/// Where a sample is, and the save that this version makes for each moment in it.
pub fn samples() -> impl Iterator<Item = (String, Vec<String>)> {
    RECORDINGS.iter().map(|(name, text)| {
        let mut saves = Vec::new();
        let recording = Replay::from_json(text).expect(name);
        let see = |sim: &slagfall_sim::Sim, _: &[slagfall_sim::Event]| {
            if sim.step() / EVERY == saves.len() as u32 {
                saves.push(sim.save("sample", Land::Flat));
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

/// The version of every part of a save.
pub fn versions(save: &str) -> Vec<(String, Value)> {
    let (header, body) = save.split_once('\n').expect("a save has two lines");
    let header: Value = serde_json::from_str(header).expect("the header is JSON");
    let body: Value = serde_json::from_str(body).expect("the sections are JSON");
    let sections = body.as_object().expect("the sections have names");
    let mut versions = vec![("save".to_owned(), header["version"].clone())];
    versions.extend(
        sections
            .iter()
            .map(|(name, section)| (name.clone(), section["version"].clone())),
    );
    versions
}
