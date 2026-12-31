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
        _ => text.replacen("\"on\": true", "\"on\": false", 1),
    }
}

pub fn fall_loop_rules() -> Rules {
    Rules::from_files(content).unwrap()
}
