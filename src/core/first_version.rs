//! `one init` on a machine with the first version of one-terminal: takes its place.
//!
//! That one was a clone of the person's repo, with a `one` in bash: links lead into it, and a line in
//! ~/.zshrc loads it. The clone is only read, and stays as it is. Before anything changes, there is a
//! script that puts all of it back, whatever was done by then: switch-back.sh. ~/.zshrc comes last, so
//! until then each new window is as before.
//!
//! What the person has in the clone that comes with `one` anyway isn't taken along.
//!
//! All of this can go once nobody has the first version any more: this file, that script, and what
//! uses them.

use std::env;
use std::fs;
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use super::defaults::{self, CO_HERDR, CO_HERDR_BEFORE, OURS, STARTS, Start};
use super::files::{FOLDER, visible};
use super::init::{COLORS, NEW_FILES};
use super::part::THEME;
use super::setup::{entries, is_base};
use super::sync::{Person, Syncing, TOOLS, at, write_whole};
use super::theme::Theme;
use super::zshrc::SECTION;
use super::{App, Setup, plain};

/// In the state folder: the script that puts the first version back.
const BACK: &str = "switch-back";
/// In the state folder until all is done: where the clone is.
const BEGUN: &str = "switch-begun";
/// The same for the way back, where it's switch-back.sh that writes it.
const BACK_BEGUN: &str = "switch-back-begun";
const SCRIPT: &str = include_str!("switch-back.sh");

const PROGRAM: &str = ".local/bin/one";
const HERDR: &str = ".config/herdr/config.toml";
const NEOVIM: &str = ".config/nvim";
/// Its links, and what each leads to in the clone. It made the last one, and co-herdr takes that along
/// to its new folder.
const LINKS: [(&str, &str); 5] = [
    (PROGRAM, "bin/one"),
    (HERDR, "my/herdr.toml"),
    (NEOVIM, "my/nvim"),
    (CO_HERDR, "my/co-herdr.md"),
    (CO_HERDR_BEFORE, "my/co-herdr.md"),
];

/// What tells its folder, and its repo, from any other.
const SIGNS: [&str; 3] = ["bin/one", "shell/one.zsh", "my/herdr.toml"];
const LOADS: &str = "/shell/one.zsh";

/// Its files for Neovim, before anyone changed them.
pub const NEOVIM_INIT: &str = r#"local lazypath = vim.fn.stdpath("data") .. "/lazy/lazy.nvim"
if not vim.uv.fs_stat(lazypath) then
  local out = vim.fn.system({
    "git", "clone", "--filter=blob:none", "--branch=stable", "https://github.com/folke/lazy.nvim.git", lazypath,
  })
  if vim.v.shell_error ~= 0 then
    error("Couldn't get lazy.nvim:\n" .. out)
  end
end
vim.opt.rtp:prepend(lazypath)

require("lazy").setup({
  spec = {
    { "LazyVim/LazyVim", import = "lazyvim.plugins" },
    { import = "plugins" },
  },
  install = { colorscheme = { "tokyonight", "habamax" } },
})
"#;
pub const NEOVIM_THEME: &str = r#"return {
  { "folke/tokyonight.nvim", opts = { style = "night" } },
}
"#;
/// And my/shell.zsh.
pub const SHELL: &str = "\
# Your own short commands and settings, on all your Macs.
# What is only for one Mac goes in its ~/.zshrc. Never put a key or a password here.
alias lg=lazygit
alias n=nvim
";

/// Where our start for git says how `git pull` does it. Who comes from the first version keeps it as
/// it was, so their file ends there.
const PULL: &str = "\n# `git pull`";
const GIT: &str = ".config/git/config";

/// The first version on this machine, and what comes of it.
pub struct First {
    folder: PathBuf,
    /// Its line in ~/.zshrc.
    line: String,
    /// Those of its links that are still there, and where they lead.
    links: Vec<(&'static str, PathBuf)>,
    /// herdr's config, for the place of its link.
    herdr: String,
    /// Is Neovim's setup as the first version had it? Then ours, which looks the same, takes its
    /// place.
    plain_neovim: bool,
    /// Files that aren't as `one` would start them, as the person has something of their own there.
    files: Vec<(&'static str, String)>,
    /// Lines of my/Brewfile that `one` can't use.
    left: Vec<String>,
    /// The theme that this machine has, and if it's only this machine's.
    theme: Option<(String, bool)>,
    /// Or that one, if `one` doesn't have it.
    unknown: Option<String>,
}

/// Does this machine come from the first version? What it looks like was the person's choice.
pub fn was_here(setup: &Setup) -> bool {
    setup.state.join(BACK).exists()
}

/// Halfway back, some of the links are gone and not back yet: only the script knows which.
pub fn check_back(setup: &Setup) -> io::Result<()> {
    if !setup.state.join(BACK_BEGUN).exists() {
        return Ok(());
    }
    Err(io::Error::other(format!(
        "the way back to the first version of one-terminal was stopped halfway. Nothing was changed.\n\
         First finish it: {}",
        way_back(setup)
    )))
}

/// Before a command that would write through its links.
pub fn check_done(setup: &Setup) -> io::Result<()> {
    check_back(setup)?;
    if !setup.state.join(BEGUN).exists() {
        return Ok(());
    }
    Err(io::Error::other(format!(
        "the switch from the first version of one-terminal was stopped halfway. To go on: one init\n\
         To go back: {}",
        way_back(setup)
    )))
}

fn way_back(setup: &Setup) -> String {
    let script = setup.state.join(BACK);
    match script.strip_prefix(&setup.home) {
        Ok(path) => format!("sh ~/{}", path.display()),
        Err(_) => format!("sh '{}'", script.display()),
    }
}

/// Is this what the repo of the first version has in it? `names` are all its files.
pub fn is_its_repo(names: &[&str]) -> bool {
    SIGNS.iter().all(|sign| names.contains(sign))
        && !names.iter().any(|name| name.starts_with("dot_config/one/"))
}

fn lines(text: &[u8]) -> Vec<&[u8]> {
    text.split_inclusive(|byte| *byte == b'\n').collect()
}

fn is_its(line: &[u8]) -> bool {
    let line = String::from_utf8_lossy(line);
    !line.trim_start().starts_with('#') && line.contains(LOADS)
}

/// The one line that loads the first version. None if there are more that name it, or if this one
/// does anything else: without it, the lines around it might no longer work, and the way back only
/// knows of one.
fn only_line(text: &[u8]) -> Option<(usize, &str)> {
    let lines = lines(text);
    let mut its = (0..lines.len()).filter(|number| is_its(lines[*number]));
    let (number, None) = (its.next()?, its.next()) else {
        return None;
    };
    let goes_on = number > 0 && lines[number - 1].trim_ascii_end().ends_with(b"\\");
    let line = std::str::from_utf8(lines[number]).ok()?;
    let is_plain = !goes_on && folder_in(line, Path::new("/")).is_some();
    // With the end of a line as Windows has it, which has to come back too.
    is_plain.then_some((number, line.trim_end_matches('\n')))
}

/// ~/.zshrc with our section in the place of the line that loads the first version. None if there
/// is no such line, or more than that.
pub fn without_line(text: &[u8]) -> Option<Vec<u8>> {
    let (number, _) = only_line(text)?;
    let lines = lines(text);
    let has_section = lines
        .iter()
        .any(|line| line.starts_with(b"# >>> one-terminal"));
    let section = if has_section { "" } else { SECTION };
    let (before, after) = (lines[..number].concat(), lines[number + 1..].concat());
    Some([before, section.into(), after].concat())
}

/// The clone, from a line that does nothing but load it: `source` or `.`, the path, and maybe a
/// comment.
fn folder_in(line: &str, home: &Path) -> Option<PathBuf> {
    let line = line.trim();
    let mut words = ["source", "."].iter();
    let rest = words.find_map(|word| line.strip_prefix(word))?;
    if !rest.starts_with([' ', '\t']) {
        return None;
    }
    let (path, rest) = first_word(rest.trim_start(), &home.to_string_lossy())?;
    let rest = rest.trim_start();
    let folder = path.strip_suffix(LOADS)?;
    (rest.is_empty() || rest.starts_with('#')).then(|| folder.into())
}

/// The first word as a shell reads it, and what comes after it. None if there is more in it than
/// quotes and the home folder.
fn first_word<'a>(text: &'a str, home: &str) -> Option<(String, &'a str)> {
    let (mut word, mut quote, mut at) = (String::new(), None, 0);
    while let Some(c) = text[at..].chars().next() {
        let rest = &text[at..];
        at += c.len_utf8();
        match (quote, c) {
            (Some(open), c) if c == open => quote = None,
            (Some('\''), c) => word.push(c),
            (None, '"' | '\'') => quote = Some(c),
            (None, c) if c.is_whitespace() => return Some((word, rest)),
            (None, '~') if word.is_empty() && rest.starts_with("~/") => word += home,
            (_, '$') => {
                let mut names = ["${HOME}/", "$HOME/", "$HOME\"/"].iter();
                let name = names.find(|name| rest.starts_with(**name))?;
                at += name.trim_end_matches(['/', '"']).len() - 1;
                word += home;
            }
            (_, '\\') => {
                let next = text[at..].chars().next()?;
                // Between quotes it stands for itself before most letters.
                if quote.is_some() && !['"', '$', '`', '\\'].contains(&next) {
                    word.push(c);
                }
                word.push(next);
                at += next.len_utf8();
            }
            (_, '`') => return None,
            (None, c) if ";&|<>()[]{}*?!~".contains(c) => return None,
            (_, c) => word.push(c),
        }
    }
    quote.is_none().then_some((word, ""))
}

/// A text without comments and empty lines.
fn code(text: &str) -> Vec<&str> {
    let lines = text.lines().map(str::trim);
    lines
        .filter(|line| !line.is_empty() && !line.starts_with('#') && !line.starts_with("--"))
        .collect()
}

fn ours(path: &str) -> &'static str {
    let path = format!("{}/{path}", defaults::FOLDER);
    let file = OURS.iter().find(|file| file.path == path);
    file.expect("it comes with `one`").text
}

fn start(path: &str) -> &'static str {
    let start = STARTS.iter().find(|start| start.file.path == path);
    start.expect("`one` starts it").file.text
}

/// The theme that the first version wrote into herdr's config, by its name there.
fn theme_in(config: &str) -> Option<&str> {
    let name = config
        .lines()
        .find_map(|line| line.strip_prefix("# theme: "));
    name.map(str::trim)
}

/// herdr's config without the marks of the first version. The colors stay as they are, and are ours
/// where we would write the same.
fn herdr(config: &str) -> String {
    let Some(place) = config.find("# theme: ") else {
        return config.to_string();
    };
    let name = theme_in(config).unwrap_or_default();
    let tables: Vec<&str> = config[place..]
        .lines()
        .skip(1)
        .filter(|line| !line.starts_with("# theme.sh writes this part"))
        .collect();
    let tables = tables.join("\n");
    let ours = format!("[theme]\nname = \"{name}\"\n\n[theme.custom]\npanel_bg = \"reset\"");
    let part = if Theme::named(name).is_ok() && code(&tables) == code(&ours) {
        // As apps/herdr.rs writes it.
        format!("# From `one theme`, which writes the [theme] tables: {name}\n{ours}")
    } else {
        tables.trim().to_string()
    };
    format!("{}\n\n{part}\n", config[..place].trim_end())
}

/// All files in a folder, from there.
fn files_in(folder: &Path) -> io::Result<Vec<String>> {
    let (mut files, mut folders) = (Vec::new(), vec![folder.to_path_buf()]);
    while let Some(next) = folders.pop() {
        for entry in fs::read_dir(&next).map_err(|error| at(&next, error))? {
            let path = entry.map_err(|error| at(&next, error))?.path();
            if path.is_dir() && !path.is_symlink() {
                folders.push(path);
            } else if path.file_name().is_none_or(|name| name != ".DS_Store") {
                let name = path.strip_prefix(folder).unwrap_or(&path);
                files.push(name.to_string_lossy().into_owned());
            }
        }
    }
    Ok(files)
}

/// Is Neovim's setup as the first version had it? What Neovim writes there by itself doesn't count.
fn is_plain_neovim(folder: &Path) -> io::Result<bool> {
    let known = |name: &str| {
        let text = fs::read_to_string(folder.join(name)).unwrap_or_default();
        match name {
            "init.lua" => code(&text) == code(NEOVIM_INIT),
            "lua/plugins/theme.lua" => code(&text) == code(NEOVIM_THEME),
            "lazy-lock.json" => true,
            "lazyvim.json" => {
                let (_, extras) = text.split_once("\"extras\"").unwrap_or_default();
                let list = extras.trim_start_matches([':', '[']).trim_start();
                list.trim_start_matches('[').trim_start().starts_with(']')
            }
            _ => false,
        }
    };
    let files = files_in(folder)?;
    Ok(files.contains(&"init.lua".to_string()) && files.iter().all(|name| known(name)))
}

/// The versions of the plugins, if there are others than ours.
fn has_other_plugins(lock: &str) -> bool {
    let ours: Vec<&str> = plugins(ours("nvim/lazy-lock.json"));
    plugins(lock).iter().any(|line| !ours.contains(line))
}

fn plugins(lock: &str) -> Vec<&str> {
    let lines = lock.lines().map(|line| line.trim().trim_end_matches(','));
    lines.filter(|line| !line.is_empty()).collect()
}

/// The tools of a Brewfile that don't come with `one`, and the lines that `one` can't use.
fn tools_in(brewfile: &str) -> (Vec<String>, Vec<String>) {
    let (mut tools, mut left) = (Vec::new(), Vec::new());
    for line in code(brewfile) {
        let named = ["brew ", "cask "]
            .iter()
            .find_map(|kind| line.strip_prefix(kind));
        let name = named.and_then(|rest| rest.trim_start().split(['"', '\'']).nth(1));
        match name {
            Some(name) if is_base(name) || tools.iter().any(|tool| tool == name) => {}
            Some(name) if !name.is_empty() => tools.push(name.to_string()),
            _ => left.push(line.to_string()),
        }
    }
    (tools, left)
}

impl First {
    /// Has it a link here, or did it have one that this start goes into? `None` if not. If so: does
    /// the start take its place?
    pub fn takes_start(&self, path: &str) -> Option<bool> {
        let is_in = |link: &str| {
            path == link
                || (path == CO_HERDR && link == CO_HERDR_BEFORE)
                || path
                    .strip_prefix(link)
                    .is_some_and(|rest| rest.starts_with('/'))
        };
        let (link, _) = self.links.iter().find(|(link, _)| is_in(link))?;
        Some(*link == NEOVIM && self.plain_neovim)
    }

    pub fn has_link(&self, path: &str) -> bool {
        self.links.iter().any(|(link, _)| *link == path)
    }

    /// Does it say which theme this machine has, or that it has one that `one` doesn't know?
    pub fn knows_theme(&self) -> bool {
        !self.goes_on()
    }

    /// The person's own tools.
    pub fn tools(&self) -> Vec<String> {
        let file = self.files.iter().find(|(path, _)| *path == TOOLS);
        file.map_or_else(Vec::new, |(_, text)| entries(text))
    }

    pub fn theme(&self) -> Option<(String, bool)> {
        self.theme.clone()
    }

    fn goes_on(&self) -> bool {
        self.line.is_empty()
    }
}

impl Syncing<'_> {
    /// Looks at the first version, and changes nothing. None if it isn't here.
    pub(super) fn first_version(&self, zshrc: &Path) -> io::Result<Option<First>> {
        let home = &self.setup.home;
        let mut first = First {
            folder: PathBuf::new(),
            line: String::new(),
            links: Vec::new(),
            herdr: String::new(),
            plain_neovim: false,
            files: Vec::new(),
            left: Vec::new(),
            theme: None,
            unknown: None,
        };
        let text = fs::read(zshrc).unwrap_or_default();
        let all = lines(&text).into_iter().enumerate();
        let its: Vec<(usize, &[u8])> = all.filter(|(_, line)| is_its(line)).collect();
        if its.is_empty() {
            // That line goes last, so all else is done.
            return Ok(self.setup.state.join(BEGUN).exists().then_some(first));
        }
        let Some((_, line)) = only_line(&text) else {
            return Err(self.not_only_line(zshrc, &its));
        };
        first.line = line.to_string();
        let folder = folder_in(line, home);
        let is_clone = |folder: &PathBuf| SIGNS.iter().all(|sign| folder.join(sign).is_file());
        let Some(folder) = folder.filter(is_clone) else {
            return Err(io::Error::other(format!(
                "{} loads the first version of one-terminal, but it isn't there. Nothing was changed.\n\
                 Take that line out, and then again: one init",
                self.short(zshrc)
            )));
        };
        first.folder = folder;
        self.look_at_links(&mut first);
        self.look_at_settings(&mut first)?;
        Ok(Some(first))
    }

    /// Why the switch can't be made with these lines in ~/.zshrc, and what to do about it.
    fn not_only_line(&self, zshrc: &Path, its: &[(usize, &[u8])]) -> io::Error {
        let shown = |line: &[u8]| visible(String::from_utf8_lossy(line).trim_end());
        let list = its.iter();
        let list = list.map(|(number, line)| format!("  line {}: {}\n", number + 1, shown(line)));
        let loads = |line: &[u8]| folder_in(&String::from_utf8_lossy(line), &self.setup.home);
        let plain = its.iter().find(|(_, line)| loads(line).is_some());
        let plain = plain.map_or_else(
            || format!("source \"<its folder>{LOADS}\""),
            |(_, line)| shown(line.trim_ascii_start()),
        );
        io::Error::other(format!(
            "`one` replaces the first version of one-terminal only if one plain line in {} loads it, \
             and no other line names that file. Here it's named in:\n\n{}\nNothing was changed. Put only \
             this in the place of all that, without an `if` around it:\n\n  {plain}\n\n\
             Then again: one init",
            self.short(zshrc),
            list.collect::<String>(),
        ))
    }

    fn look_at_links(&self, first: &mut First) {
        for (path, to) in LINKS {
            let place = self.setup.home.join(path);
            // The same link by the folder's old name, which is a link to the new one.
            if path == CO_HERDR_BEFORE && first.has_link(CO_HERDR) && self.is_one_folder() {
                continue;
            }
            let real = first.folder.join(to).canonicalize();
            if place.is_symlink()
                && let (Ok(real), Ok(now), Ok(leads)) =
                    (real, place.canonicalize(), fs::read_link(&place))
                && real == now
            {
                first.links.push((path, leads));
            }
        }
    }

    /// Is co-herdr's folder there by both of its names?
    fn is_one_folder(&self) -> bool {
        let real = |file: &str| self.setup.home.join(file).parent()?.canonicalize().ok();
        real(CO_HERDR) == real(CO_HERDR_BEFORE)
    }

    fn look_at_settings(&self, first: &mut First) -> io::Result<()> {
        let my = first.folder.join("my");
        let read = |name: &str| match fs::read_to_string(my.join(name)) {
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
            read => read.map(Some).map_err(|error| at(&my.join(name), error)),
        };
        let mut files = Vec::new();

        let config = read("herdr.toml")?.unwrap_or_default();
        first.herdr = herdr(&config);
        let here = theme_in(&config).map(String::from);
        let shared = self
            .shared_before(&first.folder)
            .unwrap_or_else(|| here.clone());
        let known = |name: &String| Theme::named(name).is_ok();
        let shared = shared.filter(known).or(here.clone().filter(known));
        first.unknown = here.clone().filter(|name| !known(name));
        first.theme = here.filter(known).map(|name| {
            let own = shared.as_ref() != Some(&name);
            (name, own)
        });
        if let Some(shared) = shared
            && shared != start(THEME.path).trim()
        {
            files.push((THEME.path, format!("{shared}\n")));
        }

        let shell = read("shell.zsh")?.unwrap_or_default();
        let known: Vec<&str> = SHELL.lines().collect();
        let added: Vec<&str> = shell.lines().filter(|line| !known.contains(line)).collect();
        let added = added.join("\n");
        if !added.trim().is_empty() {
            let path = ".config/one/shell.zsh";
            files.push((path, format!("{}\n{}\n", start(path), added.trim())));
        }
        if let Some(prompt) = read("starship.toml")?
            && code(&prompt) != code(ours("starship.toml"))
        {
            files.push((".config/one/starship.toml", prompt));
        }
        let (tools, left) = tools_in(&read("Brewfile")?.unwrap_or_default());
        first.left = left;
        if !tools.is_empty() {
            let text = "# Your own tools, for all your machines: one on a line\n";
            files.push((TOOLS, format!("{text}{}\n", tools.join("\n"))));
        }
        if first.has_link(NEOVIM) {
            first.plain_neovim = is_plain_neovim(&my.join("nvim"))?;
            if first.plain_neovim
                && let Some(lock) = read("nvim/lazy-lock.json")?
                && has_other_plugins(&lock)
            {
                files.push((".config/nvim/lazy-lock.json", lock));
            }
        }
        let git = start(GIT);
        files.push((GIT, git.split(PULL).next().unwrap_or(git).to_string()));
        // What is there already stays. What is in the place of a link of its isn't there by then.
        let is_free = |path: &str| {
            first.takes_start(path).is_some()
                || self.setup.home.join(path).symlink_metadata().is_err()
        };
        files.retain(|(path, _)| is_free(path));
        first.files = files;
        Ok(())
    }

    /// The theme that all machines had with the first version. This one may have another.
    fn shared_before(&self, folder: &Path) -> Option<Option<String>> {
        if self.system.no_git().is_some() {
            return None;
        }
        let mut show = Command::new("git");
        show.arg("-C")
            .arg(folder)
            .args(["show", "HEAD:my/herdr.toml"]);
        let output = show.stdin(Stdio::null()).output().ok()?;
        let config = String::from_utf8_lossy(&output.stdout);
        let theme = theme_in(&config).map(String::from);
        output.status.success().then_some(theme)
    }

    /// What `one init` says that it does about it: a word or two, and the rest.
    pub(super) fn switch_steps(&self, first: &First) -> Vec<(&'static str, String)> {
        let mut steps = Vec::new();
        if first.goes_on() {
            steps.push((
                "goes on",
                "with the switch from the first version".to_string(),
            ));
            return steps;
        }
        steps.push((
            "replaces",
            format!(
                "the first version of one-terminal. It stays in {}, as it is, and one command puts it \
                 back: {}",
                self.short(&first.folder),
                way_back(self.setup)
            ),
        ));
        if first.has_link(PROGRAM) {
            steps.push(("program", format!("~/{PROGRAM} is this version then")));
        }
        let mut same: Vec<String> = [HERDR, CO_HERDR, CO_HERDR_BEFORE, NEOVIM]
            .iter()
            .filter(|path| first.has_link(path) && first.takes_start(path) == Some(false))
            .map(|path| format!("~/{path}"))
            .collect();
        if first.has_link(NEOVIM) && first.plain_neovim {
            steps.push((
                "Neovim",
                "the setup that comes with `one`. Yours is the same, as you never changed it"
                    .to_string(),
            ));
        }
        if !same.is_empty() {
            let last = same.pop().unwrap_or_default();
            let all = if same.is_empty() {
                last
            } else {
                format!("{} and {last}", same.join(", "))
            };
            steps.push((
                "no links",
                format!("{all}, with the same in them as now, in the place of the links"),
            ));
        }
        let yours: Vec<String> = first
            .files
            .iter()
            .filter(|(path, _)| ![THEME.path, GIT].contains(path))
            .map(|(path, _)| format!("~/{path}"))
            .collect();
        if !yours.is_empty() {
            let text = format!(
                "what you added to the first version, in {}",
                yours.join(", ")
            );
            steps.push(("yours", text));
        }
        if !first.left.is_empty() {
            let lines = visible(&first.left.join(", "));
            steps.push(("not taken", format!("from my/Brewfile: {lines}")));
        }
        let mut colors = match (&first.theme, &first.unknown) {
            (Some((theme, _)), _) => format!("{theme} stays"),
            (None, Some(theme)) => format!(
                "stay as they are: {} isn't one of the themes of `one`",
                visible(theme)
            ),
            (None, None) => "stay as they are".to_string(),
        };
        for app in self.apps.iter().filter(|app| app.own_choice().is_some()) {
            colors += &format!(
                ". {} isn't touched until you choose a theme: one theme <theme>",
                app.name()
            );
        }
        steps.push(("colors", colors));
        steps
    }

    /// Does all of it, but for ~/.zshrc and the files that `one` starts on any machine. After a stop
    /// it does what is left.
    pub(super) fn take_over(
        &self,
        person: &mut dyn Person,
        first: &First,
        starts: &[&Start],
        zshrc: &Path,
    ) -> io::Result<()> {
        if first.goes_on() {
            return Ok(());
        }
        let (home, state) = (&self.setup.home, &self.setup.state);
        let begun = state.join(BEGUN);
        // Once something is changed, a new script wouldn't know of all links.
        if !begun.exists() {
            let script = self.back_script(first, starts, zshrc);
            write_whole(&state.join(BACK), state, script.as_bytes())?;
            let folder = first.folder.as_os_str().as_encoded_bytes();
            write_whole(&begun, state, folder)?;
        }
        self.undo(
            "## The first version of one-terminal. This puts all of it back, so then you need nothing of what is below",
            &way_back(self.setup),
        )?;
        for (path, _) in &first.links {
            let place = home.join(path);
            match *path {
                PROGRAM => self.put_program(&place)?,
                HERDR => {
                    write_whole(&place, state, first.herdr.as_bytes())?;
                    let is_ours = |app: &&&dyn App| {
                        app.place() == Some(HERDR)
                            && app.without_theme(&first.herdr) == app.without_theme(start(HERDR))
                    };
                    if self.apps.iter().any(|app| is_ours(&app)) {
                        defaults::remember(self.setup, HERDR, start(HERDR))?;
                    }
                }
                NEOVIM if first.plain_neovim => {
                    fs::remove_file(&place).map_err(|error| at(&place, error))?;
                    // At once, and before any other file there: a folder without it would count as
                    // the person's own.
                    let start = STARTS
                        .iter()
                        .find(|start| start.file.path.starts_with(NEOVIM));
                    let start = start.expect("`one` starts it");
                    self.undo(NEW_FILES, &format!("rm ~/{}", start.file.path))?;
                    defaults::put_start(self.setup, start)?;
                }
                NEOVIM => plain::make_plain(self.setup, self.system, NEOVIM)?,
                _ => {
                    let text = fs::read(&place).map_err(|error| at(&place, error))?;
                    write_whole(&place, state, &text)?;
                }
            }
        }
        for (path, text) in &first.files {
            let place = home.join(path);
            if place.symlink_metadata().is_ok() {
                continue;
            }
            self.undo(NEW_FILES, &format!("rm ~/{path}"))?;
            // First: with a file as `one` starts it noted, this one counts as changed, and syncs.
            if let Some(file) = defaults::owned().find(|file| file.path == *path) {
                defaults::remember(self.setup, path, file.text)?;
            }
            write_whole(&place, state, text.as_bytes())?;
        }
        if first.theme.is_none() {
            // Or the next `one init` would write some.
            self.undo(COLORS, "They are as the first version had them")?;
        }
        // They were, as links.
        self.forget_left_alone()?;
        person.say("the first version's links are gone, and its settings are in their place\n")
    }

    pub(super) fn half_switched(&self, error: &io::Error) -> io::Error {
        io::Error::other(format!(
            "{error}\nSo the switch from the first version stopped halfway. To go on: one init\n\
             To go back: {}",
            way_back(self.setup)
        ))
    }

    /// After ~/.zshrc: that was the last of it.
    pub(super) fn end_switch(&self) -> io::Result<()> {
        match fs::remove_file(self.setup.state.join(BEGUN)) {
            Err(error) if error.kind() != ErrorKind::NotFound => {
                Err(at(&self.setup.state.join(BEGUN), error))
            }
            _ => Ok(()),
        }
    }

    /// What to say at the end, on a machine that comes from the first version and doesn't sync yet.
    pub(super) fn after_switch(&self) -> String {
        format!(
            "\nTo go back to the first version: {}\n\
             Nothing leaves this machine for now. On each of your other machines: one init\n\
             Only once all of them have this version, on each: one init <your GitHub name>\n",
            way_back(self.setup)
        )
    }

    /// The apps that `one init` may give the theme on such a machine: not where the person has
    /// chosen something of their own, and where the colors aren't ours.
    pub(super) fn quiet_apps(&self) -> Vec<&dyn App> {
        let is_quiet = |app: &&dyn App| {
            let text = app.file().and_then(|file| fs::read_to_string(file).ok());
            app.own_choice().is_none() && !text.is_some_and(|text| app.has_own_theme(&text))
        };
        self.apps.iter().copied().filter(is_quiet).collect()
    }

    /// Puts this program in the place of the link, in one step. If it is somewhere on the PATH, the
    /// link only has to go.
    fn put_program(&self, place: &Path) -> io::Result<()> {
        let folder = place.parent().expect("it's in the home folder");
        let path = env::var_os("PATH").unwrap_or_default();
        let is_elsewhere =
            env::split_paths(&path).any(|other| other != folder && other.join("one").is_file());
        if is_elsewhere {
            return fs::remove_file(place).map_err(|error| at(place, error));
        }
        let program = env::current_exe()?;
        // As install.sh notes it, so that it can update this one.
        let mut sum = Command::new("shasum");
        let sum = sum
            .args(["-a", "256"])
            .arg(&program)
            .stdin(Stdio::null())
            .output();
        if let Ok(sum) = sum
            && let Some(sum) = String::from_utf8_lossy(&sum.stdout).split(' ').next()
            && sum.len() == 64
        {
            let record = self.setup.home.join(".local/share/one/installed");
            fs::create_dir_all(&record).map_err(|error| at(&record, error))?;
            let sums = record.join("sums");
            let mut sums = fs::File::options().create(true).append(true).open(sums)?;
            writeln!(sums, "{sum}")?;
        }
        let new = folder.join("one.one-new");
        fs::copy(&program, &new)
            .and_then(|_| fs::rename(&new, place))
            .map_err(|error| at(place, error))
    }

    fn back_script(&self, first: &First, starts: &[&Start], zshrc: &Path) -> String {
        let links = first.links.iter();
        let links = links.map(|(path, leads)| format!("{path}\t{}", leads.display()));
        let started = starts
            .iter()
            .map(|start| defaults::place(&self.setup.home, start));
        let files = started
            .chain(first.files.iter().map(|(path, _)| *path))
            // Those would be looked for through a link that is back. The folder goes as a whole. And
            // ~/.gitconfig may have the person's name by then: without it, git couldn't commit.
            .filter(|path| {
                first.takes_start(path).is_none()
                    && !path.starts_with(FOLDER)
                    && *path != ".gitconfig"
            });
        let mut files: Vec<&str> = files.collect();
        files.sort_unstable();
        files.dedup();
        let colors = self.apps.iter().filter_map(|app| app.own_choice());
        let path = |path: &Path| quoted(&path.to_string_lossy());
        SCRIPT
            .replace("@HOME@", &path(&self.setup.home))
            .replace("@CLONE@", &path(&first.folder))
            .replace("@STATE@", &path(&self.setup.state))
            .replace("@ZSHRC@", &path(zshrc))
            .replace("@LINE@", &quoted(&first.line))
            .replace("@LINKS@", &quoted(&links.collect::<Vec<_>>().join("\n")))
            .replace("@FILES@", &quoted(&files.join("\n")))
            .replace("@COLORS@", &colors.collect::<Vec<_>>().join("\n"))
    }
}

/// For a shell.
fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_clone() {
        let home = Path::new("/home/o'me");
        for (line, folder) in [
            (
                "source \"/x/one-terminal/shell/one.zsh\"  # one-terminal",
                "/x/one-terminal",
            ),
            ("source '/x y/one/shell/one.zsh'\r\n", "/x y/one"),
            ("source \"/x/it's/shell/one.zsh\"", "/x/it's"),
            ("source /x/it\\'s\\ one/shell/one.zsh # it's", "/x/it's one"),
            ("\t. ~/one/shell/one.zsh", "/home/o'me/one"),
            (". \"$HOME/one/shell/one.zsh\"", "/home/o'me/one"),
            (". \"$HOME\"/one/shell/one.zsh", "/home/o'me/one"),
            ("source ${HOME}/one/shell/one.zsh", "/home/o'me/one"),
        ] {
            assert_eq!(
                folder_in(line, home).as_deref(),
                Some(Path::new(folder)),
                "{line}"
            );
        }
        for line in [
            "[[ -r /x/shell/one.zsh ]] && source /x/shell/one.zsh",
            "source /x/shell/one.zsh; more",
            "source /x/shell/one.zsh;",
            "source /x/shell/one.zsh && more",
            "source /x/shell/one.zsh more",
            "source /x/shell/one.zsh \\",
            "source /x/shell/one.zsh.old",
            "source \"/x/shell/one.zsh",
            "source $FOLDER/shell/one.zsh",
            "source $(pwd)/shell/one.zsh",
            "source ~other/shell/one.zsh",
            "source '$HOME/x'/shell/one.zsh >log",
            "sourced /x/shell/one.zsh",
            "cat /x/shell/one.zsh",
        ] {
            assert_eq!(folder_in(line, home), None, "{line}");
        }
    }

    #[test]
    fn the_section_takes_the_place_of_the_line() {
        let line = "source \"/x/shell/one.zsh\"  # one-terminal\n";
        let new =
            |text: &str| without_line(text.as_bytes()).map(|new| String::from_utf8(new).unwrap());
        assert_eq!(
            new(&format!("a\n\n{line}b")).unwrap(),
            format!("a\n\n{SECTION}b")
        );
        assert_eq!(new(&format!("{SECTION}{line}")).unwrap(), SECTION);
        for text in [
            format!("a\n# {line}"),
            format!("{line}{line}"),
            format!("if [[ -r /x/shell/one.zsh ]]; then\n{line}fi\n"),
            format!("alias x='cat /x/shell/one.zsh'\n{line}"),
            format!("[[ -r x ]] && \\\n{line}"),
        ] {
            assert_eq!(new(&text), None, "{text}");
        }
    }

    #[test]
    fn colors_stay_as_they_are() {
        let first = |theme: &str, custom: &str| {
            format!(
                "a = 1\n\n# theme: {theme}\n# theme.sh writes this part, down to the end.\n[theme]\n\
                 name = \"{theme}\"\n\n# No bar behind the tabs.\n[theme.custom]\npanel_bg = \"reset\"\n{custom}"
            )
        };
        let nord = herdr(&first("nord", ""));
        assert!(nord.starts_with("a = 1\n\n# From `one theme`"), "{nord}");
        // One that `one` would write in other colors, and one that it doesn't have
        for (theme, custom) in [("everforest", "red = \"#e67e80\"\n"), ("nobodys", "")] {
            let config = herdr(&first(theme, custom));
            assert!(config.starts_with("a = 1\n\n[theme]\n"), "{config}");
            assert!(
                config.ends_with(&format!("panel_bg = \"reset\"\n{custom}")),
                "{config}"
            );
            assert!(!config.contains("theme.sh"), "{config}");
        }
        assert_eq!(herdr("a = 1\n"), "a = 1\n");
    }

    #[test]
    fn only_what_doesnt_come_with_one() {
        let (tools, left) = tools_in(
            "# mine\nbrew \"bat\"\nbrew \"htop\", args: [\"x\"]\ncask 'some-app'\ntap \"a/b\"\nbrew \"a/b/c\"\n",
        );
        assert_eq!(tools, ["htop", "some-app", "a/b/c"]);
        assert_eq!(left, ["tap \"a/b\""]);
    }

    #[test]
    fn git_pull_stays_as_it_is() {
        let text = start(GIT);
        let cut = text.split(PULL).next().unwrap();
        assert!(text.contains("rebase = true") && !cut.contains("rebase"));
        assert!(cut.contains("defaults/git.conf"));
        assert!(!ours("git.conf").contains("rebase"));
    }
}
