use super::*;
use crate::shipped::content;

#[test]
fn bad_content_is_named_in_the_error() {
    for (file, from, to, named) in [
        (
            "phases",
            "\"fall_seconds\": 30",
            "\"fall_seconds\": 0",
            "fall_seconds",
        ),
        (
            "phases",
            "[20, 60, 55, 50, 45, 40]",
            "[]",
            "length of calm_seconds",
        ),
        ("phases", "[20,", "[0,", "calm_seconds is 0"),
        (
            "phases",
            "canyon\": 110",
            "canyon\": 9",
            "calm_percent for canyon",
        ),
        ("falls", "_radius\": 768", "_radius\": 4097", "zone_radius"),
        ("falls", "_slag\": 8", "_slag\": 3", "slag in fall 1"),
        ("falls", "_slag\": 2", "_slag\": 9", "slag in fall 2"),
        (
            "falls",
            "_percent\": 60",
            "_percent\": 101",
            "near_pad_percent",
        ),
        (
            "crews",
            "_second\": 384",
            "_second\": 0",
            "speed_per_second",
        ),
        ("crews", "_cost\": 30", "_cost\": 10001", "treatment_cost"),
        ("shields", "_cost\": 60", "_cost\": 0", "metal_cost"),
        (
            "shields",
            "{",
            "{\"blast_damage_per_size\": 0,",
            "blast_damage_per_size",
        ),
        (
            "beacon",
            "false,\n  \"metal_cost\": 40",
            "true, \"metal_cost\": 0",
            "metal_cost",
        ),
        (
            "questions",
            "false,",
            "true, \"extra\": 1,",
            "unknown field `extra`",
        ),
        (
            "questions",
            "false,\n  \"house_vote\": {\n    \"fall\": 2",
            "true,\n  \"house_vote\": {\n    \"fall\": 4",
            "a calm each",
        ),
        (
            "questions",
            "false,\n  \"house_vote\": {\n    \"fall\": 2",
            "true,\n  \"house_vote\": {\n    \"fall\": 1",
            "house_vote fall",
        ),
        ("salvage", "[9, 6, 3]", "[9, 9, 3]", "rare_metal_per_size"),
        (
            "stages",
            "false,\n  \"falls_to_call\": 3",
            "true,\n  \"falls_to_call\": 0",
            "falls_to_call is 0",
        ),
        (
            "stages",
            "false,\n  \"falls_to_call\": 3,\n  \"last_fall\": 12",
            "true,\n  \"falls_to_call\": 3,\n  \"last_fall\": 101",
            "last_fall is 101",
        ),
        // Not a number out of range, but a file that does not fit.
        ("phases", "\"calm_seconds\"", "\"calm_secs\"", "calm_secs"),
        ("pad", "\"health\"", "\"healthy\"", "healthy"),
        ("falls", "_radius\": 768", "_radius\": 7.5", "7.5"),
        (
            "falls",
            "{",
            "{\"near_pad_percent\": 1,",
            "near_pad_percent is given twice",
        ),
        (
            "crews",
            "{",
            "{\"on\": true, \"on\": false,",
            "on is given twice",
        ),
    ] {
        assert!(content(file).contains(from), "{file} has no {from}");
        let error = Rules::from_files(|name| match name == file {
            true => content(name).replacen(from, to, 1),
            false => content(name),
        })
        .unwrap_err();
        assert!(error.starts_with(&format!("{file}.json: ")), "{error}");
        assert!(error.contains(named), "{error}");
    }
}

/// The questions add up falls, so a count of falls out of range must be refused before that.
#[test]
fn falls_beyond_counting_are_refused_without_overflow() {
    let huge = u32::MAX.to_string();
    let error = Rules::from_files(|name| {
        let mut file: serde_json::Value = serde_json::from_str(&content(name)).unwrap();
        match name {
            "falls" => file["count"] = u32::MAX.into(),
            "questions" => {
                file["on"] = true.into();
                file["audit"]["falls"] = u32::MAX.into();
            }
            _ => {}
        }
        file.to_string()
    })
    .unwrap_err();
    assert!(error.starts_with("falls.json: count"), "{error}");
    assert!(error.contains(&huge), "{error}");
}

/// With stages on, a run can have more falls than `count` in `falls.json` says.
#[test]
fn the_slag_must_fit_every_fall_that_stages_allow() {
    let check = |last_fall: u32| {
        Rules::from_files(|name| match name {
            // From fall 6 on, this is more than the zones can hold.
            "falls" => content(name)
                .replace("\"extra_slag\": 2", "\"extra_slag\": 4")
                .replace("\"count\": 6", "\"count\": 5"),
            "stages" => content(name)
                .replace("false", "true")
                .replace("12", &last_fall.to_string()),
            _ => content(name),
        })
    };
    assert!(check(5).is_ok());
    let error = check(6).unwrap_err();
    assert!(error.starts_with("falls.json: "), "{error}");
    assert!(error.contains("slag in fall 6"), "{error}");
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
    assert_eq!(with("true").unwrap(), shipped_rules());
    // The game cannot do without a pad, so leaving it out is an error.
    let error = with("false").unwrap_err();
    assert!(
        error.contains("pad.json: the game cannot do without"),
        "{error}"
    );
    assert!(with("1").unwrap_err().starts_with("pad.json"));
}

#[test]
fn every_content_file_is_read_once() {
    let read = std::cell::RefCell::new(Vec::new());
    Rules::from_files(|name| {
        read.borrow_mut().push(name.to_owned());
        content(name)
    })
    .unwrap();
    assert_eq!(read.into_inner(), Rules::FILES);
}
