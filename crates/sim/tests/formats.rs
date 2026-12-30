//! Pins the exact messages the interface, art and sound build against. `FORMATS.md` shows them.

use serde::Serialize;
use slagfall_planet::Region;
use slagfall_sim::{Replay, Rules, Sim};

const RULES: &str = include_str!("../../../game/data/fall_loop.json");
const CHECK: &str = include_str!("platform_check.json");
const FORMATS: &str = include_str!("../FORMATS.md");

/// How many types of event there are.
const EVENT_TYPES: usize = 21;
const COMMAND_TYPES: usize = 7;

/// A step in the first fall when slag is both waiting and on the ground.
const SNAPSHOT_AT: u32 = 2100;

fn to_text(message: &impl Serialize) -> String {
    serde_json::to_string(message).unwrap()
}

/// The recorded run gives and causes at least one of everything, so the guide takes its
/// examples from there. To update the guide, copy the lines this test prints.
#[test]
fn the_guide_shows_the_real_messages() {
    let check = Replay::from_json(CHECK).unwrap();
    let mut commands = Vec::new();
    let mut events = Vec::new();
    let mut snapshot = String::new();
    let first_of_each_type = |list: &mut Vec<(String, String)>, text: String| {
        let kind = text.split('"').nth(5).unwrap().to_owned();
        if !list.iter().any(|(known, _)| *known == kind) {
            list.push((kind, text));
        }
    };
    for command in &check.commands {
        first_of_each_type(&mut commands, to_text(command));
    }
    check
        .watch(|sim, seen| {
            for event in seen {
                first_of_each_type(&mut events, to_text(event));
            }
            if sim.step() == SNAPSHOT_AT {
                // One of each is enough to show. The last pile is the newest slag.
                let mut view = sim.snapshot();
                view.crews.truncate(1);
                view.zones.truncate(1);
                view.piles.drain(..view.piles.len() - 1);
                snapshot = to_text(&view);
            }
        })
        .unwrap();
    assert_eq!(commands.len(), COMMAND_TYPES, "{commands:?}");
    assert_eq!(events.len(), EVENT_TYPES, "{events:?}");

    let lines = commands.iter().chain(&events).map(|(_, text)| text);
    let missing: Vec<&String> = lines
        .chain([&snapshot])
        .filter(|text| !FORMATS.contains(*text))
        .collect();
    for text in &missing {
        println!("{text}");
    }
    assert!(missing.is_empty(), "FORMATS.md needs the lines above");
}

#[test]
fn a_command_that_cannot_be_read_is_refused() {
    let rules = Rules::from_json(RULES).unwrap();
    let mut sim = Sim::new(42, rules, Region::flat()).unwrap();
    for text in [
        "",
        "{}",
        r#"{"step":0,"type":"dance"}"#,
        r#"{"step":0,"type":"move_crew","x":1,"y":1}"#,
        r#"{"step":0,"type":"move_crew","crew":1,"x":3000000000,"y":1}"#,
        r#"{"step":0,"type":"move_crew","crew":1,"x":1.5,"y":1}"#,
    ] {
        let events = to_text(&sim.command_json(text));
        let refused = r#"[{"step":0,"type":"order_refused","reason":"not_understood"}]"#;
        assert_eq!(events, refused, "{text}");
    }
}
