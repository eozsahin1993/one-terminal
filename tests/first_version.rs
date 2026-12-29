//! From the first version of one-terminal, a clone with a `one` in bash, to this one and back. The
//! clone here is made up, but has its files where the real one has them.

mod common;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Write;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use common::{INSTALLER, INSTALLER_BEFORE, Machine, wait_for_question, write};
use one_terminal::core::defaults::{STARTS, Start};
use one_terminal::core::first_version::{NEOVIM_INIT, NEOVIM_THEME, SHELL};

const SECTION: &str = "\
# >>> one-terminal: managed by `one`, don't edit by hand >>>
[[ ! -r ~/.config/one/shell.zsh ]] || source ~/.config/one/shell.zsh
# <<< one-terminal <<<
";
const PLAIN_THEME: &str = "
# theme: tokyo-night
# theme.sh writes this part, down to the end.
[theme]
name = \"tokyo-night\"

# No bar behind the tabs.
[theme.custom]
panel_bg = \"reset\"
";
const LINKS: [(&str, &str); 4] = [
    (".local/bin/one", "bin/one"),
    (".config/herdr/config.toml", "my/herdr.toml"),
    (".config/nvim", "my/nvim"),
    (CO_HERDR, "my/co-herdr.md"),
];
/// co-herdr's settings, where it has them now, and where it had them before. That folder is a link since.
const CO_HERDR: &str = ".config/heel/settings.md";
const CO_HERDR_BEFORE: &str = ".claude/co-herdr/settings.md";

fn start(path: &str) -> &'static Start {
    let start = STARTS.iter().find(|start| start.file.path == path);
    start.unwrap()
}

/// A machine that runs the first version, with nothing changed in it, and with co-herdr as it is now.
fn first_version() -> Machine {
    let machine = first_version_before();
    move_co_herdr(&machine);
    machine
}

/// What an update of co-herdr does: its folder goes to the new place, with the links in it as they are.
fn move_co_herdr(machine: &Machine) {
    let [old, new] = [".claude/co-herdr", ".config/heel"].map(|folder| machine.home(folder));
    fs::rename(&old, &new).unwrap();
    symlink(&new, &old).unwrap();
    fs::create_dir_all(machine.home(".local/state/heel")).unwrap();
    symlink(machine.home(".local/state/heel"), new.join("state")).unwrap();
}

/// The same with a co-herdr from before its folder moved.
fn first_version_before() -> Machine {
    let machine = Machine::new();
    let clone = machine.home("one-terminal");
    let herdr = start(".config/herdr/config.toml").file.text.trim_end();
    let prompt = include_str!("../defaults/share/starship.toml");
    let line = format!(
        "source \"{}/shell/one.zsh\"  # one-terminal",
        clone.display()
    );
    for (file, text) in [
        (".gitignore", ".DS_Store\n"),
        ("Brewfile", "brew \"herdr\"\n"),
        ("bin/one", "#!/bin/sh\necho the first version\n"),
        ("install.sh", "#!/bin/sh\nexit 9\n"),
        ("shell/one.zsh", "export FIRST=yes\nPROMPT='first> '\n"),
        ("terminal/Tokyo Night.terminal", "x\n"),
        (
            "my/Brewfile",
            "# Your own tools\nbrew \"bat\"\nbrew \"neovim\"\n",
        ),
        ("my/co-herdr.md", "# All projects\n\n- Review: none\n"),
        ("my/herdr.toml", &format!("{herdr}\n{PLAIN_THEME}")),
        ("my/shell.zsh", SHELL),
        ("my/starship.toml", &format!("# mine\n{prompt}")),
        ("my/nvim/init.lua", &format!("-- LazyVim\n{NEOVIM_INIT}")),
        ("my/nvim/lua/plugins/theme.lua", NEOVIM_THEME),
        (
            "my/nvim/lazyvim.json",
            "{\n  \"extras\": [\n\n  ],\n  \"version\": 8\n}",
        ),
    ] {
        write(&clone.join(file), text);
    }
    save(&machine, "first");
    for (link, to) in LINKS {
        let link = if link == CO_HERDR {
            CO_HERDR_BEFORE
        } else {
            link
        };
        let link = machine.home(link);
        fs::create_dir_all(link.parent().unwrap()).unwrap();
        symlink(clone.join(to), link).unwrap();
    }
    // What co-herdr's installer links there, and a folder of the person's
    let (co_herdr, dotfiles) = (
        machine.home(".claude/co-herdr"),
        machine.home("dotfiles/co"),
    );
    write(&machine.home("its-code/roles/coordinator.md"), "the role\n");
    write(&dotfiles.join("website.md"), "- Merge: me\n");
    let role = machine.home("its-code/roles/coordinator.md");
    symlink(role, co_herdr.join("coordinator.md")).unwrap();
    symlink(dotfiles, co_herdr.join("projects")).unwrap();
    write(
        &machine.home(".zshrc"),
        &format!("export MINE=1\n\n{line}\n"),
    );
    write(&machine.home(".gitconfig"), "[user]\n\tname = Me\n");
    machine
}

/// Commits what is in the clone.
fn save(machine: &Machine, message: &str) {
    let clone = machine.home("one-terminal");
    if !clone.join(".git").exists() {
        machine.git(&clone, &["init", "-q", "-b", "main"]);
        // Or git tidies up in the background, while the test looks at all files.
        machine.git(&clone, &["config", "maintenance.auto", "false"]);
    }
    machine.git(&clone, &["add", "-A"]);
    machine.git(&clone, &["commit", "-q", "-m", message]);
}

fn change(machine: &Machine, file: &str, text: impl Fn(&str) -> String) {
    let file = machine.home("one-terminal/my").join(file);
    let new = text(&fs::read_to_string(&file).unwrap_or_default());
    write(&file, &new);
}

/// Everything in the home folder. A link has where it leads. Without what stays after the way back.
fn all(machine: &Machine) -> BTreeMap<String, String> {
    let (home, mut found) = (machine.home(""), BTreeMap::new());
    let mut folders = vec![home.clone()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            let name = path
                .strip_prefix(&home)
                .unwrap()
                .to_str()
                .unwrap()
                .to_string();
            if [".local/state/one", ".local/share/one"].contains(&name.as_str()) {
                continue;
            }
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

/// The files that aren't the same in both, with the start of what each has.
fn differ(one: &BTreeMap<String, String>, other: &BTreeMap<String, String>) -> Vec<String> {
    let start = |text: Option<&String>| text.map(|text| text.chars().take(200).collect::<String>());
    let names: BTreeSet<&String> = one.keys().chain(other.keys()).collect();
    let differ = names
        .into_iter()
        .filter(|name| one.get(*name) != other.get(*name));
    differ
        .map(|name| {
            format!(
                "{name}: {:?} {:?}",
                start(one.get(name)),
                start(other.get(name))
            )
        })
        .collect()
}

/// The clone and all in it, which nothing may ever change.
fn clone(all: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    let mut files = all.clone();
    files.retain(|name, _| name.starts_with("one-terminal/"));
    files
}

fn read(machine: &Machine, file: &str) -> String {
    fs::read_to_string(machine.home(file)).unwrap_or_else(|error| panic!("{file}: {error}"))
}

/// The answers: all of it, and no link to the skill.
fn init(machine: &Machine) -> String {
    let (shown, code) = machine.typed(&["init"], "y\nn\n");
    assert_eq!(code, 0, "{shown}");
    shown
}

/// Once it's done: only the question about the skill.
fn init_again(machine: &Machine) -> String {
    let (shown, code) = machine.typed(&["init"], "n\n");
    assert_eq!(code, 0, "{shown}");
    shown
}

/// The way back, and what it says.
fn back(machine: &Machine) -> String {
    let script = machine.home(".local/state/one/switch-back");
    let output = machine.shell(&format!("sh '{}'", script.display()));
    assert!(
        output.status.success() && output.stderr.is_empty(),
        "{output:?}"
    );
    String::from_utf8(output.stdout).unwrap()
}

/// All copies that were kept of a file.
fn kept(machine: &Machine, file: &str) -> Vec<String> {
    let folders = fs::read_dir(machine.home(".local/state/one/kept"));
    let folders = folders.into_iter().flatten();
    let files = folders.map(|folder| folder.unwrap().path().join(file));
    files
        .filter_map(|file| fs::read_to_string(file).ok())
        .collect()
}

#[test]
fn it_looks_the_same_and_nothing_else_is_touched() {
    let machine = first_version();
    let before = all(&machine);
    let terminal = fs::read(machine.path("terminal.plist")).unwrap();
    machine.calls();
    let shown = init(&machine);
    println!("{shown}");
    assert!(shown.contains("It stays in ~/one-terminal"), "{shown}");
    assert!(
        shown.contains("sh ~/.local/state/one/switch-back"),
        "{shown}"
    );
    assert!(shown.contains("Terminal isn't touched"), "{shown}");
    assert!(
        shown.contains("Only once all of them have this version"),
        "{shown}"
    );
    assert!(!shown.contains("what you added"), "{shown}");
    assert!(!shown.contains("in a link"), "{shown}");

    let after = all(&machine);
    assert_eq!(clone(&after), clone(&before));
    assert_eq!(after[".gitconfig"], before[".gitconfig"]);
    assert_eq!(after[".zshrc"], format!("export MINE=1\n\n{SECTION}"));
    assert_eq!(after[CO_HERDR], before["one-terminal/my/co-herdr.md"]);
    for file in [
        ".config/nvim/init.lua",
        ".config/one/shell.zsh",
        ".config/one/theme",
    ] {
        assert_eq!(after[file], start(file).file.text, "{file}");
    }
    assert!(
        !after.contains_key(".config/one/tools")
            && !after.contains_key(".config/one/starship.toml")
    );
    for (link, _) in LINKS {
        assert!(!machine.home(link).is_symlink(), "{link}");
    }
    let one = Command::new(machine.home(".local/bin/one"))
        .arg("--version")
        .output()
        .unwrap();
    assert!(one.stdout.starts_with(b"one "), "{one:?}");
    assert_eq!(
        read(&machine, ".local/share/one/installed/sums")
            .trim()
            .len(),
        64
    );
    // `git pull` does what it did, and all else of git comes from us.
    let git = &after[".config/git/config"];
    assert!(
        git.contains("defaults/git.conf") && !git.contains("rebase"),
        "{git}"
    );
    assert_eq!(
        machine.zsh("print $FIRST$MINE; whence -w ll", true),
        "1\nll: function\n"
    );

    assert_eq!(fs::read(machine.path("terminal.plist")).unwrap(), terminal);
    let calls = machine.calls();
    let changes = ["open", "osascript", "defaults", "brew"];
    let touched = calls
        .iter()
        .any(|call| changes.iter().any(|name| call.starts_with(name)));
    assert!(!touched, "{calls:?}");

    // What was written for herdr is what `one theme` writes.
    let output = machine.one(&["theme", "shared"]);
    let shown = String::from_utf8(output.stdout).unwrap();
    assert!(shown.contains("herdr        has it already"), "{shown}");

    let before = all(&machine);
    let (shown, code) = machine.typed(&["init"], "n\n");
    assert_eq!(code, 0, "{shown}");
    assert!(
        shown.starts_with("this machine is set up already"),
        "{shown}"
    );
    assert!(shown.contains("To go back to the first version"), "{shown}");
    assert_eq!(all(&machine), before);
}

#[test]
fn back_in_one_step_and_forth_again() {
    let machine = first_version();
    let before = all(&machine);
    init(&machine);
    let shown = back(&machine);
    println!("{shown}");
    assert_eq!(all(&machine), before);
    assert!(shown.contains("is back"), "{shown}");
    assert_eq!(machine.zsh("print $FIRST", false), "yes\n");
    let shown = back(&machine);
    assert!(shown.contains("in place already"), "{shown}");
    assert_eq!(all(&machine), before);

    init(&machine);
    assert_eq!(
        read(&machine, ".zshrc"),
        format!("export MINE=1\n\n{SECTION}")
    );
    let status = machine.status();
    assert!(status.starts_with("theme    tokyo-night\n"), "{status}");
    back(&machine);
    assert_eq!(all(&machine), before);
}

#[test]
fn what_was_changed_since_is_kept() {
    let machine = first_version();
    let before = all(&machine);
    let terminal = fs::read(machine.path("terminal.plist")).unwrap();
    init(&machine);
    let changes = [
        (".config/herdr/config.toml", "# since\n"),
        (".config/nvim/lua/plugins/new.lua", "-- since\n"),
        (".config/one/shell.zsh", "alias since=x\n"),
        (".config/git/config", "# since\n"),
        (".config/tmux/tmux.conf", "# since\n"),
        (CO_HERDR, "- since\n"),
    ];
    for (file, new) in changes {
        let text = fs::read_to_string(machine.home(file)).unwrap_or_default();
        write(&machine.home(file), &format!("{new}{text}"));
    }
    let zshrc = read(&machine, ".zshrc");
    write(
        &machine.home(".zshrc"),
        &format!("above=1\n{zshrc}below=1\n"),
    );
    // A new profile, and the choice for new windows with it
    assert!(machine.one(&["theme", "nord"]).status.success());
    assert_ne!(fs::read(machine.path("terminal.plist")).unwrap(), terminal);

    back(&machine);
    let mut after = all(&machine);
    let line = before[".zshrc"].lines().last().unwrap();
    assert_eq!(
        after[".zshrc"],
        format!("above=1\nexport MINE=1\n\n{line}\nbelow=1\n")
    );
    after.insert(".zshrc".to_string(), before[".zshrc"].clone());
    assert_eq!(after, before);
    for (file, new) in changes {
        assert!(
            kept(&machine, file).iter().any(|text| text.contains(new)),
            "{file}"
        );
    }
    let choice = machine.shell("defaults read com.apple.Terminal 'Default Window Settings'");
    assert_eq!(choice.stdout, b"Basic\n");
}

/// co-herdr's folder, and the link at its old place: all of it but its settings, which are apart.
fn co_herdrs(machine: &Machine) -> (BTreeMap<String, String>, Option<String>) {
    let mut files = plain(machine);
    files
        .retain(|name, _| name.starts_with(".claude/co-herdr") || name.starts_with(".config/heel"));
    let settings = files.remove(CO_HERDR).or(files.remove(CO_HERDR_BEFORE));
    (files, settings)
}

#[test]
fn only_co_herdrs_settings_file_is_replaced() {
    for (machine, file) in [
        (first_version(), CO_HERDR),
        (first_version_before(), CO_HERDR_BEFORE),
    ] {
        let before = all(&machine);
        let (others, _) = co_herdrs(&machine);
        assert!(others.len() > 1, "{others:?}");
        let shown = init(&machine);
        let named = [CO_HERDR, CO_HERDR_BEFORE].map(|file| shown.contains(file));
        assert_eq!(named, [file == CO_HERDR, file != CO_HERDR], "{shown}");
        assert!(!machine.home(file).is_symlink());
        let text = before["one-terminal/my/co-herdr.md"].clone();
        assert_eq!(co_herdrs(&machine), (others, Some(text)), "{file}");
        back(&machine);
        assert_eq!(differ(&all(&machine), &before), [""; 0], "{file}");
    }
}

#[test]
fn co_herdr_moves_its_folder_between_the_switch_and_the_way_back() {
    let moved = first_version();
    let machine = first_version_before();
    init(&machine);
    move_co_herdr(&machine);
    let shown = init_again(&machine);
    assert!(shown.contains("set up already"), "{shown}");
    back(&machine);
    assert_eq!(differ(&plain(&machine), &plain(&moved)), [""; 0]);
}

#[test]
fn co_herdr_is_installed_with_the_switch() {
    for installer in [INSTALLER, INSTALLER_BEFORE] {
        let machine = first_version_before();
        machine.offer_co_herdr(installer);
        for link in ["coordinator.md", "projects"] {
            fs::remove_file(machine.home(".claude/co-herdr").join(link)).unwrap();
        }
        let text = read(&machine, CO_HERDR_BEFORE);
        let (shown, code) = machine.typed(&["init"], "y\ny\nn\n");
        assert_eq!(code, 0, "{shown}");
        assert!(shown.contains("co-herdr is installed"), "{shown}");
        let place = machine.home(CO_HERDR_BEFORE);
        assert_eq!(
            machine.home(".config/heel").exists(),
            installer == INSTALLER
        );
        assert!(!place.is_symlink());
        assert_eq!(fs::read_to_string(&place).unwrap(), text);
        back(&machine);
        let leads = fs::read_link(&place).unwrap();
        assert_eq!(leads, machine.home("one-terminal/my/co-herdr.md"));
    }
}

#[test]
fn gits_name_stays_on_the_way_back() {
    let machine = first_version();
    fs::remove_file(machine.home(".gitconfig")).unwrap();
    init(&machine);
    let mine = read(&machine, ".gitconfig") + "[user]\n\tname = Me\n";
    write(&machine.home(".gitconfig"), &mine);
    back(&machine);
    assert_eq!(read(&machine, ".gitconfig"), mine);
}

#[test]
fn what_someone_added_comes_along() {
    let machine = first_version();
    change(&machine, "shell.zsh", |text| {
        format!("{text}alias mine='x y'\n")
    });
    change(&machine, "Brewfile", |text| {
        format!("{text}brew \"htop\"\ntap \"a/b\"\n")
    });
    change(&machine, "starship.toml", |_| {
        "format = \"mine\"\n".to_string()
    });
    change(&machine, "nvim/lua/plugins/mine.lua", |_| {
        "return {}\n".to_string()
    });
    change(&machine, "herdr.toml", |text| {
        text.replace("sidebar_width = 28", "sidebar_width = 40")
    });
    save(&machine, "mine");
    // Only on this machine, and not saved
    change(&machine, "herdr.toml", |text| {
        text.replace("tokyo-night", "nord")
    });
    let before = all(&machine);
    let shown = init(&machine);
    println!("{shown}");
    assert!(shown.contains("from my/Brewfile: tap \"a/b\""), "{shown}");
    assert!(shown.contains("nord stays"), "{shown}");
    let after = all(&machine);
    assert_eq!(clone(&after), clone(&before));
    let shell = &after[".config/one/shell.zsh"];
    assert!(
        shell.starts_with(start(".config/one/shell.zsh").file.text),
        "{shell}"
    );
    assert!(
        shell.ends_with("\nalias mine='x y'\n") && !shell.contains("alias lg"),
        "{shell}"
    );
    assert!(after[".config/one/tools"].ends_with("\nhtop\n"));
    assert_eq!(after[".config/one/starship.toml"], "format = \"mine\"\n");
    for file in [
        "init.lua",
        "lua/plugins/mine.lua",
        "lua/plugins/theme.lua",
        "lazyvim.json",
    ] {
        let old = &before[&format!("one-terminal/my/nvim/{file}")];
        assert_eq!(&after[&format!(".config/nvim/{file}")], old, "{file}");
    }
    let herdr = &after[".config/herdr/config.toml"];
    assert!(
        herdr.contains("sidebar_width = 40") && herdr.contains("name = \"nord\""),
        "{herdr}"
    );
    assert!(!herdr.contains("theme.sh"), "{herdr}");
    assert_eq!(after[".config/one/theme"], "tokyo-night\n");
    let status = machine.status();
    assert!(
        status.starts_with("theme    nord on this machine, tokyo-night"),
        "{status}"
    );
    back(&machine);
    assert_eq!(all(&machine), before);
}

#[test]
fn colors_that_arent_ours_stay() {
    for (theme, custom) in [("nobodys", ""), ("everforest", "red = \"#123456\"\n")] {
        let machine = first_version();
        change(&machine, "herdr.toml", |text| {
            text.replace("tokyo-night", theme) + custom
        });
        save(&machine, "x");
        let shown = init(&machine);
        let herdr = read(&machine, ".config/herdr/config.toml");
        let part = format!("[theme.custom]\npanel_bg = \"reset\"\n{custom}");
        assert!(
            herdr.contains(&format!("name = \"{theme}\"")) && herdr.ends_with(&part),
            "{herdr}"
        );
        assert!(
            !machine
                .home(".config/herdr/config.toml.before-one")
                .exists()
        );
        assert_eq!(
            shown.contains("isn't one of the themes"),
            theme == "nobodys",
            "{shown}"
        );
        // Also when something is missing the next time
        machine.uninstall("bat");
        init(&machine);
        assert_eq!(read(&machine, ".config/herdr/config.toml"), herdr);
        let calls = machine.calls();
        assert!(
            !calls.iter().any(|call| call.starts_with("open")),
            "{calls:?}"
        );
    }
}

/// Stops `one init` as hard as it goes, as soon as `reached` is true. False if it was done before.
fn stop(machine: &Machine, reached: impl Fn() -> bool) -> bool {
    let mut script = machine.in_terminal(&["init"]);
    let mut shown = Vec::new();
    assert!(wait_for_question(&mut script, &mut shown));
    let find = Command::new("pgrep")
        .arg("-P")
        .arg(script.id().to_string())
        .output()
        .unwrap();
    let one = String::from_utf8(find.stdout).unwrap().trim().to_string();
    assert!(!one.is_empty());
    // Both at once: it's stopped while it works.
    script.stdin.as_mut().unwrap().write_all(b"y\nn\n").unwrap();
    let start = Instant::now();
    while !reached() {
        assert!(
            start.elapsed() < Duration::from_secs(30),
            "{:?}",
            String::from_utf8_lossy(&shown)
        );
        std::hint::spin_loop();
    }
    let killed = Command::new("kill")
        .args(["-9", &one])
        .output()
        .unwrap()
        .status
        .success();
    script.wait().unwrap();
    killed
}

/// The home folder, without the paths and the commits that are each machine's own.
fn plain(machine: &Machine) -> BTreeMap<String, String> {
    let root = machine.path("").display().to_string();
    let mut files = all(machine);
    files.retain(|name, _| !name.starts_with("one-terminal/.git/"));
    for text in files.values_mut() {
        *text = text.replace(&root, "ROOT/");
    }
    files
}

/// Stops the switch right after each of its steps, and has `then` go on from there. It gets the
/// machine, and what was in the home folder before.
fn stopped_after_each_step(
    first_version: fn() -> Machine,
    then: impl Fn(&Machine, &BTreeMap<String, String>, &str),
) {
    // A file is there, or a link isn't any more.
    let files = [
        ".local/share/one/defaults",
        ".local/state/one/switch-back",
        ".local/state/one/switch-begun",
        ".config/nvim/init.lua",
        ".config/git/config",
        ".config/one/shell.zsh",
        ".config/fastfetch/config.jsonc",
        ".config/tmux/tmux.conf",
        ".local/state/one/nvim.lua",
        ".zshrc",
    ];
    let reached = |machine: &Machine, step: &str| {
        let is_link = |file| machine.home(file).is_symlink();
        match step {
            // The other one may never have been there.
            CO_HERDR => !is_link(CO_HERDR) && !is_link(CO_HERDR_BEFORE),
            ".zshrc" => read(machine, step).contains(">>> one-terminal"),
            // It is there from the start, through the link.
            ".config/nvim/init.lua" => !is_link(".config/nvim") && machine.home(step).exists(),
            _ if files.contains(&step) => machine.home(step).exists(),
            _ => !is_link(step),
        }
    };
    let steps: Vec<&str> = files
        .into_iter()
        .chain(LINKS.map(|(link, _)| link))
        .collect();
    let mut stopped = 0;
    for step in &steps {
        let machine = first_version();
        let before = all(&machine);
        stopped += usize::from(stop(&machine, || reached(&machine, step)));
        assert_eq!(
            differ(&clone(&all(&machine)), &clone(&before)),
            [""; 0],
            "{step}"
        );
        then(&machine, &before, step);
    }
    assert!(
        stopped > steps.len() / 2,
        "only {stopped} of {}",
        steps.len()
    );
}

#[test]
fn stopped_anywhere_it_goes_on() {
    goes_on(first_version);
}

#[test]
fn stopped_anywhere_it_goes_on_with_co_herdrs_old_folder() {
    goes_on(first_version_before);
}

fn goes_on(first_version: fn() -> Machine) {
    let whole = first_version();
    init(&whole);
    let whole = plain(&whole);
    stopped_after_each_step(first_version, |machine, before, step| {
        // Only the question about the skill is left if that was the last step.
        let is_done = read(machine, ".zshrc").contains(">>> one-terminal")
            && !machine.home(".local/state/one/switch-begun").exists();
        let answers = if is_done { "n\n" } else { "y\nn\n" };
        let (shown, code) = machine.typed(&["init"], answers);
        assert_eq!(code, 0, "{step}: {shown}");
        assert_eq!(differ(&plain(machine), &whole), [""; 0], "{step}");
        back(machine);
        assert_eq!(differ(&all(machine), before), [""; 0], "{step}, and back");
    });
}

#[test]
fn stopped_anywhere_it_goes_back() {
    goes_back(first_version);
}

#[test]
fn stopped_anywhere_it_goes_back_with_co_herdrs_old_folder() {
    goes_back(first_version_before);
}

fn goes_back(first_version: fn() -> Machine) {
    stopped_after_each_step(first_version, |machine, before, step| {
        // Without the script, nothing was changed yet.
        if machine.home(".local/state/one/switch-back").exists() {
            back(machine);
        }
        assert_eq!(differ(&all(machine), before), [""; 0], "{step}");
    });
}

/// The way back, killed right before the nth command that changes a file. False if it got to its end.
fn stop_way_back(machine: &Machine, nth: usize) -> bool {
    let mut script = String::from("step() { n=$((${n:-0} + 1)); [ $n != NTH ] || kill -9 $$; }\n");
    for command in ["cat", "cp", "ln", "mkdir", "mv", "rm", "rmdir"] {
        script += &format!("{command}() {{ step; command {command} \"$@\"; }}\n");
    }
    let script = script.replace("NTH", &nth.to_string());
    let script = script + &read(machine, ".local/state/one/switch-back");
    write(&machine.path("stop"), &script);
    let ended = machine.shell(&format!("sh '{}'", machine.path("stop").display()));
    !ended.status.success()
}

#[test]
fn a_way_back_that_is_stopped_has_to_be_finished_first() {
    let machine = first_version();
    let before = all(&machine);
    init(&machine);
    let whole = plain(&machine);
    for nth in 1.. {
        if !stop_way_back(&machine, nth) {
            assert!(nth > 20, "{nth}");
            break;
        }
        // Some of the links may be missing now, and only the script knows which.
        let halfway = all(&machine);
        let (shown, code) = machine.typed(&["init"], "y\nn\n");
        assert!(
            code == 1 && shown.contains("First finish it: sh ~/.local/state/one/switch-back"),
            "{nth}: {shown}"
        );
        let theme = machine.one(&["theme", "nord"]);
        assert!(!theme.status.success(), "{nth}");
        assert_eq!(differ(&all(&machine), &halfway), [""; 0], "{nth}, refused");

        back(&machine);
        assert_eq!(differ(&all(&machine), &before), [""; 0], "{nth}, back");
        init(&machine);
        assert_eq!(differ(&plain(&machine), &whole), [""; 0], "{nth}, forth");
    }
    assert_eq!(differ(&all(&machine), &before), [""; 0]);
}

#[test]
fn a_switch_and_then_its_way_back_are_stopped() {
    // On a busy machine it may be done before it can be stopped.
    let stopped = || {
        let machine = first_version();
        let before = all(&machine);
        let is_begun = || !machine.home(".config/nvim").is_symlink();
        stop(&machine, is_begun).then_some((machine, before))
    };
    let (machine, before) = (0..10).find_map(|_| stopped()).unwrap();
    assert!(stop_way_back(&machine, 12));
    let (shown, code) = machine.typed(&["init"], "y\nn\n");
    assert!(code == 1 && shown.contains("First finish it"), "{shown}");
    back(&machine);
    assert_eq!(differ(&all(&machine), &before), [""; 0]);
    init(&machine);
}

#[test]
fn the_way_back_needs_to_write_zshrc() {
    let machine = first_version();
    let before = all(&machine);
    init(&machine);
    let (zshrc, after) = (machine.home(".zshrc"), all(&machine));
    let copies = kept(&machine, ".zshrc");
    let script = machine.home(".local/state/one/switch-back");
    for (lock, unlock) in [
        ("chmod 444", "chmod 644"),
        ("chflags uchg", "chflags nouchg"),
    ] {
        let change = |how: &str| machine.shell(&format!("{how} '{}'", zshrc.display()));
        assert!(change(lock).status.success(), "{lock}");
        let output = machine.shell(&format!("sh '{}'", script.display()));
        assert!(change(unlock).status.success(), "{unlock}");
        let said = String::from_utf8_lossy(&output.stderr);
        assert!(
            output.status.code() == Some(1)
                && output.stdout.is_empty()
                && said.contains("Nothing was changed"),
            "{lock}: {output:?}"
        );
        assert_eq!(differ(&all(&machine), &after), [""; 0], "{lock}");
        assert_eq!(kept(&machine, ".zshrc"), copies, "{lock}");
        // It hasn't begun, so `one` still works.
        let (shown, code) = machine.typed(&["init"], "n\n");
        assert!(code == 0 && shown.contains("set up already"), "{shown}");
    }
    back(&machine);
    assert_eq!(differ(&all(&machine), &before), [""; 0]);
}

#[test]
fn stopped_while_it_copies_neovim() {
    for goes_on in [true, false] {
        let machine = first_version();
        change(&machine, "nvim/lua/plugins/mine.lua", |_| {
            "return {}\n".to_string()
        });
        let before = all(&machine);
        stop(&machine, || !machine.home(".config/nvim").is_symlink());
        // The link is gone by then, and the copy may not be in its place yet.
        let (place, copy) = (
            machine.home(".config/nvim"),
            machine.home(".config/nvim.one-copy"),
        );
        if !copy.exists() {
            fs::rename(&place, &copy).unwrap();
        }
        if goes_on {
            init(&machine);
            assert_eq!(
                read(&machine, ".config/nvim/lua/plugins/mine.lua"),
                "return {}\n"
            );
            assert!(!read(&machine, ".config/nvim/init.lua").contains("one/defaults"));
        }
        back(&machine);
        assert_eq!(differ(&all(&machine), &before), [""; 0], "{goes_on}");
    }
}

#[test]
fn other_commands_wait_for_a_switch_that_was_stopped() {
    let machine = first_version();
    let before = all(&machine);
    write(&machine.home(".local/state/one/switch-begun"), "x");
    let output = machine.one(&["theme", "nord"]);
    let said = String::from_utf8(output.stderr).unwrap();
    assert!(
        said.contains("To go on: one init") && said.contains("switch-back"),
        "{said}"
    );
    assert_eq!(all(&machine), before);
}

#[test]
fn only_one_plain_line_is_replaced() {
    let machine = first_version();
    let zshrc = machine.home(".zshrc");
    let file = machine.home("one-terminal/shell/one.zsh");
    let file = file.display();
    for (text, numbers) in [
        (
            format!("a=1\nif [[ -r {file} ]]; then\n  source {file}\nfi\n"),
            vec![2, 3],
        ),
        (
            format!("source \"{file}\"\nalias look='less {file}'\n"),
            vec![1, 2],
        ),
        (
            format!("source \"{file}\"\nsource \"{file}\"\n"),
            vec![1, 2],
        ),
        (format!("[[ ! -r {file} ]] || source {file}\n"), vec![1]),
        (format!("source {file}; b=2\n"), vec![1]),
        (format!("[[ -n $c ]] && \\\n  source {file}\n"), vec![2]),
    ] {
        write(&zshrc, &text);
        let before = all(&machine);
        let (shown, code) = machine.typed(&["init"], "y\nn\n");
        println!("{shown}");
        assert!(
            code == 1 && shown.contains("Nothing was changed"),
            "{shown}"
        );
        for (number, line) in (1..).zip(text.lines()) {
            let line = format!("  line {number}: {line}");
            assert_eq!(shown.contains(&line), numbers.contains(&number), "{shown}");
        }
        assert_eq!(differ(&all(&machine), &before), [""; 0], "{text}");
        assert!(!machine.home(".local/state/one/switch-back").exists());
    }
}

#[test]
fn other_ends_of_lines_and_an_apostrophe() {
    let machine = first_version();
    let clone = machine.home("it's mine/one");
    fs::create_dir(clone.parent().unwrap()).unwrap();
    fs::rename(machine.home("one-terminal"), &clone).unwrap();
    for (link, to) in LINKS {
        fs::remove_file(machine.home(link)).unwrap();
        symlink(clone.join(to), machine.home(link)).unwrap();
    }
    for text in [
        "a=1\r\nsource \"$HOME/it's mine/one/shell/one.zsh\"  # one-terminal\r\nb=2\r\n",
        "a=1\nsource ~/it\\'s\\ mine/one/shell/one.zsh\nb=2\n",
    ] {
        write(&machine.home(".zshrc"), text);
        let before = all(&machine);
        init(&machine);
        let new = read(&machine, ".zshrc");
        assert!(
            new.contains(SECTION) && !new.contains("shell/one.zsh"),
            "{new}"
        );
        back(&machine);
        assert_eq!(differ(&all(&machine), &before), [""; 0], "{text}");
    }
}

#[test]
fn what_it_cant_replace_it_leaves() {
    // Another dotfiles tool looks after ~/.zshrc.
    let machine = first_version();
    let zshrc = machine.home(".zshrc");
    fs::rename(&zshrc, machine.home("my-zshrc")).unwrap();
    symlink(machine.home("my-zshrc"), &zshrc).unwrap();
    let before = all(&machine);
    let (shown, code) = machine.typed(&["init"], "y\n");
    assert!(
        code == 1 && shown.contains("can't change that file: it's a link"),
        "{shown}"
    );
    assert_eq!(all(&machine), before);

    // Not all of its links are there any more, and the clone has another name too.
    let machine = first_version();
    symlink(machine.home("one-terminal"), machine.home("old-name")).unwrap();
    for link in [".config/herdr/config.toml", ".config/nvim"] {
        fs::remove_file(machine.home(link)).unwrap();
    }
    let old = machine.home("old-name/my/nvim");
    symlink(old, machine.home(".config/nvim")).unwrap();
    write(&machine.home(".config/herdr/config.toml"), "mine = 1\n");
    let before = all(&machine);
    init(&machine);
    assert!(read(&machine, ".config/herdr/config.toml").starts_with("mine = 1\n"));
    assert!(!machine.home(".config/nvim").is_symlink());
    back(&machine);
    let mut after = all(&machine);
    // It was the person's own, so it stays with the colors that it got.
    let herdr = after
        .insert(".config/herdr/config.toml".into(), "mine = 1\n".into())
        .unwrap();
    assert!(herdr.starts_with("mine = 1\n"), "{herdr}");
    assert_eq!(after, before);

    // The clone is gone.
    fs::rename(machine.home("one-terminal"), machine.home("away")).unwrap();
    let before = all(&machine);
    let (shown, code) = machine.typed(&["init"], "y\n");
    assert!(code == 1 && shown.contains("but it isn't there"), "{shown}");
    let script = machine.home(".local/state/one/switch-back");
    let output = machine.shell(&format!("sh '{}'", script.display()));
    let said = String::from_utf8_lossy(&output.stderr);
    assert!(
        !output.status.success() && said.contains("Nothing was changed"),
        "{said}"
    );
    assert_eq!(all(&machine), before);
}

/// The files in the setup repo, and how many commits it has.
fn repo(machine: &Machine, folder: &Path) -> (Vec<String>, usize) {
    let git = |args: &str| {
        let output = machine.shell(&format!("git --git-dir '{}' {args}", folder.display()));
        assert!(output.status.success(), "{output:?}");
        String::from_utf8(output.stdout).unwrap()
    };
    let files = git("ls-tree -r --name-only main")
        .lines()
        .map(String::from)
        .collect();
    (files, git("rev-list --count main").trim().parse().unwrap())
}

#[test]
fn two_machines_and_the_repo_of_the_first_version() {
    let one = first_version();
    let mut other = first_version();
    if !one.use_chezmoi() || !other.use_chezmoi() {
        return;
    }
    let github = one.github_repo("me");
    other.share_github(&one);
    let push = ["push", "-q", github.to_str().unwrap(), "main"];
    one.git(&one.home("one-terminal"), &push);
    let old = repo(&one, &github);

    // Not before the first version is replaced here
    let before = all(&one);
    let (shown, code) = one.typed(&["init", "me"], "");
    assert!(
        code == 1 && shown.contains("still has the first version"),
        "{shown}"
    );
    assert_eq!(all(&one), before);
    init(&one);
    init(&other);

    // Nor before it is on all of them
    let before = all(&one);
    let (shown, code) = one.typed(&["init", "me"], "n\n");
    assert!(
        code == 0 && shown.contains("nothing was changed"),
        "{shown}"
    );
    assert_eq!((all(&one), repo(&one, &github)), (before, old.clone()));
    assert!(!one.setup.repo.exists());

    // All machines have it, all this, no skill, send it
    let (shown, code) = one.typed(&["init", "me"], "y\ny\nn\ny\n");
    println!("{shown}");
    assert_eq!(code, 0, "{shown}");
    let files = ["dot_config/git/config", "dot_config/one/theme"];
    assert_eq!(
        repo(&one, &github),
        (files.map(String::from).to_vec(), old.1 + 1)
    );
    let (shown, code) = other.typed(&["init", "me"], "y\nn\n");
    assert_eq!(code, 0, "{shown}");
    for machine in [&one, &other] {
        let status = machine.status();
        assert!(status.ends_with("version  up to date\n"), "{status}");
        // Never Terminal, as nobody has chosen a theme.
        let calls = machine.calls();
        assert!(
            !calls.iter().any(|call| call.starts_with("open")),
            "{calls:?}"
        );
    }

    // The way back after that says what doesn't work any more, and a machine can come again.
    let shown = back(&other);
    assert!(shown.contains("don't run its `one pull`"), "{shown}");
    assert!(!other.setup.repo.exists());
    init(&other);
    let (shown, code) = other.typed(&["init", "me"], "y\nn\n");
    assert_eq!(code, 0, "{shown}");
    let status = other.status();
    assert!(status.ends_with("version  up to date\n"), "{status}");
}

#[test]
fn a_zshrc_outside_of_the_home_folder() {
    let machine = Machine::new();
    let folder: PathBuf = machine.path("elsewhere");
    write(&folder.join(".zshrc"), "mine\n");
    let run = || machine.typed_with(&["init"], "y\n", &[("ZDOTDIR", &folder)]);
    let (shown, code) = run();
    assert_eq!(code, 0, "{shown}");
    assert!(
        shown.contains("elsewhere/.zshrc is left alone: ZDOTDIR has zsh read"),
        "{shown}"
    );
    assert!(
        shown.contains(SECTION) && !shown.contains("loads it all now"),
        "{shown}"
    );
    assert!(shown.contains("Done, but for"), "{shown}");
    assert!(!machine.home(".zshrc").exists());
    assert_eq!(fs::read_to_string(folder.join(".zshrc")).unwrap(), "mine\n");
    write(&folder.join(".zshrc"), SECTION);
    let (shown, _) = run();
    assert!(
        shown.starts_with("this machine is set up already"),
        "{shown}"
    );
}
