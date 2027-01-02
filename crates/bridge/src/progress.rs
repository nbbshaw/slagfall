//! `SlagfallProgress`, which keeps what lasts from one run to the next in a file. "Between runs"
//! in `FORMATS.md` of `crates/sim` describes it.

use std::path::{Path, PathBuf};

use godot::prelude::*;
use serde_json::Value;
use slagfall_sim::{Carried, LoadError, Record, Rules, Sim};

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
        let (record, word) = match save_file::read_carefully(&path, Record::load) {
            Err(_) => return (None, "unreadable"),
            Ok(None) => (Record::default(), ""),
            Ok(Some(Ok(record))) => (record, ""),
            Ok(Some(Err(LoadError::OtherVersion(_)))) => return (None, "other_version"),
            Ok(Some(Err(LoadError::Damaged(_)))) => match start_again(&path) {
                Ok(record) => (record, "damaged"),
                Err(_) => return (None, "unreadable"),
            },
        };
        (Some(Self { path, record }), word)
    }

    /// Keeps the change only if it is safely in the file.
    fn change(&mut self, record: Record) -> std::io::Result<()> {
        save_file::write(&self.path, &record.save(BUILD))?;
        self.record = record;
        Ok(())
    }

    fn count(&mut self, sim: &Sim) -> std::io::Result<()> {
        let mut record = self.record.clone();
        if record.count(sim) {
            self.change(record)
        } else {
            Ok(())
        }
    }
}

/// Written at once, or the damaged file would be found again the next time.
fn start_again(path: &Path) -> std::io::Result<Record> {
    save_file::put_aside(path)?;
    let record = Record::default();
    save_file::write(path, &record.save(BUILD))?;
    Ok(record)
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
    /// Returns an empty text, or `damaged`, `other_version` or `unreadable`.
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
            godot_warn!("{path} was not opened: {word}");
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
        match (&mut self.kept, sim.sim()) {
            (Some(kept), Some(sim)) => problem(kept.count(sim)),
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

    use slagfall_sim::Record;

    use super::Kept;
    use crate::save_file;

    fn place(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("slagfall-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir(&folder).unwrap();
        folder.join("progress.save")
    }

    #[test]
    fn a_damaged_record_is_put_aside_once_and_a_new_one_begun() {
        let path = place("progress-damaged");
        fs::write(&path, "x").unwrap();
        fs::write(path.with_extension("save.old"), "y").unwrap();
        let (kept, word) = Kept::open(path.clone());
        assert!(kept.is_some());
        assert_eq!(word, "damaged");
        assert_eq!(fs::read(path.with_extension("save.damaged")).unwrap(), b"x");
        let (kept, word) = Kept::open(path);
        assert!(kept.is_some());
        assert_eq!(word, "");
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
