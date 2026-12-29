use std::env;
use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use super::ghostty;
use super::terminal::{FONT, FONT_TOOL};
use super::unix;
use crate::core::{Access, Need, System};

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

/// Where Homebrew is on Macs with Apple's chips, and on those with Intel's.
const HOMEBREWS: &[&str] = &["/opt/homebrew", "/usr/local"];

/// From https://brew.sh
const HOMEBREW_INSTALLER: &str =
    "https://raw.githubusercontent.com/Homebrew/install/HEAD/install.sh";

/// macOS, with Homebrew.
pub struct Mac {
    /// Where it could be. It may come while `one` runs.
    homebrews: Vec<PathBuf>,
}

impl Mac {
    /// `homebrew`: the folder that Homebrew installs into.
    pub fn new(homebrew: PathBuf) -> Self {
        Mac {
            homebrews: vec![homebrew],
        }
    }

    /// Homebrew's folder: what its own shell line says, or else where it is on Apple and Intel Macs.
    pub fn here() -> Self {
        let named = env::var_os("HOMEBREW_PREFIX").filter(|folder| !folder.is_empty());
        match named {
            Some(folder) => Mac::new(folder.into()),
            None => Mac {
                homebrews: HOMEBREWS.iter().map(PathBuf::from).collect(),
            },
        }
    }

    /// The one that is there now, or else where it would be.
    fn homebrew(&self) -> &Path {
        let brew = |folder: &&PathBuf| folder.join("bin/brew").is_file();
        let there = self.homebrews.iter().find(brew);
        let there = there.or_else(|| self.homebrews.iter().find(|folder| folder.exists()));
        there.unwrap_or(&self.homebrews[0])
    }
}

impl Mac {
    /// The PATH, with the folders at its end that new tools go to. A shell may only have them from
    /// its next start.
    pub fn path_with_new_tools(&self, home: &Path) -> io::Result<OsString> {
        let path = env::var_os("PATH").unwrap_or_default();
        let mut folders: Vec<PathBuf> = env::split_paths(&path).collect();
        let homebrews = self.homebrews.iter().map(|folder| folder.join("bin"));
        for folder in homebrews.chain([home.join(".local/bin")]) {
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

/// What a small program of macOS answers, if all is well.
fn says(program: &str, arg: &str) -> Option<String> {
    let output = Command::new(program).arg(arg).output().ok()?;
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    output.status.success().then_some(text)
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
            .any(|kind| self.homebrew().join(kind).join(installed).exists())
            || has_program(tool)
            || (tool == FONT_TOOL && has_font_file())
            || (tool == ghostty::TOOL && ghostty::app().is_some())
    }

    fn installer(&self) -> &'static str {
        "Homebrew"
    }

    fn no_installer(&self) -> Option<String> {
        let brew = self.homebrew().join("bin/brew").is_file() || has_program("brew");
        (!brew).then(|| {
            "Homebrew isn't here, which installs the tools. To get it: one init".to_string()
        })
    }

    fn is_root(&self) -> bool {
        says("id", "-u").as_deref() == Some("0")
    }

    fn undo_installer(&self) -> &'static str {
        "To take Homebrew away, with all that it installed: \
         https://github.com/Homebrew/install#uninstall-homebrew"
    }

    /// A new Mac has a `git` that only opens a window which offers the command line tools.
    fn no_git(&self) -> Option<String> {
        let path = env::var_os("PATH").unwrap_or_default();
        let git = env::split_paths(&path).find(|folder| folder.join("git").is_file());
        let is_there = match git {
            Some(folder) if folder == Path::new("/usr/bin") => says("xcode-select", "-p").is_some(),
            git => git.is_some(),
        };
        (!is_there).then(|| {
            "git isn't here. It comes with Apple's command line tools. To get them: one init"
                .to_string()
        })
    }

    fn offer(&self, need: Need) -> io::Result<String> {
        if need == Need::Git {
            return Ok(
                "git isn't here, which gets and sends your setup. It comes with Apple's \
                       command line tools, which take some minutes.\n\
                       Open Apple's installer for them?"
                    .to_string(),
            );
        }
        if says("uname", "-m").as_deref() != Some("arm64") {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "Homebrew isn't here, which installs the tools, and its installer only takes Macs with \
                 Apple's chips by now",
            ));
        }
        Ok(
            "Homebrew isn't here. It's the usual way to install programs from the terminal on a Mac, \
             and `one` gets all tools with it: https://brew.sh\n\
             Its own installer asks for your Mac's password. It also gets Apple's command line tools, \
             with git, if they aren't here. That takes minutes, not seconds.\n\
             Run Homebrew's installer now?"
                .to_string(),
        )
    }

    fn get(&self, need: Need) -> io::Result<()> {
        if need == Need::Git {
            // It opens a window, and is done before that is.
            let status = Command::new("xcode-select").arg("--install").status()?;
            return if status.success() {
                Ok(())
            } else {
                Err(io::Error::other("Apple's installer didn't open: see above"))
            };
        }
        // All of it first: half a script must not run.
        let script = Command::new("curl")
            .args(["-fsSL", "--proto", "=https", HOMEBREW_INSTALLER])
            .stdin(Stdio::null())
            .stderr(Stdio::inherit())
            .output()?;
        let text = String::from_utf8_lossy(&script.stdout);
        if !script.status.success() || !text.starts_with("#!") {
            return Err(io::Error::other(
                "couldn't get Homebrew's installer. Nothing was changed. To try again: one init",
            ));
        }
        let status = Command::new("/bin/bash")
            .args(["-c", &text])
            // With these it would ask nothing.
            .env_remove("NONINTERACTIVE")
            .env_remove("CI")
            .status()?;
        if status.success() && self.no_installer().is_none() {
            // It ends with commands to type.
            println!("\nYou can skip Homebrew's next steps above: `one` puts it on your PATH.");
            return Ok(());
        }
        Err(io::Error::other(
            "Homebrew's installer didn't get to its end: see above. `one` itself changed nothing. \
             To try again: one init",
        ))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn homebrew_is_found_on_both_chips_once_it_comes() {
        let root = env::temp_dir().join(format!("one-homebrews-{}", std::process::id()));
        let (apple, intel) = (root.join("opt/homebrew"), root.join("usr/local"));
        for this in [&apple, &intel] {
            // Every Mac may have a /usr/local, for other things.
            std::fs::create_dir_all(&intel).unwrap();
            let mac = Mac {
                homebrews: vec![apple.clone(), intel.clone()],
            };
            assert!(!mac.homebrew().join("bin/brew").exists());
            std::fs::create_dir_all(this.join("bin")).unwrap();
            std::fs::write(this.join("bin/brew"), "").unwrap();
            assert_eq!(mac.homebrew(), this);
            let path = mac.path_with_new_tools(Path::new("/x")).unwrap();
            assert!(env::split_paths(&path).any(|folder| folder == this.join("bin")));
            std::fs::remove_dir_all(&root).unwrap();
        }
    }
}
