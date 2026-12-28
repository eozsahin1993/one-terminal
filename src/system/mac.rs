use std::env;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus};
use std::time::Duration;

use super::unix;
use crate::apps::on_path;
use crate::core::{Access, System};

/// What Homebrew calls the tools that it doesn't know by their plain name.
const NAMES: &[(&str, &str)] = &[("jetbrains-mono-nerd-font", "font-jetbrains-mono-nerd-font")];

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

impl System for Mac {
    /// Looks at Homebrew's folders: asking `brew` itself takes a second or more.
    fn has(&self, tool: &str) -> bool {
        // Not in Homebrew: it installs itself, from its own repo.
        if tool == "co-herdr" {
            return on_path("coh");
        }
        let name = NAMES
            .iter()
            .find(|(plain, _)| *plain == tool)
            .map_or(tool, |(_, name)| name);
        // A tool from someone's own tap is written user/tap/name, and installed as name.
        let name = name.rsplit('/').next().unwrap_or(name);
        ["opt", "Caskroom"]
            .iter()
            .any(|kind| self.homebrew.join(kind).join(name).exists())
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
}
