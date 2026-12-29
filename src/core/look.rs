//! How this machine looks: what is chosen of its theme and its font, for the apps that show it.

use std::fmt;
use std::io;
use std::path::Path;

use super::part::{EDITOR, FONT, PROMPT, Part, SHARED, SIZE, TERMINAL, THEME};
use super::sync::not_as_root;
use super::{
    Editor, Font, Person, Setup, Syncing, System, Theme, editor, first_version, plain, prompt,
    switch_font,
};

/// What an app is to look like.
#[derive(Debug, Clone, PartialEq)]
pub struct Look {
    pub theme: Theme,
    pub font: Font,
    /// Has the person chosen it? Else it's what `one` starts with, and one that was set in the app
    /// itself since then may stay.
    pub font_is_chosen: bool,
    /// None if none is chosen: then the letters are as large as they are in the app.
    pub size: Option<u32>,
    /// What there is to say about the font. Each app that has it says so.
    pub notes: Vec<String>,
}

impl Look {
    /// The look of this machine. None as long as no theme is chosen.
    ///
    /// A font that isn't installed would have the system take any other. So then it's the one that
    /// `one` starts with, if that is there, and that is said.
    pub fn here(setup: &Setup, system: &dyn System) -> io::Result<Option<Look>> {
        let theme = setup.choice(&THEME)?;
        let Some(theme) = theme.now() else {
            return Ok(None);
        };
        let mut look = Look::new(Theme::named(theme)?);
        let default = look.font;
        let name = setup.choice(&FONT)?;
        if let Some(name) = name.now() {
            look.font_is_chosen = true;
            match Font::named(name) {
                Ok(font) if !system.has(font.tool) && system.has(default.tool) => {
                    look.notes.push(format!(
                        "{} isn't installed, so this has {} for now. To get it: one font {}",
                        font.title, default.title, font.name
                    ));
                }
                Ok(font) => look.font = font,
                Err(error) => look
                    .notes
                    .push(format!("{error}. So this has {}", default.title)),
            }
        }
        if !system.has(look.font.tool) {
            look.notes.push(format!(
                "Its font, {} Nerd Font, isn't installed. See: one status",
                look.font.title
            ));
        }
        if let Some(size) = setup.choice(&SIZE)?.now() {
            match SIZE.check(size) {
                Ok(()) => look.size = size.parse().ok(),
                Err(error) => look.notes.push(error.to_string()),
            }
        }
        Ok(Some(look))
    }

    /// A theme, with all else as `one` starts with it.
    pub fn new(theme: Theme) -> Look {
        Look {
            theme,
            font: Font::default(),
            font_is_chosen: false,
            size: None,
            notes: Vec::new(),
        }
    }
}

/// Something that takes a theme.
pub trait App {
    /// How to take our colors out again, if no copy of what was there says it.
    fn undo_theme(&self) -> Option<String> {
        None
    }

    fn name(&self) -> &'static str;

    /// The tool that brings it, if not every machine has the app.
    fn tool(&self) -> Option<&'static str> {
        None
    }

    /// Is it on this machine, and in use? If not, it's left alone, and nothing is said about it.
    fn is_here(&self, system: &dyn System) -> bool {
        self.tool().is_none_or(|tool| system.has(tool))
    }

    /// Which choice of `one terminal` it is, if it's one.
    fn terminal(&self) -> Option<&'static str> {
        None
    }

    /// For a terminal app: does `one` run in one of its windows?
    fn inside(&self) -> bool {
        false
    }

    /// For a terminal app: how to open it, for the person. None if they are in it.
    fn opens(&self) -> Option<&'static str> {
        None
    }

    /// Which editors it is, if it's one: then a switch to one of those gives it its colors.
    fn editors(&self) -> &'static [&'static str] {
        &[]
    }

    /// Makes the look this app's. Changes nothing that is the person's own without keeping it.
    fn take(&self, look: &Look, system: &dyn System) -> io::Result<Took>;

    /// Does it show the font and its size? All others only have the theme.
    fn has_font(&self) -> bool {
        false
    }

    /// The person's file that the theme is written into, if there is one. It is shared without the
    /// theme, which is this machine's.
    fn file(&self) -> Option<&Path> {
        None
    }

    /// Where that file usually is, from the home folder. It's shared under this name.
    fn place(&self) -> Option<&'static str> {
        None
    }

    /// Is this one of its settings files, from the home folder?
    fn reads(&self, path: &str) -> bool {
        self.place() == Some(path)
    }

    /// Is there a theme in this text that isn't one of ours? Then it's not to be lost.
    fn has_own_theme(&self, _text: &str) -> bool {
        false
    }

    /// The text of that file without the theme. None if it can't be told which part that is.
    fn without_theme(&self, text: &str) -> Option<String> {
        Some(text.to_string())
    }

    /// The other way: a text without a theme, with the one that `here` has. None if that can't be
    /// told, or if the theme couldn't be taken out again.
    fn with_theme_of(&self, shared: &str, _here: &str) -> Option<String> {
        Some(shared.to_string())
    }

    /// Could the app read this? Yes, if it can't be asked.
    fn can_read(&self, _text: &str, _system: &dyn System) -> bool {
        true
    }

    /// If a theme takes the place of something here that the person has chosen, such as a profile
    /// for new windows: the lines for a shell that put the last such choice back.
    fn own_choice(&self) -> Option<String> {
        None
    }

    /// Its settings just came from another machine, for the first time.
    fn came(&self) -> io::Result<()> {
        Ok(())
    }

    /// Has the app take what is new in that file, if it's running.
    fn reload(&self, _system: &dyn System) -> bool {
        false
    }
}

/// What came of it, in words for the person.
#[derive(Debug, Default, PartialEq)]
pub struct Took {
    pub what: String,
    /// What else there is to know, or left for them to do.
    pub notes: Vec<String>,
}

impl Took {
    pub fn new(what: impl Into<String>) -> Self {
        Took {
            what: what.into(),
            notes: Vec::new(),
        }
    }

    pub fn note(mut self, note: impl Into<String>) -> Self {
        self.notes.push(note.into());
        self
    }
}

#[derive(Debug)]
pub struct Switched {
    /// To what, and for whom.
    to: String,
    apps: Vec<(&'static str, io::Result<Took>)>,
    /// What else there is to say, a line each.
    pub(super) more: Vec<String>,
}

impl Switched {
    pub fn all_well(&self) -> bool {
        self.apps.iter().all(|(_, took)| took.is_ok())
    }

    /// A line each, and those about an app with its name, or with "" for more about the same one.
    pub fn lines(&self) -> Vec<(Option<&'static str>, String)> {
        let mut lines: Vec<_> = self.to.lines().map(|line| (None, line.into())).collect();
        for (app, took) in &self.apps {
            match took {
                Ok(took) => {
                    lines.push((Some(*app), took.what.clone()));
                    lines.extend(took.notes.iter().map(|note| (Some(""), note.clone())));
                }
                Err(error) => lines.push((Some(*app), format!("failed: {error}"))),
            }
        }
        lines.extend(self.more.iter().map(|line| (None, line.clone())));
        lines
    }
}

impl Syncing<'_> {
    /// `one <part> <choice>`: switches this machine, and first installs what that takes.
    pub fn swap(&self, part: &Part, person: &mut dyn Person, name: &str) -> io::Result<Switched> {
        let (setup, system, apps) = (self.setup, self.system, self.apps);
        first_version::check_done(setup)?;
        if *part == FONT {
            switch_font(setup, system, apps, person, name)
        } else if *part == EDITOR {
            self.switch_editor(person, name)
        } else if *part == TERMINAL {
            self.switch_terminal(person, name)
        } else {
            switch(part, setup, system, apps, name)
        }
    }
}

/// Switches this machine to another choice of a part, or with `shared` back to everyone's.
/// One app that can't take it doesn't keep it from the others.
pub fn switch(
    part: &Part,
    setup: &Setup,
    system: &dyn System,
    apps: &[&dyn App],
    name: &str,
) -> io::Result<Switched> {
    not_as_root(system)?;
    plain::mend(setup, system, apps)?;
    let shared = name == SHARED;
    let name = if shared {
        everyones(part, setup)?.ok_or_else(|| {
            io::Error::other(format!(
                "there is no shared {} yet, so this machine keeps its own",
                part.word
            ))
        })?
    } else {
        name.to_string()
    };
    part.check(&name)?;
    setup.set_own(part, (!shared).then_some(&name))?;
    let to = match (shared, setup.is_shared()) {
        (true, true) => format!("{name}, as on the other machines"),
        (true, false) => format!("{name}, the {} of your setup", part.word),
        (false, _) => format!("{name}, on this machine only"),
    };
    give(&[part], setup, system, apps, to)
}

/// Has the apps take what is chosen of these parts by now, all at once.
pub(super) fn show(
    parts: &[&Part],
    setup: &Setup,
    system: &dyn System,
    apps: &[&dyn App],
) -> io::Result<Switched> {
    not_as_root(system)?;
    plain::mend(setup, system, apps)?;
    let mut to = Vec::new();
    for part in parts {
        to.push(format!("{}: {}", part.word, part.now(setup)?));
    }
    give(parts, setup, system, apps, to.join("\n"))
}

/// What all machines have that chose nothing of their own.
pub(super) fn everyones(part: &Part, setup: &Setup) -> io::Result<Option<String>> {
    let shared = setup.choice(part)?.shared;
    Ok(shared.or(part.default.map(String::from)))
}

/// Gives this machine's look to all apps that show one of these parts.
fn give(
    parts: &[&Part],
    setup: &Setup,
    system: &dyn System,
    apps: &[&dyn App],
    mut to: String,
) -> io::Result<Switched> {
    // The prompt is starship's, with or without a theme. The editor is the shell's, and has the
    // colors of a theme. Everything else is for the apps.
    let mut done = Vec::new();
    if parts.contains(&&PROMPT) {
        done.push(("starship", prompt::take(setup, system)));
    }
    let mut editor = None;
    let mut more = Vec::new();
    if parts.contains(&&EDITOR) {
        editor = Some(Editor::here(setup)?.name);
        more = editor::notes(setup)?;
    }
    // Only a terminal app has the font, and a new one gets all of it.
    let has_font = [&FONT, &SIZE, &TERMINAL]
        .iter()
        .any(|part| parts.contains(part));
    let has_all = |app: &dyn App| parts.contains(&&THEME) || (has_font && app.has_font());
    let is_editor = |app: &dyn App| editor.is_some_and(|name| app.editors().contains(&name));
    let shows = |app: &&&dyn App| app.is_here(system) && (has_all(**app) || is_editor(**app));
    let apps: Vec<&&dyn App> = apps.iter().filter(shows).collect();
    if apps.is_empty() {
        return Ok(Switched {
            to,
            apps: done,
            more,
        });
    }
    let Some(look) = Look::here(setup, system)? else {
        let names = apps.iter().filter(|app| has_all(***app));
        let names: Vec<&str> = names.map(|app| app.name()).collect();
        if !names.is_empty() {
            to += &format!(
                "\n{} gets it once you choose a theme: one theme <theme>",
                names.join(", ")
            );
        }
        return Ok(Switched {
            to,
            apps: done,
            more,
        });
    };
    let take = |app: &&&dyn App| {
        let mut took = app.take(&look, system);
        if let (Ok(took), true) = (&mut took, app.has_font()) {
            took.notes.extend(look.notes.iter().cloned());
        }
        (app.name(), took)
    };
    // It's the editor that is new, not its colors. So only what went wrong with those, or is left to do.
    let is_news = |app: &dyn App, took: &io::Result<Took>| {
        has_all(app) || took.as_ref().map_or(true, |took| !took.notes.is_empty())
    };
    let taken = apps.iter().map(|app| (app, take(app)));
    let taken = taken.filter(|(app, (_, took))| is_news(***app, took));
    done.extend(taken.map(|(_, took)| took));
    Ok(Switched {
        to,
        apps: done,
        more,
    })
}

impl fmt::Display for Switched {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        for (app, line) in self.lines() {
            match app {
                Some(app) => writeln!(f, "{app:<12} {line}")?,
                None => writeln!(f, "{line}")?,
            }
        }
        Ok(())
    }
}
