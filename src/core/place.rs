//! Puts one file in the place of another, so that nothing written there meanwhile is lost.
//!
//! What is there is moved aside first, and only then looked at: whoever saves the file a moment
//! earlier or later has either written into that one, or made a new one, which is never
//! overwritten. Both files are beside the place for a moment, as hidden files: `.name.one-was` and
//! `.name.one-new`.

use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

/// Is told of each file that was moved aside, to copy it if it has to be kept. Then it's deleted.
type Taken<'a> = dyn FnMut(&Path) -> io::Result<()> + 'a;

/// More saves than this in a row, while we try, are no person's.
const TRIES: usize = 20;

pub fn put(new: &Path, place: &Path, taken: &mut Taken) -> io::Result<()> {
    let ready = beside(place, "new");
    remove(&ready)?;
    fs::copy(new, &ready)?;
    let done = swap(&ready, place, taken);
    remove(&ready)?;
    done
}

fn swap(ready: &Path, place: &Path, taken: &mut Taken) -> io::Result<()> {
    for _ in 0..TRIES {
        take_away(place, taken)?;
        // Unlike a rename, this fails if there is a file by now.
        match fs::hard_link(ready, place) {
            Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
            done => return done,
        }
    }
    Err(io::Error::other(
        "something writes this file again and again",
    ))
}

/// Takes a file away, if it's there.
pub fn take_away(place: &Path, taken: &mut Taken) -> io::Result<()> {
    let was = beside(place, "was");
    match fs::rename(place, &was) {
        Ok(()) => {}
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    }
    let done = if was.symlink_metadata()?.is_file() {
        taken(&was)
    } else {
        Err(io::Error::other(
            "it's a link or a folder now, so it's left alone",
        ))
    };
    if done.is_err() && place.symlink_metadata().is_err() {
        fs::rename(&was, place)?;
        return done;
    }
    done?;
    remove(&was)
}

/// Takes away a folder with only empty folders in it. Fails if there is a file in it.
pub fn remove_empty(folder: &Path) -> io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            remove_empty(&entry.path())?;
        }
    }
    fs::remove_dir(folder)
}

/// Tidies up after one that was stopped in between.
pub fn recover(place: &Path, taken: &mut Taken) -> io::Result<()> {
    let was = beside(place, "was");
    if place.parent().is_none_or(|folder| !folder.is_dir()) {
        return Ok(());
    }
    remove(&beside(place, "new"))?;
    if was.symlink_metadata().is_err() {
        return Ok(());
    }
    if place.symlink_metadata().is_err() {
        return fs::rename(&was, place);
    }
    taken(&was)?;
    remove(&was)
}

/// Is it one of our own files for that moment, by its name?
pub fn is_ours(name: &str) -> bool {
    name.starts_with('.') && (name.ends_with(".one-was") || name.ends_with(".one-new"))
}

fn beside(place: &Path, what: &str) -> PathBuf {
    let name = place.file_name().unwrap_or_default().to_string_lossy();
    place.with_file_name(format!(".{name}.one-{what}"))
}

fn remove(file: &Path) -> io::Result<()> {
    match fs::remove_file(file) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("one-place-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("new"), "new").unwrap();
        fs::write(folder.join("file"), "old").unwrap();
        folder
    }

    #[test]
    fn a_save_in_between_is_seen() {
        let folder = folder("save");
        let file = folder.join("file");
        let mut seen = Vec::new();
        // Someone saves it right after the old one is moved aside, twice.
        put(&folder.join("new"), &file, &mut |was| {
            seen.push(fs::read_to_string(was)?);
            match seen.len() {
                1 | 2 => fs::write(&file, format!("saved {}", seen.len())),
                _ => Ok(()),
            }
        })
        .unwrap();
        assert_eq!(seen, ["old", "saved 1", "saved 2"]);
        assert_eq!(fs::read_to_string(&file).unwrap(), "new");
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 2);
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_copy_that_fails_leaves_the_file() {
        let folder = folder("fails");
        let file = folder.join("file");
        let full = |_: &Path| Err(io::Error::other("no space"));
        assert!(put(&folder.join("new"), &file, &mut { full }).is_err());
        assert_eq!(fs::read_to_string(&file).unwrap(), "old");
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 2);
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn stopped_in_between() {
        let folder = folder("stopped");
        let file = folder.join("file");
        fs::rename(&file, beside(&file, "was")).unwrap();
        recover(&file, &mut |_| panic!("nothing was lost")).unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), "old");
        fs::write(beside(&file, "was"), "older").unwrap();
        let mut seen = String::new();
        recover(&file, &mut |was| {
            seen = fs::read_to_string(was)?;
            Ok(())
        })
        .unwrap();
        assert_eq!(seen, "older");
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 2);
        fs::remove_dir_all(folder).unwrap();
    }
}
