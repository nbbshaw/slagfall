//! Keeping one save on disk, so that losing power or being closed halfway through a write never
//! loses the run.

use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};

use slagfall_sim::LoadError;

/// Writes a new file beside the old one, makes sure that it is on the disk, and only then swaps
/// them. The one before is kept in case the newest turns out damaged.
pub(crate) fn write(path: &Path, text: &str) -> io::Result<()> {
    let new = beside(path, ".new");
    let mut file = File::create(&new)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    drop(file);
    match fs::rename(path, beside(path, ".old")) {
        Err(why) if why.kind() != ErrorKind::NotFound => return Err(why),
        _ => {}
    }
    fs::rename(new, path)
}

/// Gives the newest save that `read` accepts, or why the newest was refused. `None` means that
/// there is no save.
pub(crate) fn read<T>(
    path: &Path,
    read: impl Fn(&str) -> Result<T, LoadError>,
) -> Option<Result<T, LoadError>> {
    let mut refused = None;
    // A complete new file is left over when a write was stopped just before the swap. It counts
    // only if nothing else can be read.
    for path in [path.to_owned(), beside(path, ".old"), beside(path, ".new")] {
        let result = match fs::read(&path) {
            Err(why) if why.kind() == ErrorKind::NotFound => continue,
            Err(why) => Err(LoadError::Damaged(why.to_string())),
            Ok(bytes) => String::from_utf8(bytes)
                .map_err(|why| LoadError::Damaged(why.to_string()))
                .and_then(|text| read(&text)),
        };
        match result {
            Ok(found) => return Some(Ok(found)),
            // The first write of all was stopped halfway, so there never was a save.
            Err(_) if refused.is_none() && path.extension().is_some_and(|end| end == "new") => {}
            Err(why) => refused = refused.or(Some(Err(why))),
        }
    }
    refused
}

/// What a file held that must never be lost.
pub(crate) struct Opened<T> {
    /// `None` if there was nothing that could be read.
    pub(crate) found: Option<T>,
    /// Whether the newest file was damaged. It was then put aside, so it may be written over.
    pub(crate) was_damaged: bool,
}

/// For a file that outlives runs. It stops at a file from another version, and at one that is
/// there but that the disk does not give now, perhaps because another program holds it. Going back
/// to an older one, or starting a new one, would lose what it holds.
pub(crate) fn open_carefully<T>(
    path: &Path,
    read: impl Fn(&str) -> Result<T, LoadError>,
) -> io::Result<Result<Opened<T>, LoadError>> {
    let mut damaged = None;
    let mut found = None;
    let new = beside(path, ".new");
    for file in [path.to_owned(), beside(path, ".old"), new.clone()] {
        let bytes = match fs::read(&file) {
            Err(why) if why.kind() == ErrorKind::NotFound => continue,
            Err(why) => return Err(why),
            Ok(bytes) => bytes,
        };
        let result = str::from_utf8(&bytes)
            .map_err(|why| LoadError::Damaged(why.to_string()))
            .and_then(&read);
        match result {
            Ok(it) => {
                found = Some((it, file));
                break;
            }
            Err(why @ LoadError::OtherVersion(_)) => return Ok(Err(why)),
            // A write that was stopped halfway.
            Err(_) if file == new => {}
            Err(_) => damaged = damaged.or(Some(bytes)),
        }
    }
    if let Some(bytes) = &damaged {
        put_aside(path, bytes)?;
    }
    if found.as_ref().is_some_and(|(_, file)| *file == new) {
        // Finishes the write that was cut off. The next one would begin by emptying this file.
        fs::rename(&new, path)?;
    }
    Ok(Ok(Opened {
        found: found.map(|(it, _)| it),
        was_damaged: damaged.is_some(),
    }))
}

/// Keeps a copy of a file that cannot be read, in case somebody can still mend it. Never writes
/// over an earlier one.
fn put_aside(path: &Path, bytes: &[u8]) -> io::Result<()> {
    for number in 1.. {
        let ending = match number {
            1 => ".damaged".to_owned(),
            _ => format!(".damaged{number}"),
        };
        let aside = beside(path, &ending);
        match File::create_new(&aside) {
            Ok(mut file) => {
                let written = file.write_all(bytes).and_then(|()| file.sync_all());
                if written.is_err() {
                    let _ = fs::remove_file(&aside);
                }
                return written;
            }
            Err(why) if why.kind() != ErrorKind::AlreadyExists => return Err(why),
            // The same file again, because the last try got no further.
            Err(_) if fs::read(&aside).is_ok_and(|other| other == bytes) => return Ok(()),
            Err(_) => {}
        }
    }
    Ok(())
}

/// Removes the save, once its run is over. Tries every file, even if one cannot be removed.
pub(crate) fn remove(path: &Path) -> io::Result<()> {
    // The older one first, so that being stopped halfway cannot bring it back.
    let mut result = Ok(());
    for path in [beside(path, ".old"), beside(path, ".new"), path.to_owned()] {
        match fs::remove_file(path) {
            Err(why) if why.kind() != ErrorKind::NotFound => result = result.and(Err(why)),
            _ => {}
        }
    }
    result
}

fn beside(path: &Path, ending: &str) -> PathBuf {
    let mut name = OsString::from(path);
    name.push(ending);
    name.into()
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    use slagfall_sim::LoadError;

    use super::{beside, open_carefully, read, remove, write};

    fn place(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("slagfall-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir(&folder).unwrap();
        folder.join("run.save")
    }

    fn good(text: &str) -> Result<String, LoadError> {
        if text.starts_with("run") {
            Ok(text.to_owned())
        } else {
            Err(LoadError::Damaged(text.to_owned()))
        }
    }

    #[test]
    fn the_newest_good_save_is_found_and_can_be_removed() {
        let path = place("newest");
        assert_eq!(read(&path, good), None);
        for text in ["run 1", "run 2", "run 3"] {
            write(&path, text).unwrap();
            assert_eq!(read(&path, good), Some(Ok(text.into())));
        }
        remove(&path).unwrap();
        assert_eq!(read(&path, good), None);
        remove(&path).unwrap();
    }

    #[test]
    fn one_file_that_stays_does_not_keep_the_others() {
        let path = place("stays");
        write(&path, "run 1").unwrap();
        // A folder cannot be removed as a file.
        fs::create_dir(beside(&path, ".old")).unwrap();
        assert!(remove(&path).is_err());
        assert!(!path.exists());
    }

    /// Every point at which a write can be cut off.
    #[test]
    fn a_write_that_was_cut_off_loses_nothing() {
        let path = place("cut");
        write(&path, "run 1").unwrap();
        write(&path, "run 2").unwrap();

        fs::write(beside(&path, ".new"), "ru").unwrap();
        assert_eq!(read(&path, good), Some(Ok("run 2".into())));

        fs::rename(&path, beside(&path, ".old")).unwrap();
        assert_eq!(read(&path, good), Some(Ok("run 2".into())));

        write(&path, "run 3").unwrap();
        assert_eq!(read(&path, good), Some(Ok("run 3".into())));
    }

    #[test]
    fn a_write_that_was_cut_off_over_a_damaged_save_loses_nothing() {
        let path = place("cut-damaged");
        fs::write(&path, "x").unwrap();
        fs::write(beside(&path, ".old"), "run 1").unwrap();
        // What `write` does, up to its last rename.
        fs::write(beside(&path, ".new"), "run 2").unwrap();
        fs::rename(&path, beside(&path, ".old")).unwrap();
        assert_eq!(read(&path, good), Some(Ok("run 2".into())));
    }

    #[test]
    fn a_first_write_that_was_cut_off_is_no_save() {
        let path = place("first");
        fs::write(beside(&path, ".new"), "ru").unwrap();
        assert_eq!(read(&path, good), None);
    }

    /// What was found, and whether the newest was damaged.
    fn opened(path: &Path) -> (Option<String>, bool) {
        let opened = open_carefully(path, good).unwrap().unwrap();
        (opened.found, opened.was_damaged)
    }

    #[test]
    fn a_newer_file_is_not_passed_over_for_an_older_one() {
        let path = place("newer");
        let newer = |text: &str| match text {
            "newer" => Err(LoadError::OtherVersion(text.to_owned())),
            _ => good(text),
        };
        write(&path, "run 1").unwrap();
        write(&path, "newer").unwrap();
        assert!(open_carefully(&path, newer).unwrap().is_err());
        assert_eq!(fs::read(&path).unwrap(), b"newer");
        assert_eq!(read(&path, newer), Some(Ok("run 1".into())));
    }

    #[test]
    fn a_file_that_the_disk_does_not_give_is_not_passed_over_either() {
        let path = place("held");
        // A folder cannot be read as a file.
        fs::create_dir(&path).unwrap();
        assert!(open_carefully(&path, good).is_err());
        fs::write(beside(&path, ".old"), "run 1").unwrap();
        assert!(open_carefully(&path, good).is_err());
        assert!(path.is_dir());
        assert!(!beside(&path, ".damaged").exists());
    }

    #[test]
    fn every_damaged_file_is_put_aside_once() {
        let path = place("aside");
        assert_eq!(opened(&path), (None, false));
        write(&path, "run 1").unwrap();
        write(&path, "run 2").unwrap();
        assert_eq!(opened(&path), (Some("run 2".into()), false));
        for text in ["x", "x", "y"] {
            fs::write(&path, text).unwrap();
            assert_eq!(opened(&path), (Some("run 1".into()), true));
        }
        fs::write(beside(&path, ".old"), "z").unwrap();
        assert_eq!(opened(&path), (None, true));
        assert_eq!(fs::read(beside(&path, ".damaged")).unwrap(), b"x");
        assert_eq!(fs::read(beside(&path, ".damaged2")).unwrap(), b"y");
        assert!(!beside(&path, ".damaged3").exists());
    }

    #[test]
    fn a_write_that_was_cut_off_is_finished() {
        let path = place("finished");
        fs::write(beside(&path, ".new"), "ru").unwrap();
        assert_eq!(opened(&path), (None, false));
        fs::write(beside(&path, ".new"), "run 2").unwrap();
        fs::write(beside(&path, ".old"), "x").unwrap();
        assert_eq!(opened(&path), (Some("run 2".into()), true));
        assert_eq!(fs::read(&path).unwrap(), b"run 2");
        assert!(!beside(&path, ".new").exists());
    }

    #[test]
    fn a_damaged_save_falls_back_to_the_one_before() {
        let path = place("damaged");
        write(&path, "run 1").unwrap();
        write(&path, "run 2").unwrap();
        fs::write(&path, [0xff, 0xfe]).unwrap();
        assert_eq!(read(&path, good), Some(Ok("run 1".into())));
        fs::write(beside(&path, ".old"), "x").unwrap();
        fs::write(&path, "y").unwrap();
        assert_eq!(read(&path, good), Some(Err(LoadError::Damaged("y".into()))));
    }
}
