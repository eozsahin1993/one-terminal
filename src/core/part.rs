//! What a person can swap, each by itself: the theme, the font, the size of its letters, the prompt,
//! the editor, the terminal app.
//! All of them go by the same rules, and those are here and in `look`:
//! - One choice is for all machines, a file in the setup that syncs. Another is for one machine only,
//!   the same file in the state folder, which never leaves it unless `one push` asks. That one wins.
//! - `one <part>` lists the choices, `one <part> <choice>` is for this machine, and
//!   `one <part> shared` goes back to everyone's.
//!
//! A new part is a `Part` below, in `PARTS`, and a command in `main`. All else here follows: what
//! `one status`, `one push`, `one pull`, `one back` and `--json` do with it.

use std::io;
use std::ops::RangeInclusive;

use super::files::{Files, visible};
use super::setup::entries;
use super::{Editor, Font, Prompt, Setup, Theme, json};

/// What each part takes for "the one that all machines have".
pub const SHARED: &str = "shared";

pub static THEME: Part = Part {
    file: "theme",
    path: ".config/one/theme",
    key: "theme",
    word: "theme",
    command: "one theme",
    default: None,
    choices: Choices::Names(|| Theme::all().map(|theme| theme.name).collect()),
    tools: |_| vec![],
};

pub static FONT: Part = Part {
    file: "font",
    path: ".config/one/font",
    key: "font",
    word: "font",
    command: "one font",
    default: Some("jetbrains-mono"),
    choices: Choices::Names(|| Font::all().map(|font| font.name).collect()),
    tools: |name| vec![Font::chosen(name).tool],
};

/// Without a choice, the letters are as large as the person has them in the app.
pub static SIZE: Part = Part {
    file: "font-size",
    path: ".config/one/font-size",
    key: "font_size",
    word: "font size",
    command: "one font size",
    default: None,
    choices: Choices::Numbers(8..=40),
    tools: |_| vec![],
};

pub static PROMPT: Part = Part {
    file: "prompt",
    path: ".config/one/prompt",
    key: "prompt",
    word: "prompt",
    command: "one prompt",
    default: Some("two-lines"),
    choices: Choices::Names(|| Prompt::all().map(|prompt| prompt.name).collect()),
    tools: |_| vec![],
};

pub static EDITOR: Part = Part {
    file: "editor",
    path: ".config/one/editor",
    key: "editor",
    word: "editor",
    command: "one editor",
    default: Some("lazyvim"),
    choices: Choices::Names(|| Editor::all().map(|editor| editor.name).collect()),
    tools: |name| Editor::chosen(name).tools.to_vec(),
};

/// The app that the windows are in. `terminal` is a folder in the state folder already.
pub static TERMINAL: Part = Part {
    file: "terminal-app",
    path: ".config/one/terminal-app",
    key: "terminal",
    word: "terminal",
    command: "one terminal",
    default: Some("apple"),
    choices: Choices::Names(|| vec!["apple", GHOSTTY]),
    tools: |name| {
        if name == Some(GHOSTTY) {
            vec![GHOSTTY]
        } else {
            vec![]
        }
    },
};

/// Its choice and its tool have the same name.
const GHOSTTY: &str = "ghostty";

pub static PARTS: [&Part; 6] = [&THEME, &FONT, &SIZE, &PROMPT, &EDITOR, &TERMINAL];

#[derive(Debug)]
pub struct Part {
    /// Its name in both folders.
    pub file: &'static str,
    /// The one for all machines, from the home folder.
    pub path: &'static str,
    /// In JSON, also with `own_` and `shared_` before it.
    pub key: &'static str,
    /// What people call it.
    pub word: &'static str,
    pub command: &'static str,
    /// What it is before anyone has chosen.
    pub default: Option<&'static str>,
    choices: Choices,
    /// The tools that have to be there for this choice, or for none.
    tools: fn(Option<&str>) -> Vec<&'static str>,
}

#[derive(Debug)]
enum Choices {
    Names(fn() -> Vec<&'static str>),
    Numbers(RangeInclusive<u32>),
}

/// What is chosen of a part.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Choice {
    /// For this machine only.
    pub own: Option<String>,
    /// For all machines.
    pub shared: Option<String>,
}

impl Choice {
    pub fn now(&self) -> Option<&str> {
        self.own.as_deref().or(self.shared.as_deref())
    }
}

impl PartialEq for Part {
    fn eq(&self, other: &Part) -> bool {
        self.path == other.path
    }
}

impl Part {
    /// The part whose shared choice is this file.
    pub fn at(path: &str) -> Option<&'static Part> {
        PARTS.into_iter().find(|part| part.path == path)
    }

    /// Is there such a choice? The error says it to the person.
    pub fn check(&self, name: &str) -> io::Result<()> {
        let (word, command) = (self.word, self.command);
        let shown = visible(name);
        let (known, help) = match &self.choices {
            Choices::Names(names) => (names().contains(&name), format!("See them all: {command}")),
            Choices::Numbers(range) => {
                let number = name.parse().ok().filter(|number| range.contains(number));
                (
                    number.is_some_and(|number: u32| number.to_string() == name),
                    format!(
                        "It's a whole number from {} to {}",
                        range.start(),
                        range.end()
                    ),
                )
            }
        };
        if known {
            return Ok(());
        }
        Err(io::Error::other(format!("no {word} \"{shown}\". {help}")))
    }

    /// The tools that have to be there for this choice, or for none. Only those get installed.
    pub fn tools(&self, name: Option<&str>) -> Vec<&'static str> {
        (self.tools)(name)
    }

    /// Is its file in these nothing but a choice that `one` knows? Then there is nothing in it that
    /// could run. Also if there is no such file.
    pub(super) fn is_only_a_choice(&self, files: &Files) -> bool {
        files.get(self.path).is_none_or(|file| {
            let name = String::from_utf8_lossy(&file.content);
            !file.executable && self.check(name.trim()).is_ok()
        })
    }

    /// What these files have as everyone's choice.
    pub(super) fn chosen_in(&self, files: &Files) -> Option<String> {
        let text = String::from_utf8_lossy(&files.get(self.path)?.content);
        entries(&text).into_iter().next()
    }

    /// `font` in `one font`, `size` in `one font size`.
    pub fn label(&self) -> &'static str {
        self.command.rsplit(' ').next().unwrap_or(self.command)
    }

    /// All there is to choose from, and what is chosen now.
    pub fn list(&self, setup: &Setup) -> io::Result<String> {
        let list = match &self.choices {
            Choices::Names(names) => names().join("\n"),
            Choices::Numbers(range) => {
                format!("a whole number from {} to {}", range.start(), range.end())
            }
        };
        Ok(format!("{list}\n\nnow: {}\n", self.now(setup)?))
    }

    /// What is chosen now, and for which machines.
    pub fn now(&self, setup: &Setup) -> io::Result<String> {
        let choice = setup.choice(self)?;
        Ok(match (&choice.own, &choice.shared) {
            // Without syncing there are no other machines.
            (Some(name), _) | (None, Some(name)) if !setup.is_shared() => name.clone(),
            (Some(own), Some(shared)) => format!("{own}, on this machine only. Shared: {shared}"),
            (Some(own), None) => format!("{own}, on this machine only"),
            (None, Some(shared)) => format!("{shared}, as on the other machines"),
            (None, None) => match (self.default, &self.choices) {
                (Some(default), _) => format!("{default}, which `one` starts with"),
                (None, Choices::Names(_)) => {
                    format!("none chosen. To switch: {} <{}>", self.command, self.word)
                }
                (None, Choices::Numbers(_)) => {
                    format!("none chosen. To set it: {} <number>", self.command)
                }
            },
        })
    }

    /// For `--json`: the one in use, this machine's own and everyone's.
    pub(super) fn json(&self, choice: &Choice) -> [(String, String); 3] {
        let is_number =
            |name: &str| matches!(self.choices, Choices::Numbers(_)) && self.check(name).is_ok();
        let value = |name: Option<&str>| match name {
            Some(name) if is_number(name) => name.to_string(),
            name => json::string_or_null(name),
        };
        let key = self.key;
        [
            (key.to_string(), value(choice.now().or(self.default))),
            (format!("own_{key}"), value(choice.own.as_deref())),
            (format!("shared_{key}"), value(choice.shared.as_deref())),
        ]
    }
}

/// `one theme --json` and the like, on one line: what is chosen of these parts, then the names that
/// the first of them has to choose from.
pub fn parts_json(parts: &[&Part], setup: &Setup) -> io::Result<String> {
    let mut pairs = Vec::new();
    for part in parts {
        pairs.extend(part.json(&setup.choice(part)?));
    }
    if let Some((part, Choices::Names(names))) = parts.first().map(|part| (part, &part.choices)) {
        pairs.push((format!("{}s", part.key), json::array(names())));
    }
    Ok(json::object(&pairs) + "\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_choice_that_a_part_has() {
        for (part, good, bad) in [
            (&THEME, "nord", "nordd"),
            (&FONT, "hack", "Hack"),
            (&PROMPT, "plain", "plane"),
            (&SIZE, "14", "014"),
            (&SIZE, "8", "7"),
            (&SIZE, "40", "41"),
            (&SIZE, "12", "12.5"),
            (&SIZE, "13", "+13"),
            (&EDITOR, "vim", "vi"),
            (&TERMINAL, "ghostty", "iterm"),
        ] {
            assert!(part.check(good).is_ok(), "{good}");
            assert!(part.check(bad).is_err(), "{bad}");
        }
        assert_eq!(
            SIZE.check("big").unwrap_err().to_string(),
            "no font size \"big\". It's a whole number from 8 to 40"
        );
    }

    #[test]
    fn every_part_is_a_part_of_its_own() {
        for part in PARTS {
            assert_eq!(Part::at(part.path), Some(part));
            assert_eq!(part.path, format!(".config/one/{}", part.file));
            assert!(part.default.is_none_or(|name| part.check(name).is_ok()));
            assert!(part.check(SHARED).is_err());
        }
        assert_eq!(TERMINAL.tools(Some("ghostty")), ["ghostty"]);
        assert!(TERMINAL.tools(None).is_empty());
        // `one font size` is a command.
        assert!(FONT.check("size").is_err());
    }
}
