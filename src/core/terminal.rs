//! `one terminal`: the app that the windows are in. Only the one that is picked gets installed.

use std::io;

use super::defaults::{self, STARTS};
use super::init::TOOLS_BEGUN;
use super::look::{Switched, everyones, switch};
use super::part::{APPLES, SHARED, TERMINAL, THEME};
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

    /// After `one init`: where all of it is to be seen. A new window of the app that they are in now
    /// may have nothing of it.
    pub(super) fn where_to_go_on(&self) -> io::Result<String> {
        let chosen = self.setup.choice(&TERMINAL)?;
        let name = chosen.now().or(TERMINAL.default);
        let mut apps = self.apps.iter();
        let app = apps.find(|app| app.terminal() == name && app.is_here(self.system));
        Ok(match app.and_then(|app| Some((app.name(), app.opens()?))) {
            Some((name, how)) => format!("Go on in {name}, which has it all.\n{how}\n"),
            None => "A new terminal window has it all.\n".to_string(),
        })
    }

    /// If the terminal app that is chosen is among what couldn't be installed: what they have.
    pub(super) fn without_terminal(&self, failed: &[String]) -> io::Result<String> {
        let chosen = self.setup.choice(&TERMINAL)?;
        let tools = TERMINAL.tools(chosen.now());
        let app = tools
            .iter()
            .find(|tool| failed.iter().any(|other| other == *tool));
        let Some((_, app)) = app.and_then(|tool| self.app_of(tool)) else {
            return Ok(String::new());
        };
        Ok(format!(
            "\nUntil {title} is here, {APPLES} has it all. To do without {title}: one terminal {}",
            TERMINAL.default.unwrap_or_default(),
            title = app.name()
        ))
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
