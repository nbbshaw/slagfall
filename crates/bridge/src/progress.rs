//! `SlagfallProgress`, which keeps what lasts from one run to the next in a file. "Between runs"
//! in `FORMATS.md` of `crates/sim` describes it.

use std::path::PathBuf;

use godot::prelude::*;
use serde_json::Value;
use slagfall_sim::{Carried, Record, Rules, Sim};

use crate::save_file;
use crate::sim::{BUILD, SlagfallSim, on_disk, problem, read_rules};
use crate::to_godot::to_dictionary;

#[derive(GodotClass)]
#[class(init, base = RefCounted)]
pub(crate) struct SlagfallProgress {
    /// `None` until a file was opened, and while the one there must not be touched.
    kept: Option<Kept>,
}

/// A record and its file, which always hold the same.
struct Kept {
    path: PathBuf,
    record: Record,
}

impl Kept {
    /// Gives the record in the file, or a new one, and the word for what was wrong if anything was.
    fn open(path: PathBuf) -> (Option<Self>, &'static str) {
        let opened = match save_file::open_carefully(&path, Record::load) {
            Err(_) => return (None, "unreadable"),
            Ok(Err(_)) => return (None, "other_version"),
            Ok(Ok(opened)) => opened,
        };
        let word = match (&opened.found, opened.was_damaged) {
            (_, false) => "",
            (Some(_), true) => "restored",
            (None, true) => "damaged",
        };
        let record = opened.found.unwrap_or_default();
        // At once, or the damaged file would be found again the next time.
        if opened.was_damaged && save_file::write(&path, &record.save(BUILD)).is_err() {
            return (None, "unreadable");
        }
        (Some(Self { path, record }), word)
    }

    /// Keeps the change only if it is safely in the file.
    fn change(&mut self, record: Record) -> std::io::Result<()> {
        save_file::write(&self.path, &record.save(BUILD))?;
        self.record = record;
        Ok(())
    }

    fn count(&mut self, rules: &Rules, sim: &Sim) -> std::io::Result<()> {
        let mut record = self.record.clone();
        if record.count(rules, sim) {
            self.change(record)
        } else {
            Ok(())
        }
    }
}

impl SlagfallProgress {
    /// Without a record the run has nothing and never counts.
    pub(crate) fn carry(&self, rules: &Rules, danger: u32) -> Result<Carried, String> {
        match &self.kept {
            Some(kept) => kept.record.carry(rules, danger),
            None => Ok(Carried::default()),
        }
    }
}

#[godot_api]
impl SlagfallProgress {
    /// Returns an empty text, or `restored`, `damaged`, `other_version` or `unreadable`.
    #[func]
    fn open(&mut self, path: GString) -> GString {
        self.kept = None;
        // A game without the feature must not leave a file, or move one that is there.
        match read_rules() {
            Ok(rules) if rules.lasting.is_some() => {}
            _ => return GString::new(),
        }
        let (kept, word) = Kept::open(on_disk(&path));
        if !word.is_empty() {
            godot_warn!("Opening {path} gave: {word}");
        }
        self.kept = kept;
        GString::from(word)
    }

    #[func]
    fn view(&self) -> VarDictionary {
        let (Some(kept), Ok(rules)) = (&self.kept, read_rules()) else {
            return VarDictionary::new();
        };
        let view = kept.record.view(&rules);
        view.map_or_else(VarDictionary::new, |view| to_dictionary(&view))
    }

    /// For a run that is over, or that the player gives up now.
    #[func]
    fn count_run(&mut self, sim: Gd<SlagfallSim>) -> GString {
        let sim = sim.bind();
        match (&mut self.kept, sim.sim(), read_rules()) {
            (Some(kept), Some(sim), Ok(rules)) => problem(kept.count(&rules, sim)),
            _ => GString::new(),
        }
    }

    #[func]
    fn pick(&mut self, upgrade: GString) -> GString {
        let (Some(kept), Ok(rules)) = (&mut self.kept, read_rules()) else {
            return GString::from("no_pick_waiting");
        };
        let Ok(upgrade) = serde_json::from_value(Value::from(upgrade.to_string())) else {
            return GString::from("not_offered");
        };
        let mut record = kept.record.clone();
        match record.pick(&rules, upgrade) {
            Ok(()) => problem(kept.change(record)),
            Err(why) => {
                let word = serde_json::to_value(why).unwrap_or_default();
                GString::from(word.as_str().unwrap_or_default())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use slagfall_sim::{Land, Record, Rules, Sim};

    use super::Kept;
    use crate::save_file;

    fn place(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("slagfall-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir(&folder).unwrap();
        folder.join("progress.save")
    }

    /// The rules the game ships with, with lasting upgrades on and a pad that nothing harms.
    fn rules() -> Rules {
        let mut rules = Rules::from_files(|name| {
            let folder = env!("CARGO_MANIFEST_DIR");
            let text = fs::read_to_string(format!("{folder}/../../game/data/{name}.json"));
            let text = text.unwrap();
            match name {
                "lasting" => text.replacen("\"on\": false", "\"on\": true", 1),
                // They need waves, which are taken out below.
                "fighters" => text.replacen("\"on\": true", "\"on\": false", 1),
                _ => text,
            }
        })
        .unwrap();
        rules.pad.damage_per_size = 0;
        (rules.waves, rules.guns) = (None, None);
        rules
    }

    /// A run that is far enough to count when it is given up.
    fn long_run(kept: &Kept) -> Sim {
        let carried = kept.record.carry(&rules(), 0).unwrap();
        let mut sim = Sim::start_with(1, rules(), Land::Flat.region(1), carried).unwrap();
        while sim.snapshot().fall < 3 {
            sim.advance();
        }
        sim
    }

    #[test]
    fn what_changes_is_in_the_file_or_does_not_change() {
        let path = place("progress-changes");
        let mut kept = Kept::open(path.clone()).0.unwrap();
        let run = long_run(&kept);
        kept.count(&rules(), &run).unwrap();
        assert_ne!(kept.record, Record::default());
        assert_eq!(Kept::open(path.clone()).0.unwrap().record, kept.record);
        // Counted again, it changes nothing and writes nothing.
        let written = fs::read(&path).unwrap();
        fs::remove_file(&path).unwrap();
        kept.count(&rules(), &run).unwrap();
        assert!(!path.exists());

        // While the disk refuses, a run stays uncounted and can be counted later.
        fs::write(&path, &written).unwrap();
        let before = kept.record.clone();
        let blocked = path.with_extension("save.new");
        fs::create_dir(&blocked).unwrap();
        let next = long_run(&kept);
        assert!(kept.count(&rules(), &next).is_err());
        assert_eq!(kept.record, before);
        assert_eq!(fs::read(&path).unwrap(), written);
        fs::remove_dir(&blocked).unwrap();
        kept.count(&rules(), &next).unwrap();
        assert_ne!(kept.record, before);
    }

    #[test]
    fn a_damaged_record_is_put_aside_once_and_the_player_hears_what_is_left() {
        let path = place("progress-damaged");
        let mut kept = Kept::open(path.clone()).0.unwrap();
        let run = long_run(&kept);
        kept.count(&rules(), &run).unwrap();
        let good = kept.record.clone();
        fs::rename(&path, path.with_extension("save.old")).unwrap();
        fs::write(&path, "x").unwrap();
        for word in ["restored", ""] {
            let (kept, said) = Kept::open(path.clone());
            assert_eq!(said, word);
            assert_eq!(kept.unwrap().record, good);
        }
        assert_eq!(fs::read(path.with_extension("save.damaged")).unwrap(), b"x");

        fs::write(&path, "y").unwrap();
        fs::write(path.with_extension("save.old"), "z").unwrap();
        for word in ["damaged", ""] {
            let (kept, said) = Kept::open(path.clone());
            assert_eq!(said, word);
            assert_eq!(kept.unwrap().record, Record::default());
        }
    }

    #[test]
    fn a_record_from_a_newer_build_is_left_alone() {
        let path = place("progress-newer");
        save_file::write(&path, &Record::default().save("test")).unwrap();
        let newer = Record::default()
            .save("test")
            .replacen("\"version\":1", "\"version\":2", 1);
        save_file::write(&path, &newer).unwrap();
        let (kept, word) = Kept::open(path.clone());
        assert!(kept.is_none());
        assert_eq!(word, "other_version");
        assert_eq!(fs::read_to_string(&path).unwrap(), newer);
    }

    #[test]
    fn a_record_that_the_disk_does_not_give_is_left_alone() {
        let path = place("progress-held");
        // A folder cannot be read as a file.
        fs::create_dir(&path).unwrap();
        let (kept, word) = Kept::open(path.clone());
        assert!(kept.is_none());
        assert_eq!(word, "unreadable");
        assert!(path.is_dir() && !path.with_extension("save.damaged").exists());
    }

    #[test]
    fn opening_nothing_leaves_no_file() {
        let path = place("progress-none");
        let (kept, word) = Kept::open(path.clone());
        assert!(kept.is_some() && !path.exists());
        assert_eq!(word, "");
    }
}
