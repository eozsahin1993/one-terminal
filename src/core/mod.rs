//! The setup and what is done with it. Knows nothing of the operating system: that is behind `System`.

mod chezmoi;
pub mod defaults;
mod diff;
mod files;
mod git;
mod init;
mod json;
mod keys;
mod merge;
mod plain;
mod setup;
mod status;
mod sync;
mod theme;
mod zshrc;

use std::fs;
use std::io;
use std::path::Path;
use std::process::{Command, ExitStatus};
use std::time::Duration;

pub use git::Fetched;
pub use setup::Setup;
pub use status::{Status, Sync, Version, status};
pub use sync::{Person, Syncing, Yes};
pub use theme::{App, Color, Switched, Theme, Took, list, switch, themes_json};

/// What the core needs from an operating system.
pub trait System {
    /// Is this tool installed? `tool` is its plain name, as in the setup.
    fn has(&self, tool: &str) -> bool;

    /// Runs a program. If it takes longer than `limit`, stops it with all that it started: None.
    fn run_within(&self, command: &mut Command, limit: Duration) -> io::Result<Option<ExitStatus>>;

    /// Who may use a file.
    fn access(&self, _file: &Path) -> io::Result<Access> {
        Ok(Access::default())
    }

    /// Makes a folder that only this person can look into, with those it is in.
    fn private_folder(&self, folder: &Path) -> io::Result<()> {
        fs::create_dir_all(folder)
    }

    /// Takes a folder away, also if it has some in it that can't be written to.
    fn remove_folder(&self, folder: &Path) -> io::Result<()> {
        fs::remove_dir_all(folder)
    }

    /// Makes a link at `to` that leads to `from`. Fails if something is there.
    fn link(&self, _from: &Path, _to: &Path) -> io::Result<()> {
        Err(io::ErrorKind::Unsupported.into())
    }

    /// What installs the tools here.
    fn installer(&self) -> &'static str {
        "nothing"
    }

    /// If that isn't there: what the person can do about it.
    fn no_installer(&self) -> Option<String> {
        Some("`one` can't install tools on this system yet".to_string())
    }

    /// Installs tools, by their plain names. It shows how far it is, and changes no version of what
    /// is there already. Whether a tool came, `has` says.
    fn install(&self, _tools: &[String]) -> io::Result<()> {
        Err(io::ErrorKind::Unsupported.into())
    }

    /// The command that takes these tools away again.
    fn uninstall_command(&self, _tools: &[String]) -> String {
        String::new()
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Access {
    /// None if every file here is private, so it says nothing about this one.
    pub private: Option<bool>,
    pub executable: bool,
    /// The same file has another name too.
    pub has_twin: bool,
}
