//! The `git` program, run in one folder.

use std::io;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

/// How long a server may take to answer.
const PATIENCE: Duration = Duration::from_secs(10);

pub struct Git<'a> {
    folder: &'a Path,
}

/// What `git status` says.
#[derive(Debug, Default, PartialEq)]
pub struct State {
    /// Files that differ from the last commit, new ones too.
    pub changed: Vec<String>,
    /// Commits only here, and commits only on the server as of the last fetch.
    /// None if this branch isn't on the server.
    pub ahead_behind: Option<(usize, usize)>,
}

impl<'a> Git<'a> {
    pub fn new(folder: &'a Path) -> Self {
        Git { folder }
    }

    /// Gets what is new on the server, without changing any file. False if it can't be reached.
    pub fn fetch(&self) -> io::Result<bool> {
        let mut fetch = self
            .command(&["fetch", "--quiet"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(cant_run)?;
        let start = Instant::now();
        loop {
            if let Some(status) = fetch.try_wait()? {
                return Ok(status.success());
            }
            if start.elapsed() > PATIENCE {
                fetch.kill()?;
                fetch.wait()?;
                return Ok(false);
            }
            thread::sleep(Duration::from_millis(2));
        }
    }

    pub fn state(&self) -> io::Result<State> {
        let output = self
            .command(&[
                "status",
                "--porcelain=v2",
                "--branch",
                "--no-renames",
                "--untracked-files=all",
                "-z",
            ])
            .output()
            .map_err(cant_run)?;
        if !output.status.success() {
            let message = String::from_utf8_lossy(&output.stderr);
            return Err(io::Error::other(message.trim().to_string()));
        }
        Ok(parse(&String::from_utf8_lossy(&output.stdout)))
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new("git");
        command
            .arg("-C")
            .arg(self.folder)
            // This repo and no other: if it is broken, git would take one that the folder is in.
            .arg("--git-dir=.git")
            .arg("--work-tree=.")
            .args(args)
            .env("GIT_TERMINAL_PROMPT", "0")
            // A git hook sets this, and `one` may be run from one.
            .env_remove("GIT_INDEX_FILE");
        command
    }
}

fn cant_run(error: io::Error) -> io::Error {
    io::Error::new(error.kind(), format!("can't run git: {error}"))
}

/// Reads `git status --porcelain=v2 --branch -z`: one entry each for the branch and for every file.
fn parse(output: &str) -> State {
    let mut state = State::default();
    for entry in output.split('\0') {
        // The path is the last field, and may have spaces in it.
        let fields = match entry.split(' ').next() {
            Some("1") => 9,
            Some("u") => 11,
            Some("?") => 2,
            _ => {
                if let Some(counts) = entry.strip_prefix("# branch.ab ") {
                    state.ahead_behind = counts
                        .split_once(' ')
                        .and_then(|(ahead, behind)| Some((count(ahead)?, count(behind)?)));
                }
                continue;
            }
        };
        if let Some(path) = entry.splitn(fields, ' ').nth(fields - 1) {
            state.changed.push(path.to_string());
        }
    }
    state
}

/// `+2` or `-2`
fn count(field: &str) -> Option<usize> {
    field.get(1..)?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_every_kind_of_file() {
        let output = "# branch.oid abc\0# branch.head main\0# branch.upstream origin/main\0\
            # branch.ab +2 -13\0\
            1 .M N... 100644 100644 100644 aaa bbb shell.zsh\0\
            u UU N... 100644 100644 100644 100644 aaa bbb ccc theme\0\
            ? a name with spaces\0";
        assert_eq!(
            parse(output),
            State {
                changed: vec![
                    "shell.zsh".into(),
                    "theme".into(),
                    "a name with spaces".into()
                ],
                ahead_behind: Some((2, 13)),
            }
        );
    }

    #[test]
    fn a_branch_that_was_never_sent_has_no_counts() {
        let output = "# branch.oid abc\0# branch.head main\0";
        assert_eq!(parse(output), State::default());
    }
}
