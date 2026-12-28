//! The settings that come with `one`, from the folder defaults/. docs/defaults.md says what is in them.

use std::fs;
use std::io::{self, ErrorKind};
use std::path::Path;

use super::Setup;
use super::sync::{THEME, at};

/// Where ours are, from the home folder. All in it is replaced by each version of `one`.
pub const FOLDER: &str = ".local/share/one/defaults";

/// The skill that tells an agent how to use `one`, for Claude Code to link to.
pub const SKILL_FOLDER: &str = ".local/share/one/defaults/skills/one";

/// A file that comes with `one`. `path` starts at the home folder.
#[derive(Debug, PartialEq)]
pub struct File {
    pub path: &'static str,
    pub text: &'static str,
}

/// A start for a file that is the person's own.
#[derive(Debug, PartialEq)]
pub struct Start {
    pub file: File,
    /// If one of these is there, they have settings of their own for this, and don't get ours.
    pub unless: &'static [&'static str],
}

macro_rules! ours {
    ($path:literal) => {
        File {
            path: concat!(".local/share/one/defaults/", $path),
            text: include_str!(concat!("../../defaults/share/", $path)),
        }
    };
}

macro_rules! skill {
    ($path:literal) => {
        File {
            path: concat!(".local/share/one/defaults/skills/one/", $path),
            text: include_str!(concat!("../../skills/one/", $path)),
        }
    };
}

macro_rules! start {
    ($path:literal, unless $($unless:literal),+) => {
        Start {
            file: File {
                path: $path,
                text: include_str!(concat!("../../defaults/home/", $path)),
            },
            unless: &[$($unless),+],
        }
    };
}

/// Ours: each version of `one` puts its own in their place, and takes away what else is in
/// that folder.
pub const OURS: &[File] = &[
    ours!("LICENSES.md"),
    ours!("functions/_one_split"),
    ours!("functions/dip"),
    ours!("functions/eff"),
    ours!("functions/ff"),
    ours!("functions/fip"),
    ours!("functions/ga"),
    ours!("functions/gd"),
    ours!("functions/hdl"),
    ours!("functions/hdlm"),
    ours!("functions/hsl"),
    ours!("functions/lip"),
    ours!("functions/sff"),
    ours!("git.conf"),
    ours!("nvim/init.lua"),
    ours!("nvim/lazy-lock.json"),
    ours!("nvim/lua/one/theme.lua"),
    ours!("shell.zsh"),
    ours!("starship.toml"),
    ours!("start.zsh"),
    ours!("tmux.conf"),
];

/// Ours too, from the folder skills/.
pub const SKILL: &[File] = &[
    skill!("SKILL.md"),
    skill!("settings.md"),
    skill!("sync.md"),
    skill!("themes.md"),
];

/// Theirs: written once, where there is none, and never again. Those of a tool that can load a
/// second file load ours, and what the person adds wins. Look at what is there for all of them before
/// writing any: one of these may be another's `unless`.
pub const STARTS: &[Start] = &[
    start!(".claude/co-herdr/settings.md", unless ".claude/co-herdr/settings.md"),
    start!(".config/btop/btop.conf", unless ".config/btop/btop.conf"),
    start!(".config/fastfetch/config.jsonc", unless ".config/fastfetch/config.jsonc"),
    start!(".config/git/config", unless ".config/git/config"),
    start!(".config/herdr/config.toml", unless ".config/herdr/config.toml"),
    start!(".config/nvim/init.lua", unless ".config/nvim"),
    // Without it, `git config --global user.email` would write into the file above.
    start!(".gitconfig", unless ".gitconfig", ".config/git/config"),
    start!(".config/one/shell.zsh", unless ".config/one/shell.zsh"),
    start!(".config/one/theme", unless ".config/one/theme"),
    start!(".config/tmux/tmux.conf", unless ".config/tmux/tmux.conf", ".tmux.conf"),
];

fn ours() -> impl Iterator<Item = &'static File> {
    OURS.iter().chain(SKILL)
}

/// Is all of ours in place, as this version has it?
pub fn has_ours(setup: &Setup) -> bool {
    ours().all(|file| {
        fs::read(setup.home.join(file.path)).is_ok_and(|text| text == file.text.as_bytes())
    }) && count(&setup.home.join(FOLDER)).is_ok_and(|files| files == ours().count())
}

/// How many files there are in a folder.
fn count(folder: &Path) -> io::Result<usize> {
    let mut files = 0;
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        files += if entry.file_type()?.is_dir() {
            count(&entry.path())?
        } else if entry.file_name() == ".DS_Store" {
            0
        } else {
            1
        };
    }
    Ok(files)
}

/// Puts ours in place, all at once. What was there goes to `kept`, as someone may have changed it
/// all the same. False if there was nothing to do.
pub fn put_ours(setup: &Setup) -> io::Result<bool> {
    if has_ours(setup) {
        return Ok(false);
    }
    let folder = setup.home.join(FOLDER);
    let new = folder.with_extension("new");
    match fs::remove_dir_all(&new) {
        Err(error) if error.kind() != ErrorKind::NotFound => return Err(at(&new, error)),
        _ => {}
    }
    for file in ours() {
        let path = file.path.strip_prefix(FOLDER).unwrap_or(file.path);
        let to = new.join(path.trim_start_matches('/'));
        fs::create_dir_all(to.parent().expect("it's in `new`")).map_err(|error| at(&to, error))?;
        fs::write(&to, file.text).map_err(|error| at(&to, error))?;
    }
    if folder.symlink_metadata().is_ok() {
        let kept = setup.next_kept()?;
        let to = kept.join(FOLDER);
        fs::create_dir_all(to.parent().expect("it's in `kept`")).map_err(|error| at(&to, error))?;
        fs::rename(&folder, &to).map_err(|error| at(&folder, error))?;
    }
    fs::rename(&new, &folder).map_err(|error| at(&folder, error))?;
    Ok(true)
}

/// The file that Neovim starts from ours by itself: which version each plugin has.
const LOCK: File = File {
    path: ".config/nvim/lazy-lock.json",
    text: include_str!("../../defaults/share/nvim/lazy-lock.json"),
};

/// LazyVim writes it by itself. Only the extras in it are a choice.
const EXTRAS: &str = ".config/nvim/lazyvim.json";

/// The files that stay ours until the person changes them. Not the theme's name: that is a choice,
/// and always the person's.
pub fn owned() -> impl Iterator<Item = &'static File> {
    let starts = STARTS.iter().map(|start| &start.file);
    starts
        .filter(|file| file.path != THEME)
        .chain([&LOCK as &'static File])
}

/// Does it sync once it's changed? Not what a tool writes anew by itself, or what is only for one
/// machine.
pub fn can_sync(path: &str) -> bool {
    ![".config/btop/btop.conf", ".gitconfig"].contains(&path)
}

/// In the state folder: each version of such a file that was put on this machine, as `<path>/1`
/// and so on. This is how a file that nobody has changed is told from one of the person's own.
fn versions(setup: &Setup, path: &str) -> std::path::PathBuf {
    setup.state.join("defaults").join(path)
}

/// The texts that were put here for this file, from old to new.
pub fn put_before(setup: &Setup, path: &str) -> Vec<String> {
    let folder = versions(setup, path);
    (1..)
        .map_while(|number| fs::read_to_string(folder.join(number.to_string())).ok())
        .collect()
}

/// Notes a version, before it's put in place.
pub fn remember(setup: &Setup, file: &File) -> io::Result<()> {
    let before = put_before(setup, file.path);
    if before.iter().any(|text| text == file.text) {
        return Ok(());
    }
    let folder = versions(setup, file.path);
    let to = folder.join((before.len() + 1).to_string());
    let new = folder.join("new");
    fs::create_dir_all(&folder)
        .and_then(|()| fs::write(&new, file.text))
        .and_then(|()| fs::rename(&new, &to))
        .map_err(|error| at(&to, error))
}

/// Is this as `one` put it there, now or in an older version? `plain` takes a theme out.
pub fn is_ours(
    setup: &Setup,
    path: &str,
    text: &[u8],
    plain: impl Fn(&str) -> Option<String>,
) -> bool {
    let Ok(text) = std::str::from_utf8(text) else {
        return false;
    };
    if path == EXTRAS {
        let extras = text.split_once("\"extras\"").map(|(_, rest)| rest);
        let list = extras.map(|rest| rest.trim_start_matches([':', ' ', '\n', '\t', '\r', '[']));
        return list.is_none_or(|list| list.starts_with(']'));
    }
    let Some(file) = owned().find(|file| file.path == path) else {
        return false;
    };
    let text = plain(text);
    let before = put_before(setup, path);
    let mut all = before.iter().map(String::as_str).chain([file.text]);
    text.is_some() && all.any(|ours| plain(ours) == text)
}

/// Has the person something of their own for this, and what?
pub fn theirs(setup: &Setup, start: &Start) -> Option<&'static str> {
    let has = |path: &&'static str| {
        let full = setup.home.join(path);
        let Ok(about) = full.symlink_metadata() else {
            return false;
        };
        // Not what `one` wrote itself before it was stopped.
        let empty =
            about.is_dir() && fs::read_dir(&full).is_ok_and(|mut entries| entries.next().is_none());
        let started = STARTS.iter().any(|other| {
            other.file.path == *path
                && about.is_file()
                && fs::read(&full).is_ok_and(|text| text == other.file.text.as_bytes())
        });
        !empty && !started
    };
    start.unless.iter().find(|path| has(path)).copied()
}

/// Writes a start, unless there is a file by now. In one go: half of one would count as theirs.
pub fn put_start(setup: &Setup, start: &Start) -> io::Result<bool> {
    let to = setup.home.join(start.file.path);
    if to.symlink_metadata().is_ok() {
        return Ok(false);
    }
    fs::create_dir_all(to.parent().expect("it's in the home folder"))
        .map_err(|error| at(&to, error))?;
    remember(setup, &start.file)?;
    let new = setup.state.join("start.new");
    // Not written over: after a stop it may still be another name of a file that is in place.
    match fs::remove_file(&new) {
        Err(error) if error.kind() != ErrorKind::NotFound => return Err(at(&new, error)),
        _ => {}
    }
    fs::write(&new, start.file.text).map_err(|error| at(&new, error))?;
    // Unlike a rename, a link never takes the place of a file.
    let put = match fs::hard_link(&new, &to) {
        Err(error) if error.kind() == ErrorKind::AlreadyExists => Ok(false),
        // Not on the same disk.
        Err(_) => fs::File::create_new(&to)
            .and_then(|mut file| io::Write::write_all(&mut file, start.file.text.as_bytes()))
            .map(|()| true),
        Ok(()) => Ok(true),
    };
    let _ = fs::remove_file(&new);
    put.map_err(|error| at(&to, error))
}
