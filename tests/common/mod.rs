//! A throwaway home with stand-ins for the setup repo, Homebrew, herdr, Heel and Terminal. Nothing here touches the real ones.
#![allow(dead_code)] // each test file uses its own part of this

use std::fs;
use std::io::{Read, Write};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

use one_terminal::core::defaults::{OURS, STARTS};
use one_terminal::core::{Editor, Setup};

/// The tools that come with `one`, as Homebrew has them.
const HOMEBREW: &[&str] = &[
    "opt/chezmoi",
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
    "opt/tlrc",
    "opt/dust",
    "opt/lazydocker",
    "opt/mise",
    "Caskroom/font-jetbrains-mono-nerd-font",
];

/// The file of the font that `one` starts with.
pub const FONT: &str = "JetBrainsMonoNerdFont-Regular.ttf";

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
          "integration install") echo hook >>"$HOME/.claude/settings.json" ;;
          *) exit 9 ;;
        esac"#,
    ),
    ("heel", "exit 9"),
    // Puts a folder where the real one would, and the program if there is one in `cellar`. A font's
    // file only if it has no such folder yet, or with `reinstall`: it wouldn't look if that's gone.
    (
        "brew",
        r#"case "$1 $2 $3" in
          "reinstall --cask --force") again=yes; shift 2 ;;
          install*) again= ;;
          *) exit 9 ;;
        esac
        [ ! -e "$ROOT/no-network" ] || { echo "curl: (6) Could not resolve host" >&2; exit 1; }
        shift
        for tool; do
          [ "$tool" != no-such-tool ] || { echo "No available formula: $tool" >&2; exit 1; }
        done
        for tool; do
          case $tool in font-*) kind=Caskroom ;; *) kind=opt ;; esac
          file=$(awk -F ' [|] ' -v tool="${tool#font-}" '$3 == tool { print $5 }' "$ROOT/fonts.txt")
          if [ -n "$file" ] && { [ "$again" ] || [ ! -e "$ROOT/homebrew/Caskroom/$tool" ]; }; then
            mkdir -p "$HOME/Library/Fonts"
            touch "$HOME/Library/Fonts/$file"
          fi
          mkdir -p "$ROOT/homebrew/$kind/${tool##*/}" "$ROOT/homebrew/bin"
          case $tool in tlrc) program=tldr ;; *) program=$tool ;; esac
          [ ! -e "$ROOT/cellar/$program" ] || mv "$ROOT/cellar/$program" "$ROOT/homebrew/bin/$program"
        done"#,
    ),
    // The real one would read the real settings: it doesn't go by HOME.
    ("ssh", "[ \"$1\" = -G ] && echo \"hostname $2\""),
    // On a Mac with nothing, `git` is Apple's, and only opens a window.
    (
        "xcode-select",
        r#"case $1 in
          -p) [ -e "$ROOT/apple-tools" ] ;;
          --install) [ ! -e "$ROOT/no-window" ] && touch "$ROOT/apple-tools" ;;
          *) exit 9 ;;
        esac"#,
    ),
    // Homebrew's installer. It asks something of its own, and brings Apple's tools.
    (
        "curl",
        r#"for address; do :; done
        [ "$address" = https://raw.githubusercontent.com/Homebrew/install/HEAD/install.sh ] || exit 9
        [ ! -e "$ROOT/no-network" ] || { echo "curl: (6) Could not resolve host" >&2; exit 6; }
        cat <<'END'
#!/bin/bash
[[ -t 0 && -z "${CI-}${NONINTERACTIVE-}" ]] || { echo "nobody to ask"; exit 1; }
read -r -p "Homebrew's own question [y/n] " answer
[[ $answer == y ]] || exit 1
touch "$ROOT/apple-tools"
mkdir -p "$ROOT/homebrew/bin"
mv "$ROOT/brew" "$ROOT/homebrew/bin/brew"
END"#,
    ),
    ("uname", "echo arm64"),
    // What the machine is called. The file `name` gives it another one.
    (
        "scutil",
        r#"[ "$*" = "--get LocalHostName" ] || exit 9
        cat "$ROOT/name" 2>/dev/null || echo Test-Mac"#,
    ),
    // The hardware UUID: each machine here has another one.
    (
        "ioreg",
        r#"[ "$*" = "-rd1 -c IOPlatformExpertDevice" ] || exit 9
        echo "    \"IOPlatformUUID\" = \"of $ROOT\"""#,
    ),
    // Asked if there is no such font, it says so for those whose file isn't there, and for all with
    // the file `fonts-are-off`.
    (
        "osascript",
        r#"[ ! -e "$ROOT/osascript-fails" ] || exit 1
        case $* in *fontWithNameSize*)
          name=${4#*fontWithNameSize(\'}
          file=$(awk -F ' [|] ' -v name="${name%%\'*}" '$4 == name { print $5 }' "$ROOT/fonts.txt")
          [ ! -e "$ROOT/fonts-are-off" ] || { echo true; exit; }
          [ -e "$HOME/Library/Fonts/$file" ] || [ -e "$ROOT/fonts-elsewhere/$file" ] && echo false || echo true
          exit ;;
        esac
        case $* in *"set font name"*)
          [ ! -e "$ROOT/terminal-knows-no-new-font" ] || exit 0
          font=$(plutil -extract Font raw "$HOME/.local/state/one/terminal/$3.terminal")
          plutil -insert "Window Settings.$3.Font" -data "$font" "$ROOT/terminal.plist"
          exit ;;
        esac
        for profile; do :; done
        case $* in *"set default settings"*) echo "$profile" >"$ROOT/terminal-has" ;; esac"#,
    ),
    // What runs: lines in the file `running`, as `ps` has them. What `args-<number>` has is what a
    // program was started with.
    (
        "ps",
        r#"case "$*" in
          "-xo pid=,etime=,comm=") cat "$ROOT/running" 2>/dev/null || : ;;
          "-o args= -p "*) cat "$ROOT/args-$4" 2>/dev/null || : ;;
          *) exit 9 ;;
        esac"#,
    ),
    ("kill", ""),
    (
        "defaults",
        r#"[ "$2" = com.apple.Terminal ] || exit 9
        case $1 in
          export) plutil -convert xml1 -o - "$ROOT/terminal.plist" ;;
          read) plutil -extract "$3" raw "$ROOT/terminal.plist" ;;
          write) [ "$4" != -string ] || set -- "$1" "$2" "$3" "$5"
            plutil -replace "$3" -string "$4" "$ROOT/terminal.plist" ;;
          *) exit 9 ;;
        esac"#,
    ),
    (
        "open",
        r#"[ "$1 $2" = "-a Terminal" ] || exit 9
        profile=":Window Settings:$(plutil -extract name raw "$3")"
        /usr/libexec/PlistBuddy -c "Add '$profile' dict" -c "Merge '$3' '$profile'" "$ROOT/terminal.plist"
        # One that runs may not have heard of a new font yet.
        [ ! -e "$ROOT/font-is-late" ] || /usr/libexec/PlistBuddy -c "Delete '$profile:Font'" "$ROOT/terminal.plist"
        # One that runs writes its own choice too, whatever it is in the settings by then.
        [ -e "$ROOT/terminal-has" ] || exit 0
        for key in Default Startup; do
          plutil -replace "$key Window Settings" -string "$(cat "$ROOT/terminal-has")" "$ROOT/terminal.plist"
        done"#,
    ),
];

/// Heel's installer, in what matters to `one`: it takes its folder along to the new place, and
/// leaves a link at the old one. The old command stays where it was.
pub const INSTALLER: &str = r#"#!/bin/sh
set -e
old=~/.claude/co-herdr new=~/.config/heel
[ ! -e $old ] && [ ! -e $new ] || echo 'an older one is here'
mkdir -p ~/.local/bin ~/.claude ~/.config
[ -L $old ] || [ ! -d $old ] || [ -e $new ] || { mv $old $new && ln -s $new $old; }
mkdir -p $new
here=$(cd "$(dirname "$0")" && pwd)
ln -sfn "$here/roles/coordinator.md" $new/coordinator.md
ln -sf "$here/bin/heel" ~/.local/bin/heel
"#;

/// The one of version 0.3, from before the folder moved and it was called Heel.
pub const INSTALLER_BEFORE: &str = r#"#!/bin/sh
set -e
old=~/.claude/co-herdr
[ ! -e $old ] || echo 'an older one is here'
mkdir -p ~/.local/bin $old/projects
here=$(cd "$(dirname "$0")" && pwd)
ln -sfn "$here/roles/coordinator.md" $old/coordinator.md
ln -sf "$here/bin/coh" ~/.local/bin/coh
"#;

/// Terminal on a new Mac.
const TERMINAL: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>Default Window Settings</key><string>Basic</string>
<key>Startup Window Settings</key><string>Basic</string>
<key>Window Settings</key><dict/>
</dict></plist>"#;

pub struct Machine {
    root: PathBuf,
    server: PathBuf,
    /// Stands in for https://github.com/
    github: PathBuf,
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
        fs::create_dir_all(root.join("bin")).unwrap();
        for (name, script) in STAND_INS {
            symlink(stand_in(name, script), root.join("bin").join(name)).unwrap();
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
        let fonts = Path::new(env!("CARGO_MANIFEST_DIR")).join("fonts/fonts.txt");
        symlink(fonts, root.join("fonts.txt")).unwrap();
        write(&root.join("home/Library/Fonts").join(FONT), "");
        let setup = Setup::in_home(&root.join("home"));
        fs::create_dir_all(root.join("home")).unwrap();
        Machine {
            server: root.join("server"),
            github: root.join("github"),
            root,
            setup,
        }
    }

    /// A machine with nothing but Homebrew, which can get the real chezmoi. None if there is none.
    pub fn blank() -> Option<Self> {
        let machine = Machine::new();
        if !machine.use_chezmoi() {
            return None;
        }
        fs::remove_dir_all(machine.root.join("homebrew")).unwrap();
        fs::remove_dir_all(machine.home("Library")).unwrap();
        fs::create_dir(machine.root.join("cellar")).unwrap();
        for tool in ["chezmoi", "herdr"] {
            let (from, to) = (machine.root.join("bin"), machine.root.join("cellar"));
            fs::rename(from.join(tool), to.join(tool)).unwrap();
        }
        fs::remove_file(machine.root.join("bin/heel")).unwrap();
        machine.offer_co_herdr(INSTALLER);
        Some(machine)
    }

    /// Takes Heel away, and has GitHub offer it with this installer.
    pub fn offer_co_herdr(&self, installer: &str) {
        let _ = fs::remove_file(self.root.join("bin/heel"));
        let folder = self.github.join("eozsahin1993/herdr-heel");
        let _ = fs::remove_dir_all(&folder);
        // Which of the two it links is up to the installer.
        for program in ["bin/coh", "bin/heel"] {
            write(&folder.join(program), "#!/bin/sh\n");
        }
        write(&folder.join("roles/coordinator.md"), "the role\n");
        write(&folder.join("install.sh"), installer);
        for file in ["bin/coh", "bin/heel", "install.sh"] {
            let mode = fs::Permissions::from_mode(0o755);
            fs::set_permissions(folder.join(file), mode).unwrap();
        }
        self.git(&folder, &["init", "-q", "-b", "main"]);
        self.git(&folder, &["add", "-A"]);
        self.git(&folder, &["commit", "-q", "-m", "x"]);
        // What a clone gets that doesn't ask for main
        self.git(&folder, &["checkout", "-q", "-b", "unmerged"]);
    }

    /// A Mac out of the box: no Homebrew, and no git but the one that opens a window.
    pub fn bare() -> Option<Self> {
        let machine = Machine::blank()?;
        fs::rename(machine.path("bin/brew"), machine.path("brew")).unwrap();
        fs::remove_file(machine.path("bin/git")).unwrap();
        Some(machine)
    }

    /// Makes an empty setup repo for this GitHub name, and gives its folder.
    pub fn github_repo(&self, name: &str) -> PathBuf {
        let folder = self.github.join(name).join("one-terminal-live.git");
        fs::create_dir_all(&folder).unwrap();
        self.git(&folder, &["init", "-q", "--bare", "-b", "main"]);
        folder
    }

    /// From now on, both see the same GitHub.
    pub fn share_github(&mut self, other: &Machine) {
        self.github = other.github.clone();
    }

    /// A machine that is the same as the others: the setup is shared, and bat is one of its tools.
    pub fn synced() -> Self {
        let machine = Machine::new();
        machine.install("bat");
        machine.git(
            &machine.root,
            &["init", "-q", "--bare", "-b", "main", "server"],
        );
        machine.git(&machine.root, &["clone", "-q", "server", "other"]);
        let (theme, tools) = ("tokyo-night\n", "# my own\nbat # a better cat\n");
        write(&machine.other("theme"), theme);
        write(&machine.other("tools"), tools);
        machine.send_from_other();
        machine.connect();
        machine.git(&machine.setup.repo, &["fetch", "-q"]);
        let base = ["update-ref", "refs/one/base", "refs/remotes/origin/main"];
        machine.git(&machine.setup.repo, &base);
        write(&machine.setup.folder.join("theme"), theme);
        write(&machine.setup.folder.join("tools"), tools);
        machine
    }

    /// Another machine that syncs with the same server, and has nothing of the setup yet.
    pub fn next(&self) -> Self {
        let mut machine = Machine::new();
        machine.install("bat");
        machine.server = self.server.clone();
        machine.share_github(self);
        machine.connect();
        machine
    }

    /// What `one init` will do.
    fn connect(&self) {
        let repo = self.setup.repo.to_str().unwrap();
        self.git(&self.root, &["init", "-q", "--bare", "-b", "main", repo]);
        let server = self.server.to_str().unwrap();
        self.git(&self.setup.repo, &["remote", "add", "origin", server]);
    }

    /// Gives it the real chezmoi. See `use_tool`.
    pub fn use_chezmoi(&self) -> bool {
        self.use_tool("chezmoi")
    }

    /// Gives it the real one of a tool, if there is one: for chezmoi the program in
    /// ONE_TEST_CHEZMOI, or on the PATH. False if there is none, and then says so.
    pub fn use_tool(&self, name: &str) -> bool {
        let path = std::env::var_os("PATH").unwrap();
        let variable = format!("ONE_TEST_{}", name.to_uppercase());
        let named = std::env::var_os(&variable).map(PathBuf::from);
        let on_path = || {
            std::env::split_paths(&path)
                .map(|folder| folder.join(name))
                .find(|tool| tool.is_file())
        };
        let Some(tool) = named.or_else(on_path) else {
            assert!(
                std::env::var_os("ONE_TEST_NEEDS_TOOLS").is_none(),
                "no {name}"
            );
            // Not `eprintln!`: the output of tests that pass isn't shown.
            let _ = std::io::stderr().write_all(
                format!("SKIPPED a test: no {name}. Run ./check.sh, or set {variable}\n")
                    .as_bytes(),
            );
            return false;
        };
        assert!(tool.is_file(), "{}", tool.display());
        let link = self.root.join("bin").join(name);
        let _ = fs::remove_file(&link);
        symlink(tool, link).unwrap();
        true
    }

    /// A program that is only on this machine.
    pub fn program(&self, name: &str, script: &str) {
        let file = self.root.join("bin").join(name);
        let _ = fs::remove_file(&file);
        write(&file, &format!("#!/bin/sh\n{script}\n"));
        fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
    }

    /// A file in the setup's folder, as another machine has it in its repo.
    pub fn other(&self, name: &str) -> PathBuf {
        self.root.join("other/dot_config/one").join(name)
    }

    /// Sends what was changed in `other`.
    pub fn send_from_other(&self) {
        let folder = self.root.join("other");
        self.git(&folder, &["add", "-A"]);
        self.git(&folder, &["commit", "-q", "-m", "a change"]);
        self.git(&folder, &["push", "-q", "-u", "origin", "HEAD"]);
    }

    /// The server's repo.
    pub fn server(&self) -> PathBuf {
        self.server.clone()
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
        let folder = &self.setup.repo;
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

    /// Puts the settings that come with `one` in place, as `one init` will for someone who stays with
    /// Apple's Terminal.
    pub fn with_defaults(self) -> Self {
        for file in OURS {
            write(&self.home(file.path), file.text);
        }
        let missing = STARTS
            .iter()
            .filter(|start| start.needs.is_none() && start.is_for(Editor::chosen(None)))
            .filter(|start| start.file.path != one_terminal::core::TERMINAL.path)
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

    /// Runs `one` in a terminal, with someone who types these answers. What it shows, and its code.
    pub fn typed(&self, args: &[&str], answers: &str) -> (String, i32) {
        self.typed_with(args, answers, &[])
    }

    /// The same, with these folders in the environment.
    pub fn typed_with(
        &self,
        args: &[&str],
        answers: &str,
        folders: &[(&str, &Path)],
    ) -> (String, i32) {
        let mut one = self.in_terminal_with(args, folders);
        let mut shown = Vec::new();
        for answer in answers.lines() {
            if !wait_for_question(&mut one, &mut shown) {
                break;
            }
            let stdin = one.stdin.as_mut().unwrap();
            stdin.write_all(format!("{answer}\n").as_bytes()).unwrap();
        }
        let (rest, code) = ended(one);
        (
            String::from_utf8(shown).unwrap().replace('\r', "") + &rest,
            code,
        )
    }

    /// The same, still running.
    pub fn in_terminal(&self, args: &[&str]) -> Child {
        self.in_terminal_with(args, &[])
    }

    fn in_terminal_with(&self, args: &[&str], folders: &[(&str, &Path)]) -> Child {
        let mut script = Command::new("/usr/bin/script");
        script
            .args(["-q", "/dev/null", env!("CARGO_BIN_EXE_one")])
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped());
        self.clean(&mut script)
            .envs(folders.iter().copied())
            .spawn()
            .unwrap()
    }

    /// Runs a line in a plain shell in a terminal, which knows `one`. Still running.
    pub fn line_in_terminal(&self, line: &str) -> Child {
        let one = Path::new(env!("CARGO_BIN_EXE_one")).parent().unwrap();
        let line = format!("PATH=\"$PATH:{}\"; {line}", one.display());
        let mut script = Command::new("/usr/bin/script");
        script
            .args(["-q", "/dev/null", "/bin/sh", "-c", &line])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped());
        self.clean(&mut script)
            .env("TERM", "xterm-256color")
            .spawn()
            .unwrap()
    }

    /// Runs a line in an interactive zsh in a terminal, with `one` on its PATH. Still running.
    pub fn zsh_in_terminal(&self, line: &str) -> Child {
        let link = self.root.join("bin/one");
        let _ = symlink(env!("CARGO_BIN_EXE_one"), link);
        let mut script = Command::new("/usr/bin/script");
        script
            .args(["-q", "/dev/null", "zsh", "-i", "-c", line])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped());
        self.clean(&mut script)
            .env("TERM", "xterm-256color")
            .spawn()
            .unwrap()
    }

    /// Runs a line in a plain shell on this machine.
    pub fn shell(&self, line: &str) -> Output {
        let mut shell = Command::new("/bin/sh");
        self.clean(shell.args(["-c", line])).output().unwrap()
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
        let github = format!("url.{}/.insteadOf", self.github.display());
        command
            .env_clear()
            .env(
                "PATH",
                format!(
                    "{}:/usr/bin:/bin:/usr/sbin:/sbin",
                    self.root.join("bin").display()
                ),
            )
            .env("ROOT", &self.root)
            .env("HOME", self.root.join("home"))
            .env("HOMEBREW_PREFIX", self.root.join("homebrew"))
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_COUNT", "2")
            .env("GIT_CONFIG_KEY_0", &github)
            .env("GIT_CONFIG_VALUE_0", "https://github.com/")
            .env("GIT_CONFIG_KEY_1", &github)
            .env("GIT_CONFIG_VALUE_1", "git@github.com:")
            .env("GIT_AUTHOR_NAME", "Test")
            .env("GIT_AUTHOR_EMAIL", "test@example.com")
            .env("GIT_COMMITTER_NAME", "Test")
            .env("GIT_COMMITTER_EMAIL", "test@example.com")
    }
}

/// The program for a stand-in, the same one for all machines: macOS looks at each new program
/// before it first runs, which takes longer than all it does. It finds its machine by ROOT.
pub fn stand_in(name: &str, script: &str) -> PathBuf {
    let text = format!("#!/bin/sh\necho \"{name} $*\" >>\"$ROOT/calls\"\n{script}\n");
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("stand-ins");
    let file = folder.join(name);
    if fs::read_to_string(&file).ok().as_ref() != Some(&text) {
        // Other tests may run it right now, or write it too.
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        let count = COUNT.fetch_add(1, Ordering::Relaxed);
        let new = folder.join(format!("{name}-{}-{count}", std::process::id()));
        write(&new, &text);
        fs::set_permissions(&new, fs::Permissions::from_mode(0o755)).unwrap();
        fs::rename(&new, &file).unwrap();
    }
    file
}

impl Drop for Machine {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

/// Reads until `one` asks something. False if it ends without that.
pub fn wait_for_question(one: &mut Child, shown: &mut Vec<u8>) -> bool {
    wait_for_one_of(one, &["[y/n] ", "[y/n/a] "], shown)
}

/// Reads until `one` shows this. False if it ends without that.
pub fn wait_for(one: &mut Child, text: &str, shown: &mut Vec<u8>) -> bool {
    wait_for_one_of(one, &[text], shown)
}

fn wait_for_one_of(one: &mut Child, ends: &[&str], shown: &mut Vec<u8>) -> bool {
    let start = shown.len();
    let mut byte = [0];
    while !ends
        .iter()
        .any(|end| shown[start..].ends_with(end.as_bytes()))
    {
        if one.stdout.as_mut().unwrap().read(&mut byte).unwrap() == 0 {
            return false;
        }
        shown.push(byte[0]);
    }
    true
}

/// Waits for one that runs in a terminal. No more answers: a question then fails.
pub fn ended(mut one: Child) -> (String, i32) {
    let mut shown = Vec::new();
    if wait_for_question(&mut one, &mut shown) {
        drop(one.stdin.take());
    }
    one.stdout
        .as_mut()
        .unwrap()
        .read_to_end(&mut shown)
        .unwrap();
    let code = one.wait().unwrap().code().unwrap();
    (String::from_utf8(shown).unwrap().replace('\r', ""), code)
}

/// Writes a file, and the folders it is in.
pub fn write(file: &Path, text: &str) {
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, text).unwrap();
}

/// What it printed, if all went well.
pub fn said(output: Output) -> String {
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout).unwrap()
}

/// What it complained about.
pub fn complaint(output: Output) -> String {
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    String::from_utf8(output.stderr).unwrap()
}

/// `plutil`, which only reads and writes the files it is given.
pub fn plutil(args: &[&str]) -> String {
    let output = Command::new("plutil").args(args).output().unwrap();
    assert!(output.status.success(), "plutil {args:?}: {output:?}");
    String::from_utf8(output.stdout).unwrap().trim().to_string()
}

/// What is under this key in Terminal's settings.
pub fn terminal(machine: &Machine, key: &str) -> String {
    let file = machine.path("terminal.plist");
    plutil(&["-extract", key, "raw", file.to_str().unwrap()])
}
