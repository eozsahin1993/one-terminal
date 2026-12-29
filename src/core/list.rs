//! `~/.config/one/files`: the folders that the person added, and the files that only some machines
//! have. `one add` and `one remove` write it, and it goes along like the rest of the setup. A file
//! that isn't in it goes to all machines.
//!
//! What it says decides which machine gets what. So wherever it can't be read, or two machines
//! changed it, it has to end with too few machines and never with too many. And as no line at all
//! means all machines, a line that says less never just goes: only another line takes it back.

use std::collections::{BTreeMap, BTreeSet};
use std::io;

use super::files::{File, Files, folded, forbidden, visible};

pub const PATH: &str = ".config/one/files";

const TITLE: &str = "# Folders that go along, and files that only some machines have. `one add` and\n\
     # `one remove` write this, and `one files` shows it.\n";

const ALL: &str = "all";
const NOBODY: &str = "nobody";
/// Before the names of those that had it.
const WAS: &str = "nobody, was ";

type Names = BTreeSet<String>;

#[derive(Debug, Clone, PartialEq)]
pub enum Who {
    All,
    /// Only these machines, by name.
    Only(Names),
    /// Taken out of the setup, and each machine keeps its own. Without a word about that, the others
    /// would take it for deleted. With those that it was only for before, if it wasn't for all: else
    /// it would be for all once it's added again.
    Out(Option<Names>),
}

impl Who {
    pub fn is_out(&self) -> bool {
        matches!(self, Who::Out(_))
    }

    pub fn has(&self, name: Option<&str>) -> bool {
        match self {
            Who::All => true,
            Who::Only(names) => name.is_some_and(|name| names.contains(name)),
            Who::Out(_) => false,
        }
    }

    /// The only machines that it is for, or was for before it was taken out. None: all.
    pub fn limit(&self) -> Option<&Names> {
        match self {
            Who::All => None,
            Who::Only(names) => Some(names),
            Who::Out(was) => was.as_ref(),
        }
    }

    fn out(&self) -> Who {
        Who::Out(self.limit().cloned())
    }

    /// Is it only for others than that one is?
    pub fn is_apart(&self, other: &Who) -> bool {
        let limits = self.limit().zip(other.limit());
        limits.is_some_and(|(ours, theirs)| ours.is_disjoint(theirs))
    }

    fn read(text: &str) -> Option<Who> {
        let names = |text: &str| -> Option<Names> {
            let names: Names = text.split(',').map(|name| name.trim().into()).collect();
            (!names.contains("")).then_some(names)
        };
        match text {
            ALL => Some(Who::All),
            NOBODY => Some(Who::Out(None)),
            _ => match text.strip_prefix(WAS) {
                Some(was) => names(was).map(|was| Who::Out(Some(was))),
                None => names(text).map(Who::Only),
            },
        }
    }

    fn write(&self) -> String {
        let names = |names: &Names| names.iter().cloned().collect::<Vec<_>>().join(", ");
        match self {
            Who::All => ALL.to_string(),
            Who::Only(only) => names(only),
            Who::Out(None) => NOBODY.to_string(),
            Who::Out(Some(was)) => format!("{WAS}{}", names(was)),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
struct Line {
    /// The place in the home folder. A folder has a `/` at the end, and stands for all that is in it.
    path: String,
    who: Who,
}

/// By the place as a Mac's disk compares it: a line is for a file by whatever name finds it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct List(BTreeMap<String, Line>);

/// A file that becomes a folder, or the other way round, is still what the line is about.
fn key(path: &str) -> String {
    folded(path.trim_end_matches('/'))
}

/// Is it this one, or in it?
pub fn is_at_or_in(path: &str, folder: &str) -> bool {
    let (path, folder) = (key(path), key(folder));
    let rest = path.strip_prefix(&folder);
    rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

impl List {
    /// The one in this version of the setup.
    pub fn of(files: &Files) -> io::Result<Self> {
        files.get(PATH).map_or(Ok(List::default()), List::read)
    }

    pub fn read(file: &File) -> io::Result<Self> {
        let text = String::from_utf8_lossy(&file.content);
        let mut list = List::default();
        for (number, line) in text.lines().enumerate() {
            // A name may end with a space, so the line stays as it is.
            if line.trim().is_empty() || line.starts_with('#') {
                continue;
            }
            let entry = line.split_once(": ~/").and_then(|(who, path)| {
                let is_place = forbidden(path.strip_suffix('/').unwrap_or(path)).is_none();
                Who::read(who).filter(|_| is_place).map(|who| (path, who))
            });
            let Some((path, who)) = entry else {
                return Err(io::Error::other(format!(
                    "line {} of ~/{PATH} isn't as `one` writes it, so it can't tell which machine \
                     gets what. Nothing was changed. Put the line right: {}",
                    number + 1,
                    visible(line)
                )));
            };
            // Two for the same place, by hand.
            let who = match list.0.get(&key(path)) {
                Some(other) => fewer(&other.who, &who),
                None => who,
            };
            list.put(path, who);
        }
        Ok(list)
    }

    pub fn file(&self) -> File {
        let mut text = TITLE.to_string();
        for line in self.0.values() {
            text += &format!("{}: ~/{}\n", line.who.write(), line.path);
        }
        File {
            content: text.into(),
            ..File::default()
        }
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Which machines have this file or folder: what the line about it says, or else the one about
    /// the nearest folder that it's in.
    pub fn who(&self, path: &str) -> &Who {
        self.who_at(&key(path))
    }

    fn who_at(&self, key: &str) -> &Who {
        // Who doesn't get the list itself has everything.
        if key == PATH {
            return &Who::All;
        }
        let ends = key.rmatch_indices('/').map(|(end, _)| end);
        let mut places = [key.len()].into_iter().chain(ends);
        let line = places.find_map(|end| self.0.get(&key[..end]));
        line.map_or(&Who::All, |line| &line.who)
    }

    /// Is there a line about this one itself?
    pub fn says(&self, path: &str) -> bool {
        self.0.contains_key(&key(path))
    }

    /// The places that it has a line about.
    pub fn paths(&self) -> impl Iterator<Item = &str> {
        self.0.values().map(|line| line.path.as_str())
    }

    /// The folder that brings this file along, if one does.
    pub fn folder_of(&self, path: &str) -> Option<&str> {
        let folder = self.folders().find(|folder| is_at_or_in(path, folder))?;
        (!self.who(path).is_out()).then_some(folder)
    }

    /// The folders that go along with all that is in them.
    pub fn folders(&self) -> impl Iterator<Item = &str> {
        let folders = self.0.values().filter(|line| line.path.ends_with('/'));
        let there = folders.filter(|line| !line.who.is_out());
        there.map(|line| line.path.as_str())
    }

    /// All machines that it names.
    pub fn machines(&self) -> Names {
        let limits = self.0.values().filter_map(|line| line.who.limit());
        limits.flatten().cloned().collect()
    }

    fn put(&mut self, path: &str, who: Who) {
        let path = path.to_string();
        self.0.insert(key(&path), Line { path, who });
    }

    pub fn set(&mut self, path: &str, who: Who) {
        // A folder has to be named to be one that goes along. And that something is for all has to be
        // said if there was a line about it: see `keep`.
        let is_said = self.says(path) || path.ends_with('/') || who != Who::All;
        if is_said || *self.who(path) != who {
            self.put(path, who);
        }
    }

    /// Has the same said of another place as of this one.
    pub fn say_too(&mut self, path: &str, of: &str) {
        let who = self.who(of).clone();
        let end = if of.ends_with('/') { "/" } else { "" };
        self.put(&format!("{path}{end}"), who);
    }

    /// Takes back in what another version of it limits and this one says nothing about.
    pub fn keep(&mut self, other: &List) {
        for (key, line) in &other.0 {
            if line.who != Who::All && !self.0.contains_key(key) {
                self.0.insert(key.clone(), line.clone());
            }
        }
    }

    /// Only its lines that say less than all.
    pub fn only_limits(&self) -> List {
        let mut limits = self.clone();
        limits.0.retain(|_, line| line.who.limit().is_some());
        limits
    }

    /// This older list, but with nothing for more machines than `now` has it for. And if that
    /// changed for whom something is.
    pub fn no_wider(&self, now: &List) -> (List, bool) {
        let mut list = self.clone();
        let mut is_other = false;
        // A folder comes before what is in it.
        let keys: BTreeSet<&String> = now.0.keys().chain(self.0.keys()).collect();
        for key in keys {
            let (whose, then) = (now.who_at(key), self.who_at(key));
            let who = match (whose.limit(), then) {
                // What was for all and is taken out since may come back as it was.
                (None, then) => then.clone(),
                (Some(_), then) if then.is_apart(whose) => whose.clone(),
                (Some(now), Who::Only(then)) => Who::Only(then & now),
                (Some(now), Who::Out(Some(then))) => Who::Out(Some(then & now)),
                (Some(now), Who::Out(None)) => Who::Out(Some(now.clone())),
                (Some(now), Who::All) => Who::Only(now.clone()),
            };
            is_other |= who != *then;
            let (line, line_now) = (self.0.get(key), now.0.get(key));
            // Only what has to be said: else it would be another list than it was.
            let is_said = line.is_some() || line_now.is_some() && whose.limit().is_some();
            if let Some(Line { path, .. }) = line.or(line_now)
                && (is_said || *list.who_at(key) != who)
            {
                let path = path.clone();
                list.0.insert(key.clone(), Line { path, who });
            }
        }
        (list, is_other)
    }

    /// Says of what `now` has as taken out that it's there again, or `keep` would take it out again.
    pub fn say_again(&mut self, now: &List) {
        for (key, line) in &now.0 {
            if line.who.is_out() && !self.0.contains_key(key) {
                let (path, who) = (line.path.clone(), self.who_at(key).clone());
                self.0.insert(key.clone(), Line { path, who });
            }
        }
    }

    /// Has no more machines for anything in this folder than for the folder itself. A file in it that
    /// is only for others can't be both, so that one comes back instead.
    pub fn narrow(&mut self, folder: &str, who: &Who) -> Option<String> {
        let names = who.limit()?;
        let folder = format!("{}/", key(folder));
        for (_, line) in self
            .0
            .iter_mut()
            .filter(|(key, _)| key.starts_with(&folder))
        {
            let both = |limit: &Names| limit.intersection(names).cloned().collect::<Names>();
            line.who = match &line.who {
                Who::All => who.clone(),
                Who::Only(limit) if limit.is_disjoint(names) => return Some(line.path.clone()),
                Who::Only(limit) => Who::Only(both(limit)),
                Who::Out(None) => who.out(),
                Who::Out(Some(limit)) if limit.is_disjoint(names) => continue,
                Who::Out(Some(limit)) => Who::Out(Some(both(limit))),
            };
        }
        None
    }

    /// What in this folder isn't for the same machines as the folder.
    pub fn others_in(&self, folder: &str) -> impl Iterator<Item = (&str, &Who)> {
        let who = self.who(folder);
        let folder = format!("{}/", key(folder));
        let inside = self
            .0
            .iter()
            .filter(move |(key, _)| key.starts_with(&folder));
        let others = inside.filter(move |(_, line)| line.who != *who);
        others.map(|(_, line)| (line.path.as_str(), &line.who))
    }

    /// Is this, or anything in it, not for all machines?
    pub fn limits(&self, path: &str) -> bool {
        let mut inside = self.0.values().filter(|line| is_at_or_in(&line.path, path));
        *self.who(path) != Who::All || inside.any(|line| line.who != Who::All)
    }

    /// Takes it out of the setup, with all that is in it.
    pub fn take_out(&mut self, path: &str) {
        let who = self.who(path).out();
        for line in self.0.values_mut() {
            if is_at_or_in(&line.path, path) {
                line.who = line.who.out();
            }
        }
        self.put(path, who);
    }

    /// Says nothing more about it, nor about what is in it. Only for what no other machine has heard
    /// of, and that isn't limited.
    pub fn forget(&mut self, path: &str) {
        self.0.retain(|_, line| !is_at_or_in(&line.path, path));
    }
}

/// What it says after both changed it. `was` is what they started from, and `theirs` is shared
/// already.
pub fn merge(was: &List, ours: &List, theirs: &List) -> List {
    let (mut ours, mut theirs) = (ours.clone(), theirs.clone());
    ours.keep(was);
    theirs.keep(was);
    let mut merged = List::default();
    let keys: BTreeSet<&String> = [was, &ours, &theirs]
        .into_iter()
        .flat_map(|list| list.0.keys())
        .collect();
    // A folder comes before what is in it.
    for key in keys {
        // Not only by the line itself: one may have said it of the folder.
        let [before, our, their] = [was, &ours, &theirs].map(|list| list.who_at(key));
        // And a new line says something, even if the folder said the same already.
        let is_new = |list: &List| list.0.contains_key(key) && !was.0.contains_key(key);
        let who = match (is_new(&ours), is_new(&theirs)) {
            _ if our == their => their.clone(),
            (false, _) if our == before => their.clone(),
            (_, false) if their == before => our.clone(),
            (true, false) => in_folder(before, our, their).unwrap_or_else(|| fewer(their, our)),
            (false, true) => in_folder(before, their, our).unwrap_or_else(|| fewer(their, our)),
            _ => both(before, our, their),
        };
        let lines = [was, &ours, &theirs].map(|list| list.0.get(key));
        let [had, our, their] = lines.map(|line| line.is_some());
        let is_said = if our == had { their } else { our };
        if who != Who::All || is_said || *merged.who_at(key) != who {
            let path = lines.iter().rev().flatten().next();
            let path = path.expect("one of them has it").path.clone();
            merged.0.insert(key.clone(), Line { path, who });
        }
    }
    merged
}

/// Of two that both say something new.
fn both(was: &Who, our: &Who, their: &Who) -> Who {
    let mut names = Names::new();
    if let (Who::Only(was), Who::Only(our), Who::Only(their)) = (was, our, their) {
        // Each machine by itself: it's on if one of them put it there, and off if one took it out.
        let stays =
            |name: &&String| !was.contains(*name) || our.contains(*name) && their.contains(*name);
        names = our.union(their).filter(stays).cloned().collect();
    }
    if names.is_empty() {
        return fewer(their, our);
    }
    Who::Only(names)
}

/// One says which machines have this one, and the other changed its folder, maybe without knowing of
/// that. Then the folder's new machines don't get it, and those that it was taken from lose it.
/// None if that leaves nobody, or if it isn't about names.
fn in_folder(was: &Who, said: &Who, folder: &Who) -> Option<Who> {
    let Who::Only(said) = said else {
        return None;
    };
    if folder.is_out() {
        return None;
    }
    let stays = |name: &&String| !was.has(Some(name)) || folder.has(Some(name));
    let names: Names = said.iter().filter(stays).cloned().collect();
    (!names.is_empty()).then_some(Who::Only(names))
}

/// The one that has fewer machines. If each is only for others than the other one, both can't be:
/// there is one place for it in the setup. So the first one stays.
fn fewer(first: &Who, second: &Who) -> Who {
    let limit = match (first.limit(), second.limit()) {
        (Some(first), Some(second)) if first.is_disjoint(second) => Some(first.clone()),
        (Some(first), Some(second)) => Some(first.intersection(second).cloned().collect()),
        (first, second) => first.or(second).cloned(),
    };
    match limit {
        _ if first.is_out() || second.is_out() => Who::Out(limit),
        Some(names) => Who::Only(names),
        None => Who::All,
    }
}

/// How people call this machine, with something of its own at the end: the system may call two of them
/// the same, and they may not know of each other yet when they get their names.
pub fn own_name(wanted: &str, random: u64) -> String {
    // No vowels, so no words, and none that look like another one.
    const SIGNS: &[u8] = b"bcdfghjkmnpqrstvwxz23456789";
    let fits = |c: char| c.is_ascii_alphanumeric() || "-_.".contains(c);
    let name: String = wanted
        .chars()
        .map(|c| if fits(c) { c } else { '-' })
        .collect();
    let name = match name.trim_matches(['-', '.']) {
        "" => "machine",
        name => name,
    };
    let [a, b, c, d, ..] = random.to_le_bytes();
    let own = [a, b, c, d].map(|byte| char::from(SIGNS[usize::from(byte) % SIGNS.len()]));
    format!("{name}-{}", String::from_iter(own))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(text: &str) -> List {
        let content = text.into();
        List::read(&File {
            content,
            ..File::default()
        })
        .unwrap()
    }

    fn only(names: &[&str]) -> Who {
        Who::Only(names.iter().map(|name| name.to_string()).collect())
    }

    #[test]
    fn there_and_back() {
        let one = list(
            "# x\n\nall: ~/notes/\nair, mini: ~/.a: ~/b c\nnobody: ~/old\nnobody, was air, b: ~/x\n",
        );
        assert_eq!(one.who(".a: ~/b c"), &only(&["air", "mini"]));
        assert_eq!(one.who("old"), &Who::Out(None));
        assert_eq!(one.who("x"), &only(&["air", "b"]).out());
        assert_eq!(List::read(&one.file()).unwrap(), one);
        for text in [
            "x",
            ": ~/x",
            "air,: ~/x",
            "nobody, was : ~/x",
            "air: /x",
            "air: ~/",
            "all: ~/../x/",
            "all: ~/.zshrc",
        ] {
            let content = text.into();
            let file = File {
                content,
                ..File::default()
            };
            assert!(List::read(&file).is_err(), "{text}");
        }
    }

    #[test]
    fn the_nearest_entry_counts() {
        let mut one = list("air: ~/a/\nmini: ~/a/b/\nall: ~/a/b/c\nnobody: ~/a/x\n");
        assert_eq!(one.who("a/y"), &only(&["air"]));
        assert_eq!(one.who("a/b/y"), &only(&["mini"]));
        assert_eq!(one.who("a/b/c"), &Who::All);
        assert_eq!(one.who("ab"), &Who::All);
        assert_eq!(one.folder_of("a/x"), None);
        assert_eq!(one.folder_of("a/y"), Some("a/"));
        assert!(!one.limits("ab") && one.limits("a"));
        one.forget("A/");
        assert!(one.is_empty());
        // By hand
        assert_eq!(list("air: ~/.config/\n").who(PATH), &Who::All);
        assert_eq!(list("air: ~/x\nall: ~/X\n").who("x"), &only(&["air"]));
    }

    /// On a Mac's disk, and if a file became a folder since.
    #[test]
    fn a_line_counts_by_any_name_of_the_place() {
        let one = list("all: ~/Notes/\nair: ~/Notes/Private.md\nmini: ~/notes/sub/\n");
        for path in [
            "notes/private.md",
            "NOTES/Private.md/",
            "Notes/private.md/x",
        ] {
            assert_eq!(one.who(path), &only(&["air"]), "{path}");
        }
        assert_eq!(one.who("notes/Sub"), &only(&["mini"]));
        assert_eq!(one.folder_of("notes/y"), Some("Notes/"));
    }

    #[test]
    fn out_and_in_again() {
        let mut one = list("all: ~/a/\nair: ~/a/x\nall: ~/a/y\nair: ~/b/\n");
        one.take_out("a/");
        one.take_out("b/z");
        let out = "nobody: ~/a/\nnobody, was air: ~/a/x\nnobody: ~/a/y\nair: ~/b/\n\
                   nobody, was air: ~/b/z\n";
        assert_eq!(one, list(out));
        one.set("a/", Who::All);
        assert_eq!(one.who("a/x"), &only(&["air"]).out());
        assert_eq!(one.others_in("a/").count(), 2);
    }

    #[test]
    fn what_limits_only_goes_for_another_line() {
        let was = list("air: ~/x\nall: ~/n/\nnobody: ~/n/y\n");
        let mut one = List::default();
        one.keep(&was);
        assert_eq!(one, list("air: ~/x\nnobody: ~/n/y\n"));
        one.set("x", Who::All);
        assert_eq!(one, list("all: ~/x\nnobody: ~/n/y\n"));
        one.keep(&was);
        assert_eq!(one.who("x"), &Who::All);
    }

    #[test]
    fn an_older_list_gives_nothing_to_more() {
        let now = list("air: ~/x\nair: ~/y\nall: ~/n/\nair: ~/n/x\nnobody, was air: ~/z\n");
        let then = list("air, mini: ~/x\nair, b: ~/z\nall: ~/m/\n");
        let list_then = "air: ~/x\nair: ~/y\nair: ~/n/x\nair: ~/z\nall: ~/m/\n";
        assert_eq!(then.no_wider(&now), (list(list_then), true));
        // Then only for some, and now only for others.
        let (then, now) = (list("mini: ~/x\n"), list("air: ~/x\n"));
        assert_eq!(then.no_wider(&now), (now.clone(), true));
        assert!(then.who("x").is_apart(now.who("x")));
        assert_eq!(now.no_wider(&now), (now.clone(), false));
        // For more, in a folder that is for fewer
        let now = list("air: ~/n/\nall: ~/n/y\n");
        assert_eq!(now.no_wider(&now), (now.clone(), false));
        assert_eq!(List::default().no_wider(&now), (now.clone(), true));
        // It comes back, and the list is as it was, or says so.
        let now = list("nobody: ~/x\n");
        let (mut then, is_other) = List::default().no_wider(&now);
        assert!(then.is_empty() && !is_other);
        then.say_again(&now);
        assert_eq!(then, list("all: ~/x\n"));
    }

    #[test]
    fn a_folder_for_fewer_has_nothing_in_it_for_more() {
        let mut one = list("air: ~/a/\nair, mini: ~/a/x\nall: ~/a/y\nnobody: ~/a/z\nmini: ~/b\n");
        assert_eq!(one.narrow("a/", &only(&["air"])), None);
        assert_eq!(
            one,
            list("air: ~/a/\nair: ~/a/x\nair: ~/a/y\nnobody, was air: ~/a/z\nmini: ~/b\n")
        );
        // Not for air, only as the folder is.
        let mut one = list("air: ~/a/\nmini: ~/a/x\n");
        assert_eq!(one.narrow("a/", &only(&["air"])), Some("a/x".to_string()));
    }

    #[test]
    fn two_that_changed_it() {
        for (was, ours, theirs, both) in [
            // Beside each other, where lines would be in each other's way.
            ("", "air: ~/x\n", "mini: ~/y\n", "air: ~/x\nmini: ~/y\n"),
            (
                "air: ~/x\n",
                "air, b: ~/x\n",
                "air, c: ~/x\n",
                "air, b, c: ~/x\n",
            ),
            (
                "air, b: ~/x\n",
                "air: ~/x\n",
                "air, b, c: ~/x\n",
                "air, c: ~/x\n",
            ),
            // For all, and only for some.
            ("air, b: ~/x\n", "all: ~/x\n", "air: ~/x\n", "air: ~/x\n"),
            ("", "air: ~/x\n", "air, b: ~/x\n", "air: ~/x\n"),
            (
                "air: ~/x\n",
                "nobody, was air: ~/x\n",
                "air, b: ~/x\n",
                "nobody, was air: ~/x\n",
            ),
            ("", "nobody: ~/x\n", "air: ~/x\n", "nobody, was air: ~/x\n"),
            ("air: ~/x\n", "all: ~/x\n", "air: ~/x\n", "all: ~/x\n"),
            // One says it of the folder and the other of a file in it, even if that's nothing new.
            (
                "air: ~/n/\n",
                "air, b: ~/n/\n",
                "air: ~/n/\nair: ~/n/x\n",
                "air, b: ~/n/\nair: ~/n/x\n",
            ),
            (
                "air: ~/n/\n",
                "all: ~/n/\n",
                "air: ~/n/\nair, c: ~/n/x\n",
                "all: ~/n/\nair, c: ~/n/x\n",
            ),
            (
                "air: ~/n/\n",
                "air, b: ~/n/\n",
                "air: ~/n/\nc: ~/n/x\n",
                "air, b: ~/n/\nc: ~/n/x\n",
            ),
            (
                "air, b: ~/n/\n",
                "air: ~/n/\n",
                "air, b: ~/n/\nair, b, c: ~/n/x\n",
                "air: ~/n/\nair, c: ~/n/x\n",
            ),
            (
                "air: ~/n/\n",
                "air: ~/n/\nall: ~/n/x\n",
                "air: ~/n/\nair: ~/n/x\n",
                "air: ~/n/\nair: ~/n/x\n",
            ),
            // A line that limits doesn't just go. One that doesn't does.
            ("air: ~/x\n", "", "air: ~/x\n", "air: ~/x\n"),
            ("all: ~/n/\n", "", "all: ~/n/\n", ""),
        ] {
            for (ours, theirs) in [(ours, theirs), (theirs, ours)] {
                let merged = merge(&list(was), &list(ours), &list(theirs));
                assert_eq!(merged, list(both), "{was}{ours}{theirs}");
            }
        }
    }

    /// A folder and a file in it, with all that two machines can say of both at the same time: who is
    /// left out of the file by one of them only gets it if the other one says so of the file itself.
    #[test]
    fn whoever_is_left_out_stays_so() {
        let whose = ["", "air", "b", "air, b", "all", "nobody", "nobody, was air"];
        let line = |who: &str, path: &str| match who {
            "" => String::new(),
            _ => format!("{who}: ~/{path}\n"),
        };
        let lists: Vec<List> = whose
            .iter()
            .flat_map(|folder| whose.map(|file| list(&(line(folder, "n/") + &line(file, "n/x")))))
            .collect();
        let may = |list: &List, name: &str| {
            let limit = list.who("n/x").limit();
            limit.is_none_or(|limit| limit.contains(name))
        };
        for was in &lists {
            let says = |list: &List| list.says("n/x") && list.0.get("n/x") != was.0.get("n/x");
            // A line that limits doesn't just go.
            let mut kept = lists.clone();
            kept.iter_mut().for_each(|list| list.keep(was));
            for (ours, theirs) in kept.iter().flat_map(|a| kept.iter().map(move |b| (a, b))) {
                // Each for itself: see the next one.
                if ours.who("n/x").is_apart(theirs.who("n/x")) {
                    continue;
                }
                let merged = merge(was, ours, theirs);
                for name in ["air", "b", "c"] {
                    let left_out = |one: &List, other: &List| {
                        (says(one) || may(was, name))
                            && !may(one, name)
                            && !(says(other) && may(other, name))
                    };
                    let is_out = left_out(ours, theirs)
                        || left_out(theirs, ours)
                        || !may(ours, name) && !may(theirs, name);
                    assert!(
                        !is_out || !may(&merged, name),
                        "{name}: {was:?}\n{ours:?}\n{theirs:?}\n{merged:?}"
                    );
                }
            }
        }
    }

    /// Each of them for itself, and there is one place for it: the one that is shared already.
    #[test]
    fn two_that_want_it_for_themselves() {
        for (ours, theirs, merged) in [
            ("mini: ~/x\n", "air: ~/x\n", "air: ~/x\n"),
            // One of them by the folder
            ("mini: ~/n/x\n", "air: ~/n/\n", "air: ~/n/\nair: ~/n/x\n"),
            ("mini: ~/n/\n", "air: ~/n/x\n", "mini: ~/n/\nair: ~/n/x\n"),
        ] {
            let both = merge(&List::default(), &list(ours), &list(theirs));
            assert_eq!(both, list(merged), "{ours}{theirs}");
        }
        let was = list("air, mini: ~/x\n");
        let theirs = list("air: ~/x\n");
        assert_eq!(merge(&was, &list("mini: ~/x\n"), &theirs), theirs);
    }

    #[test]
    fn a_name_of_its_own() {
        assert_eq!(
            own_name(
                "Mini's Mac, 2",
                u64::from_le_bytes([0, 1, 26, 27, 0, 0, 0, 0])
            ),
            "Mini-s-Mac--2-bc9b"
        );
        assert_eq!(own_name("\u{e9}", 0), "machine-bbbb");
    }
}
