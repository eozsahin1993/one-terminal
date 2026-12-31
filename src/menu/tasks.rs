//! What the menu has below the parts: is this machine set up and up to date, and the command for it.

use std::time::{Duration, SystemTime};

use super::Run;
use super::paint::plain;
use crate::core::{Choice, Fetched, Part, Status, Sync, Version};

/// A command that a row runs.
#[derive(Debug, PartialEq)]
pub struct Task {
    pub label: &'static str,
    /// How things are.
    pub state: String,
    /// What it does, for someone who has never heard of it.
    pub about: String,
    pub run: Run,
}

/// What there is to do on this machine, from what is known without asking the server.
pub fn tasks(is_set_up: bool, status: &Status, now: SystemTime) -> Vec<Task> {
    if !is_set_up {
        return vec![Task {
            label: "Set up",
            state: "not done yet on this machine".to_string(),
            about:
                "Installs the tools, and starts good settings for them. It shows all that it would \
                    do first, and asks. Files that you have already stay as they are."
                    .to_string(),
            run: Run::Init,
        }];
    }
    let mut missing = Vec::new();
    if !status.missing_tools.is_empty() {
        missing.push(format!("not installed: {}", names(&status.missing_tools)));
    }
    if status.old_defaults {
        missing.push("newer settings came with `one`".to_string());
    }
    match &status.sync {
        Sync::Off => {
            let mut tasks = Vec::new();
            if !missing.is_empty() {
                tasks.push(Task {
                    label: "Complete",
                    state: missing.join(", "),
                    about: "Installs what is missing here. It shows that first, and asks."
                        .to_string(),
                    run: Run::Init,
                });
            }
            tasks.push(Task {
                label: "Share",
                state: "off, nothing leaves this machine".to_string(),
                about: "Your other machines can have the same as this one, through a private git repo of \
                        your own. Once you have one: one init <your GitHub name>. Enter says how to get \
                        there."
                    .to_string(),
                run: Run::Init,
            });
            tasks
        }
        Sync::On {
            changed,
            fetched,
            version,
        } => {
            let age = match fetched {
                Fetched::Before(when) => when.and_then(|when| now.duration_since(when).ok()),
                _ => None,
            };
            vec![get(version, missing, age), send(changed, &status.choices)]
        }
    }
}

fn get(version: &Version, missing: Vec<String>, age: Option<Duration>) -> Task {
    let mut state = Vec::new();
    match version {
        Version::Compared { to_get: 0 } => {}
        Version::Compared { to_get } => {
            state.push(format!("{to_get} new from your other machines"))
        }
        Version::NeverSent => state.push("nothing is shared yet".to_string()),
        Version::Gone => state.push("your setup is gone from the server".to_string()),
    }
    state.extend(missing);
    let asked = age.map_or("the last time".to_string(), ago);
    if state.is_empty() {
        state.push(format!("up to date as of {asked}"));
    }
    Task {
        label: "Get changes",
        state: state.join(", "),
        about: format!(
            "Gets what is new from your other machines, and installs what is missing here. It shows that \
             first, and asks. The menu itself doesn't go online: this is as of {asked}."
        ),
        run: Run::Pull,
    }
}

fn send(changed: &[String], choices: &[(&Part, Choice)]) -> Task {
    let is_own = |(part, choice): &&(&Part, Choice)| {
        let shared = choice.shared.as_deref().or(part.default);
        choice.own.is_some() && choice.own.as_deref() != shared
    };
    let own = choices
        .iter()
        .filter(is_own)
        .map(|(part, _)| part.word.to_string());
    let all: Vec<String> = own.chain(changed.iter().cloned()).collect();
    Task {
        label: "Send changes",
        state: if all.is_empty() {
            "nothing to send".to_string()
        } else {
            format!("changed only here: {}", names(&all))
        },
        about: "Sends what you changed on this machine to all your others. It shows that first, and asks, \
                also for each thing that you picked only for this machine, such as a theme."
            .to_string(),
        run: Run::Push,
    }
}

fn names(names: &[String]) -> String {
    plain(&names.join(", "))
}

/// "5 minutes ago"
fn ago(age: Duration) -> String {
    let minutes = age.as_secs() / 60;
    let (count, unit) = match minutes {
        0 => return "just now".to_string(),
        1..60 => (minutes, "minute"),
        60..1440 => (minutes / 60, "hour"),
        _ => (minutes / 1440, "day"),
    };
    format!("{count} {unit}{} ago", if count == 1 { "" } else { "s" })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::{FONT, THEME};

    const NOW: SystemTime = SystemTime::UNIX_EPOCH;

    fn choice(own: Option<&str>, shared: Option<&str>) -> Choice {
        Choice {
            own: own.map(String::from),
            shared: shared.map(String::from),
        }
    }

    fn synced(changed: &[&str], version: Version) -> Status {
        Status {
            choices: vec![
                (&THEME, choice(Some("nord"), Some("dracula"))),
                // The same as `one` starts with, so nobody else has another one.
                (&FONT, choice(Some("jetbrains-mono"), None)),
            ],
            missing_tools: vec![],
            later_tools: vec![],
            old_defaults: false,
            sync: Sync::On {
                changed: changed.iter().map(|name| name.to_string()).collect(),
                fetched: Fetched::Before(Some(NOW - Duration::from_secs(7300))),
                version,
            },
        }
    }

    fn states(status: &Status) -> Vec<String> {
        let tasks = tasks(true, status, NOW).into_iter();
        tasks
            .map(|task| format!("{}: {}", task.label, task.state))
            .collect()
    }

    #[test]
    fn what_there_is_to_get_and_to_send() {
        assert_eq!(
            states(&synced(&[], Version::Compared { to_get: 0 })),
            [
                "Get changes: up to date as of 2 hours ago",
                "Send changes: changed only here: theme"
            ]
        );
        let mut status = synced(&["shell.zsh", "tools"], Version::Compared { to_get: 2 });
        status.choices.clear();
        status.missing_tools = vec!["bat".to_string()];
        assert_eq!(
            states(&status),
            [
                "Get changes: 2 new from your other machines, not installed: bat",
                "Send changes: changed only here: shell.zsh, tools"
            ]
        );
    }

    #[test]
    fn a_machine_by_itself() {
        let mut status = synced(&[], Version::NeverSent);
        status.sync = Sync::Off;
        assert_eq!(states(&status), ["Share: off, nothing leaves this machine"]);
        status.missing_tools = vec!["bat".to_string()];
        assert_eq!(states(&status)[0], "Complete: not installed: bat");
        assert_eq!(tasks(false, &status, NOW)[0].label, "Set up");
    }

    #[test]
    fn how_long_ago() {
        let ago = |seconds| ago(Duration::from_secs(seconds));
        assert_eq!(ago(59), "just now");
        assert_eq!(ago(60), "1 minute ago");
        assert_eq!(ago(2 * 3600), "2 hours ago");
        assert_eq!(ago(90 * 86400), "90 days ago");
    }
}
