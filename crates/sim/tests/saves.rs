//! Checks that saves made earlier still open.

mod samples;

use samples::{all_contents, kept, opens, samples, settled_opens, settled_samples, versions};

const UPDATE: &str = "Run: cargo run -p slagfall-sim --example update_recordings";

/// A save from an earlier build opens in this one, unless a `VERSION` in it was raised since. If
/// this fails, what a save holds has changed, and some `VERSION` must say so.
#[test]
fn saves_with_the_same_versions_still_open() {
    for (path, new) in samples() {
        for mut sim in still_open(&path, &new, opens) {
            while sim.outcome().is_none() {
                sim.advance();
            }
        }
    }
}

#[test]
fn settled_regions_with_the_same_versions_still_open() {
    let (path, new) = settled_samples();
    for mut region in still_open(&path, &new, settled_opens) {
        region.advance_to(region.step() + 10_000);
    }
}

/// Opens every save in a file, and checks that it shows all that `new` does.
fn still_open<T>(path: &str, new: &[String], opens: fn(&str) -> Result<T, String>) -> Vec<T> {
    let old = kept(path);
    assert_eq!(
        versions(&old),
        versions(new),
        "{path} has other versions. {UPDATE}"
    );
    let missing = &all_contents(new) - &all_contents(&old);
    let open = old.iter().map(|save| {
        opens(save).unwrap_or_else(|why| {
            panic!(
                "{path}: {why}\nRaise the VERSION of the feature whose saved state or rules changed"
            )
        })
    });
    let open = open.collect();
    assert!(missing.is_empty(), "{path} lacks {missing:?}. {UPDATE}");
    open
}
