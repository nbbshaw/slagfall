//! Checks that saves made earlier still open.

mod samples;

use samples::{kept, samples, versions};
use slagfall_sim::Sim;

/// A save from an earlier build opens in this one, unless a `VERSION` in it was raised since. If
/// this fails, what a save holds has changed, and some `VERSION` must say so.
#[test]
fn saves_with_the_same_versions_still_open() {
    for (path, new) in samples() {
        let old = kept(&path);
        let same = old.len() == new.len()
            && old
                .iter()
                .zip(&new)
                .all(|(old, new)| versions(old) == versions(new));
        assert!(
            same,
            "{path} has other versions. Run: cargo run -p slagfall-sim --example update_recordings"
        );
        for save in old {
            let (mut sim, _) = Sim::load(&save).unwrap_or_else(|why| {
                panic!("{path}: {why}\nRaise the VERSION of the feature whose saved state or rules changed")
            });
            while sim.outcome().is_none() {
                sim.advance();
            }
        }
    }
}
