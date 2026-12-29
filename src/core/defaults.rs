//! The settings that come with `one`, from the folder defaults/. docs/defaults.md says what is in them.

use std::fs;
use std::io::{self, ErrorKind};
use std::path::Path;

use super::part::Part;
use super::sync::{at, write_whole};
use super::{Editor, Prompt, Setup, prompt};

/// Where ours are, from the home folder. All in it is replaced by each version of `one`.
pub const FOLDER: &str = ".local/share/one/defaults";

/// The skill that tells an agent how to use `one`, for Claude Code to link to.
pub const SKILL_FOLDER: &str = ".local/share/one/defaults/skills/one";

/// co-herdr's settings, and where it had them up to version 0.3. After that, that folder is a link to
/// the new one.
pub const CO_HERDR: &str = ".config/heel/settings.md";
pub const CO_HERDR_BEFORE: &str = ".claude/co-herdr/settings.md";

/// Ghostty's settings. See `system::Ghostty` for the other places that they can be in.
pub const GHOSTTY: &str = ".config/ghostty/config.ghostty";
/// The one that Ghostty starts itself if there is none at all, with nothing but comments in it.
pub const GHOSTTYS_OWN: &str = "Library/Application Support/com.mitchellh.ghostty/config.ghostty";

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
    /// Only where this tool is, which not every machine has.
    pub needs: Option<&'static str>,
    /// If it's an editor's: which choices of one read it. Only a machine with one of those gets it.
    pub editors: &'static [&'static str],
}

impl Start {
    /// Does a machine with this editor get it?
    pub fn is_for(&self, editor: &Editor) -> bool {
        self.editors.is_empty() || self.editors.contains(&editor.name)
    }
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
        start!($path, needs None, for editors [], unless $($unless),+)
    };
    ($path:literal, needs $needs:literal, unless $($unless:literal),+) => {
        start!($path, needs Some($needs), for editors [], unless $($unless),+)
    };
    ($path:literal, for editors [$($editor:literal),*], unless $($unless:literal),+) => {
        start!($path, needs None, for editors [$($editor),*], unless $($unless),+)
    };
    ($path:literal, needs $needs:expr, for editors [$($editor:literal),*], unless $($unless:literal),+) => {
        Start {
            file: File {
                path: $path,
                text: include_str!(concat!("../../defaults/home/", $path)),
            },
            unless: &[$($unless),+],
            editors: &[$($editor),*],
            needs: $needs,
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
    ours!("vim/colors/one-terminal.vim"),
    ours!("vim/theme.vim"),
];

/// Ours too, from the folder skills/.
pub const SKILL: &[File] = &[
    skill!("SKILL.md"),
    skill!("editors.md"),
    skill!("fonts.md"),
    skill!("settings.md"),
    skill!("sync.md"),
    skill!("terminals.md"),
    skill!("themes.md"),
];

/// Theirs: written once, where there is none, and never again. Those of a tool that can load a
/// second file load ours, and what the person adds wins. Look at what is there for all of them before
/// writing any: one of these may be another's `unless`.
pub const STARTS: &[Start] = &[
    start!(".config/btop/btop.conf", unless ".config/btop/btop.conf"),
    start!(".config/fastfetch/config.jsonc", unless ".config/fastfetch/config.jsonc"),
    // The last that Ghostty reads is the first here: the one that wins.
    start!(
        ".config/ghostty/config.ghostty",
        needs "ghostty",
        unless "Library/Application Support/com.mitchellh.ghostty/config.ghostty",
        "Library/Application Support/com.mitchellh.ghostty/config",
        ".config/ghostty/config.ghostty",
        ".config/ghostty/config"
    ),
    start!(".config/git/config", unless ".config/git/config"),
    // See `co_herdrs`. The last is its first place: its installer would take ours over what is there.
    start!(
        ".config/heel/settings.md",
        unless ".config/heel/settings.md", ".claude/co-herdr/settings.md", ".claude/herdr-coord/settings.md"
    ),
    start!(
        ".config/helix/config.toml",
        for editors ["helix"],
        unless ".config/helix/config.toml"
    ),
    start!(".config/herdr/config.toml", unless ".config/herdr/config.toml"),
    start!(".config/nvim/init.lua", for editors ["lazyvim", "neovim"], unless ".config/nvim"),
    // Without it, `git config --global user.email` would write into the file above.
    start!(".gitconfig", unless ".gitconfig", ".config/git/config"),
    start!(".config/one/shell.zsh", unless ".config/one/shell.zsh"),
    // Only on a new machine, and only if they don't say no: see `Plan`.
    start!(".config/one/terminal-app", unless ".config/one/terminal-app"),
    start!(".config/one/theme", unless ".config/one/theme"),
    start!(".config/tmux/tmux.conf", unless ".config/tmux/tmux.conf", ".tmux.conf"),
    start!(
        ".vimrc",
        for editors ["vim"],
        unless ".vimrc", ".vim/vimrc", ".config/vim/vimrc"
    ),
];

fn ours() -> impl Iterator<Item = &'static File> {
    OURS.iter().chain(SKILL)
}

/// What this file of ours has in it here: the same on every machine, but for the prompt.
fn text_here(file: &File, chosen: Prompt) -> &'static str {
    match file.path {
        prompt::FILE => chosen.text,
        _ => file.text,
    }
}

/// Is all of ours in place, as this version has it?
pub fn has_ours(setup: &Setup) -> bool {
    let chosen = Prompt::here(setup);
    ours().all(|file| {
        let ours = text_here(file, chosen).as_bytes();
        fs::read(setup.home.join(file.path)).is_ok_and(|text| text == ours)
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
    let chosen = Prompt::here(setup);
    match fs::remove_dir_all(&new) {
        Err(error) if error.kind() != ErrorKind::NotFound => return Err(at(&new, error)),
        _ => {}
    }
    for file in ours() {
        let path = file.path.strip_prefix(FOLDER).unwrap_or(file.path);
        let to = new.join(path.trim_start_matches('/'));
        fs::create_dir_all(to.parent().expect("it's in `new`")).map_err(|error| at(&to, error))?;
        fs::write(&to, text_here(file, chosen)).map_err(|error| at(&to, error))?;
    }
    if folder.symlink_metadata().is_ok() {
        // Neovim copies this one by itself, so nobody may have noted it.
        let lock = fs::read_to_string(folder.join("nvim/lazy-lock.json")).unwrap_or_default();
        if fs::read_to_string(setup.home.join(LOCK.path)).is_ok_and(|live| live == lock) {
            remember(setup, LOCK.path, &lock)?;
        }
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

/// The files that stay ours until the person changes them. Not the theme's name and the like: those
/// are choices, and always the person's.
pub fn owned() -> impl Iterator<Item = &'static File> {
    let starts = STARTS.iter().map(|start| &start.file);
    starts
        .filter(|file| Part::at(file.path).is_none())
        .chain([&LOCK as &'static File])
}

/// Does it sync once it's changed? Not what a tool writes anew by itself, or what is only for one
/// machine.
pub fn can_sync(path: &str) -> bool {
    ![".config/btop/btop.conf", ".gitconfig"].contains(&path)
}

/// Such a file as `one` put it on this machine last. This is how one that nobody has changed is told
/// from one of the person's own. Only the last: whoever goes back to an older text has chosen that.
pub fn put_last(setup: &Setup, path: &str) -> Option<String> {
    fs::read_to_string(setup.state.join("defaults").join(path)).ok()
}

/// Notes that. After it's put in place: what is as this version of `one` has it is ours in any case.
pub fn remember(setup: &Setup, path: &str, text: &str) -> io::Result<()> {
    if put_last(setup, path).as_deref() == Some(text) {
        return Ok(());
    }
    let to = setup.state.join("defaults").join(path);
    write_whole(&to, &setup.state, text.as_bytes())
}

/// Where Vim looks first. If it's there, Vim reads none of the others.
pub const VIMRC: &str = ".vimrc";

/// The files that a tool would read as well, or in the place of this one, or not at all because of it.
pub fn instead(path: &str) -> &'static [&'static str] {
    match path {
        ".config/nvim/init.lua" => &[".config/nvim/init.vim"],
        ".config/tmux/tmux.conf" => &[".tmux.conf"],
        VIMRC => &[".vim/vimrc", ".config/vim/vimrc"],
        _ => &[],
    }
}

/// Is this as `one` put it there, or as this version of it would? `plain` takes a theme out.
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
    let last = put_last(setup, path);
    let mut all = last.as_deref().into_iter().chain([file.text]);
    text.is_some() && all.any(|ours| plain(ours) == text)
}

/// Where the co-herdr that is on this machine reads its settings, or where a new one will. By the rules
/// of its bin/installed.sh.
pub fn co_herdrs(home: &Path) -> &'static str {
    let folder = |file: &str| home.join(file.trim_end_matches("/settings.md"));
    let (new, old) = (folder(CO_HERDR), folder(CO_HERDR_BEFORE));
    let is_new = match fs::read_link(&old) {
        Ok(leads) => {
            let real = |folder: &Path| folder.canonicalize().ok();
            leads == new || (new.is_dir() && real(&old) == real(&new))
        }
        // Its installer makes this link, so without it the new folder isn't in use yet.
        Err(_) => !old.is_dir() || new.join("coordinator.md").is_symlink(),
    };
    if is_new { CO_HERDR } else { CO_HERDR_BEFORE }
}

/// Where a start goes on this machine. An update of co-herdr takes its settings along to the new
/// place, and they sync from then on.
pub fn place(home: &Path, start: &Start) -> &'static str {
    match start.file.path {
        CO_HERDR => co_herdrs(home),
        path => path,
    }
}

/// Is there such a file, with nothing but empty lines and comments in it?
pub fn is_blank(file: &Path) -> bool {
    fs::read(file).is_ok_and(|text| {
        let text = String::from_utf8_lossy(&text);
        let mut lines = text.lines().map(str::trim);
        lines.all(|line| line.is_empty() || line.starts_with('#'))
    })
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
            [other.file.path, place(&setup.home, other)].contains(path)
                && about.is_file()
                && fs::read(&full).is_ok_and(|text| text == other.file.text.as_bytes())
        });
        let blank = *path == GHOSTTYS_OWN && is_blank(&full);
        !empty && !started && !blank
    };
    start.unless.iter().find(|path| has(path)).copied()
}

/// Writes a start, unless there is a file by now. In one go: half of one would count as theirs.
pub fn put_start(setup: &Setup, start: &Start) -> io::Result<bool> {
    let to = setup.home.join(place(&setup.home, start));
    if to.symlink_metadata().is_ok() {
        return Ok(false);
    }
    fs::create_dir_all(to.parent().expect("it's in the home folder"))
        .map_err(|error| at(&to, error))?;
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
    let put = put.map_err(|error| at(&to, error))?;
    if put {
        remember(setup, start.file.path, start.file.text)?;
    }
    Ok(put)
}
