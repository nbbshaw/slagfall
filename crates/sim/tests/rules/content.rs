use super::*;
use crate::shipped::content;

#[test]
fn bad_content_is_named_in_the_error() {
    for (from, to, named) in [
        (
            "\"fall_seconds\": 30",
            "\"fall_seconds\": 0",
            "fall_seconds",
        ),
        (
            "\"zone_radius\": 768",
            "\"zone_radius\": 4097",
            "zone_radius",
        ),
        ("per_second\": 384", "per_second\": 0", "speed_per_second"),
        ("\"calm_seconds\"", "\"calm_secs\"", "calm_secs"),
        ("\"first_slag\": 8", "\"first_slag\": 3", "slag in fall 1"),
        ("\"extra_slag\": 2", "\"extra_slag\": 9", "slag in fall 2"),
        ("_percent\": 60", "_percent\": 101", "near_pad_percent"),
        ("[9, 6, 3]", "[9, 9, 3]", "rare_metal_per_size"),
        ("\"metal_cost\": 60", "\"metal_cost\": 0", "metal_cost"),
        (
            "_cost\": 30,\n  \"gather",
            "_cost\": 10001,\n  \"gather",
            "treatment_cost",
        ),
    ] {
        assert!(Rules::FILES.iter().any(|name| content(name).contains(from)));
        let error = Rules::from_files(|name| content(name).replace(from, to)).unwrap_err();
        assert!(error.contains(named), "{error}");
    }
}

/// Clippy catches decimal sums and most ways to read the clock. This catches the rest.
#[test]
fn no_source_file_uses_decimal_types_or_the_clock() {
    let mut folders = vec![concat!(env!("CARGO_MANIFEST_DIR"), "/src").into()];
    let mut files = 0;
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir::<std::path::PathBuf>(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            for banned in ["f32", "f64", "UNIX_EPOCH"] {
                assert!(!text.contains(banned), "{banned} in {path:?}");
            }
            files += 1;
        }
    }
    assert!(files > 15, "{files}");
}

#[test]
fn a_content_file_that_is_not_json_is_named() {
    let error = Rules::from_files(|_| "{".into()).unwrap_err();
    assert!(error.starts_with("phases.json"), "{error}");
}

#[test]
fn a_content_file_can_switch_its_feature_off() {
    let with = |on: &str| {
        Rules::from_files(|name| match name {
            "pad" => content(name).replacen('{', &format!("{{\"on\": {on},"), 1),
            _ => content(name),
        })
    };
    assert_eq!(with("true").unwrap(), rules());
    // The game cannot do without a pad, so leaving it out is an error.
    let error = with("false").unwrap_err();
    assert!(error.contains("missing field `pad`"), "{error}");
    assert!(with("1").unwrap_err().starts_with("pad.json"));
}
