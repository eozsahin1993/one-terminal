//! The tools that only come once someone types their name, in a real zsh in a terminal.

mod common;

use std::fs;

use common::{Machine, ended, said, wait_for_question, write};
use one_terminal::core::LATER_TOOLS;

/// A machine that has none of them, and gets a btop and a tldr that say what they were asked.
fn without() -> Machine {
    let machine = Machine::new().with_defaults();
    for later in LATER_TOOLS {
        machine.uninstall(later.tool);
    }
    fs::create_dir(machine.path("cellar")).unwrap();
    for name in ["btop", "tldr"] {
        machine.program(name, &format!("echo \"this is {name} $*\""));
        let (from, to) = (format!("bin/{name}"), format!("cellar/{name}"));
        fs::rename(machine.path(&from), machine.path(&to)).unwrap();
    }
    machine
}

/// What a line shows in a terminal, with this answer to its first question.
fn typed(machine: &Machine, line: &str, answer: &str) -> String {
    let mut zsh = machine.zsh_in_terminal(line);
    let mut shown = Vec::new();
    if wait_for_question(&mut zsh, &mut shown) {
        use std::io::Write;
        let keys = format!("{answer}\n");
        zsh.stdin
            .as_mut()
            .unwrap()
            .write_all(keys.as_bytes())
            .unwrap();
    }
    String::from_utf8(shown).unwrap().replace('\r', "") + &ended(zsh).0
}

fn installs(machine: &Machine) -> Vec<String> {
    let mut calls = machine.calls();
    calls.retain(|call| call.starts_with("brew"));
    calls
}

#[test]
fn one_comes_when_it_is_first_used() {
    let machine = without();
    let shown = typed(&machine, "btop -t 'a b'; echo code $?", "n");
    assert!(
        shown.contains("btop isn't here yet: about 1 MB, with Homebrew. Install it now? [y/n] ")
            && shown.contains("nothing was installed\ncode 127\n"),
        "{shown}"
    );
    assert_eq!(installs(&machine), [""; 0]);

    let shown = typed(&machine, "btop -t 'a b'; echo code $?; btop again", "y");
    assert!(
        shown.contains("this is btop -t a b\ncode 0\nthis is btop again\n"),
        "{shown}"
    );
    assert_eq!(installs(&machine), ["brew install btop"]);
    let undo = fs::read_to_string(machine.home(".local/state/one/undo")).unwrap();
    assert!(undo.contains("brew uninstall btop\n"), "{undo}");
    assert!(
        machine
            .status()
            .contains("later    lazygit, fastfetch, tmux, tldr, ")
    );
}

/// Homebrew has it by another name.
#[test]
fn one_with_another_name() {
    let machine = without();
    let shown = typed(&machine, "tldr tar", "y");
    assert!(shown.contains("tldr isn't here yet: about 1 MB"), "{shown}");
    assert!(shown.ends_with("this is tldr tar\n"), "{shown}");
    assert_eq!(installs(&machine), ["brew install tlrc"]);
}

#[test]
fn mise_is_loaded_where_it_is() {
    let machine = Machine::new().with_defaults();
    let shown = |zsh: &str| machine.zsh(zsh, true);
    assert_eq!(shown("print -r - ${+LOADED}"), "0\n");
    // Its lines have the PATH of the shell that asks, so they aren't for another one.
    machine.program(
        "mise",
        "echo \"export LOADED='$*' SEEN='$PATH'; mise() { :; }\"",
    );
    for folder in ["/one", "/other"] {
        write(&machine.home(".zshenv"), &format!("path+=({folder})\n"));
        let said = shown("print -r - $LOADED $SEEN");
        assert!(said.starts_with("activate zsh "), "{said}");
        assert!(said.contains(folder), "{said}");
    }
    // Whoever loads it already
    let zshrc = machine.home(".zshrc");
    let ours = fs::read_to_string(&zshrc).unwrap();
    write(&zshrc, &format!("mise() {{ :; }}\n{ours}"));
    assert_eq!(shown("print -r - ${+LOADED}"), "0\n");
}

#[test]
fn short_commands_ask_only_once() {
    let machine = without();
    for line in ["lg", "t"] {
        let shown = typed(&machine, line, "n");
        assert_eq!(shown.matches("isn't here yet").count(), 1, "{shown}");
    }
}

#[test]
fn where_nobody_can_answer_it_fails_as_always() {
    let machine = without();
    let missing = "command not found: btop";
    for line in ["btop | cat", "echo \"$(btop)\"", "btop </dev/null"] {
        let shown = typed(&machine, line, "y");
        assert!(shown.contains(missing), "{line}: {shown}");
        assert!(!shown.contains("isn't here yet"), "{line}: {shown}");
    }
    let shown = typed(&machine, "nonsense; echo code $?", "y");
    assert!(
        shown.contains("zsh: command not found: nonsense\ncode 127"),
        "{shown}"
    );
    let shown = machine.zsh("eval btop 2>&1; true", false);
    assert!(shown.contains(missing), "{shown}");
    assert_eq!(installs(&machine), [""; 0]);
}

#[test]
fn a_handler_of_their_own_stays() {
    for theirs_first in [true, false] {
        let machine = without();
        let zshrc = machine.home(".zshrc");
        let ours = fs::read_to_string(&zshrc).unwrap();
        let theirs = "command_not_found_handler() { echo \"mine: $1\"; }\n";
        let text = if theirs_first {
            theirs.to_string() + &ours
        } else {
            ours + theirs
        };
        write(&zshrc, &text);
        let shown = typed(&machine, "btop", "y");
        assert!(shown.ends_with("mine: btop\n"), "{shown}");
    }
}

#[test]
fn all_of_them_at_once() {
    let machine = without();
    let (shown, code) = machine.typed(&["tools"], "y\n");
    assert!(
        code == 0
            && shown.starts_with(
                "gh, lazygit, btop, fastfetch, tmux, tldr, dust, lazydocker, mise aren't here yet: \
                 about 153 MB, with Homebrew. \
                 Install them now?"
            ),
        "{shown}"
    );
    assert_eq!(
        installs(&machine),
        ["brew install gh lazygit btop fastfetch tmux tlrc dust lazydocker mise"]
    );
    assert_eq!(
        said(machine.one(&["tools"])),
        "all tools are here already\n"
    );
    assert_eq!(
        said(machine.one(&["tools", "btop"])),
        "btop is here already\n"
    );
    assert!(!machine.status().contains("later"));
    assert_eq!(machine.one(&["tools", "htop"]).status.code(), Some(1));
}

/// What someone has in their own list is no extra, and Heel runs gh by itself.
#[test]
fn what_someone_picks_comes_at_once() {
    let machine = without();
    write(&machine.home(".config/one/tools"), "btop\n");
    let status = machine.status();
    assert!(status.contains("missing: gh, btop  (one init)"), "{status}");
    assert!(
        status.contains("later    lazygit, fastfetch, tmux, tldr, "),
        "{status}"
    );
}

#[test]
fn the_shell_has_the_same_list() {
    let names: Vec<&str> = LATER_TOOLS.iter().map(|later| later.command).collect();
    let shell = include_str!("../defaults/share/start.zsh");
    assert!(shell.contains(&format!("$1 == ({}) ", names.join("|"))));
}
