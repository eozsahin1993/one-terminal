//! `one diff`, `one push`, `one pull` and `one back`. `one add` is in `dotfiles`.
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

use super::diff::{changed, diff, diff_incoming};
use super::files::{
    FOLDER, File, Files, NEOVIM, folded, forbidden, hides_something, made_by_neovim, readable,
    visible,
};
use super::git::{Git, Public, SERVER};
use super::list::{self, List, Who};
use super::look::{Look, everyones, show};
use super::merge::{Merged, merge};
use super::part::{EDITOR, PARTS, Part, TERMINAL, THEME};
use super::setup::{HEEL, entries, is_base, is_known};
use super::{App, Editor, Setup, System, chezmoi, defaults, first_version, keys, place, plain};

pub const BASE: &str = "refs/one/base";
const BACK: &str = "refs/one/back";
pub(super) const UNFINISHED: &str = "refs/one/unfinished";
const SENDING: &str = "refs/one/sending";

pub(super) const TOOLS: &str = ".config/one/tools";

/// In the state folder: which copies were kept, until the person was told.
const UNTOLD: &str = "untold";

/// In the state folder: codes of texts that look like a key, but aren't one, as the person said.
const NOT_KEYS: &str = "not-keys";

/// In the state folder: what this machine is called in the list of who has which file.
pub(super) const NAME: &str = "name";
/// In the state folder: the list of which machines have which files, as it was written here last.
pub(super) const SAID: &str = "files";

/// Larger files than this don't belong in a setup.
pub(super) const MOST_BYTES: u64 = 5_000_000;

/// Whoever typed the command.
pub trait Person {
    fn say(&mut self, text: &str) -> io::Result<()>;

    /// Is it a person at a terminal, and not a script or an agent?
    fn is_there(&self) -> bool;

    /// Yes or no. An error if there is no answer.
    fn ask(&mut self, question: &str) -> io::Result<bool>;

    /// The same with a third answer, `a`, which the question explains.
    fn ask_or(&mut self, question: &str) -> io::Result<Answer>;
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Answer {
    Yes,
    No,
    Other,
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
pub(super) const LEFT_ALONE: &str = "left-alone";

/// Files, and folders with all in them, each with the reason. This machine neither sends nor gets
/// them.
type Parts = BTreeMap<String, &'static str>;

/// What this machine leaves alone.
#[derive(Clone)]
pub(super) struct Alone {
    pub parts: Parts,
    /// Which machines have which files: the first one counts, and what any other takes away.
    lists: Vec<List>,
    /// What the lists call this machine, if they know it.
    pub me: Option<String>,
}

impl Alone {
    pub fn has(&self, path: &str) -> bool {
        is_in(path, &self.parts) || !self.is_for_me(path)
    }

    /// By the lists.
    pub fn is_for_me(&self, path: &str) -> bool {
        let mut lists = self.lists.iter();
        lists.all(|list| list.who(path).has(self.me.as_deref()))
    }

    /// The folders that the person added, if they are for this machine.
    fn folders(&self) -> impl Iterator<Item = &str> {
        let folders = self.lists.first().into_iter().flat_map(List::folders);
        folders.filter(|folder| self.is_for_me(folder))
    }
}

const NOT_HERE: &str = "it's only for other machines of yours";
const LINK: &str = "it's a link, so something else may look after it";
pub(super) const GIT_REPO: &str = "it's a git repo of its own";

/// Files that have the name of a folder, each with a file that is in it.
fn in_the_way(files: &Files) -> impl Iterator<Item = (&String, &String)> {
    files.keys().flat_map(move |inside| {
        let ends = inside.match_indices('/').map(|(end, _)| end);
        ends.filter_map(move |end| Some((files.get_key_value(&inside[..end])?.0, inside)))
    })
}

pub(super) fn is_in(path: &str, parts: &Parts) -> bool {
    parts.contains_key(path)
        || path
            .match_indices('/')
            .any(|(end, _)| parts.contains_key(&path[..end]))
}
/// The setup as it is in the home folder.
pub(super) struct Here {
    pub files: Files,
    /// What is in the setup's folder and can't be sent, and why.
    left_out: Vec<String>,
}

/// What the server has for this machine, put together with what is here.
pub(super) struct Incoming {
    server: String,
    theirs: Files,
    here: Files,
    merged: Merged,
    /// The shared version that what is here began with.
    had: Files,
    /// What was left alone in this.
    alone: Alone,
}

/// Tools that belong here and aren't there.
#[derive(Default)]
pub(super) struct Missing {
    /// Those that the system's installer has.
    pub tools: Vec<String>,
    pub co_herdr: bool,
}

/// What this machine is to get.
struct Change<'a> {
    from: &'a Files,
    to: &'a Files,
    /// Files of which a copy is kept in any case.
    keep: &'a [String],
    base: &'a str,
    back: Option<&'a str>,
    /// Tools that come with it, for one yes to all.
    install: &'a [String],
}

pub(super) type Refs = BTreeMap<String, String>;

impl Incoming {
    fn change(&self) -> Change<'_> {
        Change {
            from: &self.here,
            to: &self.merged.files,
            keep: &self.merged.lost,
            base: &self.server,
            back: None,
            install: &[],
        }
    }

    /// The files that would change here.
    pub(super) fn news(&self) -> Vec<String> {
        changed(&self.here, &self.merged.files)
    }

    /// Is it the same as another one, but for these files?
    pub(super) fn is_like(&self, other: &Incoming, but: &[&str]) -> bool {
        let without = |files: &Files| {
            let mut files = files.clone();
            files.retain(|path, _| !but.contains(&path.as_str()));
            files
        };
        self.server == other.server
            && without(&self.here) == without(&other.here)
            && without(&self.merged.files) == without(&other.merged.files)
            && self.merged.lost == other.merged.lost
    }

    /// The files that this machine doesn't have yet.
    pub(super) fn brings(&self) -> Vec<String> {
        let mut news = self.news();
        news.retain(|path| !self.here.contains_key(path));
        news
    }

    /// The setup as this machine would have it.
    pub(super) fn files(&self) -> Files {
        let files = self.merged.files.iter();
        let mine = files.filter(|(path, _)| self.alone.is_for_me(path));
        mine.map(|(path, file)| (path.clone(), file.clone()))
            .collect()
    }

    /// The person's own tools.
    pub(super) fn tools(&self) -> Vec<String> {
        let tools = self.merged.files.get(TOOLS);
        tools.map_or(Vec::new(), |file| {
            entries(&String::from_utf8_lossy(&file.content))
        })
    }
}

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
        let list = self.list_here(&List::of(&base)?)?;
        let mut here = self.here(&[&base], &self.left_alone(&[&base], vec![list])?)?;
        self.leave_ours(&mut here.files, &mut base.clone(), &Files::new());
        person.say(&here.left_out.concat())?;
        let diff = diff(&base, &here.files);
        person.say(if diff.is_empty() {
            "nothing was changed here\n"
        } else {
            &diff
        })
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
        let found = self.compare(person, yes, &refs, server)?;
        let news = found.news();
        let shown = self.shown(&found)?;
        if !news.is_empty() {
            chezmoi::check()?;
            person.say(&format!("New from your other machines:\n\n{shown}"))?;
        }
        let missing = self.missing(found.tools(), Some(&found.merged.files))?;
        let can_install = self.system.no_installer().is_none();
        let install = !missing.tools.is_empty() && can_install;
        let tools = visible(&missing.tools.join(", "));
        let with = self.system.installer();
        let agreed = if yes == Yes::Ask {
            // The name of a theme or a font runs nothing. What it takes is asked for below.
            let question = "It can hold commands that will run. Take it over?";
            let only_a_choice = |path: &String| {
                Part::at(path).is_some_and(|part| part.is_only_a_choice(&found.merged.files))
            };
            let asks = !news.iter().all(only_a_choice);
            !asks
                || self.agrees(
                    person,
                    yes,
                    ["one pull", question, ""],
                    Some(server),
                    &found.change(),
                )?
        } else {
            // One yes for all of it. An agent asks for a theme too.
            if install {
                person.say(&format!("To install with {with}: {tools}\n"))?;
            }
            let mut change = found.change();
            if install {
                change.install = &missing.tools;
            }
            (news.is_empty() && !install)
                || self.agrees(person, yes, ["one pull", "", ""], Some(server), &change)?
        };
        if !agreed {
            return Ok(());
        }
        if self.setup.home.join(defaults::FOLDER).is_dir() && defaults::put_ours(self.setup)? {
            person.say("updated the settings that come with `one`\n")?;
        }
        self.take(person, &found)?;
        self.update_ours(person)?;
        if news.is_empty() {
            person.say("up to date\n")?;
        }
        let unsent = changed(&found.theirs, &found.merged.files);
        if !unsent.is_empty() {
            person.say(&format!(
                "only here: {}  (one diff, one push)\n",
                names(&unsent)
            ))?;
        }
        if missing.co_herdr {
            person.say("not installed yet: heel  (one init)\n")?;
        }
        if missing.tools.is_empty() {
            return Ok(());
        }
        // Nobody there to answer isn't a yes. All else is done by now.
        let install = install
            && (yes != Yes::Ask
                || person
                    .ask(&format!("Missing here: {tools}. Install with {with}?"))
                    .unwrap_or(false));
        if !install {
            person.say(&format!("not installed yet: {tools}\n"))?;
            return match self.system.no_installer() {
                Some(how) => person.say(&format!("{how}\n")),
                None => Ok(()),
            };
        }
        let left = self.install(person, &missing.tools)?;
        // Until now, the apps have done without it.
        let mut came = Vec::new();
        for part in PARTS {
            let choice = self.setup.choice(part)?;
            let tools = choice.now().map(|name| part.tools(Some(name)));
            let tools = tools.unwrap_or_default();
            let is_new = |tool: &&str| missing.tools.iter().any(|other| other == tool);
            if tools.iter().any(is_new) && tools.iter().all(|tool| self.system.has(tool)) {
                came.push(part);
            }
        }
        if came.contains(&&TERMINAL) {
            self.note_terminal(&missing.tools)?;
        }
        if !came.is_empty() {
            person.say(&self.show(&came))?;
        }
        if left.is_empty() {
            return Ok(());
        }
        Err(io::Error::other(format!(
            "not installed: {}. All else is done. To try again: one pull",
            visible(&left.join(", "))
        )))
    }

    /// What this machine would get from the server. Changes nothing.
    pub(super) fn compare(
        &self,
        person: &mut dyn Person,
        yes: Yes,
        refs: &Refs,
        server: &str,
    ) -> io::Result<Incoming> {
        let theirs = self.incoming(server)?;
        let base = self.files_at(refs.get(BASE))?;
        // After `one back`, this machine started from an older version. So only what was changed
        // since then counts as changed here, and going back doesn't.
        let mut start = self.began_with(refs)?;
        // What isn't left alone any more is new here: that it's missing doesn't mean that it was
        // deleted.
        let known = [&start, &base, &theirs];
        let list = self.list_after(&start, &theirs)?;
        let alone = self.looked_after(&known, vec![list.clone()])?;
        let mut again = self.left_alone(&known, vec![list.clone()])?.parts;
        again.retain(|part, _| !alone.parts.contains_key(part));
        self.say_not_here(person, &base, &theirs, &alone)?;
        start.retain(|path, _| !is_in(path, &again));
        let mut here = self.here(&[&start, &base, &theirs], &alone)?;
        self.leave_ours(&mut here.files, &mut start, &theirs);
        person.say(&here.left_out.concat())?;
        let mut merged = self.merge(&start, &here.files, &theirs)?;
        go_by(&list, &mut merged, &theirs)?;
        self.refuse_hidden(&here.files, &merged.files, &theirs)?;
        self.decide(person, yes, &mut merged, &theirs)?;
        leave(&mut here.files, &merged.files, &alone);
        self.keep_if_rewritten(person, refs, &here.files, &mut merged)?;
        Ok(Incoming {
            server: server.to_string(),
            theirs,
            here: here.files,
            merged,
            had: self.began_with(refs)?,
            alone,
        })
    }

    fn without_theme(&self, path: &str, text: &str) -> Option<String> {
        match self.app(path) {
            Some(app) => app.without_theme(text),
            None => Some(text.to_string()),
        }
    }

    pub(super) fn is_ours(&self, path: &str, content: &[u8]) -> bool {
        defaults::is_ours(self.setup, path, content, |text| {
            self.without_theme(path, text)
        })
    }

    /// Files that are still as `one` put them there aren't the person's: they are no part of the
    /// setup. `start` is what counts as the start of both sides, for a merge.
    pub(super) fn leave_ours(&self, here: &mut Files, start: &mut Files, theirs: &Files) {
        here.retain(|path, file| {
            let shared = start.get(path);
            if !self.is_ours(path, &file.content) {
                // Changed here, and on another machine too. Both began with ours.
                let ours = defaults::put_last(self.setup, path);
                if let (None, true, Some(ours)) = (shared, theirs.contains_key(path), ours) {
                    let content = self.without_theme(path, &ours).unwrap_or(ours).into();
                    start.insert(
                        path.clone(),
                        File {
                            content,
                            ..file.clone()
                        },
                    );
                }
                return true;
            }
            match shared {
                // Shared as it is.
                Some(shared) if shared.content == file.content => true,
                // It was changed once, and is as ours again.
                Some(_) => false,
                // The shared one takes its place. That is no change that gets lost.
                None if theirs.contains_key(path) => {
                    start.insert(path.clone(), file.clone());
                    true
                }
                None => false,
            }
        });
    }

    /// The files of ours that nobody has changed, and of which this version of `one` has another.
    pub(super) fn outdated(&self) -> io::Result<Vec<&'static defaults::File>> {
        let shared = if self.setup.is_shared() {
            self.files_at(self.git().refs()?.get(BASE))?
        } else {
            Files::new()
        };
        let mut outdated = Vec::new();
        for file in defaults::owned() {
            let Ok(Some(live)) = self.plain_file(file.path) else {
                continue;
            };
            let is_shared = shared
                .get(file.path)
                .is_some_and(|its| its.content == live.content);
            let new = self.without_theme(file.path, file.text);
            let is_new = new.is_some_and(|new| new.as_bytes() == live.content);
            if !is_shared && !is_new && self.is_ours(file.path, &live.content) {
                outdated.push(file);
            }
        }
        Ok(outdated)
    }

    /// Puts this version's in their place, and says so.
    pub(super) fn update_ours(&self, person: &mut dyn Person) -> io::Result<()> {
        let mut done = Vec::new();
        for file in self.outdated()? {
            let text = self.with_own_theme(file.path, file.text.as_bytes())?;
            // Again right before it's written: someone may be at work on it.
            let live = self.plain_file(file.path)?;
            if !live.is_some_and(|live| self.is_ours(file.path, &live.content)) {
                continue;
            }
            write_whole(&self.setup.home.join(file.path), &self.setup.state, &text)?;
            defaults::remember(self.setup, file.path, file.text)?;
            if let Some(app) = self.app(file.path) {
                app.reload(self.system);
            }
            done.push(format!("~/{}", file.path));
        }
        for file in defaults::owned() {
            // Also what Neovim, or the person, has put there as ours.
            let live = self.plain_file(file.path).ok().flatten();
            let new = self.without_theme(file.path, file.text);
            if live.is_some_and(|live| new.is_some_and(|new| new.as_bytes() == live.content)) {
                defaults::remember(self.setup, file.path, file.text)?;
            }
        }
        if done.is_empty() {
            return Ok(());
        }
        person.say(&format!(
            "updated, as you never changed them: {}\n",
            done.join(", ")
        ))?;
        if done.iter().any(|path| path.ends_with("lazy-lock.json")) {
            person.say("In Neovim, :Lazy restore gets the plugins in these versions\n")?;
        }
        Ok(())
    }

    /// The file as it is now, if nothing else looks after it.
    fn plain_file(&self, path: &str) -> io::Result<Option<File>> {
        if self.link_in(path).is_some() || is_in(path, &self.looked_after(&[], Vec::new())?.parts) {
            return Ok(None);
        }
        self.live(path, None)
    }

    /// A file that went from the setup is as `one` starts it again, if it starts that one.
    fn start_again(&self, path: &str) -> io::Result<()> {
        let start = defaults::STARTS
            .iter()
            .find(|start| start.file.path == path);
        let Some(start) = start.filter(|_| self.setup.home.join(defaults::FOLDER).is_dir()) else {
            return Ok(());
        };
        // Without co-herdr its settings are of no use, and its installer would take them for an
        // older one. And one that reads others would take these over them at its next update.
        if path == defaults::CO_HERDR
            && !(self.system.has(HEEL) && defaults::co_herdrs(&self.setup.home) == path)
        {
            return Ok(());
        }
        // Another one that came may do the same.
        let mut instead = defaults::instead(path).iter();
        if self.setup.home.join(path).is_dir()
            || self.live(path, None)?.is_some()
            || Part::at(path).is_some()
            || start.needs.is_some_and(|tool| !self.system.has(tool))
            || !start.is_for(Editor::here(self.setup)?)
            || instead.any(|path| self.setup.home.join(path).symlink_metadata().is_ok())
        {
            return Ok(());
        }
        let text = self.with_own_theme(path, start.file.text.as_bytes())?;
        write_whole(&self.setup.home.join(path), &self.setup.state, &text)?;
        defaults::remember(self.setup, path, start.file.text)?;
        if let Some(app) = self.app(path) {
            self.give_theme(app);
            app.reload(self.system);
        }
        Ok(())
    }

    /// The other way round: our `~/.vimrc` goes when another one comes, which Vim wouldn't read then.
    /// Only as `one` put it there: what the person has changed, or made a link, stays.
    fn make_way(
        &self,
        came: &str,
        to: &Files,
        alone: &Alone,
        kept: &mut Option<PathBuf>,
    ) -> io::Result<()> {
        let path = defaults::VIMRC;
        let ours = |content: &[u8]| self.is_ours(path, content);
        if (to.contains_key(path) && alone.is_for_me(path))
            || !defaults::instead(path).contains(&came)
            || !matches!(self.live(path, None), Ok(Some(live)) if ours(&live.content))
        {
            return Ok(());
        }
        let full = self.setup.home.join(path);
        let mut taken = |was: &Path| {
            if !ours(&fs::read(was)?) {
                self.keep(path, was, kept)?;
            }
            Ok(())
        };
        place::take_away(&full, &mut taken).map_err(|error| at(&full, error))
    }

    /// All that would change, in words and lines. Fails if it can't be put in place.
    pub(super) fn shown(&self, found: &Incoming) -> io::Result<String> {
        if found.news().is_empty() {
            return Ok(String::new());
        }
        for path in found.news() {
            self.check_place(&path, &found.here, &found.merged.files)?;
        }
        Ok(format!(
            "{}\n{}",
            diff_incoming(&found.here, &found.merged.files, &found.had),
            lost(&found.merged.lost)
        ))
    }

    /// Puts it in place. The person has said yes to it.
    pub(super) fn take(&self, person: &mut dyn Person, found: &Incoming) -> io::Result<()> {
        self.check(&found.change())?;
        self.change(person, &found.change())?;
        // What was left alone didn't come, also if it's a plain folder by now.
        let mut alone = found.alone.clone();
        let change = found.change();
        let lists = alone.lists.clone();
        let now = self.looked_after(&[change.from, change.to], lists)?;
        alone.parts.extend(now.parts);
        self.set_list(LEFT_ALONE, &alone.parts.into_keys().collect())
    }

    /// Parts of the setup that are links to somewhere else, and so are left alone. By their places,
    /// without a `/` at the end.
    pub(super) fn links(&self) -> io::Result<Vec<String>> {
        let alone = self.looked_after(&[], Vec::new())?;
        let mut links: Vec<String> = alone.parts.into_keys().collect();
        links.retain(|part| part == NEOVIM.trim_end_matches('/') || self.app(part).is_some());
        links.retain(|part| {
            let full = self.setup.home.join(part);
            let folder = full
                .parent()
                .and_then(|folder| folder.strip_prefix(&self.setup.home).ok());
            // Not if a folder above it is the link: there is more in that one.
            let above = folder
                .and_then(Path::to_str)
                .is_none_or(|folder| self.link_in(folder).is_some());
            !above && full.is_symlink() && full.exists()
        });
        Ok(links)
    }

    /// The link that this is, or that it's in.
    pub(super) fn link_to(&self, path: &str) -> Option<String> {
        self.link_in(path)
    }

    /// Copies what the shared setup is merged into, of which no other copy is kept.
    pub(super) fn keep_changed(&self, found: &Incoming) -> io::Result<()> {
        let mut kept = None;
        for path in found.news() {
            let is_theirs = |file: &File| !self.is_ours(&path, &file.content);
            if found.here.get(&path).is_some_and(is_theirs) && !found.merged.lost.contains(&path) {
                self.keep(&path, &self.setup.home.join(&path), &mut kept)?;
            }
        }
        Ok(())
    }

    /// What was left alone here isn't any more. Without a version of the setup on this machine there
    /// is nothing that it could have been deleted from.
    pub(super) fn forget_left_alone(&self) -> io::Result<()> {
        if self.setup.is_shared() && self.git().refs()?.contains_key(BASE) {
            return Ok(());
        }
        let list = self.list_here(&List::default())?;
        let alone = self.looked_after(&[], vec![list])?;
        self.set_list(LEFT_ALONE, &alone.parts.into_keys().collect())
    }

    /// Which tools aren't here? `own` are those that the person has added, and `comes` is the setup of
    /// all machines, if it isn't here yet.
    pub(super) fn missing(&self, own: Vec<String>, comes: Option<&Files>) -> io::Result<Missing> {
        let mut missing = Missing::default();
        let shared = |part: &Part| match comes {
            Some(files) => Ok(part.chosen_in(files)),
            None => Ok(self.setup.choice(part)?.shared),
        };
        for tool in self.setup.tools_with(self.system, shared, own)? {
            if self.system.has(&tool) {
                continue;
            } else if tool == HEEL {
                missing.co_herdr = true;
            } else {
                missing.tools.push(tool);
            }
        }
        Ok(missing)
    }

    /// Installs tools, and gives those that didn't come. Says itself why, or the installer does.
    pub(super) fn install(
        &self,
        person: &mut dyn Person,
        tools: &[String],
    ) -> io::Result<Vec<String>> {
        let left = |tools: &[String]| -> Vec<String> {
            let left = tools.iter().filter(|tool| !self.system.has(tool));
            left.cloned().collect()
        };
        // The person's own apart: a name that is wrong would stop all others too.
        let (known, own): (Vec<String>, Vec<String>) =
            tools.iter().cloned().partition(|tool| is_known(tool));
        let (base, picked): (Vec<String>, Vec<String>) =
            known.iter().cloned().partition(|tool| is_base(tool));
        // All in one go, as their downloads then run side by side.
        let mut rounds = vec![known];
        if !picked.is_empty() {
            // Again without the picked editor and terminal app, if one of those stopped the rest.
            rounds.push(base);
        }
        rounds.extend(own.into_iter().map(|tool| vec![tool]));
        for round in rounds {
            let round = left(&round);
            if !round.is_empty()
                && let Err(error) = self.system.install(&round)
            {
                person.say(&format!("{error}\n"))?;
            }
        }
        Ok(left(tools))
    }

    /// Sends what was changed here, on top of the newest setup.
    pub fn push(&self, person: &mut dyn Person, yes: Yes) -> io::Result<()> {
        let _lock = self.start(person)?;
        let git = self.git();
        git.fetch()?;
        let refs = self.settle(person)?;
        let server = refs.get(SERVER);
        match (refs.get(BASE), server) {
            // Of the first version it takes nothing over, but the history goes on.
            (None, Some(server)) if git.has_first_version(server)? => {
                person.say(
                    "The first version's files go from your setup repo. Its history stays\n",
                )?;
            }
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
        let list = self.list_after(&base, &theirs)?;
        let alone = self.left_alone(&[&base, &theirs], vec![list.clone()])?;
        self.say_not_here(person, &base, &theirs, &alone)?;
        let mut here = self.here(&[&base, &theirs], &alone)?;
        let mut start = base.clone();
        self.leave_ours(&mut here.files, &mut start, &theirs);
        person.say(&here.left_out.concat())?;
        let mut merged = self.merge(&start, &here.files, &theirs)?;
        go_by(&list, &mut merged, &theirs)?;
        self.refuse_hidden(&here.files, &merged.files, &theirs)?;
        self.decide(person, yes, &mut merged, &theirs)?;
        leave(&mut here.files, &merged.files, &alone);
        self.keep_if_rewritten(person, &refs, &here.files, &mut merged)?;

        let had = self.began_with(&refs)?;
        let news = diff_incoming(&here.files, &merged.files, &had);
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
        let shares = match yes {
            Yes::Ask => self.ask_for_parts(person, &mut merged.files)?,
            _ => Vec::new(),
        };
        for part in &shares {
            if here.files.get(part.path) != base.get(part.path) {
                merged.lost.push(part.path.to_string());
            }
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
                places(&keys)
            )));
        }
        for path in &to_send {
            let file = merged.files.get(path);
            if let Some(why) = file.and_then(|file| hides_something(path, file)) {
                return Err(io::Error::other(cant_go(path, &why)));
            }
        }
        // Of what is for others, or is taken out, only the names.
        let unread = |files: &Files| -> Files {
            let shown = files.iter().map(|(path, file)| {
                let file = match alone.is_for_me(path) {
                    true => file.clone(),
                    false => File::default(),
                };
                (path.clone(), file)
            });
            shown.collect()
        };
        person.say(&format!(
            "To send to all your machines:\n\n{}\n",
            diff(&unread(&theirs), &unread(&merged.files))
        ))?;
        person.say(&for_some(&to_send, &list))?;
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
            install: &[],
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
        for part in shares {
            self.setup.set_own(part, None)?;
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
        let mut was = self.began_with(&refs)?;
        let shared_now = git.files(base)?;
        let list_now = List::of(&shared_now)?;
        let list = self.list_here(&list_now)?;
        let mut alone = self.left_alone(&[&was, &shared_now], vec![list.clone()])?;
        let mut here = self.here(&[&was, &shared_now], &alone)?;
        self.leave_ours(&mut here.files, &mut was.clone(), &Files::new());
        // What was said here and isn't sent yet holds too, if it says less than all.
        let mut stays_for = no_wider(&mut was, &list, &here.files)?;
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
                let (mut files, is_other) = older(git.files(&before)?, &shared_now)?;
                stays_for |= is_other | no_wider(&mut files, &list, &was)?;
                if changed(&files, &was).iter().any(|path| !alone.has(path)) {
                    break (before, files);
                }
                commit = before;
            }
        };
        self.accept(&to)?;
        if stays_for {
            person.say(
                "what is only for some machines stays only for them: one add changes that\n",
            )?;
        }
        // It's for whom both say: the version that is here, and the one that comes back.
        let list_then = List::of(&to)?;
        alone.lists.push(list_then.clone());
        let then = self.left_alone(&[&to], alone.lists.clone())?;
        alone.parts.extend(then.parts);
        leave(&mut here.files, &to, &alone);
        // `one add` changed nothing in these files, so undoing it doesn't either.
        let added = self.added()?;
        let mut only_added = Vec::new();
        // The same for what is in a folder that was added.
        let is_in_added =
            |path: &&String| list.folder_of(path).is_some() && list_then.folder_of(path).is_none();
        for path in added.iter().chain(only_here.iter().filter(is_in_added)) {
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
            install: &[],
        };
        self.check(&change)?;
        // What is put back may be from another machine and never have been shown here: also where
        // only something unsent is undone, as when a file was deleted here and that was kept.
        let shows = undone.iter().any(|path| {
            if let Some(part) = Part::at(path) {
                !part.is_only_a_choice(&to)
            } else {
                !undoes_unsent || to.contains_key(path)
            }
        });
        if shows {
            for path in &undone {
                if let Some(why) = to.get(path).and_then(|file| hides_something(path, file)) {
                    return Err(io::Error::other(format!(
                        "the version before has ~/{}, which {why}. That can hide what it runs, so \
                         nothing was changed",
                        visible(path)
                    )));
                }
            }
            person.say(&format!(
                "{}:\n\n{}\n",
                if undoes_unsent {
                    "Back to what is shared"
                } else {
                    "Back to the version before"
                },
                diff_incoming(&here.files, &to, &shared)
            ))?;
        }
        if shows || !gone.is_empty() {
            let question = if gone.is_empty() {
                "It can hold commands that will run. Go back to it?".to_string()
            } else {
                format!(
                    "This takes away {}, which wasn't in your setup before. A copy is kept. Go on?",
                    names(&gone)
                )
            };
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
        if undoes_unsent {
            self.leave_no_more(&to)?;
        }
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

    pub(super) fn git(&self) -> Git<'_> {
        Git::new(&self.setup.repo)
    }

    pub(super) fn has_repo(&self) -> io::Result<()> {
        if let Some(how) = self.system.no_git() {
            return Err(io::Error::other(how));
        }
        if self.setup.is_shared() {
            return Ok(());
        }
        Err(io::Error::other(
            "this machine doesn't sync yet, and nothing leaves it. First: one init",
        ))
    }

    /// Before anything that changes something. Only one `one` at a time, until the lock is dropped.
    pub(super) fn start(&self, person: &mut dyn Person) -> io::Result<fs::File> {
        self.has_repo()?;
        first_version::check_done(self.setup)?;
        let lock = self.lock()?;
        self.mend(person)?;
        self.forget_other_name(person)?;
        Ok(lock)
    }

    pub(super) fn lock(&self) -> io::Result<fs::File> {
        not_as_root(self.system)?;
        self.system.private_folder(&self.setup.state)?;
        let path = self.setup.state.join("lock");
        let lock = fs::File::create(&path).map_err(|error| at(&path, error))?;
        match lock.try_lock() {
            Ok(()) => {
                plain::mend(self.setup, self.system, self.apps)?;
                Ok(lock)
            }
            Err(TryLockError::WouldBlock) => Err(io::Error::other(
                "another `one` is at work. Try again after it",
            )),
            Err(TryLockError::Error(error)) => Err(at(&path, error)),
        }
    }

    /// Finishes what was stopped halfway.
    pub(super) fn mend(&self, person: &mut dyn Person) -> io::Result<()> {
        self.git().clear_stale_locks()?;
        self.tell(person)?;
        if self.git().refs()?.contains_key(UNFINISHED) {
            person.say("the last command was stopped halfway, so that is finished first\n")?;
            chezmoi::check()?;
            self.finish(person)?;
        }
        Ok(())
    }

    /// After a fetch: did the last push arrive, if we don't know that yet?
    pub(super) fn settle(&self, person: &mut dyn Person) -> io::Result<Refs> {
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

    /// The version that this machine started from: the shared one, or an older one after `one back`.
    fn began_with(&self, refs: &Refs) -> io::Result<Files> {
        let base = self.files_at(refs.get(BASE))?;
        match refs.get(BACK) {
            Some(back) => Ok(older(self.git().files(back)?, &base)?.0),
            None => Ok(base),
        }
    }

    /// Which machines have which files, as it is here. `known` is what it was when it was last
    /// shared: that counts if it's gone here, or a line of it, or else all files would go to all
    /// machines. And so does what `one add` wrote here last, which may never have been shared.
    pub(super) fn list_here(&self, known: &List) -> io::Result<List> {
        let live = match self.link_in(list::PATH) {
            Some(_) => None,
            None => self.live(list::PATH, None)?,
        };
        let mut list = live.map_or(Ok(known.clone()), |file| List::read(&file))?;
        list.keep(known);
        let said = self.setup.state.join(SAID);
        match fs::read(&said) {
            Ok(content) => list.keep(&List::read(&File {
                content,
                ..File::default()
            })?),
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => return Err(at(&said, error)),
        }
        self.spell(&mut list)?;
        Ok(list)
    }

    /// A Mac's disk finds a file by its name in more than one form: with an accent as a character of
    /// its own, or not. What is limited by one of them has to be so by the one that is on the disk.
    fn spell(&self, list: &mut List) -> io::Result<()> {
        let limits = list.only_limits();
        for path in limits.paths().filter(|path| !path.is_ascii()) {
            if let Some(real) = self.spelled(path)?
                && !list.says(&real)
            {
                list.say_too(&real, path);
            }
        }
        Ok(())
    }

    /// The same, with what the server has. `start` is what both began with.
    fn list_after(&self, start: &Files, theirs: &Files) -> io::Result<List> {
        let start = List::of(start)?;
        let here = self.list_here(&start)?;
        // `one` never takes it away. If someone did, that doesn't make all files for all machines.
        let theirs = match theirs.contains_key(list::PATH) {
            true => List::of(theirs)?,
            false => start.clone(),
        };
        let mut list = list::merge(&start, &here, &theirs);
        self.spell(&mut list)?;
        Ok(list)
    }

    /// Names what other machines have and this one doesn't get. Only once, or if someone here wants
    /// to have it.
    fn say_not_here(
        &self,
        person: &mut dyn Person,
        base: &Files,
        theirs: &Files,
        alone: &Alone,
    ) -> io::Result<()> {
        let added = self.added()?;
        let is_new = |path: &&String| !base.contains_key(*path) || added.contains(*path);
        let paths = theirs.keys().filter(is_new);
        let paths = paths.filter(|path| !alone.is_for_me(path)).cloned();
        let is_here = |path: &String| self.setup.home.join(path).symlink_metadata().is_ok();
        let (stay, paths): (Vec<_>, Vec<_>) = paths.partition(is_here);
        if !stay.is_empty() {
            person.say(&format!(
                "only for other machines, so what is here stays here: {}  (to have theirs: one add \
                 <file>)\n",
                names(&stay)
            ))?;
        }
        if paths.is_empty() {
            return Ok(());
        }
        person.say(&format!(
            "only for other machines, so not here: {}  (to have one here too: one add <file>)\n",
            names(&paths)
        ))
    }

    pub(super) fn files_at(&self, commit: Option<&String>) -> io::Result<Files> {
        commit.map_or(Ok(Files::new()), |commit| self.git().files(commit))
    }

    /// The setup on the server, if it has nothing in it that `one` wouldn't put there.
    fn incoming(&self, server: &str) -> io::Result<Files> {
        let mut files = self.git().files(server)?;
        self.drop_blank(&mut files);
        self.accept(&files)?;
        Ok(files)
    }

    /// Of what would change here: a file whose lines don't tell what it does. One that this machine
    /// has already, or has mended, doesn't come in.
    fn refuse_hidden(&self, here: &Files, merged: &Files, theirs: &Files) -> io::Result<()> {
        for path in changed(here, merged) {
            let their = theirs.get(&path).filter(|_| merged.contains_key(&path));
            if let Some(why) = their.and_then(|file| hides_something(&path, file)) {
                return Err(io::Error::other(format!(
                    "the shared setup has ~/{}, which {why}. That can hide what it runs, so nothing \
                     was changed.\nIf you know what it is, put it in order on the machine that it came \
                     from, then there: one push",
                    visible(&path)
                )));
            }
        }
        Ok(())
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
            if let Some(other) = seen.insert(folded(path), path) {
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
        let app = self.apps.iter().find(|app| app.reads(path));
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
    /// server, what this machine has and what it gets, which is also what is sent, and the tools.
    /// And for `place`: where it goes, and what is known about who can read it there.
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
        all.extend(format!("{:?}\n", change.install).bytes());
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

    /// If this machine has a theme or a font of its own, should all have it? Gives those that they
    /// should have, which are in `files` by then.
    fn ask_for_parts(
        &self,
        person: &mut dyn Person,
        files: &mut Files,
    ) -> io::Result<Vec<&'static Part>> {
        let mut shares = Vec::new();
        for part in PARTS {
            let Some(own) = self.setup.choice(part)?.own else {
                continue;
            };
            let shared = part.chosen_in(files);
            if shared.as_deref().or(part.default) == Some(&own) {
                continue;
            }
            let a = if part.word.starts_with(['a', 'e', 'i', 'o', 'u']) {
                "an"
            } else {
                "a"
            };
            let question = format!(
                "This machine has {a} {word} of its own, {}. Make it the {word} of all your machines?",
                visible(&own),
                word = part.word
            );
            if person.ask(&question)? {
                let file = files.entry(part.path.to_string()).or_default();
                file.content = format!("{own}\n").into_bytes();
                shares.push(part);
            }
        }
        Ok(shares)
    }

    /// The files of the setup as they are now. `known` are versions of it: all their files belong
    /// to it, and those that aren't there were deleted. What is left alone counts as it is in the
    /// first of them, so as not changed.
    pub(super) fn here(&self, known: &[&Files], alone: &Alone) -> io::Result<Here> {
        let mut here = Here {
            files: Files::new(),
            left_out: Vec::new(),
        };
        let mut paths = self.added()?;
        paths.extend(known.iter().flat_map(|files| files.keys().cloned()));
        self.look(&mut paths, &mut here.left_out, alone)?;
        for path in paths {
            if alone.has(&path) {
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
    pub(super) fn by_itself(&self, alone: &Alone) -> io::Result<BTreeSet<String>> {
        let mut paths = BTreeSet::new();
        self.look(&mut paths, &mut Vec::new(), alone)?;
        Ok(paths)
    }

    /// What something else looks after now. `known` are versions of the setup: any of their files
    /// may have become a link or a folder, or be in a folder that is one.
    pub(super) fn looked_after(&self, known: &[&Files], lists: Vec<List>) -> io::Result<Alone> {
        let mut alone = Alone {
            parts: Parts::new(),
            lists,
            me: self.me()?,
        };
        let mut parts = Parts::new();
        for folder in alone.folders().chain([FOLDER, NEOVIM]) {
            let path = folder.trim_end_matches('/');
            if let Some(link) = self.link_in(path) {
                parts.insert(link, LINK);
            } else if folder != FOLDER && self.setup.home.join(folder).join(".git").exists() {
                parts.insert(path.to_string(), GIT_REPO);
            }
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
            if !alone.is_for_me(&path) {
                parts.insert(path, NOT_HERE);
            } else if !is_in(&path, &parts)
                && let Some((part, why)) = self.taken_over(&path, known, &alone)?
            {
                parts.insert(part, why);
            }
        }
        alone.parts = parts;
        Ok(alone)
    }

    /// Is this file of the setup something else now, or in something else? Which part, and why.
    fn taken_over(
        &self,
        path: &str,
        known: &[&Files],
        alone: &Alone,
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
            let mut ours = alone.folders().chain([FOLDER, NEOVIM]);
            let is_ours = ours.any(|folder| part.starts_with(folder));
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
    pub(super) fn link_in(&self, path: &str) -> Option<String> {
        let ends = path.match_indices('/').map(|(end, _)| end);
        ends.chain([path.len()])
            .map(|end| &path[..end])
            .find(|part| self.setup.home.join(part).is_symlink())
            .map(String::from)
    }

    /// What was taken out here and is in again. Only if it's as this version has it: anything else has
    /// to wait for `one pull`.
    fn leave_no_more(&self, to: &Files) -> io::Result<()> {
        let mut names = self.list(LEFT_ALONE)?;
        let before = names.len();
        let alone = self.looked_after(&[to], vec![List::of(to)?])?;
        let here = self.here(&[to], &alone)?.files;
        names.retain(|path| {
            alone.has(path) || !to.contains_key(path) || here.get(path) != to.get(path)
        });
        if names.len() < before {
            self.set_list(LEFT_ALONE, &names)?;
        }
        Ok(())
    }

    /// That, and what it was before, until the next `one pull`. That doesn't bring a file along which
    /// was taken out and is in no version of `known`.
    pub(super) fn left_alone(&self, known: &[&Files], lists: Vec<List>) -> io::Result<Alone> {
        let mut alone = self.looked_after(known, lists)?;
        let mut names = self.list(LEFT_ALONE)?;
        let before = names.len();
        let was = names.iter().filter(|name| !alone.parts.contains_key(*name));
        let was: Vec<&String> = was.collect();
        if !was.is_empty() {
            let by_itself = self.by_itself(&alone)?;
            for name in was {
                let comes =
                    by_itself.contains(name) || known.iter().any(|files| files.contains_key(name));
                let why = if comes || !self.setup.home.join(name).is_file() {
                    "until the next one pull"
                } else {
                    "until you add it again: one add"
                };
                alone.parts.insert(name.clone(), why);
            }
        }
        names.extend(alone.parts.keys().cloned());
        if names.len() > before {
            // Remembered from the first time that anyone looks, `one status` too.
            self.set_list(LEFT_ALONE, &names)?;
        }
        Ok(alone)
    }

    /// Finds what is in the folders of `one` and Neovim, and the files that have a theme in them.
    fn look(
        &self,
        paths: &mut BTreeSet<String>,
        left_out: &mut Vec<String>,
        alone: &Alone,
    ) -> io::Result<()> {
        // Not what is for other machines: that would be said each time.
        let parts = alone.parts.iter();
        for (part, why) in parts.filter(|(part, _)| alone.is_for_me(part)) {
            left_out.push(format!("left out: ~/{}: {why}\n", visible(part)));
        }
        if self.setup.folder.is_dir() && !alone.has(FOLDER.trim_end_matches('/')) {
            self.look_in(&self.setup.folder, FOLDER, paths, left_out, alone)?;
        }
        for folder in [NEOVIM].into_iter().chain(alone.folders()) {
            let full = self.setup.home.join(folder);
            if full.is_dir() && !is_in(folder.trim_end_matches('/'), &alone.parts) {
                self.look_in(&full, folder, paths, left_out, alone)?;
            }
        }
        // One folder can be in another.
        let mut said = BTreeSet::new();
        left_out.retain(|line| said.insert(line.clone()));
        // What `one` started, for when the person changes it.
        for file in defaults::owned().filter(|file| defaults::can_sync(file.path)) {
            if !paths.contains(file.path)
                && !alone.has(file.path)
                && defaults::put_last(self.setup, file.path).is_some()
                && self.setup.home.join(file.path).is_file()
                && self.link_in(file.path).is_none()
            {
                paths.insert(file.path.to_string());
            }
        }
        for place in self.apps.iter().filter_map(|app| app.place()) {
            if alone.has(place) || paths.contains(place) {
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
    pub(super) fn look_in(
        &self,
        folder: &Path,
        path: &str,
        paths: &mut BTreeSet<String>,
        left_out: &mut Vec<String>,
        alone: &Alone,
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
            if paths.contains(&path) || alone.has(&path) {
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
    pub(super) fn live(&self, path: &str, known: Option<&File>) -> io::Result<Option<File>> {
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
    pub(super) fn check_place(&self, path: &str, from: &Files, to: &Files) -> io::Result<()> {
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
        let lists = vec![List::of(&to)?];
        self.left_alone(&[&from, &to], lists.clone())?;
        let alone = self.looked_after(&[&from, &to], lists)?;
        paths.retain(|path| !alone.has(path));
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
        for path in &paths {
            match to.contains_key(path) {
                true => self.make_way(path, &to, &alone, &mut kept)?,
                false => self.start_again(path)?,
            }
        }
        chezmoi::clean(self.setup)?;
        let is_new = |part: &&Part| {
            let there = to.contains_key(part.path) || part.default.is_some();
            there && paths.iter().any(|path| path == part.path)
        };
        let new: Vec<&Part> = PARTS.into_iter().filter(is_new).collect();
        // Before any of them gets a theme.
        for app in self.apps {
            let has_come = |path: &String| app.reads(path) && !from.contains_key(path);
            if full.keys().any(has_come) {
                app.came()?;
            }
        }
        let report = self.take_parts(&new, &mut kept)?;
        for app in self.apps {
            let its = |path: &&String| app.reads(path);
            if let Some(path) = full.keys().find(its) {
                if !from.contains_key(path) && app.is_here(self.system) {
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
        if let Ok(Some(look)) = Look::here(self.setup, self.system) {
            _ = app.take(&look, self.system);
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

    /// Everyone's choice of these parts is another one now.
    fn take_parts(&self, parts: &[&Part], kept: &mut Option<PathBuf>) -> io::Result<String> {
        let mut report = String::new();
        let mut new = Vec::new();
        for part in parts {
            let (word, command) = (part.word, part.command);
            if let Some(own) = self.setup.choice(part)?.own {
                report += &format!(
                    "this machine keeps its own {word}, {}. To have the shared one: {command} shared\n",
                    visible(&own)
                );
                continue;
            }
            let mut name = everyones(part, self.setup)?.unwrap_or_default();
            if let Err(error) = part.check(&name) {
                let Some(default) = part.default else {
                    report += &format!("the {word} stays as it was: {error}\n");
                    continue;
                };
                report += &format!("{error}. Until you pick one, it's {default} here\n");
                name = default.to_string();
            }
            if !part
                .tools(Some(&name))
                .iter()
                .all(|tool| self.system.has(tool))
            {
                report += &format!("{word}: {name}, once it's installed here\n");
            } else {
                new.push(*part);
            }
        }
        if new.is_empty() {
            return Ok(report);
        }
        // Only a theme goes into files of theirs.
        let files = if new.contains(&&THEME) {
            self.apps
        } else {
            &[]
        };
        for app in files {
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
        Ok(report + &self.show(&new))
    }

    /// Has the apps take what is chosen of these parts, and says what came of it. The files are what
    /// matters: it can be switched again.
    fn show(&self, parts: &[&Part]) -> String {
        let start = || match parts.contains(&&EDITOR) {
            true => self.start_settings(Editor::here(self.setup)?),
            false => Ok(()),
        };
        let shown = start().and_then(|()| show(parts, self.setup, self.system, self.apps));
        shown.map_or_else(
            |error| {
                let words: Vec<&str> = parts.iter().map(|part| part.word).collect();
                let stay = if words.len() == 1 {
                    "stays as it was"
                } else {
                    "stay as they were"
                };
                let why = visible(&error.to_string());
                format!("the {} {stay}: {why}\n", words.join(" and the "))
            },
            |switched| switched.to_string(),
        )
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
        let alone = self.left_alone(&[from, to], vec![List::of(to)?])?;
        let by_itself = self.by_itself(&alone)?;
        let is_added = |path: &&String| !by_itself.contains(*path) && !alone.has(path);
        added.extend(to.keys().filter(is_added).cloned());
        added.retain(|path| !shared.contains_key(path));
        if added != before {
            self.set_added(&added)?;
        }
        // All that was said here is in it, or was undone.
        self.set_said(&List::of(to)?)?;
        git.set_refs(&[
            (BASE, Some(base)),
            (BACK, back),
            (UNFINISHED, None),
            (SENDING, None),
        ])
    }

    /// What looks like a key, if it isn't on the server already, and the person didn't say that it
    /// is none.
    pub(super) fn find_keys(
        &self,
        path: &str,
        before: Option<&File>,
        file: &File,
    ) -> io::Result<Vec<Key>> {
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
    pub(super) fn are_no_keys(&self, person: &mut dyn Person, keys: &[Key]) -> io::Result<bool> {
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
    pub(super) fn keep(
        &self,
        path: &str,
        from: &Path,
        kept: &mut Option<PathBuf>,
    ) -> io::Result<PathBuf> {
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
                self.system.private_folder(&self.setup.state.join("kept"))?;
                kept.insert(self.setup.next_kept()?)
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
        Ok(to)
    }

    /// Says which copies were kept, also those of a command that was stopped before it could.
    pub(super) fn tell(&self, person: &mut dyn Person) -> io::Result<()> {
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

    pub(super) fn added(&self) -> io::Result<BTreeSet<String>> {
        self.list("added")
    }

    pub(super) fn set_added(&self, added: &BTreeSet<String>) -> io::Result<()> {
        self.set_list("added", added)
    }

    /// The lines of a file in the state folder.
    pub(super) fn list(&self, name: &str) -> io::Result<BTreeSet<String>> {
        let file = self.setup.state.join(name);
        match fs::read_to_string(&file) {
            Ok(text) => Ok(text.lines().map(String::from).collect()),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(BTreeSet::new()),
            Err(error) => Err(at(&file, error)),
        }
    }

    pub(super) fn set_list(&self, name: &str, lines: &BTreeSet<String>) -> io::Result<()> {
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
    pub(super) fn path_in_home(&self, file: &Path) -> io::Result<String> {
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
                "{} isn't in your home folder, so not every machine has a place for it",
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
            let list = syncing.list_here(&List::of(&base)?)?;
            alone = syncing.left_alone(&[&base], vec![list])?;
            let mut here = syncing.here(&[&base], &alone)?.files;
            syncing.leave_ours(&mut here, &mut base.clone(), &Files::new());
            changed(&base, &here)
        }
        // What isn't in place yet counts as if it were.
        Some(unfinished) => {
            let gets = git.files(unfinished)?;
            let parents = git.parents(unfinished)?;
            let had = syncing.files_at(parents.first())?;
            alone = syncing.left_alone(&[&gets, &had], vec![List::of(&gets)?])?;
            let mut here = syncing.here(&[&gets, &had], &alone)?.files;
            for path in changed(&had, &gets) {
                if here.get(&path) == had.get(&path) {
                    match gets.get(&path) {
                        Some(file) => here.insert(path, file.clone()),
                        None => here.remove(&path),
                    };
                }
            }
            let base = syncing.files_at(parents.get(1))?;
            syncing.leave_ours(&mut here, &mut base.clone(), &Files::new());
            changed(&base, &here)
        }
    };
    Ok(paths
        .iter()
        .filter(|path| !alone.has(path))
        .map(|path| short(path))
        .collect())
}

/// What is left alone here is as it will be, so that nothing is done about it.
fn leave(here: &mut Files, to: &Files, alone: &Alone) {
    here.retain(|path, _| !alone.has(path));
    let theirs = to.iter().filter(|(path, _)| alone.has(path));
    here.extend(theirs.map(|(path, file)| (path.clone(), file.clone())));
}

/// Going back must not give a file to a machine that it isn't for any more: whoever goes back may
/// not even have it. Nor an old version of it to those that it wasn't for then: if they are the only
/// ones that it's for, it stays as it is in `current`. Says if that changed anything.
fn no_wider(files: &mut Files, now: &List, current: &Files) -> io::Result<bool> {
    let then = List::of(files)?;
    let (list, is_other) = then.no_wider(now);
    let paths: Vec<String> = files.keys().cloned().collect();
    for path in paths {
        if !then.who(&path).is_apart(now.who(&path)) {
            continue;
        }
        match current.get(&path) {
            Some(file) => files.insert(path, file.clone()),
            None => files.remove(&path),
        };
    }
    if list != then {
        files.insert(list::PATH.to_string(), list.file());
    }
    Ok(is_other)
}

/// An older version of the setup, as it is on a machine that goes back to it from the one that is
/// shared now. And if that changed for whom something is.
fn older(mut files: Files, base: &Files) -> io::Result<(Files, bool)> {
    let now = List::of(base)?;
    let is_other = no_wider(&mut files, &now, base)?;
    let then = List::of(&files)?;
    let mut list = then.clone();
    list.say_again(&now);
    if list != then {
        files.insert(list::PATH.to_string(), list.file());
    }
    Ok((files, is_other))
}

/// Two lists aren't put together line by line, but as `list` says. What was taken out of the setup
/// goes from it, and each machine keeps its own.
fn go_by(list: &List, merged: &mut Merged, theirs: &Files) -> io::Result<()> {
    merged.lost.retain(|path| path != list::PATH);
    merged.unsure.retain(|unsure| unsure.path != list::PATH);
    if List::of(theirs)? != *list {
        merged.files.insert(list::PATH.to_string(), list.file());
    } else if let Some(theirs) = theirs.get(list::PATH) {
        merged.files.insert(list::PATH.to_string(), theirs.clone());
    } else {
        merged.files.remove(list::PATH);
    }
    let is_out = |path: &String| list.who(path).is_out();
    merged.files.retain(|path, _| !is_out(path));
    merged.unsure.retain(|unsure| !is_out(&unsure.path));
    Ok(())
}

/// Of what is sent: which of it doesn't go to all machines.
fn for_some(paths: &[String], list: &List) -> String {
    let mut out = Vec::new();
    let mut only: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for path in paths {
        match list.who(path) {
            Who::All => {}
            Who::Out(_) => out.push(path.clone()),
            Who::Only(who) => {
                let who: Vec<String> = who.iter().map(|name| visible(name)).collect();
                only.entry(who.join(", ")).or_default().push(path.clone());
            }
        }
    }
    let mut words = String::new();
    for (who, paths) in &only {
        words += &format!("only for {who}: {}\n", names(paths));
    }
    if !only.is_empty() {
        words += "The others don't put that in place, but it is in the same private repo.\n";
    }
    if !out.is_empty() {
        words += &format!(
            "taken out, but it stays where it is on each machine: {}\n",
            names(&out)
        );
    }
    words
}

/// `why` is what `hides_something` says.
pub(super) fn cant_go(path: &str, why: &str) -> String {
    format!(
        "~/{} {why}. That can hide what a file does, so your other machines wouldn't take it, and \
         nothing was sent. Write it in letters, such as \\e for an escape",
        visible(path)
    )
}

/// Root's files in the home folder would lock the person out.
pub(super) fn not_as_root(system: &dyn System) -> io::Result<()> {
    if !system.is_root() {
        return Ok(());
    }
    Err(io::Error::other(
        "this is for your own settings, so not for root. Nothing was changed. The same again, \
         without sudo",
    ))
}

/// Writes a file in one go. A stop halfway leaves the old one. `state` is where only the person can
/// look into, for the new one until then.
pub(super) fn write_whole(file: &Path, state: &Path, text: &[u8]) -> io::Result<()> {
    let put = |new: &Path| {
        fs::write(new, "")?;
        // First, as it may hold keys.
        if let Ok(before) = file.metadata() {
            fs::set_permissions(new, before.permissions())?;
        }
        fs::write(new, text)?;
        fs::rename(new, file)
    };
    fs::create_dir_all(file.parent().unwrap_or(file)).map_err(|error| at(file, error))?;
    let mut beside = file.as_os_str().to_owned();
    beside.push(".one-new");
    // Beside it only if the state folder is on another disk.
    let new = [state.join("file.new"), beside.into()];
    put(&new[0])
        .or_else(|_| put(&new[1]))
        .inspect_err(|_| new.iter().for_each(|new| _ = fs::remove_file(new)))
        .map_err(|error| at(file, error))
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
pub(super) struct Key {
    place: String,
    /// Of exactly this text.
    code: String,
}

pub(super) const ONLY_YOU: &str = "If it is no key, only the person can say so, no agent";

pub(super) fn places(keys: &[Key]) -> String {
    keys.iter()
        .map(|key| format!("  {}\n", key.place))
        .collect()
}

pub(super) fn at(path: &Path, error: io::Error) -> io::Error {
    io::Error::new(error.kind(), format!("{}: {error}", path.display()))
}
