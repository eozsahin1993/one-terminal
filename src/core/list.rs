//! `~/.config/one/files`: the folders that the person added, and the files that only some machines
//! have. `one add` and `one remove` write it, and it goes along like the rest of the setup. A file
//! that isn't in it goes to all machines.
//!
//! What it says decides which machine gets what. So wherever it can't be read, or two machines
//! changed it, it has to end with too few machines and never with too many.

use std::collections::{BTreeMap, BTreeSet};
use std::io;

use super::files::{File, Files, folded, forbidden, visible};

pub const PATH: &str = ".config/one/files";

const TITLE: &str = "# Folders that go along, and files that only some machines have. `one add` and\n\
     # `one remove` write this, and `one files` shows it.\n";

const ALL: &str = "all";
const NOBODY: &str = "nobody";

#[derive(Debug, Clone, PartialEq)]
pub enum Who {
    All,
    /// Only these machines, by name. None at all: it was taken out of the setup, and each machine
    /// keeps its own. Without a word about that, the others would take it for deleted.
    Only(BTreeSet<String>),
}

impl Who {
    pub fn nobody() -> Self {
        Who::Only(BTreeSet::new())
    }

    pub fn has(&self, name: Option<&str>) -> bool {
        match self {
            Who::All => true,
            Who::Only(names) => name.is_some_and(|name| names.contains(name)),
        }
    }
}

/// By the place in the home folder. Folders have a `/` at the end, and stand for all that is in them.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct List(BTreeMap<String, Who>);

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
                let who = match who {
                    ALL => Who::All,
                    NOBODY => Who::nobody(),
                    names => Who::Only(names.split(',').map(|name| name.trim().into()).collect()),
                };
                let is_whole = !matches!(&who, Who::Only(names) if names.contains(""));
                let is_place = forbidden(path.strip_suffix('/').unwrap_or(path)).is_none();
                (is_whole && is_place).then(|| (path.to_string(), who))
            });
            let Some((path, who)) = entry else {
                return Err(io::Error::other(format!(
                    "line {} of ~/{PATH} isn't as `one` writes it, so it can't tell which machine \
                     gets what. Nothing was changed. Put the line right: {}",
                    number + 1,
                    visible(line)
                )));
            };
            list.0.insert(path, who);
        }
        Ok(list)
    }

    pub fn file(&self) -> File {
        let mut text = TITLE.to_string();
        for (path, who) in &self.0 {
            let who = match who {
                Who::All => ALL.to_string(),
                Who::Only(names) if names.is_empty() => NOBODY.to_string(),
                Who::Only(names) => names.iter().cloned().collect::<Vec<_>>().join(", "),
            };
            text += &format!("{who}: ~/{path}\n");
        }
        File {
            content: text.into(),
            ..File::default()
        }
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Which machines have this file, or this folder with a `/` at its end.
    pub fn who(&self, path: &str) -> &Who {
        self.entry(path).map_or(&Who::All, |(_, who)| who)
    }

    /// What says so: the file itself, or else the nearest folder that it's in.
    fn entry(&self, path: &str) -> Option<(&String, &Who)> {
        self.0.get_key_value(path).or_else(|| {
            let mut ends = path.trim_end_matches('/').rmatch_indices('/');
            ends.find_map(|(end, _)| self.0.get_key_value(&path[..=end]))
        })
    }

    /// The folder that brings this file along, if one does.
    pub fn folder_of(&self, path: &str) -> Option<&str> {
        let folder = self.folders().find(|folder| path.starts_with(*folder))?;
        (*self.who(path) != Who::nobody()).then_some(folder)
    }

    /// The folders that go along with all that is in them.
    pub fn folders(&self) -> impl Iterator<Item = &str> {
        let folders = self.0.iter().filter(|(path, _)| path.ends_with('/'));
        let there = folders.filter(|(_, who)| **who != Who::nobody());
        there.map(|(path, _)| path.as_str())
    }

    /// All machines that it names.
    pub fn names(&self) -> BTreeSet<String> {
        let names = self.0.values().filter_map(|who| match who {
            Who::All => None,
            Who::Only(names) => Some(names),
        });
        names.flatten().cloned().collect()
    }

    pub fn set(&mut self, path: &str, who: Who) {
        self.0.remove(path);
        // A folder has to be named to be one that goes along.
        if path.ends_with('/') || *self.who(path) != who {
            self.0.insert(path.to_string(), who);
        }
    }

    /// This older list, but with nothing for more machines than `now` has it for.
    pub fn no_wider(&self, now: &List) -> List {
        let mut list = self.clone();
        for path in self.0.keys().chain(now.0.keys()) {
            let (Who::Only(names), then) = (now.who(path), self.who(path)) else {
                continue;
            };
            let is_within = matches!(then, Who::Only(then) if then.is_subset(names));
            // What was taken out since may come back as it was.
            if !names.is_empty() && !is_within {
                list.0.insert(path.clone(), Who::Only(names.clone()));
            }
        }
        list
    }

    /// Has no more machines for anything in this folder than for the folder itself. A file in it that
    /// is only for others can't be both, so that one comes back instead.
    pub fn narrow(&mut self, folder: &str, who: &Who) -> Option<String> {
        let Who::Only(names) = who else { return None };
        for (path, inner) in &mut self.0 {
            if !path.starts_with(folder) {
                continue;
            }
            match inner {
                Who::All => *inner = who.clone(),
                Who::Only(inner) if inner.is_empty() => {}
                Who::Only(inner) if inner.is_disjoint(names) => return Some(path.clone()),
                Who::Only(inner) => inner.retain(|name| names.contains(name)),
            }
        }
        None
    }

    /// Says nothing more about it, nor about what is in it.
    pub fn forget(&mut self, path: &str) {
        let folder = format!("{}/", path.trim_end_matches('/'));
        self.0
            .retain(|other, _| other != path && !other.starts_with(&folder));
    }
}

/// What it says after both changed it. `was` is what they started from.
pub fn merge(was: &List, ours: &List, theirs: &List) -> List {
    let mut merged = List::default();
    let lists = [was, ours, theirs];
    let paths: BTreeSet<&String> = lists.iter().flat_map(|list| list.0.keys()).collect();
    for path in paths {
        let [was, our, their] = lists.map(|list| list.0.get(path));
        let who = if our == their || our == was {
            their.cloned()
        } else if their == was {
            our.cloned()
        } else {
            match (our, their) {
                (Some(Who::Only(our)), Some(Who::Only(their))) => {
                    Some(Who::Only(both(was, our, their)))
                }
                // One says that it's for all, and the other that it isn't.
                (Some(only @ Who::Only(_)), _) | (_, Some(only @ Who::Only(_))) => {
                    Some(only.clone())
                }
                _ => our.or(their).cloned(),
            }
        };
        if let Some(who) = who {
            merged.0.insert(path.clone(), who);
        }
    }
    merged
}

/// Each machine by itself: it's on if one of them put it there, and off if one of them took it out.
fn both(was: Option<&Who>, our: &BTreeSet<String>, their: &BTreeSet<String>) -> BTreeSet<String> {
    // Taken out of the setup by one of them.
    if our.is_empty() || their.is_empty() {
        return BTreeSet::new();
    }
    let none = BTreeSet::new();
    let was = match was {
        Some(Who::Only(was)) => was,
        _ => &none,
    };
    let either = our.union(their);
    let stays =
        |name: &&String| !was.contains(*name) || our.contains(*name) && their.contains(*name);
    either.filter(stays).cloned().collect()
}

/// A name for this machine that is in no list yet, from what the system calls it.
pub fn free_name(wanted: &str, taken: &BTreeSet<String>) -> String {
    let fits = |c: char| c.is_ascii_alphanumeric() || "-_.".contains(c);
    let name: String = wanted
        .chars()
        .map(|c| if fits(c) { c } else { '-' })
        .collect();
    let name = match name.trim_matches(['-', '.']) {
        "" => "machine",
        name => name,
    };
    let is_free = |name: &String| {
        let same = |other: &str| folded(other) == folded(name);
        ![ALL, NOBODY, "here"].into_iter().any(same) && !taken.iter().any(|other| same(other))
    };
    let mut names = (2..).map(|number| format!("{name}-{number}"));
    let first = Some(name.to_string()).filter(is_free);
    first.unwrap_or_else(|| names.find(is_free).expect("there is always one more"))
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
        let one = list("# x\n\nall: ~/notes/\nair, mini: ~/.a: ~/b c\nnobody: ~/old\n");
        assert_eq!(one.who(".a: ~/b c"), &only(&["air", "mini"]));
        assert_eq!(one.who("old"), &Who::nobody());
        assert_eq!(List::read(&one.file()).unwrap(), one);
        for text in [
            "x",
            ": ~/x",
            "air,: ~/x",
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
        one.set("a/y", only(&["air"]));
        one.set("a/x", Who::All);
        assert_eq!(
            one,
            list("air: ~/a/\nmini: ~/a/b/\nall: ~/a/b/c\nall: ~/a/x\n")
        );
        one.forget("a");
        assert!(one.is_empty());
    }

    #[test]
    fn an_older_list_gives_nothing_to_more() {
        let now = list("air: ~/x\nair: ~/y\nall: ~/n/\nair: ~/n/x\nnobody: ~/z\n");
        let then = list("air, mini: ~/x\nair: ~/z\nall: ~/m/\n");
        assert_eq!(
            then.no_wider(&now),
            list("air: ~/x\nair: ~/y\nair: ~/n/x\nair: ~/z\nall: ~/m/\n")
        );
        assert_eq!(now.no_wider(&now), now);
    }

    #[test]
    fn a_folder_for_fewer_has_nothing_in_it_for_more() {
        let mut one = list("air: ~/a/\nair, mini: ~/a/x\nall: ~/a/y\nnobody: ~/a/z\nmini: ~/b\n");
        assert_eq!(one.narrow("a/", &only(&["air"])), None);
        assert_eq!(
            one,
            list("air: ~/a/\nair: ~/a/x\nair: ~/a/y\nnobody: ~/a/z\nmini: ~/b\n")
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
            ("", "air: ~/x\n", "mini: ~/x\n", "air, mini: ~/x\n"),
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
            ("air, b: ~/x\n", "", "air: ~/x\n", "air: ~/x\n"),
            (
                "air: ~/x\n",
                "nobody: ~/x\n",
                "air, b: ~/x\n",
                "nobody: ~/x\n",
            ),
            ("air: ~/x\n", "", "air: ~/x\n", ""),
        ] {
            for (ours, theirs) in [(ours, theirs), (theirs, ours)] {
                let merged = merge(&list(was), &list(ours), &list(theirs));
                assert_eq!(merged, list(both), "{was}{ours}{theirs}");
            }
        }
    }

    #[test]
    fn no_two_machines_have_one_name() {
        let taken = ["Air".to_string(), "air-2".to_string()].into();
        assert_eq!(free_name("air", &taken), "air-3");
        assert_eq!(free_name("Mini's Mac, 2", &taken), "Mini-s-Mac--2");
        assert_eq!(free_name("all", &taken), "all-2");
        assert_eq!(free_name("\u{e9}", &taken), "machine");
    }
}
