//! A throwaway home with stand-ins for the setup repo, Homebrew, herdr, co-herdr and Terminal. Nothing here touches the real ones.
#![allow(dead_code)] // each test file uses its own part of this

use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

use one_terminal::core::Setup;
use one_terminal::core::defaults::{OURS, STARTS};

/// The tools that come with `one`, as Homebrew has them.
const HOMEBREW: &[&str] = &[
    "opt/git",
    "opt/gh",
    "opt/herdr",
    "opt/starship",
    "opt/eza",
    "opt/zoxide",
    "opt/fzf",
    "opt/bat",
    "opt/fd",
    "opt/ripgrep",
    "opt/jq",
    "opt/neovim",
    "opt/tree-sitter-cli",
    "opt/lazygit",
    "opt/btop",
    "opt/fastfetch",
    "opt/tmux",
    "Caskroom/font-jetbrains-mono-nerd-font",
];

/// Programs that must never be the real ones: each notes its call in the file `calls`.
/// `defaults` and `open` keep Terminal's settings in a file. All others are looked for only in the
/// folders of macOS itself.
const STAND_INS: &[(&str, &str)] = &[
    (
        "herdr",
        r#"case "$1 $2" in
          "config check")
            grep -q "not known" "$HERDR_CONFIG_PATH" 2>/dev/null && { echo "unknown config key"; exit 1; }
            grep -q "not toml" "$HERDR_CONFIG_PATH" 2>/dev/null && { echo "config parse error"; exit 1; }
            exit 0 ;;
          "server reload-config") [ ! -e "$ROOT/herdr-is-off" ] ;;
          *) exit 9 ;;
        esac"#,
    ),
    ("coh", "exit 9"),
    ("osascript", "[ ! -e \"$ROOT/osascript-fails\" ]"),
    (
        "defaults",
        r#"[ "$2" = com.apple.Terminal ] || exit 9
        case $1 in
          export) plutil -convert xml1 -o - "$ROOT/terminal.plist" ;;
          write) plutil -replace "$3" -string "$4" "$ROOT/terminal.plist" ;;
          *) exit 9 ;;
        esac"#,
    ),
    (
        "open",
        r#"[ "$1 $2" = "-a Terminal" ] || exit 9
        profile=":Window Settings:$(plutil -extract name raw "$3")"
        /usr/libexec/PlistBuddy -c "Add '$profile' dict" -c "Merge '$3' '$profile'" "$ROOT/terminal.plist""#,
    ),
];

/// Terminal on a new Mac.
const TERMINAL: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>Default Window Settings</key><string>Basic</string>
<key>Startup Window Settings</key><string>Basic</string>
<key>Window Settings</key><dict/>
</dict></plist>"#;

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
        for (name, script) in STAND_INS {
            let file = root.join("bin").join(name);
            let note = format!(
                "#!/bin/sh\nROOT='{}'\necho \"{name} $*\" >>\"$ROOT/calls\"\n",
                root.display()
            );
            write(&file, &(note + script + "\n"));
            fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
        }
        // The git that the tests are run with. The rest of that PATH stays out: herdr may be in it.
        let path = std::env::var_os("PATH").unwrap();
        let git = std::env::split_paths(&path).map(|folder| folder.join("git"));
        symlink(
            git.into_iter().find(|git| git.is_file()).unwrap(),
            root.join("bin/git"),
        )
        .unwrap();
        write(&root.join("terminal.plist"), TERMINAL);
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

    /// A file outside the home folder: of the stand-ins, for one.
    pub fn path(&self, name: &str) -> PathBuf {
        self.root.join(name)
    }

    pub fn home(&self, name: &str) -> PathBuf {
        self.root.join("home").join(name)
    }

    /// The calls of the stand-ins since the last time.
    pub fn calls(&self) -> Vec<String> {
        let file = self.root.join("calls");
        let calls = fs::read_to_string(&file).unwrap_or_default();
        let _ = fs::remove_file(file);
        calls.lines().map(String::from).collect()
    }

    /// Takes one of the tools of `one` away.
    pub fn uninstall(&self, tool: &str) {
        fs::remove_dir(self.root.join("homebrew/opt").join(tool)).unwrap();
        let _ = fs::remove_file(self.root.join("bin").join(tool));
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

    /// Puts the settings that come with `one` in place, as `one init` will.
    pub fn with_defaults(self) -> Self {
        for file in OURS {
            write(&self.home(file.path), file.text);
        }
        let missing = STARTS
            .iter()
            .filter(|start| !start.unless.iter().any(|path| self.home(path).exists()));
        for start in missing.collect::<Vec<_>>() {
            write(&self.home(start.file.path), start.file.text);
        }
        let zshrc = self.home(".zshrc");
        let own = fs::read_to_string(&zshrc).unwrap_or_default();
        write(&zshrc, &(own + "source ~/.config/one/shell.zsh\n"));
        self
    }

    /// What a line prints in an interactive zsh, which mustn't print any errors. With a terminal,
    /// as in a window, or without, as an agent has it.
    pub fn zsh(&self, line: &str, terminal: bool) -> String {
        let mut command = if terminal {
            let mut command = Command::new("/usr/bin/script");
            command.args(["-q", "/dev/null", "zsh", "-i", "-c", line]);
            command
        } else {
            let mut command = Command::new("zsh");
            command.args(["-i", "-c", line]);
            command
        };
        let output = self
            .clean(&mut command)
            .env("TERM", "xterm-256color")
            .stdin(Stdio::null())
            .output()
            .unwrap();
        assert!(
            output.status.success() && output.stderr.is_empty(),
            "{output:?}"
        );
        String::from_utf8(output.stdout)
            .unwrap()
            .replace("^D\u{8}\u{8}", "")
            .replace('\r', "")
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
            .env(
                "PATH",
                format!(
                    "{}:/usr/bin:/bin:/usr/sbin:/sbin",
                    self.root.join("bin").display()
                ),
            )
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
