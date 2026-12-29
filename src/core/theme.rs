//! `one theme`: one set of colors, from which each app's theme is written.

use std::fmt;
use std::io;
use std::path::Path;

use super::sync::not_as_root;
use super::{Setup, System, json, plain};

/// Whose colors these are: themes/LICENSES.md.
const THEMES: &str = include_str!("../../themes/themes.txt");

/// What `one theme` takes for "the one that all machines have".
pub const SHARED: &str = "shared";

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Color(pub u8, pub u8, pub u8);

/// A dark theme.
#[derive(Debug, Clone, PartialEq)]
pub struct Theme {
    pub name: &'static str,
    pub background: Color,
    pub text: Color,
    pub cursor: Color,
    /// The background of selected text, which keeps its own color.
    pub selection: Color,
    /// The 16 terminal colors: black, red, green, yellow, blue, magenta, cyan, white, then bright.
    pub ansi: [Color; 16],
}

/// Something that takes a theme.
pub trait App {
    /// How to take our colors out again, if no copy of what was there says it.
    fn undo_theme(&self) -> Option<String> {
        None
    }

    fn name(&self) -> &'static str;

    /// Is it on this machine? If not, nothing is said about it. An app that comes with `one` always
    /// is.
    fn is_here(&self, _system: &dyn System) -> bool {
        true
    }

    /// Makes the theme this app's. Changes nothing that is the person's own without keeping it.
    fn take(&self, theme: &Theme, system: &dyn System) -> io::Result<Took>;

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
    theme: &'static str,
    whose: &'static str,
    apps: Vec<(&'static str, io::Result<Took>)>,
}

impl Switched {
    pub fn all_well(&self) -> bool {
        self.apps.iter().all(|(_, took)| took.is_ok())
    }
}

/// Switches this machine to a theme, or with `shared` back to everyone's.
/// One app that can't take it doesn't keep it from the others.
pub fn switch(
    setup: &Setup,
    system: &dyn System,
    apps: &[&dyn App],
    name: &str,
) -> io::Result<Switched> {
    not_as_root(system)?;
    plain::mend(setup, system, apps)?;
    let shared = name == SHARED;
    let theme = if shared {
        let name = setup.shared_theme()?.ok_or_else(|| {
            io::Error::other("there is no shared theme yet, so this machine keeps its own")
        })?;
        Theme::named(&name)?
    } else {
        Theme::named(name)?
    };
    setup.set_own_theme((!shared).then_some(theme.name))?;
    Ok(Switched {
        theme: theme.name,
        whose: match (shared, setup.is_shared()) {
            (true, true) => "as on the other machines",
            (true, false) => "the theme of your setup",
            (false, _) => "on this machine only",
        },
        apps: apps
            .iter()
            .filter(|app| app.is_here(system))
            .map(|app| (app.name(), app.take(&theme, system)))
            .collect(),
    })
}

impl fmt::Display for Switched {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        writeln!(f, "{}, {}", self.theme, self.whose)?;
        for (app, took) in &self.apps {
            match took {
                Ok(took) => {
                    writeln!(f, "{app:<12} {}", took.what)?;
                    for note in &took.notes {
                        writeln!(f, "{:<12} {note}", "")?;
                    }
                }
                Err(error) => writeln!(f, "{app:<12} failed: {error}")?,
            }
        }
        Ok(())
    }
}

/// The names of all themes, and which ones are in use.
pub fn list(setup: &Setup) -> io::Result<String> {
    let mut list: String = Theme::all()
        .map(|theme| theme.name.to_string() + "\n")
        .collect();
    list += "\n";
    list += &match (setup.own_theme()?, setup.shared_theme()?) {
        // Without syncing there are no other machines.
        (Some(theme), _) | (None, Some(theme)) if !setup.is_shared() => format!("now: {theme}\n"),
        (Some(own), Some(shared)) => {
            format!("now: {own}, on this machine only. Shared: {shared}\n")
        }
        (Some(own), None) => format!("now: {own}, on this machine only\n"),
        (None, Some(shared)) => format!("now: {shared}, as on the other machines\n"),
        (None, None) => "now: none chosen. To switch: one theme <theme>\n".to_string(),
    };
    Ok(list)
}

/// The same as `list`, for scripts and agents, on one line.
pub fn themes_json(setup: &Setup) -> io::Result<String> {
    let (own, shared) = (setup.own_theme()?, setup.shared_theme()?);
    let (own, shared) = (own.as_deref(), shared.as_deref());
    let list = json::object(&[
        ("theme", json::string_or_null(own.or(shared))),
        ("own_theme", json::string_or_null(own)),
        ("shared_theme", json::string_or_null(shared)),
        ("themes", json::array(Theme::all().map(|theme| theme.name))),
    ]);
    Ok(list + "\n")
}

impl Theme {
    pub fn all() -> impl Iterator<Item = Theme> {
        THEMES
            .lines()
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
            .map(|line| parse(line).unwrap_or_else(|| panic!("not a theme: {line}")))
    }

    pub fn named(name: &str) -> io::Result<Theme> {
        Theme::all()
            .find(|theme| theme.name == name)
            .ok_or_else(|| {
                io::Error::other(format!("no theme \"{name}\". See them all: one theme"))
            })
    }
}

fn parse(line: &'static str) -> Option<Theme> {
    let mut parts = line.split(" | ");
    let (name, _scheme) = (parts.next()?, parts.next()?);
    let colors: Option<Vec<Color>> = parts.next()?.split(' ').map(Color::from_hex).collect();
    let [background, text, cursor, selection, ansi @ ..] = &colors?[..] else {
        return None;
    };
    Some(Theme {
        name,
        background: *background,
        text: *text,
        cursor: *cursor,
        // Some schemes also turn selected text dark, on a light color. Not every app can.
        selection: if text.contrast(*selection) < 3.0 {
            background.mix(*text, 0.2)
        } else {
            *selection
        },
        ansi: ansi.try_into().ok()?,
    })
}

impl Color {
    fn from_hex(hex: &str) -> Option<Color> {
        let number = u32::from_str_radix(hex, 16)
            .ok()
            .filter(|_| hex.len() == 6)?;
        let [_, red, green, blue] = number.to_be_bytes();
        Some(Color(red, green, blue))
    }

    /// This color with a share of another in it, from 0 to 1.
    pub fn mix(self, other: Color, share: f64) -> Color {
        let part =
            |a: u8, b: u8| (f64::from(a) + (f64::from(b) - f64::from(a)) * share).round() as u8;
        Color(
            part(self.0, other.0),
            part(self.1, other.1),
            part(self.2, other.2),
        )
    }

    /// How light it looks, from 0 to 1, as WCAG has it.
    pub fn luminance(self) -> f64 {
        let linear = |part: u8| {
            let part = f64::from(part) / 255.0;
            if part <= 0.04045 {
                part / 12.92
            } else {
                ((part + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(self.0) + 0.7152 * linear(self.1) + 0.0722 * linear(self.2)
    }

    /// From 1, the same, to 21, black on white.
    pub fn contrast(self, other: Color) -> f64 {
        let (one, other) = (self.luminance() + 0.05, other.luminance() + 0.05);
        one.max(other) / one.min(other)
    }
}

/// As `#1a1b26`.
impl fmt::Display for Color {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "#{:02x}{:02x}{:02x}", self.0, self.1, self.2)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_theme_is_dark_and_can_be_read() {
        let mut names: Vec<&str> = Vec::new();
        for theme in Theme::all() {
            let name = theme.name;
            assert_ne!(name, SHARED);
            assert!(
                names.last().is_none_or(|last| *last < name),
                "{name}: not in order, or twice"
            );
            assert!(theme.background.luminance() < 0.1, "{name} isn't dark");
            assert!(
                theme.text.contrast(theme.background) > 4.0,
                "{name}: the text"
            );
            assert!(
                theme.text.contrast(theme.selection) >= 2.9,
                "{name}: selected text"
            );
            names.push(name);
        }
        assert!(names.contains(&"tokyo-night"));
    }

    #[test]
    fn every_theme_says_whose_it_is() {
        let licenses = include_str!("../../themes/LICENSES.md");
        let named: Vec<&str> = licenses
            .lines()
            .filter_map(|line| line.strip_prefix("| ")?.split(" | ").next())
            .flat_map(|themes| themes.split(", "))
            .collect();
        for theme in Theme::all() {
            assert!(
                named.contains(&theme.name),
                "{} isn't in LICENSES.md",
                theme.name
            );
        }
    }
}
