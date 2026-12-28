//! `one status`, run as a program in a throwaway home.

mod common;

use std::fs;

use common::{Machine, write};

#[test]
fn up_to_date() {
    let machine = Machine::synced();
    assert_eq!(
        machine.status(),
        "theme    tokyo-night\ntools    all installed\nversion  up to date\n"
    );
}

#[test]
fn behind() {
    let machine = Machine::synced();
    write(&machine.other().join("shell.zsh"), "alias g=git\n");
    machine.commit_and_push(&machine.other());
    assert_eq!(
        machine.status(),
        "theme    tokyo-night\ntools    all installed\nversion  1 to get: one pull\n"
    );
}

#[test]
fn ahead() {
    let machine = Machine::synced();
    write(&machine.setup.folder.join("shell.zsh"), "alias g=git\n");
    machine.commit(&machine.setup.folder);
    assert_eq!(
        machine.status(),
        "theme    tokyo-night\ntools    all installed\nversion  1 to send: one push\n"
    );
}

#[test]
fn ahead_and_behind() {
    let machine = Machine::synced();
    write(&machine.other().join("one"), "");
    machine.commit_and_push(&machine.other());
    write(&machine.setup.folder.join("two"), "");
    machine.commit(&machine.setup.folder);
    assert_eq!(
        machine.status(),
        "theme    tokyo-night\ntools    all installed\n\
         version  1 to get: one pull\nversion  1 to send: one push\n"
    );
}

#[test]
fn changed_here() {
    let machine = Machine::synced();
    write(&machine.setup.folder.join("tools"), "bat\n");
    write(&machine.setup.folder.join("nvim/my init.lua"), "");
    assert_eq!(
        machine.status(),
        "theme    tokyo-night\ntools    all installed\n\
         changed  only here: tools, nvim/my init.lua  (one diff, one push)\n\
         version  up to date\n"
    );
}

#[test]
fn a_missing_tool() {
    let machine = Machine::synced();
    write(&machine.setup.folder.join("tools"), "bat\nsome/tap/fd\n");
    machine.commit_and_push(&machine.setup.folder);
    assert_eq!(
        machine.status(),
        "theme    tokyo-night\ntools    missing: some/tap/fd  (one pull)\nversion  up to date\n"
    );
    machine.install("fd");
    assert!(machine.status().contains("tools    all installed\n"));
}

#[test]
fn another_theme() {
    let machine = Machine::synced();
    write(&machine.setup.state.join("theme"), "nord\n");
    assert_eq!(
        machine.status(),
        "theme    nord on this machine, tokyo-night on the others\n\
         tools    all installed\nversion  up to date\n"
    );
}

#[test]
fn no_setup_yet() {
    let machine = Machine::new();
    assert_eq!(
        machine.status(),
        "theme    none chosen: one theme\ntools    all installed\n\
         sync     off, nothing leaves this machine: one init\n"
    );
    assert!(!machine.setup.folder.exists(), "status only looks");
}

#[test]
fn never_sent() {
    let machine = Machine::synced();
    machine.git(&machine.setup.folder, &["branch", "--unset-upstream"]);
    assert!(
        machine
            .status()
            .ends_with("version  never sent: one push\n")
    );
}

#[test]
fn a_server_that_cant_be_reached() {
    let machine = Machine::synced();
    fs::remove_dir_all(machine.server()).unwrap();
    assert_eq!(
        machine.status(),
        "theme    tokyo-night\ntools    all installed\n\
         version  couldn't reach your shared setup\n"
    );
}

#[test]
fn a_broken_repo_is_an_error() {
    let machine = Machine::synced();
    fs::remove_file(machine.setup.folder.join(".git/HEAD")).unwrap();
    let output = machine.one(&["status"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).starts_with("one: "));
}

#[test]
fn an_unknown_command() {
    let output = Machine::new().one(&["stauts"]);
    assert_eq!(output.status.code(), Some(2));
}
