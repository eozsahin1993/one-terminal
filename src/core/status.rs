//! `one status`: how this machine differs from the others.

use std::fmt;
use std::io;

use super::git::{Fetched, Git, SERVER};
use super::part::{Choice, PARTS, Part, THEME};
use super::sync::{BASE, changed_here};
use super::{App, Setup, System, defaults, json, visible};

#[derive(Debug, PartialEq)]
pub struct Status {
    /// What is chosen of each part.
    pub choices: Vec<(&'static Part, Choice)>,
    pub missing_tools: Vec<String>,
    /// Those that come once someone types their name.
    pub later_tools: Vec<String>,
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
    look(setup, system, apps, true)
}

/// The same without asking the server, so at once: that part is as of the last time.
pub fn last_known(setup: &Setup, system: &dyn System, apps: &[&dyn App]) -> io::Result<Status> {
    look(setup, system, apps, false)
}

fn look(setup: &Setup, system: &dyn System, apps: &[&dyn App], ask: bool) -> io::Result<Status> {
    let mut missing_tools = setup.tools(system)?;
    let mut later_tools = setup.later_tools(system, &missing_tools);
    if !setup.is_set_up() {
        // The shell doesn't know of them yet.
        later_tools.clear();
    }
    missing_tools.retain(|tool| !system.has(tool));
    let choices = PARTS.map(|part| Ok((part, setup.choice(part)?)));
    Ok(Status {
        choices: choices.into_iter().collect::<io::Result<_>>()?,
        missing_tools,
        later_tools,
        old_defaults: setup.is_set_up() && !defaults::has_ours(setup),
        sync: sync(setup, system, apps, ask)?,
    })
}

fn sync(setup: &Setup, system: &dyn System, apps: &[&dyn App], ask: bool) -> io::Result<Sync> {
    if !setup.is_shared() {
        return Ok(Sync::Off);
    }
    if let Some(how) = system.no_git() {
        return Err(io::Error::other(how));
    }
    let git = Git::new(&setup.repo);
    let fetched = if ask {
        git.fetch_for_status(system)?
    } else {
        Fetched::Before(git.last_fetch())
    };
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
                    Fetched::Before(_) => "not-asked",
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
        let later = self.later_tools.iter().map(String::as_str);
        let choices = self.choices.iter();
        let mut status: Vec<(String, String)> = choices
            .flat_map(|(part, choice)| part.json(choice))
            .collect();
        let rest = [
            ("missing_tools", json::array(missing)),
            ("later_tools", json::array(later)),
            ("old_defaults", self.old_defaults.to_string()),
            ("syncs", (self.sync != Sync::Off).to_string()),
            ("changed", changed),
            ("server", server),
            ("version", version),
            ("to_get", to_get),
            ("to_send", to_send),
        ];
        status.extend(rest.map(|(key, value)| (key.to_string(), value)));
        json::object(&status) + "\n"
    }
}

impl fmt::Display for Status {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        for (part, choice) in &self.choices {
            let label = part.label();
            // From files that may have come from anywhere, as all names below.
            let shared = choice.shared.as_deref().or(part.default).map(visible);
            match (choice.own.as_deref().map(visible), shared) {
                // Without syncing there are no others.
                (Some(own), Some(shared)) if own != shared && self.sync != Sync::Off => writeln!(
                    f,
                    "{label:<8} {own} on this machine, {shared} on the others"
                )?,
                _ => match choice.now() {
                    Some(name) => writeln!(f, "{label:<8} {}", visible(name))?,
                    None if **part == THEME => writeln!(f, "{label:<8} none chosen: one theme")?,
                    // Then it's as `one` starts with it, or as the app has it.
                    None => {}
                },
            }
        }
        if self.missing_tools.is_empty() {
            writeln!(f, "tools    all installed")?;
        } else {
            let missing = visible(&self.missing_tools.join(", "));
            // Without a setup there is nothing to pull.
            let hint = match self.sync {
                Sync::Off => "one init",
                Sync::On { .. } => "one pull",
            };
            writeln!(f, "tools    missing: {missing}  ({hint})")?;
        }
        if !self.later_tools.is_empty() {
            let later = self.later_tools.join(", ");
            writeln!(
                f,
                "later    {later}: once you type their name  (all now: one tools)"
            )?;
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
                    Fetched::Before(_) => {
                        writeln!(f, "version  as of the last time that the server was asked")?
                    }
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
    let changed = visible(&changed.join(", "));
    writeln!(f, "changed  only here: {changed}  (one diff, one push)")
}
