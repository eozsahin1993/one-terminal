//! The `git` program, on the setup's own repo. That one has no files beside it: those are in the home folder.

use std::collections::BTreeMap;
use std::env;
use std::fs::{self, File as Stream};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::System;
use super::files::{Files, decode, encode, visible};
use super::first_version;

/// How long a server may take to answer.
const PATIENCE: Duration = Duration::from_secs(10);

/// The setup on the server, as of the last fetch.
pub const SERVER: &str = "refs/remotes/origin/main";

/// Servers that have the same repos over ssh and over HTTPS.
const SAME_OVER_HTTPS: &[&str] = &["github.com", "gitlab.com", "bitbucket.org", "codeberg.org"];

pub struct Git<'a> {
    repo: &'a Path,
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
    /// It wasn't asked now. This is when it was, if that's known.
    Before(Option<SystemTime>),
}

/// Can anyone read the setup repo?
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Public {
    Yes,
    No,
    CantTell,
}

impl<'a> Git<'a> {
    pub fn new(repo: &'a Path) -> Self {
        Git { repo }
    }

    /// Makes the repo, tied to a server. It asks the server nothing yet.
    pub fn connect(&self, address: &str) -> io::Result<()> {
        fs::create_dir_all(self.repo)?;
        // No template: that could bring hooks along.
        self.output(
            &[
                "init",
                "--quiet",
                "--bare",
                "--template=",
                "--initial-branch=main",
            ],
            b"",
        )?;
        self.output(&["remote", "add", "--", "origin", address], b"")?;
        Ok(())
    }

    /// The address of the server, as it was given.
    pub fn origin(&self) -> io::Result<String> {
        let origin = self.output(&["config", "--get", "remote.origin.url"], b"")?;
        Ok(String::from_utf8_lossy(&origin).trim_end().to_string())
    }

    /// Gets what is new on the server.
    ///
    /// For `one status` only, which would rather say so than wait or ask: it gives up after
    /// `PATIENCE`, and at once if the server wants a login that would have to be typed.
    pub fn fetch_for_status(&self, system: &dyn System) -> io::Result<Fetched> {
        without_asking(&mut self.fetch_command(), system)
    }

    /// Gets what is new on the server. Git may ask for a login, and says itself what is wrong.
    pub fn fetch(&self) -> io::Result<()> {
        if self.fetched()? {
            return Ok(());
        }
        Err(io::Error::other(format!(
            "git can't get your shared setup: see above. Nothing was changed.\n\
             `one` uses the login that git has on this machine. To try it alone: git --git-dir '{}' fetch",
            self.repo.display()
        )))
    }

    /// The same, but whoever calls it says what to do if it's false.
    pub fn fetched(&self) -> io::Result<bool> {
        let status = self.fetch_command().stdout(Stdio::null()).status();
        Ok(status.map_err(cant_run)?.success())
    }

    /// When the server was last asked for what is new. Git empties the file first, so there's nothing
    /// in it if that failed.
    pub fn last_fetch(&self) -> Option<SystemTime> {
        let about = fs::metadata(self.repo.join("FETCH_HEAD")).ok()?;
        about.modified().ok().filter(|_| about.len() > 0)
    }

    fn fetch_command(&self) -> Command {
        // Without --prune, a branch that is gone from the server would still look up to date.
        // Tags stay in any case: git may be set to prune those too, also ones that are only here.
        self.command(&["fetch", "--quiet", "--prune", "--no-prune-tags", "origin"])
    }

    /// Sends one commit. Only if the server still has the one before it: nothing is overwritten.
    pub fn push(&self, commit: &str) -> io::Result<()> {
        let to = format!("{commit}:refs/heads/main");
        let status = self
            .command(&["push", "--quiet", "--no-follow-tags", "origin", &to])
            .stdout(Stdio::null())
            .status()
            .map_err(cant_run)?;
        if status.success() {
            return Ok(());
        }
        Err(io::Error::other(
            "git couldn't send it: see above. Nothing was changed on this machine.\n\
             If another machine sent something just now: one push, again",
        ))
    }

    /// Takes away the lock files of a git that was killed: with them, no ref could be changed any
    /// more. Only for whoever holds the lock of `one`: nobody else writes our own refs.
    pub fn clear_stale_locks(&self) -> io::Result<()> {
        // `one status` fetches without that lock, for `PATIENCE` at most.
        let fetch = PATIENCE + Duration::from_secs(5);
        // A git that we started may be about to end, though `one` was killed.
        let ours = Duration::from_secs(1);
        let mut folders = vec![self.repo.to_path_buf(), self.repo.join("refs")];
        while let Some(folder) = folders.pop() {
            let Ok(entries) = fs::read_dir(&folder) else {
                continue;
            };
            let is_ours = folder.ends_with("refs/one");
            let age = if is_ours { ours } else { fetch };
            for entry in entries {
                let entry = entry?;
                let path = entry.path();
                if entry.file_type()?.is_dir() {
                    // A tag or a branch may have a `/` in its name. The rest of git's folders isn't
                    // looked at.
                    if folder != self.repo {
                        folders.push(path);
                    }
                    continue;
                }
                if path.extension().is_none_or(|end| end != "lock") {
                    continue;
                }
                let Ok(made) = entry.metadata().and_then(|about| about.modified()) else {
                    continue;
                };
                let old = made.elapsed().unwrap_or(Duration::MAX);
                if is_ours && old < age {
                    thread::sleep(age - old);
                } else if old < age {
                    continue;
                }
                match fs::remove_file(path) {
                    Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
                    _ => {}
                }
            }
        }
        Ok(())
    }
    /// Where every ref points to.
    pub fn refs(&self) -> io::Result<BTreeMap<String, String>> {
        let refs = self.output(&["for-each-ref", "--format=%(refname) %(objectname)"], b"")?;
        Ok(String::from_utf8_lossy(&refs)
            .lines()
            .filter_map(|line| line.split_once(' '))
            .map(|(name, id)| (name.to_string(), id.to_string()))
            .collect())
    }

    /// Points refs to commits, or takes them away: all of them, or none.
    pub fn set_refs(&self, refs: &[(&str, Option<&str>)]) -> io::Result<()> {
        let input: String = refs
            .iter()
            .map(|(name, commit)| match commit {
                Some(commit) => format!("update {name} {commit}\n"),
                None => format!("delete {name}\n"),
            })
            .collect();
        self.output(&["update-ref", "--stdin"], input.as_bytes())?;
        Ok(())
    }

    pub fn parents(&self, commit: &str) -> io::Result<Vec<String>> {
        let line = self.output(&["rev-list", "--parents", "--max-count=1", commit], b"")?;
        let line = String::from_utf8_lossy(&line);
        Ok(line.split_whitespace().skip(1).map(String::from).collect())
    }

    /// Read as it is stored: `git log` would change its letters if git is set to another encoding.
    pub fn message(&self, commit: &str) -> io::Result<String> {
        let commit = self.output(&["cat-file", "commit", commit], b"")?;
        let commit = String::from_utf8(commit).map_err(io::Error::other)?;
        let message = commit.split_once("\n\n").map(|(_, message)| message);
        Ok(message.unwrap_or_default().to_string())
    }

    /// Is this commit part of what the other one has?
    pub fn is_in(&self, commit: &str, other: &str) -> io::Result<bool> {
        Ok(self.count(Some(other), commit)? == 0)
    }

    /// How many commits `to` has that `from` hasn't.
    pub fn count(&self, from: Option<&str>, to: &str) -> io::Result<usize> {
        let range = from.map_or(to.to_string(), |from| format!("{from}..{to}"));
        let count = self.output(&["rev-list", "--count", &range], b"")?;
        let count = String::from_utf8_lossy(&count);
        count.trim().parse().map_err(io::Error::other)
    }

    /// The setup as of a commit.
    pub fn files(&self, commit: &str) -> io::Result<Files> {
        let list = self.output(&["ls-tree", "-r", "-z", "--full-tree", commit], b"")?;
        let mut names = Vec::new();
        let mut ids = String::new();
        for entry in list
            .split(|byte| *byte == 0)
            .filter(|entry| !entry.is_empty())
        {
            let entry = std::str::from_utf8(entry)
                .map_err(|_| io::Error::other("the setup has a file whose name isn't text"))?;
            let (about, name) = entry.split_once('\t').unwrap_or_default();
            let mut about = about.split(' ');
            let (mode, id) = (
                about.next().unwrap_or_default(),
                about.nth(1).unwrap_or_default(),
            );
            if !["100644", "100755"].contains(&mode) {
                return Err(io::Error::other(format!(
                    "the shared setup has a link or another repo in it, which `one` can't use: {}",
                    visible(name)
                )));
            }
            names.push(name);
            ids += id;
            ids.push('\n');
        }
        if first_version::is_its_repo(&names) {
            return Ok(Files::new());
        }
        let output = self.output(&["cat-file", "--batch"], ids.as_bytes())?;
        let mut rest = &output[..];
        let mut files = Files::new();
        for name in names {
            // `<id> blob <size>`, the content, and an end of line
            let (content, after) = rest
                .iter()
                .position(|byte| *byte == b'\n')
                .and_then(|end| {
                    let size = std::str::from_utf8(&rest[..end]).ok()?;
                    let size: usize = size.rsplit(' ').next()?.parse().ok()?;
                    let content = rest.get(end + 1..end + 1 + size)?;
                    Some((content, rest.get(end + 2 + size..)?))
                })
                .ok_or_else(|| io::Error::other(format!("git can't read {}", visible(name))))?;
            rest = after;
            let (path, file) = decode(name, content.to_vec())?;
            if files.insert(path, file).is_some() {
                return Err(io::Error::other(format!(
                    "the shared setup has {} twice",
                    visible(name)
                )));
            }
        }
        Ok(files)
    }

    /// Is this still the first version of one-terminal? It counts as a setup with nothing in it.
    pub fn has_first_version(&self, commit: &str) -> io::Result<bool> {
        let list = self.output(
            &["ls-tree", "-r", "-z", "--name-only", "--full-tree", commit],
            b"",
        )?;
        let list = String::from_utf8_lossy(&list);
        Ok(first_version::is_its_repo(
            &list.split('\0').collect::<Vec<_>>(),
        ))
    }

    /// Is there such a folder in it?
    pub fn has_folder(&self, commit: &str, folder: &str) -> io::Result<bool> {
        let found = self.output(&["ls-tree", "-d", "--full-tree", commit, folder], b"")?;
        Ok(!found.is_empty())
    }

    /// Makes a commit, which no branch has yet. It doesn't say who or which machine made it.
    pub fn commit(&self, files: &Files, parents: &[&str], message: &str) -> io::Result<String> {
        let now = SystemTime::now().duration_since(UNIX_EPOCH);
        let now = now.map_err(io::Error::other)?.as_secs();
        let mut input = format!(
            "commit refs/one/new\nmark :1\ncommitter one <> {now} +0000\ndata {}\n{message}\n",
            message.len()
        )
        .into_bytes();
        for (parent, word) in parents.iter().zip(["from", "merge", "merge", "merge"]) {
            input.extend(format!("{word} {parent}\n").bytes());
        }
        input.extend(b"deleteall\n");
        for (path, file) in files {
            let name = encode(path, file)
                .replace('\\', "\\\\")
                .replace('"', "\\\"");
            input.extend(
                format!("M 100644 inline \"{name}\"\ndata {}\n", file.content.len()).bytes(),
            );
            input.extend(&file.content);
            input.push(b'\n');
        }
        input.extend(b"\nget-mark :1\ndone\n");
        let id = self.output(&["fast-import", "--quiet", "--force", "--done"], &input)?;
        Ok(String::from_utf8_lossy(&id).trim().to_string())
    }

    /// A short code for some bytes. Others won't have the same one, not even by intent.
    pub fn code(&self, bytes: &[u8]) -> io::Result<String> {
        let id = self.output(&["hash-object", "--stdin"], bytes)?;
        let id = String::from_utf8_lossy(&id);
        Ok(id.trim().chars().take(20).collect())
    }

    /// Both changes to one text. Err with the second one's lines if they changed the same ones.
    /// None if it isn't text.
    pub fn merge(
        &self,
        folder: &Path,
        [base, ours, theirs]: [&[u8]; 3],
    ) -> io::Result<Option<Result<Vec<u8>, Vec<u8>>>> {
        let [base_file, ours_file, theirs_file] =
            ["base", "ours", "theirs"].map(|name| folder.join(name));
        fs::write(&base_file, base)?;
        fs::write(&ours_file, ours)?;
        fs::write(&theirs_file, theirs)?;
        let run = |more: &[&str]| {
            self.command(&["merge-file", "--quiet", "-p"])
                .args(more)
                .args([&ours_file, &base_file, &theirs_file])
                .output()
                .map_err(cant_run)
        };
        let clean = run(&[])?;
        Ok(match clean.status.code() {
            Some(0) => Some(Ok(clean.stdout)),
            // The number of places where both changed the same lines.
            Some(1..=127) => {
                let shared = run(&["--theirs"])?;
                shared.status.success().then_some(Err(shared.stdout))
            }
            _ => None,
        })
    }

    /// The addresses that a push goes to, as git itself would use them.
    pub fn addresses(&self) -> io::Result<Vec<String>> {
        let urls = self.output(&["remote", "get-url", "--push", "--all", "origin"], b"")?;
        let urls = String::from_utf8_lossy(&urls);
        Ok(urls.lines().map(String::from).collect())
    }

    /// Asks the server for the repo as a stranger would: without any login.
    pub fn is_public(&self, address: &str, system: &dyn System) -> io::Result<Public> {
        let (address, is_sure) = match stranger(address, host_of_ssh) {
            Stranger::Address(address) => (address, true),
            Stranger::Guess(address) => (address, false),
            Stranger::Always => return Ok(Public::Yes),
            Stranger::Never => return Ok(Public::No),
            Stranger::CantTell => return Ok(Public::CantTell),
        };
        let nowhere = self.repo.join("no-such-home");
        let mut ask = Command::new("git");
        ask.args(["-c", "credential.helper=", "ls-remote", "--quiet"])
            .arg(&address)
            // No settings, so no login: git's, and curl's own in ~/.netrc.
            .current_dir("/")
            .env("HOME", &nowhere)
            .env("XDG_CONFIG_HOME", &nowhere)
            .env("GIT_CONFIG_GLOBAL", nowhere.join("config"))
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env_remove("GIT_CONFIG_COUNT")
            .env_remove("GIT_CONFIG_PARAMETERS")
            .env_remove("GIT_DIR");
        Ok(match without_asking(&mut ask, system)? {
            Fetched::Yes => Public::Yes,
            Fetched::WantsLogin | Fetched::NotFound if is_sure => Public::No,
            _ => Public::CantTell,
        })
    }

    /// What a git command prints, or its message if it fails.
    fn output(&self, args: &[&str], input: &[u8]) -> io::Result<Vec<u8>> {
        let mut child = self
            .command(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(cant_run)?;
        let mut stdin = child.stdin.take().expect("it's piped");
        let output = thread::scope(|scope| {
            // Beside reading: or else both could wait for each other. If git ends before it has
            // read all, its exit code says so.
            scope.spawn(move || _ = stdin.write_all(input));
            child.wait_with_output()
        })?;
        if !output.status.success() {
            let message = String::from_utf8_lossy(&output.stderr);
            return Err(io::Error::other(message.trim().to_string()));
        }
        Ok(output.stdout)
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new("git");
        // This repo and no other: if it is broken, git would take one that the folder is in.
        command.arg("--git-dir").arg(self.repo).args(args);
        command
    }
}

fn cant_run(error: io::Error) -> io::Error {
    io::Error::new(error.kind(), format!("can't run git: {error}"))
}

/// Runs a git command that talks to a server, for a short time, and with no way to ask for a login.
fn without_asking(command: &mut Command, system: &dyn System) -> io::Result<Fetched> {
    let mut said = nameless_file()?;
    command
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
    let ended = system.run_within(command, PATIENCE).map_err(cant_run)?;
    if ended.is_some_and(|status| status.success()) {
        return Ok(Fetched::Yes);
    }
    let mut message = Vec::new();
    said.seek(SeekFrom::Start(0))?;
    said.read_to_end(&mut message)?;
    Ok(why_not(&String::from_utf8_lossy(&message)))
}

/// Where someone without a login would look for a repo.
#[derive(Debug, PartialEq)]
enum Stranger {
    Address(String),
    /// The server is known by ssh alone. What answers there over HTTPS may be something else.
    Guess(String),
    /// Whoever reaches this server can read all of it.
    Always,
    /// A folder on this machine.
    Never,
    CantTell,
}

fn stranger(address: &str, host_of_ssh: impl Fn(&str) -> Option<String>) -> Stranger {
    let no_login = |rest: &str| {
        let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
        let host = host.rsplit('@').next().unwrap_or(host);
        (host.to_string(), path.to_string())
    };
    let (login_and_host, path) = match address.split_once("://") {
        Some((kind @ ("https" | "http"), rest)) => {
            let (host, path) = no_login(rest);
            return Stranger::Address(format!("{kind}://{host}/{path}"));
        }
        Some(("git", _)) => return Stranger::Always,
        Some(("file", _)) => return Stranger::Never,
        Some(("ssh" | "git+ssh" | "ssh+git", rest)) => {
            let (host, path) = no_login(rest);
            // The port is ssh's.
            (host.split(':').next().unwrap_or_default().to_string(), path)
        }
        Some(_) => return Stranger::CantTell,
        None if address.contains("::") => return Stranger::CantTell,
        None => match address.split_once(':') {
            Some((host, path)) if !host.contains('/') => {
                (no_login(host).0, path.trim_start_matches('/').to_string())
            }
            _ => return Stranger::Never,
        },
    };
    match host_of_ssh(&login_and_host) {
        Some(host) => {
            // GitHub, GitLab and Bitbucket take ssh on the port of https at another name.
            let host = ["ssh.", "altssh."]
                .iter()
                .find_map(|start| host.strip_prefix(start))
                .unwrap_or(&host);
            let address = format!("https://{host}/{path}");
            if SAME_OVER_HTTPS.contains(&host) {
                Stranger::Address(address)
            } else {
                Stranger::Guess(address)
            }
        }
        None => Stranger::CantTell,
    }
}

/// The real name of a host, which may have another one in the person's ssh settings.
fn host_of_ssh(name: &str) -> Option<String> {
    if name.is_empty() || name.starts_with('-') {
        return None;
    }
    let output = Command::new("ssh").args(["-G", name]).output().ok()?;
    let settings = String::from_utf8_lossy(&output.stdout).into_owned();
    settings
        .lines()
        .find_map(|line| line.strip_prefix("hostname "))
        .map(String::from)
}

/// A file to write to and read back, already gone from its folder. Unlike with a pipe, a program
/// that git leaves behind, as ssh does to share a connection, can't keep us waiting for its end.
fn nameless_file() -> io::Result<Stream> {
    let path = env::temp_dir().join(format!("one-fetch-{}", std::process::id()));
    let _ = fs::remove_file(&path);
    let file = Stream::options()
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asks_as_a_stranger() {
        let host = |name: &str| (name != "unknown").then(|| name.replace("work", "github.com"));
        for (address, asked) in [
            ("https://github.com/me/x", "https://github.com/me/x"),
            (
                "https://me:secret@github.com/me/x.git",
                "https://github.com/me/x.git",
            ),
            ("git@github.com:me/x.git", "https://github.com/me/x.git"),
            ("git@work:me/x", "https://github.com/me/x"),
            (
                "ssh://git@ssh.github.com:443/me/x.git",
                "https://github.com/me/x.git",
            ),
            ("http://localhost:8080/x", "http://localhost:8080/x"),
        ] {
            assert_eq!(
                stranger(address, host),
                Stranger::Address(asked.into()),
                "{address}"
            );
        }
        let guess = Stranger::Guess("https://example.com/srv/x".into());
        assert_eq!(stranger("me@example.com:/srv/x", host), guess);
        assert_eq!(stranger("git://example.com/x", host), Stranger::Always);
        assert_eq!(stranger("/srv/x:y", host), Stranger::Never);
        assert_eq!(stranger("file:///srv/x", host), Stranger::Never);
        assert_eq!(stranger("git@unknown:x", host), Stranger::CantTell);
        assert_eq!(stranger("s3::x", host), Stranger::CantTell);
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
