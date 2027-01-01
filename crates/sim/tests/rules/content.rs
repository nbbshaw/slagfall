use super::*;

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
        ("falls", "_slag\": 6", "_slag\": 3", "slag in fall 1"),
        ("falls", "_slag\": 2", "_slag\": 10", "slag in fall 2"),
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
        ("shields", "_cost\": 90", "_cost\": 0", "metal_cost"),
        (
            "shields",
            "blast_damage_per_size\": 15",
            "blast_damage_per_size\": 0",
            "blast_damage_per_size",
        ),
        ("beacon", "_cost\": 40", "_cost\": 0", "metal_cost"),
        (
            "walls",
            "false,\n  \"health\": 60",
            "true, \"health\": 0",
            "wall health",
        ),
        (
            "questions",
            "false,",
            "true, \"extra\": 1,",
            "unknown field `extra`",
        ),
        ("salvage", "[9, 6, 3]", "[9, 9, 3]", "rare_metal_per_size"),
        (
            "stages",
            "false,\n  \"falls_to_call\": 12",
            "true,\n  \"falls_to_call\": 0",
            "falls_to_call is 0",
        ),
        (
            "stages",
            "false,\n  \"falls_to_call\": 12,\n  \"last_fall\": 12",
            "true,\n  \"falls_to_call\": 12,\n  \"last_fall\": 101",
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

#[test]
fn questions_out_of_range_are_refused() {
    let refusal = |place: &str, value: serde_json::Value| {
        Rules::from_files(|name| {
            let mut file: serde_json::Value = serde_json::from_str(&content(name)).unwrap();
            if name == "questions" {
                file["on"] = true.into();
                *file.pointer_mut(place).unwrap() = value.clone();
            }
            file.to_string()
        })
        .err()
    };
    assert_eq!(refusal("/audit/fall", 4.into()), None, "as shipped");
    for (place, value, named) in [
        ("/audit/fall", 1.into(), "audit fall"),
        ("/audit/fall", 7.into(), "audit fall"),
        ("/audit/falls", 0.into(), "audit falls"),
        ("/audit/falls", 3.into(), "the last fall of the audit"),
        ("/audit/stake_metal", 0.into(), "stake_metal"),
        ("/audit/stake_metal", 10_001.into(), "stake_metal"),
    ] {
        let error = refusal(place, value).unwrap_or_else(|| panic!("{place} was accepted"));
        assert!(
            error.starts_with("questions.json: ") && error.contains(named),
            "{place}: {error}"
        );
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
                .replace("\"first_slag\": 6", "\"first_slag\": 8")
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
    assert_eq!(with("true").unwrap(), fall_loop_rules());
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

/// What the game ships with. Switching a feature on or off changes this list too.
#[test]
fn the_shipped_rules_have_the_features_of_this_build() {
    let file = |name: &str| -> serde_json::Value {
        serde_json::from_str(&shipped::shipped_content(name)).unwrap()
    };
    let on: Vec<&str> = Rules::FILES
        .into_iter()
        .filter(|name| file(name)["on"] == true)
        .collect();
    let build = "buildings upgrades beacon walls power waves guns lengths";
    let mut build: Vec<&str> = build.split(' ').collect();
    build.sort_by_key(|name| Rules::FILES.iter().position(|file| file == name));
    assert_eq!(on, build);
}

/// What this trial build plays by: the shipped rules with the changed copies in `data/trial/`.
#[test]
fn the_trial_rules_load_and_have_the_features_of_the_trial() {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../game/data/trial");
    let mut changed: Vec<String> = std::fs::read_dir(folder)
        .unwrap()
        .map(|file| file.unwrap().file_name().into_string().unwrap())
        .collect();
    changed.sort();
    assert_eq!(
        changed,
        ["hive.json", "lengths.json", "stages.json", "waves.json"]
    );
    let text = |name: &str| {
        std::fs::read_to_string(format!("{folder}/{name}.json"))
            .unwrap_or_else(|_| shipped::shipped_content(name))
    };
    let json = |text: String| serde_json::from_str::<serde_json::Value>(&text).unwrap();

    let rules = Rules::from_files(text).unwrap();
    for seed in [1, 143, 144, 145] {
        assert_eq!(rules.run_length(seed).unwrap().falls, 12);
    }
    let on: Vec<&str> = Rules::FILES
        .into_iter()
        .filter(|name| json(text(name))["on"] == true)
        .collect();
    let trial = "buildings upgrades beacon walls power guns lengths stages hive";
    let mut trial: Vec<&str> = trial.split(' ').collect();
    trial.sort_by_key(|name| Rules::FILES.iter().position(|file| file == name));
    assert_eq!(on, trial);

    // Apart from the switch and the lengths, the copies say what the shipped files say.
    for name in ["hive", "stages", "waves"] {
        let (mut shipped, trial) = (json(shipped::shipped_content(name)), json(text(name)));
        shipped["on"] = trial["on"].clone();
        assert_eq!(shipped, trial, "{name}");
    }
}
