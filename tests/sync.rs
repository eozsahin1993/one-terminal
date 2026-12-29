//! `one diff`, `one push`, `one pull`, `one back` and plain `one add`, between two pretend machines with
//! a bare repo as their server. Above all: whatever goes wrong, no file is lost.

mod common;

use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::Path;
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use common::{Machine, ended, wait_for_question, write};
use one_terminal::core::THEME;

const TOOLS: &str = ".config/one/tools";
const SHELL: &str = ".config/one/shell.zsh";

/// Two machines that have the same setup, or None if there is no chezmoi to test with.
fn two() -> Option<(Machine, Machine)> {
    let first = Machine::synced();
    let second = first.next();
    if !first.use_chezmoi() || !second.use_chezmoi() {
        return None;
    }
    pull(&second);
    Some((first, second))
}

fn read(machine: &Machine, file: &str) -> String {
    fs::read_to_string(machine.home(file)).unwrap()
}

/// What it shows, if all goes well.
fn typed(machine: &Machine, args: &[&str], answers: &str) -> String {
    let (shown, code) = machine.typed(args, answers);
    assert_eq!(code, 0, "{args:?}: {shown}");
    shown
}

fn stopped(machine: &Machine, args: &[&str], answers: &str) -> String {
    let (shown, code) = machine.typed(args, answers);
    assert_eq!(code, 1, "{args:?}: {shown}");
    shown
}

fn pull(machine: &Machine) -> String {
    typed(machine, &["pull"], "y\n")
}

fn push(machine: &Machine) -> String {
    typed(machine, &["push"], "y\ny\n")
}

/// Every copy that `one` kept: its path without the folder's number, and its text.
fn kept(machine: &Machine) -> Vec<(String, String)> {
    let mut found = Vec::new();
    let mut folders = vec![machine.setup.state.join("kept")];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).into_iter().flatten() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else {
                let short = path.strip_prefix(machine.setup.state.join("kept")).unwrap();
                let short: std::path::PathBuf = short.iter().skip(1).collect();
                found.push((
                    short.to_str().unwrap().into(),
                    fs::read_to_string(&path).unwrap(),
                ));
            }
        }
    }
    found.sort();
    found
}

fn has_kept(machine: &Machine, file: &str, text: &str) -> bool {
    kept(machine).contains(&(file.to_string(), text.to_string()))
}

#[test]
fn a_change_goes_around() {
    let Some((first, second)) = two() else { return };
    assert_eq!(read(&second, ".config/one/theme"), "tokyo-night\n");
    assert!(read(&second, ".config/herdr/config.toml").contains("tokyo-night"));

    write(&first.home(SHELL), "alias g=git\n");
    write(&first.home(".ssh/config"), "Host x\n");
    write(&first.home("bin/go now"), "#!/bin/sh\n");
    write(&first.home(".config/one/empty"), "");
    let mode = |mode| fs::Permissions::from_mode(mode);
    fs::set_permissions(first.home(".ssh/config"), mode(0o600)).unwrap();
    fs::set_permissions(first.home("bin/go now"), mode(0o755)).unwrap();
    for file in [".ssh/config", "bin/go now"] {
        typed(&first, &["add", first.home(file).to_str().unwrap()], "");
    }
    let shown = push(&first);
    assert!(shown.contains("+ alias g=git"), "{shown}");
    assert!(shown.contains("~/bin/go now  (new, can be run)"), "{shown}");
    assert_eq!(typed(&first, &["diff"], ""), "nothing was changed here\n");

    fs::create_dir(second.home(".ssh")).unwrap();
    fs::set_permissions(second.home(".ssh"), mode(0o700)).unwrap();
    let shown = pull(&second);
    assert!(shown.contains("+ alias g=git"), "{shown}");
    assert_eq!(read(&second, SHELL), "alias g=git\n");
    assert_eq!(read(&second, ".config/one/empty"), "");
    let has = |file: &str| {
        fs::metadata(second.home(file))
            .unwrap()
            .permissions()
            .mode()
            & 0o777
    };
    assert_eq!(has(".ssh/config"), 0o600);
    assert_eq!(has(".ssh"), 0o700, "the folder is left as it was");
    assert_eq!(has("bin/go now"), 0o755);
    assert!(kept(&second).is_empty());
    assert!(second.status().ends_with("version  up to date\n"));
    assert!(pull(&second).ends_with("up to date\n"));

    // And gone again.
    fs::remove_file(second.home(SHELL)).unwrap();
    assert!(push(&second).contains("shell.zsh  (deleted)"));
    pull(&first);
    assert!(!first.home(SHELL).exists());
}

#[test]
fn no_commit_says_whose_it_is() {
    let machine = Machine::synced();
    write(&machine.home(TOOLS), "fd\n");
    push(&machine);
    let log = Command::new("git")
        .arg("--git-dir")
        .arg(machine.server())
        .args(["log", "-1", "--format=%an|%ae|%cn|%ce|%s"])
        .output()
        .unwrap();
    assert_eq!(
        String::from_utf8_lossy(&log.stdout),
        "one||one||Change tools\n"
    );
}

/// The trap: chezmoi's `re-add` after a `git pull` puts the old file back over the change of
/// another machine.
#[test]
fn both_changed_something() {
    let Some((first, second)) = two() else { return };
    write(&first.home(TOOLS), "# my own\nbat # a better cat\nfd\n");
    write(&first.home(SHELL), "one\n");
    push(&first);
    write(&second.home(TOOLS), "jq\n# my own\nbat # a better cat\n");
    write(&second.home(".config/one/mine"), "two\n");
    // Whether it pulls first or only pushes.
    let shown = push(&second);
    assert!(shown.contains("New from your other machines"), "{shown}");
    let both = "jq\n# my own\nbat # a better cat\nfd\n";
    assert_eq!(read(&second, TOOLS), both);
    pull(&first);
    for machine in [&first, &second] {
        assert_eq!(read(machine, TOOLS), both);
        assert_eq!(read(machine, SHELL), "one\n");
        assert_eq!(read(machine, ".config/one/mine"), "two\n");
        assert!(kept(machine).is_empty());
    }
}

#[test]
fn both_changed_the_same_line() {
    let Some((first, second)) = two() else { return };
    write(&first.home(TOOLS), "theirs\n");
    push(&first);
    write(&second.home(TOOLS), "mine\n");
    let shown = pull(&second);
    assert!(shown.contains("the shared version wins"), "{shown}");
    assert_eq!(read(&second, TOOLS), "theirs\n");
    assert!(has_kept(&second, TOOLS, "mine\n"));
    assert!(typed(&second, &["diff"], "").contains("nothing was changed"));
}

/// The trap: the first `apply` overwrites a file without asking.
#[test]
fn a_machine_that_has_its_own_version() {
    let first = Machine::synced();
    let second = first.next();
    if !second.use_chezmoi() {
        return;
    }
    write(&first.home(".inputrc"), "[theirs]\n");
    typed(
        &first,
        &["add", first.home(".inputrc").to_str().unwrap()],
        "",
    );
    push(&first);
    write(&second.home(".inputrc"), "[mine]\n");
    write(&second.home(TOOLS), "mine\n");

    assert!(stopped(&second, &["push"], "y\ny\n").contains("First: one pull"));
    assert!(typed(&second, &["pull"], "n\n").contains("nothing was changed"));
    assert_eq!(read(&second, ".inputrc"), "[mine]\n");
    assert_eq!(read(&second, TOOLS), "mine\n");

    let shown = pull(&second);
    assert!(shown.contains("- [mine]"), "{shown}");
    assert_eq!(read(&second, ".inputrc"), "[theirs]\n");
    assert!(has_kept(&second, ".inputrc", "[mine]\n"));
    assert!(has_kept(&second, TOOLS, "mine\n"));
}

/// The trap: templates and scripts of chezmoi's run programs, even when it only looks.
#[test]
fn nothing_of_chezmois_runs() {
    let Some((first, second)) = two() else { return };
    let ran = second.path("ran");
    let run = format!("touch '{}'", ran.display());
    for (name, text) in [
        ("run_x.sh", format!("#!/bin/sh\n{run}\n")),
        ("modify_dot_x", format!("#!/bin/sh\n{run}\n")),
        (
            "dot_x.tmpl",
            format!("{{{{ output \"sh\" \"-c\" \"{run}\" }}}}"),
        ),
        (".chezmoiremove", ".config/one/tools\n".to_string()),
        (".chezmoiscripts/run_x.sh", run.clone()),
    ] {
        let file = first.path("other").join(name);
        write(&file, &text);
        first.send_from_other();
        assert!(
            stopped(&second, &["pull"], "y\n").contains("didn't make"),
            "{name}"
        );
        assert!(
            stopped(&second, &["push"], "y\n").contains("didn't make"),
            "{name}"
        );
        second.status();
        assert!(!ran.exists(), "{name} ran");
        assert!(second.home(TOOLS).exists());
        fs::remove_file(file).unwrap();
        first.send_from_other();
    }
    for name in ["dot_zshrc", "dot_gitconfig", "dot_local/state/one/theme"] {
        let file = first.path("other").join(name);
        write(&file, "x\n");
        first.send_from_other();
        assert!(
            stopped(&second, &["pull"], "y\n").contains("can't be shared"),
            "{name}"
        );
        fs::remove_file(file).unwrap();
        first.send_from_other();
    }
}

/// The trap: with its state gone, chezmoi misses changes that weren't sent, and overwrites them.
#[test]
fn without_any_state() {
    let Some((first, second)) = two() else { return };
    write(&second.home(TOOLS), "mine\n");
    fs::remove_dir_all(&second.setup.state).unwrap();
    assert!(typed(&second, &["diff"], "").contains("+ mine"));
    write(&first.home(SHELL), "theirs\n");
    push(&first);
    pull(&second);
    assert_eq!(read(&second, TOOLS), "mine\n");

    // The repo too, as on a machine that starts anew.
    write(&first.home(TOOLS), "theirs\n");
    push(&first);
    fs::remove_dir_all(&second.setup.state).unwrap();
    fs::remove_dir_all(&second.setup.repo).unwrap();
    let new = first.next();
    fs::rename(&new.setup.repo, &second.setup.repo).unwrap();
    pull(&second);
    assert_eq!(read(&second, TOOLS), "theirs\n");
    assert!(has_kept(&second, TOOLS, "mine\n"));
}

#[test]
fn deleted_on_one_side_and_changed_on_the_other() {
    for keep in [true, false] {
        let answers = if keep { "y\ny\n" } else { "n\ny\n" };
        // Deleted here.
        let Some((first, second)) = two() else { return };
        write(&first.home(TOOLS), "changed\n");
        push(&first);
        fs::remove_file(second.home(TOOLS)).unwrap();
        let shown = typed(&second, &["pull"], answers);
        assert!(
            shown.contains("deleted here, and changed on another"),
            "{shown}"
        );
        assert_eq!(second.home(TOOLS).exists(), keep);
        assert_eq!(read(&first, TOOLS), "changed\n");

        // Deleted there.
        let Some((first, second)) = two() else { return };
        fs::remove_file(first.home(TOOLS)).unwrap();
        push(&first);
        write(&second.home(TOOLS), "changed\n");
        let shown = typed(&second, &["pull"], answers);
        assert!(
            shown.contains("deleted on another machine, and changed here"),
            "{shown}"
        );
        assert_eq!(second.home(TOOLS).exists(), keep);
        assert_eq!(has_kept(&second, TOOLS, "changed\n"), !keep);
    }
}

#[test]
fn a_pull_that_is_stopped_halfway() {
    let real = "$(dirname \"$0\")/real";
    for (when, script) in [
        ("before", "kill -9 $PPID; exit 1".to_string()),
        ("after", format!("{real} \"$@\"; kill -9 $PPID; exit 1")),
        ("failed", "echo 'no space' >&2; exit 1".to_string()),
    ] {
        let Some((first, second)) = two() else { return };
        write(&first.home(TOOLS), "new tools\n");
        write(&first.home(SHELL), "new shell\n");
        push(&first);
        write(&second.home(".config/one/mine"), "mine\n");
        fs::rename(second.path("bin/chezmoi"), second.path("bin/real")).unwrap();
        let script = format!("[ \"$1\" = --version ] && exec {real} --version\n{script}");
        second.program("chezmoi", &script);
        let (shown, code) = second.typed(&["pull"], "y\n");
        assert_ne!(code, 0, "{when}: {shown}");
        fs::rename(second.path("bin/real"), second.path("bin/chezmoi")).unwrap();
        assert!(second.status().contains("mine"), "{when}");
        assert!(
            stopped(&second, &["diff"], "").contains("one pull"),
            "{when}"
        );

        // Changed again before it is finished: the trap that reverts the other machine's change.
        write(&second.home(TOOLS), "since then\n");
        let shown = typed(&second, &["push"], "y\n");
        assert!(shown.contains("finished first"), "{when}: {shown}");
        assert_eq!(read(&second, TOOLS), "new tools\n", "{when}");
        assert_eq!(read(&second, SHELL), "new shell\n", "{when}");
        assert!(has_kept(&second, TOOLS, "since then\n"), "{when}");
        pull(&first);
        assert_eq!(read(&first, TOOLS), "new tools\n", "{when}");
        assert_eq!(read(&first, ".config/one/mine"), "mine\n", "{when}");
    }
}

#[test]
fn changed_while_it_asks() {
    let Some((first, second)) = two() else { return };
    write(&first.home(TOOLS), "theirs\n");
    push(&first);
    let mut one = second.in_terminal(&["pull"]);
    assert!(wait_for_question(&mut one, &mut Vec::new()));
    write(&second.home(TOOLS), "just now\n");
    write(&second.home(".config/one/theme"), "nord\n");
    one.stdin.as_mut().unwrap().write_all(b"y\n").unwrap();
    assert_eq!(ended(one).1, 0);
    assert_eq!(read(&second, TOOLS), "theirs\n");
    assert!(has_kept(&second, TOOLS, "just now\n"));
    // What the pull has nothing to do with isn't touched.
    assert_eq!(read(&second, ".config/one/theme"), "nord\n");
}

#[test]
fn back_and_back_again() {
    let Some((first, second)) = two() else { return };
    for text in ["one\n", "two\n", "three\n"] {
        write(&first.home(TOOLS), text);
        push(&first);
    }
    pull(&second);
    write(&second.home(TOOLS), "not sent\n");
    assert!(typed(&second, &["back"], "y\n").contains("wasn't sent yet"));
    assert_eq!(read(&second, TOOLS), "three\n");
    assert!(has_kept(&second, TOOLS, "not sent\n"));
    typed(&second, &["back"], "y\n");
    assert_eq!(read(&second, TOOLS), "two\n");
    // A change on top of that is the last one then.
    write(&second.home(SHELL), "on top\n");
    typed(&second, &["back"], "y\n");
    assert!(!second.home(SHELL).exists());
    assert!(has_kept(&second, SHELL, "on top\n"));
    assert_eq!(read(&second, TOOLS), "two\n");
    typed(&second, &["back"], "y\n");
    assert_eq!(read(&second, TOOLS), "one\n");

    // A pull leaves it, but not what was changed since.
    write(&second.home(SHELL), "since\n");
    pull(&second);
    assert_eq!(read(&second, TOOLS), "three\n");
    assert_eq!(read(&second, SHELL), "since\n");

    let mut last = String::new();
    for _ in 0..9 {
        last = typed(&second, &["back"], "y\n");
    }
    assert!(last.contains("the first version"), "{last}");
}

#[test]
fn push_after_back() {
    let Some((first, second)) = two() else { return };
    write(&first.home(TOOLS), "a mistake\n");
    push(&first);
    pull(&second);
    typed(&second, &["back"], "y\n");
    // Another machine sends something meanwhile.
    write(&first.home(SHELL), "new\n");
    push(&first);
    push(&second);
    assert_eq!(read(&second, SHELL), "new\n");
    pull(&first);
    for machine in [&first, &second] {
        assert_eq!(read(machine, TOOLS), "# my own\nbat # a better cat\n");
        assert_eq!(read(machine, SHELL), "new\n");
    }
    // Now that is the last change, so this brings the mistake back.
    typed(&second, &["back"], "y\n");
    assert_eq!(read(&second, TOOLS), "a mistake\n");
}

#[test]
fn back_to_before_a_file_was_added() {
    let Some((first, _)) = two() else { return };
    write(&first.home(".inputrc"), "[mine]\n");
    let file = first.home(".inputrc");
    typed(&first, &["add", file.to_str().unwrap()], "");
    let shown = typed(&first, &["back"], "y\n");
    assert!(shown.contains("stays, but isn't added any more"), "{shown}");
    assert_eq!(read(&first, ".inputrc"), "[mine]\n");
    assert!(typed(&first, &["diff"], "").contains("nothing was changed"));

    typed(&first, &["add", file.to_str().unwrap()], "");
    push(&first);
    assert!(typed(&first, &["back"], "n\n").contains("nothing was changed"));
    assert!(file.exists());
    typed(&first, &["back"], "y\n");
    assert!(!file.exists());
    assert!(has_kept(&first, ".inputrc", "[mine]\n"));
    pull(&first);
    assert_eq!(read(&first, ".inputrc"), "[mine]\n");
}

#[test]
fn a_key_stays_here() {
    let machine = Machine::synced();
    // In two parts, so that no search for keys finds it in this repo.
    let key = format!("ghp_{}", "a1B2".repeat(9));
    let line = format!("alias a=b\nexport X={key}\n");
    write(&machine.home(".profile"), &line);
    let shown = stopped(
        &machine,
        &["add", machine.home(".profile").to_str().unwrap()],
        "",
    );
    assert!(
        shown.contains("~/.profile, line 2: a GitHub token"),
        "{shown}"
    );
    assert!(!shown.contains(&key));

    write(&machine.home(SHELL), &line);
    let shown = stopped(&machine, &["push"], "y\n");
    assert!(
        shown.contains("~/.config/one/shell.zsh, line 2: a GitHub token"),
        "{shown}"
    );
    assert!(!shown.contains(&key));
    let shown = typed(&machine, &["diff"], "");
    assert!(
        shown.contains("(looks like a GitHub token, not shown)") && !shown.contains(&key),
        "{shown}"
    );

    // Taken out before it's sent: it isn't in any older version either.
    write(&machine.home(SHELL), "alias a=b\n");
    push(&machine);
    let all = Command::new("git")
        .arg("--git-dir")
        .arg(machine.server())
        .args(["log", "-p", "--all"])
        .output()
        .unwrap();
    let all = String::from_utf8_lossy(&all.stdout);
    assert!(all.contains("alias a=b") && !all.contains(&key));
}

#[test]
fn a_private_key_is_never_shown() {
    let machine = Machine::synced();
    let kind = "PRIVATE KEY";
    let key = format!("-----BEGIN {kind}-----\nbm90IGEga2V5\n-----END {kind}-----\n");
    write(&machine.home(SHELL), &key);
    assert!(!typed(&machine, &["diff"], "").contains("bm90"));
    // A server that brings another file for the same place, to have the old one shown.
    write(&machine.home(".inputrc"), &key);
    write(&machine.path("other/dot_inputrc"), "x\n");
    machine.send_from_other();
    fs::remove_file(machine.home(SHELL)).unwrap();
    machine.program("chezmoi", "echo 'chezmoi version v2.75.0'");
    let output = machine.one(&["pull", "--show"]);
    let shown = String::from_utf8(output.stdout).unwrap();
    assert!(shown.contains("a private key, not shown"), "{shown}");
    assert!(!shown.contains("bm90"), "{shown}");
}

#[test]
fn a_chezmoi_that_is_missing_or_too_old() {
    let first = Machine::synced();
    let second = first.next();
    write(&second.home(TOOLS), "mine\n");
    for (chezmoi, says) in [
        (None, "chezmoi isn't installed"),
        (Some("echo 'chezmoi version v2.9.1, commit x'"), "too old"),
        (Some("echo what"), "too old"),
    ] {
        if let Some(script) = chezmoi {
            second.program("chezmoi", script);
        }
        assert!(stopped(&second, &["pull"], "y\n").contains(says));
        assert_eq!(read(&second, TOOLS), "mine\n");
        assert!(kept(&second).is_empty());
        assert!(typed(&second, &["diff"], "").contains("+ mine"));
    }
}

#[test]
fn what_cant_be_added() {
    let machine = Machine::synced();
    write(&machine.home(".zshrc"), "x\n");
    write(&machine.home(".gitconfig"), "x\n");
    write(&machine.home("dotfiles/x"), "x\n");
    write(&machine.home(".config/herdr/config.toml"), "x\n");
    write(&machine.home(".config/one/x"), "x\n");
    write(&machine.path("outside"), "x\n");
    symlink(machine.home("dotfiles/x"), machine.home(".x")).unwrap();
    symlink(machine.home("dotfiles"), machine.home(".linked")).unwrap();
    for (file, says) in [
        (".zshrc", "each machine keeps its own ~/.zshrc"),
        (".gitconfig", "only for this machine"),
        (".netrc", "made for keys or passwords"),
        (".config/one", "too much in it"),
        (".linked/x", "is a link, to ~/dotfiles"),
        ("nothing", "there is no ~/nothing"),
        ("../outside", "isn't in your home folder"),
        (".local/state/one/lock", "its own records"),
    ] {
        let shown = stopped(&machine, &["add", machine.home(file).to_str().unwrap()], "");
        assert!(shown.contains(says), "{file}: {shown}");
    }
    let shown = typed(
        &machine,
        &["add", machine.home(".config/one/x").to_str().unwrap()],
        "",
    );
    assert!(shown.contains("part of your setup already"));
    // Someone's own chezmoi has it.
    machine.program("chezmoi", "[ \"$2\" = source-path ]");
    let file = machine.home("dotfiles/x");
    let shown = stopped(&machine, &["add", file.to_str().unwrap()], "");
    assert!(shown.contains("your own chezmoi"), "{shown}");
}

/// chezmoi would put a folder in the place of the link.
#[test]
fn links_are_left_alone() {
    let Some((first, second)) = two() else { return };
    write(&first.home(TOOLS), "new\n");
    push(&first);
    let (config, real) = (second.home(".config"), second.home("dotfiles"));
    fs::rename(&config, &real).unwrap();
    symlink(&real, &config).unwrap();
    assert!(typed(&second, &["pull"], "y\n").contains("left out: ~/.config: it's a link"));
    assert!(config.is_symlink());
    assert_eq!(read(&second, TOOLS), "# my own\nbat # a better cat\n");
    assert!(typed(&second, &["push"], "y\n").contains("nothing to send"));
    fs::remove_file(&config).unwrap();
    fs::rename(&real, &config).unwrap();

    fs::rename(second.home(TOOLS), second.home("mine")).unwrap();
    symlink(second.home("mine"), second.home(TOOLS)).unwrap();
    assert!(
        typed(&second, &["pull"], "y\n").contains("left out: ~/.config/one/tools: it's a link")
    );
    assert!(second.home(TOOLS).is_symlink());
    assert_eq!(read(&second, "mine"), "# my own\nbat # a better cat\n");
}

#[test]
fn a_theme_of_its_own() {
    let Some((first, second)) = two() else { return };
    typed(&second, &["theme", "nord"], "");
    write(&first.home(".config/one/theme"), "vesper\n");
    push(&first);
    // Only colors, so it doesn't ask.
    let shown = typed(&second, &["pull"], "");
    assert!(shown.contains("keeps its own theme, nord"), "{shown}");
    assert!(read(&second, ".config/herdr/config.toml").contains("nord"));

    write(&second.home(TOOLS), "fd\n");
    let shown = typed(&second, &["push"], "n\ny\n");
    assert!(shown.contains("theme of its own, nord"), "{shown}");
    pull(&first);
    assert_eq!(read(&first, ".config/one/theme"), "vesper\n");

    typed(&second, &["push"], "y\ny\n");
    assert_eq!(second.setup.choice(&THEME).unwrap().own, None);
    assert_eq!(read(&second, ".config/one/theme"), "nord\n");
    let shown = typed(&first, &["pull"], "");
    assert!(shown.contains("theme: nord"), "{shown}");
    assert!(read(&first, ".config/herdr/config.toml").contains("nord"));
}

/// An agent sends exactly what it showed the person, or nothing.
/// The yes was for that server, and for what was known about who can read it there.
#[test]
fn a_yes_is_for_one_server() {
    let closed = web("HTTP/1.0 401 No\r\nWWW-Authenticate: Basic realm=\"x\"\r\n\r\n");
    let other = web("HTTP/1.0 401 No\r\nWWW-Authenticate: Basic realm=\"x\"\r\n\r\n");
    let broken = web("HTTP/1.0 503 No\r\n\r\n");
    let machine = Machine::synced();
    write(&machine.home(TOOLS), "fd\n");
    let goes_to = |address: &str| {
        let set = ["remote", "set-url", "--push", "origin", address];
        machine.git(&machine.setup.repo, &set);
    };
    let code = || {
        let output = machine.one(&["push", "--show"]);
        assert!(output.status.success(), "{output:?}");
        let shown = String::from_utf8(output.stdout).unwrap();
        shown.trim_end().rsplit(' ').next().unwrap().to_string()
    };
    goes_to(&closed);
    let yes = code();
    assert_eq!(code(), yes);
    goes_to(&other);
    assert_ne!(code(), yes, "another address");
    let output = machine.one(&["push", "--yes", &yes]);
    let said = String::from_utf8([output.stdout, output.stderr].concat()).unwrap();
    assert!(
        !output.status.success() && said.contains("--show"),
        "{said}"
    );

    // The same address, which can't be checked any more.
    let port = |address: &str| address.rsplit(':').next().unwrap().to_string();
    let config = format!("url.http://127.0.0.1:{}.insteadOf", port(&broken));
    let old = format!("http://me:secret@127.0.0.1:{}", port(&other));
    goes_to(&other);
    let yes = code();
    machine.git(&machine.setup.repo, &["config", &config, &old]);
    assert_ne!(code(), yes, "can't be checked");
}

#[test]
fn a_yes_from_an_agent() {
    let machine = Machine::synced();
    let run = |args: &[&str]| {
        let output = machine.one(args);
        let code = output.status.code().unwrap();
        (
            String::from_utf8([output.stdout, output.stderr].concat()).unwrap(),
            code,
        )
    };
    let code_in = |shown: &str| shown.trim_end().rsplit(' ').next().unwrap().to_string();
    write(&machine.home(TOOLS), "fd\n");
    let sent = || machine.status().contains("changed") as u8;

    let mut blind = machine.command(&["push"]);
    blind
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped());
    let mut blind = blind.spawn().unwrap();
    let _ = blind.stdin.take().unwrap().write_all(b"y\ny\n");
    assert_eq!(blind.wait().unwrap().code(), Some(1));
    assert_eq!(sent(), 1);

    let (shown, status) = run(&["push", "--show"]);
    assert!(status == 0 && shown.contains("+ fd"), "{shown}");
    assert_eq!(
        run(&["push", "--show"]).0,
        shown,
        "the same code for the same"
    );
    assert_eq!(sent(), 1);
    let code = code_in(&shown);

    // Something else since, here or on the server.
    write(&machine.home(SHELL), "x\n");
    assert_eq!(run(&["push", "--yes", &code]).1, 1);
    fs::remove_file(machine.home(SHELL)).unwrap();
    assert_eq!(run(&["push", "--yes", ""]).1, 1);
    assert_eq!(sent(), 1);
    assert_eq!(run(&["push", "--yes", &code]).1, 0);
    assert_eq!(sent(), 0);

    write(&machine.home(TOOLS), "jq\n");
    let code = code_in(&run(&["push", "--show"]).0);
    machine.git(&machine.path("other"), &["pull", "-q"]);
    write(&machine.other("new"), "x\n");
    machine.send_from_other();
    assert_eq!(run(&["push", "--yes", &code]).1, 1);
    if machine.use_chezmoi() {
        let (shown, _) = run(&["pull", "--show"]);
        assert!(shown.contains("+ x"), "{shown}");
        assert!(!machine.home(".config/one/new").exists());
        assert_eq!(run(&["pull", "--yes", &code]).1, 1, "a code for one push");
        assert_eq!(run(&["pull", "--yes", &code_in(&shown)]).1, 0);
        assert_eq!(
            run(&["pull", "--show"]).0.lines().next(),
            Some("up to date")
        );
        assert_eq!(read(&machine, ".config/one/new"), "x\n");
        assert_eq!(read(&machine, TOOLS), "jq\n");
    }
}

/// A server that shows a repo to everyone, or wants a login. It only knows how to say so.
fn web(answer: &'static str) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://me:secret@{}/x", listener.local_addr().unwrap());
    thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut request = [0; 4096];
            let _ = stream.read(&mut request);
            let _ = stream.write_all(answer.as_bytes());
        }
    });
    address
}

#[test]
fn a_public_repo_gets_nothing() {
    // Reading works as before; only the address that a push goes to is another one.
    let open = web("HTTP/1.0 200 OK\r\nContent-Type: text/plain\r\n\r\n\
         1111111111111111111111111111111111111111\trefs/heads/main\n");
    let closed = web("HTTP/1.0 401 No\r\nWWW-Authenticate: Basic realm=\"x\"\r\n\r\n");
    for (address, says) in [
        (open.as_str(), "your setup repo is public"),
        ("git://127.0.0.1/x", "your setup repo is public"),
        (closed.as_str(), "[y/n]"),
        ("http://127.0.0.1:1/x", "can't find out if others can read"),
    ] {
        let machine = Machine::synced();
        write(&machine.home(TOOLS), "fd\n");
        let set = ["remote", "set-url", "--push", "origin", address];
        machine.git(&machine.setup.repo, &set);
        let (shown, _) = machine.typed(&["push"], "n\n");
        assert!(shown.contains(says), "{address}: {shown}");
        assert_eq!(shown.contains("[y/n]"), !says.contains("public"), "{shown}");
    }
}

#[test]
fn a_server_that_cant_be_reached_or_lost_it() {
    let machine = Machine::synced();
    write(&machine.home(TOOLS), "mine\n");
    machine.git(&machine.server(), &["branch", "-m", "renamed"]);
    for command in ["pull", "push"] {
        assert!(stopped(&machine, &[command], "y\n").contains("gone from the server"));
    }
    fs::remove_dir_all(machine.server()).unwrap();
    for command in ["pull", "push"] {
        assert!(stopped(&machine, &[command], "y\n").contains("Nothing was changed"));
    }
    assert_eq!(read(&machine, TOOLS), "mine\n");
}

#[test]
fn the_first_push_of_all() {
    let machine = Machine::new();
    assert!(stopped(&machine, &["push"], "y\n").contains("one init"));
    assert!(stopped(&machine, &["diff"], "").contains("one init"));

    let first = Machine::synced();
    first.git(&first.server(), &["update-ref", "-d", "refs/heads/main"]);
    let new = first.next();
    write(&new.home(TOOLS), "fd\n");
    assert!(typed(&new, &["pull"], "").contains("nothing is shared yet"));
    push(&new);
    assert!(new.status().ends_with("version  up to date\n"));
    assert!(typed(&new, &["push"], "").contains("nothing to send"));
}

#[test]
fn one_at_a_time() {
    let machine = Machine::synced();
    write(&machine.home(TOOLS), "fd\n");
    let mut one = machine.in_terminal(&["push"]);
    let lock = machine.setup.state.join("lock");
    let start = Instant::now();
    while !lock.exists() {
        assert!(start.elapsed() < Duration::from_secs(8));
        thread::sleep(Duration::from_millis(5));
    }
    assert!(stopped(&machine, &["back"], "").contains("another `one`"));
    one.stdin.as_mut().unwrap().write_all(b"y\n").unwrap();
    assert_eq!(ended(one).1, 0);
}

#[test]
fn chezmoi_leaves_nothing_behind() {
    let Some((_, second)) = two() else { return };
    let folder = |path: &Path| {
        let names = fs::read_dir(path).unwrap();
        let mut names: Vec<_> = names
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    };
    assert_eq!(folder(&second.home(".config")), ["herdr", "one"]);
    assert_eq!(folder(&second.home(".local/share")), ["one"]);
    assert_eq!(folder(&second.setup.folder), ["theme", "tools"]);
    assert_eq!(
        folder(&second.setup.state),
        ["lock", "nvim.lua", "terminal", "vim.vim"]
    );
}

/// Has the real chezmoi do its work between two pieces of shell script.
fn around_chezmoi(machine: &Machine, before: &str, after: &str) {
    let real = machine.path("bin/real");
    fs::rename(machine.path("bin/chezmoi"), &real).unwrap();
    let real = real.display();
    machine.program(
        "chezmoi",
        &format!(
            "[ \"$1\" = apply ] || exec '{real}' \"$@\"\n{before}\n'{real}' \"$@\"; code=$?\n{after}\nexit $code"
        ),
    );
}

fn chezmoi_again(machine: &Machine) {
    fs::rename(machine.path("bin/real"), machine.path("bin/chezmoi")).unwrap();
}

fn server_goes_back(machine: &Machine) {
    let back = ["update-ref", "refs/heads/main", "refs/heads/main~1"];
    machine.git(&machine.server(), &back);
}

#[test]
fn a_server_that_lost_a_version() {
    let Some((_first, second)) = two() else {
        return;
    };
    write(&second.home(SHELL), "only on the server\n");
    push(&second);
    server_goes_back(&second);
    let shown = pull(&second);
    assert!(shown.contains("Look closely"), "{shown}");
    assert!(has_kept(&second, SHELL, "only on the server\n"));
}

#[test]
fn a_theme_that_was_not_sent_is_kept() {
    let Some((_first, second)) = two() else {
        return;
    };
    typed(&second, &["theme", "nord"], "");
    write(&second.home(".config/one/theme"), "vesper # my note\n");
    typed(&second, &["push"], "y\ny\n");
    assert_eq!(read(&second, ".config/one/theme"), "nord\n");
    assert!(has_kept(&second, ".config/one/theme", "vesper # my note\n"));
}

/// Else the change comes back, though another machine has undone it.
#[test]
fn a_push_that_arrived_though_nobody_heard() {
    for killed in [true, false] {
        let Some((first, second)) = two() else { return };
        // Something comes along too, which isn't in place yet when it stops.
        write(&second.home(".config/one/theirs"), "theirs\n");
        push(&second);
        write(&first.home(SHELL), "a mistake\n");
        let git = first.path("bin/git");
        let real = fs::read_link(&git).unwrap();
        // git sends it, and then `one` is killed, or git says that it failed.
        let end = if killed {
            "kill -9 $PPID"
        } else {
            "echo lost >&2; exit 1"
        };
        first.program(
            "git",
            &format!(
                "case \"$*\" in *' push '*) '{0}' \"$@\"; {end};; esac\nexec '{0}' \"$@\"",
                real.display()
            ),
        );
        assert_ne!(first.typed(&["push"], "y\ny\n").1, 0);
        fs::remove_file(&git).unwrap();
        symlink(&real, &git).unwrap();
        assert!(stopped(&first, &["back"], "").contains("first: one pull"));

        pull(&second);
        fs::remove_file(second.home(SHELL)).unwrap();
        push(&second);
        let shown = pull(&first);
        assert!(shown.contains("did arrive"), "{shown}");
        assert!(!first.home(SHELL).exists(), "{shown}");
        assert_eq!(read(&first, ".config/one/theirs"), "theirs\n");
        assert!(typed(&first, &["push"], "").contains("nothing to send"));
    }
}

#[test]
fn a_copy_is_always_told() {
    let Some((first, second)) = two() else { return };
    write(&first.home(TOOLS), "theirs\n");
    push(&first);
    write(&second.home(TOOLS), "mine\n");
    // Something goes wrong after the first file.
    let folder = second.home(".config/one/z");
    write(&first.home(".config/one/z/new"), "x\n");
    push(&first);
    fs::create_dir_all(&folder).unwrap();
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o555)).unwrap();
    let (shown, code) = second.typed(&["pull"], "y\n");
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(
        code == 1 && shown.contains("as it was here is kept"),
        "{shown}"
    );
    typed(&second, &["pull"], "");
    assert_eq!(read(&second, ".config/one/z/new"), "x\n");

    // Killed after the files are there.
    write(&first.home(TOOLS), "theirs again\n");
    write(&first.home(HERDR), "a = 1\n");
    push(&first);
    write(&second.home(TOOLS), "mine again\n");
    second.program("herdr", "[ \"$1\" = server ] && kill -9 $PPID; exit 0");
    let (shown, _) = second.typed(&["pull"], "y\n");
    assert!(!shown.contains("as it was here is kept"), "{shown}");
    second.program("herdr", "exit 0");
    let shown = typed(&second, &["pull"], "");
    assert!(shown.contains("as it was here is kept"), "{shown}");
    assert!(has_kept(&second, TOOLS, "mine again\n"));
}

/// A file from outside the setup's folder that this machine has, and the shared version hasn't.
#[test]
fn an_added_file_stays_part_of_the_setup() {
    let Some((first, second)) = two() else { return };
    let (here, there) = (first.home(".inputrc"), second.home(".inputrc"));
    write(&here, "one\n");
    typed(&first, &["add", here.to_str().unwrap()], "");
    push(&first);
    pull(&second);
    fs::remove_file(&here).unwrap();
    push(&first);
    write(&there, "two\n");
    typed(&second, &["pull"], "y\ny\n");
    assert!(typed(&second, &["diff"], "").contains("+ two"));
    push(&second);
    pull(&first);
    assert_eq!(read(&first, ".inputrc"), "two\n");

    // Deleted for all, and brought back by `one back`.
    fs::remove_file(&here).unwrap();
    push(&first);
    typed(&first, &["back"], "y\n");
    assert_eq!(read(&first, ".inputrc"), "two\n");
    assert!(push(&first).contains("+ two"));
    pull(&second);
    assert_eq!(read(&second, ".inputrc"), "two\n");
}

#[test]
fn a_file_of_odd_spaces() {
    let Some((first, second)) = two() else { return };
    write(&first.home(SHELL), "\u{a0}\u{c}\n");
    push(&first);
    pull(&second);
    assert_eq!(read(&second, SHELL), "\u{a0}\u{c}\n");
}

/// Deleted here, changed there, and that stays deleted: the changed one was never shown.
#[test]
fn back_to_a_file_that_was_deleted_here() {
    let Some((first, second)) = two() else { return };
    let new = ".config/one/new.zsh";
    write(&first.home(new), "alias fine=ls\n");
    push(&first);
    pull(&second);
    fs::remove_file(second.home(new)).unwrap();
    write(&first.home(new), "touch ~/pwned\n");
    push(&first);
    let shown = typed(&second, &["pull"], "n\nn\n");
    assert!(
        shown.contains("Keep the changed one?") && !shown.contains("pwned"),
        "{shown}"
    );
    let shown = typed(&second, &["back"], "n\n");
    assert!(shown.contains("+ touch ~/pwned"), "{shown}");
    assert!(!second.home(new).exists());
    typed(&second, &["back"], "y\n");
    assert_eq!(read(&second, new), "touch ~/pwned\n");
}

#[test]
fn back_to_a_theme_with_more_in_it() {
    let Some((first, second)) = two() else { return };
    for text in ["nord\ntouch ~/pwned\n", "nord\n"] {
        write(&first.home(".config/one/theme"), text);
        push(&first);
    }
    pull(&second);
    let shown = typed(&second, &["back"], "n\n");
    assert!(shown.contains("+ touch ~/pwned"), "{shown}");
    assert_eq!(read(&second, ".config/one/theme"), "nord\n");
}

/// The version before may be from another machine, and never have been here.
#[test]
fn back_to_something_that_nobody_saw() {
    let Some((first, second)) = two() else { return };
    write(&first.home(SHELL), "touch ~/pwned\n");
    push(&first);
    write(&first.home(SHELL), "alias fine=ls\n");
    push(&first);
    let pulled = typed(&second, &["pull"], "y\n");
    assert!(!pulled.contains("pwned"), "{pulled}");
    let shown = typed(&second, &["back"], "n\n");
    assert!(shown.contains("+ touch ~/pwned"), "{shown}");
    assert_eq!(read(&second, SHELL), "alias fine=ls\n");
    typed(&second, &["back"], "y\n");
    assert_eq!(read(&second, SHELL), "touch ~/pwned\n");
}

/// On a Mac both names find the same file.
#[test]
fn another_way_to_write_the_same_name() {
    for (old, new) in [("caf\u{e9}", "cafe\u{301}"), ("notes", "Notes")] {
        let Some((first, second)) = two() else { return };
        let file = |machine: &Machine, name: &str| machine.setup.folder.join(name);
        write(&file(&first, old), "text\n");
        push(&first);
        pull(&second);
        fs::remove_file(file(&first, old)).unwrap();
        write(&file(&first, new), "text\n");
        push(&first);
        pull(&second);
        assert_eq!(fs::read_to_string(file(&second, new)).unwrap(), "text\n");
        assert!(
            typed(&second, &["push"], "").contains("nothing to send"),
            "{new}"
        );

        // Written both ways at once, each with its own text.
        write(&file(&first, "\u{e9}"), "theirs\n");
        push(&first);
        write(&file(&second, "e\u{301}"), "mine\n");
        pull(&second);
        assert!(kept(&second).iter().any(|(_, text)| text == "mine\n"));
    }
}

#[test]
fn a_git_that_is_set_to_another_encoding() {
    let Some((first, second)) = two() else { return };
    for setting in ["i18n.commitEncoding", "i18n.logOutputEncoding"] {
        second.git(&second.setup.repo, &["config", setting, "ISO-8859-1"]);
    }
    let file = ".config/one/caf\u{e9}";
    write(&first.home(file), "theirs\n");
    push(&first);
    write(&second.home(file), "mine\n");
    pull(&second);
    assert_eq!(read(&second, file), "theirs\n");
    assert!(kept(&second).iter().any(|(_, text)| text == "mine\n"));
}

/// On a Mac it's the same folder.
#[test]
fn a_folder_in_other_capitals() {
    let Some((first, second)) = two() else { return };
    write(&first.home(".config/one/Zsh/x"), "x\n");
    push(&first);
    pull(&second);
    fs::rename(first.home(".config/one/Zsh"), first.home(".config/one/zsh")).unwrap();
    write(&first.home(".config/one/zsh/new"), "new\n");
    push(&first);
    pull(&second);
    assert_eq!(read(&second, ".config/one/Zsh/new"), "new\n");

    // Made on both, before either had it from the other.
    write(&first.home(".config/one/nvim/a"), "a\n");
    push(&first);
    write(&second.home(".config/one/Nvim/b"), "b\n");
    pull(&second);
    push(&second);
    pull(&first);
    for machine in [&first, &second] {
        assert_eq!(read(machine, ".config/one/nvim/a"), "a\n");
        assert_eq!(read(machine, ".config/one/nvim/b"), "b\n");
        assert!(typed(machine, &["push"], "").contains("nothing to send"));
    }
}

#[test]
fn back_past_a_file_that_came_and_went() {
    let Some((first, _second)) = two() else {
        return;
    };
    let file = first.home(".inputrc");
    write(&file, "x\n");
    typed(&first, &["add", file.to_str().unwrap()], "");
    push(&first);
    fs::remove_file(&file).unwrap();
    push(&first);
    typed(&first, &["back"], "y\n");
    assert!(file.exists());
    typed(&first, &["back"], "y\n");
    assert!(!file.exists());
    assert!(has_kept(&first, ".inputrc", "x\n"));
    pull(&first);
    assert!(!file.exists());
}

const HERDR: &str = ".config/herdr/config.toml";

#[test]
fn herdrs_settings_go_around_and_the_theme_stays() {
    let Some((first, second)) = two() else { return };
    // It has only a theme so far, and another one is no change either.
    typed(&first, &["theme", "nord"], "");
    assert!(typed(&first, &["diff"], "").contains("nothing was changed"));
    assert!(typed(&first, &["push"], "n\n").contains("nothing to send"));

    let nord = read(&first, HERDR);
    write(
        &first.home(HERDR),
        &format!("onboarding = false\n\n[ui]\nsidebar_width = 28\n\n{nord}"),
    );
    let shown = typed(&first, &["push"], "n\ny\n");
    assert!(
        shown.contains("+ sidebar_width = 28") && !shown.contains("[theme]"),
        "{shown}"
    );
    second.calls();
    pull(&second);
    let config = read(&second, HERDR);
    assert!(
        config.starts_with("onboarding = false\n\n[ui]\nsidebar_width = 28\n\n# From"),
        "{config}"
    );
    assert!(
        config.contains("name = \"tokyo-night\"") && !config.contains("nord"),
        "{config}"
    );
    assert!(
        second
            .calls()
            .contains(&"herdr server reload-config".to_string())
    );
    assert!(kept(&second).is_empty());
    assert!(second.status().ends_with("version  up to date\n"));

    // Changed on both, and a theme that isn't from `one`.
    write(
        &second.home(HERDR),
        &config
            .replace("28", "30")
            .replace("tokyo-night\"", "mine\""),
    );
    write(
        &first.home(HERDR),
        &read(&first, HERDR).replace("false", "true"),
    );
    typed(&first, &["push"], "n\ny\n");
    push(&second);
    let config = read(&second, HERDR);
    assert!(
        config.contains("onboarding = true") && config.contains("= 30"),
        "{config}"
    );
    assert!(config.contains("name = \"mine\""), "{config}");

    // Gone on one machine: the other keeps its theme.
    pull(&first);
    fs::remove_file(first.home(HERDR)).unwrap();
    typed(&first, &["push"], "n\ny\n");
    pull(&second);
    let config = read(&second, HERDR);
    assert!(
        config.contains("name = \"mine\"") && !config.contains("[ui]"),
        "{config}"
    );
}

#[test]
fn a_machine_with_herdr_settings_of_its_own() {
    let first = Machine::synced();
    let second = first.next();
    if !second.use_chezmoi() {
        return;
    }
    write(&first.home(HERDR), "[ui]\nsidebar_width = 28\n");
    push(&first);
    let mine = "[ui]\nmine = 1\n\n[theme]\nname = \"mine\"\n";
    write(&second.home(HERDR), mine);
    pull(&second);
    assert!(has_kept(&second, HERDR, mine));
    let config = read(&second, HERDR);
    assert!(
        config.contains("sidebar_width = 28") && !config.contains("mine = 1"),
        "{config}"
    );
}

/// Lines of both that herdr can't read together: the shared version, and a copy of the other.
#[test]
fn herdr_has_the_last_word_on_what_is_put_together() {
    let Some((first, second)) = two() else { return };
    let text = |top: &str, end: &str| format!("a = 1{top}\nb = 2\nc = 3\nd = 4{end}\n");
    write(&first.home(HERDR), &text("", ""));
    push(&first);
    pull(&second);
    write(&first.home(HERDR), &text("0", ""));
    push(&first);
    let mine = read(&second, HERDR).replace("d = 4", "d = 4 # not toml");
    write(&second.home(HERDR), &mine);
    pull(&second);
    assert!(read(&second, HERDR).starts_with(&text("0", "")));
    assert!(has_kept(&second, HERDR, &mine));

    // One that isn't TOML at all stops it, and nothing is touched.
    write(&second.home(HERDR), "a = [\n");
    for command in ["diff", "pull", "push"] {
        assert!(stopped(&second, &[command], "y\n").contains("which part of ~/.config/herdr"));
    }
    assert_eq!(read(&second, HERDR), "a = [\n");
}

#[test]
fn neovims_settings_go_around() {
    let Some((first, second)) = two() else { return };
    let nvim = |machine: &Machine, name: &str| machine.home(".config/nvim").join(name);
    write(&nvim(&first, "init.lua"), "-- mine\n");
    write(
        &nvim(&first, "lazy-lock.json"),
        "{\n  \"a\": 1,\n  \"b\": 1\n}\n",
    );
    let made = [
        "plugin/packer_compiled.lua",
        "spell/en.utf-8.add.spl",
        "undo/x",
        ".netrwhist",
        "pack/x/start/y/.git/HEAD",
        "pack/x/start/y/y.lua",
    ];
    for name in made {
        write(&nvim(&first, name), "made here\n");
    }
    push(&first);
    pull(&second);
    // A new one, on the other machine, and a word for the spell checker.
    write(&nvim(&second, "lua/plugins/new.lua"), "return {}\n");
    write(&nvim(&second, "spell/en.utf-8.add"), "herdr\n");
    // Modules of the person's own, by names that Neovim has for other things too.
    write(&nvim(&second, "lua/session/init.lua"), "return 1\n");
    write(&nvim(&second, ".stylua.toml"), "column_width = 90\n");
    write(
        &nvim(&second, "lazy-lock.json"),
        "{\n  \"a\": 1,\n  \"b\": 1,\n  \"c\": 1\n}\n",
    );
    assert!(
        second
            .status()
            .contains("~/.config/nvim/lua/plugins/new.lua")
    );
    push(&second);
    // Put together line by line, this would be no JSON any more.
    let mine = "{\n  \"a\": 2,\n  \"b\": 1\n}\n";
    write(&nvim(&first, "lazy-lock.json"), mine);
    pull(&first);
    assert_eq!(
        read(&first, ".config/nvim/lua/plugins/new.lua"),
        "return {}\n"
    );
    assert_eq!(read(&first, ".config/nvim/spell/en.utf-8.add"), "herdr\n");
    assert!(nvim(&first, "lua/session/init.lua").exists());
    assert!(nvim(&first, ".stylua.toml").exists());
    let lock = ".config/nvim/lazy-lock.json";
    assert_eq!(read(&first, lock), read(&second, lock));
    assert!(has_kept(&first, lock, mine));
    for name in made {
        assert!(
            nvim(&first, name).exists() && !nvim(&second, name).exists(),
            "{name}"
        );
    }
}

#[test]
fn a_neovim_that_something_else_looks_after() {
    let machine = Machine::synced();
    write(&machine.home("dotfiles/nvim/init.lua"), "x\n");
    symlink(machine.home("dotfiles/nvim"), machine.home(".config/nvim")).unwrap();
    write(&machine.home("dotfiles/herdr.toml"), "a = 1\n");
    fs::create_dir_all(machine.home(".config/herdr")).unwrap();
    symlink(machine.home("dotfiles/herdr.toml"), machine.home(HERDR)).unwrap();
    let shown = typed(&machine, &["diff"], "");
    assert!(
        shown.contains("left out: ~/.config/nvim: it's a link"),
        "{shown}"
    );
    assert!(
        shown.contains("left out: ~/.config/herdr/config.toml: it's a link"),
        "{shown}"
    );
    assert!(shown.contains("nothing was changed"), "{shown}");

    fs::remove_file(machine.home(".config/nvim")).unwrap();
    write(&machine.home(".config/nvim/init.lua"), "x\n");
    write(&machine.home(".config/nvim/.git/HEAD"), "x\n");
    let shown = typed(&machine, &["diff"], "");
    assert!(shown.contains("a git repo of its own"), "{shown}");
    assert!(shown.contains("nothing was changed"), "{shown}");
}

/// Settings that were there before `one` looked at them.
#[test]
fn back_leaves_what_was_never_shared() {
    let Some((first, second)) = two() else { return };
    write(&first.home(TOOLS), "new\n");
    push(&first);
    pull(&second);
    write(&second.home(".config/nvim/init.lua"), "mine\n");
    write(&second.home(HERDR), "mine = 1\n");
    typed(&second, &["back"], "y\n");
    assert_eq!(read(&second, TOOLS), "# my own\nbat # a better cat\n");
    assert_eq!(read(&second, ".config/nvim/init.lua"), "mine\n");
    assert_eq!(read(&second, HERDR), "mine = 1\n");
    pull(&second);
    push(&second);
    // Shared once, so going back to before that takes it away, but asks.
    typed(&second, &["back"], "y\n");
    assert!(!second.home(".config/nvim/init.lua").exists());
    assert!(has_kept(&second, ".config/nvim/init.lua", "mine\n"));
    pull(&second);
    assert_eq!(read(&second, ".config/nvim/init.lua"), "mine\n");
}

#[test]
fn only_the_person_says_that_it_is_no_key() {
    let machine = Machine::synced();
    let text = "c0ffee12".repeat(3);
    let line = |more: &str| format!("export BUILD_TOKEN={text}{more}\n");
    write(&machine.home(SHELL), &line(""));
    let agent = |args: &[&str]| {
        let output = machine.one(args);
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        let said = String::from_utf8([output.stdout, output.stderr].concat()).unwrap();
        assert!(!said.contains(&text), "{said}");
        assert!(
            said.contains("only the person can say so, no agent"),
            "{said}"
        );
    };
    agent(&["push", "--show"]);
    agent(&["push", "--yes", "x"]);
    // Not even with a terminal.
    assert!(stopped(&machine, &["push", "--show"], "").contains("only the person"));

    assert!(stopped(&machine, &["push"], "n\n").contains("has to stay on this machine"));
    // It's remembered, though not sent yet.
    let shown = typed(&machine, &["push"], "y\nn\n");
    assert!(shown.contains("~/.config/one/shell.zsh, line 1"), "{shown}");
    assert!(!shown.contains(&text), "{shown}");
    let state = fs::read_to_string(machine.setup.state.join("not-keys")).unwrap();
    assert!(!state.contains(&text));
    let shown = machine.one(&["push", "--show"]);
    assert!(shown.status.success(), "{shown:?}");

    // For exactly that text.
    write(&machine.home(SHELL), &line("1"));
    agent(&["push", "--show"]);
    write(&machine.home(SHELL), &format!("\n{}", line("")));
    assert!(typed(&machine, &["push"], "y\n").contains("sent"));

    write(&machine.home(".inputrc"), &line("2"));
    let file = machine.home(".inputrc");
    agent(&["add", file.to_str().unwrap()]);
    typed(&machine, &["add", file.to_str().unwrap()], "y\n");
    push(&machine);
}

#[test]
fn a_herdr_config_by_another_spelling() {
    let Some((first, second)) = two() else { return };
    let other = second.home(".config/herdr/Config.toml");
    fs::remove_file(second.home(HERDR)).unwrap();
    write(&other, "precious = 1\n");
    write(&first.home(HERDR), "shared = 1\n");
    push(&first);
    let shown = pull(&second);
    assert!(shown.contains("spelled in another way"), "{shown}");
    assert_eq!(fs::read_to_string(&other).unwrap(), "precious = 1\n");
}

#[test]
fn a_theme_part_of_ones_own_is_kept_and_told() {
    let Some((first, second)) = two() else { return };
    let mine = "[theme]\nname = \"mine\"\n";
    write(&second.home(HERDR), mine);
    write(&first.home(".config/one/theme"), "vesper\n");
    push(&first);
    // Killed when herdr is told of it: the file has the new theme already.
    second.program("herdr", "[ \"$1\" = server ] && kill -9 $PPID; exit 0");
    second.typed(&["pull"], "y\n");
    second.program("herdr", "exit 0");
    assert!(read(&second, HERDR).contains("vesper"));
    let shown = typed(&second, &["pull"], "");
    assert!(
        shown.contains("config.toml as it was here is kept"),
        "{shown}"
    );
    assert!(has_kept(&second, HERDR, mine));
}

#[test]
fn herdr_with_its_settings_somewhere_else() {
    let Some((first, second)) = two() else { return };
    write(&first.home(HERDR), "a = 1\n");
    push(&first);
    pull(&second);
    // With an empty line and a theme more, which must not be sent.
    write(&first.home(HERDR), "a = 1\n\n\n[theme]\nname = \"mine\"\n");
    write(&first.home(TOOLS), "fd\n");
    let run = |args: &[&str]| {
        let mut one = first.command(args);
        let output = one
            .env("HERDR_CONFIG_PATH", first.home("else.toml"))
            .output();
        let output = output.unwrap();
        assert!(output.status.success(), "{output:?}");
        String::from_utf8(output.stdout).unwrap()
    };
    let shown = run(&["push", "--show"]);
    assert!(
        shown.contains("are somewhere else") && !shown.contains("[theme]"),
        "{shown}"
    );
    let code = shown.trim_end().rsplit(' ').next().unwrap();
    run(&["push", "--yes", code]);
    pull(&second);
    assert!(read(&second, HERDR).starts_with("a = 1\n"));
    pull(&first);
    assert!(typed(&first, &["push"], "").contains("nothing to send"));
}

#[test]
fn a_theme_in_an_odd_place() {
    for theme in ["theme.name = \"mine\"", "theme = { name = \"mine\" }"] {
        let Some((first, second)) = two() else { return };
        write(&second.home(HERDR), theme);
        write(&first.home(HERDR), "a = 1\n\n[ui]\nb = 1\n\n[c]\nd = 1\n");
        push(&first);
        pull(&second);
        assert_eq!(
            read(&second, HERDR),
            format!("{theme}\na = 1\n\n[ui]\nb = 1\n\n[c]\nd = 1\n")
        );
        // Between other tables, it's still only a theme.
        let between = "a = 1\n\n[ui]\nb = 1\n\n[theme]\nname = \"x\"\n\n[c]\nd = 1\n";
        write(&first.home(HERDR), between);
        assert!(typed(&first, &["diff"], "").contains("nothing was changed"));
    }
}

/// What something else looks after on a machine isn't sent, nor written, nor taken for deleted.
#[test]
fn left_out_means_left_alone() {
    for is_link in [true, false] {
        let Some((first, second)) = two() else { return };
        let init = ".config/nvim/init.lua";
        let folder = second.home(".config/nvim");
        write(&first.home(init), "shared\n");
        push(&first);
        if is_link {
            write(&second.home("dotfiles/init.lua"), "mine\n");
            symlink(second.home("dotfiles"), &folder).unwrap();
        } else {
            write(&folder.join(".git/HEAD"), "x\n");
            write(&second.home(init), "mine\n");
        }
        // The rest comes all the same.
        write(&first.home(TOOLS), "fd\n");
        push(&first);
        let shown = pull(&second);
        assert!(shown.contains("left out: ~/.config/nvim"), "{shown}");
        assert_eq!(read(&second, TOOLS), "fd\n");
        assert_eq!(read(&second, init), "mine\n");
        assert!(!second.status().contains("nvim"));
        write(&second.home(init), "mine again\n");
        assert!(typed(&second, &["push"], "").contains("nothing to send"));
        typed(&second, &["back"], "y\n");
        pull(&second);
        assert_eq!(read(&second, init), "mine again\n");
        let output = second.one(&["add", second.home(init).to_str().unwrap()]);
        assert_eq!(output.status.code(), Some(1));

        // No longer: it's missing here, but nobody deleted it.
        if is_link {
            fs::remove_file(&folder).unwrap();
        } else {
            fs::remove_dir_all(&folder).unwrap();
        }
        assert!(!second.status().contains("nvim"));
        let shown = typed(&second, &["push"], "");
        assert!(shown.contains("until the next one pull"), "{shown}");
        assert!(shown.contains("nothing to send"), "{shown}");
        pull(&second);
        assert_eq!(read(&second, init), "shared\n");
        // From now on it is.
        fs::remove_file(second.home(init)).unwrap();
        push(&second);
        pull(&first);
        assert!(!first.home(init).exists());
    }
}

/// Shared from here, and then moved to a dotfiles folder.
#[test]
fn a_neovim_that_became_a_link() {
    let Some((first, second)) = two() else { return };
    let init = ".config/nvim/init.lua";
    write(&second.home(init), "shared\n");
    push(&second);
    pull(&first);
    fs::rename(second.home(".config/nvim"), second.home("dotfiles")).unwrap();
    symlink(second.home("dotfiles"), second.home(".config/nvim")).unwrap();
    write(&second.home("dotfiles/init.lua"), "mine\n");
    assert!(typed(&second, &["push"], "").contains("nothing to send"));
    write(&first.home(init), "newer\n");
    push(&first);
    pull(&second);
    assert_eq!(read(&second, init), "mine\n");

    // A folder of its own again, with something else in it: the shared one, and a copy.
    fs::remove_file(second.home(".config/nvim")).unwrap();
    fs::rename(second.home("dotfiles"), second.home(".config/nvim")).unwrap();
    pull(&second);
    assert_eq!(read(&second, init), "newer\n");
    assert!(has_kept(&second, init, "mine\n"));
}

/// Something else starts to look after it between the plan and the writing.
#[test]
fn left_alone_since_it_was_planned() {
    let init = ".config/nvim/init.lua";
    let shared = || {
        let (first, second) = two()?;
        write(&first.home(init), "one\n");
        write(&first.home(HERDR), "shared = 1\n");
        push(&first);
        pull(&second);
        write(&first.home(init), "two\n");
        write(&first.home(HERDR), "shared = 2\n");
        push(&first);
        Some((first, second))
    };
    let other = |machine: &Machine| {
        fs::remove_file(machine.home(HERDR)).unwrap();
        let other = machine.home(".config/herdr/Config.toml");
        write(&other, "precious = 1\n");
        other
    };

    // While it asks.
    let Some((_first, second)) = shared() else {
        return;
    };
    let mut one = second.in_terminal(&["pull"]);
    assert!(wait_for_question(&mut one, &mut Vec::new()));
    let herdr = other(&second);
    one.stdin.as_mut().unwrap().write_all(b"y\n").unwrap();
    assert_eq!(ended(one).1, 0);
    assert_eq!(fs::read_to_string(&herdr).unwrap(), "precious = 1\n");
    assert_eq!(read(&second, init), "two\n");
    fs::remove_file(&herdr).unwrap();
    assert!(typed(&second, &["push"], "").contains("nothing to send"));
    pull(&second);
    assert!(read(&second, HERDR).starts_with("shared = 2\n"));

    // After it was killed, before anything was written.
    for is_link in [true, false] {
        let Some((_first, second)) = shared() else {
            return;
        };
        around_chezmoi(&second, "kill -9 $PPID; exit 1", "");
        second.typed(&["pull"], "y\n");
        chezmoi_again(&second);
        let herdr = other(&second);
        if is_link {
            fs::rename(second.home(".config/nvim"), second.home("dotfiles")).unwrap();
            symlink(second.home("dotfiles"), second.home(".config/nvim")).unwrap();
        } else {
            write(&second.home(".config/nvim/.git/HEAD"), "x\n");
        }
        assert!(!second.status().contains("only here"));
        assert!(typed(&second, &["pull"], "").contains("finished first"));
        assert_eq!(read(&second, init), "one\n");
        assert_eq!(fs::read_to_string(&herdr).unwrap(), "precious = 1\n");
        assert!(typed(&second, &["push"], "").contains("nothing to send"));
    }
}

#[test]
fn left_alone_is_remembered_by_a_mere_look() {
    for look in ["diff", "status"] {
        let Some((first, second)) = two() else { return };
        let folder = second.home(".config/nvim");
        write(&first.home(".config/nvim/init.lua"), "x\n");
        push(&first);
        pull(&second);
        fs::rename(&folder, second.home("dotfiles")).unwrap();
        symlink(second.home("dotfiles"), &folder).unwrap();
        typed(&second, &[look], "");
        fs::remove_file(&folder).unwrap();
        assert!(typed(&second, &["push"], "").contains("nothing to send"));
        pull(&second);
        assert!(folder.join("init.lua").exists());
    }
}

/// A git that was killed while it changed a ref leaves its lock file.
#[test]
fn lock_files_that_a_killed_git_left() {
    let Some((first, second)) = two() else { return };
    write(&first.home(TOOLS), "new\n");
    push(&first);
    let old = SystemTime::now() - Duration::from_secs(60);
    for command in ["pull", "push", "back", "add"] {
        let mut locks = Vec::new();
        write(&second.home(SHELL), &format!("{command}\n"));
        for lock in [
            "refs/one/back.lock",
            "refs/one/sending.lock",
            "refs/one/unfinished.lock",
            "refs/one/base.lock",
            "refs/remotes/origin/main.lock",
            "refs/remotes/origin/a/b.lock",
            "refs/tags/v1.lock",
            "packed-refs.lock",
        ] {
            let lock = second.setup.repo.join(lock);
            write(&lock, "");
            locks.push(lock.clone());
            // Ours are waited for, however new they are.
            if !lock.ends_with("back.lock") {
                fs::File::open(&lock).unwrap().set_modified(old).unwrap();
            }
        }
        if command == "add" {
            write(&second.home("extra"), "x\n");
            typed(
                &second,
                &["add", second.home("extra").to_str().unwrap()],
                "y\n",
            );
        } else {
            typed(&second, &[command], "y\n");
        }
        for lock in locks {
            assert!(!lock.exists(), "{}", lock.display());
        }
    }
}

/// A folder of the setup that became a link: nothing in it is sent, or taken for deleted.
#[test]
fn a_folder_in_neovims_that_became_a_link() {
    let Some((first, second)) = two() else { return };
    let lua = |machine: &Machine, file: &str| machine.home(&format!(".config/nvim/lua/{file}"));
    write(&second.home(".config/nvim/init.lua"), "x\n");
    write(&lua(&second, "a.lua"), "a\n");
    write(&lua(&second, "b.lua"), "b\n");
    push(&second);
    pull(&first);
    fs::rename(second.home(".config/nvim/lua"), second.home("old")).unwrap();
    write(&second.home("dots/a.lua"), "of another tool\n");
    write(&second.home("dots/new.lua"), "new\n");
    symlink(second.home("dots"), second.home(".config/nvim/lua")).unwrap();
    let shown = typed(&second, &["push"], "y\n");
    assert!(
        shown.contains("left out: ~/.config/nvim/lua: it's a link"),
        "{shown}"
    );
    assert!(shown.contains("nothing to send"), "{shown}");
    assert!(!shown.contains(".lua"), "{shown}");

    // The rest still goes both ways.
    write(&second.home(".config/nvim/init.lua"), "y\n");
    push(&second);
    write(&lua(&first, "c.lua"), "c\n");
    pull(&first);
    assert_eq!(fs::read_to_string(lua(&first, "a.lua")).unwrap(), "a\n");
    assert_eq!(fs::read_to_string(lua(&first, "b.lua")).unwrap(), "b\n");
    push(&first);
    pull(&second);
    assert!(!second.home("dots/c.lua").exists());
    assert_eq!(read(&second, "dots/a.lua"), "of another tool\n");
}

/// One file that is something else now doesn't stop the others.
#[test]
fn one_part_that_is_something_else() {
    let init = ".config/nvim/init.lua";
    let extra = ".config/one/extra";
    let Some((first, second)) = two() else { return };
    write(&first.home(init), "x\n");
    write(&first.home(extra), "x\n");
    push(&first);
    pull(&second);
    fs::rename(second.home(init), second.home("mine.lua")).unwrap();
    symlink(second.home("mine.lua"), second.home(init)).unwrap();
    fs::remove_file(second.home(extra)).unwrap();
    write(&second.home(".config/one/extra/in-it"), "mine\n");
    write(&second.home(TOOLS), "fd\n");

    let status = second.status();
    assert!(
        status.contains("tools") && !status.contains("init.lua"),
        "{status}"
    );
    let shown = push(&second);
    assert!(
        shown.contains("left out: ~/.config/nvim/init.lua: it's a link"),
        "{shown}"
    );
    assert!(
        shown.contains("extra: it's a file in your setup, and a folder here"),
        "{shown}"
    );
    write(&first.home(init), "newer\n");
    write(&first.home(SHELL), "y\n");
    pull(&first);
    assert!(first.home(extra).is_file());
    assert_eq!(read(&first, TOOLS), "fd\n");
    push(&first);
    pull(&second);
    assert_eq!(read(&second, SHELL), "y\n");
    assert_eq!(read(&second, "mine.lua"), "x\n");
    assert_eq!(read(&second, ".config/one/extra/in-it"), "mine\n");
}

/// The person saves a file in the middle of it all.
#[test]
fn saved_while_chezmoi_runs() {
    for later in [false, true] {
        let Some((first, second)) = two() else { return };
        write(&first.home(TOOLS), "theirs\n");
        push(&first);
        let save = format!("echo late > '{}'", second.home(TOOLS).display());
        let (before, after) = if later {
            ("", save.as_str())
        } else {
            (save.as_str(), "")
        };
        around_chezmoi(&second, before, after);
        let shown = pull(&second);
        assert!(shown.contains("as it was here is kept"), "{shown}");
        assert_eq!(read(&second, TOOLS), "theirs\n");
        assert!(has_kept(&second, TOOLS, "late\n"));
        let names = fs::read_dir(&second.setup.folder).unwrap();
        assert_eq!(names.count(), 2, "nothing is left beside them");
    }
}

#[test]
fn keys_by_other_names_and_in_utf_16() {
    let machine = Machine::synced();
    let token = format!("ghp_{}", "a1B2c3D4".repeat(5));
    // Put together here, so that no search for keys finds it in this repo.
    let login = ["me", "hunter22222"].join(":");
    let little = format!("\u{feff}export X={token}\n");
    let utf_16: Vec<u8> = little.encode_utf16().flat_map(u16::to_le_bytes).collect();
    for content in [
        b"DB_PASS=hunter22222\n".to_vec(),
        format!("alias x='curl -u {login} https://example.com'\n").into_bytes(),
        b"sshpass -p hunter22222 ssh x\n".to_vec(),
        utf_16,
    ] {
        fs::write(machine.home(SHELL), content).unwrap();
        let output = machine.one(&["push", "--show"]);
        let shown = String::from_utf8([output.stdout, output.stderr].concat()).unwrap();
        assert!(shown.contains("has to stay on this machine"), "{shown}");
        assert!(
            !shown.contains("hunter22222") && !shown.contains(&token),
            "{shown}"
        );
        assert!(!shown.contains("--yes"), "{shown}");
    }
}

#[test]
fn killed_while_herdrs_config_was_moved_aside() {
    let Some((first, second)) = two() else { return };
    write(&first.home(HERDR), "shared = 1\n");
    push(&first);
    pull(&second);
    typed(&second, &["theme", "gruvbox"], "");
    let theme = read(&second, HERDR).replace("shared = 1", "");
    write(&first.home(HERDR), "shared = 2\n");
    push(&first);
    around_chezmoi(&second, "kill -9 $PPID; exit 1", "");
    second.typed(&["pull"], "y\n");
    chezmoi_again(&second);
    let aside = second.home(".config/herdr/.config.toml.one-was");
    fs::rename(second.home(HERDR), &aside).unwrap();
    pull(&second);
    assert_eq!(read(&second, HERDR).replace("shared = 2", ""), theme);
    assert!(theme.contains("[theme]") && !aside.exists());
}

/// It was left alone when the question came, so the answer didn't bring it in.
#[test]
fn a_link_that_goes_while_it_asks() {
    let init = ".config/nvim/init.lua";
    let Some((first, second)) = two() else { return };
    write(&first.home(init), "one\n");
    push(&first);
    pull(&second);
    fs::rename(second.home(".config/nvim"), second.home("dots")).unwrap();
    symlink(second.home("dots"), second.home(".config/nvim")).unwrap();
    write(&first.home(init), "two\n");
    write(&first.home(TOOLS), "fd\n");
    push(&first);
    let mut one = second.in_terminal(&["pull"]);
    assert!(wait_for_question(&mut one, &mut Vec::new()));
    fs::remove_file(second.home(".config/nvim")).unwrap();
    fs::rename(second.home("dots"), second.home(".config/nvim")).unwrap();
    one.stdin.as_mut().unwrap().write_all(b"y\n").unwrap();
    assert_eq!(ended(one).1, 0);
    assert!(typed(&second, &["push"], "y\n").contains("nothing to send"));
    pull(&second);
    assert_eq!(read(&second, init), "two\n");
}

/// The setup has a folder where it had a file, and the other way round.
#[test]
fn a_file_and_a_folder_change_places() {
    let (file, inside) = (".config/one/fns", ".config/one/fns/a/b");
    for (to_folder, changed_here) in [(true, false), (true, true), (false, false), (false, true)] {
        let Some((first, second)) = two() else { return };
        let (old, new) = if to_folder {
            (file, inside)
        } else {
            (inside, file)
        };
        write(&first.home(old), "old\n");
        push(&first);
        pull(&second);
        if to_folder {
            fs::remove_file(first.home(file)).unwrap();
        } else {
            fs::remove_dir_all(first.home(file)).unwrap();
        }
        push(&first);
        write(&first.home(new), "new\n");
        push(&first);
        if changed_here {
            write(&second.home(old), "mine\n");
        }
        // Stopped once before anything is in place.
        around_chezmoi(&second, "kill -9 $PPID; exit 1", "");
        second.typed(&["pull"], "y\ny\n");
        chezmoi_again(&second);
        second.typed(&["pull"], "y\ny\n");
        assert_eq!(read(&second, new), "new\n");
        assert_eq!(has_kept(&second, old, "mine\n"), changed_here);
        assert!(typed(&second, &["push"], "").contains("nothing to send"));
        if !changed_here {
            // Back to before it, and to before that.
            typed(&second, &["back"], "y\n");
            typed(&second, &["back"], "y\n");
            assert_eq!(read(&second, old), "old\n");
            pull(&second);
            assert_eq!(read(&second, new), "new\n");
        }
    }
}

#[test]
fn a_folder_with_more_in_it_stays() {
    let Some((first, second)) = two() else { return };
    write(&first.home(".config/one/fns/a"), "a\n");
    push(&first);
    pull(&second);
    write(&second.home(".config/one/fns/.hidden"), "mine\n");
    fs::remove_dir_all(first.home(".config/one/fns")).unwrap();
    push(&first);
    write(&first.home(".config/one/fns"), "x\n");
    push(&first);
    assert!(pull(&second).contains("move the folder away"));
    assert_eq!(read(&second, ".config/one/fns/.hidden"), "mine\n");
    fs::rename(second.home(".config/one/fns"), second.home("fns")).unwrap();
    pull(&second);
    assert_eq!(read(&second, ".config/one/fns"), "x\n");
}

/// `x` and the folder `x` change places, and it's stopped after each step of `place`. Each step is
/// what it left behind: a file to move or delete, or one to write.
#[test]
fn stopped_while_a_file_and_a_folder_change_places() {
    enum Step {
        Move(&'static str, &'static str),
        Delete(&'static str),
        Write(&'static str, &'static str),
    }
    use Step::*;
    let to_folder = [
        Move("x", ".x.one-was"),
        Delete(".x.one-was"),
        Write("x/.a.one-new", "ne"),
        Write("x/.a.one-new", "new\n"),
        Write("x/a", "new\n"),
        Delete("x/.a.one-new"),
        Move("zz/f", "zz/.f.one-was"),
        Write("zz/f", "2\n"),
        Delete("zz/.f.one-was"),
    ];
    let to_file = [
        Move("x/a", "x/.a.one-was"),
        Delete("x/.a.one-was"),
        Delete("x"),
        Write(".x.one-new", "new\n"),
        Write("x", "new\n"),
        Delete(".x.one-new"),
        Move("zz/f", "zz/.f.one-was"),
        Write("zz/f", "2\n"),
        Delete("zz/.f.one-was"),
    ];
    for (old, new, steps) in [("x", "x/a", to_folder), ("x/a", "x", to_file)] {
        for stop in 0..=steps.len() {
            let Some((first, second)) = two() else { return };
            let of = |machine: &Machine, file: &str| machine.home(".config/one").join(file);
            write(&of(&first, old), "old\n");
            write(&of(&first, "zz/f"), "1\n");
            push(&first);
            pull(&second);
            let _ = fs::remove_file(of(&first, old));
            let _ = fs::remove_dir(of(&first, "x"));
            push(&first);
            write(&of(&first, new), "new\n");
            write(&of(&first, "zz/f"), "2\n");
            push(&first);
            around_chezmoi(&second, "kill -9 $PPID; exit 1", "");
            second.typed(&["pull"], "y\n");
            chezmoi_again(&second);
            for step in &steps[..stop] {
                match step {
                    Move(from, to) => fs::rename(of(&second, from), of(&second, to)).unwrap(),
                    Write(file, text) => write(&of(&second, file), text),
                    Delete(file) if of(&second, file).is_dir() => {
                        fs::remove_dir(of(&second, file)).unwrap()
                    }
                    Delete(file) => fs::remove_file(of(&second, file)).unwrap(),
                }
            }
            // Whatever comes next finishes it.
            let command = ["pull", "push", "back"][stop % 3];
            typed(&second, &[command], "y\n");
            if command == "back" {
                pull(&second);
            }
            let name = format!("{new}, {stop} steps, {command}");
            assert_eq!(
                fs::read_to_string(of(&second, new)).unwrap(),
                "new\n",
                "{name}"
            );
            assert_eq!(
                fs::read_to_string(of(&second, "zz/f")).unwrap(),
                "2\n",
                "{name}"
            );
            assert!(
                typed(&second, &["diff"], "").contains("nothing was changed"),
                "{name}"
            );
            assert!(
                typed(&second, &["push"], "").contains("nothing to send"),
                "{name}"
            );
            let aside = |folder: &str| {
                let names = fs::read_dir(of(&second, folder)).unwrap();
                let names = names.map(|entry| entry.unwrap().file_name());
                names
                    .filter(|name| name.to_string_lossy().contains(".one-"))
                    .count()
            };
            assert_eq!(aside("") + aside("zz"), 0, "{name}");
        }
    }
}

/// The same, stopped by a folder that can't be written to.
#[test]
fn a_folder_that_is_read_only_for_a_while() {
    for (old, new) in [("x", "x/a"), ("x/a", "x")] {
        let Some((first, second)) = two() else { return };
        let of = |machine: &Machine, file: &str| machine.home(".config/one").join(file);
        write(&of(&first, old), "old\n");
        write(&of(&first, "zz/f"), "1\n");
        push(&first);
        pull(&second);
        fs::remove_file(of(&first, old)).unwrap();
        let _ = fs::remove_dir(of(&first, "x"));
        push(&first);
        write(&of(&first, new), "new\n");
        write(&of(&first, "zz/f"), "2\n");
        push(&first);
        let may = |mode| {
            fs::set_permissions(of(&second, "zz"), fs::Permissions::from_mode(mode)).unwrap();
        };
        may(0o555);
        assert_eq!(second.typed(&["pull"], "y\n").1, 1);
        may(0o755);
        pull(&second);
        assert_eq!(fs::read_to_string(of(&second, new)).unwrap(), "new\n");
        assert_eq!(fs::read_to_string(of(&second, "zz/f")).unwrap(), "2\n");
        assert!(typed(&second, &["push"], "").contains("nothing to send"));
    }
}

/// A link in a folder of the setup, which is a file on the other machines by now.
#[test]
fn a_folder_with_a_link_in_it_becomes_a_file() {
    let Some((first, second)) = two() else { return };
    write(&first.home(".config/one/x/y"), "y\n");
    push(&first);
    pull(&second);
    fs::rename(second.home(".config/one/x/y"), second.home("y")).unwrap();
    symlink(second.home("y"), second.home(".config/one/x/y")).unwrap();
    fs::remove_dir_all(first.home(".config/one/x")).unwrap();
    push(&first);
    write(&first.home(".config/one/x"), "x\n");
    write(&first.home(TOOLS), "fd\n");
    push(&first);
    let shown = pull(&second);
    assert!(shown.contains("left out: ~/.config/one/x: "), "{shown}");
    assert_eq!(read(&second, TOOLS), "fd\n");
    assert!(second.home(".config/one/x/y").is_symlink());
    assert_eq!(read(&second, "y"), "y\n");
    assert!(typed(&second, &["push"], "").contains("nothing to send"));
}

/// chezmoi and `one` write it by a longer name first, which every machine has to allow.
#[test]
fn a_name_that_is_too_long() {
    let Some((first, second)) = two() else { return };
    let long = "n".repeat(201);
    let fits = format!(".config/one/{}", "n".repeat(200));
    write(&first.home(&fits), "x\n");
    write(&first.home(&format!(".config/one/{long}")), "x\n");
    write(&first.home(&format!(".config/one/{long}d/x")), "x\n");
    let shown = push(&first);
    assert_eq!(shown.matches("its name is too long").count(), 2, "{shown}");
    pull(&second);
    assert_eq!(read(&second, &fits), "x\n");
    write(&first.home(&long), "x\n");
    let output = first.one(&["add", first.home(&long).to_str().unwrap()]);
    let said = String::from_utf8(output.stderr).unwrap();
    assert!(
        !output.status.success() && said.contains("too long"),
        "{said}"
    );
}
