//! The skill for agents, skills/one, names the commands that `one` has, and no others.

mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::thread;

use common::{Machine, write};

/// The files of the skill, with their names.
fn skill() -> Vec<(String, String)> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("skills/one");
    let files = fs::read_dir(folder).unwrap().map(|file| {
        let file = file.unwrap();
        let name = file.file_name().into_string().unwrap();
        (name, fs::read_to_string(file.path()).unwrap())
    });
    files.collect()
}

/// The commands of `one` in a text: what is in backticks, and the lines of code blocks.
fn commands(text: &str) -> Vec<String> {
    let mut commands = Vec::new();
    for (number, block) in text.split("```").enumerate() {
        let code: Vec<&str> = if number % 2 == 1 {
            block.lines().collect()
        } else {
            block.split('`').skip(1).step_by(2).collect()
        };
        let ours = code.iter().map(|code| code.trim());
        commands.extend(
            ours.filter(|code| *code == "one" || code.starts_with("one "))
                .map(String::from),
        );
    }
    commands
}

#[test]
fn every_command_is_in_the_skill() {
    let help = Machine::new().one(&["help"]);
    let help = String::from_utf8(help.stdout).unwrap();
    // Other files are read only when needed: all commands have to be where an agent looks first.
    let skill = skill();
    let (_, main) = skill.iter().find(|(name, _)| name == "SKILL.md").unwrap();
    let table: Vec<String> = main
        .lines()
        .filter_map(|line| line.strip_prefix('|')?.split('|').next())
        .flat_map(commands)
        .collect();
    let mut count = 0;
    for line in help.lines() {
        // Two spaces part a command from what it does.
        let command = line.split("  ").next().unwrap();
        assert!(
            table.iter().any(|named| named == command),
            "`{command}` isn't in the table of skills/one/SKILL.md"
        );
        count += 1;
    }
    assert!(count > 0);
}

#[test]
fn every_command_in_the_skill_works() {
    // Each once, with the first file that names it, and a few side by side.
    let mut all = BTreeMap::new();
    for (file, text) in skill() {
        for command in commands(&text) {
            all.entry(command).or_insert(file.clone());
        }
    }
    let all: Vec<(String, String)> = all.into_iter().collect();
    thread::scope(|scope| {
        for some in all.chunks(all.len().div_ceil(4)) {
            scope.spawn(move || some.iter().for_each(|(command, file)| works(command, file)));
        }
    });
}

fn works(command: &str, file: &str) {
    let args: Vec<&str> = command.split(' ').skip(1).collect();
    let output = Machine::synced().one(&args);
    // 2 is for a command that there isn't. `<theme>` is no theme, but `one theme` is there.
    assert_ne!(output.status.code(), Some(2), "{file}: `{command}`");
    // `one theme` takes any word for a theme, and fails with 1 if there is none.
    if args.first() == Some(&"theme") && !command.contains('<') {
        assert!(output.status.success(), "{file}: `{command}`");
    }
}

#[test]
fn the_status_in_the_skill_is_a_real_one() {
    let machine = Machine::synced();
    write(&machine.setup.state.join("theme"), "nord\n");
    write(&machine.setup.folder.join("tools"), "bat\n");
    let status = machine.one(&["status", "--json"]);
    let status = String::from_utf8(status.stdout).unwrap();
    assert!(
        skill().iter().any(|(_, text)| text.contains(&status)),
        "SKILL.md should show: {status}"
    );
}

#[test]
fn links_lead_somewhere() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("skills/one");
    for (file, text) in skill() {
        for link in text.split("](").skip(1) {
            let link = link.split(')').next().unwrap();
            assert!(
                link.starts_with("https://") || folder.join(link).is_file(),
                "{file}: {link}"
            );
        }
    }
}
