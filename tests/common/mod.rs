//! A throwaway home with a stand-in setup repo and a stand-in Homebrew. Nothing here touches the real ones.
#![allow(dead_code)] // each test file uses its own part of this

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

use one_terminal::core::Setup;

/// The tools that come with `one`, as Homebrew has them.
const HOMEBREW: &[&str] = &[
    "opt/git",
    "opt/gh",
    "opt/herdr",
    "opt/starship",
    "opt/eza",
    "opt/zoxide",
    "opt/fzf",
    "Caskroom/font-jetbrains-mono-nerd-font",
];

pub struct Machine {
    root: PathBuf,
    pub setup: Setup,
}

impl Machine {
    /// A machine with the tools of `one`, and no setup.
    pub fn new() -> Self {
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        let count = COUNT.fetch_add(1, Ordering::Relaxed);
        let root = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("machine-{}-{count}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        for tool in HOMEBREW {
            fs::create_dir_all(root.join("homebrew").join(tool)).unwrap();
        }
        let setup = Setup::in_home(&root.join("home"));
        fs::create_dir_all(root.join("home")).unwrap();
        Machine { root, setup }
    }

    /// A machine that is the same as the others: the setup is shared, and bat is one of its tools.
    pub fn synced() -> Self {
        let machine = Machine::new();
        machine.install("bat");
        machine.git(&machine.root, &["init", "-q", "--bare", "server"]);
        machine.git(&machine.root, &["clone", "-q", "server", "other"]);
        write(&machine.other().join("theme"), "tokyo-night\n");
        write(
            &machine.other().join("tools"),
            "# my own\nbat # a better cat\n",
        );
        machine.commit_and_push(&machine.other());
        fs::create_dir_all(machine.setup.folder.parent().unwrap()).unwrap();
        let folder = machine.setup.folder.to_str().unwrap();
        machine.git(&machine.root, &["clone", "-q", "server", folder]);
        machine
    }

    /// The setup folder of another machine.
    pub fn other(&self) -> PathBuf {
        self.root.join("other")
    }

    /// The server's repo.
    pub fn server(&self) -> PathBuf {
        self.root.join("server")
    }

    /// Takes one of the tools of `one` away.
    pub fn uninstall(&self, tool: &str) {
        fs::remove_dir(self.root.join("homebrew/opt").join(tool)).unwrap();
    }

    pub fn install(&self, tool: &str) {
        fs::create_dir_all(self.root.join("homebrew/opt").join(tool)).unwrap();
    }

    /// Has the setup sync over ssh, with this shell command in place of ssh.
    pub fn use_ssh(&self, command: &str) {
        let folder = &self.setup.folder;
        self.git(folder, &["config", "core.sshCommand", command]);
        // Or else git first runs it once to see which ssh it is.
        self.git(folder, &["config", "ssh.variant", "ssh"]);
        let url = "ssh://example.invalid/x";
        self.git(folder, &["remote", "set-url", "origin", url]);
    }

    /// Runs `one` as someone on this machine would.
    pub fn one(&self, args: &[&str]) -> Output {
        self.command(args).output().unwrap()
    }

    /// `one`, not run yet.
    pub fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_one"));
        self.clean(command.args(args));
        command
    }

    /// What `one status` prints.
    pub fn status(&self) -> String {
        let output = self.one(&["status"]);
        assert!(output.status.success(), "{output:?}");
        String::from_utf8(output.stdout).unwrap()
    }

    pub fn commit(&self, folder: &Path) {
        self.git(folder, &["add", "-A"]);
        self.git(folder, &["commit", "-q", "-m", "a change"]);
    }

    pub fn commit_and_push(&self, folder: &Path) {
        self.commit(folder);
        self.git(folder, &["push", "-q", "-u", "origin", "HEAD"]);
    }

    pub fn git(&self, folder: &Path, args: &[&str]) {
        let output = self
            .clean(Command::new("git").current_dir(folder).args(args))
            .output()
            .unwrap();
        assert!(output.status.success(), "git {args:?}: {output:?}");
    }

    /// Nothing from the machine that the tests run on, but its programs.
    fn clean<'a>(&self, command: &'a mut Command) -> &'a mut Command {
        command
            .env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap())
            .env("HOME", self.root.join("home"))
            .env("HOMEBREW_PREFIX", self.root.join("homebrew"))
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_AUTHOR_NAME", "Test")
            .env("GIT_AUTHOR_EMAIL", "test@example.com")
            .env("GIT_COMMITTER_NAME", "Test")
            .env("GIT_COMMITTER_EMAIL", "test@example.com")
    }
}

impl Drop for Machine {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

/// Writes a file, and the folders it is in.
pub fn write(file: &Path, text: &str) {
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, text).unwrap();
}
