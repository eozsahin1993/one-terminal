use std::env;
use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::OnceLock;
use std::thread;
use std::time::{Duration, Instant};

use super::ghostty;
use super::unix;
use crate::core::{Access, Font, Need, System};

/// The programs of tools that have another name. Any one of them will do.
const PROGRAMS: &[(&str, &str)] = &[
    ("heel", "heel"),
    // Up to version 0.3, when it was co-herdr
    ("heel", "coh"),
    ("helix", "hx"),
    ("neovim", "nvim"),
    ("ripgrep", "rg"),
    ("tlrc", "tldr"),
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
    /// Asked for once.
    id: OnceLock<String>,
}

impl Mac {
    /// `homebrew`: the folder that Homebrew installs into.
    pub fn new(homebrew: PathBuf) -> Self {
        Mac {
            homebrews: vec![homebrew],
            id: OnceLock::new(),
        }
    }

    /// Homebrew's folder: what its own shell line says, or else where it is on Apple and Intel Macs.
    pub fn here() -> Self {
        let named = env::var_os("HOMEBREW_PREFIX").filter(|folder| !folder.is_empty());
        match named {
            Some(folder) => Mac::new(folder.into()),
            None => Mac {
                homebrews: HOMEBREWS.iter().map(PathBuf::from).collect(),
                id: OnceLock::new(),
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

    /// Has Homebrew installed it?
    fn has_folder(&self, tool: &str) -> bool {
        let name = name(tool);
        // A tool from someone's own tap is written user/tap/name, and installed as name.
        let installed = name.rsplit('/').next().unwrap_or(&name);
        ["opt", "Caskroom"]
            .iter()
            .any(|kind| self.homebrew().join(kind).join(installed).exists())
    }

    /// Runs one of Homebrew's commands, where the person sees it.
    fn brew(&self, args: &[&str], tools: &[&String]) -> io::Result<()> {
        if tools.is_empty() {
            return Ok(());
        }
        let status = Command::new("brew")
            .args(args)
            .args(tools.iter().map(|tool| name(tool)))
            // It would ask once more, and upgrade and clean up other things on the way.
            .env("HOMEBREW_NO_ASK", "1")
            .env("HOMEBREW_NO_INSTALL_UPGRADE", "1")
            .env("HOMEBREW_NO_INSTALLED_DEPENDENTS_CHECK", "1")
            .env("HOMEBREW_NO_INSTALL_CLEANUP", "1")
            .env("HOMEBREW_NO_ENV_HINTS", "1")
            .stdin(Stdio::null())
            .status()
            .map_err(|error| io::Error::new(error.kind(), format!("can't run brew: {error}")))?;
        if status.success() {
            return Ok(());
        }
        Err(io::Error::other(
            "Homebrew couldn't install all of it: see above",
        ))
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

/// What Homebrew calls a tool: all by their plain name, but for our fonts.
fn name(tool: &str) -> String {
    match Font::of(tool) {
        Some(_) => format!("font-{tool}"),
        None => tool.to_string(),
    }
}

/// What a small program of macOS answers, if all is well.
fn says(program: &str, arg: &str) -> Option<String> {
    let output = Command::new(program).arg(arg).output().ok()?;
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    output.status.success().then_some(text)
}

/// Is there such a program that didn't come with macOS?
fn has_program(tool: &str) -> bool {
    let others = PROGRAMS.iter().filter(|(name, _)| *name == tool);
    let mut programs: Vec<&str> = others.map(|(_, program)| *program).collect();
    if programs.is_empty() {
        programs.push(tool);
    }
    let path = env::var_os("PATH").unwrap_or_default();
    env::split_paths(&path)
        .filter(|folder| !OF_MACOS.iter().any(|macos| folder == Path::new(macos)))
        .any(|folder| programs.iter().any(|name| folder.join(name).is_file()))
}

/// Is the font where Homebrew puts it, or a person by hand?
fn has_file(font: &Font) -> bool {
    let home = env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    ["Library/Fonts", "/Library/Fonts"]
        .iter()
        .any(|folder| home.join(folder).join(font.file).is_file())
}

/// Does macOS find this font for a program that asks for it? Yes, if that can't be told.
pub(super) fn sees(font: &Font) -> bool {
    let script = format!(
        "ObjC.import('AppKit'); $.NSFont.fontWithNameSize('{}', 12).isNil()",
        font.postscript
    );
    let mut ask = Command::new("osascript");
    ask.args(["-l", "JavaScript", "-e", &script]);
    let said = ask.stdin(Stdio::null()).stderr(Stdio::null()).output();
    !said.is_ok_and(|said| said.stdout.starts_with(b"true"))
}

/// Until macOS sees it, Terminal would open its windows with another font.
fn wait_for(font: &Font) {
    let start = Instant::now();
    while !sees(font) && start.elapsed() < FONT_PATIENCE {
        thread::sleep(Duration::from_secs(1));
    }
}

impl System for Mac {
    /// Looks at Homebrew's folders: asking `brew` itself takes a second or more. What came in
    /// another way counts too.
    fn has(&self, tool: &str) -> bool {
        match Font::of(tool) {
            // Homebrew doesn't know if someone has deleted the file. But it can be told to put its
            // fonts elsewhere.
            Some(font) => has_file(&font) || (self.has_folder(tool) && sees(&font)),
            None => {
                self.has_folder(tool)
                    || has_program(tool)
                    || (tool == ghostty::TOOL && ghostty::app().is_some())
            }
        }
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
        // Where someone has deleted the file of a font, it counts as installed for Homebrew.
        let (gone, new): (Vec<&String>, Vec<&String>) = tools
            .iter()
            .partition(|tool| Font::of(tool).is_some() && self.has_folder(tool));
        let done = self.brew(&["install"], &new);
        let again = self.brew(&["reinstall", "--cask", "--force"], &gone);
        let fonts = tools.iter().filter_map(|tool| Font::of(tool));
        fonts.filter(has_file).for_each(|font| wait_for(&font));
        done.and(again)
    }

    fn uninstall_command(&self, tools: &[String]) -> String {
        let names: Vec<String> = tools.iter().map(|tool| name(tool)).collect();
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

    /// As in System Settings, under Sharing.
    fn name(&self) -> String {
        let mut ask = Command::new("scutil");
        let output = ask.args(["--get", "LocalHostName"]).output();
        output.map_or(String::new(), |output| {
            String::from_utf8_lossy(&output.stdout).trim().to_string()
        })
    }

    /// The hardware UUID, as in System Information.
    fn id(&self) -> String {
        let ask = || {
            let mut ask = Command::new("ioreg");
            let output = ask.args(["-rd1", "-c", "IOPlatformExpertDevice"]).output();
            let output = output.map_or(Vec::new(), |output| output.stdout);
            let about = String::from_utf8_lossy(&output);
            let line = about.lines().find(|line| line.contains("IOPlatformUUID"));
            let id = line.and_then(|line| line.split('"').nth(3));
            id.unwrap_or_default().to_string()
        };
        self.id.get_or_init(ask).clone()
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
                id: OnceLock::new(),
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
