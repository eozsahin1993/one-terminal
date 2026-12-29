//! `one editor`, run as a program in a throwaway home, with stand-ins for Homebrew and the editors.
//! The colors are looked at in the real Vim and Neovim.

mod common;

use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::Path;

use common::{Machine, complaint, said, write};
use one_terminal::core::Editor;

const NEOVIMS: &str = ".config/nvim";

/// A machine with all that `one init` puts there, and a Neovim.
fn machine() -> Machine {
    let machine = Machine::new().with_defaults();
    machine.program("nvim", "");
    said(machine.one(&["theme", "nord"]));
    machine.calls();
    machine
}

fn installs(machine: &Machine) -> Vec<String> {
    let mut calls = machine.calls();
    calls.retain(|call| call.starts_with("brew"));
    calls
}

fn read(machine: &Machine, name: &str) -> String {
    fs::read_to_string(machine.home(name)).unwrap()
}

/// All files in a folder, with their texts.
fn all(folder: &Path) -> BTreeMap<String, String> {
    let mut found = BTreeMap::new();
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            found.extend(all(&path));
        } else {
            let text = fs::read_to_string(&path).unwrap();
            found.insert(path.display().to_string(), text);
        }
    }
    found
}

#[test]
fn lists_the_editors() {
    let machine = machine();
    let list = said(machine.one(&["editor"]));
    assert_eq!(
        list,
        "lazyvim\nneovim\nvim\nhelix\nvscode\nzed\n\nnow: lazyvim, which `one` starts with\n"
    );
    let json = said(machine.one(&["editor", "--json"]));
    assert_eq!(
        json,
        "{\"editor\":\"lazyvim\",\"own_editor\":null,\"shared_editor\":null,\
         \"editors\":[\"lazyvim\",\"neovim\",\"vim\",\"helix\",\"vscode\",\"zed\"]}\n"
    );
    let why = complaint(machine.one(&["editor", "emacs"]));
    assert_eq!(why, "one: no editor \"emacs\". See them all: one editor\n");
    assert_eq!(machine.calls(), [""; 0]);
}

#[test]
fn installs_only_the_one_that_is_picked() {
    let machine = machine();
    for tool in ["neovim", "tree-sitter-cli"] {
        machine.uninstall(tool);
    }
    write(&machine.path("cellar/helix"), "");
    let switched = said(machine.one(&["editor", "helix"]));
    assert_eq!(
        switched,
        "Helix isn't here yet. Homebrew installs it now: helix\n\
         helix, on this machine only\n\
         New windows have it: `n`, git and all else that opens an editor. In this one: exec zsh\n"
    );
    assert_eq!(installs(&machine), ["brew install helix"]);
    // Its settings are the person's from here on, and the theme in them is ours.
    assert!(read(&machine, ".config/helix/config.toml").contains("theme = \"one-terminal\"\n"));
    let theme = ".config/helix/themes/one-terminal.toml";
    assert!(read(&machine, theme).contains("bg = \"#2e3440\"\n"));
    let undo = read(&machine, ".local/state/one/undo");
    let notes = "\n## The editor\n\nrm ~/.config/helix/config.toml\n\
                 rm ~/.config/helix/themes/one-terminal.toml\n";
    assert!(undo.contains(notes), "{undo}");
    assert!(undo.contains("helix"), "{undo}");
    // Neovim isn't missed.
    fs::remove_file(machine.path("bin/nvim")).unwrap();
    let status = machine.status();
    assert!(
        status.contains("editor   helix\ntools    all installed\n"),
        "{status}"
    );
    let switched = said(machine.one(&["theme", "vesper"]));
    assert!(
        switched.contains("Helix        switched. In open windows: :config-reload\n"),
        "{switched}"
    );
    assert!(!switched.contains("Vim"), "{switched}");
    assert!(!switched.contains("Neovim"), "{switched}");
    assert!(read(&machine, theme).contains(": vesper\n"));

    // Those with windows of their own have no theme of ours.
    for (name, tool) in [("vscode", "visual-studio-code"), ("zed", "zed")] {
        said(machine.one(&["editor", name]));
        assert_eq!(installs(&machine), [format!("brew install {tool}")]);
    }
    // Back, with all that LazyVim takes.
    let switched = said(machine.one(&["editor", "lazyvim"]));
    assert!(
        switched.starts_with(
            "LazyVim isn't here yet. Homebrew installs it now: neovim, tree-sitter-cli\n"
        ),
        "{switched}"
    );
}

#[test]
fn one_that_cant_be_installed_changes_nothing() {
    let machine = machine();
    write(&machine.path("no-network"), "");
    let why = complaint(machine.one(&["editor", "helix"]));
    assert!(
        why.ends_with(
            "one: Helix isn't installed, so the editor stays as it was. To try again: one editor helix\n"
        ),
        "{why}"
    );
    // Their own command is enough, however it came.
    machine.program("code", "");
    said(machine.one(&["editor", "vscode"]));
    said(machine.one(&["editor", "shared"]));
    fs::remove_file(machine.path("bin/code")).unwrap();
    assert!(!machine.calls().concat().contains("visual-studio-code"));
    // Homebrew takes no app that is there already.
    let why = complaint(machine.one(&["editor", "vscode"]));
    assert!(
        why.contains("VS Code can install `code` itself, from its command palette"),
        "{why}"
    );
    assert!(!machine.setup.state.join("editor").exists());
    assert!(!machine.home(".config/helix").exists());
}

/// start.zsh can't ask `one`: that would take longer than all the rest it does.
#[test]
fn the_shell_has_the_same_list() {
    let machine = machine();
    for editor in Editor::all() {
        let program = editor.command.split(' ').next().unwrap();
        machine.program(program, "echo \"$0 $*\"");
        write(
            &machine.setup.folder.join("editor"),
            &format!("# a comment\n{} # and one more\n", editor.name),
        );
        let shown = machine.zsh("print -r - $EDITOR; n a", true);
        let (value, runs) = shown.split_once('\n').unwrap();
        assert_eq!(value, editor.command);
        // Whoever types `n` doesn't wait for a window.
        assert!(runs.ends_with(&format!("/{program} a\n")), "{runs}");
    }
    // This machine's own wins.
    write(&machine.setup.state.join("editor"), "vim\n");
    assert_eq!(machine.zsh("print -r - $EDITOR", true), "vim\n");
    // One that isn't installed, as after a pull, is no use: Neovim, and without that Vim.
    write(&machine.setup.state.join("editor"), "helix\n");
    fs::remove_file(machine.path("bin/hx")).unwrap();
    for there in ["nvim", "vim"] {
        let shown = machine.zsh("print -r - $EDITOR; n a", true);
        assert!(shown.starts_with(&format!("{there}\n")), "{shown}");
        assert!(shown.ends_with(&format!("/{there} a\n")), "{shown}");
        fs::remove_file(machine.path("bin").join(there)).unwrap();
    }
}

#[test]
fn the_keys_stay_as_they_are() {
    // What macOS and the person have set before ours, and what comes after it
    let zshrc = "bindkey '^[[1;5C' forward-word\nbindkey '^X^Z' beep\n";
    let machine = Machine::new();
    write(&machine.home(".zshrc"), zshrc);
    let machine = machine.with_defaults();
    machine.program("nvim", "");
    let keys = "print -r - $EDITOR; bindkey -lL main; bindkey -L | grep -v self-insert";
    let first = machine.zsh(keys, true);
    assert!(
        first.starts_with("nvim\nbindkey -A emacs main\n"),
        "{first}"
    );
    assert!(first.contains("\"^X^Z\" beep\n"), "{first}");
    // In a shell inside it, and one in that
    let inside = format!("zsh -i -c {keys:?}");
    let inside = inside.replace('$', "\\$");
    assert_eq!(machine.zsh(&inside, true), first);
    assert_eq!(
        machine.zsh("zsh -i -c \"zsh -i -c 'bindkey -lL main'\"", true),
        "bindkey -A emacs main\n"
    );

    // Those who chose vi's keep them, also if they do it later than the shell around this one.
    let main = "print -r - ${EDITOR}; bindkey -lL main";
    let vis = "nvim\nbindkey -A viins main\n";
    let add = |line: &str| {
        write(
            &machine.home(".zshrc"),
            &(line.to_string() + &rest(&machine)),
        )
    };
    let once = |line: &str| format!("{line}; zsh -i -c '{main}'");
    let before = read(&machine, ".zshrc");
    let shown = machine.zsh(&once("print 'bindkey -v' >~/.zshrc.new; cat ~/.zshrc >>~/.zshrc.new; mv ~/.zshrc.new ~/.zshrc"), true);
    assert_eq!(shown, vis);
    assert_eq!(machine.zsh(&once(main), true), vis.repeat(2));
    write(&machine.home(".zshrc"), &before);
    add("source ~/.keys\n");
    write(&machine.home(".keys"), "bindkey -v\n");
    assert_eq!(machine.zsh(&once(main), true), vis.repeat(2));
}

/// tmux looks for a "vi" in EDITOR too. There is none to download for these tests, so without one
/// it's only tests/new-mac/ that looks at this.
#[test]
fn tmux_keeps_its_keys() {
    let machine = Machine::new().with_defaults();
    let path = env::var_os("PATH").unwrap();
    if !env::split_paths(&path).any(|folder| folder.join("tmux").is_file()) {
        return;
    }
    assert!(machine.use_tool("tmux"));
    let keys = |env: &str| {
        let line = format!(
            "unset TMUX VISUAL EDITOR _ONE_EDITOR; export TERM=xterm-256color {env}; \
             tmux -S ~/tmux.sock -f ~/.config/tmux/tmux.conf new -d 'sleep 20' \\; show -gv status-keys; \
             tmux -S ~/tmux.sock kill-server"
        );
        said(machine.shell(&line))
    };
    assert_eq!(keys("A=1"), "emacs\n");
    assert_eq!(keys("EDITOR=nvim _ONE_EDITOR='emacs nvim'"), "emacs\n");
    // Theirs
    assert_eq!(keys("EDITOR=nvim"), "vi\n");
    // Also if they set it after ours
    assert_eq!(keys("EDITOR=vim _ONE_EDITOR='emacs nvim'"), "vi\n");
    assert_eq!(
        keys("VISUAL=vi EDITOR=nvim _ONE_EDITOR='emacs nvim'"),
        "vi\n"
    );
}

fn rest(machine: &Machine) -> String {
    read(machine, ".zshrc")
}

#[test]
fn an_editor_that_someone_has_set_wins() {
    let machine = machine();
    machine.program("emacs", "");
    write(
        &machine.home(".zshrc"),
        "export EDITOR='emacs -nw'\nsource ~/.config/one/shell.zsh\n",
    );
    let shown = "print -r - $EDITOR; print -r - $functions[n]";
    let shown = machine.zsh(shown, true);
    assert!(shown.starts_with("emacs -nw\n"), "{shown}");
    assert!(shown.contains("nvim"), "{shown}");
    let mut one = machine.command(&["editor"]);
    let list = said(one.env("EDITOR", "emacs -nw").output().unwrap());
    let wins = "You have set EDITOR to emacs -nw yourself, so git and the like open that. \
                `n` opens LazyVim\n";
    assert!(list.ends_with(wins), "{list}");
    // The one that ours has set isn't theirs, also when it's from before a switch.
    let mut one = machine.command(&["editor", "vim"]);
    let ours = [("EDITOR", "nvim"), ("_ONE_EDITOR", "emacs nvim")];
    let switched = said(one.envs(ours).output().unwrap());
    assert!(!switched.contains("You have set"), "{switched}");
}

#[test]
fn between_lazyvim_and_neovim_nothing_is_lost() {
    let machine = machine();
    for (name, text) in [
        ("init.lua", "-- mine\n"),
        ("lua/plugins/mine.lua", "return {}\n"),
        ("lazy-lock.json", "{ \"mine\": {} }\n"),
    ] {
        let file = machine.home(NEOVIMS).join(name);
        let ours = fs::read_to_string(&file).unwrap_or_default();
        write(&file, &(ours + text));
    }
    write(
        &machine.home(".local/share/nvim/lazy/mine/init.lua"),
        "mine\n",
    );
    let files = || {
        (
            all(&machine.home(NEOVIMS)),
            all(&machine.home(".local/share/nvim")),
        )
    };
    let before = files();
    let switched = said(machine.one(&["editor", "neovim"]));
    assert_eq!(
        switched,
        "neovim, on this machine only\n\
         New windows have it: `n`, git and all else that opens an editor. In this one: exec zsh\n"
    );
    assert_eq!(files(), before);
    said(machine.one(&["editor", "lazyvim"]));
    assert_eq!(files(), before);
    // Without a font or an editor to install, or one of the other apps to change
    assert_eq!(machine.calls(), [""; 0]);
}

#[test]
fn a_setup_of_ones_own_stays() {
    let machine = Machine::new();
    write(&machine.home(".config/nvim/init.lua"), "-- mine\n");
    write(&machine.home(".vimrc"), "set number\n");
    let machine = machine.with_defaults();
    said(machine.one(&["theme", "nord"]));
    let why = complaint(machine.one(&["editor", "lazyvim"]));
    assert!(
        why.starts_with(
            "one: Neovim has your own setup, ~/.config/nvim. `one` leaves that as it is, so the \
             editor stays as it was."
        ),
        "{why}"
    );
    assert!(!machine.setup.state.join("editor").exists());
    for editor in ["neovim", "shared"] {
        let switched = said(machine.one(&["editor", editor]));
        assert!(
            switched.ends_with(
                "Neovim has your own setup, ~/.config/nvim. `one` leaves that as it is\n"
            ),
            "{switched}"
        );
    }
    let switched = said(machine.one(&["editor", "vim"]));
    assert!(
        switched.contains(
            "Vim          left as it is: you have settings of your own for it\n             \
             To give it the theme, add this line to them: source ~/.local/share/one/defaults/vim/theme.vim\n"
        ),
        "{switched}"
    );
    assert_eq!(read(&machine, ".vimrc"), "set number\n");
    assert_eq!(read(&machine, ".config/nvim/init.lua"), "-- mine\n");
}

/// What the real one shows of a group.
fn color(machine: &Machine, vim: &str, group: &str, what: &str) -> String {
    let script = format!(
        "call writefile([get(g:, 'colors_name', ''), \
         synIDattr(synIDtrans(hlID('{group}')), '{what}', 'gui')], expand('~/shown')) | qa!"
    );
    // Vim waits for a terminal to answer. Its own `-es` reads no vimrc.
    let line = format!(
        "TERM=xterm-256color COLORTERM=truecolor {vim} -c {script:?} </dev/null >/dev/null 2>&1; \
         cat ~/shown; rm ~/shown"
    );
    said(machine.shell(&line))
}

#[test]
fn vim_and_plain_neovim_have_the_theme() {
    let machine = Machine::new().with_defaults();
    said(machine.one(&["theme", "nord"]));
    said(machine.one(&["editor", "vim"]));
    let vim = "/usr/bin/vim";
    if Path::new(vim).exists() {
        assert_eq!(
            color(&machine, vim, "Normal", "bg#"),
            "one-terminal\n#2e3440\n"
        );
        said(machine.one(&["theme", "vesper"]));
        assert_eq!(
            color(&machine, vim, "Normal", "bg#"),
            "one-terminal\n#101010\n"
        );
    }
    if !machine.use_tool("nvim") {
        return;
    }
    // Nothing may come over the network, and none of LazyVim be there.
    machine.program("git", "echo git >>~/fetched; exit 1");
    said(machine.one(&["editor", "neovim"]));
    said(machine.one(&["theme", "tokyo-night"]));
    assert_eq!(
        color(&machine, "nvim --headless", "Normal", "bg#"),
        "one-terminal\n#1a1b26\n"
    );
    assert!(!machine.home("fetched").exists());
    assert!(!machine.home(".config/nvim/lazy-lock.json").exists());
    // An open one follows.
    let line = "nvim --headless -c 'lua vim.defer_fn(function() vim.fn.system(\"one theme nord\") end, 100) \
                vim.wait(5000, function() return vim.g.one_terminal_colors.bg == \"#2e3440\" end) \
                io.stdout:write(vim.g.one_terminal_colors.bg)' +qa";
    machine.program(
        "one",
        &format!("exec {:?} \"$@\"", env!("CARGO_BIN_EXE_one")),
    );
    assert_eq!(said(machine.shell(line)), "#2e3440");
}

#[test]
fn an_editor_for_all_machines() {
    let first = Machine::synced().with_defaults();
    let second = first.next().with_defaults();
    if !first.use_chezmoi() || !second.use_chezmoi() {
        return;
    }
    let typed = |machine: &Machine, args: &[&str], answers: &str| {
        let (shown, code) = machine.typed(args, answers);
        assert_eq!(code, 0, "{args:?}: {shown}");
        shown
    };
    typed(&second, &["pull"], "y\n");
    said(first.one(&["editor", "helix"]));
    write(
        &first.home(".config/helix/config.toml"),
        "theme = \"one-terminal\"\n[editor]\nline-number = \"relative\"\n",
    );
    let shown = typed(&first, &["push"], "y\ny\n");
    assert!(
        shown.contains(
            "This machine has an editor of its own, helix. Make it the editor of all your machines?"
        ),
        "{shown}"
    );
    assert_eq!(read(&first, ".config/one/editor"), "helix\n");
    second.calls();
    let shown = typed(&second, &["pull"], "y\ny\n");
    assert!(
        shown.contains("editor: helix, once it's installed here\n"),
        "{shown}"
    );
    assert!(
        shown.contains("Missing here: helix. Install with Homebrew?"),
        "{shown}"
    );
    assert!(
        shown.contains("editor: helix, as on the other machines\nNew windows have it"),
        "{shown}"
    );
    assert!(read(&second, ".config/helix/config.toml").contains("relative"));
    assert!(
        second
            .home(".config/helix/themes/one-terminal.toml")
            .exists()
    );
    // Its own again, and back
    said(second.one(&["editor", "vim"]));
    assert!(
        second
            .status()
            .contains("vim on this machine, helix on the others")
    );
    let back = said(second.one(&["editor", "shared"]));
    assert!(
        back.starts_with("helix, as on the other machines\n"),
        "{back}"
    );
    typed(&second, &["back"], "y\n");
    assert!(!second.home(".config/one/editor").exists());
}
