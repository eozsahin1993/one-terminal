//! `one diff`, `one push`, `one pull`, `one back` and `one add`.
//!
//! The files are the ones in the home folder. The repo has only what was shared, and these refs:
//! - `SERVER`: the setup on the server, as of the last fetch
//! - `BASE`: the shared version that this machine has. What differs from it was changed here
//! - `BACK`: the older version that `one back` went to, if it did
//! - `UNFINISHED`: files are being put in place. Its tree is what this machine gets. Its parents
//!   are what it had, then `BASE` and `BACK` for when that is done. Its message lists the files of
//!   which a copy is kept
//! - `SENDING`: the same, for a push of which we don't know yet if it arrived
//!
//! Every command finds out all it needs, asks, and only then changes something, in this order:
//! `UNFINISHED`, copies of what would be lost, the files, and all refs at once. Stopped anywhere,
//! the next command finishes it.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, TryLockError};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};

use super::diff::{changed, diff};
use super::files::{FOLDER, File, Files, NEOVIM, forbidden, made_by_neovim, readable, visible};
use super::git::{Git, Public, SERVER};
use super::merge::{Merged, merge};
use super::setup::entries;
use super::theme::{SHARED, Theme, switch};
use super::{App, Setup, System, chezmoi, keys, place};

pub const BASE: &str = "refs/one/base";
const BACK: &str = "refs/one/back";
const UNFINISHED: &str = "refs/one/unfinished";
const SENDING: &str = "refs/one/sending";

const THEME: &str = ".config/one/theme";

/// In the state folder: which copies were kept, until the person was told.
const UNTOLD: &str = "untold";

/// In the state folder: codes of texts that look like a key, but aren't one, as the person said.
const NOT_KEYS: &str = "not-keys";

/// Larger files than this don't belong in a setup.
const MOST_BYTES: u64 = 5_000_000;

/// Whoever typed the command.
pub trait Person {
    fn say(&mut self, text: &str) -> io::Result<()>;

    /// Is it a person at a terminal, and not a script or an agent?
    fn is_there(&self) -> bool;

    /// Yes or no. An error if there is no answer.
    fn ask(&mut self, question: &str) -> io::Result<bool>;
}

/// How the person says yes to what `one push` and `one pull` show.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Yes<'a> {
    /// They are asked.
    Ask,
    /// Not now: this only shows it, with a code for exactly that. For agents, which have to ask
    /// the person themselves.
    Show,
    /// With that code. If anything is different by now, nothing is done.
    Code(&'a str),
}

pub struct Syncing<'a> {
    pub setup: &'a Setup,
    pub system: &'a dyn System,
    pub apps: &'a [&'a dyn App],
}

/// In the state folder: the parts of the setup that something else looks after on this machine.
const LEFT_ALONE: &str = "left-alone";

/// Files, and folders with all in them, each with the reason. This machine neither sends nor gets
/// them.
type Parts = BTreeMap<String, &'static str>;

const LINK: &str = "it's a link, so something else may look after it";
const GIT_REPO: &str = "it's a git repo of its own";

/// Files that have the name of a folder, each with a file that is in it.
fn in_the_way(files: &Files) -> impl Iterator<Item = (&String, &String)> {
    files.keys().flat_map(move |inside| {
        let ends = inside.match_indices('/').map(|(end, _)| end);
        ends.filter_map(move |end| Some((files.get_key_value(&inside[..end])?.0, inside)))
    })
}

fn is_in(path: &str, parts: &Parts) -> bool {
    parts.contains_key(path)
        || path
            .match_indices('/')
            .any(|(end, _)| parts.contains_key(&path[..end]))
}
/// The setup as it is in the home folder.
struct Here {
    files: Files,
    /// What is in the setup's folder and can't be sent, and why.
    left_out: Vec<String>,
}

/// What this machine is to get.
struct Change<'a> {
    from: &'a Files,
    to: &'a Files,
    /// Files of which a copy is kept in any case.
    keep: &'a [String],
    base: &'a str,
    back: Option<&'a str>,
}

type Refs = BTreeMap<String, String>;

impl Syncing<'_> {
    /// What was changed on this machine: what `one push` would send.
    pub fn diff(&self, person: &mut dyn Person) -> io::Result<()> {
        self.has_repo()?;
        let refs = self.git().refs()?;
        if refs.contains_key(UNFINISHED) {
            return Err(io::Error::other(
                "the last command was stopped halfway. To finish it: one pull",
            ));
        }
        let base = self.files_at(refs.get(BASE))?;
        let here = self.here(&[&base], &self.left_alone(&[&base])?)?;
        person.say(&here.left_out.concat())?;
        let diff = diff(&base, &here.files);
        person.say(if diff.is_empty() {
            "nothing was changed here\n"
        } else {
            &diff
        })
    }

    /// Has a file go with the setup from now on.
    pub fn add(&self, person: &mut dyn Person, file: &str) -> io::Result<()> {
        let _lock = self.start(person)?;
        let path = self.path_in_home(Path::new(file))?;
        let shown = visible(&path);
        if let Some(why) = forbidden(&path) {
            return Err(io::Error::other(format!("~/{shown} can't be added: {why}")));
        }
        let refs = self.git().refs()?;
        let base = self.files_at(refs.get(BASE))?;
        let alone = self.left_alone(&[&base])?;
        if is_in(&path, &alone) {
            return Err(io::Error::other(format!(
                "~/{shown} can't be added: something else looks after it on this machine. See: one diff"
            )));
        }
        self.check_place(&path, &Files::new(), &Files::new())?;
        let full = self.setup.home.join(&path);
        let size = fs::metadata(&full).map_err(|error| at(&full, error))?.len();
        if size > MOST_BYTES {
            return Err(io::Error::other(format!(
                "~/{shown} can't be added: it's too large, {size} bytes"
            )));
        }
        let mut added = self.added()?;
        if base.contains_key(&path)
            || added.contains(&path)
            || self.by_itself(&alone)?.contains(&path)
        {
            return person.say(&format!("~/{shown} is part of your setup already\n"));
        }
        let live = self.live(&path, None)?;
        let live = live.ok_or_else(|| io::Error::other(format!("there is no ~/{shown}")))?;
        let keys = self.find_keys(&path, None, &live)?;
        if !self.are_no_keys(person, &keys)? {
            return Err(io::Error::other(format!(
                "~/{shown} can't be added, as it would leave this machine with what is in it:\n{}\
                 Move that to a file that you don't add. {ONLY_YOU}: one add, in a terminal",
                list(&keys)
            )));
        }
        if chezmoi::has(&full, self.system) {
            return Err(io::Error::other(format!(
                "~/{shown} can't be added: your own chezmoi looks after it already"
            )));
        }
        added.insert(path);
        self.set_added(&added)?;
        person.say(&format!(
            "~/{shown} is part of your setup now. To send it: one push\n"
        ))
    }

    /// Gets the newest setup, and puts it together with what was changed here.
    pub fn pull(&self, person: &mut dyn Person, yes: Yes) -> io::Result<()> {
        let _lock = self.start(person)?;
        let git = self.git();
        git.fetch()?;
        let refs = self.settle(person)?;
        let Some(server) = refs.get(SERVER) else {
            return self.nothing_there(&refs, person);
        };
        let theirs = self.incoming(server)?;
        // After `one back`, this machine started from an older version. So only what was changed
        // since then counts as changed here, and going back doesn't.
        let mut start = self.files_at(refs.get(BACK).or(refs.get(BASE)))?;
        let base = self.files_at(refs.get(BASE))?;
        // What isn't left alone any more is new here: that it's missing doesn't mean that it was
        // deleted.
        let known = [&start, &base, &theirs];
        let alone = self.looked_after(&known)?;
        let mut again = self.left_alone(&known)?;
        again.retain(|part, _| !alone.contains_key(part));
        start.retain(|path, _| !is_in(path, &again));
        let mut here = self.here(&[&start, &base, &theirs], &alone)?;
        person.say(&here.left_out.concat())?;
        let mut merged = self.merge(&start, &here.files, &theirs)?;
        self.decide(person, yes, &mut merged, &theirs)?;
        leave(&mut here.files, &merged.files, &alone);
        self.keep_if_rewritten(person, &refs, &here.files, &mut merged)?;

        let change = Change {
            from: &here.files,
            to: &merged.files,
            keep: &merged.lost,
            base: server,
            back: None,
        };
        let news = changed(change.from, change.to);
        if !news.is_empty() {
            self.check(&change)?;
            person.say(&format!(
                "New from your other machines:\n\n{}\n{}",
                diff(change.from, change.to),
                lost(&merged.lost)
            ))?;
        }
        // A theme only has colors. An agent asks for that too.
        let asks = !news.is_empty() && (news != [THEME] || yes != Yes::Ask);
        let question = "It can hold commands that will run. Take it over?";
        if asks
            && !self.agrees(
                person,
                yes,
                ["one pull", question, ""],
                Some(server),
                &change,
            )?
        {
            return Ok(());
        }
        self.change(person, &change)?;
        // What was left alone before the question didn't come in, even if it could by now.
        let mut alone = alone;
        alone.extend(self.looked_after(&[change.from, change.to])?);
        self.set_list(LEFT_ALONE, &alone.into_keys().collect())?;
        if news.is_empty() {
            person.say("up to date\n")?;
        }
        let unsent = changed(&theirs, change.to);
        if !unsent.is_empty() {
            person.say(&format!(
                "only here: {}  (one diff, one push)\n",
                names(&unsent)
            ))?;
        }
        let mut missing = self.setup.tools()?;
        missing.retain(|tool| !self.system.has(tool));
        if !missing.is_empty() {
            person.say(&format!(
                "not installed yet: {}\n",
                visible(&missing.join(", "))
            ))?;
        }
        Ok(())
    }

    /// Sends what was changed here, on top of the newest setup.
    pub fn push(&self, person: &mut dyn Person, yes: Yes) -> io::Result<()> {
        let _lock = self.start(person)?;
        let git = self.git();
        git.fetch()?;
        let refs = self.settle(person)?;
        let server = refs.get(SERVER);
        match (refs.get(BASE), server) {
            (None, Some(_)) => {
                return Err(io::Error::other(
                    "this machine doesn't have your shared setup yet. First: one pull",
                ));
            }
            (Some(_), None) => return self.nothing_there(&refs, person),
            _ => {}
        }
        let mut public = Public::No;
        let addresses = git.addresses()?;
        for address in &addresses {
            match git.is_public(address, self.system)? {
                Public::Yes => {
                    return Err(io::Error::other(
                        "your setup repo is public: everyone can read it. Nothing was sent.\n\
                         Make it private where it is kept, then: one push",
                    ));
                }
                Public::CantTell => public = Public::CantTell,
                Public::No => {}
            }
        }

        let theirs = match server {
            Some(server) => self.incoming(server)?,
            None => Files::new(),
        };
        let base = self.files_at(refs.get(BASE))?;
        let alone = self.left_alone(&[&base, &theirs])?;
        let mut here = self.here(&[&base, &theirs], &alone)?;
        person.say(&here.left_out.concat())?;
        let mut merged = self.merge(&base, &here.files, &theirs)?;
        self.decide(person, yes, &mut merged, &theirs)?;
        leave(&mut here.files, &merged.files, &alone);
        self.keep_if_rewritten(person, &refs, &here.files, &mut merged)?;

        let news = diff(&here.files, &merged.files);
        if !news.is_empty() {
            person.say(&format!(
                "New from your other machines, which comes along:\n\n{news}\n{}",
                lost(&merged.lost)
            ))?;
            let question = "It can hold commands that will run. Take it over?";
            if yes == Yes::Ask && !person.ask(question)? {
                return person.say("nothing was sent, and nothing was changed\n");
            }
        }
        // An agent has to have the person run `one push` for that.
        let shares_theme = yes == Yes::Ask && self.ask_for_theme(person, &mut merged.files)?;
        if shares_theme && here.files.get(THEME) != base.get(THEME) {
            merged.lost.push(THEME.to_string());
        }
        let to_send = changed(&theirs, &merged.files);
        if to_send.is_empty() {
            return person.say(if news.is_empty() {
                "nothing to send\n"
            } else {
                "nothing to send. To get what is new: one pull\n"
            });
        }
        let mut keys = Vec::new();
        for path in &to_send {
            if let Some(file) = merged.files.get(path) {
                keys.extend(self.find_keys(path, theirs.get(path), file)?);
            }
        }
        if yes != Yes::Ask && !keys.is_empty() || !self.are_no_keys(person, &keys)? {
            return Err(io::Error::other(format!(
                "nothing was sent, as this has to stay on this machine:\n{}\
                 Move it to a file that isn't part of your setup, such as ~/.zshrc. {ONLY_YOU}: \
                 one push, in a terminal",
                list(&keys)
            )));
        }
        person.say(&format!(
            "To send to all your machines:\n\n{}\n",
            diff(&theirs, &merged.files)
        ))?;
        if public == Public::CantTell {
            person.say("`one` can't find out if others can read the repo that this goes to.\n")?;
        }
        // All that can go wrong here should do so before it's sent.
        let check = Change {
            from: &here.files,
            to: &merged.files,
            keep: &merged.lost,
            base: "",
            back: None,
        };
        self.check(&check)?;
        let to = format!("{public:?} {addresses:?}");
        if !self.agrees(person, yes, ["one push", "Send it?", &to], server, &check)? {
            return Ok(());
        }
        let parents: Vec<&str> = server.iter().map(|commit| commit.as_str()).collect();
        let message = format!("Change {}", names(&to_send));
        let sent = git.commit(&merged.files, &parents, &message)?;
        // If this is stopped, or the answer gets lost, the next command finds out if it arrived.
        // Else a later push could bring back what another machine has undone since.
        let change = Change {
            base: &sent,
            ..check
        };
        git.set_refs(&[(SENDING, Some(&self.note(&change)?))])?;
        git.push(&sent)?;
        if shares_theme {
            self.setup.set_own_theme(None)?;
        }
        person.say("sent\n")?;
        self.change(person, &change)
    }

    /// Undoes the last change on this machine: what wasn't sent yet, or else the last shared version.
    pub fn back(&self, person: &mut dyn Person) -> io::Result<()> {
        let _lock = self.start(person)?;
        let git = self.git();
        let refs = git.refs()?;
        if refs.contains_key(SENDING) {
            return Err(io::Error::other(
                "it isn't clear if the last `one push` arrived. To find out, first: one pull",
            ));
        }
        let Some(base) = refs.get(BASE) else {
            return Err(io::Error::other(
                "there is nothing to go back to: this machine has no shared setup yet",
            ));
        };
        let now = refs.get(BACK).unwrap_or(base);
        let was = git.files(now)?;
        let shared_now = git.files(base)?;
        let mut alone = self.left_alone(&[&was, &shared_now])?;
        let mut here = self.here(&[&was, &shared_now], &alone)?;
        let mut keep = changed(&was, &here.files);
        // What Neovim and herdr have here and was never shared is no change to undo: it stays.
        let mut only_here = self.by_itself(&alone)?;
        only_here.retain(|path| {
            !path.starts_with(FOLDER) && !was.contains_key(path) && here.files.contains_key(path)
        });
        keep.retain(|path| !only_here.contains(path));
        let undoes_unsent = !keep.is_empty();
        let shared = was.clone();
        let (goal, mut to) = if undoes_unsent {
            (now.clone(), was)
        } else {
            let mut commit = now.clone();
            loop {
                let Some(before) = git.parents(&commit)?.into_iter().next() else {
                    return person.say("this is the first version of your setup\n");
                };
                let files = git.files(&before)?;
                if changed(&files, &was)
                    .iter()
                    .any(|path| !is_in(path, &alone))
                {
                    break (before, files);
                }
                commit = before;
            }
        };
        self.accept(&to)?;
        alone.extend(self.left_alone(&[&to])?);
        leave(&mut here.files, &to, &alone);
        // `one add` changed nothing in these files, so undoing it doesn't either.
        let added = self.added()?;
        let mut only_added = Vec::new();
        for path in &added {
            // One that was shared once is part of what is undone.
            if to.contains_key(path) || shared.contains_key(path) {
                continue;
            }
            if let Some(file) = here.files.get(path) {
                only_added.push((path.clone(), file.clone()));
            }
        }
        to.extend(only_added.iter().cloned());
        for path in only_here {
            if let Some(file) = here.files.get(&path)
                && to.entry(path.clone()).or_insert(file.clone()) != file
            {
                keep.push(path);
            }
        }
        let undone = changed(&here.files, &to);
        let gone: Vec<String> = undone
            .iter()
            .filter(|path| !to.contains_key(*path) && !path.starts_with(FOLDER))
            .cloned()
            .collect();
        keep.retain(|path| undone.contains(path));
        keep.extend(
            gone.iter()
                .filter(|path| !keep.contains(path))
                .cloned()
                .collect::<Vec<_>>(),
        );
        let change = Change {
            from: &here.files,
            to: &to,
            keep: &keep,
            base,
            back: (goal != *base).then_some(&goal),
        };
        self.check(&change)?;
        if !gone.is_empty() {
            let question = format!(
                "This takes away {}, which wasn't in your setup before. A copy is kept. Go on?",
                names(&gone)
            );
            if !person.ask(&question)? {
                return person.say("nothing was changed\n");
            }
        }
        self.change(person, &change)?;
        let mut added = self.added()?;
        for (path, _) in &only_added {
            added.remove(path);
            person.say(&format!(
                "~/{} stays, but isn't added any more\n",
                visible(path)
            ))?;
        }
        self.set_added(&added)?;
        if !undone.is_empty() {
            let what = if undoes_unsent {
                "what wasn't sent yet"
            } else {
                "the last change"
            };
            person.say(&format!(
                "undid {what}, on this machine only: {}\n",
                names(&undone)
            ))?;
        }
        if goal != *base {
            person.say("To have it so on all machines: one push. To undo this: one pull\n")?;
        }
        Ok(())
    }

    fn git(&self) -> Git<'_> {
        Git::new(&self.setup.repo)
    }

    fn has_repo(&self) -> io::Result<()> {
        if self.setup.is_shared() {
            return Ok(());
        }
        Err(io::Error::other(
            "this machine doesn't sync yet, and nothing leaves it. First: one init",
        ))
    }

    /// Before anything that changes something. Only one `one` at a time, until the lock is dropped.
    fn start(&self, person: &mut dyn Person) -> io::Result<fs::File> {
        self.has_repo()?;
        self.system.private_folder(&self.setup.state)?;
        let path = self.setup.state.join("lock");
        let lock = fs::File::create(&path).map_err(|error| at(&path, error))?;
        match lock.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => {
                return Err(io::Error::other(
                    "another `one` is at work. Try again after it",
                ));
            }
            Err(TryLockError::Error(error)) => return Err(at(&path, error)),
        }
        self.git().clear_stale_locks()?;
        self.tell(person)?;
        if self.git().refs()?.contains_key(UNFINISHED) {
            person.say("the last command was stopped halfway, so that is finished first\n")?;
            chezmoi::check()?;
            self.finish(person)?;
        }
        Ok(lock)
    }

    /// After a fetch: did the last push arrive, if we don't know that yet?
    fn settle(&self, person: &mut dyn Person) -> io::Result<Refs> {
        let git = self.git();
        let refs = git.refs()?;
        let Some(sending) = refs.get(SENDING) else {
            return Ok(refs);
        };
        let sent = git.parents(sending)?.into_iter().nth(1);
        let arrived = match (&sent, refs.get(SERVER)) {
            (Some(sent), Some(server)) => git.is_in(sent, server)?,
            _ => false,
        };
        if arrived {
            person.say("the last `one push` did arrive, so that is finished first\n")?;
            git.set_refs(&[(UNFINISHED, Some(sending)), (SENDING, None)])?;
            self.finish(person)?;
        } else {
            git.set_refs(&[(SENDING, None)])?;
        }
        git.refs()
    }

    /// If the server doesn't have the version any more that this machine started from, nothing
    /// else may have what this takes away.
    fn keep_if_rewritten(
        &self,
        person: &mut dyn Person,
        refs: &Refs,
        here: &Files,
        merged: &mut Merged,
    ) -> io::Result<()> {
        let (Some(base), Some(server)) = (refs.get(BASE), refs.get(SERVER)) else {
            return Ok(());
        };
        if self.git().is_in(base, server)? {
            return Ok(());
        }
        merged.lost = changed(here, &merged.files);
        merged.lost.retain(|path| here.contains_key(path));
        person.say(
            "The server doesn't have the version any more that this machine got last: someone put \
             back an older one, or wrote its history anew. Look closely at what would change\n",
        )
    }

    fn nothing_there(&self, refs: &Refs, person: &mut dyn Person) -> io::Result<()> {
        if refs.contains_key(BASE) {
            return Err(io::Error::other(
                "your setup is gone from the server. This machine still has it, and nothing was changed",
            ));
        }
        person.say("nothing is shared yet. To send this machine's setup: one push\n")
    }

    fn files_at(&self, commit: Option<&String>) -> io::Result<Files> {
        commit.map_or(Ok(Files::new()), |commit| self.git().files(commit))
    }

    /// The setup on the server, if it has nothing in it that `one` wouldn't put there.
    fn incoming(&self, server: &str) -> io::Result<Files> {
        let mut files = self.git().files(server)?;
        self.drop_blank(&mut files);
        self.accept(&files)?;
        Ok(files)
    }

    fn accept(&self, files: &Files) -> io::Result<()> {
        let mut seen: BTreeMap<String, &String> = BTreeMap::new();
        for path in files.keys() {
            let shown = visible(path);
            if let Some(why) = forbidden(path) {
                return Err(io::Error::other(format!(
                    "the shared setup has ~/{shown}, which can't be shared: {why}.\nNothing was changed"
                )));
            }
            let text = files
                .get(path)
                .map(|file| String::from_utf8_lossy(&file.content));
            if let (Some(app), Some(text)) = (self.app(path), text)
                && app.without_theme(&text).as_deref() != Some(&text)
            {
                return Err(io::Error::other(format!(
                    "~/{shown} in the setup isn't as `one` puts it there: it has a theme in it, or {} \
                     couldn't read it. Nothing was changed",
                    app.name()
                )));
            }
            // On a Mac, names that differ only in capitals are the same file.
            if let Some(other) = seen.insert(path.to_lowercase(), path) {
                return Err(io::Error::other(format!(
                    "the setup has two files that are one on some machines: ~/{} and ~/{shown}.\n\
                     Nothing was changed",
                    visible(other)
                )));
            }
        }
        for path in seen.keys() {
            let inside = path
                .match_indices('/')
                .find_map(|(end, _)| seen.get(&path[..end]));
            if let Some(file) = inside {
                return Err(io::Error::other(format!(
                    "~/{} is a file on one machine and a folder on another. Nothing was changed",
                    visible(file)
                )));
            }
        }
        Ok(())
    }

    /// The app that writes the theme into this file.
    fn app(&self, path: &str) -> Option<&dyn App> {
        let app = self.apps.iter().find(|app| app.place() == Some(path));
        app.copied()
    }

    fn merge(&self, base: &Files, ours: &Files, theirs: &Files) -> io::Result<Merged> {
        let folder = self.setup.state.join("merge");
        self.system.private_folder(&folder)?;
        let merged = merge(&self.git(), &folder, base, ours, theirs);
        fs::remove_dir_all(&folder)?;
        let mut merged = merged?;
        // Lines of both put together may be nothing that the app can read.
        for (path, file) in &mut merged.files {
            let (Some(app), Some(our), Some(their)) =
                (self.app(path), ours.get(path), theirs.get(path))
            else {
                continue;
            };
            let is_both = file.content != our.content && file.content != their.content;
            let text = String::from_utf8_lossy(&file.content);
            if is_both && !(app.without_theme(&text).is_some() && app.can_read(&text, self.system))
            {
                *file = their.clone();
                merged.lost.push(path.clone());
            }
        }
        self.drop_blank(&mut merged.files);
        Ok(merged)
    }

    /// A file that is shared without its theme counts as not there if nothing else is in it.
    fn drop_blank(&self, files: &mut Files) {
        files
            .retain(|path, file| self.app(path).is_none() || !file.content.trim_ascii().is_empty());
    }

    /// Asks about files that one side deleted and the other changed.
    fn decide(
        &self,
        person: &mut dyn Person,
        yes: Yes,
        merged: &mut Merged,
        theirs: &Files,
    ) -> io::Result<()> {
        for unsure in std::mem::take(&mut merged.unsure) {
            let path = &unsure.path;
            let (deleted, changed) = if unsure.deleted_here {
                ("here", "on another machine")
            } else {
                ("on another machine", "here")
            };
            let question = format!(
                "~/{} was deleted {deleted}, and changed {changed}. Keep the changed one?",
                visible(path)
            );
            if yes != Yes::Ask {
                return Err(io::Error::other(format!(
                    "only you can decide this, without --show or --yes: {question}"
                )));
            }
            if !person.ask(&question)? {
                merged.files.remove(path);
                if !unsure.deleted_here {
                    merged.lost.push(unsure.path);
                }
            }
        }
        // A file and a folder of that name: the shared one wins here too.
        let ours: Vec<String> = in_the_way(&merged.files)
            .flat_map(|(file, inside)| [file, inside])
            .filter(|path| !theirs.contains_key(*path))
            .cloned()
            .collect();
        for path in ours {
            if merged.files.remove(&path).is_some() && !merged.lost.contains(&path) {
                merged.lost.push(path);
            }
        }
        self.accept(&merged.files)
    }

    /// Does the person say yes to what was just shown? The code is for all of it: the version on the
    /// server, what this machine has and what it gets, which is also what is sent. And for `place`:
    /// where it goes, and what is known about who can read it there.
    fn agrees(
        &self,
        person: &mut dyn Person,
        yes: Yes,
        [command, question, place]: [&str; 3],
        server: Option<&String>,
        change: &Change,
    ) -> io::Result<bool> {
        if yes == Yes::Ask {
            let agreed = person.ask(question)?;
            if !agreed {
                person.say("nothing was sent, and nothing was changed\n")?;
            }
            return Ok(agreed);
        }
        let mut all = format!("{command}\n{place}\n{}\n", server.map_or("", |id| id)).into_bytes();
        for files in [change.from, change.to] {
            all.extend(format!("{} files\n", files.len()).bytes());
            for (path, file) in files {
                let about = (path, file.private, file.executable, file.content.len());
                all.extend(format!("{about:?}\n").bytes());
                all.extend(&file.content);
            }
        }
        let code = self.git().code(&all)?;
        if yes == Yes::Code(&code) {
            return Ok(true);
        }
        if yes == Yes::Show {
            person.say(&format!(
                "To say yes to exactly this: {command} --yes {code}\n"
            ))?;
            return Ok(false);
        }
        Err(io::Error::other(format!(
            "this isn't what that code was for: something has changed since. Nothing was done.\n\
             To see it again: {command} --show"
        )))
    }

    /// If this machine has a theme of its own, should all have it?
    fn ask_for_theme(&self, person: &mut dyn Person, files: &mut Files) -> io::Result<bool> {
        let Some(own) = self.setup.own_theme()? else {
            return Ok(false);
        };
        let shared = files
            .get(THEME)
            .map(|file| String::from_utf8_lossy(&file.content));
        let shared = shared.and_then(|text| entries(&text).into_iter().next());
        if shared.as_ref() == Some(&own) {
            return Ok(false);
        }
        let question = format!(
            "This machine has a theme of its own, {}. Make it the theme of all your machines?",
            visible(&own)
        );
        if !person.ask(&question)? {
            return Ok(false);
        }
        files.entry(THEME.to_string()).or_default().content = format!("{own}\n").into_bytes();
        Ok(true)
    }

    /// The files of the setup as they are now. `known` are versions of it: all their files belong
    /// to it, and those that aren't there were deleted. What is left alone counts as it is in the
    /// first of them, so as not changed.
    fn here(&self, known: &[&Files], alone: &Parts) -> io::Result<Here> {
        let mut here = Here {
            files: Files::new(),
            left_out: Vec::new(),
        };
        let mut paths = self.added()?;
        paths.extend(known.iter().flat_map(|files| files.keys().cloned()));
        self.look(&mut paths, &mut here.left_out, alone)?;
        for path in paths {
            if is_in(&path, alone) {
                if let Some(file) = known.first().and_then(|files| files.get(&path)) {
                    here.files.insert(path, file.clone());
                }
                continue;
            }
            if self.is_our_folder(&path, known)? {
                continue;
            }
            let before = known.iter().find_map(|files| files.get(&path));
            if let Some(file) = self.live(&path, before)? {
                here.files.insert(path, file);
            }
        }
        Ok(here)
    }

    /// The files that are part of the setup without `one add`.
    fn by_itself(&self, alone: &Parts) -> io::Result<BTreeSet<String>> {
        let mut paths = BTreeSet::new();
        self.look(&mut paths, &mut Vec::new(), alone)?;
        Ok(paths)
    }

    /// What something else looks after now. `known` are versions of the setup: any of their files
    /// may have become a link or a folder, or be in a folder that is one.
    fn looked_after(&self, known: &[&Files]) -> io::Result<Parts> {
        let mut parts = Parts::new();
        for folder in [FOLDER, NEOVIM].map(|folder| folder.trim_end_matches('/')) {
            if let Some(link) = self.link_in(folder) {
                parts.insert(link, LINK);
            }
        }
        if self.setup.home.join(NEOVIM).join(".git").exists() {
            parts.insert(NEOVIM.trim_end_matches('/').to_string(), GIT_REPO);
        }
        for app in self.apps {
            let Some(place) = app.place() else { continue };
            let full = self.setup.home.join(place);
            if app.file() != Some(&full) {
                let why = "the settings that are in use are somewhere else";
                parts.insert(place.to_string(), why);
            } else if let Some(link) = self.link_in(place) {
                parts.insert(link, LINK);
            } else if full
                .canonicalize()
                .is_ok_and(|real| real.file_name() != full.file_name())
            {
                parts.insert(place.to_string(), "its name is spelled in another way");
            }
        }
        let mut paths = self.added()?;
        paths.extend(known.iter().flat_map(|files| files.keys().cloned()));
        for path in paths {
            if !is_in(&path, &parts)
                && let Some((part, why)) = self.taken_over(&path, known)?
            {
                parts.insert(part, why);
            }
        }
        Ok(parts)
    }

    /// Is this file of the setup something else now, or in something else? Which part, and why.
    fn taken_over(
        &self,
        path: &str,
        known: &[&Files],
    ) -> io::Result<Option<(String, &'static str)>> {
        let ends = path.match_indices('/').map(|(end, _)| end);
        for end in ends.chain([path.len()]) {
            let part = &path[..end];
            let full = self.setup.home.join(part);
            let kind = match full.symlink_metadata() {
                Ok(about) => about.file_type(),
                Err(error)
                    if [ErrorKind::NotFound, ErrorKind::NotADirectory].contains(&error.kind()) =>
                {
                    return Ok(None);
                }
                Err(error) => return Err(at(&full, error)),
            };
            let is_ours = part.starts_with(FOLDER) || part.starts_with(NEOVIM);
            let why = if kind.is_symlink() {
                LINK
            } else if part == path && kind.is_dir() {
                if self.is_our_folder(path, known)? {
                    continue;
                }
                "it's a file in your setup, and a folder here. To get the file, move the folder away"
            } else if part == path && !kind.is_file() {
                "it's no plain file"
            } else if kind.is_dir() && is_ours && full.join(".git").exists() {
                GIT_REPO
            } else {
                continue;
            };
            return Ok(Some((part.to_string(), why)));
        }
        Ok(None)
    }

    /// Is there a folder in the place of this file, with nothing in it but files of the setup? Then
    /// the setup had that folder before, or gets it. An empty one is what is left of it.
    fn is_our_folder(&self, path: &str, known: &[&Files]) -> io::Result<bool> {
        let is_dir = |full: &Path| full.symlink_metadata().is_ok_and(|about| about.is_dir());
        if !is_dir(&self.setup.home.join(path)) {
            return Ok(false);
        }
        let mut folders = vec![path.to_string()];
        while let Some(folder) = folders.pop() {
            let full = self.setup.home.join(&folder);
            for entry in fs::read_dir(&full).map_err(|error| at(&full, error))? {
                let entry = entry.map_err(|error| at(&full, error))?;
                let name = entry.file_name();
                let name = name.to_string_lossy();
                let path = format!("{folder}/{name}");
                if is_dir(&entry.path()) {
                    folders.push(path);
                } else if !place::is_ours(&name) {
                    let kind = entry.file_type().map_err(|error| at(&full, error))?;
                    if !kind.is_file() || !known.iter().any(|files| files.contains_key(&path)) {
                        return Ok(false);
                    }
                }
            }
        }
        Ok(true)
    }

    /// The first part of a path that is a link.
    fn link_in(&self, path: &str) -> Option<String> {
        let ends = path.match_indices('/').map(|(end, _)| end);
        ends.chain([path.len()])
            .map(|end| &path[..end])
            .find(|part| self.setup.home.join(part).is_symlink())
            .map(String::from)
    }

    /// That, and what it was before, until the next `one pull`.
    fn left_alone(&self, known: &[&Files]) -> io::Result<Parts> {
        let mut parts = self.looked_after(known)?;
        let mut names = self.list(LEFT_ALONE)?;
        let before = names.len();
        for name in &names {
            parts
                .entry(name.clone())
                .or_insert("until the next one pull");
        }
        names.extend(parts.keys().cloned());
        if names.len() > before {
            // Remembered from the first time that anyone looks, `one status` too.
            self.set_list(LEFT_ALONE, &names)?;
        }
        Ok(parts)
    }
    /// Finds what is in the folders of `one` and Neovim, and the files that have a theme in them.
    fn look(
        &self,
        paths: &mut BTreeSet<String>,
        left_out: &mut Vec<String>,
        alone: &Parts,
    ) -> io::Result<()> {
        for (part, why) in alone {
            left_out.push(format!("left out: ~/{}: {why}\n", visible(part)));
        }
        if self.setup.folder.is_dir() && !is_in(FOLDER.trim_end_matches('/'), alone) {
            self.look_in(&self.setup.folder, FOLDER, paths, left_out, alone)?;
        }
        let neovim = self.setup.home.join(NEOVIM);
        if neovim.is_dir() && !is_in(NEOVIM.trim_end_matches('/'), alone) {
            self.look_in(&neovim, NEOVIM, paths, left_out, alone)?;
        }
        for place in self.apps.iter().filter_map(|app| app.place()) {
            if is_in(place, alone) || paths.contains(place) {
                continue;
            }
            match self.live(place, None) {
                Ok(Some(_)) => _ = paths.insert(place.to_string()),
                Ok(None) => {}
                Err(_) => left_out.push(format!(
                    "left out: ~/{place}: `one` can't tell which part of it is the theme\n"
                )),
            }
        }
        Ok(())
    }

    /// Finds what is in one of these folders: a new file there needs no `one add`.
    fn look_in(
        &self,
        folder: &Path,
        path: &str,
        paths: &mut BTreeSet<String>,
        left_out: &mut Vec<String>,
        alone: &Parts,
    ) -> io::Result<()> {
        for entry in fs::read_dir(folder).map_err(|error| at(folder, error))? {
            let entry = entry.map_err(|error| at(folder, error))?;
            let name = entry.file_name();
            let shown = visible(&name.to_string_lossy());
            let mut leave_out = |why| left_out.push(format!("left out: ~/{path}{shown}: {why}\n"));
            let Some(name) = name.to_str() else {
                leave_out("its name isn't text");
                continue;
            };
            // Hidden files, and copies that editors make.
            let made = match path.strip_prefix(NEOVIM) {
                Some(folder) => made_by_neovim(&format!("{folder}{name}")),
                None => name.starts_with('.'),
            };
            if made || name.ends_with('~') || place::is_ours(name) {
                continue;
            }
            let full = entry.path();
            let kind = entry.file_type().map_err(|error| at(&full, error))?;
            let path = format!("{path}{name}");
            if paths.contains(&path) || is_in(&path, alone) {
                continue;
            } else if let Some(why) = forbidden(&path) {
                leave_out(why);
            } else if kind.is_dir() && full.join(".git").exists() {
                leave_out(GIT_REPO);
            } else if kind.is_dir() {
                let path = self.known_folder(&path, paths);
                self.look_in(&full, &format!("{path}/"), paths, left_out, alone)?;
            } else if !kind.is_file() {
                leave_out("it's a link, or no plain file");
            } else if entry.metadata().map_err(|error| at(&full, error))?.len() > MOST_BYTES {
                leave_out("it's too large");
            } else {
                paths.insert(path);
            }
        }
        Ok(())
    }

    /// The name that the setup has for a folder. On a Mac it may be there by another spelling, and
    /// both find the same one: its files are not other files because of that.
    fn known_folder(&self, path: &str, known: &BTreeSet<String>) -> String {
        let depth = path.split('/').count();
        let real = |path: &str| self.setup.home.join(path).canonicalize().ok();
        let folders: BTreeSet<String> = known
            .iter()
            .map(|file| file.split('/').collect::<Vec<_>>())
            .filter(|parts| parts.len() > depth)
            .map(|parts| parts[..depth].join("/"))
            .collect();
        if folders.contains(path) {
            return path.to_string();
        }
        let this = real(path);
        let same = folders.into_iter().find(|folder| real(folder) == this);
        same.unwrap_or(path.to_string())
    }

    /// One file as it is now, if it's there. `known` is a version of it from the setup.
    fn live(&self, path: &str, known: Option<&File>) -> io::Result<Option<File>> {
        let full = self.setup.home.join(path);
        let kind = match full.symlink_metadata() {
            Ok(about) => about.file_type(),
            Err(error)
                if [ErrorKind::NotFound, ErrorKind::NotADirectory].contains(&error.kind()) =>
            {
                return Ok(None);
            }
            Err(error) => return Err(at(&full, error)),
        };
        if !kind.is_file() {
            return Err(io::Error::other(format!(
                "~/{} is {}, so something else may look after it. `one` leaves it alone, and stops.\n\
                 Put a plain file there, or move it away",
                visible(path),
                if kind.is_dir() {
                    "a folder"
                } else {
                    "a link, or no plain file"
                }
            )));
        }
        // On a Mac, names that differ in capitals, or in how an accent is written, find the same
        // file. It has only one of them.
        let real = full.canonicalize().map_err(|error| at(&full, error))?;
        if real.file_name() != full.file_name() {
            return Ok(None);
        }
        let access = self
            .system
            .access(&full)
            .map_err(|error| at(&full, error))?;
        let mut content = fs::read(&full).map_err(|error| at(&full, error))?;
        if let Some(app) = self.app(path) {
            let shared = std::str::from_utf8(&content).ok();
            let shared = shared.and_then(|text| app.without_theme(text));
            let shared = shared.ok_or_else(|| {
                io::Error::other(format!(
                    "`one` can't tell which part of ~/{} is the theme, so it leaves it alone, and \
                     stops. {} may not be able to read it either",
                    visible(path),
                    app.name()
                ))
            })?;
            // With nothing in it but a theme, there is nothing to share.
            if shared.trim().is_empty() {
                return Ok(None);
            }
            content = shared.into_bytes();
        }
        Ok(Some(File {
            content,
            private: access
                .private
                .unwrap_or(known.is_none_or(|file| file.private)),
            executable: access.executable,
        }))
    }

    /// Can this all be put in place? Asked before anything is changed.
    fn check(&self, change: &Change) -> io::Result<()> {
        let paths = changed(change.from, change.to);
        if paths.is_empty() {
            return Ok(());
        }
        if let Some((file, inside)) = in_the_way(change.to).next() {
            return Err(io::Error::other(format!(
                "~/{} would have to be a file, and a folder with {} in it. Nothing was changed",
                visible(file),
                visible(inside)
            )));
        }
        for path in &paths {
            self.check_place(path, change.from, change.to)?;
            let content = change.to.get(path).map_or(&b""[..], |file| &file.content);
            self.with_own_theme(path, content)?;
        }
        chezmoi::check()
    }

    /// Fails if the file is in a folder that is a link: then it's really somewhere else, where
    /// something else may look after it.
    fn check_place(&self, path: &str, from: &Files, to: &Files) -> io::Result<()> {
        for (end, _) in path.match_indices('/') {
            let folder = self.setup.home.join(&path[..end]);
            let shown = visible(&path[..end]);
            match folder.symlink_metadata() {
                Ok(about) if about.is_dir() => {}
                // A file and a folder change places. Either it still has to go, or it came already,
                // and this was stopped after that.
                Ok(about)
                    if about.is_file()
                        && from.contains_key(&path[..end]) != to.contains_key(&path[..end]) =>
                {
                    return Ok(());
                }
                Ok(_) => {
                    return Err(io::Error::other(format!(
                        "~/{shown} is a link or a file, not a folder. `one` leaves it alone, and can't \
                         put ~/{} there. Nothing was changed",
                        visible(path)
                    )));
                }
                Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
                Err(error) => return Err(at(&folder, error)),
            }
        }
        if self.is_our_folder(path, &[from, to])? {
            return Ok(());
        }
        // Fails if it's a link or a folder itself.
        self.live(path, None).map(|_| ())
    }

    /// Does it, and says what the person has to know.
    fn change(&self, person: &mut dyn Person, change: &Change) -> io::Result<()> {
        if changed(change.from, change.to).is_empty() {
            return self.set_versions(change.base, change.back, change.from, change.to);
        }
        let unfinished = self.note(change)?;
        self.git()
            .set_refs(&[(UNFINISHED, Some(&unfinished)), (SENDING, None)])?;
        self.finish(person)
    }

    /// A commit that says all about a change, so that it can be finished later.
    fn note(&self, change: &Change) -> io::Result<String> {
        let git = self.git();
        let from = git.commit(change.from, &[], "What this machine had")?;
        let mut parents = vec![from.as_str(), change.base];
        parents.extend(change.back);
        git.commit(change.to, &parents, &change.keep.join("\n"))
    }

    /// Puts the files in place, from the start or from wherever it was stopped.
    fn finish(&self, person: &mut dyn Person) -> io::Result<()> {
        let done = self.put_in_place();
        // Also if it failed: there may be copies already.
        self.tell(person)?;
        person.say(&done?)
    }

    fn put_in_place(&self) -> io::Result<String> {
        let git = self.git();
        let refs = git.refs()?;
        let broken = || io::Error::other("the setup's repo is broken: a commit is missing");
        let unfinished = refs.get(UNFINISHED).ok_or_else(broken)?;
        let parents = git.parents(unfinished)?;
        let [had, base, back @ ..] = &parents[..] else {
            return Err(broken());
        };
        let message = git.message(unfinished)?;
        let keep: BTreeSet<&str> = message.lines().collect();
        let (from, to) = (git.files(had)?, git.files(unfinished)?);
        let mut paths = changed(&from, &to);
        // Something else may look after some of it since this was planned. The next pull brings it.
        self.left_alone(&[&from, &to])?;
        let alone = self.looked_after(&[&from, &to])?;
        paths.retain(|path| !is_in(path, &alone));
        for path in &paths {
            self.check_place(path, &from, &to)?;
        }
        let mut kept = None;
        // If it was stopped while a file was moved aside: before anyone looks for what is in it.
        for path in &paths {
            let full = self.setup.home.join(path);
            let mut taken = |was: &Path| {
                let versions = [from.get(path), to.get(path)];
                if self.app(path).is_some()
                    || keep.contains(path.as_str())
                    || !self.is_one_of(path, &fs::read(was)?, versions)
                {
                    self.keep(path, was, &mut kept)?;
                }
                Ok(())
            };
            place::recover(&full, &mut taken).map_err(|error| at(&full, error))?;
        }
        let put: Files = paths
            .iter()
            .filter_map(|path| Some((path.clone(), to.get(path)?.clone())))
            .collect();
        // What the files with a theme in them are now: that theme goes into the new ones.
        let seen: BTreeMap<&String, Vec<u8>> = paths
            .iter()
            .filter(|path| self.app(path).is_some())
            .filter_map(|path| Some((path, fs::read(self.setup.home.join(path)).ok()?)))
            .collect();
        let mut full = put.clone();
        for (path, file) in &mut full {
            file.content = self.with_own_theme(path, &file.content)?;
        }
        for path in paths.iter().filter(|path| !to.contains_key(*path)) {
            if self.app(path).is_none() {
                continue;
            }
            // The settings go, and this machine's theme stays.
            let content = self.with_own_theme(path, b"")?;
            if !content.trim_ascii().is_empty() {
                let file = from.get(path).cloned().unwrap_or_default();
                full.insert(path.clone(), File { content, ..file });
            }
        }
        let written = chezmoi::write(self.setup, self.system, &full)?;
        // First those that go: one of them may be in the place of a new one, by another spelling.
        let (go, come): (Vec<&String>, Vec<&String>) =
            paths.iter().partition(|path| !to.contains_key(*path));
        for path in go.into_iter().chain(come) {
            let (before, after) = (from.get(path), to.get(path));
            let new = full.get(path);
            let mut taken = |was: &Path| {
                let content = fs::read(was)?;
                if new.is_some_and(|new| new.content == content) {
                    return Ok(());
                }
                let is_new = !self.is_one_of(path, &content, [before, after]);
                let has_other_theme =
                    self.app(path).is_some() && seen.get(path).is_none_or(|seen| *seen != content);
                if is_new || has_other_theme || keep.contains(path.as_str()) {
                    self.keep(path, was, &mut kept)?;
                }
                Ok(())
            };
            let full = self.setup.home.join(path);
            if after.is_none() && self.is_our_folder(path, &[&from, &to])? {
                // It went already, and the folder came in its place.
                continue;
            }
            if after.is_some() && self.is_our_folder(path, &[&from])? {
                place::remove_empty(&full).map_err(|error| at(&full, error))?;
            }
            if self.live(path, after)?.as_ref() == after {
                continue;
            }
            let done = if let Some(new) = new {
                let folder = full.parent().expect("it's in the home folder");
                // Before the file, so that ~/.ssh isn't open to others.
                if new.private {
                    self.system.private_folder(folder)?;
                } else {
                    fs::create_dir_all(folder).map_err(|error| at(folder, error))?;
                }
                place::put(&written.join(path), &full, &mut taken)
            } else if self.is_also(path, &to)? {
                Ok(())
            } else {
                place::take_away(&full, &mut taken)
            };
            done.map_err(|error| at(&full, error))?;
        }
        chezmoi::clean(self.setup)?;
        let report = if paths.iter().any(|path| path == THEME) && to.contains_key(THEME) {
            self.take_theme(&mut kept)?
        } else {
            String::new()
        };
        for app in self.apps {
            let its = |path: &&String| app.place() == Some(path.as_str());
            if let Some(path) = full.keys().find(its) {
                if !from.contains_key(path) {
                    self.give_theme(*app);
                }
                app.reload(self.system);
            }
        }
        let back = back.first().map(String::as_str);
        self.set_versions(base, back, &from, &to)?;
        Ok(report)
    }

    /// Is this the text of one of these versions? The theme in it doesn't count.
    fn is_one_of(&self, path: &str, content: &[u8], versions: [Option<&File>; 2]) -> bool {
        let shared = match self.app(path) {
            None => Some(content.to_vec()),
            Some(app) => std::str::from_utf8(content)
                .ok()
                .and_then(|text| app.without_theme(text))
                .map(String::into_bytes),
        };
        shared.is_some_and(|shared| {
            let is_blank = self.app(path).is_some() && shared.trim_ascii().is_empty();
            is_blank || versions.iter().flatten().any(|file| file.content == shared)
        })
    }

    /// The whole file, if it's one that has this machine's theme in it.
    fn with_own_theme(&self, path: &str, content: &[u8]) -> io::Result<Vec<u8>> {
        let Some(app) = self.app(path) else {
            return Ok(content.to_vec());
        };
        let full = self.setup.home.join(path);
        let here = match fs::read_to_string(&full) {
            Ok(here) => here,
            Err(error) if error.kind() == ErrorKind::NotFound => String::new(),
            Err(error) => return Err(at(&full, error)),
        };
        let shared = String::from_utf8_lossy(content);
        let both = app.with_theme_of(&shared, &here).ok_or_else(|| {
            io::Error::other(format!(
                "`one` can't put the theme of this machine into the new ~/{}. The file is as it was",
                visible(path)
            ))
        })?;
        Ok(both.into_bytes())
    }

    /// The theme of this machine, for one app. If that fails, `one theme` can be run again.
    fn give_theme(&self, app: &dyn App) {
        let text = app.file().and_then(|file| fs::read_to_string(file).ok());
        let has_none = |text: &String| app.without_theme(text).as_ref() == Some(text);
        if !text.as_ref().is_some_and(has_none) {
            return;
        }
        let own = self.setup.own_theme().ok().flatten();
        let name = own.or_else(|| self.setup.shared_theme().ok().flatten());
        if let Some(theme) = name.and_then(|name| Theme::named(&name).ok()) {
            _ = app.take(&theme, self.system);
        }
    }

    /// Is this file also one of these, by another way to write a folder's name?
    fn is_also(&self, path: &str, files: &Files) -> io::Result<bool> {
        let real = |path: &str| self.setup.home.join(path).canonicalize().ok();
        let this = real(path);
        for other in files.keys() {
            if real(other) == this && self.live(other, None)?.is_some() {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// The shared theme is another one now.
    fn take_theme(&self, kept: &mut Option<PathBuf>) -> io::Result<String> {
        if let Some(own) = self.setup.own_theme()? {
            return Ok(format!(
                "this machine keeps its own theme, {}. To have the shared one: one theme shared\n",
                visible(&own)
            ));
        }
        for app in self.apps {
            let Some(file) = app.file() else { continue };
            let text = fs::read_to_string(file).unwrap_or_default();
            let path = file.strip_prefix(&self.setup.home).ok();
            if let Some(path) = path
                .and_then(Path::to_str)
                .filter(|_| app.has_own_theme(&text))
            {
                self.keep(path, file, kept)?;
            }
        }
        // The files are what matters: a theme can be switched again.
        Ok(match switch(self.setup, self.system, self.apps, SHARED) {
            Ok(switched) => format!("theme: {switched}"),
            Err(error) => format!(
                "the theme stays as it was: {}\n",
                visible(&error.to_string())
            ),
        })
    }

    fn set_versions(
        &self,
        base: &str,
        back: Option<&str>,
        from: &Files,
        to: &Files,
    ) -> io::Result<()> {
        let git = self.git();
        let shared = git.files(base)?;
        let before = self.added()?;
        let mut added = before.clone();
        added.retain(|path| to.contains_key(path) || !from.contains_key(path));
        // Those that are here, but not in the shared version: kept though another machine deleted
        // them, or brought back.
        let alone = self.left_alone(&[from, to])?;
        let by_itself = self.by_itself(&alone)?;
        let is_added = |path: &&String| !by_itself.contains(*path) && !is_in(path, &alone);
        added.extend(to.keys().filter(is_added).cloned());
        added.retain(|path| !shared.contains_key(path));
        if added != before {
            self.set_added(&added)?;
        }
        git.set_refs(&[
            (BASE, Some(base)),
            (BACK, back),
            (UNFINISHED, None),
            (SENDING, None),
        ])
    }

    /// What looks like a key, if it isn't on the server already, and the person didn't say that it
    /// is none.
    fn find_keys(&self, path: &str, before: Option<&File>, file: &File) -> io::Result<Vec<Key>> {
        let old = before.map(|file| readable(&file.content));
        let old: BTreeSet<&str> = old.iter().flat_map(|text| text.lines()).collect();
        let text = readable(&file.content);
        let lines: Vec<&str> = text.lines().collect();
        let list = self.setup.state.join(NOT_KEYS);
        let no_keys = match fs::read_to_string(&list) {
            Ok(text) => text,
            Err(error) if error.kind() == ErrorKind::NotFound => String::new(),
            Err(error) => return Err(at(&list, error)),
        };
        let mut keys = Vec::new();
        for found in keys::find(&text) {
            let its = &lines[found.line..found.line + found.lines];
            if its.iter().all(|line| old.contains(line)) {
                continue;
            }
            let code = self.git().code(its.join("\n").as_bytes())?;
            if no_keys.lines().any(|no_key| no_key == code) {
                continue;
            }
            let (path, line) = (visible(path), found.line + 1);
            let place = format!("~/{path}, line {line}: {}", found.what);
            keys.push(Key { place, code });
        }
        if before.is_none() {
            // A name is shown and sent as well.
            for found in keys::find(path) {
                let code = self.git().code(path.as_bytes())?;
                if !no_keys.lines().any(|no_key| no_key == code) {
                    let folder = path.rsplit_once('/').map_or("", |(folder, _)| folder);
                    let place = format!(
                        "~/{}, the name of a file in it: {}",
                        visible(folder),
                        found.what
                    );
                    keys.push(Key { place, code });
                }
            }
        }
        Ok(keys)
    }

    /// Asks about each of them, if there is someone to ask, and remembers what they say is no key.
    fn are_no_keys(&self, person: &mut dyn Person, keys: &[Key]) -> io::Result<bool> {
        if !keys.is_empty() && !person.is_there() {
            return Ok(false);
        }
        for key in keys {
            let question = format!(
                "This looks like something to keep secret:\n  {}\n\
                 It isn't shown here, so look at it in the file. Is it no key, token or password, \
                 and fine to send?",
                key.place
            );
            if !person.ask(&question)? {
                return Ok(false);
            }
            let list = self.setup.state.join(NOT_KEYS);
            let file = fs::File::options().create(true).append(true).open(&list);
            let mut file = file.map_err(|error| at(&list, error))?;
            writeln!(file, "{}", key.code).map_err(|error| at(&list, error))?;
        }
        Ok(true)
    }

    /// Copies a file to where nothing is ever deleted. `from` is where it is now, and `kept` the
    /// folder for this time.
    fn keep(&self, path: &str, from: &Path, kept: &mut Option<PathBuf>) -> io::Result<()> {
        if kept
            .as_ref()
            .is_some_and(|folder| folder.join(path).exists())
        {
            // Kept once this time already, with other text in it.
            *kept = None;
        }
        let folder = match kept {
            Some(folder) => folder,
            None => {
                let all = self.setup.state.join("kept");
                self.system.private_folder(&all)?;
                let mut number = 1;
                while all.join(number.to_string()).exists() {
                    number += 1;
                }
                kept.insert(all.join(number.to_string()))
            }
        };
        let to = folder.join(path);
        fs::create_dir_all(to.parent().expect("it's in `folder`"))
            .map_err(|error| at(&to, error))?;
        // First to the list, so that no copy is ever there without a word about it.
        let list = self.setup.state.join(UNTOLD);
        let mut list = fs::File::options().create(true).append(true).open(list)?;
        writeln!(
            list,
            "~/{} as it was here is kept: {}",
            visible(path),
            visible(&to.to_string_lossy())
        )?;
        fs::copy(from, &to).map_err(|error| at(&to, error))?;
        Ok(())
    }

    /// Says which copies were kept, also those of a command that was stopped before it could.
    fn tell(&self, person: &mut dyn Person) -> io::Result<()> {
        let list = self.setup.state.join(UNTOLD);
        match fs::read_to_string(&list) {
            Ok(text) => {
                person.say(&text)?;
                fs::remove_file(&list).map_err(|error| at(&list, error))
            }
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
            Err(error) => Err(at(&list, error)),
        }
    }

    fn added(&self) -> io::Result<BTreeSet<String>> {
        self.list("added")
    }

    fn set_added(&self, added: &BTreeSet<String>) -> io::Result<()> {
        self.set_list("added", added)
    }

    /// The lines of a file in the state folder.
    fn list(&self, name: &str) -> io::Result<BTreeSet<String>> {
        let file = self.setup.state.join(name);
        match fs::read_to_string(&file) {
            Ok(text) => Ok(text.lines().map(String::from).collect()),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(BTreeSet::new()),
            Err(error) => Err(at(&file, error)),
        }
    }

    fn set_list(&self, name: &str, lines: &BTreeSet<String>) -> io::Result<()> {
        if self.list(name)? == *lines {
            return Ok(());
        }
        self.system.private_folder(&self.setup.state)?;
        let file = self.setup.state.join(name);
        let text: String = lines.iter().map(|line| format!("{line}\n")).collect();
        let new = self.setup.state.join(format!("{name}.new"));
        fs::write(&new, text).map_err(|error| at(&new, error))?;
        fs::rename(&new, &file).map_err(|error| at(&file, error))
    }
    /// Where a file is in the home folder.
    fn path_in_home(&self, file: &Path) -> io::Result<String> {
        let mut full = std::path::absolute(file)?;
        if full.components().any(|part| part.as_os_str() == "..") {
            let (folder, name) = (full.parent(), full.file_name());
            let (Some(folder), Some(name)) = (folder, name) else {
                return Err(io::Error::other(format!(
                    "{} is not a file",
                    file.display()
                )));
            };
            full = folder
                .canonicalize()
                .map_err(|error| at(folder, error))?
                .join(name);
        }
        let home = &self.setup.home;
        let real_home = home.canonicalize().map_err(|error| at(home, error))?;
        let path = full
            .strip_prefix(home)
            .or_else(|_| full.strip_prefix(&real_home));
        let path = path.map_err(|_| {
            io::Error::other(format!(
                "{} can't be added: it isn't in your home folder, so not every machine has a place for it",
                visible(&file.to_string_lossy())
            ))
        })?;
        let path = path
            .to_str()
            .ok_or_else(|| io::Error::other("the name of that file isn't text"))?;
        Ok(path.to_string())
    }
}

/// For `one status`: the files that `one push` would send. In the setup's own folder without that.
pub fn changed_here(
    setup: &Setup,
    system: &dyn System,
    apps: &[&dyn App],
) -> io::Result<Vec<String>> {
    let syncing = Syncing {
        setup,
        system,
        apps,
    };

    let git = syncing.git();
    let refs = git.refs()?;
    let alone;
    let paths = match refs.get(UNFINISHED) {
        None => {
            let base = syncing.files_at(refs.get(BASE))?;
            alone = syncing.left_alone(&[&base])?;
            changed(&base, &syncing.here(&[&base], &alone)?.files)
        }
        // What isn't in place yet counts as if it were.
        Some(unfinished) => {
            let gets = git.files(unfinished)?;
            let parents = git.parents(unfinished)?;
            let had = syncing.files_at(parents.first())?;
            alone = syncing.left_alone(&[&gets, &had])?;
            let mut here = syncing.here(&[&gets, &had], &alone)?.files;
            for path in changed(&had, &gets) {
                if here.get(&path) == had.get(&path) {
                    match gets.get(&path) {
                        Some(file) => here.insert(path, file.clone()),
                        None => here.remove(&path),
                    };
                }
            }
            changed(&syncing.files_at(parents.get(1))?, &here)
        }
    };
    Ok(paths
        .iter()
        .filter(|path| !is_in(path, &alone))
        .map(|path| short(path))
        .collect())
}

/// What is left alone here is as it will be, so that nothing is done about it.
fn leave(here: &mut Files, to: &Files, alone: &Parts) {
    here.retain(|path, _| !is_in(path, alone));
    let theirs = to.iter().filter(|(path, _)| is_in(path, alone));
    here.extend(theirs.map(|(path, file)| (path.clone(), file.clone())));
}

fn short(path: &str) -> String {
    let path = visible(path);
    match path.strip_prefix(FOLDER) {
        Some(rest) => rest.to_string(),
        None => format!("~/{path}"),
    }
}

fn names(paths: &[String]) -> String {
    let names: Vec<String> = paths.iter().map(|path| short(path)).collect();
    names.join(", ")
}

fn lost(paths: &[String]) -> String {
    if paths.is_empty() {
        return String::new();
    }
    format!(
        "Changed here too, in the same place, so the shared version wins and a copy of yours is kept: {}\n\n",
        names(paths)
    )
}

/// Something that looks like a key, and where. Never the text itself.
struct Key {
    place: String,
    /// Of exactly this text.
    code: String,
}

const ONLY_YOU: &str = "If it is no key, only the person can say so, no agent";

fn list(keys: &[Key]) -> String {
    keys.iter()
        .map(|key| format!("  {}\n", key.place))
        .collect()
}

fn at(path: &Path, error: io::Error) -> io::Error {
    io::Error::new(error.kind(), format!("{}: {error}", path.display()))
}
