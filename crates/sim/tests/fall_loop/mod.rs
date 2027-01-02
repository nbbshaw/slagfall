//! The shipped numbers without the features that have a switch, for tests that switch on what they
//! need. They go on testing the same when the game ships with more features on.

use slagfall_sim::Rules;

use crate::shipped::shipped_content;

/// The text of a content file in `game/data/`, with the feature in it switched off.
pub fn content(name: &str) -> String {
    let text = shipped_content(name);
    match name {
        // Part of the fall loop since the Defend build.
        "beacon" => text,
        // Two of its rules have no switch. They are off at 0.
        "salvage" => {
            let mut text = text.replace("\"on\": true", "\"on\": false");
            for name in ["metal_beside_rare_percent", "scrap_percent"] {
                let name = format!("\"{name}\": ");
                let start = text.find(&name).expect("the rule is in salvage.json") + name.len();
                let digits = text[start..].find(|c: char| !c.is_ascii_digit()).unwrap();
                text.replace_range(start..start + digits, "0");
            }
            text
        }
        _ => text
            .replace("\"on\": true", "\"on\": false")
            .replace("\"only_ordered\": true", "\"only_ordered\": false"),
    }
}

pub fn fall_loop_rules() -> Rules {
    Rules::from_files(content).unwrap()
}
