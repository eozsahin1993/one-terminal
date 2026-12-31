//! The setup and what is done with it. Knows nothing of the operating system: that is behind `System`.

mod chezmoi;
pub mod defaults;
mod diff;
mod dotfiles;
mod editor;
mod files;
pub mod first_version;
mod font;
mod git;
mod init;
mod json;
mod keys;
mod list;
mod look;
mod merge;
mod part;
mod place;
mod plain;
mod prompt;
mod setup;
mod status;
mod sync;
mod terminal;
mod theme;
mod tools;
mod zshrc;

use std::fs;
use std::io;
use std::path::Path;
use std::process::{Command, ExitStatus};
use std::time::Duration;

pub use dotfiles::Whom;
pub use editor::{Editor, list as editors};
pub use files::visible;
pub use font::{Font, switch_font};
pub use git::Fetched;
pub use look::{App, Look, Switched, Took, switch};
pub use part::{
    About, Choice, EDITOR, FONT, PARTS, PROMPT, Part, SHARED, SIZE, Shows, TERMINAL, THEME,
    parts_json,
};
pub use prompt::{Prompt, list_prompts, prompts_json};
pub use setup::{LATER_TOOLS, Setup};
pub use status::{Status, Sync, Version, last_known, status};
pub use sync::{Answer, Person, Syncing, Yes};
pub use theme::{Color, Theme};

/// What has to be there before `one` can get all the rest.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Need {
    /// What installs the tools.
    Installer,
    Git,
}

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

    /// What people call this machine.
    fn name(&self) -> String {
        "machine".to_string()
    }

    /// What no other machine has, and this one for good. Empty if it can't be told.
    fn id(&self) -> String {
        String::new()
    }

    /// What installs the tools here.
    fn installer(&self) -> &'static str {
        "nothing"
    }

    /// Does this run as root, with sudo for example? What it writes would be closed to the person.
    fn is_root(&self) -> bool {
        false
    }

    /// How to take that away again.
    fn undo_installer(&self) -> &'static str {
        ""
    }

    /// If git can't be run here: what the person can do about it. Without a window or a question
    /// by the system.
    fn no_git(&self) -> Option<String> {
        None
    }

    /// What to ask the person before `get`. `Unsupported` if it can't be had that way here.
    fn offer(&self, _need: Need) -> io::Result<String> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "`one` can't get that on this system yet",
        ))
    }

    /// Runs the installer that its makers have for it, where the person sees and answers it. Only
    /// after a yes to `offer`, so only at a terminal.
    fn get(&self, _need: Need) -> io::Result<()> {
        Err(io::ErrorKind::Unsupported.into())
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
