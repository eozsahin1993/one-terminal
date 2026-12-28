//! The `chezmoi` program, which writes the files.
//!
//! It gets only the files that change, in a folder made for this one time, with a config and a
//! state of its own: it never sees one that the person uses, and nothing of it stays. What is
//! changed on this machine, `one` finds out itself, and never asks chezmoi.

use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use super::files::{Files, encode, visible};
use super::{Setup, System};

/// The oldest version that the tests ran with.
const OLDEST: (u32, u32) = (2, 40);

const PATIENCE: Duration = Duration::from_secs(5);

/// Is it there, and new enough? To ask before anything is changed.
pub fn check() -> io::Result<()> {
    let install = "`one` needs it to put files in place. Nothing was changed.\n\
                   How to install it: https://www.chezmoi.io/install";
    let output = match Command::new("chezmoi").arg("--version").output() {
        Ok(output) => output,
        Err(error) if error.kind() == ErrorKind::NotFound => {
            let message = format!("chezmoi isn't installed, and {install}");
            return Err(io::Error::other(message));
        }
        Err(error) => return Err(io::Error::other(format!("can't run chezmoi: {error}"))),
    };
    let said = String::from_utf8_lossy(&output.stdout);
    match version(&said) {
        Some(found) if found >= OLDEST => Ok(()),
        _ => Err(io::Error::other(format!(
            "this chezmoi is too old: \"{}\". It has to be {}.{} or newer, and {install}",
            said.trim(),
            OLDEST.0,
            OLDEST.1
        ))),
    }
}

/// `chezmoi version v2.75.0, commit ...`
fn version(said: &str) -> Option<(u32, u32)> {
    let version = said.strip_prefix("chezmoi version ")?;
    let mut parts = version.trim_start_matches('v').split(['.', ',', '-']);
    Some((parts.next()?.parse().ok()?, parts.next()?.parse().ok()?))
}

/// Does the person's own chezmoi look after this file?
pub fn has(file: &Path, system: &dyn System) -> bool {
    let mut command = Command::new("chezmoi");
    command
        .args(["--no-tty", "source-path"])
        .arg(file)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    matches!(system.run_within(&mut command, PATIENCE), Ok(Some(status)) if status.success())
}

/// Has chezmoi write these files into a folder that is made for this, laid out as the home folder,
/// and gives that folder. From there `place` puts them in place.
pub fn write(setup: &Setup, system: &dyn System, files: &Files) -> io::Result<PathBuf> {
    let folder = setup.state.join("chezmoi");
    remove(&folder)?;
    let (source, written) = (folder.join("source"), folder.join("home"));
    system.private_folder(&source)?;
    system.private_folder(&written)?;
    if files.is_empty() {
        return Ok(written);
    }
    let config = folder.join("chezmoi.toml");
    fs::write(&config, "")?;
    for (path, file) in files {
        let from = source.join(encode(path, file));
        fs::create_dir_all(from.parent().expect("it's in `source`"))?;
        fs::write(from, &file.content)?;
        // chezmoi is told to leave folders alone.
        fs::create_dir_all(written.join(path).parent().expect("it's in `written`"))?;
    }
    let output = Command::new("chezmoi")
        .args(["apply", "--force", "--include=files"])
        .args(["--no-tty", "--no-pager", "--color=false"])
        .arg("--config")
        .arg(&config)
        .arg("--source")
        .arg(&source)
        .arg("--destination")
        .arg(&written)
        .arg("--persistent-state")
        .arg(folder.join("state.boltdb"))
        .arg("--cache")
        .arg(folder.join("cache"))
        .stdin(Stdio::null())
        .output()
        .map_err(|error| io::Error::other(format!("can't run chezmoi: {error}")))?;
    if !output.status.success() {
        let message = String::from_utf8_lossy(&output.stderr);
        return Err(io::Error::other(message.trim().to_string()));
    }
    for (path, file) in files {
        let new = written.join(path);
        let access = system.access(&new);
        let is_right = fs::read(&new).is_ok_and(|content| content == file.content)
            && access.is_ok_and(|access| {
                access.executable == file.executable
                    && access.private.is_none_or(|private| private == file.private)
            });
        if !is_right {
            return Err(io::Error::other(format!(
                "chezmoi didn't write ~/{} as it should be. Nothing was changed",
                visible(path)
            )));
        }
    }
    Ok(written)
}

/// Takes that folder away.
pub fn clean(setup: &Setup) -> io::Result<()> {
    remove(&setup.state.join("chezmoi"))
}
fn remove(folder: &Path) -> io::Result<()> {
    match fs::remove_dir_all(folder) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_version() {
        let said = "chezmoi version v2.75.0, commit abc, built at 2026-12-09\n";
        assert_eq!(version(said), Some((2, 75)));
        assert_eq!(version("chezmoi version 2.9.1"), Some((2, 9)));
        assert_eq!(version("chezmoi version dev"), None);
        assert_eq!(version(""), None);
    }
}
