//! `one add`, `one remove` and `one files`: files of the person's own that go with the setup, and
//! which machines have them.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::Path;

use super::diff::changed;
use super::files::{FOLDER, File, Files, NEOVIM, folded, forbidden, hides_something, visible};
use super::git::SERVER;
use super::list::{self, List, Who, free_name};
use super::part::Part;
use super::sync::{
    Alone, BASE, GIT_REPO, LEFT_ALONE, MOST_BYTES, NAME, ONLY_YOU, TOOLS, UNFINISHED, at, cant_go,
    is_in, places, write_whole,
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
        let path = self.path_in_home(Path::new(file))?;
        let path = path.trim_end_matches('/');
        let shown = visible(path);
        let cant = |why: &str| Err(io::Error::other(format!("~/{shown} can't be added: {why}")));
        if path.is_empty() || format!("{FOLDER}/").starts_with(&format!("{path}/")) {
            return cant("there is too much in it. Add the files and folders in it that you need");
        }
        if let Some(why) = forbidden(path) {
            return cant(why);
        }
        let base = self.files_at(self.git().refs()?.get(BASE))?;
        let list = self.list_here(&List::of(&base)?)?;
        let is_its = |other: &String| other == path || other.starts_with(&format!("{path}/"));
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
        let is_part = match is_folder {
            true => list.folder_of(&key).is_some() || format!("{path}/") == NEOVIM,
            false => is_shared || added.contains(path) || by_itself.contains(path),
        } && *list.who(&key) != Who::nobody();
        let is_for_all = Part::at(path).is_some() || [TOOLS, list::PATH].contains(&path);
        if is_for_all && who != Who::All {
            return cant("`one` itself needs it, so all machines have the same one");
        }
        if !is_shared && !alone.is_for_me(&key) {
            return cant("so far only this machine has it, so it has to be one of them");
        }
        if !is_link && alone.is_for_me(&key) && is_in(path, &alone.parts) {
            return cant("something else looks after it on this machine. See: one diff");
        }
        if is_part && !is_link && who == *list.who(&key) {
            let how = match who {
                Who::All => String::new(),
                Who::Only(_) => format!(". For all: one add ~/{shown} --everywhere"),
            };
            return person.say(&format!(
                "~/{shown} is part of your setup already, {}{how}\n",
                in_words(&who, alone.me.as_deref())
            ));
        }

        let mut left_out = Vec::new();
        if is_there && alone.is_for_me(&key) && (!is_part || is_link) {
            let mut inside = BTreeMap::new();
            if is_folder {
                let mut paths = BTreeSet::new();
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
        if is_link {
            self.make_plain(path)?;
        }
        if !is_folder && !is_shared && !by_itself.contains(path) {
            let mut added = added;
            added.insert(path.to_string());
            self.set_added(&added)?;
        }
        if !is_shared {
            // There is no version of it that this machine would have to get first.
            let mut left = self.list(LEFT_ALONE)?;
            left.retain(|other| !is_its(other));
            self.set_list(LEFT_ALONE, &left)?;
        }

        let is_ours = is_there && !is_folder && self.is_ours(path, &fs::read(&full)?);
        let mut said = format!(
            "~/{shown} is part of your setup now, {}",
            in_words(&who, alone.me.as_deref())
        );
        if is_folder {
            said += ". New files in it go along too, but not hidden ones";
        }
        if is_ours && !is_shared {
            said += ". It is as `one` put it there, and goes along once you change it\n";
        } else if is_shared && alone.is_for_me(&key) && self.list(LEFT_ALONE)?.iter().any(is_its) {
            said += ". To get it: one pull. To tell the others: one push\n";
        } else if is_shared {
            said += ". To tell the others: one push\n";
        } else {
            said += ". To send it: one push\n";
        }
        let is_for_fewer = match (list.who(&key), &who) {
            (Who::Only(before), Who::Only(now)) => !before.is_subset(now),
            (Who::All, Who::Only(_)) => true,
            (_, Who::All) => false,
        };
        if is_shared && is_for_fewer {
            said += "A machine that isn't among them and has it already keeps its file, which no longer \
                     changes with yours\n";
        }
        person.say(&said)
    }

    /// Has a file or a folder go with the setup no more. It stays on every machine.
    pub fn remove(&self, person: &mut dyn Person, file: &str) -> io::Result<()> {
        let _lock = self.start(person)?;
        let path = self.path_in_home(Path::new(file))?;
        let path = path.trim_end_matches('/');
        let shown = visible(path);
        let base = self.files_at(self.git().refs()?.get(BASE))?;
        let mut list = self.list_here(&List::of(&base)?)?;
        let mut added = self.added()?;
        let is_its = |other: &String| other == path || other.starts_with(&format!("{path}/"));
        let by_itself = |list: &List| -> io::Result<bool> {
            let alone = self.looked_after(&[&base], vec![list.clone()])?;
            Ok(self.by_itself(&alone)?.iter().any(is_its))
        };
        let is_shared = base
            .keys()
            .any(|other| is_its(other) && *list.who(other) != Who::nobody());
        let is_folder = list.folders().any(|folder| folder == format!("{path}/"));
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
        list.forget(path);
        added.retain(|other| !is_its(other));
        // Else it would come back by itself, or be deleted on the other machines.
        if is_shared || list.folder_of(path).is_some() || by_itself(&list)? {
            let is_file = base.contains_key(path) || self.setup.home.join(path).is_file();
            let end = if is_file { "" } else { "/" };
            list.set(&format!("{path}{end}"), Who::nobody());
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
        let base = self.files_at(refs.get(BASE))?;
        let list = self.list_here(&List::of(&base)?)?;
        let alone = self.left_alone(&[&base], vec![list.clone()])?;
        let mut here = self.here(&[&base], &alone)?.files;
        self.leave_ours(&mut here, &mut base.clone(), &Files::new());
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
            let is_out = files.iter().any(|path| *list.who(path) == Who::nobody());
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
                return Ok(match list.who(key) {
                    Who::Only(names) if !names.is_empty() => {
                        let mut names = names.clone();
                        if !self.me()?.is_some_and(|me| names.contains(&me)) {
                            names.insert(self.get_name(list)?);
                        }
                        Who::Only(names)
                    }
                    _ => Who::All,
                });
            }
        };
        let mut only = BTreeSet::new();
        for name in names.split(',').map(str::trim) {
            if folded(name) == "here" {
                only.insert(self.get_name(list)?);
                continue;
            }
            let mut known = list.names();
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

    /// The name of this machine in the list. A new one is one that no other machine has: that one
    /// would get what is only for this one. Only the server knows them all.
    fn get_name(&self, list: &List) -> io::Result<String> {
        if let Some(name) = self.me()? {
            return Ok(name);
        }
        self.git().fetch()?;
        let shared = self.files_at(self.git().refs()?.get(SERVER))?;
        let mut taken = list.names();
        taken.extend(List::of(&shared)?.names());
        let name = free_name(&self.system.name(), &taken);
        self.set_list(NAME, &[name.clone()].into())?;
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

    /// Writes the list down, or takes it away if there was never anything in it.
    fn set_files(&self, list: &List, base: &Files) -> io::Result<()> {
        let file = self.setup.home.join(list::PATH);
        if let Some(link) = self.link_in(list::PATH) {
            return Err(io::Error::other(format!(
                "~/{} is a link, so something else may look after it. Nothing was changed",
                visible(&link)
            )));
        }
        if !list.is_empty() || base.contains_key(list::PATH) {
            if self.list_here(&List::default())? == *list && file.exists() {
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
        Who::Only(names) if names.is_empty() => "taken out".to_string(),
        Who::Only(names) => {
            let names = names.iter().map(|name| {
                let is_me = me.is_some_and(|me| me == name);
                visible(name) + if is_me { " (this one)" } else { "" }
            });
            format!("only for {}", names.collect::<Vec<_>>().join(", "))
        }
    }
}
