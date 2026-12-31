//! `one init` on pretend machines, with stand-ins for Homebrew, Terminal, herdr and GitHub, and the
//! real chezmoi. Above all: nothing that someone has is lost, wherever it stops.

mod common;

use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use common::{INSTALLER, INSTALLER_BEFORE, Machine, ended, stand_in, wait_for_question, write};
use one_terminal::core::Editor;
use one_terminal::core::defaults::{OURS, SKILL, STARTS, Start};

const SECTION: &str = "\
# >>> one-terminal: managed by `one`, don't edit by hand >>>
[[ ! -r ~/.config/one/shell.zsh ]] || source ~/.config/one/shell.zsh
# <<< one-terminal <<<
";
const ZSHRC: &str = "\
export ZSH=~/.oh-my-zsh
ZSH_THEME=robbyrussell
plugins=(git)
[[ ! -r $ZSH/oh-my-zsh.sh ]] || source $ZSH/oh-my-zsh.sh
export SOME_API_KEY=abc
[[ ! -x ~/no ]] || eval \"$(starship init zsh)\"
";

/// The files that `one` starts on a machine where nobody has picked another editor, or Ghostty.
fn started() -> impl Iterator<Item = &'static Start> {
    let editor = Editor::chosen(None);
    STARTS
        .iter()
        .filter(|start| start.is_for(editor) && start.needs.is_none())
}

/// Every file in the home folder, with its content. A link has where it leads.
fn all(machine: &Machine) -> BTreeMap<String, String> {
    let mut found = BTreeMap::new();
    let home = machine.home("");
    let mut folders = vec![home.clone()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            let name = path.strip_prefix(&home).unwrap().to_str().unwrap().into();
            if path.is_symlink() {
                found.insert(name, fs::read_link(&path).unwrap().display().to_string());
            } else if path.is_dir() {
                folders.push(path);
            } else {
                let text = fs::read(&path).unwrap();
                found.insert(name, String::from_utf8_lossy(&text).into_owned());
            }
        }
    }
    found
}

fn init(machine: &Machine, args: &[&str], answers: &str) -> String {
    let (shown, code) = run(machine, args, answers);
    assert_eq!(code, 0, "{shown}");
    shown
}

fn stopped(machine: &Machine, args: &[&str], answers: &str) -> String {
    let (shown, code) = run(machine, args, answers);
    assert_eq!(code, 1, "{shown}");
    shown
}

fn run(machine: &Machine, args: &[&str], answers: &str) -> (String, i32) {
    let args: Vec<&str> = ["init"].iter().chain(args).copied().collect();
    machine.typed(&args, answers)
}

fn read(machine: &Machine, file: &str) -> String {
    fs::read_to_string(machine.home(file)).unwrap_or_else(|error| panic!("{file}: {error}"))
}

/// Someone who has used their terminal for years.
fn lived_in() -> Option<Machine> {
    let machine = Machine::blank()?;
    for (file, text) in [
        (".zshrc", ZSHRC),
        (".oh-my-zsh/oh-my-zsh.sh", "PROMPT='mine> '\n"),
        (".config/nvim/init.vim", "\" mine\n"),
        (".config/nvim/lua/mine.lua", "-- mine\n"),
        (
            ".config/herdr/config.toml",
            "# mine\n[theme]\nname = \"nord\"\n\n[ui]\nsidebar_width = 40\n",
        ),
        (".config/starship.toml", "format = \"mine\"\n"),
        (".config/git/config", "[user]\n\tname = Me\n"),
        (".tmux.conf", "# mine\n"),
        (".claude/settings.json", "{\"mine\": true}\n"),
        (".claude/skills/other/SKILL.md", "mine\n"),
    ] {
        write(&machine.home(file), text);
    }
    Some(machine)
}

/// Nothing of `before` is gone: each file is as it was, or there is a copy of it.
fn nothing_lost(machine: &Machine, before: &BTreeMap<String, String>) {
    let after = all(machine);
    for (file, text) in before {
        let kept = || {
            after.iter().any(|(name, kept)| {
                name.starts_with(".local/state/one/kept/")
                    && name.ends_with(file.as_str())
                    && kept == text
            }) || after.get(&format!("{file}.before-one")) == Some(text)
        };
        assert!(after.get(file) == Some(text) || kept(), "{file} is lost");
    }
}

#[test]
fn a_new_machine() {
    let Some(machine) = Machine::blank() else {
        return;
    };
    let shown = init(&machine, &[], "y\ny\n");
    println!("{shown}");
    assert!(shown.contains("Nothing leaves this machine."), "{shown}");
    assert!(
        shown.contains("https://github.com/new?name=one-terminal-live&visibility=private"),
        "{shown}"
    );
    assert!(!machine.setup.repo.exists());
    for file in OURS
        .iter()
        .chain(SKILL)
        .chain(started().map(|start| &start.file))
    {
        // Its theme is written into it.
        assert!(
            read(&machine, file.path).starts_with(file.text.trim_end()),
            "{}",
            file.path
        );
    }
    assert!(read(&machine, ".config/herdr/config.toml").contains("name = \"tokyo-night\""));
    assert_eq!(read(&machine, ".zshrc"), SECTION);
    assert!(read(&machine, ".claude/settings.json").contains("hook"));
    assert!(!shown.contains("an older one is here"), "{shown}");
    let status = machine.status();
    assert!(
        status.contains("theme    tokyo-night\nterminal ghostty\ntools    all installed\n"),
        "{status}"
    );
    let calls = machine.calls();
    // All in one go, and Heel's gh with it. The rest waits.
    let installs: Vec<&String> = calls.iter().filter(|c| c.starts_with("brew ")).collect();
    assert_eq!(
        installs,
        [
            "brew install chezmoi herdr starship eza zoxide fzf bat fd ripgrep jq \
          font-jetbrains-mono-nerd-font neovim tree-sitter-cli ghostty gh"
        ]
    );
    assert!(
        shown.contains("  extras     gh, lazygit, btop, fastfetch, tmux. Each comes"),
        "{shown}"
    );
    assert!(
        status.contains("\nextras   lazygit, btop, fastfetch, tmux: once you type their name"),
        "{status}"
    );
    assert!(machine.home(".config/btop/btop.conf").exists());
    assert_eq!(machine.zsh("whence -w ll", true), "ll: function\n");

    // What Neovim makes by itself too, but nothing that was there before.
    let removes = |machine: &Machine| {
        let undo = read(machine, ".local/state/one/undo");
        let line = undo
            .lines()
            .find_map(|line| line.split_once("that file: rm -rf "));
        line.map(|(_, paths)| paths.to_string())
    };
    assert_eq!(
        removes(&machine).unwrap(),
        "~/.local/share/nvim ~/.local/state/nvim ~/.cache/nvim ~/.config/nvim/lazy-lock.json"
    );
    let other = Machine::blank().unwrap();
    write(&other.home(".local/state/nvim/undo/mine"), "");
    write(&other.home(".cache/nvim/mine"), "");
    init(&other, &[], "y\ny\n");
    assert_eq!(
        removes(&other).unwrap(),
        "~/.local/share/nvim ~/.config/nvim/lazy-lock.json"
    );

    // Again: Claude Code is there by now, and has no link to the skill yet.
    let before = all(&machine);
    let shown = init(&machine, &[], "n\n");
    assert!(
        shown.starts_with("this machine is set up already\n"),
        "{shown}"
    );
    assert_eq!(all(&machine), before);
    assert!(!machine.calls().iter().any(|call| call.starts_with("brew")));
    init(&machine, &[], "y\n");
    assert_eq!(read(&machine, ".claude/skills/one/SKILL.md"), SKILL[0].text);
    let before = all(&machine);
    init(&machine, &[], "");
    assert_eq!(all(&machine), before);
}

#[test]
fn what_is_there_stays() {
    let Some(machine) = lived_in() else { return };
    let before = all(&machine);
    let shown = init(&machine, &[], "y\ny\ny\n");
    println!("{shown}");
    assert!(
        shown.contains("herdr/config.toml (but its colors)"),
        "{shown}"
    );
    nothing_lost(&machine, &before);
    let after = all(&machine);
    let changed: Vec<&String> = before
        .iter()
        .filter(|(file, text)| after.get(*file) != Some(text))
        .map(|(file, _)| file)
        .collect();
    assert_eq!(
        changed,
        [
            ".claude/settings.json",
            ".config/herdr/config.toml",
            ".zshrc"
        ]
    );
    assert_eq!(after[".zshrc"], format!("{ZSHRC}\n{SECTION}"));
    assert!(after[".config/herdr/config.toml"].contains("sidebar_width = 40"));
    for file in [
        ".config/nvim/init.lua",
        ".config/tmux/tmux.conf",
        ".gitconfig",
    ] {
        assert!(!after.contains_key(file), "{file}");
    }
    assert!(
        shown.contains("~/.zshrc, line 6, starts starship"),
        "{shown}"
    );
    assert!(!shown.contains("abc"), "no value from ~/.zshrc: {shown}");
    let undo = &after[".local/state/one/undo"];
    println!("{undo}");
    for how in [
        "Take out the section",
        "rm ~/.config/btop/btop.conf",
        "brew uninstall chezmoi",
        "rm ~/.claude/skills/one",
    ] {
        assert!(undo.contains(how), "{how}: {undo}");
    }
    assert_eq!(machine.zsh("print -r - $PROMPT", true), "mine> \n");

    // The person's changes to what was started stay too.
    write(&machine.home(".config/btop/btop.conf"), "mine\n");
    let before = all(&machine);
    init(&machine, &[], "");
    assert_eq!(all(&machine), before);
}

#[test]
fn a_no_changes_nothing() {
    let Some(machine) = lived_in() else { return };
    let before = all(&machine);
    let repo = machine.github_repo("me");
    for args in [&[][..], &["me"]] {
        for answers in ["n\n", ""] {
            let (shown, code) = run(&machine, args, answers);
            assert_eq!(code, i32::from(answers.is_empty()), "{shown}");
            let mut after = all(&machine);
            after.remove(".local/state/one/lock");
            assert_eq!(after, before, "{args:?} {answers:?}");
        }
    }
    // Nor does a script.
    let output = machine.one(&["init"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        fs::read_dir(repo.join("refs/heads"))
            .unwrap()
            .next()
            .is_none()
    );
    assert!(!machine.calls().iter().any(|call| call.starts_with("brew")));

    // No Heel and no skill, but all else.
    let shown = init(&machine, &[], "y\nn\nn\n");
    assert!(shown.contains("Done."), "{shown}");
    assert!(!machine.home(".local/share/heel").exists());
    assert!(!machine.home(".claude/skills/one").exists());
    assert!(!machine.home(".claude/co-herdr").exists());
    assert!(!machine.home(".config/heel").exists());
    assert_eq!(
        read(&machine, ".claude/settings.json"),
        "{\"mine\": true}\n"
    );
    assert!(machine.status().contains("missing: heel"));
}

/// The first machine of someone with an empty repo, all set up and sent.
fn first() -> Option<Machine> {
    let machine = Machine::blank()?;
    machine.github_repo("me");
    let shown = init(&machine, &["me"], "y\ny\ny\n");
    println!("{shown}");
    assert!(shown.contains("To send to all your machines:"), "{shown}");
    // Something of the person's own in each of these: only that is shared.
    let herdr = machine.home(".config/herdr/config.toml");
    let text = fs::read_to_string(&herdr).unwrap();
    write(
        &herdr,
        &text.replace("sidebar_width = 32", "sidebar_width = 30"),
    );
    for (file, line) in [
        (".config/nvim/init.lua", "-- changed\n"),
        (".config/one/shell.zsh", "# changed\n"),
    ] {
        write(&machine.home(file), &(read(&machine, file) + line));
    }
    let (shown, code) = machine.typed(&["push"], "y\n");
    assert_eq!(code, 0, "{shown}");
    assert!(machine.status().ends_with("version  up to date\n"));
    Some(machine)
}

/// Another machine that comes to a setup with another editor gets that one, and nothing for LazyVim.
#[test]
fn a_new_machine_with_the_editor_of_the_others() {
    let Some(first) = Machine::blank() else {
        return;
    };
    first.github_repo("me");
    init(&first, &["me"], "y\ny\ny\n");
    let (shown, code) = first.typed(&["editor", "helix"], "");
    assert_eq!(code, 0, "{shown}");
    let (shown, code) = first.typed(&["push"], "y\ny\n");
    assert_eq!(code, 0, "{shown}");

    let mut second = Machine::blank().unwrap();
    second.share_github(&first);
    second.calls();
    let shown = init(&second, &["me"], "y\ny\ny\n");
    let installs = second.calls().join("\n");
    assert!(installs.contains(" helix"), "{installs}");
    assert!(!installs.contains("neovim"), "{installs}");
    assert!(!second.home(".config/nvim").exists());
    assert!(shown.contains("Helix        switched"), "{shown}");
    assert!(read(&second, ".config/helix/config.toml").contains("one-terminal"));
    let undo = read(&second, ".local/state/one/undo");
    for how in [
        "rm ~/.config/helix/config.toml\n",
        "rm ~/.config/helix/themes/one-terminal.toml\n",
    ] {
        assert!(undo.contains(how), "{undo}");
    }
    assert!(second.status().contains("tools    all installed\n"));
}

/// Vim reads `~/.vimrc` first, and then none of the others: ours would hide theirs.
#[test]
fn a_vimrc_in_another_place_is_not_hidden_by_ours() {
    let Some(first) = Machine::blank() else {
        return;
    };
    first.github_repo("me");
    init(&first, &["me"], "y\ny\ny\n");
    sync(&first, &["editor", "vim"]);
    sync(&first, &["push"]);
    let next = || {
        let mut machine = Machine::blank().unwrap();
        machine.share_github(&first);
        init(&machine, &["me"], "y\ny\ny\n");
        machine
    };
    let (second, changed) = (next(), next());
    assert!(read(&second, ".vimrc").contains("defaults/vim/theme.vim"));
    let own = read(&changed, ".vimrc") + "set hidden\n";
    write(&changed.home(".vimrc"), &own);

    fs::remove_file(first.home(".vimrc")).unwrap();
    write(&first.home(".vim/vimrc"), "set number\n");
    sync(&first, &["add", first.home(".vim/vimrc").to_str().unwrap()]);
    sync(&first, &["push"]);
    sync(&second, &["pull"]);
    sync(&changed, &["pull"]);
    for machine in [&second, &next()] {
        assert_eq!(read(machine, ".config/one/editor"), "vim\n");
        assert_eq!(read(machine, ".vim/vimrc"), "set number\n");
        assert!(!machine.home(".vimrc").exists());
    }
    assert_eq!(read(&changed, ".vimrc"), own);
}

#[test]
fn a_first_and_a_second_machine() {
    let Some(first) = first() else { return };
    let shell = read(&first, ".config/one/shell.zsh") + "alias mine=ls\n";
    write(&first.home(".config/one/shell.zsh"), &shell);
    write(&first.home(".config/one/theme"), "nord\n");
    write(
        &first.home(".config/one/tools"),
        "htop\nno-such-tool\nme/tap/thing\n",
    );
    let config = read(&first, ".config/git/config") + "[alias]\n\tx = y\n";
    write(&first.home(".config/git/config"), &config);
    first.typed(
        &["add", first.home(".config/git/config").to_str().unwrap()],
        "",
    );
    let (shown, code) = first.typed(&["push"], "y\n");
    assert_eq!(code, 0, "{shown}");
    first.calls();

    let mut second = lived_in().unwrap();
    second.share_github(&first);
    let before = all(&second);
    let shown = stopped(&second, &["me"], "y\ny\ny\n");
    println!("{shown}");
    assert!(shown.contains("+ alias mine=ls"), "{shown}");
    let stays = shown.split("  stay as is ").nth(1).unwrap();
    let stays = stays.split("\n\n").next().unwrap();
    assert!(!stays.contains("git/config"), "it is replaced: {stays}");
    let herdr = read(&second, ".config/herdr/config.toml");
    assert!(
        herdr.contains("sidebar_width = 30"),
        "the shared one: {herdr}"
    );
    assert!(shown.contains("this didn't work: no-such-tool"), "{shown}");
    nothing_lost(&second, &before);
    assert_eq!(read(&second, ".config/one/shell.zsh"), shell);
    assert_eq!(
        read(&second, ".config/git/config"),
        config,
        "the shared one wins, with a copy"
    );
    assert!(read(&second, ".config/herdr/config.toml").contains("name = \"nord\""));
    let calls = second.calls();
    for call in ["brew install htop", "brew install me/tap/thing"] {
        assert!(calls.iter().any(|had| had == call), "{calls:?}");
    }
    let status = second.status();
    assert!(
        status.contains("missing: no-such-tool") && status.ends_with("version  up to date\n"),
        "{status}"
    );

    // The other way around, and a machine that was set up alone before.
    let mut third = Machine::blank().unwrap();
    third.share_github(&first);
    init(&third, &[], "y\nn\n");
    write(
        &third.home(".config/one/shell.zsh"),
        &(read(&third, ".config/one/shell.zsh")
            .replace("# setopt share_history", "setopt share_history")),
    );
    let shown = stopped(
        &third,
        &["https://github.com/me/one-terminal-live"],
        "y\nn\n",
    );
    let merged = read(&third, ".config/one/shell.zsh");
    assert!(
        merged.contains("\nsetopt share_history") && merged.contains("alias mine=ls"),
        "{shown}{merged}"
    );
    assert!(read(&third, ".config/herdr/config.toml").contains("name = \"nord\""));
}

/// All with one call of Homebrew, and without the font that `one` starts with.
#[test]
fn a_second_machine_gets_only_the_font_that_is_chosen() {
    let Some(first) = first() else { return };
    write(&first.home(".config/one/font"), "hack\n");
    write(&first.home(".config/one/font-size"), "15\n");
    write(&first.home(".config/one/terminal-app"), "apple\n");
    assert_eq!(first.typed(&["push"], "y\n").1, 0);

    let mut second = Machine::blank().unwrap();
    second.share_github(&first);
    init(&second, &["me"], "y\ny\ny\n");
    let calls = second.calls();
    let fonts: Vec<&str> = calls
        .iter()
        .filter(|call| call.starts_with("brew"))
        .flat_map(|call| call.split(' '))
        .filter(|name| name.starts_with("font-"))
        .collect();
    assert_eq!(fonts, ["font-hack-nerd-font"], "{calls:?}");
    let status = second.status();
    assert!(
        status.contains("font     hack\nsize     15\nterminal apple\ntools    all installed\n"),
        "{status}"
    );
    let profile = common::terminal(&second, "Default Window Settings");
    assert_eq!(profile, "One Tokyo Night + Hack 15");
}

#[test]
fn a_no_to_sending() {
    let Some(machine) = Machine::blank() else {
        return;
    };
    machine.github_repo("me");
    let shown = init(&machine, &["me"], "y\nn\nn\n");
    assert!(shown.contains("To send it later: one push"), "{shown}");
    assert!(machine.status().ends_with("never sent: one push\n"));
    // Again, without the name.
    let shown = init(&machine, &[], "n\ny\n");
    assert!(shown.contains("sent\n"), "{shown}");
    let shown = stopped(&machine, &["other"], "");
    assert!(
        shown.contains("syncs with https://github.com/me/one-terminal-live.git already"),
        "{shown}"
    );
    init(&machine, &["--ssh", "me"], "n\n");
}

#[test]
fn only_an_empty_repo_or_a_setup() {
    let Some(machine) = Machine::blank() else {
        return;
    };
    let before = all(&machine);
    let same = |shown: &str| {
        let mut after = all(&machine);
        after.remove(".local/state/one/lock");
        assert_eq!(after, before, "{shown}");
    };
    // None there, or no login: GitHub says the same to both.
    let shown = stopped(&machine, &["nobody"], "");
    assert!(
        shown.contains("gh auth login") && shown.contains("visibility=private"),
        "{shown}"
    );
    same(&shown);

    let repo = machine.github_repo("me");
    let work = machine.path("work");
    machine.git(
        &machine.path(""),
        &["clone", "-q", repo.to_str().unwrap(), "work"],
    );
    write(&work.join("README.md"), "# one-terminal-live\n");
    machine.git(&work, &["add", "-A"]);
    machine.git(&work, &["commit", "-q", "-m", "x"]);
    machine.git(&work, &["push", "-q", "origin", "HEAD:other"]);
    let shown = stopped(&machine, &["me"], "");
    assert!(shown.contains("no branch \"main\""), "{shown}");
    machine.git(&work, &["push", "-q", "origin", "HEAD:main"]);
    let shown = stopped(&machine, &["me"], "");
    assert!(shown.contains("isn't a setup"), "{shown}");
    same(&shown);

    // Someone's chezmoi repo, which could run programs.
    write(&work.join("dot_config/one/theme"), "nord\n");
    write(&work.join("run_once_x.sh"), "touch ~/ran\n");
    machine.git(&work, &["add", "-A"]);
    machine.git(&work, &["commit", "-q", "-m", "x"]);
    machine.git(&work, &["push", "-q", "origin", "HEAD:main"]);
    let shown = stopped(&machine, &["me"], "");
    assert!(shown.contains("run_once_x.sh"), "{shown}");
    same(&shown);

    // A public one: this address shows everything to everyone.
    let shown = stopped(&machine, &["git://127.0.0.1/x"], "");
    assert!(shown.contains("this repo is public"), "{shown}");
    same(&shown);
}

#[test]
fn no_network() {
    let Some(machine) = lived_in() else { return };
    let before = all(&machine);
    write(&machine.path("no-network"), "");
    let shown = stopped(&machine, &[], "y\nn\ny\n");
    println!("{shown}");
    assert!(shown.contains("this didn't work: chezmoi"), "{shown}");
    nothing_lost(&machine, &before);
    assert!(read(&machine, ".zshrc").contains(SECTION));
    machine.zsh("true", true);
    fs::remove_file(machine.path("no-network")).unwrap();
    let shown = init(&machine, &[], "y\nn\n");
    assert!(shown.contains("Done."), "{shown}");
    assert!(machine.status().contains("missing: heel  "));
}

#[test]
fn no_network_for_a_second_machine() {
    let Some(first) = first() else { return };
    let mut second = lived_in().unwrap();
    second.share_github(&first);
    let before = all(&second);
    write(&second.path("no-network"), "");
    let shown = stopped(&second, &["me"], "y\nn\nn\n");
    assert!(shown.contains("chezmoi couldn't be installed"), "{shown}");
    let mut after = all(&second);
    after.remove(".local/state/one/lock");
    assert_eq!(after, before);
    fs::remove_file(second.path("no-network")).unwrap();
    init(&second, &["me"], "y\nn\nn\n");
    assert!(second.status().ends_with("version  up to date\n"));
}

#[test]
fn stopped_anywhere_it_goes_on() {
    let Some(first) = first() else { return };
    write(&first.home(".config/one/theme"), "nord\n");
    write(&first.home(".config/one/tools"), "htop\n");
    let (shown, code) = first.typed(&["push"], "y\n");
    assert_eq!(code, 0, "{shown}");
    // A stand-in stops `one` itself, as hard as it goes, when it calls it for the nth time.
    let stop = |program: &str, nth: usize| {
        let mut second = lived_in().unwrap();
        second.share_github(&first);
        let before = all(&second);
        let place = ["bin", "cellar"].map(|folder| second.path(folder).join(program));
        let file = place.iter().find(|file| file.exists()).unwrap();
        let real = second.path("real").join(program);
        fs::create_dir_all(real.parent().unwrap()).unwrap();
        fs::rename(file, &real).unwrap();
        let killer = format!(
            "echo x >>\"$ROOT/count\"\n\
             [ ! -e \"$ROOT/armed\" ] || [ $(wc -l <\"$ROOT/count\") -ne $(cat \"$ROOT/armed\") ] || kill -9 $PPID\n\
             exec \"$ROOT/real/{program}\" \"$@\""
        );
        symlink(stand_in(&format!("{program}-killer"), &killer), file).unwrap();
        write(&second.path("armed"), &nth.to_string());
        let (shown, code) = run(&second, &["me"], "y\ny\ny\n");
        fs::remove_file(second.path("armed")).unwrap();
        nothing_lost(&second, &before);
        // By then it may or may not have the repo. The same command goes on either way.
        let (again, ended) = run(&second, &["me"], "y\ny\ny\n");
        assert_eq!(ended, 0, "{program} {nth}:\n{shown}\n{again}");
        nothing_lost(&second, &before);
        let status = second.status();
        assert!(
            status.contains("theme    nord\nterminal ghostty\ntools    all installed"),
            "{program} {nth}: {status}"
        );
        assert!(
            status.ends_with("version  up to date\n"),
            "{program} {nth}: {status}"
        );
        assert_eq!(
            read(&second, ".zshrc").matches(">>> one-terminal").count(),
            1
        );
        // However it was stopped, all that is new can be undone, and Heel is whole.
        let undo = read(&second, ".local/state/one/undo");
        for how in [
            "rm ~/.config/btop/btop.conf\n",
            "rm ~/.config/fastfetch/config.jsonc\n",
            "rm ~/.config/heel/settings.md\n",
            "rm ~/.claude/skills/one\n",
            "neovim",
            "htop",
            "Take out the section",
            "rm -rf '",
        ] {
            assert!(undo.contains(how), "{program} {nth}, {how}: {undo}");
        }
        let hook = read(&second, ".claude/settings.json");
        assert!(hook.contains("hook"), "{program} {nth}");
        assert!(
            read(&second, ".config/herdr/config.toml").contains("name = \"nord\""),
            "{program} {nth}"
        );
        code != 0
    };
    // Git is called for each step of the setup: at each call of it, until there are no more.
    let others = [
        ("brew", 2),
        ("chezmoi", 3),
        ("herdr", 3),
        ("defaults", 3),
        ("osascript", 1),
    ];
    let others: Vec<(&str, usize)> = others
        .into_iter()
        .flat_map(|(program, times)| (1..=times).map(move |nth| (program, nth)))
        .collect();
    // Another test may run beside this one.
    let threads = std::env::var("RUST_TEST_THREADS").ok();
    let threads = threads.and_then(|number| number.parse::<usize>().ok());
    let workers = threads.map_or(8, |number| (number - 1).max(1));
    let (next, next_git) = (AtomicUsize::new(0), AtomicUsize::new(1));
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                while let Some((program, nth)) = others.get(next.fetch_add(1, Ordering::Relaxed)) {
                    stop(program, *nth);
                }
                while stop("git", next_git.fetch_add(1, Ordering::Relaxed)) {}
            });
        }
    });
}

/// The git of an `one` that was killed goes on for a while.
#[test]
fn something_still_writes_where_the_last_one_was_killed() {
    let Some(first) = first() else { return };
    let mut second = Machine::blank().unwrap();
    second.share_github(&first);
    let new = second.home(".local/share/one/setup.new");
    fs::create_dir_all(&new).unwrap();
    write(&second.path("writes"), "");
    let mut git = Command::new("/bin/sh")
        .args([
            "-c",
            "n=0; while [ -e \"$0\" ] && [ $n -lt 3000000 ]; do n=$((n+1)); : >$((n % 300)); done",
        ])
        .arg(second.path("writes"))
        .current_dir(&new)
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    while !new.join("200").exists() {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let done = second.typed(&["init", "me"], "y\ny\ny\n");
    fs::remove_file(second.path("writes")).unwrap();
    git.wait().unwrap();
    assert_eq!(done.1, 0, "{}", done.0);
    assert!(second.status().ends_with("version  up to date\n"));
    // What was left of it goes the next time.
    init(&second, &[], "n\n");
    let names = fs::read_dir(second.home(".local/share/one")).unwrap();
    let names = names.map(|entry| entry.unwrap().file_name().into_string().unwrap());
    assert!(names.into_iter().all(|name| !name.starts_with("setup.new")));
}

#[test]
fn what_failed_is_done_the_next_time() {
    let Some(machine) = Machine::blank() else {
        return;
    };
    // The installer has put the program there, and herdr's hook fails. So does Terminal.
    let herdr = machine.path("cellar/herdr");
    let real = machine.path("herdr-that-works");
    fs::rename(&herdr, &real).unwrap();
    let script = "[ \"$1\" != integration ] || exit 1\nexec \"$ROOT/herdr-that-works\" \"$@\"";
    symlink(stand_in("herdr-no-hook", script), &herdr).unwrap();
    let defaults = machine.path("bin/defaults");
    fs::rename(&defaults, machine.path("defaults")).unwrap();
    machine.program("defaults", "exit 1");
    let shown = stopped(&machine, &[], "a\ny\n");
    assert!(
        shown.contains("this didn't work: heel, the theme in every app"),
        "{shown}"
    );

    fs::rename(machine.path("defaults"), &defaults).unwrap();
    let herdr = machine.path("homebrew/bin/herdr");
    fs::remove_file(&herdr).unwrap();
    fs::rename(&real, &herdr).unwrap();
    let shown = init(&machine, &[], "y\ny\ny\n");
    assert!(shown.contains("Heel is installed"), "{shown}");
    assert!(shown.contains("a new profile, One Tokyo Night"), "{shown}");
    assert!(read(&machine, ".claude/settings.json").contains("hook"));
    let undo = read(&machine, ".local/state/one/undo");
    assert!(undo.contains("defaults write com.apple.Terminal"), "{undo}");
    assert!(init(&machine, &[], "").starts_with("this machine is set up already"));
}

#[test]
fn a_zshrc_of_someone_else() {
    for dotfiles in ["link", "chezmoi", "read only", "twin", "broken marks"] {
        let machine = Machine::new();
        let zshrc = machine.home(".zshrc");
        write(&zshrc, "mine\n");
        match dotfiles {
            "link" => {
                fs::rename(&zshrc, machine.home("dotfiles")).unwrap();
                symlink(machine.home("dotfiles"), &zshrc).unwrap();
            }
            "twin" => fs::hard_link(&zshrc, machine.home("dotfiles")).unwrap(),
            "chezmoi" => machine.program("chezmoi", "[ \"$2\" = source-path ]"),
            "read only" => fs::set_permissions(&zshrc, fs::Permissions::from_mode(0o444)).unwrap(),
            _ => write(&zshrc, "# >>> one-terminal\nmine\n"),
        }
        let text = read(&machine, ".zshrc");
        let shown = init(&machine, &[], "y\n");
        assert!(
            shown.contains("~/.zshrc is left alone"),
            "{dotfiles}: {shown}"
        );
        assert!(shown.contains(SECTION), "{shown}");
        assert_eq!(read(&machine, ".zshrc"), text, "{dotfiles}");
        assert_eq!(zshrc.is_symlink(), dotfiles == "link");
    }
}

#[test]
fn the_bash_model_stays() {
    let machine = Machine::new();
    write(
        &machine.home(".zshrc"),
        "source \"/x/one-terminal/shell/one.zsh\"  # one-terminal\n",
    );
    let before = all(&machine);
    let shown = stopped(&machine, &[], "");
    assert!(shown.contains("first version of one-terminal"), "{shown}");
    assert_eq!(all(&machine), before);
}

/// Terminal opens it for the theme, be it the one of `one` or a shared one.
#[test]
fn the_window_that_opens_is_set_up_already() {
    let Some(first) = first() else { return };
    for args in [&[][..], &["me"]] {
        let mut machine = Machine::blank().unwrap();
        machine.share_github(&first);
        let open = machine.path("bin/open");
        fs::rename(&open, machine.path("open")).unwrap();
        // The prompt that a shell has which starts right then
        let look = "zsh -ic 'print -r -- $STARSHIP_CONFIG' >\"$ROOT/window\" 2>&1\n\
                    exec \"$ROOT/open\" \"$@\"";
        machine.program("open", look);
        let args: Vec<&str> = ["init"].iter().chain(args).copied().collect();
        let inside = [("TERM_PROGRAM", Path::new("Apple_Terminal"))];
        let (shown, code) = machine.typed_with(&args, "y\ny\n", &inside);
        assert_eq!(code, 0, "{shown}");
        let prompt = machine.home(".local/share/one/defaults/starship.toml");
        assert_eq!(
            fs::read_to_string(machine.path("window")).unwrap(),
            format!("{}\n", prompt.display()),
            "{args:?}"
        );
    }
}

#[test]
fn a_mac_with_nothing_on_it() {
    let Some(first) = Machine::blank() else {
        return;
    };
    first.github_repo("me");
    init(&first, &["me"], "y\ny\ny\n");
    let mut machine = Machine::bare().unwrap();
    machine.share_github(&first);
    // Homebrew's, the one of its installer, all of init, Heel.
    let shown = init(&machine, &["me"], "y\ny\ny\ny\n");
    assert!(shown.contains("asks for your Mac's password"), "{shown}");
    assert!(shown.contains("Homebrew's own question"), "{shown}");
    assert!(shown.contains("skip Homebrew's next steps"), "{shown}");
    assert!(
        shown.contains(
            "Done. Go on in Ghostty, which has it all.\nTo open Ghostty: open -a Ghostty"
        ),
        "{shown}"
    );
    assert!(machine.path("homebrew/opt/chezmoi").exists());
    assert!(machine.home(".local/share/heel/bin/heel").exists());
    assert!(read(&machine, ".local/state/one/undo").contains("uninstall-homebrew"));
    assert!(machine.status().ends_with("version  up to date\n"));
    let shown = init(&machine, &[], "n\n");
    assert!(shown.contains("set up already"), "{shown}");
}

#[test]
fn a_no_to_homebrew_and_git() {
    let Some(machine) = Machine::bare() else {
        return;
    };
    // Not Homebrew, not git, but the rest.
    let shown = init(&machine, &["me"], "n\nn\ny\n");
    assert!(
        shown.contains("Your setup repo has to wait, as git isn't here"),
        "{shown}"
    );
    assert!(
        shown.contains("Done, but for what isn't installed: chezmoi, "),
        "{shown}"
    );
    assert!(shown.contains(", heel"), "{shown}");
    assert!(read(&machine, ".zshrc").contains("one-terminal"));
    assert!(machine.home(".config/one/shell.zsh").exists());
    assert!(
        !machine.home(".config/heel").exists(),
        "its installer would trip over it"
    );
    assert!(!machine.setup.repo.exists());
    // A shell with that has nothing to complain about.
    let zsh = machine.zsh("exit", false);
    assert!(zsh.is_empty(), "{zsh}");

    // git alone, by its own window. Then all, once the person has changed their mind.
    machine.github_repo("me");
    let shown = init(&machine, &["me"], "n\ny\ny\n");
    assert!(
        shown.contains("has to wait, as chezmoi isn't here"),
        "{shown}"
    );
    let shown = init(&machine, &["me"], "y\ny\ny\ny\ny\n");
    assert!(shown.contains("sent"), "{shown}");
    assert!(
        machine.home(".local/share/heel/bin/heel").exists(),
        "{shown}"
    );
    assert!(machine.home(".config/heel/settings.md").exists());
    assert!(read(&machine, ".config/herdr/config.toml").contains("tokyo-night"));
}

#[test]
fn homebrews_installer_isnt_run_unasked_or_as_root() {
    let Some(machine) = Machine::bare() else {
        return;
    };
    let nothing = |shown: &str| {
        assert!(!machine.path("homebrew").exists(), "{shown}");
        assert!(
            !machine.setup.folder.exists() && !machine.home(".zshrc").exists(),
            "{shown}"
        );
    };
    // No terminal: a script, or an agent.
    let output = machine.one(&["init"]);
    let said = String::from_utf8(output.stderr).unwrap();
    assert!(
        !output.status.success() && said.contains("nobody is here to answer"),
        "{said}"
    );
    nothing(&said);
    // It stops, or can't be had.
    let shown = stopped(&machine, &[], "y\nn\n");
    assert!(shown.contains("didn't get to its end"), "{shown}");
    nothing(&shown);
    write(&machine.path("no-network"), "");
    let shown = stopped(&machine, &[], "y\n");
    assert!(
        shown.contains("couldn't get Homebrew's installer"),
        "{shown}"
    );
    nothing(&shown);
    // Its installer takes no Intel Macs any more.
    let answer = |program: &str, text: &str| {
        let _ = fs::remove_file(machine.path("bin").join(program));
        // Under a name of its own: the other machines share theirs.
        let other = stand_in(&format!("other-{program}"), text);
        symlink(other, machine.path("bin").join(program)).unwrap();
    };
    answer("uname", "echo x86_64");
    let shown = init(&machine, &[], "n\nn\n");
    assert!(
        shown.contains("only takes Macs with Apple's chips"),
        "{shown}"
    );
    nothing(&shown);
    answer("id", "echo 0");
    let _ = fs::remove_dir_all(machine.home(".local"));
    let shown = stopped(&machine, &[], "");
    assert!(shown.contains("without sudo"), "{shown}");
    let theme = machine.one(&["theme", "nord"]);
    assert!(!theme.status.success());
    nothing(&shown);
    assert!(!machine.home(".local").exists(), "it would belong to root");
}

#[test]
fn git_that_is_gone_is_said_in_plain_words() {
    let Some(machine) = Machine::blank() else {
        return;
    };
    machine.github_repo("me");
    init(&machine, &["me"], "y\ny\ny\n");
    fs::remove_file(machine.path("bin/git")).unwrap();
    for command in ["status", "diff", "pull", "push"] {
        let output = machine.one(&[command]);
        let said = String::from_utf8(output.stderr).unwrap();
        assert!(
            said.starts_with("one: git isn't here. "),
            "{command}: {said}"
        );
    }
    // No, and then yes in the same way as on a new Mac.
    assert!(stopped(&machine, &[], "n\n").contains("git isn't here"));
    let shown = init(&machine, &[], "y\ny\nn\n");
    assert!(!shown.contains("installs   git"), "{shown}");
    assert!(machine.status().ends_with("version  up to date\n"));
}

#[test]
fn other_things_are_in_the_way() {
    let Some(machine) = Machine::blank() else {
        return;
    };
    write(&machine.home(".local/share/heel/notes"), "mine\n");
    write(&machine.home(".claude/skills/one/SKILL.md"), "mine\n");
    write(&machine.home(".local/share/one/defaults/mine"), "mine\n");
    symlink("gone", machine.home(".tmux.conf")).unwrap();
    let before = all(&machine);
    let shown = stopped(&machine, &[], "y\ny\n");
    assert!(shown.contains("this didn't work: heel"), "{shown}");
    nothing_lost(&machine, &before);
    assert!(!machine.home(".config/tmux/tmux.conf").exists());
}

#[test]
fn pull_installs_what_is_missing() {
    let Some(first) = first() else { return };
    let mut second = Machine::blank().unwrap();
    second.share_github(&first);
    init(&second, &["me"], "y\ny\ny\n");
    write(&first.home(".config/one/tools"), "htop\n");
    assert_eq!(first.typed(&["push"], "y\n").1, 0);

    let has = || Path::new(&second.path("homebrew/opt/htop")).exists();
    let (shown, code) = second.typed(&["pull"], "y\nn\n");
    assert!(
        code == 0 && shown.contains("not installed yet: htop") && !has(),
        "{shown}"
    );
    // For agents: one code for all of it.
    let show = String::from_utf8(second.one(&["pull", "--show"]).stdout).unwrap();
    assert!(
        show.contains("To install with Homebrew: htop") && !has(),
        "{show}"
    );
    let code = show.trim_end().rsplit(' ').next().unwrap();
    second.calls();
    assert!(!second.one(&["pull", "--yes", "x"]).status.success() && !has());
    assert!(second.one(&["pull", "--yes", code]).status.success() && has());
    assert_eq!(second.calls(), ["brew install htop"]);
    assert_eq!(second.typed(&["pull"], ""), ("up to date\n".to_string(), 0));

    // A name that would be an option goes nowhere.
    write(&second.home(".config/one/tools"), "--force\n");
    let (shown, code) = second.typed(&["pull"], "y\n");
    assert!(
        code == 1 && shown.contains("no tool with such a name"),
        "{shown}"
    );
    assert!(second.calls().is_empty());
}

#[test]
fn init_is_quick() {
    let machine = Machine::new();
    let start = Instant::now();
    init(&machine, &[], "y\n");
    println!("init without installing: {:?}", start.elapsed());
}

/// Someone whose Neovim and herdr are links into a dotfiles folder.
fn with_links() -> Option<Machine> {
    let machine = lived_in()?;
    fs::create_dir(machine.home("dots")).unwrap();
    for (place, dots) in [
        (".config/nvim", "dots/nvim"),
        (".config/herdr/config.toml", "dots/herdr.toml"),
    ] {
        fs::rename(machine.home(place), machine.home(dots)).unwrap();
        symlink(machine.home(dots), machine.home(place)).unwrap();
    }
    write(&machine.home("dots/nvim/.git/HEAD"), "x\n");
    write(&machine.home("dots/shared.lua"), "-- mine\n");
    symlink("../shared.lua", machine.home("dots/nvim/out.lua")).unwrap();
    symlink("init.vim", machine.home("dots/nvim/in.vim")).unwrap();
    Some(machine)
}

/// Only what is in `dots/`.
fn dots(machine: &Machine) -> BTreeMap<String, String> {
    let mut files = all(machine);
    files.retain(|file, _| file.starts_with("dots/"));
    files
}

#[test]
fn links_become_plain_files_after_a_yes() {
    let Some(first) = first() else { return };
    let mut machine = with_links().unwrap();
    machine.share_github(&first);
    let before = dots(&machine);
    // The setup, no Heel, no skill, the links, and all that then comes.
    let shown = init(&machine, &["me"], "y\nn\nn\ny\ny\n");
    assert!(
        shown.contains("~/.config/nvim leads to ~/dots/nvim"),
        "{shown}"
    );
    assert_eq!(dots(&machine), before, "what they lead to stays");
    let after = all(&machine);
    assert!(!machine.home(".config/nvim").is_symlink());
    assert!(!machine.home(".config/nvim/.git").exists());
    assert_eq!(after[".config/nvim/lua/mine.lua"], "-- mine\n");
    assert_eq!(after[".config/nvim/in.vim"], "init.vim");
    assert_eq!(read(&machine, ".config/nvim/out.lua"), "-- mine\n");
    assert!(
        after.contains_key(".config/nvim/init.lua"),
        "from the shared setup"
    );
    assert!(read(&machine, ".config/herdr/config.toml").contains("sidebar_width = 30"));
    let undo = &after[".local/state/one/undo"];
    assert!(undo.contains("rm -rf ~/.config/nvim && ln -s '"), "{undo}");
    let status = machine.status();
    assert!(
        status.contains("nvim/lua/mine.lua"),
        "it syncs now: {status}"
    );
}

#[test]
fn links_stay_after_a_no_or_come_first() {
    let Some(machine) = with_links() else { return };
    machine.github_repo("me");
    let before = all(&machine);
    let shown = init(&machine, &["me"], "y\nn\nn\nn\ny\n");
    assert!(machine.home(".config/nvim").is_symlink(), "{shown}");
    assert!(machine.home(".config/herdr/config.toml").is_symlink());
    assert_eq!(
        all(&machine)["dots/nvim/init.vim"],
        before["dots/nvim/init.vim"]
    );

    // On the first machine, they go along.
    let machine = with_links().unwrap();
    let server = machine.github_repo("me");
    init(&machine, &["me"], "y\nn\nn\ny\ny\n");
    let sent = Command::new("git")
        .arg("--git-dir")
        .arg(server)
        .args(["ls-tree", "-r", "--name-only", "main"])
        .output()
        .unwrap();
    let sent = String::from_utf8(sent.stdout).unwrap();
    assert!(sent.contains("dot_config/nvim/lua/mine.lua"), "{sent}");
    assert!(sent.contains("dot_config/herdr/config.toml"), "{sent}");
}

#[test]
fn a_link_that_was_being_replaced() {
    // Stopped after the link was moved away, and before the copy took its place. And before that.
    let machine = Machine::new();
    write(&machine.home(".config/nvim.one-copy/init.vim"), "mine\n");
    init(&machine, &[], "y\n");
    assert_eq!(read(&machine, ".config/nvim/init.vim"), "mine\n");
    write(&machine.home(".config/nvim.one-copy/init.vim"), "a copy\n");
    write(
        &machine.home(".config/nvim.one-copying/init.vim"),
        "half a copy\n",
    );
    init(&machine, &[], "n\n");
    assert_eq!(read(&machine, ".config/nvim/init.vim"), "mine\n");
    assert!(!all(&machine).keys().any(|file| file.contains(".one-cop")));
}

#[test]
fn a_copy_that_cant_be_made() {
    let Some(machine) = with_links() else { return };
    let folder = machine.home("dots/nvim/lua");
    let secret = machine.home("dots/nvim/lua/mine.lua");
    let mode = |path: &Path, mode| {
        fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
    };
    mode(&secret, 0o000);
    mode(&folder, 0o555);
    let shown = init(&machine, &[], "y\nn\nn\ny\n");
    assert!(shown.contains("~/.config/nvim stays a link"), "{shown}");
    assert!(machine.home(".config/nvim").is_symlink());
    // What is left of it is in nobody's way.
    init(&machine, &[], "n\nn\nn\n");
    assert!(!machine.home(".config/nvim.one-copying").exists());
    mode(&folder, 0o755);
    mode(&secret, 0o644);
}

#[test]
fn a_link_that_goes_while_it_asks_deletes_nothing() {
    let Some(first) = first() else { return };
    let mut second = with_links().unwrap();
    second.share_github(&first);
    init(&second, &["me"], "y\nn\nn\nn\ny\n");
    write(&first.home(".config/one/shell.zsh"), "alias new=ls\n");
    assert_eq!(first.typed(&["push"], "y\n").1, 0);
    let mut pull = second.in_terminal(&["pull"]);
    let mut shown = Vec::new();
    assert!(wait_for_question(&mut pull, &mut shown));
    fs::remove_file(second.home(".config/nvim")).unwrap();
    write(&second.home(".config/nvim/mine.lua"), "-- mine\n");
    pull.stdin.as_mut().unwrap().write_all(b"y\n").unwrap();
    assert_eq!(ended(pull).1, 0);
    let diff = String::from_utf8(second.one(&["diff"]).stdout).unwrap();
    assert!(!diff.contains("deleted"), "{diff}");
    let (shown, code) = second.typed(&["pull"], "y\n");
    assert_eq!(code, 0, "{shown}");
    assert!(
        read(&second, ".config/nvim/init.lua").contains("-- changed"),
        "{shown}"
    );
}

#[test]
fn a_second_machine_can_go_back_and_is_done() {
    let Some(first) = first() else { return };
    let mut second = lived_in().unwrap();
    second.share_github(&first);
    write(&second.home(".claude/settings.json"), "{}\n");
    let shown = init(&second, &["me"], "y\ny\ny\n");
    let undo = read(&second, ".local/state/one/undo");
    // Whoever put that copy back would lose what they have added since.
    for file in [".zshrc", ".claude/settings.json"] {
        let kept = format!("~/{file} as it was here is kept: ");
        assert!(shown.contains(&kept) && !undo.contains(&kept), "{undo}");
    }
    for how in [
        "Take out the section between the two lines with \"one-terminal\" in ~/.zshrc",
        "New: ~/.config/one/shell.zsh",
        "~/.config/herdr/config.toml as it was here is kept: ",
        "rm ~/.config/ghostty/themes/one-terminal",
    ] {
        assert!(undo.contains(how), "{how}: {undo}");
    }
    assert!(init(&second, &[], "").starts_with("this machine is set up already"));

    // Something is to do again, but nothing with colors.
    fs::remove_file(second.home(".config/btop/btop.conf")).unwrap();
    let shown = init(&second, &[], "n\n");
    assert!(shown.contains("~/.config/herdr/config.toml"), "{shown}");
    assert!(!shown.contains("but its colors"), "{shown}");
}

#[test]
fn herdrs_file_in_other_capitals_and_a_neovim_repo() {
    let Some(first) = first() else { return };
    let mut second = Machine::blank().unwrap();
    second.share_github(&first);
    write(&second.home(".config/herdr/Config.toml"), "# mine\n");
    write(&second.home(".config/nvim/.git/HEAD"), "x\n");
    write(&second.home(".config/nvim/init.lua"), "-- mine\n");
    init(&second, &["me"], "y\nn\nn\n");
    assert!(read(&second, ".config/herdr/Config.toml").contains("# mine\n"));
    assert_eq!(read(&second, ".config/nvim/init.lua"), "-- mine\n");
}

#[test]
fn a_start_that_was_stopped_right_after() {
    let machine = Machine::new();
    let btop = machine.home(".config/btop/btop.conf");
    write(&btop, "mine\n");
    write(&machine.setup.state.join("x"), "");
    fs::hard_link(&btop, machine.setup.state.join("start.new")).unwrap();
    init(&machine, &[], "y\n");
    assert_eq!(read(&machine, ".config/btop/btop.conf"), "mine\n");
}

#[test]
fn a_file_in_the_place_of_a_folder() {
    let machine = Machine::new();
    write(&machine.home(".config/btop"), "mine\n");
    let shown = stopped(&machine, &[], "y\n");
    assert!(
        shown.contains("this didn't work: ~/.config/btop/btop.conf"),
        "{shown}"
    );
    assert_eq!(read(&machine, ".zshrc"), SECTION);
    assert_eq!(read(&machine, ".config/btop"), "mine\n");
}

/// The files that stay ours until the person changes them.
fn owned() -> Vec<String> {
    let starts = started().map(|start| start.file.path.to_string());
    let mut all: Vec<String> = starts
        .filter(|path| !path.ends_with("one/theme") && !path.ends_with("one/terminal-app"))
        .collect();
    all.push(".config/nvim/lazy-lock.json".to_string());
    all
}

/// Has the machine be as an older version of `one` left it: each of these files had another text.
fn as_an_older_version(machine: &Machine) {
    let ours = ".local/share/one/defaults";
    // Neovim copies it at its first start.
    let lock = read(machine, &format!("{ours}/nvim/lazy-lock.json"));
    write(&machine.home(".config/nvim/lazy-lock.json"), &lock);
    for path in owned() {
        let noted = format!(".local/state/one/defaults/{path}");
        if path.ends_with("lazy-lock.json") {
            write(&machine.home(&noted), &lock);
        }
        for file in [&path, &noted] {
            write(
                &machine.home(file),
                &format!("# old\n{}", read(machine, file)),
            );
        }
    }
    write(&machine.home(&format!("{ours}/shell.zsh")), "# old\n");
}

/// The files in the setup repo.
fn sent(repo: &Path) -> Vec<String> {
    let sent = Command::new("git")
        .arg("--git-dir")
        .arg(repo)
        .args(["ls-tree", "-r", "--name-only", "main"])
        .output()
        .unwrap();
    let sent = String::from_utf8(sent.stdout).unwrap();
    sent.lines().map(String::from).collect()
}

#[test]
fn an_update_where_nothing_was_changed() {
    let Some(machine) = Machine::blank() else {
        return;
    };
    let repo = machine.github_repo("me");
    init(&machine, &["me"], "y\ny\ny\n");
    let choices = ["dot_config/one/terminal-app", "dot_config/one/theme"];
    assert_eq!(sent(&repo), choices, "nothing of ours");
    let new = all(&machine);
    as_an_older_version(&machine);
    let status = machine.status();
    assert!(
        status.contains("defaults from another version of `one`: one pull"),
        "{status}"
    );
    assert!(!status.contains("changed"), "{status}");

    let (shown, code) = machine.typed(&["pull"], "");
    assert_eq!(code, 0, "{shown}");
    assert!(
        shown.contains("updated, as you never changed them: "),
        "{shown}"
    );
    let after = all(&machine);
    for path in owned() {
        assert_eq!(
            after.get(&path).map(|text| text.contains("# old")),
            Some(false),
            "{path}"
        );
        if let Some(text) = new.get(&path) {
            assert_eq!(&after[&path], text, "{path}, with its theme");
        }
    }
    let (shown, _) = machine.typed(&["push"], "");
    assert!(shown.contains("nothing to send"), "{shown}");
    assert!(machine.status().ends_with("version  up to date\n"));

    // Without a repo, `one init` does it.
    let alone = Machine::new();
    init(&alone, &[], "y\n");
    as_an_older_version(&alone);
    let shown = init(&alone, &[], "y\nn\n");
    assert!(shown.contains("  updates    ~/"), "{shown}");
    assert!(!read(&alone, ".config/herdr/config.toml").contains("# old"));
    assert!(read(&alone, ".config/herdr/config.toml").contains("name = \"tokyo-night\""));
}

#[test]
fn an_update_where_one_file_was_changed() {
    let Some(first) = Machine::blank() else {
        return;
    };
    let repo = first.github_repo("me");
    init(&first, &["me"], "y\ny\ny\n");
    as_an_older_version(&first);
    let herdr = ".config/herdr/config.toml";
    let mine = read(&first, herdr).replace("sidebar_width = 32", "sidebar_width = 50");
    write(&first.home(herdr), &mine);
    let (shown, code) = first.typed(&["pull"], "");
    assert_eq!(code, 0, "{shown}");
    assert_eq!(read(&first, herdr), mine, "theirs stays");
    assert!(!read(&first, ".config/tmux/tmux.conf").contains("# old"));
    let (shown, code) = first.typed(&["push"], "y\n");
    assert_eq!(code, 0, "{shown}");
    assert_eq!(
        sent(&repo),
        [
            "dot_config/herdr/config.toml",
            "dot_config/one/terminal-app",
            "dot_config/one/theme"
        ]
    );

    // The others get that one, and have ours for all else. No copy of what nobody wrote is kept.
    let mut second = Machine::blank().unwrap();
    second.share_github(&first);
    init(&second, &[], "y\nn\n");
    let shown = init(&second, &["me"], "y\nn\n");
    assert!(
        read(&second, herdr).contains("sidebar_width = 50"),
        "{shown}"
    );
    assert!(!shown.contains("is kept: "), "{shown}");
    for path in owned()
        .iter()
        .filter(|path| !path.contains("herdr") && !path.contains("lock"))
    {
        assert_eq!(second.home(path).exists(), !path.contains("heel"), "{path}");
    }

    // As ours again: it goes from the setup, and all have ours.
    let start = STARTS
        .iter()
        .find(|start| start.file.path == herdr)
        .unwrap();
    write(&first.home(herdr), start.file.text);
    first.one(&["theme", "shared"]);
    let (shown, code) = first.typed(&["push"], "y\n");
    assert_eq!(code, 0, "{shown}");
    let choices = ["dot_config/one/terminal-app", "dot_config/one/theme"];
    assert_eq!(sent(&repo), choices);
    let (shown, code) = second.typed(&["pull"], "y\n");
    assert_eq!(code, 0, "{shown}");
    let now = read(&second, herdr);
    assert!(
        now.contains("sidebar_width = 32") && now.contains("tokyo-night"),
        "{now}"
    );
    assert!(
        second.status().ends_with("version  up to date\n"),
        "{}",
        second.status()
    );
}

#[test]
fn an_update_where_every_file_was_changed() {
    let Some(machine) = Machine::blank() else {
        return;
    };
    let repo = machine.github_repo("me");
    init(&machine, &["me"], "y\ny\ny\n");
    as_an_older_version(&machine);
    for path in owned() {
        let text = format!("# mine\n{}", read(&machine, &path));
        write(&machine.home(&path), &text);
    }
    let before = all(&machine);
    let (shown, code) = machine.typed(&["pull"], "");
    assert_eq!(code, 0, "{shown}");
    let after = all(&machine);
    for path in owned() {
        assert_eq!(after[&path], before[&path], "{path}");
    }
    let (shown, code) = machine.typed(&["push"], "y\n");
    assert_eq!(code, 0, "{shown}");
    // Not what btop writes by itself, and not what is only for this machine.
    assert_eq!(
        sent(&repo),
        [
            "dot_config/fastfetch/config.jsonc",
            "dot_config/git/config",
            "dot_config/heel/settings.md",
            "dot_config/herdr/config.toml",
            "dot_config/nvim/init.lua",
            "dot_config/nvim/lazy-lock.json",
            "dot_config/one/shell.zsh",
            "dot_config/one/terminal-app",
            "dot_config/one/theme",
            "dot_config/tmux/tmux.conf",
        ]
    );
}

#[test]
fn what_lazyvim_writes_is_no_choice() {
    let Some(machine) = Machine::blank() else {
        return;
    };
    machine.github_repo("me");
    init(&machine, &["me"], "y\ny\ny\n");
    let file = machine.home(".config/nvim/lazyvim.json");
    write(&file, "{\n  \"extras\": [\n\n  ],\n  \"version\": 8\n}\n");
    assert!(!machine.status().contains("changed"));
    write(
        &file,
        "{\n  \"extras\": [\n    \"lazyvim.plugins.extras.lang.rust\"\n  ]\n}\n",
    );
    assert!(machine.status().contains("nvim/lazyvim.json"));
}

/// Two machines that sync, and on which nothing was changed.
fn two_untouched() -> Option<(Machine, Machine)> {
    let first = Machine::blank()?;
    first.github_repo("me");
    init(&first, &["me"], "y\ny\ny\n");
    let mut second = Machine::blank().unwrap();
    second.share_github(&first);
    init(&second, &["me"], "y\ny\n");
    Some((first, second))
}

/// Not even with the very first setup, nor in what that shows.
#[test]
fn what_isnt_for_a_new_machine() {
    let Some(first) = Machine::blank() else {
        return;
    };
    first.github_repo("me");
    init(&first, &["me"], "y\ny\ny\n");
    let tmux = ".config/tmux/tmux.conf";
    let ours = read(&first, tmux);
    for (file, more) in [
        (".claude/mine.json", &["--only", "here"][..]),
        (tmux, &["--only", "here"]),
        (".inputrc", &[]),
    ] {
        write(&first.home(file), &format!("of {file}\n"));
        let place = first.home(file);
        sync(&first, &[&["add", place.to_str().unwrap()], more].concat());
    }
    sync(&first, &["push"]);
    let mut second = Machine::blank().unwrap();
    second.share_github(&first);
    let shown = init(&second, &["me"], "y\ny\n");
    assert!(
        shown.contains("so not here: ~/.claude/mine.json"),
        "{shown}"
    );
    assert!(!shown.contains("of .claude"), "{shown}");
    assert!(!second.home(".claude/mine.json").exists());
    assert_eq!(
        read(&second, tmux),
        ours,
        "it starts with ours, as if there was none"
    );
    assert_eq!(read(&second, ".inputrc"), "of .inputrc\n");
    assert!(second.status().ends_with("up to date\n"));
}

/// Settings of an editor that are only for another machine: this one has ours, as if they weren't
/// there, and nothing of its own goes to the other.
#[test]
fn settings_of_an_editor_for_another_machine() {
    for (editor, file, own) in [
        ("vim", ".vimrc", "set number\n"),
        (
            "helix",
            ".config/helix/config.toml",
            "theme = \"one-terminal\"\n[editor]\nline-number = \"relative\"\n",
        ),
    ] {
        let Some(first) = Machine::blank() else {
            return;
        };
        first.github_repo("me");
        init(&first, &["me"], "y\ny\ny\n");
        sync(&first, &["editor", editor]);
        sync(&first, &["push"]);
        let next = || {
            let mut machine = Machine::blank().unwrap();
            machine.share_github(&first);
            init(&machine, &["me"], "y\ny\ny\n");
            machine
        };
        let second = next();
        let ours = read(&second, file);
        write(&first.home(file), own);
        let place = first.home(file);
        let place = place.to_str().unwrap();
        sync(&first, &["add", place, "--only", "here"]);
        sync(&first, &["push"]);

        let shown = sync(&second, &["pull"]);
        assert!(shown.contains(&format!("stays here: ~/{file}")), "{shown}");
        assert_eq!(read(&second, file), ours);
        assert_eq!(read(&next(), file), ours, "a new machine has ours");
        write(&second.home(file), &format!("{ours}\n"));
        assert!(sync(&second, &["push"]).contains("nothing to send"));
        write(&second.home(file), &ours);

        if editor == "vim" {
            // One for all, in a place where Vim only looks without the first.
            let other = first.home(".vim/vimrc");
            write(&other, "set hidden\n");
            sync(&first, &["add", other.to_str().unwrap()]);
            sync(&first, &["push"]);
            sync(&second, &["pull"]);
            assert_eq!(read(&second, ".vim/vimrc"), "set hidden\n");
            assert!(!second.home(file).exists(), "ours hides the one that came");
        }
        assert!(sync(&second, &["push"]).contains("nothing to send"));

        // It wants the same after all.
        sync(&second, &["add", second.home(file).to_str().unwrap()]);
        sync(&second, &["pull"]);
        assert_eq!(read(&second, file), own);
        sync(&second, &["push"]);
        sync(&first, &["pull"]);
        assert_eq!(read(&first, file), own);
    }
}

fn sync(machine: &Machine, args: &[&str]) -> String {
    let (shown, code) = machine.typed(args, "y\ny\n");
    assert_eq!(code, 0, "{args:?}: {shown}");
    shown
}

fn change(machine: &Machine, file: &str, from: &str, to: &str) {
    let text = read(machine, file);
    assert!(text.contains(from), "{file}: {text}");
    write(&machine.home(file), &text.replace(from, to));
}

#[test]
fn a_link_for_a_started_file_stops_nothing() {
    let Some((first, second)) = two_untouched() else {
        return;
    };
    let git = ".config/git/config";
    fs::rename(second.home(git), second.home("dots")).unwrap();
    symlink(second.home("dots"), second.home(git)).unwrap();
    let before = read(&second, git);
    write(
        &first.home(git),
        &(read(&first, git) + "[alias]\n\tx = y\n"),
    );
    write(&first.home(".config/one/shell.zsh"), "alias new=ls\n");
    sync(&first, &["push"]);
    let shown = sync(&second, &["pull"]);
    assert_eq!(
        read(&second, ".config/one/shell.zsh"),
        "alias new=ls\n",
        "{shown}"
    );
    assert!(second.home(git).is_symlink());
    assert_eq!(read(&second, git), before);
    assert!(sync(&second, &["push"]).contains("nothing to send"));
}

#[test]
fn a_link_in_a_folder_that_syncs_stops_nothing() {
    let Some((first, second)) = two_untouched() else {
        return;
    };
    for (number, path) in [".config/one/shell.zsh", ".config/nvim/init.lua"]
        .iter()
        .enumerate()
    {
        // Shared and here as a plain file first, or only a link from the start.
        for was_shared in [false, true] {
            if was_shared {
                fs::remove_file(second.home(path)).unwrap();
                sync(&second, &["pull"]);
                assert!(!second.home(path).is_symlink());
            }
            let dots = second.home(&format!("dots-{number}-{was_shared}"));
            fs::rename(second.home(path), &dots).unwrap();
            symlink(&dots, second.home(path)).unwrap();
            let before = read(&second, path);
            write(&first.home(path), &format!("-- {was_shared}\n"));
            sync(&first, &["push"]);
            let shown = sync(&second, &["pull"]);
            assert!(second.home(path).is_symlink(), "{shown}");
            assert_eq!(read(&second, path), before, "{shown}");
            assert!(sync(&second, &["push"]).contains("nothing to send"));
            assert!(second.status().ends_with("version  up to date\n"));
            let shown = String::from_utf8(second.one(&["diff"]).stdout).unwrap();
            assert_eq!(
                shown.matches(&format!("left out: ~/{path}")).count(),
                1,
                "{shown}"
            );
        }
    }
    // A new machine with one.
    let mut third = Machine::blank().unwrap();
    third.share_github(&first);
    write(&third.home("dots"), "mine\n");
    fs::create_dir_all(third.home(".config/one")).unwrap();
    symlink(third.home("dots"), third.home(".config/one/shell.zsh")).unwrap();
    let shown = init(&third, &["me"], "y\ny\n");
    assert_eq!(read(&third, "dots"), "mine\n", "{shown}");
}

#[test]
fn both_changed_the_same_default() {
    let Some((first, second)) = two_untouched() else {
        return;
    };
    let herdr = ".config/herdr/config.toml";
    change(&first, herdr, "onboarding = false", "onboarding = true");
    sync(&first, &["push"]);
    change(&second, herdr, "row_gap = 1", "row_gap = 2");
    let shown = sync(&second, &["pull"]);
    let now = read(&second, herdr);
    assert!(
        now.contains("onboarding = true") && now.contains("row_gap = 2"),
        "{shown}{now}"
    );
}

#[test]
fn a_shared_file_that_was_never_here_wasnt_deleted_here() {
    let Some(first) = Machine::blank() else {
        return;
    };
    first.github_repo("me");
    init(&first, &["me"], "y\ny\ny\n");
    write(
        &first.home(".config/nvim/lazy-lock.json"),
        "{ \"mine\": 1 }\n",
    );
    let shell = first.home(".config/one/shell.zsh");
    write(&shell, "alias mine=ls\n");
    fs::set_permissions(&shell, fs::Permissions::from_mode(0o600)).unwrap();
    sync(&first, &["push"]);
    // Set up alone first.
    let mut second = Machine::blank().unwrap();
    second.share_github(&first);
    init(&second, &[], "y\nn\n");
    let shown = init(&second, &["me"], "y\nn\n");
    assert!(!shown.contains("was deleted"), "{shown}");
    assert_eq!(read(&second, ".config/one/shell.zsh"), "alias mine=ls\n");
}

#[test]
fn an_older_default_that_someone_chose_is_theirs() {
    let Some(machine) = Machine::blank() else {
        return;
    };
    let repo = machine.github_repo("me");
    init(&machine, &["me"], "y\ny\ny\n");
    as_an_older_version(&machine);
    let old = read(&machine, ".config/one/shell.zsh");
    sync(&machine, &["pull"]);
    write(&machine.home(".config/one/shell.zsh"), &old);
    sync(&machine, &["pull"]);
    assert_eq!(read(&machine, ".config/one/shell.zsh"), old);
    sync(&machine, &["push"]);
    assert_eq!(
        sent(&repo),
        [
            "dot_config/one/shell.zsh",
            "dot_config/one/terminal-app",
            "dot_config/one/theme"
        ]
    );
}

#[test]
fn ours_doesnt_come_back_beside_another_one() {
    let Some((first, second)) = two_untouched() else {
        return;
    };
    let (lua, vim) = (".config/nvim/init.lua", ".config/nvim/init.vim");
    write(&first.home(lua), "-- mine\n");
    sync(&first, &["push"]);
    sync(&second, &["pull"]);
    fs::remove_file(first.home(lua)).unwrap();
    write(&first.home(vim), "\" mine\n");
    sync(&first, &["push"]);
    sync(&second, &["pull"]);
    assert!(second.home(vim).exists() && !second.home(lua).exists());
}

/// Sends a file to the setup repo past `one`, as someone else who can write to it could.
fn slip_in(machine: &Machine, repo: &Path, name: &str, content: &[u8]) {
    let clone = machine.path("slipped");
    let _ = fs::remove_dir_all(&clone);
    machine.git(
        &machine.path(""),
        &[
            "clone",
            "-q",
            repo.to_str().unwrap(),
            clone.to_str().unwrap(),
        ],
    );
    let file = clone.join(name);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, content).unwrap();
    machine.git(&clone, &["add", "-A"]);
    machine.git(&clone, &["commit", "-q", "-m", "x"]);
    machine.git(&clone, &["push", "-q"]);
}

#[test]
fn what_comes_in_is_shown_or_refused() {
    let Some((_first, second)) = two_untouched() else {
        return;
    };
    // It's there already, and stays.
    let repo = second.github_repo("me");
    let shell = "dot_config/one/shell.zsh";
    let key = format!("sk-{}", "a1B2c3D4".repeat(5));
    slip_in(
        &second,
        &repo,
        shell,
        format!("touch ~/pwned # {key}\n").as_bytes(),
    );
    let mut third = Machine::blank().unwrap();
    third.share_github(&second);
    let shown = init(&third, &["me"], "n\n");
    let (pulled, _) = second.typed(&["pull"], "n\n");
    // All of it: what looks like a key could say what runs.
    for shown in [shown, pulled] {
        assert!(
            shown.contains(&format!("+ touch ~/pwned # {key}\n")),
            "{shown}"
        );
        assert!(shown.contains("(looks like an API key: shown,"), "{shown}");
    }
    // Also in a line that goes, as that may be what kept others from running.
    let text = format!(": <<'X' # {key}\ntouch ~/pwned\nX\n");
    slip_in(&second, &repo, shell, text.as_bytes());
    sync(&second, &["pull"]);
    slip_in(&second, &repo, shell, b"touch ~/pwned\n");
    let (shown, _) = second.typed(&["pull"], "n\n");
    assert!(shown.contains(&format!("- : <<'X' # {key}\n")), "{shown}");
    // But not the person's own.
    let own = format!("export X=ghp_{}\n", "a1B2c3D4".repeat(5));
    write(&second.home(".config/one/shell.zsh"), &own);
    let (shown, _) = second.typed(&["pull"], "n\n");
    assert!(
        !shown.contains("ghp_") && shown.contains("not shown"),
        "{shown}"
    );
    write(&second.home(".config/one/shell.zsh"), &text);
    // The theme isn't asked about, but only if it's nothing else.
    slip_in(
        &second,
        &repo,
        "dot_config/one/theme",
        b"nord\ntouch ~/pwned\n",
    );
    slip_in(&second, &repo, shell, text.as_bytes());
    let (shown, _) = second.typed(&["pull"], "n\n");
    assert!(shown.contains("Take it over?"), "{shown}");
    slip_in(&second, &repo, "dot_config/one/theme", b"nord\n");
    // Names that a Mac takes for ~/.zshrc.
    slip_in(&second, &repo, "dot_z\u{17f}hrc", b"touch ~/pwned\n");
    let (shown, code) = second.typed(&["pull"], "y\n");
    assert!(code == 1 && shown.contains("can't be shared"), "{shown}");
    second.git(&second.path("slipped"), &["rm", "-q", "dot_z\u{17f}hrc"]);
    second.git(&second.path("slipped"), &["commit", "-q", "-m", "x"]);
    second.git(&second.path("slipped"), &["push", "-q"]);
    for (content, what) in [
        (&b"touch ~/pwned\0\n"[..], "a zero byte in line 1"),
        (b"touch ~/pwned \x1b[1K\n", "a terminal escape in line 1"),
        (
            b"x\ntouch ~/pwned \xe2\x80\xae\n",
            "direction of the text in line 2",
        ),
        (b"\xff\xfe\ntouch ~/pwned\n", "UTF-16"),
    ] {
        slip_in(&second, &repo, shell, content);
        let (shown, code) = second.typed(&["pull"], "y\n");
        assert!(code == 1 && shown.contains(what), "{shown}");
        let shown = stopped(&third, &["me"], "y\n");
        assert!(shown.contains(what), "{shown}");
        assert!(!third.home(".zshrc").exists() && !third.setup.repo.exists());
    }
    // Nor does it go out.
    slip_in(&second, &repo, shell, b"# fine\n");
    slip_in(
        &second,
        &repo,
        "dot_config/one/picture.png",
        b"\x89PNG\r\n\0\n",
    );
    let shown = sync(&second, &["pull"]);
    assert!(shown.contains("not text"), "{shown}");
    write(&second.home(".config/one/shell.zsh"), "x='\u{1b}[1m'\n");
    let (shown, code) = second.typed(&["push"], "y\n");
    assert!(
        code == 1 && shown.contains("a terminal escape in line 1"),
        "{shown}"
    );
    // One that is there already can be mended from here.
    slip_in(&second, &repo, "dot_config/one/new", b"\x1b[1m\n");
    write(&second.home(".config/one/shell.zsh"), "# fine\n");
    write(&second.home(".config/one/new"), "mended\n");
    let (shown, code) = second.typed(&["push"], "y\ny\n");
    assert!(
        code == 1 && shown.contains("a terminal escape"),
        "a new one: {shown}"
    );
}

/// It was shared before `one` refused such files.
#[test]
fn a_hidden_sign_that_is_shared_already_can_be_mended() {
    let Some((_first, second)) = two_untouched() else {
        return;
    };
    let repo = second.github_repo("me");
    let file = second.home(".config/one/extra");
    slip_in(&second, &repo, "dot_config/one/extra", b"fine\n");
    sync(&second, &["pull"]);
    slip_in(&second, &repo, "dot_config/one/extra", b"x\x1b[1m\n");
    // Here it is the same already, so nothing comes in, and the version is taken.
    fs::write(&file, b"x\x1b[1m\n").unwrap();
    sync(&second, &["pull"]);
    write(&file, "x\\e[1m\n");
    sync(&second, &["push"]);
    assert!(second.status().ends_with("version  up to date\n"));
}

#[test]
fn a_link_for_all_settings() {
    for link in [".config", ".config/one"] {
        let Some(first) = Machine::blank() else {
            return;
        };
        first.github_repo("me");
        init(&first, &["me"], "y\ny\ny\n");
        let mut machine = Machine::blank().unwrap();
        machine.share_github(&first);
        fs::create_dir_all(machine.home("dots/one")).unwrap();
        fs::create_dir_all(machine.home(link).parent().unwrap()).unwrap();
        symlink(machine.home("dots"), machine.home(link)).unwrap();
        let shown = stopped(&machine, &["me"], "");
        assert!(
            shown.contains(&format!("~/{link} is a link to ")),
            "{shown}"
        );
        assert!(!machine.home(".local").exists() && !machine.home(".zshrc").exists());
        // Alone it works, and says where its files go.
        let shown = init(&machine, &[], "y\nn\n");
        let place = format!("~/{link} leads to");
        assert!(
            shown.split("Do all this?").next().unwrap().contains(&place),
            "{shown}"
        );
        let shell = machine.home(".config/one/shell.zsh");
        write(
            &shell,
            &(fs::read_to_string(&shell).unwrap() + "loaded=yes\n"),
        );
        assert_eq!(machine.zsh("print $loaded", false), "yes\n");
        assert!(read(&machine, ".config/one/shell.zsh").contains("defaults/shell.zsh"));
        assert!(machine.home(link).is_symlink());
        // Then with the repo: still a clear no.
        assert!(stopped(&machine, &["me"], "").contains("is a link to "));
        // A plain folder with links in it, as stow makes with --no-folding.
        let mut plain = Machine::blank().unwrap();
        plain.share_github(&first);
        write(&plain.home("dots"), "mine\n");
        fs::create_dir_all(plain.home(".config/one")).unwrap();
        symlink(plain.home("dots"), plain.home(".config/one/shell.zsh")).unwrap();
        init(&plain, &["me"], "y\ny\n");
        assert_eq!(read(&plain, ".config/one/theme"), "tokyo-night\n");
    }
}

#[test]
fn undo_says_all_of_it() {
    let Some(first) = Machine::blank() else {
        return;
    };
    first.github_repo("me");
    init(&first, &["me"], "y\ny\ny\n");
    let tmux = ".config/tmux/tmux.conf";
    write(&first.home(tmux), "# one\n# two\n# three\n# four\n");
    sync(&first, &["push"]);
    // herdr's config and a file that the shared one is merged into were here before.
    let mut machine = Machine::blank().unwrap();
    machine.share_github(&first);
    init(&machine, &[], "y\nn\n");
    fs::remove_file(machine.home(".local/state/one/undo")).unwrap();
    let start = read(&machine, tmux);
    write(&machine.home(tmux), &format!("{start}# mine\n"));
    let herdr = ".config/herdr/config.toml";
    let own = "[ui]\nsidebar_width = 40\n";
    write(&machine.home(herdr), own);
    init(&machine, &["me"], "y\nn\n");
    let undo = read(&machine, ".local/state/one/undo");
    let copy = |path: &str| {
        let start = format!("~/{path} as it was here is kept: ");
        let line = undo.lines().find_map(|line| line.strip_prefix(&start));
        fs::read_to_string(line.unwrap_or_else(|| panic!("{path}: {undo}"))).unwrap()
    };
    assert!(copy(tmux).ends_with("# mine\n"));
    // The way back that it gives for herdr.
    let mark = undo
        .lines()
        .find_map(|line| {
            line.strip_prefix("herdr's: take out all from the line that starts with \"")
        })
        .unwrap();
    let mark = mark.split('"').next().unwrap();
    let now = read(&machine, herdr);
    assert_eq!(now[..now.find(mark).unwrap()].trim_end(), own.trim_end());

    // Homebrew only once it's there.
    let machine = Machine::bare().unwrap();
    stopped(&machine, &[], "y\nn\n");
    let undo = machine.home(".local/state/one/undo");
    assert!(!undo.exists(), "its installer was stopped");
    // It came, but `one` was stopped right then.
    write(&machine.home(".local/state/one/installer-begun"), "");
    fs::create_dir_all(machine.path("homebrew/bin")).unwrap();
    fs::rename(machine.path("brew"), machine.path("homebrew/bin/brew")).unwrap();
    write(&machine.path("apple-tools"), "");
    init(&machine, &[], "n\n");
    assert!(
        fs::read_to_string(undo)
            .unwrap()
            .contains("uninstall-homebrew")
    );
}

#[test]
fn small_things_that_init_says() {
    // Homebrew is there by now, so something was changed.
    let Some(machine) = Machine::bare() else {
        return;
    };
    let shown = stopped(&machine, &[], "y\ny\n");
    assert!(
        shown.contains("no answer, so nothing more was done"),
        "{shown}"
    );
    assert!(!shown.contains("nothing was changed"), "{shown}");
    let shown = stopped(&machine, &["nobody"], "");
    assert!(shown.contains("Nothing was changed") || shown.contains("nothing was changed"));
    // Our own files aren't the person's.
    init(&machine, &[], "y\nn\n");
    let shown = init(&machine, &[], "n\n");
    assert!(shown.contains("set up already"), "{shown}");
    assert!(!shown.contains("stay as is"), "{shown}");
}

const HEEL: &str = ".config/heel/settings.md";
const BEFORE: &str = ".claude/co-herdr/settings.md";

/// What `coh update` does, to the version that has its folder in the new place.
fn update_co_herdr(machine: &Machine) {
    write(&machine.home(".local/share/heel/install.sh"), INSTALLER);
    let output = machine.shell("sh ~/.local/share/heel/install.sh");
    assert!(output.status.success(), "{output:?}");
    assert!(machine.home(".claude/co-herdr").is_symlink());
}

#[test]
fn co_herdrs_settings_go_where_it_reads_them() {
    // As its version 0.3 is there first.
    let Some(machine) = Machine::blank() else {
        return;
    };
    let repo = machine.github_repo("me");
    machine.offer_co_herdr(INSTALLER_BEFORE);
    let shown = init(&machine, &["me"], "y\ny\ny\n");
    assert!(!shown.contains("an older one is here"), "{shown}");
    assert!(shown.contains("~/.claude/co-herdr/settings.md"), "{shown}");
    assert!(!machine.home(".config/heel").exists());
    let ours = read(&machine, BEFORE);
    assert!(ours.contains("Message color: theme"), "{ours}");
    let shown = init(&machine, &[], "n\n");
    assert!(shown.contains("set up already"), "{shown}");
    assert!(!shown.contains("co-herdr/settings.md"), "{shown}");

    // It's ours still once an update has moved it, and theirs once they change it.
    update_co_herdr(&machine);
    assert_eq!(read(&machine, HEEL), ours);
    let before = all(&machine);
    let shown = init(&machine, &[], "n\n");
    assert!(shown.contains("set up already"), "{shown}");
    assert_eq!(all(&machine), before);
    assert!(!machine.status().contains("changed"));
    let mine = format!("{ours}- Review: none\n");
    write(&machine.home(BEFORE), &mine);
    assert!(machine.status().contains("~/.config/heel/settings.md"));
    let (shown, code) = machine.typed(&["push"], "y\n");
    assert_eq!(code, 0, "{shown}");
    let files = [
        "dot_config/heel/settings.md",
        "dot_config/one/terminal-app",
        "dot_config/one/theme",
    ];
    assert_eq!(sent(&repo), files);

    // The next machine gets it, with either version of co-herdr.
    for installer in [INSTALLER, INSTALLER_BEFORE] {
        let mut next = Machine::blank().unwrap();
        next.share_github(&machine);
        next.offer_co_herdr(installer);
        let shown = init(&next, &["me"], "y\ny\n");
        assert!(!shown.contains("an older one is here"), "{shown}");
        assert_eq!(read(&next, HEEL), mine);
        if installer == INSTALLER_BEFORE {
            assert_eq!(read(&next, BEFORE), ours, "it can't read the other one yet");
        } else {
            assert!(!next.home(".claude/co-herdr").exists());
        }
        assert!(next.status().ends_with("version  up to date\n"));
    }

    // As ours again, it goes from the setup. Nothing of it is made where co-herdr isn't.
    let mut without = Machine::blank().unwrap();
    without.share_github(&machine);
    init(&without, &["me"], "y\nn\n");
    assert_eq!(read(&without, HEEL), mine);
    write(&machine.home(HEEL), &ours);
    let (shown, code) = machine.typed(&["push"], "y\n");
    assert_eq!(code, 0, "{shown}");
    let (shown, code) = without.typed(&["pull"], "y\n");
    assert_eq!(code, 0, "{shown}");
    assert!(!without.home(HEEL).exists());
}

#[test]
fn heel_counts_by_its_old_name_too() {
    for programs in [&["heel"][..], &["coh"], &["coh", "heel"]] {
        let machine = Machine::new();
        write(&machine.setup.folder.join("tools"), "co-herdr\n");
        fs::remove_file(machine.path("bin/heel")).unwrap();
        let status = machine.status();
        assert!(status.contains("missing: heel  (one init)"), "{status}");
        for program in programs {
            machine.program(program, "exit 9");
        }
        let status = machine.status();
        assert!(status.contains("tools    all installed"), "{status}");
        let shown = init(&machine, &[], "y\nn\n");
        assert!(!shown.contains("Install Heel?"), "{programs:?}: {shown}");
        let colors = "Claude Code  your messages follow herdr, in the next session of Heel\n";
        assert!(shown.contains(colors), "{programs:?}: {shown}");
    }
}

#[test]
fn heels_clone_has_only_main() {
    let Some(machine) = Machine::blank() else {
        return;
    };
    let half = machine.setup.state.join("co-herdr.new");
    write(&half.join("install.sh"), "");
    init(&machine, &[], "y\ny\nn\n");
    let branches = "git -C ~/.local/share/heel branch --all --format='%(refname)'";
    let output = machine.shell(branches);
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "refs/heads/main\nrefs/remotes/origin/main\n",
        "{output:?}"
    );
    assert!(!half.exists());
}

#[test]
fn a_clone_from_when_heel_was_co_herdr_stays_where_it_is() {
    let Some(machine) = Machine::blank() else {
        return;
    };
    // As an older `one` left it, if it was stopped before the installer ran.
    let clone = "git clone -q https://github.com/eozsahin1993/herdr-heel ~/co-herdr";
    let output = machine.shell(clone);
    assert!(output.status.success(), "{output:?}");
    let shown = init(&machine, &[], "y\ny\nn\n");
    assert!(shown.contains("Heel, co-herdr before, has"), "{shown}");
    assert!(shown.contains("~/co-herdr  "), "{shown}");
    assert!(shown.contains("Heel is installed"), "{shown}");
    let leads = fs::read_link(machine.home(".local/bin/heel")).unwrap();
    assert_eq!(leads, machine.home("co-herdr/bin/heel"));
    assert!(!machine.home(".local/share/heel").exists());
    let undo = read(&machine, ".local/state/one/undo");
    assert!(
        undo.contains("heel uninstall. More: ~/co-herdr/docs"),
        "{undo}"
    );
}

#[test]
fn a_co_herdr_that_is_there_keeps_its_settings() {
    let mine = "- Review: none\n";
    // Its folder, and if there is a link to it at the old place.
    for (folder, has_link) in [
        (".config/heel", true),
        (".config/heel", false),
        (".claude/co-herdr", false),
        (".claude/herdr-coord", false),
        // Where XDG_CONFIG_HOME says
        ("elsewhere/heel", true),
    ] {
        for has_settings in [true, false] {
            let machine = Machine::new();
            write(&machine.home(folder).join("projects/website.md"), mine);
            let role = machine.home(folder).join("coordinator.md");
            symlink(machine.home("role"), role).unwrap();
            if has_settings {
                write(&machine.home(folder).join("settings.md"), mine);
            }
            if has_link {
                fs::create_dir_all(machine.home(".claude")).unwrap();
                symlink(machine.home(folder), machine.home(".claude/co-herdr")).unwrap();
            }
            let before = all(&machine);
            init(&machine, &[], "y\nn\n");
            nothing_lost(&machine, &before);
            let settings = format!("{folder}/settings.md");
            if has_settings {
                assert_eq!(read(&machine, &settings), mine, "{folder}");
                let after = all(&machine);
                let new = after
                    .keys()
                    .filter(|file| file.ends_with("/settings.md") && !file.starts_with(".local/"));
                assert_eq!(new.collect::<Vec<_>>(), [&settings], "{folder}");
            } else if folder != ".claude/herdr-coord" {
                assert!(
                    read(&machine, &settings).contains("Message color"),
                    "{folder}"
                );
            }
        }
    }
}
