//! Pins the exact messages the interface, art and sound build against. `FORMATS.md` shows them.

mod guide;
mod shipped;

use guide::to_text;
use shipped::shipped_rules;
use slagfall_planet::Region;
use slagfall_sim::Sim;

const FORMATS: &str = include_str!("../FORMATS.md");

/// How many types of event there are.
const EVENT_TYPES: usize = 219;
const COMMAND_TYPES: usize = 58;

#[test]
fn the_guide_shows_the_real_messages() {
    let guide = guide::guide();
    assert_eq!(guide.commands.len(), COMMAND_TYPES, "{:?}", guide.commands);
    assert_eq!(guide.events.len(), EVENT_TYPES, "{:?}", guide.events);

    let messages = guide.commands.iter().chain(&guide.events);
    let lines = messages.map(|(_, text)| text).chain([
        &guide.snapshot,
        &guide.buildings,
        &guide.site,
        &guide.chains,
        &guide.person,
        &guide.upgrades,
        &guide.beacon,
        &guide.walls,
        &guide.questions,
        &guide.power,
        &guide.roads,
        &guide.hive,
        &guide.trucks,
        &guide.vents,
        &guide.charges,
        &guide.memorial,
        &guide.waves,
        &guide.load,
        &guide.hiring,
        &guide.levels,
        &guide.fighters,
        &guide.rams,
        &guide.mortar,
        &guide.mortars,
        &guide.trainings,
        &guide.lobbers,
        &guide.lasting,
        &guide.menders,
        &guide.mines,
        &guide.supply_orders,
    ]);
    let missing: Vec<&String> = lines.filter(|text| !FORMATS.contains(*text)).collect();
    assert!(
        missing.is_empty(),
        "run `cargo run -p slagfall-sim --example update_recordings`, for {missing:#?}"
    );
}

#[test]
fn a_command_that_cannot_be_read_is_refused() {
    let rules = shipped_rules();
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
