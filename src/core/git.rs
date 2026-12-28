//! The `git` program, run in one folder.

use std::io;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

use super::group;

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
    /// None if there is nothing on the server that this is compared with.
    pub ahead_behind: Option<(usize, usize)>,
    /// Not on any branch, but on a commit.
    pub detached: bool,
}

impl<'a> Git<'a> {
    pub fn new(folder: &'a Path) -> Self {
        Git { folder }
    }

    /// Gets what is new on the server, without changing any file. False if it can't be reached.
    ///
    /// For `one status` only, which would rather say so than wait: it gives up after `PATIENCE`.
    /// Syncing needs a fetch of its own, which takes as long as it takes and says what went wrong.
    pub fn fetch_for_status(&self) -> io::Result<bool> {
        self.fetch_within(PATIENCE)
    }

    fn fetch_within(&self, patience: Duration) -> io::Result<bool> {
        let mut fetch = self.command(&["fetch", "--quiet"]);
        fetch
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        group::run_within(&mut fetch, patience)
    }

    pub fn state(&self) -> io::Result<State> {
        Ok(parse(&self.output(&[
            "status",
            "--porcelain=v2",
            "--branch",
            "--no-renames",
            "--untracked-files=all",
            "-z",
        ])?))
    }

    /// Is anything of this repo on the server, as of the last fetch?
    pub fn is_on_server(&self) -> io::Result<bool> {
        let refs = self.output(&["for-each-ref", "--count=1", "refs/remotes"])?;
        Ok(!refs.is_empty())
    }

    /// What a git command prints, or its message if it fails.
    fn output(&self, args: &[&str]) -> io::Result<String> {
        let output = self.command(args).output().map_err(cant_run)?;
        if !output.status.success() {
            let message = String::from_utf8_lossy(&output.stderr);
            return Err(io::Error::other(message.trim().to_string()));
        }
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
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
        #[cfg(test)] // not the settings of whoever runs the tests
        command
            .env("HOME", self.folder)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1");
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
                if entry == "# branch.head (detached)" {
                    state.detached = true;
                } else if let Some(counts) = entry.strip_prefix("# branch.ab ") {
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
    use std::fs;
    use std::thread;
    use std::time::Instant;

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
                detached: false,
            }
        );
    }

    #[test]
    fn a_branch_that_was_never_sent_has_no_counts() {
        let output = "# branch.oid abc\0# branch.head main\0";
        assert_eq!(parse(output), State::default());
    }

    #[test]
    fn a_server_that_hangs_is_left_with_nothing_running() {
        let folder = std::env::temp_dir().join(format!("one-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        let git = Git::new(&folder);
        git.output(&["init", "-q"]).unwrap();
        git.output(&["remote", "add", "origin", "ssh://example.invalid/x"])
            .unwrap();
        // Git runs this in the setup folder, in place of ssh.
        git.output(&["config", "core.sshCommand", "echo $$ >pid; exec sleep 60 #"])
            .unwrap();

        let start = Instant::now();
        assert!(!git.fetch_within(Duration::from_secs(1)).unwrap());
        assert!(start.elapsed() < Duration::from_secs(10));

        let pid = fs::read_to_string(folder.join("pid")).unwrap();
        let runs = || {
            let kill = Command::new("kill").args(["-0", pid.trim()]).output();
            kill.unwrap().status.success()
        };
        while runs() && start.elapsed() < Duration::from_secs(10) {
            thread::sleep(Duration::from_millis(10));
        }
        assert!(!runs(), "the stand-in for ssh still runs");
        fs::remove_dir_all(&folder).unwrap();
    }
}
