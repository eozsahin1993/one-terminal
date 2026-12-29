//! `one theme`, run as a program in a throwaway home, with stand-ins for the apps.

mod common;

use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::process::{Command, Output};

use common::{Machine, write};

const CONFIG: &str = ".config/herdr/config.toml";
const TOKYO_NIGHT: &str = "\
# From `one theme`, which writes the [theme] tables: tokyo-night
[theme]
name = \"tokyo-night\"

[theme.custom]
panel_bg = \"reset\"
";

/// What it printed, if all went well.
fn said(output: Output) -> String {
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout).unwrap()
}

/// What it complained about.
fn complaint(output: Output) -> String {
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    String::from_utf8(output.stderr).unwrap()
}

/// `plutil`, which only reads and writes the files it is given.
fn plutil(args: &[&str]) -> String {
    let output = Command::new("plutil").args(args).output().unwrap();
    assert!(output.status.success(), "plutil {args:?}: {output:?}");
    String::from_utf8(output.stdout).unwrap().trim().to_string()
}

fn terminal(machine: &Machine, key: &str) -> String {
    let file = machine.path("terminal.plist");
    plutil(&["-extract", key, "raw", file.to_str().unwrap()])
}

#[test]
fn lists_the_themes() {
    let machine = Machine::new();
    let list = said(machine.one(&["theme"]));
    assert!(list.starts_with("ayu-dark\n"), "{list}");
    assert!(list.contains("\ntokyo-night\n"), "{list}");
    assert!(list.ends_with("\nnow: none chosen. To switch: one theme <theme>\n"));

    // Someone with one Mac has no others.
    write(&machine.setup.folder.join("theme"), "nord\n");
    let list = said(machine.one(&["theme"]));
    assert!(list.ends_with("\n\nnow: nord\n"));
    write(&machine.setup.state.join("theme"), "vesper\n");
    let list = said(machine.one(&["theme"]));
    assert!(list.ends_with("\n\nnow: vesper\n"));
    assert!(machine.status().starts_with("theme    vesper\n"));
    assert_eq!(machine.calls(), [""; 0]);

    let machine = Machine::synced();
    let list = said(machine.one(&["theme"]));
    assert!(list.ends_with("\nnow: tokyo-night, as on the other machines\n"));
    write(&machine.setup.state.join("theme"), "vesper\n");
    let list = said(machine.one(&["theme"]));
    assert!(list.ends_with("\nnow: vesper, on this machine only. Shared: tokyo-night\n"));
}

#[test]
fn lists_the_themes_as_json() {
    let machine = Machine::new();
    write(&machine.setup.folder.join("theme"), "nord\n");
    let list = said(machine.one(&["theme", "--json"]));
    let start = "{\"theme\":\"nord\",\"own_theme\":null,\"shared_theme\":\"nord\",\
                 \"themes\":[\"ayu-dark\",";
    assert!(list.starts_with(start), "{list}");
    assert!(list.ends_with("\"]}\n"), "{list}");
    assert_eq!(machine.calls(), [""; 0]);
}

#[test]
fn switches_every_app() {
    let machine = Machine::new();
    write(&machine.home(".claude/themes/co-herdr-theme.json"), "{}");
    assert_eq!(
        said(machine.one(&["theme", "tokyo-night"])),
        "\
tokyo-night, on this machine only
herdr        switched, open windows too
Terminal     switched, from its next start
             It has a new profile, One Tokyo Night, and opened a window with it.
             New windows had a profile of your own. To go back to it:
               defaults write com.apple.Terminal 'Default Window Settings' -string 'Basic'
               defaults write com.apple.Terminal 'Startup Window Settings' -string 'Basic'
             Then quit Terminal and open it again.
             Also kept in {before}
             Until then, in each window: Cmd-I, then Profile > One Tokyo Night
Neovim       left as it is: it doesn't load the setup that comes with `one`
Claude Code  your messages follow herdr, through co-herdr
             Open chats too, within a minute, while co-herdr's report is open.
"
        .replace(
            "{before}",
            machine
                .setup
                .state
                .join("terminal/before")
                .to_str()
                .unwrap()
        )
    );
    assert_eq!(
        fs::read_to_string(machine.home(CONFIG)).unwrap(),
        TOKYO_NIGHT
    );
    assert_eq!(
        terminal(&machine, "Default Window Settings"),
        "One Tokyo Night"
    );
    assert_eq!(
        terminal(&machine, "Startup Window Settings"),
        "One Tokyo Night"
    );
    assert_eq!(machine.setup.own_theme().unwrap().unwrap(), "tokyo-night");
    assert!(machine.status().starts_with("theme    tokyo-night\n"));
    // co-herdr's own file is left to it.
    let claude = machine.home(".claude/themes/co-herdr-theme.json");
    assert_eq!(fs::read_to_string(claude).unwrap(), "{}");
}

#[test]
fn a_second_time_changes_nothing() {
    let machine = Machine::new();
    said(machine.one(&["theme", "nordfox"]));
    let config = fs::read_to_string(machine.home(CONFIG)).unwrap();
    machine.calls();

    let again = said(machine.one(&["theme", "nordfox"]));
    assert!(again.contains("herdr        has it already\n"), "{again}");
    assert!(again.contains("Terminal     has it already"), "{again}");
    assert_eq!(fs::read_to_string(machine.home(CONFIG)).unwrap(), config);
    assert_eq!(machine.calls(), ["defaults export com.apple.Terminal -"]);

    // Back to one that Terminal has already: only the choice changes.
    said(machine.one(&["theme", "nord"]));
    machine.calls();
    said(machine.one(&["theme", "nordfox"]));
    assert!(!machine.calls().iter().any(|call| call.starts_with("open")));
    assert_eq!(fs::read_to_string(machine.home(CONFIG)).unwrap(), config);
    assert!(
        !machine
            .home(".config/herdr/config.toml.before-one")
            .exists()
    );
}

#[test]
fn a_theme_that_does_not_exist() {
    let machine = Machine::new();
    assert_eq!(
        complaint(machine.one(&["theme", "tokyo"])),
        "one: no theme \"tokyo\". See them all: one theme\n"
    );
    assert!(!machine.home(CONFIG).exists());
    assert_eq!(machine.setup.own_theme().unwrap(), None);
    assert_eq!(machine.calls(), [""; 0]);
}

#[test]
fn back_to_the_shared_theme() {
    let machine = Machine::synced();
    said(machine.one(&["theme", "nord"]));
    assert!(
        machine
            .status()
            .starts_with("theme    nord on this machine, tokyo-night on the others\n")
    );
    assert!(!machine.status().contains("changed"));

    let back = said(machine.one(&["theme", "shared"]));
    assert!(
        back.starts_with("tokyo-night, as on the other machines\n"),
        "{back}"
    );
    assert_eq!(
        fs::read_to_string(machine.home(CONFIG)).unwrap(),
        TOKYO_NIGHT
    );
    assert_eq!(
        terminal(&machine, "Default Window Settings"),
        "One Tokyo Night"
    );
    assert_eq!(machine.setup.own_theme().unwrap(), None);
}

#[test]
fn no_shared_theme_to_go_back_to() {
    let machine = Machine::new();
    said(machine.one(&["theme", "nord"]));
    let said = complaint(machine.one(&["theme", "shared"]));
    assert!(said.contains("there is no shared theme yet"), "{said}");
    assert_eq!(machine.setup.own_theme().unwrap().unwrap(), "nord");
}

#[test]
fn apps_that_are_not_installed() {
    let machine = Machine::new();
    machine.uninstall("herdr");
    fs::remove_file(machine.path("bin/coh")).unwrap();
    let said = said(machine.one(&["theme", "nord"]));
    assert!(said.contains("herdr        not installed\n"), "{said}");
    assert!(said.contains("co-herdr, which isn't installed\n"), "{said}");
    assert!(!machine.home(CONFIG).exists());
    assert_eq!(terminal(&machine, "Default Window Settings"), "One Nord");
}

#[test]
fn herdr_that_does_not_run() {
    let machine = Machine::new();
    write(&machine.path("herdr-is-off"), "");
    let said = said(machine.one(&["theme", "nord"]));
    assert!(
        said.contains("herdr        switched, from its next start\n"),
        "{said}"
    );
}

#[test]
fn keeps_the_rest_of_herdrs_config() {
    let machine = Machine::new();
    let mine = "onboarding = false\n\n[ui]\nrows = [\n[\"theme\"],\n]\n";
    write(
        &machine.home(CONFIG),
        &format!("{mine}\n[theme]\nname = \"nord\" # mine\n"),
    );
    let before = fs::read_to_string(machine.home(CONFIG)).unwrap();
    let first = said(machine.one(&["theme", "tokyo-night"]));
    assert!(first.contains("config.toml.before-one\n"), "{first}");
    assert_eq!(
        fs::read_to_string(machine.home(CONFIG)).unwrap(),
        format!("{mine}\n{TOKYO_NIGHT}")
    );
    let kept = |name| fs::read_to_string(machine.home(&format!("{CONFIG}.before-one{name}")));
    assert_eq!(kept("").unwrap(), before);

    // A change in our part is theirs too.
    let changed = format!("{mine}\n{TOKYO_NIGHT}accent = \"#112233\"\n");
    write(&machine.home(CONFIG), &changed);
    said(machine.one(&["theme", "nord"]));
    assert_eq!(kept("").unwrap(), before);
    assert_eq!(kept(".2").unwrap(), changed);
    said(machine.one(&["theme", "vesper"]));
    assert!(kept(".3").is_err());
}

#[test]
fn a_config_that_is_a_link_stays_one() {
    let machine = Machine::new();
    write(&machine.home("dotfiles/herdr.toml"), "[ui]\n");
    fs::create_dir_all(machine.home(".config/herdr")).unwrap();
    symlink(machine.home("dotfiles/herdr.toml"), machine.home(CONFIG)).unwrap();
    said(machine.one(&["theme", "tokyo-night"]));
    assert!(machine.home(CONFIG).is_symlink());
    let config = fs::read_to_string(machine.home("dotfiles/herdr.toml")).unwrap();
    assert_eq!(config, format!("[ui]\n\n{TOKYO_NIGHT}"));
}

#[test]
fn a_config_that_herdr_could_not_read_is_left_alone() {
    // What our own reader finds nothing wrong with: herdr has the last word.
    let machine = Machine::new();
    for config in ["a = 1 # not toml\n", "[\"th\\u0065me\"]\nname = \"nord\"\n"] {
        write(&machine.home(CONFIG), config);
        let output = machine.one(&["theme", "nord"]);
        assert_eq!(output.status.code(), Some(1));
        let said = String::from_utf8(output.stdout).unwrap();
        assert!(
            said.contains("herdr        failed: ") && said.contains("left as it is"),
            "{said}"
        );
        assert_eq!(fs::read_to_string(machine.home(CONFIG)).unwrap(), config);
        assert!(!machine.home(&format!("{CONFIG}.before-one")).exists());
    }
    // A setting that herdr doesn't know was no trouble before, and is none now.
    write(&machine.home(CONFIG), "a = 1 # not known\n");
    said(machine.one(&["theme", "nord"]));
}

#[test]
fn keeps_the_names_of_the_profiles_before() {
    let machine = Machine::new();
    said(machine.one(&["theme", "nord"]));
    let again = said(machine.one(&["theme", "vesper"]));
    assert!(!again.contains("To go back"), "{again}");
    let kept = machine.setup.state.join("terminal/before");
    let basic = fs::read_to_string(&kept).unwrap();
    assert_eq!(basic.lines().count(), 2, "{basic}");

    // One that they chose since then, by name of "A & B's".
    let settings = machine.path("terminal.plist");
    let settings = settings.to_str().unwrap();
    plutil(&[
        "-replace",
        "Default Window Settings",
        "-string",
        "A & B's",
        settings,
    ]);
    said(machine.one(&["theme", "nord"]));
    let both = fs::read_to_string(&kept).unwrap();
    let last = both.strip_prefix(&basic).unwrap();
    assert_eq!(
        last,
        "defaults write com.apple.Terminal 'Default Window Settings' -string 'A & B'\\''s'\n"
    );
    assert_eq!(terminal(&machine, "Default Window Settings"), "One Nord");
}

#[test]
fn an_app_that_fails_does_not_stop_the_others() {
    let machine = Machine::new();
    write(&machine.home(CONFIG), "[ui\n");
    let output = machine.one(&["theme", "nord"]);
    assert_eq!(output.status.code(), Some(1));
    let said = String::from_utf8(output.stdout).unwrap();
    assert!(
        said.contains("herdr        failed: ") && said.contains("left as it is"),
        "{said}"
    );
    assert_eq!(fs::read_to_string(machine.home(CONFIG)).unwrap(), "[ui\n");
    assert_eq!(terminal(&machine, "Default Window Settings"), "One Nord");
}

/// `defaults` and the others don't go by HOME, so a throwaway home alone doesn't keep the real
/// Terminal out of it. The stand-ins are in a folder that is called as macOS's own.
#[test]
fn terminal_is_left_alone_in_a_home_that_is_not_the_accounts() {
    let machine = Machine::new();
    let before = fs::read(machine.path("terminal.plist")).unwrap();
    let path = format!(
        "{}:{}:/usr/bin:/bin",
        machine.path("usr/bin").display(),
        machine.path("bin").display()
    );
    for real in ["defaults", "open", "osascript"] {
        let program = machine.path("usr/bin").join(real);
        write(&program, "#!/bin/sh\necho \"$0\" >>\"$ROOT/reached\"\n");
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();

        let mut command = machine.command(&["theme", "nord"]);
        command.env("TERM_PROGRAM", "Apple_Terminal");
        let outcome = said(command.env("PATH", &path).output().unwrap());
        assert!(
            outcome.contains("Terminal     left as it is: HOME isn't your own home folder"),
            "{real}: {outcome}"
        );
        assert!(outcome.contains("Neovim       "), "{outcome}");
        fs::remove_file(&program).unwrap();
    }
    assert!(!machine.path("reached").exists());
    assert_eq!(fs::read(machine.path("terminal.plist")).unwrap(), before);
}

#[test]
fn a_profile_is_valid_and_keeps_what_is_no_theme() {
    let machine = Machine::new();
    // The person's own profile, with letters of size 15.
    said(machine.one(&["theme", "nord"]));
    let settings = machine.path("terminal.plist");
    let settings = settings.to_str().unwrap();
    let font = "Window Settings.One Nord.Font";
    let archive = machine.path("font.plist");
    let archive = archive.to_str().unwrap();
    let decode = |key: &str| {
        let shell = format!("plutil -extract '{key}' raw '{settings}' | base64 -d >'{archive}'");
        assert!(
            Command::new("sh")
                .args(["-c", &shell])
                .status()
                .unwrap()
                .success()
        );
    };
    decode(font);
    assert_eq!(
        plutil(&["-extract", "$objects.1.NSSize", "raw", archive]),
        "12.000000"
    );
    // Both forms are in use: macOS itself saves the binary one.
    plutil(&["-replace", "$objects.1.NSSize", "-float", "15", archive]);
    plutil(&["-convert", "binary1", archive]);
    let shell = format!("plutil -replace '{font}' -data \"$(base64 <'{archive}')\" '{settings}'");
    assert!(
        Command::new("sh")
            .args(["-c", &shell])
            .status()
            .unwrap()
            .success()
    );
    plutil(&[
        "-replace",
        "Window Settings.One Nord.columnCount",
        "-integer",
        "133",
        settings,
    ]);

    said(machine.one(&["theme", "tokyo-night"]));
    let file = machine
        .setup
        .state
        .join("terminal/One Tokyo Night.terminal");
    plutil(&["-lint", file.to_str().unwrap()]);
    assert_eq!(
        terminal(&machine, "Window Settings.One Tokyo Night.columnCount"),
        "133"
    );
    assert_eq!(
        terminal(&machine, "Window Settings.One Tokyo Night.name"),
        "One Tokyo Night"
    );
    decode("Window Settings.One Tokyo Night.Font");
    assert_eq!(
        plutil(&["-extract", "$objects.1.NSSize", "raw", archive]),
        "15.000000"
    );
    assert_eq!(
        plutil(&["-extract", "$objects.2", "raw", archive]),
        "JetBrainsMonoNF-Regular"
    );
    decode("Window Settings.One Tokyo Night.BackgroundColor");
    // 0.1019607843 0.1058823529 0.1490196078 1, which is #1a1b26
    assert_eq!(
        plutil(&["-extract", "$objects.1.NSComponents", "raw", archive]),
        "MC4xMDE5NjA3ODQzIDAuMTA1ODgyMzUyOSAwLjE0OTAxOTYwNzggMQ=="
    );
}

/// It writes its own choice over ours when it takes a profile in.
#[test]
fn a_terminal_that_runs_keeps_the_choice() {
    let machine = Machine::new();
    write(&machine.path("terminal-has"), "Basic");
    let switch = |theme: &str| {
        let mut command = machine.command(&["theme", theme]);
        said(
            command
                .env("TERM_PROGRAM", "Apple_Terminal")
                .output()
                .unwrap(),
        )
    };
    assert!(switch("nord").contains("a profile of your own"));
    let outcome = switch("vesper");
    assert!(outcome.contains("a new profile, One Vesper"), "{outcome}");
    assert!(!outcome.contains("a profile of your own"), "{outcome}");
    assert_eq!(terminal(&machine, "Default Window Settings"), "One Vesper");
}

#[test]
fn open_windows_change_only_from_terminal_itself() {
    let machine = Machine::new();
    let switch = |theme: &str, set: &[(&str, &str)]| {
        let mut command = machine.command(&["theme", theme]);
        said(command.envs(set.iter().copied()).output().unwrap())
    };
    let in_terminal = ("TERM_PROGRAM", "Apple_Terminal");
    let outcome = switch("nord", &[in_terminal]);
    assert!(
        outcome.contains("Terminal     switched, open windows too\n"),
        "{outcome}"
    );
    assert!(!outcome.contains("Cmd-I"), "{outcome}");
    // Also which profile new windows get: a Terminal that runs doesn't read its settings again.
    let calls = machine.calls().join("\n");
    assert!(calls.contains("osascript"), "{calls}");
    for choice in ["default", "startup"] {
        let set = format!("set {choice} settings to settings set profile");
        assert!(calls.contains(&set), "{calls}");
    }

    let outcome = switch("vesper", &[in_terminal, ("HERDR_ENV", "1")]);
    assert!(outcome.contains("Cmd-I"), "{outcome}");
    assert!(
        !machine
            .calls()
            .iter()
            .any(|call| call.starts_with("osascript"))
    );

    write(&machine.path("osascript-fails"), "");
    let outcome = switch("nord", &[in_terminal]);
    assert!(outcome.contains("Cmd-I"), "{outcome}");
}
