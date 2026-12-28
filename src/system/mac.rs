use std::env;
use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use super::terminal::{FONT, FONT_TOOL};
use super::unix;
use crate::core::{Access, System};

/// What Homebrew calls the tools that it doesn't know by their plain name.
const NAMES: &[(&str, &str)] = &[("jetbrains-mono-nerd-font", "font-jetbrains-mono-nerd-font")];

/// The programs of tools that have another name.
const PROGRAMS: &[(&str, &str)] = &[
    ("co-herdr", "coh"),
    ("neovim", "nvim"),
    ("ripgrep", "rg"),
    ("tree-sitter-cli", "tree-sitter"),
];

/// macOS has a git and a jq of its own there, which are older.
const OF_MACOS: &[&str] = &["/usr/bin", "/bin", "/usr/sbin", "/sbin"];

/// How long macOS may take to see a font that was just installed.
const FONT_PATIENCE: Duration = Duration::from_secs(30);

/// macOS, with Homebrew.
pub struct Mac {
    homebrew: PathBuf,
}

impl Mac {
    /// `homebrew`: the folder that Homebrew installs into.
    pub fn new(homebrew: PathBuf) -> Self {
        Mac { homebrew }
    }

    /// Homebrew's folder: what its own shell line says, or else where it is on Apple and Intel Macs.
    pub fn here() -> Self {
        let named = env::var_os("HOMEBREW_PREFIX").filter(|folder| !folder.is_empty());
        Mac::new(named.map(PathBuf::from).unwrap_or_else(|| {
            let apple = Path::new("/opt/homebrew");
            let intel = Path::new("/usr/local");
            if apple.exists() { apple } else { intel }.to_path_buf()
        }))
    }
}

impl Mac {
    /// The PATH, with the folders at its end that new tools go to. A shell may only have them from
    /// its next start.
    pub fn path_with_new_tools(&self, home: &Path) -> io::Result<OsString> {
        let path = env::var_os("PATH").unwrap_or_default();
        let mut folders: Vec<PathBuf> = env::split_paths(&path).collect();
        for folder in [self.homebrew.join("bin"), home.join(".local/bin")] {
            if !folders.contains(&folder) {
                folders.push(folder);
            }
        }
        env::join_paths(folders).map_err(io::Error::other)
    }
}

/// What Homebrew calls a tool.
fn name(tool: &str) -> &str {
    let other = NAMES.iter().find(|(plain, _)| *plain == tool);
    other.map_or(tool, |(_, name)| name)
}

/// Is there such a program that didn't come with macOS?
fn has_program(tool: &str) -> bool {
    let other = PROGRAMS.iter().find(|(name, _)| *name == tool);
    let program = other.map_or(tool, |(_, program)| program);
    let path = env::var_os("PATH").unwrap_or_default();
    env::split_paths(&path)
        .filter(|folder| !OF_MACOS.iter().any(|macos| folder == Path::new(macos)))
        .any(|folder| folder.join(program).is_file())
}

/// Was the font put there by hand?
fn has_font_file() -> bool {
    let home = env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    ["Library/Fonts", "/Library/Fonts"].iter().any(|folder| {
        let file = "JetBrainsMonoNerdFont-Regular.ttf";
        home.join(folder).join(file).is_file()
    })
}

/// Until then, Terminal would open its windows with another font.
fn wait_for_font() {
    let script = format!("ObjC.import('AppKit'); $.NSFont.fontWithNameSize('{FONT}', 12).isNil()");
    let start = Instant::now();
    while start.elapsed() < FONT_PATIENCE {
        let mut ask = Command::new("osascript");
        ask.args(["-l", "JavaScript", "-e", &script]);
        let said = ask.stdin(Stdio::null()).stderr(Stdio::null()).output();
        if !said.is_ok_and(|said| said.stdout.starts_with(b"true")) {
            return;
        }
        thread::sleep(Duration::from_secs(1));
    }
}

impl System for Mac {
    /// Looks at Homebrew's folders: asking `brew` itself takes a second or more. What came in
    /// another way counts too.
    fn has(&self, tool: &str) -> bool {
        // A tool from someone's own tap is written user/tap/name, and installed as name.
        let installed = name(tool).rsplit('/').next().unwrap_or(tool);
        ["opt", "Caskroom"]
            .iter()
            .any(|kind| self.homebrew.join(kind).join(installed).exists())
            || has_program(tool)
            || (tool == FONT_TOOL && has_font_file())
    }

    fn installer(&self) -> &'static str {
        "Homebrew"
    }

    fn no_installer(&self) -> Option<String> {
        let brew = self.homebrew.join("bin/brew").is_file() || has_program("brew");
        (!brew).then(|| {
            "Homebrew isn't here, which installs the tools. `one` doesn't run its installer for you.\n\
             To get it, run the line that https://brew.sh shows"
                .to_string()
        })
    }

    fn install(&self, tools: &[String]) -> io::Result<()> {
        // These come from a file that syncs: none may pass for an option.
        let odd = |c: char| !(c.is_ascii_alphanumeric() || "@+._/-".contains(c));
        if let Some(tool) = tools
            .iter()
            .find(|tool| tool.starts_with(['-', '.', '/']) || tool.contains(odd))
        {
            return Err(io::Error::other(format!(
                "Homebrew has no tool with such a name: {tool:?}"
            )));
        }
        let mut brew = Command::new("brew");
        brew.arg("install")
            .args(tools.iter().map(|tool| name(tool)))
            // It would ask once more, and upgrade and clean up other things on the way.
            .env("HOMEBREW_NO_ASK", "1")
            .env("HOMEBREW_NO_INSTALL_UPGRADE", "1")
            .env("HOMEBREW_NO_INSTALLED_DEPENDENTS_CHECK", "1")
            .env("HOMEBREW_NO_INSTALL_CLEANUP", "1")
            .env("HOMEBREW_NO_ENV_HINTS", "1")
            .stdin(Stdio::null());
        let status = brew
            .status()
            .map_err(|error| io::Error::new(error.kind(), format!("can't run brew: {error}")))?;
        if tools.iter().any(|tool| tool == FONT_TOOL) && self.has(FONT_TOOL) {
            wait_for_font();
        }
        if status.success() {
            return Ok(());
        }
        Err(io::Error::other(
            "Homebrew couldn't install all of it: see above",
        ))
    }

    fn uninstall_command(&self, tools: &[String]) -> String {
        let names: Vec<&str> = tools.iter().map(|tool| name(tool)).collect();
        format!("brew uninstall {}", names.join(" "))
    }

    fn run_within(&self, command: &mut Command, limit: Duration) -> io::Result<Option<ExitStatus>> {
        unix::run_within(command, limit)
    }

    fn access(&self, file: &Path) -> io::Result<Access> {
        unix::access(file)
    }

    fn private_folder(&self, folder: &Path) -> io::Result<()> {
        unix::private_folder(folder)
    }

    fn remove_folder(&self, folder: &Path) -> io::Result<()> {
        unix::remove_folder(folder)
    }

    fn link(&self, from: &Path, to: &Path) -> io::Result<()> {
        unix::link(from, to)
    }
}
