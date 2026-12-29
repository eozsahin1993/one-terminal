//! `one` alone: the menu in a real terminal, and the help without one. What the menu does with each
//! key is in `src/menu/tests.rs`.

mod common;

use std::fs;
use std::io::Write;
use std::process::{Child, Command};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::Duration;

use common::{Machine, said, wait_for, write};
use one_terminal::core::{FONT, TERMINAL, THEME};

/// Leaves the menu's screen: colors, long lines, the cursor, and then what was there before.
const LEAVE: &str = "\u{1b}[0m\u{1b}[?7h\u{1b}[?25h\u{1b}[?1049l";

/// Someone who waits until they see the text, and then types the keys. The rest that is shown, and
/// how the terminal was set up before and after, which the line around `one` prints.
fn use_menu(machine: &Machine, steps: &[(&str, &str)]) -> (String, String, String) {
    let line = "trap : INT; stty -g; one; echo \"code $?\"; stty -g";
    let mut shell = machine.line_in_terminal(line);
    // One that waits for a key would wait forever.
    let (id, (done, is_done)) = (shell.id().to_string(), mpsc::channel::<()>());
    let guard = thread::spawn(move || {
        if is_done.recv_timeout(Duration::from_secs(30)) == Err(RecvTimeoutError::Timeout) {
            Command::new("/bin/kill").arg(id).status().unwrap();
        }
    });
    let mut shown = Vec::new();
    for (text, keys) in steps {
        assert!(
            wait_for(&mut shell, text, &mut shown),
            "no {text:?}: {}",
            end(&shown)
        );
        type_keys(&mut shell, keys);
    }
    wait_for(&mut shell, "never shown", &mut shown);
    drop(done);
    guard.join().unwrap();
    assert!(shell.wait().unwrap().success(), "stopped: {}", end(&shown));
    let shown = seen(&shown);
    let settings = |line: Option<&str>| {
        let line = line.unwrap().trim_start_matches("^D\u{8}\u{8}").to_string();
        let (start, rest) = line.split_once("lflag=").expect(&line);
        let (flags, end) = rest.split_once(':').unwrap();
        // macOS notes there for itself to look again at what is typed, after any program like this.
        const PENDIN: u32 = 0x2000_0000;
        let flags = u32::from_str_radix(flags, 16).unwrap() & !PENDIN;
        format!("{start}lflag={flags:x}:{end}")
    };
    let (before, after) = (
        settings(shown.lines().next()),
        settings(shown.lines().last()),
    );
    (shown, before, after)
}

fn seen(shown: &[u8]) -> String {
    String::from_utf8_lossy(shown).replace('\r', "")
}

/// The last of it, to see where it was stopped.
fn end(shown: &[u8]) -> String {
    seen(&shown[shown.len().saturating_sub(1500)..])
}

fn type_keys(shell: &mut Child, keys: &str) {
    let stdin = shell.stdin.as_mut().unwrap();
    stdin.write_all(keys.as_bytes()).unwrap();
}

#[test]
fn without_a_terminal_it_prints_the_help() {
    let machine = Machine::new();
    let help = said(machine.one(&[]));
    assert_eq!(help, said(machine.one(&["help"])));
    assert!(help.starts_with("one  "), "{help}");
    // `one >file` isn't for the menu either, nor is a terminal that can only print.
    for line in ["one | cat", "TERM=dumb one"] {
        let mut shell = machine.line_in_terminal(line);
        let mut shown = Vec::new();
        wait_for(&mut shell, "never shown", &mut shown);
        assert!(seen(&shown).ends_with(&help), "{line}: {}", seen(&shown));
    }
}

#[test]
fn switches_and_leaves_the_terminal_as_it_was() {
    let machine = Machine::synced().with_defaults();
    let steps = [
        ("Send changes", "\r"),
        ("one of 49", "nord\r"),
        ("back to the menu", "\u{1b}"),
        ("find one of 50", "\u{1b}"),
        ("Send changes", "q"),
    ];
    let (shown, before, after) = use_menu(&machine, &steps);
    assert_eq!(before, after);
    assert_eq!(machine.setup.choice(&THEME).unwrap().now(), Some("nord"));
    // What came of it is there once the menu is gone.
    let (menu, rest) = shown.rsplit_once(LEAVE).unwrap();
    assert!(
        rest.starts_with("one theme nord\nnord, on this machine only\n"),
        "{rest}"
    );
    assert!(rest.contains("\ncode 0\n"), "{rest}");
    assert_eq!(menu.matches("\u{1b}[?1049h").count(), 1);
}

#[test]
fn ctrl_c_leaves_the_terminal_as_it_was() {
    let machine = Machine::synced().with_defaults();
    let (shown, before, after) = use_menu(&machine, &[("Send changes", "\u{3}")]);
    assert_eq!(before, after);
    let (_, rest) = shown.rsplit_once(LEAVE).unwrap();
    assert!(rest.contains("code 130\n"), "{rest}");
}

#[test]
fn comes_back_after_an_install_that_took_the_terminal() {
    let machine = Machine::synced().with_defaults();
    fs::rename(machine.path("bin/brew"), machine.path("bin/usual-brew")).unwrap();
    // An interactive bash makes itself the one that has the terminal, and doesn't give it back.
    let script = "bash --norc -i -c 'sleep 0.1'\nexec usual-brew \"$@\"";
    machine.program("brew", script);
    let steps = [
        ("Send changes", "j\r"),
        ("find one of", "hack\r"),
        ("leave all as it is", "\r"),
        ("Any key: back to the menu", " "),
        ("back to the menu", "\r"),
        ("Send changes", "q"),
    ];
    let (shown, before, after) = use_menu(&machine, &steps);
    assert_eq!(before, after);
    assert!(shown.contains("code 0\n"), "{shown}");
}

#[test]
fn a_terminal_app_gets_installed_and_the_look() {
    let machine = Machine::synced().with_defaults();
    write(&machine.setup.folder.join("theme"), "nord\n");
    let steps = [
        ("Send changes", "jjjjj\r"),
        ("not here", "j\r"),
        ("leave all as it is", "\r"),
        ("Any key: back to the menu", " "),
        ("back to the menu", "\r"),
        ("Send changes", "q"),
    ];
    let (shown, before, after) = use_menu(&machine, &steps);
    assert_eq!(before, after);
    let choice = machine.setup.choice(&TERMINAL).unwrap();
    assert_eq!(choice.own.as_deref(), Some("ghostty"));
    for said in [
        "one terminal ghostty\nGhostty isn't here yet. Homebrew installs it now",
        "To open Ghostty: open -a Ghostty",
    ] {
        assert!(shown.contains(said), "no {said:?}: {shown}");
    }
    let theme = machine.home(".config/ghostty/themes/one-terminal");
    assert!(fs::read_to_string(theme).unwrap().contains("#2e3440"));
}

#[test]
fn an_install_and_a_question_get_the_usual_terminal() {
    let machine = Machine::synced().with_defaults();
    let steps = [
        ("Send changes", "j\r"),
        ("find one of", "hack\r"),
        ("leave all as it is", "\r"),
        // The menu is gone by then, and back after any key.
        ("Any key: back to the menu", " "),
        ("back to the menu", "\r"),
        // The last row: `one push`, which asks about the font.
        ("Send changes", "\u{1b}[F\r"),
        ("[y/n] ", "n\n"),
        ("Any key: back to the menu", " "),
        ("Send changes", "q"),
    ];
    let (shown, before, after) = use_menu(&machine, &steps);
    assert_eq!(before, after);
    assert_eq!(
        machine.setup.choice(&FONT).unwrap().own.as_deref(),
        Some("hack")
    );
    let said = |text: &str| {
        let mut parts = shown.split("\u{1b}[?1049h").skip(1);
        parts.any(|part| {
            part.split_once(LEAVE)
                .is_some_and(|(_, said)| said.contains(text))
        })
    };
    assert!(said("one font hack\nHack isn't here yet"), "{shown}");
    assert!(
        said("one push\nThis machine has a font of its own, hack"),
        "{shown}"
    );
}
