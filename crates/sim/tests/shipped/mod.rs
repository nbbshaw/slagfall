//! The rules the game ships with, for any test.

use slagfall_sim::Rules;

/// The text of a content file in `game/data/`, named without `.json`.
pub fn shipped_content(name: &str) -> String {
    let path = format!("{}/../../game/data/{name}.json", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&path).unwrap_or_else(|why| panic!("{path}: {why}"))
}

pub fn shipped_rules() -> Rules {
    Rules::from_files(shipped_content).unwrap()
}
