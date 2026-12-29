//! `one terminal`: the app that the windows are in. Only the one that is picked gets installed.

use std::io;

use super::defaults::{self, STARTS};
use super::init::TOOLS_BEGUN;
use super::look::{Switched, everyones, switch};
use super::part::{SHARED, TERMINAL, THEME};
use super::{App, Person, Syncing};

/// In the notes on how to undo things.
const TITLE: &str = "## The terminal app";

impl Syncing<'_> {
    /// Switches this machine to a terminal app, or with `shared` back to everyone's. Installs it
    /// first if it isn't there, and changes nothing if that fails.
    pub fn switch_terminal(&self, person: &mut dyn Person, name: &str) -> io::Result<Switched> {
        let _lock = self.lock()?;
        let chosen = if name == SHARED {
            everyones(&TERMINAL, self.setup)?.unwrap_or_default()
        } else {
            name.to_string()
        };
        TERMINAL.check(&chosen)?;
        let tools = TERMINAL.tools(Some(&chosen));
        let app = tools.first().and_then(|tool| self.app_of(tool));
        if let Some((tool, app)) = app {
            if !self.system.has(tool) {
                self.get_terminal(person, tool, app, name)?;
            }
            self.note_terminal(&[tool.to_string()])?;
        }
        let mut switched = switch(&TERMINAL, self.setup, self.system, self.apps, name)?;
        if let Some(how) = app.and_then(|(_, app)| app.opens()) {
            switched.more.push(how.to_string());
        } else if app.is_none() && self.undo_has(TITLE)? {
            let notes = self.short(&self.setup.state.join(super::init::UNDO));
            switched.more.push(format!(
                "What is installed stays. How to take it away again: {notes}"
            ));
        }
        Ok(switched)
    }

    /// The app that this tool brings.
    fn app_of(&self, tool: &'static str) -> Option<(&'static str, &dyn App)> {
        let app = self.apps.iter().find(|app| app.tool() == Some(tool))?;
        Some((tool, *app))
    }

    fn get_terminal(
        &self,
        person: &mut dyn Person,
        tool: &str,
        app: &dyn App,
        name: &str,
    ) -> io::Result<()> {
        let title = app.name();
        if let Some(how) = self.system.no_installer() {
            return Err(io::Error::other(format!(
                "{title} isn't installed, so the terminal stays as it was. {how}"
            )));
        }
        let with = self.system.installer();
        person.say(&format!("{title} isn't here yet. {with} installs it now\n"))?;
        // Those of an `one init` that was stopped while it installed.
        self.note_tools()?;
        self.begin(TOOLS_BEGUN, tool)?;
        let left = self.install(person, &[tool.to_string()])?;
        self.note_tools()?;
        if left.is_empty() {
            return Ok(());
        }
        Err(io::Error::other(format!(
            "{title} isn't installed, so the terminal stays as it was. To try again: one terminal {name}"
        )))
    }

    /// Before one of these tools gets the look, if it brings a terminal app: starts its settings if
    /// there are none, and notes how to undo that.
    pub(super) fn note_terminal(&self, tools: &[String]) -> io::Result<()> {
        // Until then it gets nothing.
        if self.setup.choice(&THEME)?.now().is_none() {
            return Ok(());
        }
        let is_one = |tool: Option<&str>| tool.is_some_and(|tool| tools.iter().any(|t| t == tool));
        for start in STARTS.iter().filter(|start| is_one(start.needs)) {
            let path = start.file.path;
            let place = self.setup.home.join(path);
            let is_new = place.symlink_metadata().is_err();
            if is_new && defaults::theirs(self.setup, start).is_none() {
                self.undo(TITLE, &format!("rm ~/{path}"))?;
                defaults::put_start(self.setup, start)?;
            }
        }
        for app in self.apps.iter().filter(|app| is_one(app.tool())) {
            if let Some(how) = app.undo_theme() {
                self.undo(TITLE, &how)?;
            }
        }
        Ok(())
    }
}
