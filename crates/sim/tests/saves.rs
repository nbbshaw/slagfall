//! Checks that saves made earlier still open.

mod samples;

use samples::{all_contents, kept, opens, samples, versions};

const UPDATE: &str = "Run: cargo run -p slagfall-sim --example update_recordings";

/// A save from an earlier build opens in this one, unless a `VERSION` in it was raised since. If
/// this fails, what a save holds has changed, and some `VERSION` must say so.
#[test]
fn saves_with_the_same_versions_still_open() {
    for (path, new) in samples() {
        let old = kept(&path);
        assert_eq!(
            versions(&old),
            versions(&new),
            "{path} has other versions. {UPDATE}"
        );
        for save in &old {
            let mut sim = opens(save).unwrap_or_else(|why| {
                panic!("{path}: {why}\nRaise the VERSION of the feature whose saved state or rules changed")
            });
            while sim.outcome().is_none() {
                sim.advance();
            }
        }
        let missing = &all_contents(&new) - &all_contents(&old);
        assert!(missing.is_empty(), "{path} lacks {missing:?}. {UPDATE}");
    }
}
