//! The `git` program, run in one folder.

use std::env;
use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

use super::System;

/// How long a server may take to answer.
const PATIENCE: Duration = Duration::from_secs(10);

pub struct Git<'a> {
    folder: &'a Path,
}

/// Did the server answer?
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Fetched {
    Yes,
    /// It did, but wants a password, a key's passphrase, or a yes to a server that is new here.
    WantsLogin,
    /// It did, but has no such repo, or doesn't show it to this login.
    NotFound,
    NotReached,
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
    /// This branch is tied to one on the server, which may be gone.
    pub has_upstream: bool,
}

impl<'a> Git<'a> {
    pub fn new(folder: &'a Path) -> Self {
        Git { folder }
    }

    /// Gets what is new on the server, without changing any file.
    ///
    /// For `one status` only, which would rather say so than wait or ask: it gives up after
    /// `PATIENCE`, and at once if the server wants a login that would have to be typed.
    /// Syncing needs a fetch of its own, without the limit, and which may ask.
    pub fn fetch_for_status(&self, system: &dyn System) -> io::Result<Fetched> {
        let mut said = nameless_file()?;
        // Without --prune, a branch that is gone from the server would still look up to date.
        // Tags stay in any case: git may be set to prune those too, also ones that are only here.
        let mut fetch = self.command(&["fetch", "--quiet", "--prune", "--no-prune-tags"]);
        fetch
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(said.try_clone()?)
            .env("LC_ALL", "C") // `why_not` reads the messages
            // Git and ssh both ask this program instead of the terminal, and it has no answer.
            // The ssh command stays the one that is set in git.
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_ASKPASS", "false")
            .env("SSH_ASKPASS", "false")
            .env("SSH_ASKPASS_REQUIRE", "force")
            // Git Credential Manager would open a window.
            .env("GCM_INTERACTIVE", "never");
        let ended = system.run_within(&mut fetch, PATIENCE).map_err(cant_run)?;
        if ended.is_some_and(|status| status.success()) {
            return Ok(Fetched::Yes);
        }
        let mut message = Vec::new();
        said.seek(SeekFrom::Start(0))?;
        said.read_to_end(&mut message)?;
        Ok(why_not(&String::from_utf8_lossy(&message)))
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
            // A git hook sets this, and `one` may be run from one.
            .env_remove("GIT_INDEX_FILE");
        command
    }
}

fn cant_run(error: io::Error) -> io::Error {
    io::Error::new(error.kind(), format!("can't run git: {error}"))
}

/// A file to write to and read back, already gone from its folder. Unlike with a pipe, a program
/// that git leaves behind, as ssh does to share a connection, can't keep us waiting for its end.
fn nameless_file() -> io::Result<File> {
    let path = env::temp_dir().join(format!("one-fetch-{}", std::process::id()));
    let _ = fs::remove_file(&path);
    let file = File::options()
        .read(true)
        .write(true)
        .create_new(true)
        .open(&path)?;
    fs::remove_file(&path)?;
    Ok(file)
}

/// What a message of git or ssh says about a fetch that failed.
fn why_not(message: &str) -> Fetched {
    let wants_login = [
        "could not read Username",
        "could not read Password",
        "Authentication failed",
        "Permission denied (",
        "Host key verification failed",
    ];
    if wants_login.iter().any(|sign| message.contains(sign)) {
        return Fetched::WantsLogin;
    }
    let not_found = message.lines().any(|line| {
        line.contains("does not appear to be a git repository")
            || (line.to_lowercase().contains("repository ") && line.contains("not found"))
    });
    if not_found {
        Fetched::NotFound
    } else {
        Fetched::NotReached
    }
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
                } else if entry.starts_with("# branch.upstream ") {
                    state.has_upstream = true;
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
                has_upstream: true,
            }
        );
    }

    #[test]
    fn a_branch_that_was_never_sent_has_no_counts() {
        let output = "# branch.oid abc\0# branch.head main\0";
        assert_eq!(parse(output), State::default());
    }

    #[test]
    fn knows_why_a_fetch_failed() {
        for message in [
            "fatal: could not read Username for 'https://example.com': terminal prompts disabled",
            "fatal: Authentication failed for 'https://example.com/x/'",
            "git@example.com: Permission denied (publickey).",
            "Host key verification failed.",
        ] {
            assert_eq!(why_not(message), Fetched::WantsLogin, "{message}");
        }
        for message in [
            "remote: Repository not found.\nfatal: repository 'https://example.com/x/' not found",
            "ERROR: Repository not found.\nfatal: Could not read from remote repository.",
            "fatal: '/x' does not appear to be a git repository",
        ] {
            assert_eq!(why_not(message), Fetched::NotFound, "{message}");
        }
        for message in [
            "fatal: unable to access 'https://example.com/x/': Could not resolve host: example.com",
            "ssh: connect to host example.com port 22: Connection refused\n\
             fatal: Could not read from remote repository.",
            "",
        ] {
            assert_eq!(why_not(message), Fetched::NotReached, "{message}");
        }
    }
}
