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
    look_through(path, read, false)
        .unwrap_or_else(|why| Some(Err(LoadError::Damaged(why.to_string()))))
}

/// The same, but stops at a file from another version, and at one that is there but that the disk
/// does not give now. Going back to an older one behind it would lose what the newest holds.
pub(crate) fn read_carefully<T>(
    path: &Path,
    read: impl Fn(&str) -> Result<T, LoadError>,
) -> io::Result<Option<Result<T, LoadError>>> {
    look_through(path, read, true)
}

fn look_through<T>(
    path: &Path,
    read: impl Fn(&str) -> Result<T, LoadError>,
    careful: bool,
) -> io::Result<Option<Result<T, LoadError>>> {
    let mut refused = None;
    // A complete new file is left over when a write was stopped just before the swap. It counts
    // only if nothing else can be read.
    for path in [path.to_owned(), beside(path, ".old"), beside(path, ".new")] {
        let result = match fs::read(&path) {
            Err(why) if why.kind() == ErrorKind::NotFound => continue,
            Err(why) if careful => return Err(why),
            Err(why) => Err(LoadError::Damaged(why.to_string())),
            Ok(bytes) => String::from_utf8(bytes)
                .map_err(|why| LoadError::Damaged(why.to_string()))
                .and_then(|text| read(&text)),
        };
        match result {
            Ok(found) => return Ok(Some(Ok(found))),
            Err(why @ LoadError::OtherVersion(_)) if careful => {
                return Ok(Some(Err(why)));
            }
            // The first write of all was stopped halfway, so there never was a save.
            Err(_) if refused.is_none() && path.extension().is_some_and(|end| end == "new") => {}
            Err(why) => refused = refused.or(Some(Err(why))),
        }
    }
    Ok(refused)
}

/// Moves a file that cannot be read out of the way, in case somebody can still mend it.
pub(crate) fn put_aside(path: &Path) -> io::Result<()> {
    match fs::rename(path, beside(path, ".damaged")) {
        Err(why) if why.kind() != ErrorKind::NotFound => Err(why),
        _ => Ok(()),
    }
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
    use std::path::PathBuf;

    use slagfall_sim::LoadError;

    use super::{beside, put_aside, read, read_carefully, remove, write};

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

    #[test]
    fn a_newer_file_is_not_passed_over_for_an_older_one() {
        let path = place("newer");
        let newer = |text: &str| match text {
            "newer" => Err(LoadError::OtherVersion(text.to_owned())),
            _ => good(text),
        };
        write(&path, "run 1").unwrap();
        write(&path, "newer").unwrap();
        let refused = Some(Err(LoadError::OtherVersion("newer".into())));
        assert_eq!(read_carefully(&path, newer).unwrap(), refused);
        assert_eq!(read(&path, newer), Some(Ok("run 1".into())));
        // Damage still falls back.
        fs::write(&path, "x").unwrap();
        let found = read_carefully(&path, newer).unwrap();
        assert_eq!(found, Some(Ok("run 1".into())));
    }

    #[test]
    fn a_file_that_the_disk_does_not_give_is_not_passed_over_either() {
        let path = place("held");
        fs::write(beside(&path, ".old"), "run 1").unwrap();
        // A folder cannot be read as a file.
        fs::create_dir(&path).unwrap();
        assert!(read_carefully(&path, good).is_err());
        assert_eq!(read(&path, good), Some(Ok("run 1".into())));
    }

    #[test]
    fn a_damaged_file_can_be_put_aside_for_a_new_one() {
        let path = place("aside");
        put_aside(&path).unwrap();
        fs::write(&path, "x").unwrap();
        put_aside(&path).unwrap();
        write(&path, "run 1").unwrap();
        assert_eq!(read(&path, good), Some(Ok("run 1".into())));
        assert_eq!(fs::read(beside(&path, ".damaged")).unwrap(), b"x");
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
