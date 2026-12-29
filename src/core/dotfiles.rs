//! `one add`, `one remove` and `one files`: files of the person's own that go with the setup, and
//! which machines have them.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::hash::{BuildHasher, RandomState};
use std::io;
use std::iter;
use std::path::{Path, PathBuf};

use super::diff::changed;
use super::files::{FOLDER, File, Files, NEOVIM, folded, forbidden, hides_something, visible};
use super::list::{self, List, Who, is_at_or_in, own_name};
use super::part::Part;
use super::sync::{
    Alone, BASE, GIT_REPO, LEFT_ALONE, MOST_BYTES, NAME, ONLY_YOU, SAID, TOOLS, UNFINISHED, at,
    cant_go, is_in, places, write_whole,
};
use super::{Person, Syncing, chezmoi};

/// A folder with more files than this isn't one of settings, but one where a program keeps its data.
const MOST_FILES: usize = 300;

/// For which machines is it, as the person says it?
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Whom<'a> {
    /// Nothing is said: for all, if it's new. If it's only for others so far, for this one too.
    Unsaid,
    Here,
    /// Their names, with commas between them.
    Only(&'a str),
    Everyone,
}

impl Syncing<'_> {
    /// Has a file, or a folder with all in it, go with the setup from now on.
    pub fn add(&self, person: &mut dyn Person, file: &str, whom: Whom) -> io::Result<()> {
        let _lock = self.start(person)?;
        let base = self.files_at(self.git().refs()?.get(BASE))?;
        let list = self.list_here(&List::of(&base)?)?;
        let path = &self.find(file, &base, &list)?;
        let shown = visible(path);
        let cant = |why: &str| Err(io::Error::other(format!("~/{shown} can't be added: {why}")));
        if path.is_empty() || format!("{FOLDER}/").starts_with(&format!("{path}/")) {
            return cant("there is too much in it. Add the files and folders in it that you need");
        }
        if let Some(why) = forbidden(path) {
            return cant(why);
        }
        let is_its = |other: &String| is_at_or_in(other, path);
        let is_shared = base.keys().any(is_its);

        // What is there, and is it really there?
        let full = self.setup.home.join(path);
        let above = path.rsplit_once('/').map_or("", |(folder, _)| folder);
        if let Some(link) = self.link_in(above) {
            let leads = self.short(&self.leads(&link)?);
            return cant(&format!(
                "~/{} is a link, to {leads}. Add it by the place where it really is",
                visible(&link)
            ));
        }
        let is_link = full.is_symlink();
        let is_there = is_link || full.exists();
        if !is_there && !is_shared {
            return Err(io::Error::other(format!("there is no ~/{shown}")));
        }
        let real = if is_link {
            if !full.exists() {
                return cant("it's a link to something that isn't there");
            }
            self.leads(path)?
        } else {
            full.clone()
        };
        let is_folder = match is_there {
            true => real.is_dir(),
            false => !base.contains_key(path),
        };
        let key = if is_folder {
            format!("{path}/")
        } else {
            path.to_string()
        };
        // A copy of a folder comes without its repo, see `plain`.
        if is_folder && !is_link && full.join(".git").exists() {
            return cant(&format!(
                "{GIT_REPO}. Add the files that programs read, such as ~/.claude/settings.json, also \
                 if they are links into this folder"
            ));
        }

        let who = self.who(&list, &key, whom)?;
        let mut new = list.clone();
        new.set(&key, who.clone());
        if is_folder
            && whom != Whom::Unsaid
            && let Some(other) = new.narrow(&key, &who)
        {
            let whose = in_words(list.who(&other), None);
            let other = visible(&other);
            return Err(io::Error::other(format!(
                "~/{other} is {whose}, so nothing was changed. First say who has that one, such as: \
                 one add ~/{other} --only here"
            )));
        }
        let alone = self.looked_after(&[&base], vec![new.clone()])?;
        let added = self.added()?;
        let by_itself = self.by_itself(&self.looked_after(&[&base], vec![list.clone()])?)?;
        // Else the link stays, and so does what it leads to.
        let is_mine = alone.is_for_me(&key);
        let makes_plain = is_link && is_mine;
        let is_part = match is_folder {
            true => list.folder_of(&key).is_some() || format!("{path}/") == NEOVIM,
            false => is_shared || added.contains(path) || by_itself.contains(path),
        } && !list.who(&key).is_out();
        let is_for_all = Part::at(path).is_some() || [TOOLS, list::PATH].contains(&path.as_str());
        if is_for_all && who != Who::All {
            return cant("`one` itself needs it, so all machines have the same one");
        }
        if !is_shared && !is_mine {
            return cant("so far only this machine has it, so it has to be one of them");
        }
        if !is_link && is_mine && is_in(path, &alone.parts) {
            return cant("something else looks after it on this machine. See: one diff");
        }
        // What is said of a file has to be written down, even if it's what its folder has now.
        let is_said = whom == Whom::Unsaid || who == Who::All || list.says(&key);
        if is_part && !makes_plain && is_said && who == *list.who(&key) {
            let how = match who {
                Who::All => String::new(),
                _ => format!(". For all: one add ~/{shown} --everywhere"),
            };
            return person.say(&format!(
                "~/{shown} is part of your setup already, {}{how}\n",
                in_words(&who, alone.me.as_deref())
            ));
        }

        let mut left_out = Vec::new();
        if is_there && is_mine && (!is_part || is_link) {
            let mut inside = BTreeMap::new();
            if is_folder {
                let mut paths = BTreeSet::new();
                // A link is left alone, but this one is to be a plain folder.
                let mut alone = alone.clone();
                alone.parts.remove(path);
                self.look_in(&real, &key, &mut paths, &mut left_out, &alone)?;
                if paths.len() > MOST_FILES {
                    return cant(&format!(
                        "it has {} files in it, so a program may keep its data there. Add the files \
                         and folders in it that you need",
                        paths.len()
                    ));
                }
                for path in paths {
                    let from = real.join(&path[key.len()..]);
                    inside.insert(path, from);
                }
            } else {
                inside.insert(path.to_string(), real.clone());
            }
            if let Some(why) = self.copy_for_more(&list, &new, &inside)? {
                return cant(&format!("{why}. First say who has that one"));
            }
            self.may_go(person, &shown, &inside)?;
            if chezmoi::has(&full, self.system) {
                return cant("your own chezmoi looks after it already");
            }
            if is_link {
                // One that leads to a key, by another name.
                let leads = real.strip_prefix(self.setup.home.canonicalize()?).ok();
                let leads = leads.and_then(Path::to_str);
                if let Some(why) = leads.and_then(forbidden) {
                    return cant(&format!("it leads to {}: {why}", self.short(&real)));
                }
                let kind = if is_folder { "folder" } else { "file" };
                let question = format!(
                    "~/{shown} is a link to {}. Only a plain {kind} can go along.\nWhat it leads to \
                     stays as it is, but isn't used from here any more. Put a copy in the place of \
                     the link?",
                    self.short(&real)
                );
                if !person.ask(&question)? {
                    return person.say("nothing was changed\n");
                }
            }
        }
        person.say(&left_out.concat())?;

        // First for whom it is, so that it's never on its way to all machines meanwhile.
        self.set_files(&new, &base)?;
        if makes_plain {
            self.make_plain(path)?;
        }
        if !is_folder && !is_shared && !by_itself.contains(path) {
            let mut added = added;
            added.insert(path.clone());
            self.set_added(&added)?;
        }
        if !is_shared {
            // There is no version of it that this machine would have to get first.
            let mut left = self.list(LEFT_ALONE)?;
            left.retain(|other| !is_its(other));
            self.set_list(LEFT_ALONE, &left)?;
        }

        let is_ours = is_there && is_mine && !is_folder && self.is_ours(path, &fs::read(&full)?);
        let mut said = format!(
            "~/{shown} is part of your setup now, {}",
            in_words(&who, alone.me.as_deref())
        );
        if is_folder {
            said += ". New files in it go along too, but not hidden ones";
        }
        if is_ours && !is_shared {
            said += ". It is as `one` put it there, and goes along once you change it\n";
        } else if is_shared && is_mine && self.list(LEFT_ALONE)?.iter().any(is_its) {
            said += ". To get it: one pull. To tell the others: one push\n";
        } else if is_shared {
            said += ". To tell the others: one push\n";
        } else {
            said += ". To send it: one push\n";
        }
        let is_for_fewer = match (list.who(&key), who.limit()) {
            (Who::Only(before), Some(now)) => !before.is_subset(now),
            (Who::All, Some(_)) => true,
            _ => false,
        };
        if is_shared && is_for_fewer {
            said += "A machine that isn't among them and has it already keeps its file, which no longer \
                     changes with yours\n";
        }
        for (other, whose) in new.others_in(&key) {
            let (other, whose) = (visible(other), in_words(whose, alone.me.as_deref()));
            said +=
                &format!("~/{other} is {whose}, as before. To change that: one add ~/{other}\n");
        }
        person.say(&said)
    }

    /// Has a file or a folder go with the setup no more. It stays on every machine.
    pub fn remove(&self, person: &mut dyn Person, file: &str) -> io::Result<()> {
        let _lock = self.start(person)?;
        let base = self.files_at(self.git().refs()?.get(BASE))?;
        let mut list = self.list_here(&List::of(&base)?)?;
        let path = &self.find(file, &base, &list)?;
        let shown = visible(path);
        let mut added = self.added()?;
        let is_its = |other: &String| is_at_or_in(other, path);
        let by_itself = |list: &List| -> io::Result<bool> {
            let alone = self.looked_after(&[&base], vec![list.clone()])?;
            Ok(self.by_itself(&alone)?.iter().any(is_its))
        };
        let is_shared = base
            .keys()
            .any(|other| is_its(other) && !list.who(other).is_out());
        let is_folder = list.folders().any(|folder| is_at_or_in(folder, path));
        let is_part = is_shared || is_folder || added.iter().any(is_its) || by_itself(&list)?;
        if format!("{path}/").starts_with(FOLDER) || FOLDER.starts_with(&format!("{path}/")) {
            return Err(io::Error::other(format!(
                "~/{shown} can't be taken out: all in ~/{FOLDER} goes along. Move the file to another \
                 place, or delete it"
            )));
        }
        if !is_part {
            return Err(io::Error::other(format!(
                "~/{shown} isn't part of your setup. To see what is: one files"
            )));
        }
        added.retain(|other| !is_its(other));
        let mut without = list.clone();
        without.forget(path);
        // Else it would come back by itself, or be deleted on the other machines. And what isn't for
        // all must not be for all once it's added again.
        if is_shared
            || list.limits(path)
            || without.folder_of(path).is_some()
            || by_itself(&without)?
        {
            let is_file = base.contains_key(path) || self.setup.home.join(path).is_file();
            list.take_out(&if is_file {
                path.clone()
            } else {
                format!("{path}/")
            });
        } else {
            list = without;
        }
        self.set_files(&list, &base)?;
        self.set_added(&added)?;
        person.say(&format!(
            "~/{shown} isn't part of your setup any more. It stays where it is{}\n",
            if is_shared {
                ", on your other machines too. To tell them: one push\n\
                 Its older versions stay in the history of your private repo"
            } else {
                ""
            }
        ))
    }

    /// Says what is part of the setup, and which machines have it.
    pub fn files(&self, person: &mut dyn Person) -> io::Result<()> {
        self.has_repo()?;
        let refs = self.git().refs()?;
        if refs.contains_key(UNFINISHED) {
            return Err(io::Error::other(
                "the last command was stopped halfway. To finish it: one pull",
            ));
        }
        let mut base = self.files_at(refs.get(BASE))?;
        let list = self.list_here(&List::of(&base)?)?;
        let alone = self.left_alone(&[&base], vec![list.clone()])?;
        let mut here = self.here(&[&base], &alone)?.files;
        self.leave_ours(&mut here, &mut base.clone(), &Files::new());
        // What is here and only for others is somebody's own, and it doesn't go along: that has to be
        // seen somewhere.
        for path in list.paths().filter(|path| !path.ends_with('/')) {
            let is_apart = matches!(list.who(path), Who::Only(_)) && !alone.is_for_me(path);
            if is_apart && self.setup.home.join(path).is_file() && !base.contains_key(path) {
                base.insert(path.to_string(), File::default());
                here.insert(path.to_string(), File::default());
            }
        }
        let rows = self.rows(&base, &here, &list, &alone);
        if rows.is_empty() {
            return person.say(
                "nothing of yours is in your setup yet. To have a file go along: one add <file>\n",
            );
        }
        let width = rows.iter().map(|(path, _)| path.chars().count()).max();
        let width = width.unwrap_or_default().min(50);
        for (path, about) in rows {
            person.say(&format!("{path:<width$}  {about}\n"))?;
        }
        Ok(())
    }

    /// One for each file, and one for all in a folder that goes along with what is in it.
    fn rows(
        &self,
        base: &Files,
        here: &Files,
        list: &List,
        alone: &Alone,
    ) -> Vec<(String, String)> {
        let changes: BTreeSet<String> = changed(base, here).into_iter().collect();
        let mut groups: BTreeMap<(String, String), Vec<&String>> = BTreeMap::new();
        for folder in list.folders() {
            let who = in_words(list.who(folder), alone.me.as_deref());
            groups.insert((folder.to_string(), who), Vec::new());
        }
        let all: BTreeSet<&String> = base.keys().chain(here.keys()).collect();
        for path in all {
            let folder = Some(NEOVIM).filter(|folder| path.starts_with(folder));
            let place = list.folder_of(path).or(folder).unwrap_or(path);
            let who = list.who(path);
            // One in a folder that other machines have than the folder has a row of its own.
            let place = if place == path || who == list.who(place) {
                place
            } else {
                path
            };
            let who = in_words(who, alone.me.as_deref());
            let group = groups.entry((place.to_string(), who)).or_default();
            group.push(path);
        }
        let rows = groups.into_iter().map(|((place, who), files)| {
            let mut about = vec![who];
            if place.ends_with('/') {
                let s = if files.len() == 1 { "" } else { "s" };
                about.push(format!("{} file{s}", files.len()));
            }
            let is_out = files.iter().any(|path| list.who(path).is_out());
            let is_mine = |path: &&&String| !is_in(path, &alone.parts) || !alone.is_for_me(path);
            if is_out || files.iter().any(|path| changes.contains(*path)) {
                about.push("not sent yet".to_string());
            } else if !files.iter().all(|path| is_mine(&path)) {
                about.push("left alone here: one diff says why".to_string());
            }
            (format!("~/{}", visible(&place)), about.join(", "))
        });
        rows.collect()
    }

    /// For whom it's to be. `key` ends with `/` for a folder.
    fn who(&self, list: &List, key: &str, whom: Whom) -> io::Result<Who> {
        let names = match whom {
            Whom::Everyone => return Ok(Who::All),
            Whom::Here => "here",
            Whom::Only(names) => names,
            Whom::Unsaid => {
                // What was taken out comes back for no more machines than it was for.
                let Some(names) = list.who(key).limit() else {
                    return Ok(Who::All);
                };
                let mut names = names.clone();
                names.insert(self.get_name(list)?);
                return Ok(Who::Only(names));
            }
        };
        let mut only = BTreeSet::new();
        for name in names.split(',').map(str::trim) {
            if folded(name) == "here" {
                only.insert(self.get_name(list)?);
                continue;
            }
            let mut known = list.machines();
            known.extend(self.me()?);
            let same = known.iter().find(|known| folded(known) == folded(name));
            let Some(same) = same else {
                return Err(io::Error::other(format!(
                    "there is no machine {:?} in your setup, so nothing was changed. {}A machine gets \
                     its name there with its first file: one add <file> --only here",
                    visible(name),
                    match known.is_empty() {
                        true => String::new(),
                        false => format!(
                            "There is: {}. ",
                            known
                                .iter()
                                .map(|name| visible(name))
                                .collect::<Vec<_>>()
                                .join(", ")
                        ),
                    }
                )));
            };
            only.insert(same.clone());
        }
        Ok(Who::Only(only))
    }

    /// The place of a file as the setup has it, or else as it's on the disk. On a Mac, names that
    /// differ in capitals, or in how an accent is written, find the same file. So whichever of them
    /// the person types, it has to be about that one.
    fn find(&self, file: &str, base: &Files, list: &List) -> io::Result<String> {
        let path = self.path_in_home(Path::new(file))?;
        let added = self.added()?;
        let known = base.keys().chain(&added).map(String::as_str);
        let known: Vec<&str> = known.chain(list.paths()).collect();
        let mut found = String::new();
        for name in path.split('/').filter(|name| !name.is_empty()) {
            let there = self.on_disk(&found, name)?;
            let names = known.iter().filter_map(|path| path.strip_prefix(&found));
            let names: BTreeSet<&str> = names.filter_map(|rest| rest.split('/').next()).collect();
            let mut same = None;
            for other in names.iter().filter(|other| !other.is_empty()) {
                let is_it = match (&there, self.on_disk(&found, other)?) {
                    (Some(there), Some(other)) => *there == other,
                    _ => folded(other) == folded(name),
                };
                if is_it && (same.is_none() || *other == name) {
                    same = Some(other.to_string());
                }
            }
            found += &same.or(there).unwrap_or(name.to_string());
            found.push('/');
        }
        Ok(found.trim_end_matches('/').to_string())
    }

    /// This place as the disk has it, if there is something.
    pub(super) fn spelled(&self, path: &str) -> io::Result<Option<String>> {
        let mut found = String::new();
        for name in path.split('/').filter(|name| !name.is_empty()) {
            let Some(name) = self.on_disk(&found, name)? else {
                return Ok(None);
            };
            found += &format!("{name}/");
        }
        Ok(Some(found.trim_end_matches('/').to_string()))
    }

    /// What the disk calls what this name finds in a folder, if there is something.
    fn on_disk(&self, folder: &str, name: &str) -> io::Result<Option<String>> {
        let folder = self.setup.home.join(folder);
        let full = folder.join(name);
        if full.symlink_metadata().is_err() {
            return Ok(None);
        }
        let real = if full.is_symlink() {
            let mut same = None;
            for entry in fs::read_dir(&folder).map_err(|error| at(&folder, error))? {
                let entry = entry.map_err(|error| at(&folder, error))?.file_name();
                let entry = entry.to_string_lossy();
                if entry == name || same.is_none() && folded(&entry) == folded(name) {
                    same = Some(entry.to_string());
                }
            }
            same
        } else {
            let real = full.canonicalize().map_err(|error| at(&full, error))?;
            real.file_name()
                .map(|name| name.to_string_lossy().to_string())
        };
        Ok(Some(real.unwrap_or(name.to_string())))
    }

    /// The name of this machine in the lists, once it has one: `one add` gives it. None if it's that
    /// of another one: a new Mac can get the whole home folder of an old one.
    pub(super) fn me(&self) -> io::Result<Option<String>> {
        let named = self.named()?;
        Ok(named.and_then(|(name, whose)| (whose == self.whose()).then_some(name)))
    }

    /// The name that is here, and whose it is.
    fn named(&self) -> io::Result<Option<(String, String)>> {
        let file = self.setup.state.join(NAME);
        match fs::read_to_string(&file) {
            Ok(text) => Ok(text
                .trim_end_matches('\n')
                .split_once('\n')
                .map(|(name, whose)| (name.to_string(), whose.to_string()))),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(at(&file, error)),
        }
    }

    /// Two people, or two homes, on one Mac are two machines as well.
    fn whose(&self) -> String {
        format!("{}\n{}", self.system.id(), self.setup.home.display())
    }

    /// Takes a name away that is another machine's, and says so.
    pub(super) fn forget_other_name(&self, person: &mut dyn Person) -> io::Result<()> {
        let Some((name, whose)) = self.named()? else {
            return Ok(());
        };
        // If the system can't say it now, it may the next time.
        if self.system.id().is_empty() || whose == self.whose() {
            return Ok(());
        }
        person.say(&format!(
            "This home folder was another machine's, {}. What is only for that one isn't for this \
             one. To have a file of it here too: one add <file>\n",
            visible(&name)
        ))?;
        let file = self.setup.state.join(NAME);
        fs::remove_file(&file).map_err(|error| at(&file, error))
    }

    /// The name of this machine, or a new one that no other machine has or will have: that one would
    /// get what is only for this one.
    fn get_name(&self, list: &List) -> io::Result<String> {
        if let Some(name) = self.me()? {
            return Ok(name);
        }
        if self.system.id().is_empty() {
            return Err(io::Error::other(
                "`one` can't tell this machine from others, so nothing was changed",
            ));
        }
        let taken = list.machines();
        // Each of these starts from other random numbers of the system.
        let names = iter::repeat_with(|| RandomState::new().hash_one(0));
        let mut names = names.map(|random| own_name(&self.system.name(), random));
        let name = names.find(|name| !taken.contains(name));
        let name = name.expect("there is always another one");
        let file = self.setup.state.join(NAME);
        let text = format!("{name}\n{}\n", self.whose());
        write_whole(&file, &self.setup.state, text.as_bytes())?;
        Ok(name)
    }

    /// Fails if one of these files can't be part of a setup. By their places, with where they are.
    fn may_go(
        &self,
        person: &mut dyn Person,
        shown: &str,
        files: &BTreeMap<String, std::path::PathBuf>,
    ) -> io::Result<()> {
        let mut keys = Vec::new();
        for (path, from) in files {
            let about = fs::metadata(from).map_err(|error| at(from, error))?;
            if !about.is_file() {
                return Err(io::Error::other(format!(
                    "~/{} can't be added: it's no plain file",
                    visible(path)
                )));
            }
            if about.len() > MOST_BYTES {
                return Err(io::Error::other(format!(
                    "~/{} can't be added: it's too large, {} bytes",
                    visible(path),
                    about.len()
                )));
            }
            let content = fs::read(from).map_err(|error| at(from, error))?;
            let access = self.system.access(from).map_err(|error| at(from, error))?;
            let file = File {
                content,
                executable: access.executable,
                ..File::default()
            };
            if let Some(why) = hides_something(path, &file) {
                return Err(io::Error::other(cant_go(path, &why)));
            }
            keys.extend(self.find_keys(path, None, &file)?);
        }
        if self.are_no_keys(person, &keys)? {
            return Ok(());
        }
        Err(io::Error::other(format!(
            "~/{shown} can't be added, as it would leave this machine with what is in it:\n{}\
             Move that to a file that you don't add. {ONLY_YOU}: one add, in a terminal",
            places(&keys)
        )))
    }

    /// A copy of what is only for some is as much theirs. `inside` is what would be copied: where to,
    /// and where from. Says why not, if `new` has it for more machines than `list` has the file.
    fn copy_for_more(
        &self,
        list: &List,
        new: &List,
        inside: &BTreeMap<String, PathBuf>,
    ) -> io::Result<Option<String>> {
        let home = self.setup.home.canonicalize()?;
        for (path, from) in inside {
            let from = from.canonicalize().map_err(|error| at(from, error))?;
            let from = from.strip_prefix(&home).ok().and_then(Path::to_str);
            let Some(from) = from.filter(|from| from != path) else {
                continue;
            };
            let Some(limit) = list.who(from).limit() else {
                continue;
            };
            let who = new.who(path).limit();
            if who.is_none_or(|who| !who.is_subset(limit)) {
                return Ok(Some(format!(
                    "~/{} is {}, and a copy of it would be for others too",
                    visible(from),
                    in_words(list.who(from), self.me()?.as_deref())
                )));
            }
        }
        Ok(None)
    }

    /// Why a link in the setup can't become a plain copy, if it leads to what is only for some.
    pub(super) fn keeps_link(&self, path: &str) -> io::Result<Option<String>> {
        let base = self.files_at(self.git().refs()?.get(BASE))?;
        let list = self.list_here(&List::of(&base)?)?;
        let real = self.leads(path)?;
        let mut inside = BTreeMap::new();
        if real.is_dir() {
            let mut alone = self.looked_after(&[&base], vec![list.clone()])?;
            alone.parts.remove(path);
            let mut paths = BTreeSet::new();
            self.look_in(
                &real,
                &format!("{path}/"),
                &mut paths,
                &mut Vec::new(),
                &alone,
            )?;
            for file in paths {
                let from = real.join(&file[path.len() + 1..]);
                inside.insert(file, from);
            }
        } else {
            inside.insert(path.to_string(), real);
        }
        self.copy_for_more(&list, &list, &inside)
    }

    /// Keeps a copy of the list, in case someone deletes it: see `list_here`.
    pub(super) fn set_said(&self, list: &List) -> io::Result<()> {
        let said = self.setup.state.join(SAID);
        if list.is_empty() && !said.exists() {
            return Ok(());
        }
        write_whole(&said, &self.setup.state, &list.file().content)
    }

    /// Writes the list down, or takes it away if there was never anything in it.
    fn set_files(&self, list: &List, base: &Files) -> io::Result<()> {
        let file = self.setup.home.join(list::PATH);
        if let Some(link) = self.link_in(list::PATH) {
            return Err(io::Error::other(format!(
                "~/{} is a link, so something else may look after it. Nothing was changed",
                visible(&link)
            )));
        }
        self.set_said(list)?;
        if !list.is_empty() || base.contains_key(list::PATH) {
            // It may have the person's own notes in it.
            let live = self.live(list::PATH, None)?;
            if let Some(live) = live.map(|live| List::read(&live)).transpose()?
                && live == *list
            {
                return Ok(());
            }
            return write_whole(&file, &self.setup.state, &list.file().content);
        }
        match fs::remove_file(&file) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(at(&file, error)),
            _ => Ok(()),
        }
    }
}

fn in_words(who: &Who, me: Option<&str>) -> String {
    match who {
        Who::All => "for all machines".to_string(),
        Who::Out(_) => "taken out".to_string(),
        Who::Only(names) => {
            let names = names.iter().map(|name| {
                let is_me = me.is_some_and(|me| me == name);
                visible(name) + if is_me { " (this one)" } else { "" }
            });
            format!("only for {}", names.collect::<Vec<_>>().join(", "))
        }
    }
}
