//! The setup and what is done with it. Knows nothing of the operating system: that is behind `System`.

pub mod defaults;
mod git;
mod json;
mod setup;
mod status;
mod theme;

use std::io;
use std::process::{Command, ExitStatus};
use std::time::Duration;

pub use git::Fetched;
pub use setup::Setup;
pub use status::{Status, Sync, Version, status};
pub use theme::{App, Color, Switched, Theme, Took, list, switch, themes_json};

/// What the core needs from an operating system.
pub trait System {
    /// Is this tool installed? `tool` is its plain name, as in the setup.
    fn has(&self, tool: &str) -> bool;

    /// Runs a program. If it takes longer than `limit`, stops it with all that it started: None.
    fn run_within(&self, command: &mut Command, limit: Duration) -> io::Result<Option<ExitStatus>>;
}
