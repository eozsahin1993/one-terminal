//! The settings that come with `one`, in the real tools. The other tests have stand-ins for them.

mod common;

use std::fs;

use common::{Machine, said};
use one_terminal::core::Prompt;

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
}

#[test]
fn every_prompt_in_the_real_starship() {
    let machine = Machine::new().with_defaults();
    if !machine.use_tool("starship") {
        return;
    }
    machine.zsh("git init -q -b main ~/site; print x >~/site/new", false);
    let shown = |options: &str| {
        let line = format!("cd ~/site; starship prompt {options} 2>&1");
        machine.zsh(&line, false)
    };
    for Prompt { name, sample, .. } in Prompt::all() {
        said(machine.one(&["prompt", name]));
        // A setting that starship doesn't know is a warning.
        assert_eq!(machine.zsh("starship prompt 2>&1 >/dev/null", false), "");
        let (good, bad) = (shown("--status 0"), shown("--status 1"));
        assert!(good.contains("site"), "{name}: {good}");
        assert_eq!(good.contains("main"), name != "plain", "{name}: {good}");
        assert_ne!(good, bad, "{name}");
        // The menu shows it as it is, after a command that took a while.
        let slow = shown("--status 0 --cmd-duration 6000");
        assert_eq!(slow.trim_start_matches('\n'), sample, "{name}: {slow:?}");
        // Only the terminal's 16 colors: others begin with 38 or 48.
        for code in good.split("\u{1b}[").skip(1) {
            let code = code.split('m').next().unwrap();
            let mut parts = code.split([';', ':']);
            assert!(
                !parts.any(|part| part == "38" || part == "48"),
                "{name}: {code}"
            );
        }
    }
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

#[test]
fn neovim_gets_the_versions_that_come_with_one() {
    let machine = Machine::new().with_defaults();
    if !machine.use_tool("nvim") {
        return;
    }
    // In place of git: each clone is a lazy.nvim that says which plugins are there before it
    // gets any itself. It keeps to our versions only if LazyVim, which names them, is.
    machine.program(
        "git",
        r#"case "$1" in
  clone) for to; do :; done
    mkdir -p "$to/lua/lazy"
    echo 'return { setup = function()
      local all = vim.fn.stdpath("data") .. "/lazy/"
      for _, name in ipairs({ "lazy.nvim", "LazyVim" }) do
        print(name .. " " .. vim.fn.readfile(all .. name .. "/version")[1])
      end
    end }' >"$to/lua/lazy/init.lua" ;;
  -C) echo "$5" >"$2/version" ;;
esac"#,
    );
    let said = machine.zsh("nvim --headless +qa 2>&1", false);
    let lock = fs::read_to_string(machine.home(".config/nvim/lazy-lock.json")).unwrap();
    for name in ["lazy.nvim", "LazyVim"] {
        let line = lock
            .lines()
            .find(|line| line.contains(&format!("\"{name}\"")))
            .unwrap();
        let version = line.split('"').nth(9).unwrap();
        assert!(said.contains(&format!("{name} {version}")), "{said}");
    }
}
