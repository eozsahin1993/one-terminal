//! The settings that come with `one`, in the real tools. The other tests have stand-ins for them.

mod common;

use std::fs;

use common::Machine;

#[test]
fn a_shell_with_the_real_tools() {
    let machine = Machine::new().with_defaults();
    let tools = ["starship", "fzf", "zoxide"];
    if !tools.iter().all(|tool| machine.use_tool(tool)) {
        return;
    }
    // Nothing on stderr either: `zsh` sees to that.
    let shown =
        "whence -w z; bindkey '^R'; print -r - ${PROMPT:+a prompt}; starship prompt | wc -l";
    let shown = machine.zsh(shown, true);
    let lines: Vec<_> = shown.lines().map(str::trim).collect();
    assert_eq!(lines[..2], ["z: function", "\"^R\" fzf-history-widget"]);
    assert_eq!(lines[2], "a prompt");
    // Two lines, and an empty one before them. A setting that starship doesn't know is a warning.
    let warnings = machine.zsh("starship prompt 2>&1 >/dev/null", false);
    assert_eq!(warnings, "");
}

#[test]
fn neovim_starts_without_a_network() {
    let machine = Machine::new().with_defaults();
    if !machine.use_tool("nvim") {
        return;
    }
    // Its plugins come over the network with git: no test does that.
    machine.program("git", "echo no network >&2; exit 1");
    let line = "nvim --headless '+lua print(vim.fn.exists(\":Lazy\"))' +qa 2>&1";
    let said = machine.zsh(line, false);
    assert!(said.contains("so this is plain Neovim"), "{said}");
    assert!(said.contains("no network"), "{said}");
    assert!(!said.contains("Error"), "{said}");
    assert!(said.trim_end().ends_with('0'), "{said}");
    // The versions that `one` was tested with are there for the next start.
    let lock = fs::read_to_string(machine.home(".config/nvim/lazy-lock.json")).unwrap();
    assert!(lock.contains("LazyVim"));
}
