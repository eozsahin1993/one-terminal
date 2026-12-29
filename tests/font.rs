//! `one font`, run as a program in a throwaway home, with stand-ins for Homebrew and Terminal.

mod common;

use std::fs;
use std::process::Command;

use common::{FONT, Machine, complaint, plutil, said, terminal, write};

const HACK: &str = "Library/Fonts/HackNerdFont-Regular.ttf";
const NEW_WINDOWS: &str = "Default Window Settings";

/// The font of new windows, as macOS calls it, and its size.
fn new_windows(machine: &Machine) -> (String, String) {
    let profile = terminal(machine, NEW_WINDOWS);
    let font = terminal(machine, &format!("Window Settings.{profile}.Font"));
    let archive = machine.path("font.plist");
    let archive = archive.to_str().unwrap();
    let decode = format!("echo '{font}' | base64 -d >'{archive}'");
    let done = Command::new("sh").args(["-c", &decode]).status().unwrap();
    assert!(done.success());
    let read = |key| plutil(&["-extract", key, "raw", archive]);
    let size = read("$objects.1.NSSize");
    let size = size.split('.').next().unwrap().to_string();
    (read("$objects.2"), size)
}

/// What a machine has installed since the last look.
fn installs(machine: &Machine) -> Vec<String> {
    let mut calls = machine.calls();
    calls.retain(|call| call.starts_with("brew"));
    calls
}

fn has(name: &str, size: &str) -> (String, String) {
    (name.to_string(), size.to_string())
}

#[test]
fn lists_the_fonts() {
    let machine = Machine::new();
    let list = said(machine.one(&["font"]));
    assert!(list.starts_with("0xproto\n"), "{list}");
    assert!(list.contains("\nhack\nibm-plex-mono\n"), "{list}");
    assert!(
        list.ends_with(
            "\n\nnow: jetbrains-mono, which `one` starts with\n\
             size: none chosen. To set it: one font size <number>\n"
        ),
        "{list}"
    );
    let json = said(machine.one(&["font", "--json"]));
    let start = "{\"font\":\"jetbrains-mono\",\"own_font\":null,\"shared_font\":null,\
                 \"font_size\":null,\"own_font_size\":null,\"shared_font_size\":null,\
                 \"fonts\":[\"0xproto\",";
    assert!(json.starts_with(start), "{json}");

    let machine = Machine::synced();
    write(&machine.setup.folder.join("font"), "hack\n");
    write(&machine.setup.state.join("font-size"), "14\n");
    let list = said(machine.one(&["font"]));
    assert!(
        list.ends_with("\n\nnow: hack, as on the other machines\nsize: 14, on this machine only\n"),
        "{list}"
    );
    let json = said(machine.one(&["font", "--json"]));
    assert!(
        json.contains("\"shared_font\":\"hack\",\"font_size\":14,\"own_font_size\":14,"),
        "{json}"
    );
    write(&machine.setup.state.join("font"), "fira-code\n");
    let list = said(machine.one(&["font"]));
    assert!(
        list.contains("now: fira-code, on this machine only. Shared: hack\n"),
        "{list}"
    );
    let size = said(machine.one(&["font", "size"]));
    assert_eq!(
        size,
        "a whole number from 8 to 40\n\nnow: 14, on this machine only\n"
    );
    assert_eq!(machine.calls(), [""; 0]);
}

#[test]
fn installs_only_the_one_that_is_picked() {
    let machine = Machine::new();
    said(machine.one(&["theme", "nord"]));
    assert_eq!(installs(&machine), [""; 0]);
    let switched = said(machine.one(&["font", "hack"]));
    assert_eq!(
        switched,
        "Hack isn't here yet. Homebrew installs it now\n\
         hack, on this machine only\n\
         Terminal     switched, from its next start\n             \
         It has a new profile, One Nord + Hack, and opened a window with it.\n             \
         Until then, in each window: Cmd-I, then Profile > One Nord + Hack\n"
    );
    assert_eq!(installs(&machine), ["brew install font-hack-nerd-font"]);
    assert_eq!(terminal(&machine, NEW_WINDOWS), "One Nord + Hack");
    assert_eq!(new_windows(&machine), has("HackNF-Regular", "12"));
    assert!(
        machine
            .status()
            .starts_with("theme    nord\nfont     hack\ntools    all installed\n")
    );

    // A second time there is nothing to do.
    let again = said(machine.one(&["font", "hack"]));
    assert!(again.contains("Terminal     has it already"), "{again}");
    let asks = ["defaults export", "osascript -l JavaScript"];
    for call in machine.calls() {
        assert!(asks.iter().any(|ask| call.starts_with(ask)), "{call}");
    }

    // Back to the first: the same profile as before anyone chose a font.
    said(machine.one(&["font", "jetbrains-mono"]));
    assert_eq!(terminal(&machine, NEW_WINDOWS), "One Nord");
    assert_eq!(installs(&machine), [""; 0]);
}

#[test]
fn theme_font_and_size_each_stay_with_the_others() {
    let machine = Machine::new();
    said(machine.one(&["theme", "nord"]));
    said(machine.one(&["font", "size", "14"]));
    assert_eq!(terminal(&machine, NEW_WINDOWS), "One Nord + 14");
    assert_eq!(new_windows(&machine), has("JetBrainsMonoNF-Regular", "14"));
    said(machine.one(&["font", "fira-code"]));
    assert_eq!(terminal(&machine, NEW_WINDOWS), "One Nord + Fira Code 14");
    assert_eq!(new_windows(&machine), has("FiraCodeNF-Reg", "14"));
    let switched = said(machine.one(&["theme", "vesper"]));
    assert!(switched.contains("herdr        switched"), "{switched}");
    // None of these is a profile of the person's own.
    assert!(!switched.contains("To go back"), "{switched}");
    assert_eq!(new_windows(&machine), has("FiraCodeNF-Reg", "14"));
    said(machine.one(&["font", "size", "16"]));
    assert_eq!(terminal(&machine, NEW_WINDOWS), "One Vesper + Fira Code 16");
    assert_eq!(new_windows(&machine), has("FiraCodeNF-Reg", "16"));
    assert!(
        machine
            .status()
            .starts_with("theme    vesper\nfont     fira-code\nsize     16\n")
    );
    let before = fs::read_to_string(machine.setup.state.join("terminal/before")).unwrap();
    assert_eq!(before.lines().count(), 2, "{before}");
}

#[test]
fn before_a_theme_is_chosen() {
    let machine = Machine::new();
    let switched = said(machine.one(&["font", "hack"]));
    assert!(
        switched.ends_with(
            "hack, on this machine only\n\
             Terminal gets it once you choose a theme: one theme <theme>\n"
        ),
        "{switched}"
    );
    assert_eq!(terminal(&machine, NEW_WINDOWS), "Basic");
    said(machine.one(&["theme", "nord"]));
    assert_eq!(new_windows(&machine), has("HackNF-Regular", "12"));
}

#[test]
fn what_is_no_font_or_no_size() {
    let machine = Machine::new();
    said(machine.one(&["theme", "nord"]));
    for (args, why) in [
        (
            &["font", "hak"][..],
            "no font \"hak\". See them all: one font",
        ),
        (
            &["font", "size", "3"],
            "no font size \"3\". It's a whole number from 8 to 40",
        ),
        (
            &["font", "size", "shared"],
            "there is no shared font size yet, so this machine keeps its own",
        ),
    ] {
        machine.calls();
        assert_eq!(complaint(machine.one(args)), format!("one: {why}\n"));
        assert_eq!(machine.calls(), [""; 0]);
    }
    assert!(!machine.setup.state.join("font").exists());
    assert!(!machine.setup.state.join("font-size").exists());
}

#[test]
fn a_font_that_cant_be_installed_changes_nothing() {
    let machine = Machine::new();
    said(machine.one(&["theme", "nord"]));
    let settings = fs::read(machine.path("terminal.plist")).unwrap();
    let is_as_before = || {
        assert_eq!(fs::read(machine.path("terminal.plist")).unwrap(), settings);
        assert!(!machine.setup.state.join("font").exists());
        assert!(machine.status().contains("tools    all installed\n"));
    };
    write(&machine.path("no-network"), "");
    let why = complaint(machine.one(&["font", "hack"]));
    assert!(why.contains("Could not resolve host"), "{why}");
    assert!(
        why.ends_with(
            "one: Homebrew couldn't install all of it: see above. Hack isn't installed, so the \
             font stays as it was. To try again: one font hack\n"
        ),
        "{why}"
    );
    is_as_before();

    fs::remove_file(machine.path("bin/brew")).unwrap();
    let why = complaint(machine.one(&["font", "hack"]));
    assert!(
        why.starts_with(
            "one: Hack isn't installed, so the font stays as it was. Homebrew isn't here"
        ),
        "{why}"
    );
    is_as_before();
}

#[test]
fn a_font_that_someone_deleted() {
    let machine = Machine::new();
    said(machine.one(&["theme", "nord"]));
    said(machine.one(&["font", "hack"]));
    fs::remove_file(machine.home(HACK)).unwrap();
    machine.calls();
    assert!(
        machine
            .status()
            .contains("tools    missing: hack-nerd-font  (one init)\n")
    );
    // Never with whatever macOS takes for one that is gone.
    let switched = said(machine.one(&["theme", "vesper"]));
    assert!(
        switched.contains(
            "Hack isn't installed, so this has JetBrains Mono for now. To get it: one font hack\n"
        ),
        "{switched}"
    );
    assert_eq!(new_windows(&machine), has("JetBrainsMonoNF-Regular", "12"));
    assert_eq!(installs(&machine), [""; 0]);

    // Homebrew takes it for installed.
    said(machine.one(&["font", "hack"]));
    assert_eq!(
        installs(&machine),
        ["brew reinstall --cask --force font-hack-nerd-font"]
    );
    assert_eq!(new_windows(&machine), has("HackNF-Regular", "12"));

    // With neither of them there, Terminal stays as it is.
    said(machine.one(&["theme", "nord"]));
    for file in [HACK, &format!("Library/Fonts/{FONT}")] {
        fs::remove_file(machine.home(file)).unwrap();
    }
    let output = machine.one(&["theme", "gruvbox"]);
    assert_eq!(output.status.code(), Some(1));
    let failed = String::from_utf8(output.stdout).unwrap();
    assert!(
        failed.contains("Terminal     failed: macOS doesn't find the font Hack"),
        "{failed}"
    );
    assert_eq!(terminal(&machine, NEW_WINDOWS), "One Nord + Hack");
}

#[test]
fn a_font_that_homebrew_puts_elsewhere() {
    let machine = Machine::new();
    fs::create_dir(machine.path("fonts-elsewhere")).unwrap();
    let file = machine.home("Library/Fonts").join(FONT);
    fs::rename(file, machine.path("fonts-elsewhere").join(FONT)).unwrap();
    assert!(machine.status().contains("tools    all installed\n"));
}

#[test]
fn a_font_that_macos_doesnt_find_isnt_used() {
    let machine = Machine::new();
    said(machine.one(&["theme", "nord"]));
    write(&machine.home(HACK), "");
    write(&machine.path("fonts-are-off"), "");
    let output = machine.one(&["font", "hack"]);
    assert_eq!(output.status.code(), Some(1));
    let failed = String::from_utf8(output.stdout).unwrap();
    assert!(failed.contains("look in Font Book"), "{failed}");
    assert_eq!(terminal(&machine, NEW_WINDOWS), "One Nord");

    // Nor in a profile that Terminal has from before.
    fs::remove_file(machine.path("fonts-are-off")).unwrap();
    said(machine.one(&["font", "hack"]));
    said(machine.one(&["font", "jetbrains-mono"]));
    write(&machine.path("fonts-are-off"), "");
    assert_eq!(machine.one(&["font", "hack"]).status.code(), Some(1));
    assert_eq!(terminal(&machine, NEW_WINDOWS), "One Nord");
}

/// A Terminal that runs takes a while to hear of one that was deleted and is back.
#[test]
fn a_font_that_terminal_hasnt_heard_of_yet() {
    let machine = Machine::new();
    said(machine.one(&["theme", "nord"]));
    write(&machine.path("font-is-late"), "");
    let in_terminal = |args: &[&str]| {
        let mut command = machine.command(args);
        command.env("TERM_PROGRAM", "Apple_Terminal");
        command.output().unwrap()
    };
    let switched = said(in_terminal(&["font", "hack"]));
    assert!(
        switched.contains("Terminal     switched, open windows too\n"),
        "{switched}"
    );
    assert_eq!(new_windows(&machine), has("HackNF-Regular", "12"));

    // If it never does, or can't be told, as from herdr, all stays as it was.
    write(&machine.path("terminal-knows-no-new-font"), "");
    for output in [
        in_terminal(&["font", "meslo"]),
        machine.one(&["font", "fira-code"]),
    ] {
        assert_eq!(output.status.code(), Some(1));
        let failed = String::from_utf8(output.stdout).unwrap();
        assert!(failed.contains("yet, so new windows stay as"), "{failed}");
        assert_eq!(new_windows(&machine), has("HackNF-Regular", "12"));
    }
    // The next time it works, with a new profile.
    fs::remove_file(machine.path("font-is-late")).unwrap();
    let switched = said(machine.one(&["font", "fira-code"]));
    assert!(switched.contains("One Nord + Fira Code (2)"), "{switched}");
    assert_eq!(new_windows(&machine), has("FiraCodeNF-Reg", "12"));
}

/// Only Terminal could change it back, and it's the person's by then.
#[test]
fn a_profile_that_someone_gave_another_font() {
    let machine = Machine::new();
    said(machine.one(&["theme", "nord"]));
    said(machine.one(&["font", "hack"]));
    let settings = machine.path("terminal.plist");
    let settings = settings.to_str().unwrap();
    let other = terminal(&machine, "Window Settings.One Nord.Font");
    let key = "Window Settings.One Nord + Hack.Font";
    plutil(&["-replace", key, "-data", &other, settings]);
    assert_eq!(new_windows(&machine).0, "JetBrainsMonoNF-Regular");

    let switched = said(machine.one(&["font", "hack"]));
    assert!(
        switched.contains("a new profile, One Nord + Hack (2), and"),
        "{switched}"
    );
    assert!(!switched.contains("To go back"), "{switched}");
    assert_eq!(new_windows(&machine), has("HackNF-Regular", "12"));
    assert_eq!(terminal(&machine, key), other);
    // The next time that is the one.
    let again = said(machine.one(&["font", "hack"]));
    assert!(again.contains("has it already"), "{again}");
}

/// What another version of `one` knows, or someone has typed into the file.
#[test]
fn a_choice_that_this_version_doesnt_know() {
    let machine = Machine::new();
    write(&machine.setup.folder.join("font"), "comic-sans\n");
    write(&machine.setup.folder.join("font-size"), "large\n");
    let switched = said(machine.one(&["theme", "nord"]));
    assert!(
        switched.contains(
            "no font \"comic-sans\". See them all: one font. So this has JetBrains Mono\n"
        ),
        "{switched}"
    );
    assert!(switched.contains("no font size \"large\""), "{switched}");
    assert_eq!(new_windows(&machine), has("JetBrainsMonoNF-Regular", "12"));
    let json = said(machine.one(&["font", "--json"]));
    assert!(json.contains("\"font_size\":\"large\""), "{json}");
    assert!(machine.status().contains("tools    all installed\n"));
}

/// Two machines with the same setup and theme, or None if there is no chezmoi to test with.
fn two() -> Option<(Machine, Machine)> {
    let first = Machine::synced();
    let second = first.next();
    if !first.use_chezmoi() || !second.use_chezmoi() {
        return None;
    }
    let (shown, code) = second.typed(&["pull"], "y\n");
    assert_eq!(code, 0, "{shown}");
    said(first.one(&["theme", "shared"]));
    Some((first, second))
}

fn typed(machine: &Machine, args: &[&str], answers: &str) -> String {
    let (shown, code) = machine.typed(args, answers);
    assert_eq!(code, 0, "{args:?}: {shown}");
    shown
}

#[test]
fn a_font_for_all_machines() {
    let Some((first, second)) = two() else { return };
    said(first.one(&["font", "hack"]));
    said(first.one(&["font", "size", "15"]));
    // Neither leaves this machine unasked, and an agent can't say yes to it.
    let status = first.status();
    assert!(
        status
            .contains("font     hack on this machine, jetbrains-mono on the others\nsize     15\n")
            && !status.contains("changed"),
        "{status}"
    );
    let shown = said(first.one(&["push", "--show"]));
    assert!(shown.contains("nothing to send"), "{shown}");
    let shown = typed(&first, &["push"], "y\nn\ny\n");
    for question in [
        "This machine has a font of its own, hack. Make it the font of all your machines?",
        "This machine has a font size of its own, 15. Make it the font size of all your machines?",
    ] {
        assert!(shown.contains(question), "{shown}");
    }
    let choice = |file: &str| fs::read_to_string(first.setup.state.join(file)).ok();
    assert_eq!(choice("font"), None);
    assert_eq!(choice("font-size").unwrap(), "15\n");
    assert!(first.setup.folder.join("font").exists());
    assert!(!first.setup.folder.join("font-size").exists());

    // It runs nothing, so only the installing is asked about.
    second.calls();
    let shown = typed(&second, &["pull"], "n\n");
    assert!(
        shown.contains("font: hack, once it's installed here\n")
            && shown.contains("Missing here: hack-nerd-font. Install with Homebrew?"),
        "{shown}"
    );
    assert_eq!(installs(&second), [""; 0]);
    assert_eq!(new_windows(&second), has("JetBrainsMonoNF-Regular", "12"));
    let shown = typed(&second, &["pull"], "y\n");
    assert!(
        shown.contains("font: hack, as on the other machines\nTerminal     switched"),
        "{shown}"
    );
    assert_eq!(installs(&second), ["brew install font-hack-nerd-font"]);
    assert_eq!(new_windows(&second), has("HackNF-Regular", "12"));

    // One of its own stays, and there is a way back.
    said(second.one(&["font", "meslo"]));
    said(first.one(&["font", "fira-code"]));
    typed(&first, &["push"], "y\nn\ny\n");
    let shown = typed(&second, &["pull"], "");
    assert!(
        shown.contains(
            "this machine keeps its own font, meslo. To have the shared one: one font shared\n"
        ),
        "{shown}"
    );
    installs(&second);
    let shown = said(second.one(&["font", "shared"]));
    assert!(
        shown.contains("fira-code, as on the other machines\n"),
        "{shown}"
    );
    assert_eq!(installs(&second), ["brew install font-fira-code-nerd-font"]);
    assert_eq!(new_windows(&second), has("FiraCodeNF-Reg", "12"));

    // And back: the version before had another font, and the first one none.
    let shown = typed(&second, &["back"], "");
    assert!(shown.contains("font: hack, as on the"), "{shown}");
    assert_eq!(new_windows(&second), has("HackNF-Regular", "12"));
    let shown = typed(&second, &["back"], "");
    assert!(
        shown.contains("font: jetbrains-mono, which `one` starts with\n"),
        "{shown}"
    );
    assert_eq!(terminal(&second, NEW_WINDOWS), "One Tokyo Night");
}

#[test]
fn a_theme_and_a_font_that_come_together() {
    let Some((first, second)) = two() else { return };
    for part in [
        &["theme", "nord"][..],
        &["font", "hack"],
        &["font", "size", "15"],
    ] {
        said(first.one(part));
    }
    typed(&first, &["push"], "y\ny\ny\ny\n");
    write(&second.home(HACK), "");
    second.calls();
    let shown = typed(&second, &["pull"], "");
    assert!(
        shown.contains(
            "theme: nord, as on the other machines\nfont: hack, as on the other machines\n\
             font size: 15, as on the other machines\nherdr        switched"
        ),
        "{shown}"
    );
    assert_eq!(terminal(&second, NEW_WINDOWS), "One Nord + Hack 15");
    // One window opens, not three.
    let opened = second.calls();
    let opened = opened.iter().filter(|call| call.starts_with("open "));
    assert_eq!(opened.count(), 1);
}
