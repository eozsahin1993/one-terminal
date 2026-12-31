//! `one tools`: gets the tools that only come once they're used. The shell runs it for one that someone
//! types and that isn't here yet: see start.zsh.

use std::io;

use super::init::TOOLS_BEGUN;
use super::setup::LATER_TOOLS;
use super::{Person, Syncing, visible};

impl Syncing<'_> {
    /// Installs this one, or all of them, after a yes. Are they here now?
    pub fn get_tools(&self, person: &mut dyn Person, name: Option<&str>) -> io::Result<bool> {
        let named = LATER_TOOLS
            .iter()
            .filter(|(tool, _)| name.is_none_or(|name| name == *tool));
        let named: Vec<&(&str, u32)> = named.collect();
        if named.is_empty() {
            let all: Vec<&str> = LATER_TOOLS.iter().map(|(tool, _)| *tool).collect();
            return Err(io::Error::other(format!(
                "`one tools` doesn't have \"{}\", only these: {}",
                visible(name.unwrap_or_default()),
                all.join(", ")
            )));
        }
        let missing = named.iter().filter(|(tool, _)| !self.system.has(tool));
        let (missing, sizes): (Vec<&str>, Vec<u32>) = missing.copied().copied().unzip();
        let names = missing.join(", ");
        if missing.is_empty() {
            person.say(&match name {
                Some(name) => format!("{name} is here already\n"),
                None => "all tools are here already\n".to_string(),
            })?;
            return Ok(true);
        }
        if let Some(how) = self.system.no_installer() {
            return Err(io::Error::other(format!("{names}: not here yet. {how}")));
        }
        let one = missing.len() == 1;
        if !person.ask(&format!(
            "{names} {} here yet: about {} MB, with {}. Install {} now?",
            if one { "isn't" } else { "aren't" },
            sizes.iter().sum::<u32>(),
            self.system.installer(),
            if one { "it" } else { "them" }
        ))? {
            person.say("nothing was installed\n")?;
            return Ok(false);
        }
        let _lock = self.lock()?;
        // Those of an `one init` that was stopped while it installed.
        self.note_tools()?;
        self.begin(TOOLS_BEGUN, &missing.join("\n"))?;
        let missing: Vec<String> = missing.into_iter().map(String::from).collect();
        let left = self.install(person, &missing)?;
        self.note_tools()?;
        if left.is_empty() {
            return Ok(true);
        }
        Err(io::Error::other(format!(
            "not installed: {}. To try again: one tools",
            left.join(", ")
        )))
    }
}
