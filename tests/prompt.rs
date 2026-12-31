//! `one prompt`, run as a program in a throwaway home.

mod common;

use std::fs;

use common::{Machine, complaint, said, write};
use one_terminal::core::Prompt;
use one_terminal::core::defaults::put_ours;

const FILE: &str = ".local/share/one/defaults/starship.toml";
const THEIRS: &str = ".config/one/starship.toml";

/// The prompt that the settings of `one` have on this machine.
fn prompt(machine: &Machine) -> &'static str {
    let text = fs::read_to_string(machine.home(FILE)).unwrap();
    let prompt = Prompt::all().find(|prompt| prompt.text == text);
    prompt.expect("it's one of ours").name
}

#[test]
fn lists_the_prompts() {
    let machine = Machine::synced().with_defaults();
    let list = said(machine.one(&["prompt"]));
    assert!(list.starts_with("blocks     as two-lines, "), "{list}");
    assert!(
        list.ends_with("\n\nnow: two-lines, which `one` starts with\n"),
        "{list}"
    );
    let json = said(machine.one(&["prompt", "--json"]));
    assert_eq!(
        json,
        "{\"prompt\":\"two-lines\",\"own_prompt\":null,\"shared_prompt\":null,\
         \"prompts\":[\"blocks\",\"omarchy\",\"plain\",\"two-lines\"],\"prompt_file\":null}\n"
    );
    assert_eq!(
        complaint(machine.one(&["prompt", "plane"])),
        "one: no prompt \"plane\". See them all: one prompt\n"
    );
}

#[test]
fn switches_only_the_prompt() {
    // Without a theme too: it has the terminal's own colors.
    let machine = Machine::new().with_defaults();
    put_ours(&machine.setup).unwrap();
    let switched = said(machine.one(&["prompt", "blocks"]));
    assert_eq!(
        switched,
        "blocks, on this machine only\n\
         starship     switched, open windows too, from their next prompt\n"
    );
    assert_eq!(prompt(&machine), "blocks");
    // It's how this version of `one` has its settings, and nothing to update.
    let status = machine.status();
    assert!(status.contains("prompt   blocks\n"), "{status}");
    assert!(!status.contains("defaults"), "{status}");
    assert!(!put_ours(&machine.setup).unwrap());
    // The same file as before: that is why open windows follow.
    let file = machine.zsh("print $STARSHIP_CONFIG", false);
    assert!(file.ends_with(&format!("/{FILE}\n")), "{file}");

    let again = said(machine.one(&["prompt", "blocks"]));
    assert!(again.contains("starship     has it already\n"), "{again}");
    said(machine.one(&["theme", "nord"]));
    assert_eq!(prompt(&machine), "blocks");
    machine.calls();
    let switched = said(machine.one(&["prompt", "shared"]));
    assert!(
        switched.starts_with("two-lines, the prompt of your setup\n"),
        "{switched}"
    );
    assert_eq!(prompt(&machine), "two-lines");
    assert_eq!(machine.calls(), [""; 0]);
}

#[test]
fn a_prompt_of_their_own_wins() {
    let machine = Machine::new().with_defaults();
    write(&machine.home(THEIRS), "format = 'mine> '\n");
    let wins = "~/.config/one/starship.toml is your own, and wins until you move it away\n";
    let list = said(machine.one(&["prompt"]));
    assert!(list.ends_with(&format!("\nBut {wins}")), "{list}");
    let switched = said(machine.one(&["prompt", "plain"]));
    assert!(
        switched.ends_with(&format!("starship     stays as it is: {wins}")),
        "{switched}"
    );
    let json = said(machine.one(&["prompt", "--json"]));
    assert!(json.contains("starship.toml\"}"), "{json}");
    let text = fs::read_to_string(machine.home(THEIRS)).unwrap();
    assert_eq!(text, "format = 'mine> '\n");

    // Then it's this one, also in a new shell that was handed the other by herdr or an old window.
    fs::remove_file(machine.home(THEIRS)).unwrap();
    let shell = format!("STARSHIP_CONFIG=~/{THEIRS} zsh -ic 'print $STARSHIP_CONFIG'");
    let file = machine.zsh(&shell, false);
    assert!(file.ends_with(&format!("/{FILE}\n")), "{file}");
    assert_eq!(prompt(&machine), "plain");

    // One that they name themselves, wherever it is.
    write(&machine.home("dots/starship.toml"), "");
    let mut command = machine.command(&["prompt"]);
    command.env("STARSHIP_CONFIG", machine.home("dots/starship.toml"));
    let list = said(command.output().unwrap());
    assert!(
        list.contains("But ~/dots/starship.toml is your own"),
        "{list}"
    );
}

#[test]
fn before_one_init_and_after_a_change_by_hand() {
    let machine = Machine::new();
    let switched = said(machine.one(&["prompt", "plain"]));
    assert!(
        switched.contains("starship     has it after: one init\n"),
        "{switched}"
    );
    assert!(!machine.home(FILE).exists());

    let machine = machine.with_defaults();
    write(&machine.home(FILE), "format = 'by hand'\n");
    said(machine.one(&["prompt", "omarchy"]));
    assert_eq!(prompt(&machine), "omarchy");
    let kept = machine.setup.state.join("kept/1").join(FILE);
    assert_eq!(fs::read_to_string(kept).unwrap(), "format = 'by hand'\n");
}

#[test]
fn a_prompt_for_all_machines() {
    let first = Machine::synced().with_defaults();
    let second = first.next();
    if !first.use_chezmoi() || !second.use_chezmoi() {
        return;
    }
    let second = second.with_defaults();
    let typed = |machine: &Machine, args: &[&str], answers: &str| {
        let (shown, code) = machine.typed(args, answers);
        assert_eq!(code, 0, "{args:?}: {shown}");
        shown
    };
    typed(&second, &["pull"], "y\n");
    said(first.one(&["prompt", "plain"]));
    let shown = typed(&first, &["push"], "y\ny\n");
    assert!(
        shown.contains("This machine has a prompt of its own, plain. Make it the prompt of all"),
        "{shown}"
    );
    // It runs nothing, so nothing is asked.
    let shown = typed(&second, &["pull"], "");
    assert!(
        shown.contains("prompt: plain, as on the other machines\nstarship     switched"),
        "{shown}"
    );
    assert_eq!(prompt(&second), "plain");
    let shown = typed(&second, &["back"], "");
    assert!(
        shown.contains("prompt: two-lines, which `one` starts with\n"),
        "{shown}"
    );
    assert_eq!(prompt(&second), "two-lines");

    // One that only a newer `one` has, on the first machine.
    typed(&second, &["pull"], "");
    said(first.one(&["prompt", "shared"]));
    write(&first.home(".config/one/prompt"), "newer\n");
    typed(&first, &["push"], "y\ny\n");
    let shown = typed(&second, &["pull"], "y\n");
    let why =
        "no prompt \"newer\". See them all: one prompt. Until you pick one, it's two-lines here\n";
    assert!(shown.contains(why), "{shown}");
    assert_eq!(prompt(&second), "two-lines");
}
