//! The setup and what is done with it. Knows nothing of the operating system: that is behind `System`.

mod chezmoi;
pub mod defaults;
mod diff;
mod files;
mod git;
mod json;
mod keys;
mod merge;
mod place;
mod setup;
mod status;
mod sync;
mod theme;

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
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Access {
    /// None if every file here is private, so it says nothing about this one.
    pub private: Option<bool>,
    pub executable: bool,
}
