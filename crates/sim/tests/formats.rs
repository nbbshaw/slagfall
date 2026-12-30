//! Pins the exact messages the interface, art and sound build against. `FORMATS.md` shows them.

use serde::Serialize;
use slagfall_sim::{Command, Event, Rules, Sim};

const RULES: &str = include_str!("../../../game/data/fall_loop.json");
const FORMATS: &str = include_str!("../FORMATS.md");

/// Every example in the guide must be something the simulation really accepts or says.
fn assert_in_guide(message: &impl Serialize) {
    let text = serde_json::to_string(message).unwrap();
    assert!(FORMATS.contains(&text), "missing from FORMATS.md:\n{text}");
}

fn command(text: &str) -> Command {
    serde_json::from_str(text).unwrap()
}

#[test]
fn the_guide_shows_the_real_messages() {
    let mut sim = Sim::new(42, Rules::from_json(RULES).unwrap()).unwrap();
    assert_in_guide(&sim.snapshot());

    let order = command(r#"{"step":0,"type":"move_crew","crew":1,"x":7800,"y":8192}"#);
    assert_in_guide(&order);
    let mut events = sim.command(&order);
    events.extend(sim.command(&command(
        r#"{"step":0,"type":"move_crew","crew":9,"x":0,"y":0}"#,
    )));
    events.extend((0..2300).flat_map(|_| sim.advance()));

    let mut seen: Vec<&Event> = Vec::new();
    for event in &events {
        let kind = std::mem::discriminant(&event.kind);
        if !seen
            .iter()
            .any(|known| std::mem::discriminant(&known.kind) == kind)
        {
            seen.push(event);
            assert_in_guide(event);
        }
    }
    assert_eq!(seen.len(), 6, "an event has no example: {seen:?}");
}

#[test]
fn a_command_that_cannot_be_read_is_refused() {
    let mut sim = Sim::new(42, Rules::from_json(RULES).unwrap()).unwrap();
    for text in [
        "",
        "{}",
        r#"{"step":0,"type":"dance"}"#,
        r#"{"step":0,"type":"move_crew","x":1,"y":1}"#,
        r#"{"step":0,"type":"move_crew","crew":1,"x":3000000000,"y":1}"#,
        r#"{"step":0,"type":"move_crew","crew":1,"x":1.5,"y":1}"#,
    ] {
        let events = serde_json::to_string(&sim.command_json(text)).unwrap();
        let refused = r#"[{"step":0,"type":"order_refused","reason":"not_understood"}]"#;
        assert_eq!(events, refused, "{text}");
    }
}
