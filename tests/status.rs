//! `one status`, run as a program in a throwaway home.

mod common;

use std::fs;
use std::os::unix::process::ExitStatusExt;
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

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
    write(&machine.setup.folder.join("tools"), "bat\nsome/tap/wget\n");
    machine.commit_and_push(&machine.setup.folder);
    assert_eq!(
        machine.status(),
        "theme    tokyo-night\ntools    missing: some/tap/wget  (one pull)\nversion  up to date\n"
    );
    machine.install("wget");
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
fn a_missing_tool_without_a_setup() {
    let machine = Machine::new();
    machine.uninstall("fzf");
    assert!(
        machine
            .status()
            .contains("tools    missing: fzf  (one init)\n")
    );
}

#[test]
fn never_sent() {
    let machine = Machine::synced();
    let folder = &machine.setup.folder;
    let empty = machine.server().with_file_name("empty");
    let empty = empty.to_str().unwrap();
    machine.git(folder, &["init", "-q", "--bare", empty]);
    machine.git(folder, &["remote", "remove", "origin"]);
    machine.git(folder, &["remote", "add", "origin", empty]);
    assert!(
        machine
            .status()
            .ends_with("installed\nversion  never sent: one push\n")
    );
}

#[test]
fn not_on_a_branch() {
    let machine = Machine::synced();
    machine.git(&machine.setup.folder, &["checkout", "-q", "--detach"]);
    let version = "version  can't compare: the setup isn't on a branch\n";
    assert!(machine.status().ends_with(&format!("installed\n{version}")));

    machine.use_ssh("exit 255 #");
    let unreached = "version  couldn't reach your shared setup\n";
    assert!(
        machine
            .status()
            .ends_with(&format!("installed\n{unreached}{version}"))
    );
}

#[test]
fn a_branch_without_an_upstream() {
    let machine = Machine::synced();
    machine.git(&machine.setup.folder, &["branch", "--unset-upstream"]);
    assert!(
        machine
            .status()
            .ends_with("installed\nversion  can't compare: the branch has no upstream\n")
    );
}

#[test]
fn a_branch_that_is_gone_from_the_server() {
    let machine = Machine::synced();
    machine.git(&machine.server(), &["branch", "-m", "renamed"]);
    assert!(
        machine
            .status()
            .ends_with("installed\nversion  can't compare: the branch is gone from the server\n")
    );
}

#[test]
fn a_server_that_wants_a_login() {
    let machine = Machine::synced();
    // As ssh does with a passphrase: it asks a program if it has to, or else the terminal.
    machine.use_ssh(
        "[ \"$SSH_ASKPASS_REQUIRE\" = force ] || sleep 60
        \"$SSH_ASKPASS\" 'Enter passphrase:' || echo 'Permission denied (publickey).' >&2
        exit 255 #",
    );
    let start = Instant::now();
    assert!(
        machine
            .status()
            .ends_with("installed\nversion  couldn't look: the server wants a login\n")
    );
    assert!(start.elapsed() < Duration::from_secs(8), "it waited");
}

#[test]
fn stopping_one_stops_the_fetch_too() {
    let machine = Machine::synced();
    let pid_file = machine.server().with_file_name("pid");
    let ssh = format!("echo $$ >'{}'; exec sleep 60 #", pid_file.display());
    machine.use_ssh(&ssh);
    let mut one = machine.command(&["status"]).spawn().unwrap();
    let kill = |signal: &str, pid: &str| {
        let output = Command::new("kill").args([signal, pid]).output();
        output.unwrap().status.success()
    };
    let read_pid = || fs::read_to_string(&pid_file).unwrap_or_default();
    wait_for(|| read_pid().ends_with('\n'));
    // As Ctrl-C does, which a job in the background would ignore.
    assert!(kill("-TERM", &one.id().to_string()));
    assert_eq!(one.wait().unwrap().signal(), Some(15));
    wait_for(|| !kill("-0", read_pid().trim()));
}

/// Fails if it doesn't happen within a few seconds.
fn wait_for(happened: impl Fn() -> bool) {
    let start = Instant::now();
    while !happened() {
        assert!(start.elapsed() < Duration::from_secs(8), "waited too long");
        thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn a_server_that_cant_be_reached() {
    let machine = Machine::synced();
    machine.use_ssh("echo 'ssh: Could not resolve hostname example.invalid' >&2; exit 255 #");
    assert_eq!(
        machine.status(),
        "theme    tokyo-night\ntools    all installed\n\
         version  couldn't reach your shared setup\n"
    );
}

#[test]
fn a_setup_that_is_not_on_the_server() {
    let machine = Machine::synced();
    fs::remove_dir_all(machine.server()).unwrap();
    assert_eq!(
        machine.status(),
        "theme    tokyo-night\ntools    all installed\n\
         version  couldn't look: the setup isn't there, or this login has no access to it\n"
    );
}

#[test]
fn a_tag_that_is_only_here_stays() {
    for setting in ["fetch.pruneTags", "remote.origin.pruneTags"] {
        let machine = Machine::synced();
        let folder = &machine.setup.folder;
        machine.git(folder, &["config", setting, "true"]);
        machine.git(folder, &["tag", "mine"]);
        machine.status();
        // Fails if the tag is gone.
        machine.git(folder, &["rev-parse", "--verify", "refs/tags/mine"]);
    }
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

/// What `one status --json` prints.
fn json(machine: &Machine) -> String {
    let output = machine.one(&["status", "--json"]);
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn json_without_a_setup() {
    let machine = Machine::new();
    machine.uninstall("fzf");
    assert_eq!(
        json(&machine),
        "{\"theme\":null,\"own_theme\":null,\"shared_theme\":null,\"missing_tools\":[\"fzf\"],\
         \"syncs\":false,\"changed\":null,\"server\":null,\"version\":null,\
         \"to_get\":null,\"to_send\":null}\n"
    );
}

#[test]
fn json_says_what_differs() {
    let machine = Machine::synced();
    write(&machine.other().join("one"), "");
    machine.commit_and_push(&machine.other());
    write(&machine.setup.folder.join("say \"hi\""), "");
    let status = json(&machine);
    assert!(
        status.ends_with(
            ",\"syncs\":true,\"changed\":[\"say \\\"hi\\\"\"],\"server\":\"reached\",\
             \"version\":\"compared\",\"to_get\":1,\"to_send\":0}\n"
        ),
        "{status}"
    );
}

#[test]
fn json_says_when_it_cant_compare() {
    let machine = Machine::synced();
    machine.use_ssh("exit 255 #");
    let status = json(&machine);
    let end = "\"server\":\"not-reached\",\"version\":\"compared\",\"to_get\":0,\"to_send\":0}\n";
    assert!(status.ends_with(end), "{status}");

    machine.git(&machine.setup.folder, &["checkout", "-q", "--detach"]);
    let status = json(&machine);
    let end = "\"version\":\"not-on-a-branch\",\"to_get\":null,\"to_send\":null}\n";
    assert!(status.ends_with(end), "{status}");
}
