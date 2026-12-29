//! `one prompt`: the looks of the prompt. All of them are starship's, in the terminal's own 16 colors,
//! so any theme fits.
//!
//! The one that is chosen is always the same file, which `one` writes: starship reads it at each
//! prompt, so open shells have another look right away, and no shell does anything more for it.

use std::env;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::files::visible;
use super::look::Took;
use super::part::PROMPT;
use super::sync::{at, write_whole};
use super::{Setup, System, defaults, json};

/// The settings of starship that `one` brings, from the home folder.
pub const FILE: &str = ".local/share/one/defaults/starship.toml";

/// A starship.toml of the person's own in one of these wins, the first of them that is there. As in
/// defaults/share/start.zsh.
const THEIRS: [&str; 2] = [".config/one/starship.toml", ".config/starship.toml"];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Prompt {
    /// What the person types.
    pub name: &'static str,
    /// What it looks like.
    pub about: &'static str,
    /// What starship makes of it, in the folder `site` with a new file, after a command that took 6
    /// seconds. tests/tools.rs compares the two.
    pub sample: &'static str,
    /// Its starship.toml.
    pub text: &'static str,
}

const PROMPTS: [Prompt; 4] = [
    Prompt {
        name: "blocks",
        about: "as two-lines, each part in a block of its color",
        sample: "\x1b[34m\u{e0b6}\x1b[7msite\x1b[0m\x1b[34m\u{e0b4}\x1b[0m \x1b[35m\u{e0b6}\x1b[7m\u{e725} main\x1b[0m\x1b[35m\u{e0b4}\x1b[0m \x1b[33m\u{e0b6}\x1b[7m?\x1b[0m\x1b[33m\u{e0b4}\x1b[0m \x1b[36m\u{e0b6}\x1b[7m6s\x1b[0m\x1b[36m\u{e0b4}\x1b[0m \n\x1b[1;32m❯\x1b[0m ",
        text: include_str!("../../prompts/blocks.toml"),
    },
    Prompt {
        name: "omarchy",
        about: "folder, branch and changes on one line, all in cyan, as Omarchy has it",
        sample: "\x1b[1;36msite\x1b[0m \x1b[3;36mmain\x1b[0m \x1b[36m? \x1b[1m❯\x1b[0m ",
        text: include_str!("../../prompts/omarchy.toml"),
    },
    Prompt {
        name: "plain",
        about: "only the folder's name, on one line",
        sample: "site ❯ ",
        text: include_str!("../../prompts/plain.toml"),
    },
    Prompt {
        name: "two-lines",
        about: "folder, branch, changes and the time of long commands, and a line to type on",
        sample: "\x1b[1;34msite\x1b[0m \x1b[35m\u{e725} main\x1b[0m \x1b[33m?\x1b[0m \x1b[2;37m6s\x1b[0m\n\x1b[1;32m❯\x1b[0m ",
        text: include_str!("../../defaults/share/starship.toml"),
    },
];

impl Prompt {
    pub fn all() -> impl Iterator<Item = Prompt> {
        PROMPTS.into_iter()
    }

    /// The one that a machine has with this choice. A choice of another version of `one` may be
    /// unknown here.
    pub fn chosen(name: Option<&str>) -> Prompt {
        let named = |name: &str| Prompt::all().find(|prompt| prompt.name == name);
        name.and_then(named)
            .or_else(|| PROMPT.default.and_then(named))
            .expect("there is a default")
    }

    pub fn here(setup: &Setup) -> Prompt {
        Prompt::chosen(setup.choice(&PROMPT).unwrap_or_default().now())
    }
}

/// `one prompt`: all of them, and the one in use.
pub fn list_prompts(setup: &Setup) -> io::Result<String> {
    let mut list = String::new();
    for Prompt { name, about, .. } in Prompt::all() {
        list += &format!("{name:<10} {about}\n");
    }
    list += &format!("\nnow: {}\n", PROMPT.now(setup)?);
    if let Some(file) = theirs(setup) {
        list += &format!("But {}\n", wins(setup, &file));
    }
    Ok(list)
}

/// `one prompt --json`. `prompt_file` is a file of the person's own that wins.
pub fn prompts_json(setup: &Setup) -> io::Result<String> {
    let mut pairs = PROMPT.json(&setup.choice(&PROMPT)?).to_vec();
    let names = Prompt::all().map(|prompt| prompt.name);
    pairs.push(("prompts".to_string(), json::array(names)));
    let file = theirs(setup).map(|file| file.to_string_lossy().into_owned());
    let file = json::string_or_null(file.as_deref());
    pairs.push(("prompt_file".to_string(), file));
    Ok(json::object(&pairs) + "\n")
}

/// Has starship take the one that is chosen.
pub(super) fn take(setup: &Setup, system: &dyn System) -> io::Result<Took> {
    let file = setup.home.join(FILE);
    if !setup.home.join(defaults::FOLDER).is_dir() {
        return Ok(Took::new("has it after: one init"));
    }
    let text = Prompt::here(setup).text;
    let before = match fs::read_to_string(&file) {
        Ok(before) => before,
        Err(error) if error.kind() == io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(at(&file, error)),
    };
    if before != text {
        // Someone may have changed it all the same.
        if !before.is_empty() && Prompt::all().all(|prompt| prompt.text != before) {
            write_whole(
                &setup.next_kept()?.join(FILE),
                &setup.state,
                before.as_bytes(),
            )?;
        }
        write_whole(&file, &setup.state, text.as_bytes())?;
    }
    let took = if let Some(theirs) = theirs(setup) {
        Took::new(format!("stays as it is: {}", wins(setup, &theirs)))
    } else if named().is_some_and(|named| named != *file) {
        // One of theirs that is gone by now.
        Took::new("switched, for new windows")
    } else if before == text {
        Took::new("has it already")
    } else {
        Took::new("switched, open windows too, from their next prompt")
    };
    Ok(if system.has("starship") {
        took
    } else {
        took.note("It isn't installed. See: one status")
    })
}

/// What this shell has as starship's settings.
fn named() -> Option<OsString> {
    env::var_os("STARSHIP_CONFIG").filter(|file| !file.is_empty())
}

/// The person's own settings for starship, if there are any: then these are what new shells have.
fn theirs(setup: &Setup) -> Option<PathBuf> {
    let ours = setup.home.join(FILE);
    let named = named().map(PathBuf::from);
    let usual = THEIRS.map(|path| setup.home.join(path));
    named
        .filter(|file| *file != ours)
        .into_iter()
        .chain(usual)
        .find(|file| file.is_file())
}

fn wins(setup: &Setup, file: &Path) -> String {
    let file = match file.strip_prefix(&setup.home) {
        Ok(path) => format!("~/{}", path.display()),
        Err(_) => file.display().to_string(),
    };
    format!(
        "{} is your own, and wins until you move it away",
        visible(&file)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::Theme;

    #[test]
    fn every_prompt_is_easy_to_type() {
        let mut last = "";
        for Prompt { name, about, .. } in Prompt::all() {
            assert!(last < name, "{name}: not in order, or twice");
            let plain = |c: char| c.is_ascii_lowercase() || c == '-';
            assert!(name.len() < 10 && name.chars().all(plain), "{name}");
            assert!(about.len() < 80, "{name}");
            last = name;
        }
        assert_eq!(Prompt::chosen(Some("of-a-later-version")).name, "two-lines");
    }

    /// The blocks have letters in the color of the background, on these.
    #[test]
    fn blocks_can_be_read_in_every_theme() {
        for theme in Theme::all() {
            for color in [3, 4, 5, 6] {
                let contrast = theme.ansi[color].contrast(theme.background);
                assert!(contrast >= 3.0, "{}, {color}: {contrast}", theme.name);
            }
        }
    }
}
