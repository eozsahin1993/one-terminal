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
    On {
        changed: Vec<String>,
        /// Did the server answer? If not, `version` is as of the last time.
        reached: bool,
        version: Version,
    },
}

/// This machine's setup next to the one on the server.
#[derive(Debug, PartialEq)]
pub enum Version {
    Compared {
        to_send: usize,
        to_get: usize,
    },
    /// The server has nothing yet.
    NeverSent,
    /// The setup is on an older commit, not on a branch.
    Detached,
    /// The server has a setup, but this branch isn't tied to it.
    Untied,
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
    let reached = git.fetch_for_status()?;
    let state = git.state()?;
    let version = match state.ahead_behind {
        Some((to_send, to_get)) => Version::Compared { to_send, to_get },
        None if state.detached => Version::Detached,
        None if git.is_on_server()? => Version::Untied,
        None => Version::NeverSent,
    };
    Ok(Sync::On {
        changed: state.changed,
        reached,
        version,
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
            // Without a setup there is nothing to pull.
            let hint = match self.sync {
                Sync::Off => "one init",
                Sync::On { .. } => "one pull",
            };
            writeln!(f, "tools    missing: {missing}  ({hint})")?;
        }
        self.sync.fmt(f)
    }
}

impl fmt::Display for Sync {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Sync::Off => writeln!(f, "sync     off, nothing leaves this machine: one init"),
            Sync::On {
                changed,
                reached,
                version,
            } => {
                write_changed(f, changed)?;
                if !reached {
                    writeln!(f, "version  couldn't reach your shared setup")?;
                }
                match version {
                    Version::Compared { to_send, to_get } => {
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
                    Version::NeverSent => writeln!(f, "version  never sent: one push"),
                    Version::Detached => {
                        writeln!(f, "version  can't compare: the setup isn't on a branch")
                    }
                    Version::Untied => {
                        writeln!(f, "version  can't compare: the branch has no upstream")
                    }
                }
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
