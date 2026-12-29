//! `one font`: the fonts to choose from. Only the one that is picked gets installed.

use std::io;

use super::look::{Switched, switch};
use super::part::{FONT, SHARED};
use super::sync::not_as_root;
use super::{App, Person, Setup, System};

/// Whose fonts these are: fonts/LICENSES.md.
const FONTS: &str = include_str!("../../fonts/fonts.txt");

/// A Nerd Font: one for code, with icons.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Font {
    /// What the person types.
    pub name: &'static str,
    /// What it's called.
    pub title: &'static str,
    /// The tool that brings it.
    pub tool: &'static str,
    /// The name of its plain letters, by which a program asks the system for it.
    pub postscript: &'static str,
    /// The file with those.
    pub file: &'static str,
}

impl Font {
    pub fn all() -> impl Iterator<Item = Font> {
        FONTS
            .lines()
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
            .map(|line| parse(line).unwrap_or_else(|| panic!("not a font: {line}")))
    }

    pub fn named(name: &str) -> io::Result<Font> {
        FONT.check(name)?;
        Ok(Font::all()
            .find(|font| font.name == name)
            .expect("it's a choice"))
    }

    /// What programs call it that don't go by the name of one of its styles. The file is named after
    /// it.
    pub fn family(&self) -> String {
        let (name, _) = self.file.split_once("NerdFont").unwrap_or((self.title, ""));
        format!("{name} Nerd Font")
    }

    /// The one that this tool brings.
    pub fn of(tool: &str) -> Option<Font> {
        Font::all().find(|font| font.tool == tool)
    }

    /// The one that a machine has with this choice. A choice of another version of `one` may be
    /// unknown here.
    pub fn chosen(name: Option<&str>) -> Font {
        let font = name.and_then(|name| Font::named(name).ok());
        font.unwrap_or_default()
    }
}

impl Default for Font {
    /// The one that `one` starts with.
    fn default() -> Font {
        let name = FONT.default.expect("there is one");
        Font::named(name).expect("it's in the list")
    }
}

fn parse(line: &'static str) -> Option<Font> {
    let parts: Vec<&str> = line.split(" | ").collect();
    let [name, title, tool, postscript, file] = parts[..] else {
        return None;
    };
    Some(Font {
        name,
        title,
        tool,
        postscript,
        file,
    })
}

/// Switches this machine to a font, or with `shared` back to everyone's. Installs it first if it
/// isn't there, and changes nothing if that fails.
pub fn switch_font(
    setup: &Setup,
    system: &dyn System,
    apps: &[&dyn App],
    person: &mut dyn Person,
    name: &str,
) -> io::Result<Switched> {
    not_as_root(system)?;
    let font = if name == SHARED {
        Font::chosen(setup.choice(&FONT)?.shared.as_deref())
    } else {
        Font::named(name)?
    };
    if !system.has(font.tool) {
        let title = font.title;
        if let Some(how) = system.no_installer() {
            return Err(io::Error::other(format!(
                "{title} isn't installed, so the font stays as it was. {how}"
            )));
        }
        let with = system.installer();
        person.say(&format!("{title} isn't here yet. {with} installs it now\n"))?;
        let done = system.install(&[font.tool.to_string()]);
        if !system.has(font.tool) {
            let why = done
                .err()
                .map_or(String::new(), |error| format!("{error}. "));
            return Err(io::Error::other(format!(
                "{why}{title} isn't installed, so the font stays as it was. To try again: one font {name}"
            )));
        }
    }
    switch(&FONT, setup, system, apps, name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_font_is_easy_to_type_and_says_whose_it_is() {
        let licenses = include_str!("../../fonts/LICENSES.md");
        let rows = licenses.lines().filter_map(|line| line.strip_prefix("| "));
        let named: Vec<&str> = rows.filter_map(|row| row.split(" | ").next()).collect();
        let mut last = "";
        for font in Font::all() {
            let name = font.name;
            assert!(last < name, "{name}: not in order, or twice");
            assert!(name.len() < 16, "{name}");
            let plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
            assert!(name.chars().all(plain), "{name}");
            assert!(named.contains(&name), "{name} isn't in LICENSES.md");
            last = name;
        }
        // The heading is a row too.
        assert_eq!(named.len(), Font::all().count() + 1);
    }

    #[test]
    fn every_font_is_a_nerd_font_that_a_profile_can_be_called_after() {
        for font in Font::all() {
            let Font { title, tool, .. } = font;
            assert!(tool.ends_with("-nerd-font"), "{tool}");
            // The icons in their full width: the others are "NFM" and "NFP".
            let (_, variant) = font.postscript.split_once("NF").unwrap();
            assert!(["", "-Regular", "-Reg"].contains(&variant), "{title}");
            let (_, kind) = font.file.split_once("NerdFont-Regular.").unwrap();
            assert!(["ttf", "otf"].contains(&kind), "{title}");
            let plain = |c: char| c.is_ascii_alphanumeric() || c == ' ';
            assert!(title.chars().all(plain), "{title}");
            assert!(!title.ends_with(|c: char| c.is_ascii_digit()), "{title}");
        }
        assert_eq!(Font::default().tool, "jetbrains-mono-nerd-font");
        assert_eq!(Font::default().family(), "JetBrainsMono Nerd Font");
    }
}
