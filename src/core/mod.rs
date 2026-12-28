//! The setup and what is done with it. Knows nothing of the operating system: that is behind `System`.

mod git;
mod group;
mod setup;
mod status;

pub use setup::Setup;
pub use status::{Status, Sync, Version, status};

/// What the core needs from an operating system.
pub trait System {
    /// Is this tool installed? `tool` is its plain name, as in the setup.
    fn has(&self, tool: &str) -> bool;
}
