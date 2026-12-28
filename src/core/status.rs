//! `one status`: how this machine differs from the others.

use std::fmt;
use std::io;

use super::git::Git;
use super::{Setup, System};

#[derive(Debug, PartialEq)]
pub struct Status {
    pub shared_theme: Option<String>,
    pub own_theme: Option<String>,
    pub missing_tools: Vec<String>,
    pub sync: Sync,
}

#[derive(Debug, PartialEq)]
pub enum Sync {
    /// No `one init` yet: nothing leaves this machine.
    Off,
    /// There is a repo, but it was never sent.
    NeverSent { changed: Vec<String> },
    On {
        changed: Vec<String>,
        to_send: usize,
        to_get: usize,
        /// If not, `to_get` is as of the last time.
        reached: bool,
    },
}

pub fn status(setup: &Setup, system: &dyn System) -> io::Result<Status> {
    let mut missing_tools = setup.tools()?;
    missing_tools.retain(|tool| !system.has(tool));
    Ok(Status {
        shared_theme: setup.shared_theme()?,
        own_theme: setup.own_theme()?,
        missing_tools,
        sync: sync(setup)?,
    })
}

fn sync(setup: &Setup) -> io::Result<Sync> {
    if !setup.is_shared() {
        return Ok(Sync::Off);
    }
    let git = Git::new(&setup.folder);
    let reached = git.fetch()?;
    let state = git.state()?;
    Ok(match state.ahead_behind {
        None => Sync::NeverSent {
            changed: state.changed,
        },
        Some((to_send, to_get)) => Sync::On {
            changed: state.changed,
            to_send,
            to_get,
            reached,
        },
    })
}

impl fmt::Display for Status {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match (&self.own_theme, &self.shared_theme) {
            (Some(own), Some(shared)) if own != shared => {
                writeln!(f, "theme    {own} on this machine, {shared} on the others")?
            }
            (Some(theme), _) | (None, Some(theme)) => writeln!(f, "theme    {theme}")?,
            (None, None) => writeln!(f, "theme    none chosen: one theme")?,
        }
        if self.missing_tools.is_empty() {
            writeln!(f, "tools    all installed")?;
        } else {
            let missing = self.missing_tools.join(", ");
            writeln!(f, "tools    missing: {missing}  (one pull)")?;
        }
        self.sync.fmt(f)
    }
}

impl fmt::Display for Sync {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Sync::Off => writeln!(f, "sync     off, nothing leaves this machine: one init"),
            Sync::NeverSent { changed } => {
                write_changed(f, changed)?;
                writeln!(f, "version  never sent: one push")
            }
            Sync::On {
                changed,
                to_send,
                to_get,
                reached,
            } => {
                write_changed(f, changed)?;
                if !reached {
                    writeln!(f, "version  couldn't reach your shared setup")?;
                }
                if *to_get > 0 {
                    writeln!(f, "version  {to_get} to get: one pull")?;
                }
                if *to_send > 0 {
                    writeln!(f, "version  {to_send} to send: one push")?;
                }
                if *reached && *to_get == 0 && *to_send == 0 {
                    writeln!(f, "version  up to date")?;
                }
                Ok(())
            }
        }
    }
}

fn write_changed(f: &mut fmt::Formatter, changed: &[String]) -> fmt::Result {
    if changed.is_empty() {
        return Ok(());
    }
    let changed = changed.join(", ");
    writeln!(f, "changed  only here: {changed}  (one diff, one push)")
}
