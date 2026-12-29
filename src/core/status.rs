//! `one status`: how this machine differs from the others.

use std::fmt;
use std::io;

use super::git::{Fetched, Git, SERVER};
use super::sync::{BASE, changed_here};
use super::{App, Setup, System, defaults, json};

#[derive(Debug, PartialEq)]
pub struct Status {
    pub shared_theme: Option<String>,
    pub own_theme: Option<String>,
    pub missing_tools: Vec<String>,
    /// The settings that come with `one` are here as another version of it has them.
    pub old_defaults: bool,
    pub sync: Sync,
}

#[derive(Debug, PartialEq)]
pub enum Sync {
    /// No `one init` yet: nothing leaves this machine.
    Off,
    On {
        changed: Vec<String>,
        /// Unless this is `Yes`, `version` is as of the last time.
        fetched: Fetched,
        version: Version,
    },
}

/// This machine's setup next to the one on the server.
#[derive(Debug, PartialEq)]
pub enum Version {
    Compared {
        to_get: usize,
    },
    /// The server has nothing yet.
    NeverSent,
    /// The server had it before, but not any more.
    Gone,
}

pub fn status(setup: &Setup, system: &dyn System, apps: &[&dyn App]) -> io::Result<Status> {
    let mut missing_tools = setup.tools()?;
    missing_tools.retain(|tool| !system.has(tool));
    Ok(Status {
        shared_theme: setup.shared_theme()?,
        own_theme: setup.own_theme()?,
        missing_tools,
        old_defaults: setup.home.join(defaults::FOLDER).is_dir() && !defaults::has_ours(setup),
        sync: sync(setup, system, apps)?,
    })
}

fn sync(setup: &Setup, system: &dyn System, apps: &[&dyn App]) -> io::Result<Sync> {
    if !setup.is_shared() {
        return Ok(Sync::Off);
    }
    if let Some(how) = system.no_git() {
        return Err(io::Error::other(how));
    }
    let git = Git::new(&setup.repo);
    let fetched = git.fetch_for_status(system)?;
    let refs = git.refs()?;
    let version = match (refs.get(BASE), refs.get(SERVER)) {
        (base, Some(server)) if base == Some(server) => Version::Compared { to_get: 0 },
        (base, Some(server)) => Version::Compared {
            // At least one: the server may have gone back to an older commit.
            to_get: git.count(base.map(String::as_str), server)?.max(1),
        },
        (None, None) => Version::NeverSent,
        (Some(_), None) => Version::Gone,
    };
    Ok(Sync::On {
        changed: changed_here(setup, system, apps)?,
        fetched,
        version,
    })
}

impl Status {
    /// For scripts and agents, on one line. The keys are always the same; without syncing, all that
    /// is about it is null. skills/one/SKILL.md says what they mean.
    pub fn to_json(&self) -> String {
        let word = |word| json::string(word);
        let null = || "null".to_string();
        let own = self.own_theme.as_deref();
        let shared = self.shared_theme.as_deref();
        let (changed, server, version) = match &self.sync {
            Sync::Off => (null(), null(), null()),
            Sync::On {
                changed,
                fetched,
                version,
            } => (
                json::array(changed.iter().map(String::as_str)),
                word(match fetched {
                    Fetched::Yes => "reached",
                    Fetched::WantsLogin => "wants-login",
                    Fetched::NotFound => "not-found",
                    Fetched::NotReached => "not-reached",
                }),
                word(match version {
                    Version::Compared { .. } => "compared",
                    Version::NeverSent => "never-sent",
                    Version::Gone => "gone-from-server",
                }),
            ),
        };
        let (to_get, to_send) = match &self.sync {
            Sync::On {
                changed,
                version: Version::Compared { to_get },
                ..
            } => (to_get.to_string(), changed.len().to_string()),
            _ => (null(), null()),
        };
        let missing = self.missing_tools.iter().map(String::as_str);
        let status = json::object(&[
            ("theme", json::string_or_null(own.or(shared))),
            ("own_theme", json::string_or_null(own)),
            ("shared_theme", json::string_or_null(shared)),
            ("missing_tools", json::array(missing)),
            ("old_defaults", self.old_defaults.to_string()),
            ("syncs", (self.sync != Sync::Off).to_string()),
            ("changed", changed),
            ("server", server),
            ("version", version),
            ("to_get", to_get),
            ("to_send", to_send),
        ]);
        status + "\n"
    }
}

impl fmt::Display for Status {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match (&self.own_theme, &self.shared_theme) {
            // Without syncing there are no others.
            (Some(own), Some(shared)) if own != shared && self.sync != Sync::Off => {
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
        if self.old_defaults {
            let command = if self.sync == Sync::Off {
                "one init"
            } else {
                "one pull"
            };
            writeln!(f, "defaults from another version of `one`: {command}")?;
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
                fetched,
                version,
            } => {
                write_changed(f, changed)?;
                match fetched {
                    Fetched::Yes => {}
                    Fetched::WantsLogin => {
                        writeln!(f, "version  couldn't look: the server wants a login")?
                    }
                    Fetched::NotFound => writeln!(
                        f,
                        "version  couldn't look: the setup isn't there, or this login has no access to it"
                    )?,
                    Fetched::NotReached => {
                        writeln!(f, "version  couldn't reach your shared setup")?
                    }
                }
                match version {
                    Version::Compared { to_get } => {
                        if *to_get > 0 {
                            writeln!(f, "version  {to_get} to get: one pull")?;
                        }
                        if *fetched == Fetched::Yes && *to_get == 0 {
                            writeln!(f, "version  up to date")?;
                        }
                        Ok(())
                    }
                    Version::NeverSent => writeln!(f, "version  never sent: one push"),
                    Version::Gone => {
                        writeln!(
                            f,
                            "version  can't compare: your setup is gone from the server"
                        )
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
