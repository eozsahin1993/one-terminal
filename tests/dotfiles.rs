//! `one add`, `one remove` and `one files`: someone's own dotfiles move into the setup, and each
//! machine gets what is meant for it. Above all: nothing gets to a machine that it isn't for.

mod common;

use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};

use common::{Machine, write};

const LIST: &str = ".config/one/files";
const SETTINGS: &str = ".claude/settings.json";
const SCRIPT: &str = ".claude/line.sh";
const NOTES: &str = ".config/tasks/notes";

/// Machines of these names with the same setup, or None if there is no chezmoi to test with.
fn machines<const N: usize>(names: [&str; N]) -> Option<[Machine; N]> {
    let first = Machine::synced();
    let mut all: Vec<Machine> = (1..N).map(|_| first.next()).collect();
    all.insert(0, first);
    for (machine, name) in all.iter().zip(names) {
        write(&machine.path("name"), &format!("{name}\n"));
        if !machine.use_chezmoi() {
            return None;
        }
    }
    all[1..].iter().for_each(|machine| _ = pull(machine));
    all.try_into().ok()
}

fn read(machine: &Machine, file: &str) -> String {
    fs::read_to_string(machine.home(file)).unwrap()
}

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

/// `one add`, and yes if it asks.
fn add(machine: &Machine, file: &str, more: &[&str]) -> String {
    let file = machine.home(file);
    typed(
        machine,
        &[&["add", file.to_str().unwrap()], more].concat(),
        "y\n",
    )
}

fn cant_add(machine: &Machine, file: &str, more: &[&str]) -> String {
    let file = machine.home(file);
    stopped(
        machine,
        &[&["add", file.to_str().unwrap()], more].concat(),
        "n\n",
    )
}

fn remove(machine: &Machine, file: &str) -> String {
    typed(
        machine,
        &["remove", machine.home(file).to_str().unwrap()],
        "",
    )
}

fn mode(machine: &Machine, file: &str) -> u32 {
    let about = fs::metadata(machine.home(file)).unwrap();
    about.permissions().mode() & 0o777
}

/// A folder of dotfiles, and the links that lead into it from where programs look.
fn with_dotfiles(machine: &Machine) {
    let own = |file: &str| machine.home("dotfiles").join(file);
    write(&own("claude/settings.json"), "{\"theme\": \"mine\"}\n");
    write(&own("claude/line.sh"), "#!/bin/sh\necho line\n");
    write(&own("notes/one.md"), "one\n");
    write(&own("notes/two.md"), "two\n");
    write(&own("notes/old/three.md"), "three\n");
    let set = |file: &str, mode| {
        fs::set_permissions(own(file), fs::Permissions::from_mode(mode)).unwrap();
    };
    set("claude/line.sh", 0o755);
    set("notes/two.md", 0o600);
    fs::create_dir_all(machine.home(".claude")).unwrap();
    fs::create_dir_all(machine.home(".config/tasks")).unwrap();
    symlink(own("claude/settings.json"), machine.home(SETTINGS)).unwrap();
    symlink(own("claude/line.sh"), machine.home(SCRIPT)).unwrap();
    symlink(own("notes"), machine.home(NOTES)).unwrap();
}

#[test]
fn a_folder_of_dotfiles_moves_in() {
    let Some([air, mini, work]) = machines(["air", "mini", "work"]) else {
        return;
    };
    with_dotfiles(&air);
    let shown = add(&air, SETTINGS, &["--only", "here"]);
    assert!(shown.contains("a link to ~/dotfiles/claude"), "{shown}");
    let its = format!("only for {}", name(&air));
    assert!(shown.contains(&format!("{its} (this one)")), "{shown}");
    add(&air, SCRIPT, &["--only", "here"]);
    let shown = add(&air, NOTES, &[]);
    assert!(shown.contains("for all machines"), "{shown}");
    for file in [SETTINGS, SCRIPT, NOTES] {
        assert!(!air.home(file).is_symlink(), "{file}");
    }
    assert_eq!(read(&air, SETTINGS), "{\"theme\": \"mine\"}\n");
    // What they led to is as it was.
    assert_eq!(
        read(&air, "dotfiles/claude/settings.json"),
        read(&air, SETTINGS)
    );
    assert_eq!(read(&air, "dotfiles/notes/old/three.md"), "three\n");

    let files = typed(&air, &["files"], "");
    let has = |files: &str, place: &str, about: &str| {
        let line = files.lines().find(|line| line.starts_with(place));
        assert!(line.is_some_and(|line| line.contains(about)), "{files}");
    };
    has(
        &files,
        "~/.claude/settings.json",
        &format!("{its} (this one), not sent yet"),
    );
    has(
        &files,
        "~/.config/tasks/notes/",
        "for all machines, 3 files, not sent yet",
    );
    let shown = push(&air);
    assert!(
        shown.contains(&format!(
            "{its}: ~/.claude/line.sh, ~/.claude/settings.json\n"
        )),
        "{shown}"
    );
    assert!(!typed(&air, &["files"], "").contains("not sent"));

    // Neither the file nor what is in it gets to a machine that it isn't for.
    let shown = pull(&work);
    assert!(shown.contains("only for other machines"), "{shown}");
    assert!(
        !shown.contains("mine") && !shown.contains("echo line"),
        "{shown}"
    );
    assert!(!work.home(".claude").exists());
    assert_eq!(read(&work, &format!("{NOTES}/old/three.md")), "three\n");
    assert_eq!(mode(&work, &format!("{NOTES}/two.md")), 0o600);
    assert!(pull(&work).ends_with("up to date\n"));
    assert!(!pull(&work).contains("only for other"), "said once");
    assert!(typed(&work, &["diff"], "").contains("nothing was changed"));
    assert!(push(&work).contains("nothing to send"));
    has(&typed(&work, &["files"], ""), "~/.claude/line.sh", &its);

    // This one too.
    pull(&mini);
    assert!(!mini.home(SETTINGS).exists());
    let shown = add(&mini, SETTINGS, &[]);
    let both = format!("{its}, {} (this one)", name(&mini));
    assert!(shown.contains(&both), "{shown}");
    assert!(shown.contains("To get it: one pull"), "{shown}");
    add(&mini, SCRIPT, &[]);
    let shown = pull(&mini);
    assert!(shown.contains("echo line"), "it can run: {shown}");
    assert_eq!(read(&mini, SETTINGS), read(&air, SETTINGS));
    assert_eq!(mode(&mini, SCRIPT), 0o755);
    push(&mini);
    pull(&air);

    // From now on they go around, and so do new files in the folder.
    write(&air.home(SETTINGS), "{\"theme\": \"newer\"}\n");
    push(&air);
    write(&mini.home(NOTES).join("four.md"), "four\n");
    push(&mini);
    pull(&mini);
    assert_eq!(read(&mini, SETTINGS), "{\"theme\": \"newer\"}\n");
    let shown = pull(&work);
    assert!(!shown.contains("newer"), "{shown}");
    assert!(!work.home(".claude").exists());
    pull(&air);
    for machine in [&air, &work] {
        assert_eq!(read(machine, &format!("{NOTES}/four.md")), "four\n");
    }
}

/// Both had the same dotfiles repo, so the links are there already on the second one.
#[test]
fn the_second_machine_has_the_same_links() {
    let Some([air, mini]) = machines(["air", "mini"]) else {
        return;
    };
    with_dotfiles(&air);
    with_dotfiles(&mini);
    write(&mini.home("dotfiles/claude/settings.json"), "older\n");
    for file in [SETTINGS, SCRIPT, NOTES] {
        add(&air, file, &["--only", "here"]);
    }
    push(&air);
    pull(&mini);
    for file in [SETTINGS, SCRIPT, NOTES] {
        assert!(mini.home(file).is_symlink(), "{file}");
        let shown = add(&mini, file, &[]);
        assert!(shown.contains("To get it: one pull"), "{shown}");
        assert!(!mini.home(file).is_symlink(), "{file}");
    }
    pull(&mini);
    assert_eq!(read(&mini, SETTINGS), read(&air, SETTINGS));
    assert_eq!(mode(&mini, SCRIPT), 0o755);
    assert_eq!(read(&mini, "dotfiles/claude/settings.json"), "older\n");
    push(&mini);
    pull(&air);

    // What either changes gets to the other, a new file too.
    write(&mini.home(NOTES).join("one.md"), "newer\n");
    write(&mini.home(NOTES).join("four.md"), "four\n");
    push(&mini);
    pull(&air);
    assert_eq!(read(&air, &format!("{NOTES}/one.md")), "newer\n");
    assert_eq!(read(&air, &format!("{NOTES}/four.md")), "four\n");
    assert_eq!(read(&air, "dotfiles/notes/one.md"), "one\n");
}

#[test]
fn taken_out_it_stays_on_every_machine() {
    let Some([air, mini]) = machines(["air", "mini"]) else {
        return;
    };
    write(&air.home(".inputrc"), "one\n");
    write(&air.home("notes/a.md"), "a\n");
    add(&air, ".inputrc", &[]);
    add(&air, "notes", &[]);
    push(&air);
    pull(&mini);

    remove(&air, ".inputrc");
    let shown = remove(&air, "notes");
    assert!(shown.contains("It stays where it is"), "{shown}");
    assert!(typed(&air, &["files"], "").contains("taken out, not sent yet"));
    let shown = push(&air);
    assert!(
        shown.contains("taken out, but it stays where it is"),
        "{shown}"
    );
    pull(&mini);
    for machine in [&air, &mini] {
        assert_eq!(read(machine, ".inputrc"), "one\n");
        assert_eq!(read(machine, "notes/a.md"), "a\n");
        let files = typed(machine, &["files"], "");
        assert!(
            !files.contains("inputrc") && !files.contains("notes"),
            "{files}"
        );
        write(&machine.home("notes/b.md"), "b\n");
        write(&machine.home(".inputrc"), "two\n");
        assert!(push(machine).contains("nothing to send"));
    }
    assert!(
        stopped(
            &mini,
            &["remove", mini.home(".inputrc").to_str().unwrap()],
            ""
        )
        .contains("isn't part")
    );

    // And back in: the other one had a version of its own by then.
    write(&air.home(".inputrc"), "three\n");
    add(&air, ".inputrc", &[]);
    push(&air);
    pull(&mini);
    assert_eq!(read(&mini, ".inputrc"), "three\n");
}

#[test]
fn fewer_machines_and_all_again() {
    let Some([air, mini]) = machines(["air", "mini"]) else {
        return;
    };
    write(&air.home(".inputrc"), "one\n");
    add(&air, ".inputrc", &[]);
    push(&air);
    pull(&mini);
    let shown = add(&air, ".inputrc", &["--only", "here"]);
    assert!(shown.contains("has it already keeps its file"), "{shown}");
    write(&air.home(".inputrc"), "two\n");
    push(&air);
    let shown = pull(&mini);
    assert!(!shown.contains("two"), "{shown}");
    assert_eq!(read(&mini, ".inputrc"), "one\n");
    // Without the list, it isn't for all.
    fs::remove_file(mini.home(LIST)).unwrap();
    let shown = typed(&mini, &["pull"], "y\n");
    assert!(!shown.contains("two"), "{shown}");
    assert_eq!(read(&mini, ".inputrc"), "one\n");

    add(&air, ".inputrc", &["--everywhere"]);
    push(&air);
    pull(&mini);
    assert_eq!(read(&mini, ".inputrc"), "two\n");
}

#[test]
fn a_folder_with_a_file_for_another_machine() {
    let Some([air, mini]) = machines(["air", "mini"]) else {
        return;
    };
    write(&mini.home("notes/x"), "of mini\n");
    write(&mini.home("notes/y"), "y\n");
    add(&mini, "notes", &[]);
    add(&mini, "notes/x", &["--only", "here"]);
    push(&mini);
    pull(&air);
    let shown = cant_add(&air, "notes", &["--only", "here"]);
    assert!(
        shown.contains(&format!(
            "~/notes/x is only for {}, so nothing was",
            name(&mini)
        )),
        "{shown}"
    );
    pull(&air);
    assert!(!air.home("notes/x").exists());
    assert_eq!(read(&air, "notes/y"), "y\n");
}

/// Both say something about the same file, before either hears of the other.
#[test]
fn two_say_who_has_it() {
    let Some([air, mini, other]) = machines(["air", "mac", "mac"]) else {
        return;
    };
    write(&air.home(".inputrc"), "one\n");
    add(&air, ".inputrc", &["--only", "here"]);
    push(&air);
    pull(&mini);
    pull(&other);
    add(&mini, ".inputrc", &[]);
    push(&mini);
    add(&other, ".inputrc", &[]);
    push(&other);
    let shown = typed(&other, &["files"], "");
    for machine in [&air, &mini, &other] {
        assert!(shown.contains(&name(machine)), "{shown}");
    }
    // By its name, from another machine.
    pull(&air);
    add(
        &air,
        ".inputrc",
        &["--only", &format!("here,{}", name(&mini).to_uppercase())],
    );
    push(&air);
    write(&air.home(".inputrc"), "two\n");
    push(&air);
    pull(&mini);
    pull(&other);
    assert_eq!(read(&mini, ".inputrc"), "two\n");
    assert!(!other.home(".inputrc").exists());
}

#[test]
fn undone_again() {
    let Some([air, mini]) = machines(["air", "mini"]) else {
        return;
    };
    write(&air.home(".inputrc"), "one\n");
    add(&air, ".inputrc", &["--only", "here"]);
    push(&air);
    remove(&air, ".inputrc");
    push(&air);
    typed(&air, &["back"], "y\n");
    assert_eq!(read(&air, ".inputrc"), "one\n");
    push(&air);
    pull(&mini);
    assert!(!mini.home(".inputrc").exists());
}

#[test]
fn what_cant_go_along() {
    let machine = Machine::synced();
    let home = |file: &str| machine.home(file);
    let secret = format!("export TOKEN=ghp_{}\n", "a1B2".repeat(9));
    write(&home("dotfiles/keys"), &secret);
    symlink(home("dotfiles/keys"), home(".keys")).unwrap();
    symlink(home("gone"), home(".broken")).unwrap();
    write(&home(".netrc"), "x\n");
    symlink(home(".netrc"), home(".by-another-name")).unwrap();
    write(&home("mixed/fine"), "x\n");
    write(&home("mixed/keys"), &secret);
    write(&home("repo/.git/HEAD"), "x\n");
    for number in 0..301 {
        write(&home(&format!("many/{number}")), "x\n");
    }
    write(&home(".inputrc"), "x\n");
    for (file, more, says) in [
        (".keys", &[][..], "would leave this machine"),
        (".broken", &[], "a link to something that isn't there"),
        (".by-another-name", &[], "made for keys or passwords"),
        ("mixed", &[], "would leave this machine"),
        ("repo", &[], "a git repo of its own"),
        ("many", &[], "301 files"),
        (
            ".config/one/theme",
            &["--only", "here"],
            "all machines have the same",
        ),
        (LIST, &["--only", "here"], "there is no"),
        (".inputrc", &["--only", "nowhere"], "no machine \"nowhere\""),
    ] {
        let shown = cant_add(&machine, file, more);
        assert!(shown.contains(says), "{file}: {shown}");
        assert!(!shown.contains("a1B2"), "{shown}");
    }
    assert!(home(".keys").is_symlink());
    assert!(!home(LIST).exists());
    // A link needs a yes from someone.
    write(&home("dotfiles/x"), "x\n");
    symlink(home("dotfiles/x"), home(".x")).unwrap();
    let output = machine.one(&["add", home(".x").to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(1));
    typed(&machine, &["add", home(".x").to_str().unwrap()], "n\n");
    assert!(home(".x").is_symlink());
    assert!(typed(&machine, &["diff"], "").contains("nothing was changed"));
    for args in [
        &["add"][..],
        &["add", "x", "--only"],
        &["add", "--only", "here"],
        &["remove"],
        &["add", "x", "--al"],
    ] {
        assert_eq!(machine.one(args).status.code(), Some(2), "{args:?}");
    }
}

/// It can't tell who gets what, so nobody gets anything.
#[test]
fn a_list_that_cant_be_read() {
    let Some([air, mini]) = machines(["air", "mini"]) else {
        return;
    };
    write(&air.home(".inputrc"), "one\n");
    add(&air, ".inputrc", &["--only", "here"]);
    push(&air);
    write(&air.home(LIST), "air ~/.inputrc\n");
    for command in ["push", "pull", "diff", "files"] {
        let shown = stopped(&air, &[command], "");
        assert!(shown.contains("Nothing was changed"), "{command}: {shown}");
    }
    // From the server.
    air.git(&air.path("other"), &["pull", "-q"]);
    write(&air.other("files"), "air ~/.inputrc\n");
    air.send_from_other();
    let shown = stopped(&mini, &["pull"], "y\n");
    assert!(shown.contains("Nothing was changed"), "{shown}");
    assert!(!mini.home(".inputrc").exists());
}

/// The one that goes back may not even have the file.
#[test]
fn going_back_gives_nothing_to_more_machines() {
    let Some([air, mini, work]) = machines(["air", "mini", "work"]) else {
        return;
    };
    // The list before knows nothing of it, or has it for more.
    write(&air.home(".inputrc"), "one\n");
    write(&air.home(".other"), "one\n");
    add(&air, ".other", &["--only", "here"]);
    push(&air);
    pull(&mini);
    add(&mini, ".other", &[]);
    pull(&mini);
    push(&mini);
    pull(&work);
    pull(&air);
    add(&air, ".inputrc", &["--only", "here"]);
    add(&air, ".other", &["--only", "here"]);
    push(&air);
    pull(&work);
    for _ in 0..2 {
        typed(&work, &["back"], "y\n");
        push(&work);
        write(&air.home(".inputrc"), "secret\n");
        write(&air.home(".other"), "secret\n");
        pull(&air);
        push(&air);
        for machine in [&mini, &work] {
            let shown = pull(machine);
            assert!(!shown.contains("secret"), "{shown}");
            assert!(!machine.home(".inputrc").exists());
        }
        assert_eq!(read(&mini, ".other"), "one\n");
        assert!(!work.home(".other").exists());
        let list = read(&work, LIST);
        let air = name(&air);
        assert!(
            list.contains(&format!("\n{air}: ~/.inputrc\n{air}: ~/.other\n")),
            "{list}"
        );
    }
    // All again, while one of them had gone back.
    typed(&work, &["back"], "y\n");
    add(&air, ".inputrc", &["--everywhere"]);
    push(&air);
    pull(&work);
    assert_eq!(read(&work, ".inputrc"), "secret\n");
    assert!(typed(&work, &["diff"], "").contains("nothing was changed"));
}

/// Someone deletes the list by hand, in the repo.
#[test]
fn a_list_that_is_gone() {
    let Some([air, mini]) = machines(["air", "mini"]) else {
        return;
    };
    write(&air.home(".inputrc"), "one\n");
    add(&air, ".inputrc", &["--only", "here"]);
    push(&air);
    pull(&mini);
    air.git(&air.path("other"), &["pull", "-q"]);
    fs::remove_file(air.other("files")).unwrap();
    air.send_from_other();
    pull(&mini);
    assert!(!mini.home(".inputrc").exists());
    push(&mini);
    pull(&air);
    let line = format!("{}: ~/.inputrc\n", name(&air));
    assert!(read(&air, LIST).contains(&line));

    // Only its line, in the repo and here
    air.git(&air.path("other"), &["pull", "-q"]);
    write(&air.other("files"), "# x\n");
    air.send_from_other();
    write(&mini.home(LIST), "# x\n");
    pull(&mini);
    assert!(!mini.home(".inputrc").exists());
    push(&mini);
    pull(&air);
    assert!(read(&air, LIST).contains(&line));
}

/// What the list calls this machine.
fn name(machine: &Machine) -> String {
    let named = fs::read_to_string(machine.setup.state.join("name")).unwrap();
    named.lines().next().unwrap().to_string()
}

/// Taking a folder out and adding it again must not make a file in it one for all.
#[test]
fn out_and_in_again() {
    for tells_in_between in [false, true] {
        let Some([air, mini]) = machines(["air", "mini"]) else {
            return;
        };
        write(&air.home("notes/x"), "secret\n");
        write(&air.home("notes/y"), "one\n");
        add(&air, "notes", &[]);
        add(&air, "notes/x", &["--only", "here"]);
        push(&air);
        pull(&mini);

        remove(&mini, "notes");
        if tells_in_between {
            push(&mini);
            pull(&air);
        }
        let shown = add(&mini, "notes", &[]);
        push(&mini);
        for _ in 0..2 {
            pull(&air);
            write(&air.home("notes/x"), "secret too\n");
            write(&air.home("notes/y"), "two\n");
            push(&air);
            let shown = pull(&mini);
            assert!(!shown.contains("secret"), "{shown}");
            assert!(!mini.home("notes/x").exists(), "{tells_in_between}");
        }
        assert_eq!(read(&mini, "notes/y"), "two\n");
        assert!(shown.contains("~/notes/x is taken out"), "{shown}");
        // It's back only for the one that had it.
        let shown = add(&air, "notes/x", &[]);
        assert!(
            shown.contains(&format!("only for {} (this one)", name(&air))),
            "{shown}"
        );
        push(&air);
        pull(&mini);
        assert!(!mini.home("notes/x").exists());
    }
}

/// macOS may call two of them the same, and neither knows of the other yet.
#[test]
fn no_two_machines_have_one_name() {
    let Some([one, two, three]) = machines(["mac", "mac", "mac"]) else {
        return;
    };
    let all = [(&one, ".one"), (&two, ".two"), (&three, ".three")];
    for (machine, file) in &all[..2] {
        write(&machine.home(file), "secret\n");
        add(machine, file, &["--only", "here"]);
    }
    push(&one);
    push(&two);
    // No list has the name of the first one any more.
    pull(&one);
    add(&one, ".one", &["--everywhere"]);
    push(&one);
    write(&three.home(".three"), "secret\n");
    add(&three, ".three", &["--only", "here"]);
    push(&three);
    write(&one.home(".later"), "secret\n");
    add(&one, ".later", &["--only", "here"]);
    push(&one);
    all.iter().for_each(|(machine, _)| _ = pull(machine));
    for (machine, own) in all {
        for file in [".two", ".three", ".later"] {
            let is_its = file == own || (file, own) == (".later", ".one");
            assert_eq!(machine.home(file).exists(), is_its, "{own}: {file}");
        }
        assert!(name(machine).starts_with("mac-"), "{}", name(machine));
    }
}

/// A new Mac can get the whole home folder of the old one, which goes on being used.
#[test]
fn a_home_that_was_copied() {
    let Some([air, copy]) = machines(["air", "air"]) else {
        return;
    };
    write(&air.home(".inputrc"), "secret\n");
    add(&air, ".inputrc", &["--only", "here"]);
    push(&air);
    let of = |machine: &Machine| machine.setup.state.join("name");
    fs::copy(of(&air), of(&copy)).unwrap();
    let shown = pull(&copy);
    assert!(shown.contains("was another machine's"), "{shown}");
    assert!(!copy.home(".inputrc").exists());
    assert!(!pull(&copy).contains("was another"), "said once");
    let shown = add(&copy, ".inputrc", &[]);
    assert_ne!(name(&air), name(&copy));
    assert!(shown.contains(&name(&air)), "{shown}");
}

/// On a Mac's disk, these are the same file.
#[test]
fn in_other_capitals() {
    let Some([air, mini]) = machines(["air", "mini"]) else {
        return;
    };
    write(&air.home("notes/private.md"), "secret\n");
    if !air.home("Notes/PRIVATE.md").exists() {
        return;
    }
    write(&air.home("notes/fine.md"), "fine\n");
    write(&air.home(".inputrc"), "one\n");
    add(&air, "notes", &[]);
    add(&air, ".inputrc", &[]);
    let shown = add(&air, "Notes/Private.md", &["--only", "here"]);
    assert!(shown.contains("~/notes/private.md is part"), "{shown}");
    push(&air);
    // One that is shared, and a folder that has another name on the disk than in the setup.
    fs::create_dir(mini.home("Notes")).unwrap();
    let shown = pull(&mini);
    assert!(!shown.contains("secret"), "{shown}");
    assert!(!mini.home("notes/private.md").exists());
    add(&air, ".InputRC", &["--only", "here"]);
    write(&air.home(".inputrc"), "secret\n");
    push(&air);
    write(&mini.home("Notes/own.md"), "of mini\n");
    add(&mini, "Notes/own.md", &["--only", "here"]);
    let shown = pull(&mini);
    assert!(!shown.contains("secret"), "{shown}");
    assert_eq!(read(&mini, ".inputrc"), "one\n");
    push(&mini);
    let shown = pull(&air);
    assert!(!shown.contains("of mini"), "{shown}");
    assert!(!air.home("notes/own.md").exists());

    // One name in two forms, each with another way to write what is over a letter.
    let (one, other) = (
        "notes/\u{be44}\u{439}\u{e9}",
        "notes/\u{1107}\u{1175}\u{438}\u{306}e\u{301}",
    );
    write(&air.home(one), "secret\n");
    add(&air, one, &["--only", "here"]);
    push(&air);
    fs::remove_file(air.home(one)).unwrap();
    write(&air.home(other), "secret too\n");
    push(&air);
    let shown = pull(&mini);
    assert!(!shown.contains("secret"), "{shown}");
    assert!(!mini.home(other).exists());

    let shown = remove(&air, "NOTES/Fine.md");
    assert!(shown.contains("~/notes/fine.md isn't part"), "{shown}");
    push(&air);
    assert!(!typed(&air, &["files"], "").contains("fine.md"));
}

/// What isn't for this machine isn't touched on it.
#[test]
fn a_link_where_it_isnt_for_this_machine() {
    let Some([air, mini]) = machines(["air", "mini"]) else {
        return;
    };
    with_dotfiles(&air);
    write(&mini.home(SETTINGS), "of mini\n");
    add(&mini, SETTINGS, &["--only", "here"]);
    push(&mini);
    pull(&air);
    let place = air.home(SETTINGS);
    for more in [["--only", &name(&mini)], ["--only", &name(&mini)]] {
        let output = air.one(&[&["add", place.to_str().unwrap()], &more[..]].concat());
        assert!(output.status.success(), "{output:?}");
        assert!(place.is_symlink());
    }
    assert_eq!(read(&air, SETTINGS), "{\"theme\": \"mine\"}\n");
}

/// Each says that its own is only for itself, before it hears of the other. There is one place for
/// both in the repo, so the first one has it.
#[test]
fn two_want_it_for_themselves() {
    let Some([air, mini]) = machines(["air", "mini"]) else {
        return;
    };
    write(&air.home(SETTINGS), "secret of air\n");
    write(&air.home("notes/x"), "secret of air\n");
    write(&mini.home(SETTINGS), "secret of mini\n");
    write(&mini.home("notes/x"), "secret of mini\n");
    add(&air, SETTINGS, &["--only", "here"]);
    add(&air, "notes", &["--only", "here"]);
    push(&air);
    add(&mini, SETTINGS, &["--only", "here"]);
    add(&mini, "notes/x", &["--only", "here"]);
    let shown = push(&mini);
    assert!(!shown.contains("secret of air"), "{shown}");
    assert!(
        shown.contains("so what is here stays here: ~/.claude/settings.json, ~/notes/x"),
        "{shown}"
    );
    for _ in 0..2 {
        let shown = pull(&mini);
        assert!(!shown.contains("secret of air"), "{shown}");
        let shown = pull(&air);
        assert!(!shown.contains("secret of mini"), "{shown}");
        push(&mini);
        push(&air);
    }
    for file in [SETTINGS, "notes/x"] {
        assert_eq!(read(&air, file), "secret of air\n");
        assert_eq!(read(&mini, file), "secret of mini\n");
    }
}

/// What was said of a file itself holds, whatever is said later of the folder that it's in.
#[test]
fn a_folder_for_all_with_a_file_that_isnt() {
    let Some([air, mini]) = machines(["air", "mini"]) else {
        return;
    };
    write(&air.home("notes/x"), "secret\n");
    write(&air.home("notes/y"), "y\n");
    add(&air, "notes", &["--only", "here"]);
    add(&air, "notes/x", &["--only", "here"]);
    push(&air);
    let shown = add(&air, "notes", &["--everywhere"]);
    assert!(shown.contains("~/notes/x is only for"), "{shown}");
    push(&air);
    pull(&mini);
    assert_eq!(read(&mini, "notes/y"), "y\n");
    assert!(!mini.home("notes/x").exists());
}

/// `one back` undoes that a file is for more machines, and never that it's for fewer.
#[test]
fn back_leaves_what_is_only_for_some() {
    let Some([air, mini]) = machines(["air", "mini"]) else {
        return;
    };
    // In a folder that is for all, and in one that goes along by itself.
    let files = ["notes/x", ".config/nvim/lua/x.lua"];
    write(&air.home("notes/y"), "one\n");
    add(&air, "notes", &[]);
    push(&air);
    pull(&mini);
    for file in files {
        write(&air.home(file), "-- secret\n");
        add(&air, file, &["--only", "here"]);
    }
    write(&air.home(".inputrc"), "secret\n");
    add(&air, ".inputrc", &["--only", "here"]);
    write(&air.home("notes/y"), "a mistake\n");
    let shown = typed(&air, &["back"], "y\n");
    assert!(shown.contains("stays only for them"), "{shown}");
    assert_eq!(read(&air, "notes/y"), "one\n");
    write(&air.home("notes/y"), "two\n");
    push(&air);
    let shown = pull(&mini);
    assert!(!shown.contains("secret"), "{shown}");
    assert_eq!(read(&mini, "notes/y"), "two\n");
    assert!(files.iter().all(|file| !mini.home(file).exists()));
    assert!(!mini.home(".inputrc").exists());
}

/// A version of a file from when only others had it isn't for whoever has it now.
#[test]
fn back_to_when_it_was_for_others() {
    let Some([air, mini, work]) = machines(["air", "mini", "work"]) else {
        return;
    };
    // So that each of them has a name.
    for (machine, file) in [(&air, ".air"), (&work, ".work")] {
        write(&machine.home(file), "x\n");
        add(machine, file, &["--only", "here"]);
        push(machine);
        pull(&mini);
    }
    for (file, now) in [(".inputrc", vec![&air]), (".other", vec![&air, &work])] {
        write(&mini.home(file), "secret of mini\nfine\n");
        let mut then = "here".to_string();
        if now.len() > 1 {
            then += &format!(",{}", name(&air));
        }
        add(&mini, file, &["--only", &then]);
        push(&mini);
        write(&mini.home(file), "fine\n");
        push(&mini);
        let now: Vec<String> = now.into_iter().map(name).collect();
        add(&mini, file, &["--only", &now.join(",")]);
        push(&mini);
    }
    for (machine, had_it) in [(&work, None), (&air, Some(".other"))] {
        pull(machine);
        assert_eq!(read(machine, ".other"), "fine\n");
        let mut has_been_back = false;
        for _ in 0..6 {
            let (shown, _) = machine.typed(&["back"], "y\n");
            let shown = shown + &typed(machine, &["diff"], "");
            for file in [".inputrc", ".other"] {
                let now = fs::read_to_string(machine.home(file)).unwrap_or_default();
                if had_it == Some(file) {
                    has_been_back |= now.contains("secret");
                } else {
                    assert!(!now.contains("secret"), "{file}");
                }
            }
            assert!(had_it.is_some() || !shown.contains("secret"), "{shown}");
        }
        assert_eq!(has_been_back, had_it.is_some());
    }
}

/// What `one push` shows of a file that is only for others is its name.
#[test]
fn taking_out_what_is_for_others() {
    let Some([air, mini]) = machines(["air", "mini"]) else {
        return;
    };
    write(&air.home("notes/x"), "secret\n");
    write(&air.home("notes/y"), "one\n");
    add(&air, "notes", &[]);
    add(&air, "notes/x", &["--only", "here"]);
    push(&air);
    pull(&mini);
    remove(&mini, "notes");
    let shown = typed(&mini, &["diff"], "") + &push(&mini);
    assert!(shown.contains("~/notes/x"), "{shown}");
    assert!(!shown.contains("secret"), "{shown}");
}

/// One in a folder that is for all, at a place that is only for another machine.
#[test]
fn a_file_of_its_own_at_the_place_of_another() {
    let Some([air, mini]) = machines(["air", "mini"]) else {
        return;
    };
    write(&air.home("notes/x"), "secret\n");
    write(&air.home("notes/y"), "y\n");
    add(&air, "notes", &[]);
    add(&air, "notes/x", &["--only", "here"]);
    push(&air);
    fs::remove_file(air.home("notes/x")).unwrap();
    push(&air);
    pull(&mini);
    let its = format!("~/notes/x            only for {}\n", name(&air));
    assert!(!typed(&mini, &["files"], "").contains(&its));
    write(&mini.home("notes/x"), "of mini\n");
    let shown = typed(&mini, &["files"], "");
    assert!(shown.contains(&its), "{shown}");
}

/// Of all that this machine has said, not only what others know of.
#[test]
fn a_list_that_was_never_sent_is_gone() {
    let Some([air, mini]) = machines(["air", "mini"]) else {
        return;
    };
    write(&air.home(".inputrc"), "secret\n");
    add(&air, ".inputrc", &["--only", "here"]);
    fs::remove_file(air.home(LIST)).unwrap();
    push(&air);
    let shown = pull(&mini);
    assert!(!shown.contains("secret"), "{shown}");
    assert!(!mini.home(".inputrc").exists());
}

/// A link can lead to files that are only for some, by another name.
#[test]
fn a_link_to_what_is_only_for_some() {
    let Some([air]) = machines(["air"]) else {
        return;
    };
    write(&air.home("dot/x"), "secret\n");
    write(&air.home("dot/y"), "y\n");
    add(&air, "dot", &[]);
    add(&air, "dot/x", &["--only", "here"]);
    symlink(air.home("dot"), air.home(".tool")).unwrap();
    symlink(air.home("dot/x"), air.home(".x")).unwrap();
    for file in [".tool", ".x"] {
        let shown = cant_add(&air, file, &[]);
        assert!(
            shown.contains(&format!("~/dot/x is only for {}", name(&air))),
            "{shown}"
        );
        assert!(air.home(file).is_symlink());
    }
    // The same checks as for a plain folder.
    let key = format!("token = ghp_{}\n", "a1B2".repeat(9));
    write(&air.home("dot/z"), &key);
    let shown = cant_add(&air, ".tool", &["--only", "here"]);
    assert!(shown.contains("~/.tool/z, line 1"), "{shown}");
    fs::remove_file(air.home("dot/z")).unwrap();
    add(&air, ".tool", &["--only", "here"]);
    assert!(!air.home(".tool").is_symlink());
}

/// `one init` offers to put copies in the place of links, and says what stays one.
#[test]
fn init_copies_nothing_that_is_only_for_some() {
    let Some([air, mini]) = machines(["air", "mini"]) else {
        return;
    };
    write(&air.home("dots/nvim/init.lua"), "-- secret\n");
    add(&air, "dots", &["--only", "here"]);
    push(&air);
    _ = fs::remove_dir_all(air.home(".config/nvim"));
    symlink(air.home("dots/nvim"), air.home(".config/nvim")).unwrap();
    let shown = typed(&air, &["init"], "y\ny\ny\n");
    let why = format!("~/dots/nvim/init.lua is only for {}", name(&air));
    assert!(shown.contains(&why), "{shown}");
    assert!(air.home(".config/nvim").is_symlink());
    push(&air);
    let shown = pull(&mini);
    assert!(!shown.contains("secret"), "{shown}");
}

/// Someone says so of a file, while others, who don't know that yet, open its folder.
#[test]
fn a_folder_is_opened_while_a_file_in_it_is_limited() {
    let Some([air, mini, work]) = machines(["air", "mini", "work"]) else {
        return;
    };
    for folder in ["notes", "more"] {
        write(&air.home(folder).join("x"), "secret\n");
        write(&air.home(folder).join("y"), "y\n");
        add(&air, folder, &["--only", "here"]);
    }
    push(&air);
    pull(&mini);
    pull(&work);
    add(&air, "notes/x", &["--only", "here"]);
    add(&air, "more/x", &["--only", "here"]);
    push(&air);
    add(&work, "notes", &[]);
    add(&mini, "more", &["--everywhere"]);
    let mut shown = String::new();
    for machine in [&work, &mini, &air, &work, &mini] {
        shown += &pull(machine);
        shown += &push(machine);
    }
    assert!(!shown.contains("secret"), "{shown}");
    for (machine, folder) in [(&work, "notes"), (&work, "more"), (&mini, "more")] {
        assert_eq!(read(machine, &format!("{folder}/y")), "y\n");
        assert!(!machine.home(folder).join("x").exists());
    }
}

/// Then all is as if nobody had taken it out.
#[test]
fn back_undoes_taking_it_out() {
    let Some([air, mini]) = machines(["air", "mini"]) else {
        return;
    };
    write(&air.home(".inputrc"), "one\n");
    write(&air.home("notes/x"), "one\n");
    write(&air.home(".mine"), "secret\n");
    add(&air, ".inputrc", &[]);
    add(&air, "notes", &[]);
    add(&air, ".mine", &["--only", "here"]);
    push(&air);
    pull(&mini);
    let list = read(&air, LIST);
    for file in [".inputrc", "notes", ".mine"] {
        remove(&air, file);
        typed(&air, &["back"], "y\n");
        assert_eq!(read(&air, LIST), list, "{file}");
        let shown = typed(&air, &["files"], "");
        assert!(!shown.contains("taken out"), "{shown}");
    }
    write(&air.home(".inputrc"), "two\n");
    write(&air.home("notes/x"), "two\n");
    push(&air);
    let shown = pull(&mini);
    assert!(!shown.contains("secret"), "{shown}");
    for file in [".inputrc", "notes/x"] {
        assert_eq!(read(&mini, file), "two\n");
    }
}

/// Then no `one pull` brings the file along again, and `one push` says what does.
#[test]
fn back_after_taking_it_out_was_sent() {
    let Some([air, mini]) = machines(["air", "mini"]) else {
        return;
    };
    write(&air.home(".inputrc"), "one\n");
    write(&air.home("notes/x"), "one\n");
    add(&air, ".inputrc", &[]);
    add(&air, "notes", &[]);
    push(&air);
    pull(&mini);
    for file in [".inputrc", "notes/x"] {
        remove(&air, file);
    }
    push(&air);
    typed(&air, &["back"], "y\n");
    let shown = push(&air);
    for left_out in [
        "left out: ~/.inputrc: until you add it again: one add\n",
        // The folder that it's in brings it.
        "left out: ~/notes/x: until the next one pull\n",
    ] {
        assert!(shown.contains(left_out), "{shown}");
    }
    pull(&air);
    let shown = push(&air);
    assert!(shown.contains("~/notes/x  (new)"), "{shown}");
    assert!(!shown.contains(".inputrc"), "{shown}");
    add(&air, ".inputrc", &[]);
    let shown = push(&air);
    assert!(shown.contains("~/.inputrc  (new)"), "{shown}");
}

/// A file that is for all, in a folder that isn't.
#[test]
fn back_leaves_what_is_for_all() {
    let Some([air, mini]) = machines(["air", "mini"]) else {
        return;
    };
    write(&air.home("notes/x"), "one\n");
    write(&air.home("notes/y"), "one\n");
    add(&air, "notes", &["--only", "here"]);
    add(&air, "notes/y", &["--everywhere"]);
    push(&air);
    pull(&mini);
    let list = read(&air, LIST);
    write(&air.home("notes/x"), "a mistake\n");
    typed(&air, &["back"], "y\n");
    assert_eq!(read(&air, "notes/x"), "one\n");
    assert_eq!(read(&air, LIST), list);
    write(&air.home("notes/y"), "two\n");
    push(&air);
    pull(&mini);
    assert_eq!(read(&mini, "notes/y"), "two\n");
}

/// Also past a version that took something out: that is no change of this machine.
#[test]
fn each_back_goes_one_further() {
    let Some([air, mini]) = machines(["air", "mini"]) else {
        return;
    };
    for text in ["1\n", "2\n", "3\n"] {
        write(&air.home(".inputrc"), text);
        if text == "1\n" {
            add(&air, ".inputrc", &[]);
        }
        push(&air);
    }
    write(&air.home(".other"), "x\n");
    add(&air, ".other", &[]);
    push(&air);
    pull(&mini);
    remove(&air, ".other");
    push(&air);
    pull(&mini);
    let mut texts = Vec::new();
    for _ in 0..3 {
        let shown = typed(&mini, &["back"], "y\n");
        assert!(shown.contains("undid the last change"), "{shown}");
        texts.push(read(&mini, ".inputrc"));
    }
    assert_eq!(texts, ["3\n", "2\n", "1\n"]);
    assert_eq!(read(&mini, ".other"), "x\n");
}

/// Killed after the link went, and before the copy came.
#[test]
fn stopped_while_a_link_becomes_a_file() {
    let machine = Machine::synced();
    write(&machine.home(".x.one-copy"), "mine\n");
    write(&machine.setup.state.join("copy-begun"), ".x");
    typed(&machine, &["diff"], "");
    typed(&machine, &["push"], "");
    assert_eq!(read(&machine, ".x"), "mine\n");
    assert!(!machine.home(".x.one-copy").exists());
    assert!(!machine.setup.state.join("copy-begun").exists());
}
