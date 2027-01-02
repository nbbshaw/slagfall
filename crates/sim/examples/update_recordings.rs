//! Works out the checksum of every recording again, the examples in `FORMATS.md`, and the sample
//! saves if a `VERSION` was raised or a recording shows more:
//!
//!     cargo run -p slagfall-sim --example update_recordings
//!
//! Run it after a change that is meant to change results, and look at which files it changed. A
//! recording that you did not expect to move is a sign of a mistake.

#[path = "../tests/guide/mod.rs"]
mod guide;
#[path = "../tests/samples/mod.rs"]
mod samples;

use std::fs;

use slagfall_sim::{RECORDINGS, Replay};

fn main() {
    let folder = env!("CARGO_MANIFEST_DIR");
    for (name, text) in RECORDINGS {
        let recording = Replay::from_json(text).expect(name);
        let field = |checksum: &str| format!("\"checksum\": \"{checksum}\"");
        let old = field(&recording.checksum);
        assert_eq!(text.matches(&old).count(), 1, "{name} must hold {old} once");
        let new = text.replace(&old, &field(&recording.play().expect(name)));
        write(&format!("{folder}/tests/{name}"), text, &new);
    }

    for (path, new) in samples::samples() {
        update_samples(&path, &new, |save| samples::opens(save).is_ok());
    }
    let (path, new) = samples::settled_samples();
    update_samples(&path, &new, |save| samples::settled_opens(save).is_ok());

    let guide = guide::guide();
    let mut new: Vec<&(String, String)> = guide.commands.iter().chain(&guide.events).collect();
    let path = format!("{folder}/FORMATS.md");
    let old = fs::read_to_string(&path).expect("the guide can be read");
    let mut text = String::new();
    for line in old.lines() {
        let example = new
            .iter()
            .position(|(kind, _)| guide::type_of(line) == Some(kind));
        text += match example {
            Some(index) => &new.remove(index).1,
            None if line.starts_with("{\"seed\":") => &guide.snapshot,
            None if line.starts_with("{\"kinds\":") => &guide.buildings,
            None if line.starts_with("{\"id\":") && line.contains("half_turned") => &guide.site,
            None if line.starts_with("{\"id\":") && line.contains("\"built\":") => &guide.memorial,
            None if line.starts_with("{\"id\":") && line.contains("\"mortar\":{") => &guide.mortar,
            None if line.starts_with("{\"shells\":") => &guide.mortars,
            None if line.starts_with("{\"id\":") => &guide.person,
            None if line.starts_with("{\"crew_speed_per_second\":") => &guide.upgrades,
            None if line.starts_with("{\"metal_cost\":") && line.contains("\"rations\":") => {
                &guide.hiring
            }
            None if line.starts_with("{\"metal_cost\":") && line.contains("\"metal_floor\":") => {
                &guide.menders
            }
            None if line.starts_with("{\"metal_cost\":") && line.contains("ready_seconds") => {
                &guide.fighters
            }
            None if line.starts_with("{\"metal_cost\":") && line.contains("\"shove\":") => {
                &guide.rams
            }
            None if line.starts_with("{\"metal_cost\":") => &guide.beacon,
            None if line.starts_with("{\"stops_within\":") => &guide.lobbers,
            None if line.starts_with("{\"upgrades\":") => &guide.lasting,
            None if line.starts_with("{\"level\":") => &guide.levels,
            None if line.starts_with("{\"deposits\":") => &guide.chains,
            None if line.starts_with("{\"max_health\":") => &guide.walls,
            None if line.starts_with("{\"open\":") => &guide.questions,
            None if line.starts_with("{\"supply\":") => &guide.power,
            None if line.starts_with("{\"metal_per_tile\":") => &guide.roads,
            None if line.starts_with("{\"nests\":") => &guide.hive,
            None if line.starts_with("{\"truck_metal_cost\":") => &guide.trucks,
            None if line.starts_with("{\"from_fall\":") => &guide.vents,
            None if line.starts_with("{\"goods\":") && line.contains("\"first_fall\":") => {
                &guide.supply_orders
            }
            None if line.starts_with("{\"goods\":") => &guide.charges,
            None if line.starts_with("{\"laid\":") => &guide.mines,
            None if line.starts_with("{\"coming\":") => &guide.waves,
            None if line.starts_with("{\"card\":") => &guide.trainings,
            None if line.starts_with("{\"metal\":") => &guide.load,
            None => line,
        };
        text.push('\n');
    }
    write(&path, &old, &text);
    for (_, text) in new {
        println!("Add this example to FORMATS.md, and explain it: {text}");
    }
}

fn update_samples(path: &str, new: &[String], opens: impl Fn(&str) -> bool) {
    let old = samples::kept(path);
    let raised = samples::versions(&old) != samples::versions(new);
    let fine = old.iter().all(|save| opens(save));
    let wider = !samples::all_contents(new).is_subset(&samples::all_contents(&old));
    // Saves that no longer open stay, so that a test asks for a new `VERSION`.
    if raised || (fine && wider) {
        write(path, "", &(new.join("\n") + "\n"));
    }
}

fn write(path: &str, old: &str, new: &str) {
    if old == new {
        println!("Same: {path}");
    } else {
        fs::write(path, new).expect("the file can be written");
        println!("Changed: {path}");
    }
}
