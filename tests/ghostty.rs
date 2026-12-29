//! Ghostty, which is only on some machines. Nothing here looks for the real one, or tells it anything.

mod common;

use std::fs;
use std::os::unix::fs::symlink;

use common::{Machine, complaint, said, terminal, write};

const CONFIG: &str = ".config/ghostty/config.ghostty";
const THEME: &str = ".config/ghostty/themes/one-terminal";
const APPLE: &str = "Library/Application Support/com.mitchellh.ghostty";
const LINE: &str = "theme = one-terminal\n";
const NEW_WINDOWS: &str = "Default Window Settings";

/// A machine that has it.
fn with_ghostty() -> Machine {
    let machine = Machine::new();
    machine.install("ghostty");
    machine
}

/// Puts an app of this version somewhere, and gives its program.
fn app(machine: &Machine, folder: &str, version: &str) -> String {
    let contents = machine.path(folder).join("Ghostty.app/Contents");
    let info = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\"><dict>\
         <key>CFBundleShortVersionString</key><string>{version}</string></dict></plist>\n"
    );
    write(&contents.join("Info.plist"), &info);
    let program = contents.join("MacOS/ghostty");
    fs::create_dir_all(contents.join("MacOS")).unwrap();
    // Something that has been there for longer than any test runs.
    symlink("/bin/ls", &program).unwrap();
    program.to_str().unwrap().to_string()
}

/// What `one theme <name>` says about Ghostty, without the spaces before the lines after the first.
fn switched(machine: &Machine, name: &str) -> String {
    let all = said(machine.one(&["theme", name]));
    let mut lines = all.lines().skip_while(|line| !line.starts_with("Ghostty "));
    let first = lines.next().unwrap_or_default();
    let more = lines.take_while(|line| line.starts_with(' '));
    let lines: Vec<&str> = [first.trim_start_matches("Ghostty")]
        .into_iter()
        .chain(more)
        .map(str::trim)
        .collect();
    lines.join("\n")
}

fn read(machine: &Machine, path: &str) -> String {
    fs::read_to_string(machine.home(path)).unwrap()
}

/// The signals that were sent since the last time.
fn told(machine: &Machine) -> Vec<String> {
    let calls = machine.calls().into_iter();
    calls.filter(|call| call.starts_with("kill")).collect()
}

#[test]
fn without_it_nothing_is_said_or_written() {
    let machine = Machine::new();
    assert_eq!(switched(&machine, "nord"), "");
    assert!(!machine.home(".config/ghostty").exists());
}

#[test]
fn a_new_one_gets_a_config_and_the_theme() {
    let machine = with_ghostty();
    assert_eq!(switched(&machine, "nord"), "switched, from its next start");
    assert!(read(&machine, CONFIG).ends_with(LINE));
    let theme = read(&machine, THEME);
    assert!(theme.contains("\nbackground = #2e3440\n"), "{theme}");
    assert_eq!(theme.matches("\npalette = ").count(), 16);

    assert_eq!(switched(&machine, "nord"), "has it already");
    let config = read(&machine, CONFIG);
    assert_eq!(
        switched(&machine, "vesper"),
        "switched, from its next start"
    );
    assert_ne!(read(&machine, THEME), theme);
    assert_eq!(read(&machine, CONFIG), config);
    assert_eq!(told(&machine), [""; 0]);
}

#[test]
fn a_config_of_ones_own_gets_one_line() {
    for path in [
        ".config/ghostty/config",
        CONFIG,
        &format!("{APPLE}/config"),
        &format!("{APPLE}/config.ghostty"),
    ] {
        let machine = with_ghostty();
        let mine = "font-size = 15\ntheme = Dracula\nbackground = #000000";
        write(&machine.home(path), mine);
        let said = switched(&machine, "nord");
        let file = machine.home(path);
        assert_eq!(
            said,
            format!(
                "switched, from its next start\n\
                 {} has a new line at its end: theme = one-terminal\n\
                 Take that out, and you have your own again: Dracula\n\
                 What your own config sets stays: background",
                file.display()
            )
        );
        let now = read(&machine, path);
        assert!(now.starts_with(&format!("{mine}\n\n#")), "{now}");
        assert!(now.ends_with(&format!("\n{LINE}")), "{now}");
        // No second config beside it: Ghostty would read both.
        assert_eq!(machine.home(CONFIG).exists(), path == CONFIG);

        switched(&machine, "vesper");
        assert_eq!(read(&machine, path), now);
    }
}

#[test]
fn the_last_config_that_it_reads_gets_the_line() {
    let machine = with_ghostty();
    let last = format!("{APPLE}/config");
    write(&machine.home(CONFIG), "theme = Dracula\n");
    write(&machine.home(&last), "font-size = 15\n");
    let said = switched(&machine, "nord");
    assert!(said.ends_with("you have your own again: Dracula"), "{said}");
    assert_eq!(read(&machine, CONFIG), "theme = Dracula\n");
    assert!(read(&machine, &last).ends_with(LINE));
}

#[test]
fn a_config_that_is_a_link_stays_one() {
    let machine = with_ghostty();
    write(&machine.home("dotfiles/ghostty"), "font-size = 15\n");
    fs::create_dir_all(machine.home(".config/ghostty")).unwrap();
    symlink(machine.home("dotfiles/ghostty"), machine.home(CONFIG)).unwrap();
    switched(&machine, "nord");
    assert!(machine.home(CONFIG).is_symlink());
    assert!(read(&machine, "dotfiles/ghostty").ends_with(LINE));
}

#[test]
fn whoever_takes_the_line_out_wants_it_so() {
    let machine = with_ghostty();
    switched(&machine, "nord");
    write(&machine.home(CONFIG), "font-size = 15\n");
    let said = switched(&machine, "vesper");
    assert!(
        said.starts_with("left as it is: this line isn't in "),
        "{said}"
    );
    write(&machine.home(CONFIG), "theme = Dracula\n");
    let said = switched(&machine, "nord");
    assert!(said.contains("has a theme of its own, Dracula."), "{said}");
    assert_eq!(read(&machine, CONFIG), "theme = Dracula\n");

    // With the line it takes part again.
    write(&machine.home(CONFIG), LINE);
    assert_eq!(
        switched(&machine, "vesper"),
        "switched, from its next start"
    );
}

#[test]
fn a_theme_in_a_file_that_the_config_loads_stays() {
    let machine = with_ghostty();
    write(&machine.home(CONFIG), "config-file = ?\"more/colors\"\n");
    let more = machine.home(".config/ghostty/more/colors");
    write(&more, "theme = Dracula\n");
    let said = switched(&machine, "nord");
    assert_eq!(
        said,
        format!(
            "left as it is: {} has a theme of its own, Dracula. For this one, write there: theme = one-terminal",
            more.display()
        )
    );
    assert!(!read(&machine, CONFIG).contains(LINE));
}

/// Ghostty makes one with only comments if there is none, and opens that from its menu.
#[test]
fn its_own_empty_config_makes_way() {
    let machine = with_ghostty();
    let its = format!("{APPLE}/config.ghostty");
    write(
        &machine.home(&its),
        "# This is the configuration file\n\n# font-size = 13\n",
    );
    let said = switched(&machine, "nord");
    assert!(said.contains("had only comments in it"), "{said}");
    assert!(!machine.home(&its).exists());
    assert!(machine.setup.state.join("kept/1").join(&its).is_file());
    assert!(read(&machine, CONFIG).ends_with(LINE));

    // Not if there is something in it.
    write(&machine.home(&its), "font-size = 15\n");
    switched(&machine, "vesper");
    assert_eq!(read(&machine, &its), "font-size = 15\n");
}

#[test]
fn open_windows_follow() {
    let machine = with_ghostty();
    let program = app(&machine, "my apps", "1.4.0");
    let runs = |lines: &[String]| write(&machine.path("running"), &lines.join("\n"));
    let other = "  12    02:00 /bin/zsh".to_string();
    let (one, two) = (
        format!("   34 1-02:03:04 {program}"),
        format!("56    10:00 {program}"),
    );
    runs(&[other.clone(), one.clone()]);
    write(&machine.path("args-34"), &format!("{program}\n"));
    assert_eq!(switched(&machine, "nord"), "switched, open windows too");
    assert_eq!(told(&machine), ["kill -USR2 34"]);
    // Nothing new, so nothing to read again.
    assert_eq!(switched(&machine, "nord"), "has it already");
    assert_eq!(told(&machine), [""; 0]);

    // One that is asked to list its fonts, say, would end at that.
    runs(&[other.clone(), one.clone(), two.clone()]);
    write(
        &machine.path("args-56"),
        &format!("{program} +list-fonts\n"),
    );
    assert_eq!(switched(&machine, "vesper"), "switched, open windows too");
    assert_eq!(told(&machine), ["kill -USR2 34"]);

    // So would one that is only starting, or that is older than what is there by now.
    runs(&[one.clone(), format!("78    00:01 {program}")]);
    assert_eq!(switched(&machine, "nord"), "switched, from its next start");
    assert_eq!(told(&machine), [""; 0]);
    fs::remove_file(&program).unwrap();
    write(std::path::Path::new(&program), "");
    runs(&[one]);
    assert_eq!(
        switched(&machine, "vesper"),
        "switched, from its next start"
    );
    assert_eq!(told(&machine), [""; 0]);
}

#[test]
fn an_old_one_is_left_alone() {
    let machine = with_ghostty();
    let program = app(&machine, "home/Applications", "1.1.3");
    let runs = format!("34    10:00 {program}\n");
    write(&machine.path("running"), &runs);
    assert_eq!(
        switched(&machine, "nord"),
        "left as it is: it's older than version 1.3. After an update: one theme nord"
    );
    assert!(!machine.home(".config/ghostty").exists());

    // One that runs from somewhere else, while the one that is used is new.
    fs::remove_dir_all(machine.home("Applications")).unwrap();
    app(&machine, "home/Applications", "1.4.0");
    let old = app(&machine, "old", "1.1.3");
    write(&machine.path("running"), &format!("34    10:00 {old}\n"));
    assert_eq!(switched(&machine, "nord"), "switched, from its next start");
    assert_eq!(told(&machine), [""; 0]);
}

#[test]
fn one_that_was_put_there_by_hand_counts() {
    let machine = Machine::new();
    app(&machine, "home/Applications", "1.4.0");
    assert_eq!(switched(&machine, "nord"), "switched, from its next start");
}

fn typed(machine: &Machine, args: &[&str], answers: &str) -> String {
    let (shown, code) = machine.typed(args, answers);
    assert_eq!(code, 0, "{shown}");
    shown
}

#[test]
fn init_does_it_too_and_says_how_to_undo_it() {
    let Some(machine) = Machine::blank() else {
        return;
    };
    let shown = typed(&machine, &["init"], "y\nn\n");
    let undo = read(&machine, ".local/state/one/undo");
    for said in [shown, undo] {
        assert!(
            !said.contains("Ghostty") && !said.contains("/ghostty"),
            "{said}"
        );
    }

    // It came later. Its own config, which has nothing in it, doesn't count.
    machine.install("ghostty");
    let its = format!("{APPLE}/config.ghostty");
    write(&machine.home(&its), "# nothing\n");
    let shown = typed(&machine, &["init"], "y\nn\n");
    assert!(
        shown.contains("new files  ~/.config/ghostty/config.ghostty."),
        "{shown}"
    );
    assert!(
        shown.contains("in herdr, Terminal, Ghostty, Neovim"),
        "{shown}"
    );
    assert!(
        shown.contains("Ghostty      switched, from its next start"),
        "{shown}"
    );
    assert!(machine.home(THEME).is_file());
    assert!(!machine.home(&its).exists());
    let undo = read(&machine, ".local/state/one/undo");
    assert!(
        undo.contains("\nrm ~/.config/ghostty/config.ghostty\n"),
        "{undo}"
    );
    assert!(undo.contains(&format!("\nrm ~/{THEME}\n")), "{undo}");
    let shown = typed(&machine, &["init"], "n\n");
    assert!(shown.contains("set up already"), "{shown}");
}

#[test]
fn init_says_that_a_config_of_ones_own_stays() {
    let Some(machine) = Machine::blank() else {
        return;
    };
    machine.install("ghostty");
    let own = format!("{APPLE}/config");
    write(&machine.home(&own), "theme = Dracula\n");
    let shown = typed(&machine, &["init"], "y\nn\n");
    let words: Vec<&str> = shown.split_whitespace().collect();
    let stays = format!("stay as is ~/{own} (but its colors)");
    assert!(words.join(" ").contains(&stays), "{shown}");
    assert!(read(&machine, &own).starts_with("theme = Dracula\n"));
    assert!(read(&machine, &own).ends_with(LINE));
    let undo = read(&machine, ".local/state/one/undo");
    let way = format!(
        "Ghostty's: take out the line \"theme = one-terminal\" from {}, then: rm ~/{THEME}",
        machine.home(&own).display()
    );
    assert!(undo.contains(&way), "{undo}");
}

#[test]
fn what_is_set_in_it_syncs() {
    let Some(first) = Machine::blank() else {
        return;
    };
    first.install("ghostty");
    first.github_repo("me");
    let shown = typed(&first, &["init", "me"], "y\nn\ny\n");
    assert!(!shown.contains("config.ghostty  "), "{shown}");
    let mut others = [Machine::blank().unwrap(), Machine::blank().unwrap()];
    others[0].install("ghostty");
    for other in &mut others {
        other.share_github(&first);
        typed(other, &["init", "me"], "y\nn\n");
    }
    assert!(others[0].home(CONFIG).is_file());
    assert!(!others[1].home(CONFIG).exists(), "without Ghostty");

    let mine = read(&first, CONFIG) + "font-size = 15\n";
    write(&first.home(CONFIG), &mine);
    let shown = typed(&first, &["push"], "y\n");
    assert!(shown.contains("font-size = 15"), "{shown}");
    let program = app(&others[0], "apps", "1.4.0");
    write(
        &others[0].path("running"),
        &format!("34    10:00 {program}\n"),
    );
    told(&others[0]);
    for other in &others {
        typed(other, &["pull"], "y\n");
        assert_eq!(read(other, CONFIG), mine);
        // Or else Ghostty would find an error in it, also if it's installed only later.
        assert!(other.home(THEME).is_file());
    }
    assert_eq!(told(&others[0]), ["kill -USR2 34"]);
    // Nothing of the theme itself.
    let shown = typed(&others[1], &["push"], "");
    assert!(shown.contains("nothing to send"), "{shown}");
}

#[test]
fn a_line_that_was_taken_out_elsewhere_stays_out() {
    let Some(first) = Machine::blank() else {
        return;
    };
    first.install("ghostty");
    first.github_repo("me");
    typed(&first, &["init", "me"], "y\nn\ny\n");
    // One that has the line too, one without Ghostty, and one that is new.
    let mut others = [(); 3].map(|()| Machine::blank().unwrap());
    for (number, other) in others.iter_mut().enumerate() {
        other.share_github(&first);
        if number != 1 {
            other.install("ghostty");
        }
        if number != 2 {
            typed(other, &["init", "me"], "y\nn\n");
        }
    }
    let mine = "font-size = 15\n";
    write(&first.home(CONFIG), mine);
    typed(&first, &["push"], "y\n");

    typed(&others[0], &["pull"], "y\n");
    typed(&others[1], &["pull"], "y\n");
    assert!(!others[1].home(THEME).exists());
    others[1].install("ghostty");
    typed(&others[2], &["init", "me"], "y\nn\n");
    for (number, other) in others.iter().enumerate() {
        let said = switched(other, "nord");
        assert!(
            said.starts_with("left as it is: this line isn't in "),
            "{number}: {said}"
        );
        assert_eq!(read(other, CONFIG), mine);
        // Only the theme is asked for.
        let shown = typed(other, &["push"], "n\n");
        assert!(shown.contains("nothing to send"), "{shown}");
    }
}

#[test]
fn lists_the_terminals() {
    let machine = Machine::new();
    assert_eq!(
        said(machine.one(&["terminal"])),
        "apple\nghostty\n\nnow: apple, which `one` starts with\n"
    );
    assert_eq!(
        said(machine.one(&["terminal", "--json"])),
        "{\"terminal\":\"apple\",\"own_terminal\":null,\"shared_terminal\":null,\
         \"terminals\":[\"apple\",\"ghostty\"]}\n"
    );
    assert_eq!(
        complaint(machine.one(&["terminal", "gostty"])),
        "one: no terminal \"gostty\". See them all: one terminal\n"
    );
    assert_eq!(machine.calls(), [""; 0]);
}

#[test]
fn whoever_picks_it_gets_it_installed() {
    let machine = Machine::new();
    said(machine.one(&["theme", "nord"]));
    machine.calls();
    let shown = said(machine.one(&["terminal", "ghostty"]));
    assert_eq!(
        shown,
        "Ghostty isn't here yet. Homebrew installs it now\n\
         ghostty, on this machine only\n\
         Ghostty      switched, from its next start\n\
         To open Ghostty: open -a Ghostty, or from your Applications. The first time, macOS asks if you want to\n"
    );
    let calls = machine.calls();
    let installs: Vec<&String> = calls.iter().filter(|c| c.starts_with("brew")).collect();
    assert_eq!(installs, ["brew install ghostty"]);
    assert!(read(&machine, CONFIG).ends_with(LINE));
    assert!(read(&machine, THEME).contains("\nbackground = #2e3440\n"));
    let undo = read(&machine, ".local/state/one/undo");
    for how in [
        "If you don't want them: brew uninstall ghostty\n".to_string(),
        format!("\nrm ~/{CONFIG}\n"),
        format!("\nrm ~/{THEME}\n"),
    ] {
        assert!(undo.contains(&how), "{undo}");
    }
    assert!(
        machine
            .status()
            .starts_with("theme    nord\nterminal ghostty\ntools    all installed\n"),
        "{}",
        machine.status()
    );

    // Terminal isn't in use any more, and a new profile would open one of its windows.
    machine.calls();
    let shown = said(machine.one(&["theme", "vesper"]));
    assert!(!shown.contains("Terminal"), "{shown}");
    assert_eq!(terminal(&machine, NEW_WINDOWS), "One Nord");
    let calls = machine.calls();
    assert!(!calls.iter().any(|call| call.starts_with("defaults")));
    // Unless someone is in it.
    let shown = said(
        machine
            .command(&["theme", "vesper"])
            .env("TERM_PROGRAM", "Apple_Terminal")
            .output()
            .unwrap(),
    );
    assert!(shown.contains("\nTerminal     switched"), "{shown}");

    said(machine.one(&["theme", "nord"]));
    let shown = said(machine.one(&["terminal", "apple"]));
    assert!(
        shown.starts_with("apple, on this machine only\nTerminal     switched"),
        "{shown}"
    );
    assert!(
        shown.ends_with(
            "What is installed stays. How to take it away again: ~/.local/state/one/undo\n"
        ),
        "{shown}"
    );
    assert_eq!(terminal(&machine, NEW_WINDOWS), "One Nord");
    let undo_after = read(&machine, ".local/state/one/undo");
    assert_eq!(undo_after, undo);
}

#[test]
fn if_it_cant_be_installed_nothing_changes() {
    let machine = Machine::new();
    said(machine.one(&["theme", "nord"]));
    write(&machine.path("no-network"), "");
    let why = complaint(machine.one(&["terminal", "ghostty"]));
    assert!(
        why.ends_with(
            "one: Ghostty isn't installed, so the terminal stays as it was. To try again: one \
             terminal ghostty\n"
        ),
        "{why}"
    );
    fs::remove_file(machine.path("bin/brew")).unwrap();
    let why = complaint(machine.one(&["terminal", "ghostty"]));
    assert!(
        why.contains("stays as it was. Homebrew isn't here"),
        "{why}"
    );
    assert!(!machine.setup.state.join("terminal-app").exists());
    assert!(!machine.setup.state.join("undo").exists());
    assert!(!machine.home(".config/ghostty").exists());
    // Someone chose it elsewhere, or took it away: then Terminal is what they have.
    write(&machine.setup.state.join("terminal-app"), "ghostty\n");
    let shown = said(machine.one(&["theme", "vesper"]));
    assert!(shown.contains("\nTerminal     switched"), "{shown}");
}

#[test]
fn font_and_size_go_there_too() {
    let machine = with_ghostty();
    said(machine.one(&["theme", "nord"]));
    let font = |machine: &Machine| {
        let theme = read(machine, THEME);
        let lines = theme.lines().filter(|line| line.starts_with("font"));
        lines.map(String::from).collect::<Vec<_>>()
    };
    // It has JetBrains Mono in it, with the icons.
    assert_eq!(font(&machine), [""; 0]);
    let shown = said(machine.one(&["font", "hack"]));
    assert!(
        shown.contains("\nGhostty      switched, from its next start\n"),
        "{shown}"
    );
    assert_eq!(font(&machine), ["font-family = Hack Nerd Font"]);
    said(machine.one(&["font", "size", "15"]));
    said(machine.one(&["theme", "vesper"]));
    let both = ["font-family = Hack Nerd Font", "font-size = 15"];
    assert_eq!(font(&machine), both);

    // Its fonts are a list, in which one of their own would only come after ours.
    let own = "font-family = Menlo\nfont-size = 11\n";
    write(&machine.home(CONFIG), &format!("{own}{LINE}"));
    let shown = said(machine.one(&["font", "size", "16"]));
    assert!(
        shown.contains("What your own config sets stays: font-family, font-size\n"),
        "{shown}"
    );
    assert_eq!(font(&machine), ["font-size = 16"]);
}

#[test]
fn a_terminal_for_all_machines() {
    let Some(first) = Machine::blank() else {
        return;
    };
    first.github_repo("me");
    typed(&first, &["init", "me"], "y\nn\ny\n");
    said(first.one(&["terminal", "ghostty"]));
    let mut second = Machine::blank().unwrap();
    second.share_github(&first);
    typed(&second, &["init", "me"], "y\nn\n");
    assert!(!second.home(CONFIG).exists());

    let shown = typed(&first, &["push"], "y\ny\n");
    assert!(
        shown.contains(
            "This machine has a terminal of its own, ghostty. Make it the terminal of all your machines?"
        ),
        "{shown}"
    );
    second.calls();
    let shown = typed(&second, &["pull"], "y\ny\n");
    for said in [
        "terminal: ghostty, once it's installed here\n",
        "Missing here: ghostty. Install with Homebrew?",
        "terminal: ghostty, as on the other machines\n",
        "Ghostty      switched, from its next start\n",
    ] {
        assert!(shown.contains(said), "{said}: {shown}");
    }
    assert!(read(&second, THEME).contains("\nbackground = "));
    let undo = read(&second, ".local/state/one/undo");
    assert!(undo.contains(&format!("\nrm ~/{THEME}\n")), "{undo}");
    assert!(
        second.status().contains("\nterminal ghostty\n"),
        "{}",
        second.status()
    );

    // A new machine has it from the start.
    let mut third = Machine::blank().unwrap();
    third.share_github(&first);
    let shown = typed(&third, &["init", "me"], "y\nn\n");
    let words: Vec<&str> = shown.split_whitespace().collect();
    assert!(
        words.join(" ").contains("ghostty, with Homebrew"),
        "{shown}"
    );
    assert!(
        shown.contains("Ghostty      switched, from its next start\n"),
        "{shown}"
    );
    assert!(read(&third, CONFIG).ends_with(LINE));
    let undo = read(&third, ".local/state/one/undo");
    assert!(undo.contains(" ghostty"), "{undo}");
    assert!(undo.contains(&format!("\nrm ~/{THEME}\n")), "{undo}");
}
