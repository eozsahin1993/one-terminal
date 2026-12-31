//! `one tools`: gets the tools that only come once they're used. The shell runs it for one that someone
//! types and that isn't here yet: see start.zsh.

use std::io;

use super::init::TOOLS_BEGUN;
use super::setup::{LATER_TOOLS, Later};
use super::{Person, Syncing, visible};

impl Syncing<'_> {
    /// Installs this one, or all of them, after a yes. Are they here now?
    pub fn get_tools(&self, person: &mut dyn Person, command: Option<&str>) -> io::Result<bool> {
        let named: Vec<&Later> = LATER_TOOLS
            .iter()
            .filter(|later| command.is_none_or(|command| command == later.command))
            .collect();
        if named.is_empty() {
            return Err(io::Error::other(format!(
                "`one tools` doesn't have \"{}\", only these: {}",
                visible(command.unwrap_or_default()),
                commands(LATER_TOOLS.iter())
            )));
        }
        let is_missing = |later: &&&Later| !self.system.has(later.tool);
        let missing: Vec<&Later> = named.iter().filter(is_missing).copied().collect();
        if missing.is_empty() {
            person.say(&match command {
                Some(command) => format!("{command} is here already\n"),
                None => "all tools are here already\n".to_string(),
            })?;
            return Ok(true);
        }
        let names = commands(missing.iter().copied());
        if let Some(how) = self.system.no_installer() {
            return Err(io::Error::other(format!("{names}: not here yet. {how}")));
        }
        let one = missing.len() == 1;
        if !person.ask(&format!(
            "{names} {} here yet: about {} MB, with {}. Install {} now?",
            if one { "isn't" } else { "aren't" },
            missing.iter().map(|later| later.megabytes).sum::<u32>(),
            self.system.installer(),
            if one { "it" } else { "them" }
        ))? {
            person.say("nothing was installed\n")?;
            return Ok(false);
        }
        let _lock = self.lock()?;
        // Those of an `one init` that was stopped while it installed.
        self.note_tools()?;
        let tools: Vec<String> = missing.iter().map(|later| later.tool.to_string()).collect();
        self.begin(TOOLS_BEGUN, &tools.join("\n"))?;
        let left = self.install(person, &tools)?;
        self.note_tools()?;
        if left.is_empty() {
            return Ok(true);
        }
        Err(io::Error::other(format!(
            "not installed: {}. To try again: one tools",
            commands(
                named
                    .into_iter()
                    .filter(|later| left.iter().any(|tool| tool == later.tool))
            )
        )))
    }
}

fn commands<'a>(of: impl Iterator<Item = &'a Later>) -> String {
    let commands: Vec<&str> = of.map(|later| later.command).collect();
    commands.join(", ")
}
