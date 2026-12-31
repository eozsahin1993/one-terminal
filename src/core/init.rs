//! `one init`: sets this machine up, and ties it to the person's setup repo if they name one.
//!
//! It finds out all that there is to do, shows it, asks, and then does it in an order that can be
//! stopped anywhere: each step looks for itself if it's still to do. Until the yes, the setup repo
//! is in a folder beside its place, so that a no leaves nothing behind.

use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

use super::defaults::{self, STARTS, Start};
use super::files::{FOLDER, Files, NEOVIM, visible};
use super::first_version::{self, First};
use super::git::{Git, Public, SERVER};
use super::look::switch;
use super::part::{APPLES, Choice, EDITOR, PARTS, Part, SHARED, TERMINAL, THEME};
use super::plain;
use super::setup::{HEEL, HEEL_NEEDS, entries};
use super::sync::{Answer, BASE, Incoming, Missing, Person, Syncing, Yes, at, write_whole};
use super::zshrc::{self, Zshrc};
use super::{App, Editor, Need, Setup};

/// How often to try to delete a folder that something writes in, and how long to wait in between.
const TRIES: usize = 10;
const PAUSE: Duration = Duration::from_millis(50);

/// Everyone's setup repo has this name on GitHub.
const NAME: &str = "one-terminal-live";

/// GitHub's form for it, filled in.
const FORM: &str = "https://github.com/new?name=one-terminal-live&visibility=private";

const HEELS_CODE: &str = "https://github.com/eozsahin1993/herdr-heel";
/// Where its own installer puts it, so `heel uninstall` takes it away from there.
const HEELS_FOLDER: &str = ".local/share/heel";
/// Where `one` put it when it was co-herdr. One that is there stays there.
const HEELS_FOLDER_BEFORE: &str = "co-herdr";

const SKILL_LINK: &str = ".claude/skills/one";

/// In the state folder: what `one init` did, and how to undo it.
pub(super) const UNDO: &str = "undo";
const NEOVIMS: &str = ".config/nvim/init.lua";
/// What Neovim makes with that file, by itself: its plugins, above all.
const NEOVIMS_OWN: [&str; 4] = [
    ".local/share/nvim",
    ".local/state/nvim",
    ".cache/nvim",
    ".config/nvim/lazy-lock.json",
];
pub(super) const COLORS: &str = "## Colors";
pub(super) const NEW_FILES: &str = "## New files, with what you have added since";
const SHARED_FILES: &str = "## Files from your shared setup. Delete the new ones, and put the copies back: of each file the first, which is the oldest";

/// In the state folder while something is under way that may fail or be stopped, and that can't be
/// told from what is there.
const INSTALLER_BEGUN: &str = "installer-begun";
const THEME_BEGUN: &str = "theme-begun";
const CO_HERDR_BEGUN: &str = "co-herdr-begun";
/// The same, with the tools that aren't in `UNDO` yet.
pub(super) const TOOLS_BEGUN: &str = "tools-begun";

/// Where this machine stands with the setup repo.
enum Repo {
    /// None, and none was named.
    None,
    /// It has a version of the setup already: news are for `one pull`.
    Synced,
    /// The repo is empty.
    Empty(Public),
    /// It has the first version of one-terminal, which this one replaces.
    First(Public),
    /// This is in it, and isn't here yet.
    Setup(Box<Incoming>, Public),
}

/// What is to do.
struct Plan {
    /// The first version of one-terminal is here, and this one takes its place.
    first: Option<First>,
    missing: Missing,
    /// Missing too, but can't be installed: the person said no to what that needs.
    later: Vec<String>,
    /// Those that aren't here yet, and only come once they're used.
    extras: Vec<String>,
    ours: bool,
    starts: Vec<&'static Start>,
    /// Ours still, but as an older version had them.
    outdated: Vec<&'static str>,
    /// What stays as it is.
    theirs: Vec<String>,
    /// The theme to put into the apps, and if it's this machine's own.
    theme: Option<(String, bool)>,
    zshrc: Zshrc,
    /// What the person has said yes to besides.
    co_herdr: bool,
    skill: bool,
}

impl Syncing<'_> {
    /// `place` is a GitHub name or a git address.
    pub fn init(&self, person: &mut dyn Person, place: Option<&str>, ssh: bool) -> io::Result<()> {
        let address = place.map(|place| address(place, ssh)).transpose()?;
        let zshrc = zshrc_file(&self.setup.home);
        first_version::check_back(self.setup)?;
        if self.first_version(&zshrc)?.is_some() && address.is_some() {
            return Err(io::Error::other(
                "this machine still has the first version of one-terminal. Nothing was changed.\n\
                 To replace it, on each of your machines: one init\n\
                 Only once all of them have this version, on each: the same command again",
            ));
        }
        if address.is_some() && !self.setup.is_shared() {
            self.check_folder()?;
        }
        let lock = self.lock()?;
        let got = self.get_basics(person)?;
        let done = self.with_basics(person, address, &zshrc, got, lock);
        // Each of them only knows of itself.
        done.map_err(|error| {
            let text = error.to_string();
            if !got || error.kind() != ErrorKind::Other {
                return error;
            }
            let text = text.replace("Nothing was changed", "Nothing else was changed");
            io::Error::other(text.replace("nothing was changed", "nothing else was changed"))
        })
    }

    /// Where something else looks after all of `~/.config/one`, there is nothing to sync.
    fn check_folder(&self) -> io::Result<()> {
        let Some(link) = self.link_to(FOLDER.trim_end_matches('/')) else {
            return Ok(());
        };
        Err(io::Error::other(format!(
            "~/{link} is a link to {}, so something else looks after it, and `one` can't sync what is \
             in it. Nothing was changed.\n\
             Either make it a plain folder, which may have links in it: with stow, that is \
             --no-folding. Then the same again.\n\
             Or do without your shared setup, and `one` puts its files through that link: one init",
            self.short(&self.leads(&link)?)
        )))
    }

    fn with_basics(
        &self,
        person: &mut dyn Person,
        mut address: Option<String>,
        zshrc: &Path,
        got: bool,
        lock: fs::File,
    ) -> io::Result<()> {
        // What a setup has that they are to join later isn't known yet, so nothing is picked for it.
        let mut picks = true;
        if address.is_some()
            && !self.setup.is_shared()
            && let Some(what) = self.cant_share()
        {
            person.say(&format!(
                "Your setup repo has to wait, as {what} isn't here. All else can be done now. Once you \
                 have {what}: the same `one init` again\n\n"
            ))?;
            address = None;
            picks = false;
        }

        let new = self.setup.repo.with_extension("new");
        remove(&new)?;
        let connects = !self.setup.is_shared();
        if let (Some(address), true) = (&address, connects) {
            Git::new(&new).connect(address)?;
        } else if !connects {
            self.mend(person)?;
            let now = self.git().origin()?;
            if address.as_ref().is_some_and(|address| !same(address, &now)) {
                return Err(io::Error::other(format!(
                    "this machine syncs with {} already. Nothing was changed.\n\
                     To take another repo, first move this folder away: {}",
                    visible(&now),
                    self.setup.repo.display()
                )));
            }
        }
        let done = self.plan_and_do(
            person,
            &new,
            connects && address.is_some(),
            zshrc,
            got,
            picks,
        );
        remove(&new)?;
        let sends = done?;
        // `push` takes the lock itself.
        drop(lock);
        if let Some(about_repo) = sends {
            person.say(about_repo)?;
            self.push(person, Yes::Ask)?;
            if !self.git().refs()?.contains_key(BASE) {
                person.say("To send it later: one push\n")?;
            }
        }
        Ok(())
    }

    /// If the setup of this machine is the first one, and is to be sent: what to say before that.
    fn plan_and_do(
        &self,
        person: &mut dyn Person,
        new: &Path,
        connects: bool,
        zshrc: &Path,
        got: bool,
        picks: bool,
    ) -> io::Result<Option<&'static str>> {
        let setup = Setup {
            repo: if connects { new } else { &self.setup.repo }.to_path_buf(),
            home: self.setup.home.clone(),
            folder: self.setup.folder.clone(),
            state: self.setup.state.clone(),
        };
        let there = Syncing {
            setup: &setup,
            ..*self
        };
        let mut repo = there.look_at_repo(person)?;
        if matches!(repo, Repo::First(_))
            && !person.ask(
                "Your setup repo holds the first version of one-terminal. `one` takes its files out and \
                 puts your setup there. Its history stays.\n\
                 A machine that still has the first version breaks at its next `one pull` then. Do all \
                 your machines have this version by now?",
            )?
        {
            person.say("nothing was changed. On each of the others first: one init\n")?;
            return Ok(None);
        }
        let mut plan = self.plan(&repo, zshrc, picks)?;
        let (shown, public) = match &repo {
            Repo::Setup(found, public) => (there.shown(found)?, *public),
            Repo::Empty(public) | Repo::First(public) => (String::new(), *public),
            _ => (String::new(), Public::No),
        };
        if !shown.is_empty() {
            person.say(&format!("From your shared setup:\n\n{shown}"))?;
        }
        let list = self.steps(&plan, zshrc);
        let nothing = shown.is_empty() && plan.is_done() && !connects;
        if nothing {
            person.say(&format!("this machine is set up already\n{list}"))?;
        } else {
            person.say(&format!("What `one init` does here:\n\n{list}\n"))?;
            if connects {
                person.say(&format!(
                    "This machine will sync with {}. It only sends what you say yes to.\n",
                    visible(&there.git().origin()?)
                ))?;
            }
            if public == Public::CantTell {
                person.say("`one` can't find out if others can read that repo.\n")?;
            }
            if matches!(repo, Repo::None) {
                person.say("Nothing leaves this machine.\n")?;
            }
            let question = if shown.is_empty() {
                "Do all this?"
            } else {
                "Your shared setup can hold commands that will run. Do all this?"
            };
            let answer = if let Some(app) = plan.new_terminal(self.apps).map(App::name) {
                person.ask_or(&format!(
                    "{question} Or a: all but {app}, to stay with {APPLES}"
                ))?
            } else if person.ask(question)? {
                Answer::Yes
            } else {
                Answer::No
            };
            if answer == Answer::Other {
                plan = self.plan(&repo, zshrc, false)?;
            }
            if answer == Answer::No {
                person.say(if got {
                    "nothing else was changed\n"
                } else {
                    "nothing was changed\n"
                })?;
                return Ok(None);
            }
        }
        // All questions come first, so that nobody has to wait for the next one.
        if plan.missing.co_herdr {
            plan.co_herdr = person.ask(&self.about_co_herdr())?;
            if plan.co_herdr && self.can_get_heels_need() {
                plan.missing.tools.push(HEEL_NEEDS.to_string());
            }
        }
        if self.can_link_skill() {
            plan.skill = person.ask(&format!(
                "Claude Code is here. Link the skill that tells it how to use `one`, to ~/{SKILL_LINK}?"
            ))?;
        }
        let mut links = self.links()?;
        if let Some(first) = &plan.first {
            links.retain(|path| !first.has_link(path));
        }
        if self.setup.is_shared() {
            for path in std::mem::take(&mut links) {
                match self.keeps_link(&path)? {
                    Some(why) => person.say(&format!("\n~/{path} stays a link: {why}\n"))?,
                    None => links.push(path),
                }
            }
        }
        if !links.is_empty() && person.ask(&self.about_links(&links)?)? {
            for path in &links {
                if let Err(error) = self.make_plain(path) {
                    person.say(&format!("{error}\n~/{path} stays a link\n"))?;
                }
            }
            self.forget_left_alone()?;
            // More of the shared setup comes in now than was shown.
            if let Repo::Setup(found, public) = &repo {
                let refs = there.git().refs()?;
                let server = refs.get(SERVER).ok_or(ErrorKind::NotFound)?;
                let now = there.compare(person, Yes::Ask, &refs, server)?;
                if !now.is_like(found, &[]) {
                    person.say(&format!(
                        "\nWith plain files there, this is all that comes from your shared setup:\n\n{}",
                        there.shown(&now)?
                    ))?;
                    if !person.ask("Take it over?")? {
                        person.say("The links are plain files now. Nothing else was changed\n")?;
                        return Ok(None);
                    }
                    repo = Repo::Setup(Box::new(now), *public);
                }
            } else if matches!(repo, Repo::Synced) {
                person.say("To get what the other machines have for them: one pull\n")?;
            }
        }
        person.say("\n")?;
        let done = self.carry_out(person, plan, repo, connects.then_some(new), zshrc)?;
        self.finish_with(person, zshrc, &done)
    }

    /// What all the rest needs, on a new machine: asks whether to get it. True if it got something.
    fn get_basics(&self, person: &mut dyn Person) -> io::Result<bool> {
        let system = self.system;
        let own = entries(&fs::read_to_string(self.setup.folder.join("tools")).unwrap_or_default());
        let misses = !self.missing(own, None)?.tools.is_empty();
        let mut got = false;
        // Of a run that was stopped while it was at it.
        self.note_installer()?;
        if system.no_installer().is_some() && (misses || system.no_git().is_some()) {
            let done = self.get(person, Need::Installer);
            self.note_installer()?;
            got |= done?;
        }
        // It may have come with that.
        if system.no_git().is_some() && self.get(person, Need::Git)? {
            got = true;
            while system.no_git().is_some()
                && person
                    .ask("Say yes once that is done, or no to go on without git. Is it done?")?
            {
            }
        }
        match system.no_git() {
            Some(how) if self.setup.is_shared() => Err(io::Error::other(how)),
            _ => Ok(got),
        }
    }

    /// If we ran the installer of what installs the tools: only once that is there.
    fn note_installer(&self) -> io::Result<()> {
        if self.setup.state.join(INSTALLER_BEGUN).exists() {
            if self.system.no_installer().is_none() {
                self.undo("## What installs the tools", self.system.undo_installer())?;
            }
            self.end(INSTALLER_BEGUN)?;
        }
        Ok(())
    }

    fn get(&self, person: &mut dyn Person, need: Need) -> io::Result<bool> {
        let question = match self.system.offer(need) {
            Ok(question) => question,
            Err(why) if why.kind() == ErrorKind::Unsupported => {
                person.say(&format!("{why}\n\n"))?;
                return Ok(false);
            }
            Err(error) => return Err(error),
        };
        if !person.ask(&question)? {
            person.say("\n")?;
            return Ok(false);
        }
        if need == Need::Installer {
            self.begin(INSTALLER_BEGUN, "")?;
        }
        self.system.get(need)?;
        person.say("\n")?;
        Ok(true)
    }

    /// What is missing for a shared setup, and can't be installed.
    fn cant_share(&self) -> Option<&'static str> {
        if self.system.no_git().is_some() {
            Some("git")
        } else if self.system.no_installer().is_some() && !self.system.has("chezmoi") {
            Some("chezmoi")
        } else {
            None
        }
    }

    fn look_at_repo(&self, person: &mut dyn Person) -> io::Result<Repo> {
        if !self.setup.is_shared() {
            return Ok(Repo::None);
        }
        let git = self.git();
        if git.refs()?.contains_key(BASE) {
            return Ok(Repo::Synced);
        }
        self.check_folder()?;
        let mut public = Public::No;
        for address in git.addresses()? {
            match git.is_public(&address, self.system)? {
                Public::Yes => {
                    return Err(io::Error::other(
                        "this repo is public: everyone can read it. Nothing was changed.\n\
                         Make it private where it is kept, then again: one init",
                    ));
                }
                Public::CantTell => public = Public::CantTell,
                Public::No => {}
            }
        }
        let origin = git.origin()?;
        if !git.fetched()? {
            return Err(io::Error::other(no_repo(&origin)));
        }
        // A push may have arrived without a word about it.
        let refs = self.settle(person)?;
        if refs.contains_key(BASE) {
            return Ok(Repo::Synced);
        }
        let not_ours = |why: &str| {
            Err(io::Error::other(format!(
                "{} {why}. Nothing was changed.\n\
                 `one` takes a repo that is still empty, also without a README, or one that it has \
                 sent a setup to",
                visible(&origin)
            )))
        };
        let Some(server) = refs.get(SERVER) else {
            if refs.keys().any(|name| name.starts_with("refs/remotes/")) {
                return not_ours(
                    "has something in it, but no branch \"main\", so it isn't a setup",
                );
            }
            return Ok(Repo::Empty(public));
        };
        if git.has_first_version(server)? {
            return Ok(Repo::First(public));
        }
        // First: names that `one` doesn't know may only mean that it's another kind of repo.
        if !git.has_folder(server, "dot_config/one")? {
            return not_ours("isn't a setup");
        }
        let found = self.compare(person, Yes::Ask, &refs, server)?;
        Ok(Repo::Setup(Box::new(found), public))
    }

    /// `picks`: may it pick a terminal app for them? It only does on a new machine, where nothing is
    /// chosen yet, here or in a shared setup. All others stay with what they have.
    fn plan(&self, repo: &Repo, zshrc: &Path, picks: bool) -> io::Result<Plan> {
        let setup = self.setup;
        let first = self.first_version(zshrc)?;
        let picks = picks
            && first.is_none()
            && matches!(repo, Repo::None | Repo::Empty(_))
            && setup.choice(&THEME)?.now().is_none()
            && setup.choice(&TERMINAL)?.now().is_none();
        let section = zshrc::look(zshrc, &setup.home, self.system)?;
        if let (Some(_), Zshrc::Leave(why)) = (&first, &section) {
            return Err(io::Error::other(format!(
                "{} loads the first version of one-terminal, and `one` can't change that file: {why}. \
                 Nothing was changed",
                self.short(zshrc)
            )));
        }
        let (own, comes): (Vec<String>, _) = match repo {
            Repo::Setup(found, _) => (found.tools(), Some(found.files())),
            _ => {
                let tools = fs::read_to_string(setup.folder.join("tools"));
                let mut tools = entries(&tools.unwrap_or_default());
                tools.extend(first.iter().flat_map(First::tools));
                (tools, None)
            }
        };
        let mut at_once = own.clone();
        let mut missing = self.missing(own, comes.as_ref())?;
        at_once.extend(missing.tools.iter().cloned());
        let mut extras = setup.extras(self.system, &at_once);
        let editor = match (setup.choice(&EDITOR)?, &comes) {
            (Choice { own: None, .. }, Some(comes)) => EDITOR.chosen_in(comes),
            (choice, _) => choice.now().map(String::from),
        };
        let editor = Editor::chosen(editor.as_deref());
        if picks {
            for tool in TERMINAL.tools(start_of(&TERMINAL)) {
                if !self.system.has(tool) && !missing.tools.iter().any(|other| other == tool) {
                    missing.tools.push(tool.to_string());
                }
            }
        }
        let comes = &comes.unwrap_or_default();
        // Its program is there before all the rest of it.
        missing.co_herdr |= setup.state.join(CO_HERDR_BEGUN).exists();
        // Its installer would take its settings for an older version of itself.
        let no_co_herdr = missing.co_herdr;
        let mut later = Vec::new();
        if self.system.no_installer().is_some() {
            later = std::mem::take(&mut missing.tools);
            extras.clear();
        }
        let needs = self.system.no_git().is_some() || !self.system.has("herdr");
        if missing.co_herdr && needs && (self.system.no_git().is_some() || !later.is_empty()) {
            missing.co_herdr = false;
            later.push(HEEL.to_string());
        }
        let mut theirs = Vec::new();
        let mut starts = Vec::new();
        for start in STARTS {
            let path = start.file.path;
            if path == TERMINAL.path && !picks {
                continue;
            }
            // What the first version has there, or ours in its place
            if let Some(takes) = first.as_ref().and_then(|first| first.takes_start(path)) {
                if takes {
                    starts.push(start);
                }
                continue;
            }
            if comes_with(start, comes)
                || !start.is_for(editor)
                || (is_co_herdrs(start) && no_co_herdr)
            {
                continue;
            }
            let comes_now = |tool| missing.tools.iter().any(|other| other == tool);
            if start
                .needs
                .is_some_and(|tool| !self.system.has(tool) && !comes_now(tool))
            {
                continue;
            }
            let place = setup.home.join(defaults::place(&setup.home, start));
            // One of ours from before, changed or not.
            if place.is_file() && defaults::put_last(setup, path).is_some() {
                continue;
            }
            if let Some(has) = defaults::theirs(setup, start) {
                // ~/.gitconfig isn't started because of the file above it, which is in the list.
                // The shared one takes its place, which is shown.
                if comes.contains_key(has) {
                    continue;
                }
                let has = has.to_string();
                if !path.starts_with(FOLDER) && !theirs.contains(&has) {
                    theirs.push(has);
                }
            } else if place.symlink_metadata().is_err() {
                starts.push(start);
            }
        }
        if setup.home.join(".config/starship.toml").exists() {
            theirs.push(".config/starship.toml".to_string());
        }
        let chosen = setup.choice(&THEME)?;
        // Also where all else is done already.
        let brings_theme = chosen.own.is_none()
            && comes.contains_key(THEME.path)
            && THEME.chosen_in(comes) != chosen.shared;
        let theme = match (chosen.own, comes.contains_key(THEME.path)) {
            (Some(own), _) => Some((own, true)),
            (None, true) => THEME.chosen_in(comes).map(|theme| (theme, false)),
            _ if first.as_ref().is_some_and(First::knows_theme) => {
                first.as_ref().and_then(First::theme)
            }
            (None, false) => {
                let start = STARTS.iter().find(|start| start.file.path == THEME.path);
                let start = start.map(|start| start.file.text.trim().to_string());
                chosen.shared.or(start).map(|theme| (theme, false))
            }
        };
        // A file that `one` starts may name the theme, and an editor whose settings start now has no
        // colors yet.
        let starts_one = |app: &&dyn App| starts.iter().any(|start| app.reads(start.file.path));
        let again = !missing.tools.is_empty()
            || self.apps.iter().any(starts_one)
            || starts.iter().any(|start| !start.editors.is_empty())
            || !self.undo_has(COLORS)?
            || setup.state.join(THEME_BEGUN).exists();
        let theme = theme.filter(|_| again);
        let colored = match &theme {
            _ if brings_theme => self.apps.to_vec(),
            Some(_) => self.apps_to_color(),
            None => Vec::new(),
        };
        for path in &mut theirs {
            let full = setup.home.join(&path);
            let is_colored = colored.iter().any(|app| app.file() == Some(&full));
            let but = if is_colored { " (but its colors)" } else { "" };
            *path = format!("~/{path}{but}");
        }
        Ok(Plan {
            first,
            missing,
            later,
            extras,
            ours: !defaults::has_ours(setup),
            starts,
            outdated: self.outdated()?.iter().map(|file| file.path).collect(),
            theirs,
            theme,
            zshrc: section,
            co_herdr: false,
            skill: false,
        })
    }

    /// One line for each thing that it does.
    fn steps(&self, plan: &Plan, zshrc: &Path) -> String {
        let mut list = String::new();
        let mut line = |what: &str, text: &str| {
            for (number, text) in wrapped(text, 74).iter().enumerate() {
                list += &format!("  {:<10} {text}\n", if number == 0 { what } else { "" });
            }
        };
        if let Some(first) = &plan.first {
            for (what, text) in self.switch_steps(first) {
                line(what, &text);
            }
        }
        if !plan.missing.tools.is_empty() {
            line(
                "installs",
                &format!(
                    "{}, with {}",
                    visible(&plan.missing.tools.join(", ")),
                    self.system.installer()
                ),
            );
        }
        if !plan.extras.is_empty() {
            line(
                "extras",
                &format!(
                    "{}. Each comes when you first type its name, and asks before that. To have all of \
                     them now: one tools",
                    plan.extras.join(", ")
                ),
            );
        }
        let picked = plan.new_terminal(self.apps);
        let waits = |app: &dyn App| plan.later.iter().any(|tool| app.tool() == Some(tool));
        if let Some(app) = picked {
            let (name, when) = (app.name(), "once it's installed. Until then");
            let text = if waits(app) {
                format!("{name}, {when} {APPLES} has it all. To stay with that one: answer a")
            } else {
                format!(
                    "{name}, for your windows from now on. {APPLES} is still there. To stay with that \
                     one: answer a"
                )
            };
            line("terminal", &text);
        }
        if !plan.later.is_empty() {
            line(
                "not now",
                &format!("installing {}", visible(&plan.later.join(", "))),
            );
        }
        if plan.ours {
            line(
                "settings",
                &format!("those that come with `one`, in ~/{}", defaults::FOLDER),
            );
        }
        if !plan.starts.is_empty() {
            let paths = plan
                .starts
                .iter()
                .map(|start| format!("~/{}", defaults::place(&self.setup.home, start)));
            let paths: Vec<String> = paths.collect();
            line(
                "new files",
                &format!("{}. They are yours to change", paths.join(", ")),
            );
        }
        let mut through = BTreeMap::new();
        let stays = |start: &&&Start| {
            let first = plan.first.as_ref();
            first.is_none_or(|first| first.takes_start(start.file.path).is_none())
        };
        for start in plan.starts.iter().filter(stays) {
            if let Some(link) = self.link_to(defaults::place(&self.setup.home, start))
                && let Ok(leads) = self.leads(&link)
            {
                through.insert(link, leads);
            }
        }
        for (link, leads) in &through {
            line(
                "in a link",
                &format!(
                    "~/{} leads to {}, so what is new in it is written there",
                    visible(link),
                    self.short(leads)
                ),
            );
        }
        if !plan.outdated.is_empty() {
            let paths: Vec<String> = plan
                .outdated
                .iter()
                .map(|path| format!("~/{path}"))
                .collect();
            line(
                "updates",
                &format!("{}. You never changed them", paths.join(", ")),
            );
        }
        if let Some((theme, _)) = plan.theme.as_ref().filter(|_| plan.first.is_none()) {
            let apps = self.apps_to_color();
            let apps = apps.iter().filter(|app| {
                let comes = |start: &&Start| app.reads(start.file.path);
                // Unless they are in it, a terminal app that isn't picked is left alone.
                let left = picked.is_some_and(|picked| {
                    !waits(picked) && app.terminal().is_some() && app.name() != picked.name()
                });
                (app.is_here(self.system) && (!left || app.inside()))
                    || plan.starts.iter().any(comes)
            });
            let apps: Vec<&str> = apps.map(|app| app.name()).collect();
            line(
                "colors",
                &format!(
                    "{}, in {}. What you chose there is kept, and you see how to go back",
                    visible(theme),
                    apps.join(", ")
                ),
            );
        }
        let zshrc = self.short(zshrc);
        match &plan.zshrc {
            Zshrc::Has => {}
            Zshrc::Write(_) => line(
                "shell",
                &format!(
                    "a section of its own in {zshrc}, which loads all this{}. The rest of that file \
                     stays as it is",
                    if plan.first.is_some() {
                        ", in the place of the line for the first version"
                    } else {
                        ""
                    }
                ),
            ),
            Zshrc::Leave(why) => line(
                "not done",
                &format!("the section in {zshrc}: {why}. You get the lines to put there"),
            ),
        }
        if !plan.theirs.is_empty() {
            line("stay as is", &plan.theirs.join(", "));
        }
        list
    }

    /// Does it, and gives what didn't work.
    fn carry_out(
        &self,
        person: &mut dyn Person,
        plan: Plan,
        repo: Repo,
        new: Option<&Path>,
        zshrc: &Path,
    ) -> io::Result<Outcome> {
        let mut failed = Vec::new();
        let missing = &plan.missing.tools;
        // Those of a run that was stopped while it installed.
        self.note_tools()?;
        if !missing.is_empty() {
            self.begin(TOOLS_BEGUN, &missing.join("\n"))?;
            let left = self.install(person, missing)?;
            self.note_tools()?;
            failed.extend(left);
        }
        let puts_files = matches!(&repo, Repo::Setup(found, _) if !found.news().is_empty());
        if puts_files
            && failed
                .iter()
                .chain(&plan.later)
                .any(|tool| tool == "chezmoi")
        {
            return Err(io::Error::other(
                "chezmoi couldn't be installed, which puts your shared setup in place. Your files are \
                 as they were.\nTo go on: the same `one init` again",
            ));
        }
        // Before the files: its installer takes a settings file for an older version of itself.
        if plan.co_herdr
            && let Err(error) = self.install_co_herdr(person)
        {
            person.say(&format!("{error}\n"))?;
            failed.push(HEEL.to_string());
        }

        if let Some(new) = new {
            self.undo(
                "## Syncing",
                &format!(
                    "To stop it on this machine: rm -rf {}. The repo itself stays on its server",
                    quoted(&self.setup.repo)
                ),
            )?;
            fs::rename(new, &self.setup.repo).map_err(|error| at(&self.setup.repo, error))?;
        }
        if defaults::put_ours(self.setup)? {
            person.say("the settings that come with `one` are in place\n")?;
        }
        if let Some(first) = &plan.first {
            self.take_over(person, first, &plan.starts, zshrc)
                .map_err(|error| self.half_switched(&error))?;
        }
        let has_co_herdr = self.system.has(HEEL);
        let co_herdrs = STARTS.iter().filter(|start| {
            is_co_herdrs(start) && has_co_herdr && defaults::theirs(self.setup, start).is_none()
        });
        let mut started = Vec::new();
        // Before the shared setup: the theme that comes with it goes into some of them.
        for start in plan.starts.iter().copied().chain(co_herdrs) {
            let path = defaults::place(&self.setup.home, start);
            if self.setup.home.join(path).symlink_metadata().is_ok() {
                continue;
            }
            // Before it's done, here and below: or else a stop in between would leave it unsaid.
            self.undo(NEW_FILES, &format!("rm ~/{path}"))?;
            if path == NEOVIMS {
                self.undo_neovims_own()?;
            }
            match defaults::put_start(self.setup, start) {
                Ok(true) => started.push(path),
                Ok(false) => {}
                // Something is in the way. The rest doesn't need it.
                Err(error) => {
                    person.say(&format!("{error}\n"))?;
                    failed.push(format!("~/{path}"));
                }
            }
        }
        // Before any theme: Terminal opens a window for that, which is to have all of this. The switch
        // from the first version opens none, and there this comes last.
        if plan.first.is_none() {
            self.put_section(person, zshrc)?;
        }
        let mut theme = plan.theme;
        if let Repo::Setup(found, _) = &repo {
            let switches = found.news().iter().any(|path| path == THEME.path);
            if switches && theme.as_ref().is_some_and(|(_, own)| !own) {
                self.begin_theme()?;
                theme = None;
            }
            let mut person = Listening {
                person: &mut *person,
                theme: None,
                copies: Vec::new(),
            };
            let taken = self.take_setup(&mut person, found, &started);
            // Also if it failed: there may be copies already. Not those from before the section in ~/.zshrc
            // and Heel's hook, which are noted there: whoever puts one back loses what they added since.
            let noted = fs::read_to_string(self.setup.state.join(UNDO)).unwrap_or_default();
            let is_noted = |copy: &str| {
                let kept = copy
                    .rsplit_once(" is kept: ")
                    .map(|(_, kept)| Path::new(kept));
                kept.is_some_and(|kept| noted.contains(&format!(" before: {}\n", self.short(kept))))
            };
            for copy in person.copies.drain(..) {
                if !is_noted(&copy) {
                    self.undo(SHARED_FILES, &copy)?;
                }
            }
            taken?;
            if let Some(said) = person.theme {
                self.undo(COLORS, &said)?;
                if said.lines().any(|line| line.contains(" failed: ")) {
                    failed.push("the theme in every app".to_string());
                } else {
                    self.end(THEME_BEGUN)?;
                }
            }
        }
        self.update_ours(person)?;
        if !started.is_empty() {
            let paths: Vec<String> = started.iter().map(|path| format!("~/{path}")).collect();
            person.say(&format!("new: {}\n", paths.join(", ")))?;
        }
        if let Some((theme, own)) = theme {
            let name = if own { &theme } else { SHARED };
            self.begin_theme()?;
            match switch(&THEME, self.setup, self.system, &self.apps_to_color(), name) {
                Ok(switched) => {
                    person.say(&format!("theme: {switched}"))?;
                    self.undo(COLORS, &switched.to_string())?;
                    if switched.all_well() {
                        self.end(THEME_BEGUN)?;
                    } else {
                        failed.push("the theme in every app".to_string());
                    }
                }
                Err(error) => {
                    person.say(&format!(
                        "the theme stays as it was: {}\n",
                        visible(&error.to_string())
                    ))?;
                    failed.push("the theme".to_string());
                }
            }
        }
        if plan.first.is_some() {
            self.put_section(person, zshrc)?;
        }
        self.end_switch()?;
        if plan.skill
            && let Err(error) = self.link_skill()
        {
            person.say(&format!("~/{SKILL_LINK}: {error}\n"))?;
            failed.push("the skill for Claude Code".to_string());
        }
        self.tell(person)?;
        Ok(Outcome {
            failed,
            later: plan.later,
            sends: match repo {
                Repo::Empty(_) => Some("\nYour setup repo is still empty.\n"),
                Repo::First(_) => Some("\nNow your setup goes into your repo.\n"),
                _ => None,
            },
            alone: matches!(repo, Repo::None),
        })
    }

    fn finish_with(
        &self,
        person: &mut dyn Person,
        zshrc: &Path,
        done: &Outcome,
    ) -> io::Result<Option<&'static str>> {
        let short = self.short(zshrc);
        let text = fs::read(zshrc).unwrap_or_default();
        for (number, tool) in zshrc::starts_too(&text) {
            person.say(&format!(
                "{short}, line {number}, starts {tool}. Yours wins, and `one` would start it too: you can take that line out\n"
            ))?;
        }
        let section = zshrc::look(zshrc, &self.setup.home, self.system)?;
        if let Zshrc::Leave(why) = &section {
            person.say(&format!(
                "\n{short} is left alone: {why}. Put this at its end yourself:\n\n{}\n",
                zshrc::SECTION
            ))?;
        }
        let has = |file: &str| self.setup.home.join(NEOVIM).join(file).is_file();
        if has("init.lua") && has("init.vim") {
            person.say(
                "~/.config/nvim has an init.lua and an init.vim now, and Neovim wants only one of them\n",
            )?;
        }
        let undo = self.setup.state.join(UNDO);
        if undo.exists() {
            person.say(&format!(
                "\nHow to undo what `one init` did: {}\n",
                self.short(&undo)
            ))?;
        }
        if !done.failed.is_empty() {
            return Err(io::Error::other(format!(
                "this didn't work: {}. All else is done.\nTo go on: one init{}",
                visible(&done.failed.join(", ")),
                self.without_terminal(&done.failed)?
            )));
        }
        if done.later.is_empty() {
            let done = if matches!(section, Zshrc::Leave(_)) {
                format!("Done, but for {short}. First put the lines above in it.")
            } else {
                "Done.".to_string()
            };
            person.say(&format!("{done} {}", self.where_to_go_on()?))?;
        } else {
            person.say(&format!(
                "Done, but for what isn't installed: {}. It all works without them, with less in it. {}\n",
                visible(&done.later.join(", ")),
                match self.system.offer(Need::Installer) {
                    Ok(_) => "To get them: one init",
                    Err(_) => "`one` can't get them on this machine",
                }
            ))?;
        }
        if done.alone && first_version::was_here(self.setup) {
            person.say(&self.after_switch())?;
        } else if done.alone {
            person.say(&format!(
                "\nNothing leaves this machine. To have your other machines the same:\n  \
                 1. Make a private repo, and leave it empty: {FORM}\n  \
                 2. On each machine: one init <your GitHub name>\n\
                 Any other git server works too: one init <git address>\n"
            ))?;
        }
        Ok(done.sends)
    }

    /// Puts the shared setup in place, unless something is different from what the person saw.
    fn take_setup(
        &self,
        person: &mut dyn Person,
        seen: &Incoming,
        started: &[&str],
    ) -> io::Result<()> {
        let refs = self.git().refs()?;
        let server = refs.get(SERVER).ok_or(ErrorKind::NotFound)?;
        let now = self.compare(person, Yes::Ask, &refs, server)?;
        if !now.is_like(seen, started) {
            person.say(&format!(
                "Something here has changed since you said yes. Now it would be:\n\n{}",
                self.shown(&now)?
            ))?;
            if !person.ask("Take it over?")? {
                return Err(io::Error::other(
                    "your shared setup wasn't put in place. To go on: one init",
                ));
            }
        }
        for path in now.brings() {
            self.undo(SHARED_FILES, &format!("New: ~/{}", visible(&path)))?;
        }
        self.keep_changed(&now)?;
        self.take(person, &now)
    }

    fn put_section(&self, person: &mut dyn Person, zshrc: &Path) -> io::Result<()> {
        // Looked at anew: someone may have changed it since the question.
        let Zshrc::Write(text) = zshrc::look(zshrc, &self.setup.home, self.system)? else {
            return Ok(());
        };
        let short = self.short(zshrc);
        let mut how =
            format!("Take out the section between the two lines with \"one-terminal\" in {short}");
        if zshrc.exists() {
            let path = zshrc
                .strip_prefix(&self.setup.home)
                .map_err(io::Error::other)?;
            let kept = self.keep(&path.to_string_lossy(), zshrc, &mut None)?;
            how += &format!(". The file as it was before: {}", self.short(&kept));
        }
        self.undo(
            "## The shell. Do this first, as the rest is loaded from there",
            &how,
        )?;
        write_whole(zshrc, &self.setup.state, &text)?;
        person.say(&format!("{short} loads it all now\n"))
    }

    /// Puts a copy in the place of a link.
    pub(super) fn make_plain(&self, path: &str) -> io::Result<()> {
        let is_plain = |c: char| c.is_ascii_alphanumeric() || "/._-".contains(c);
        let place = match path.chars().all(is_plain) {
            true => path.to_string(),
            false => quoted(Path::new(path)),
        };
        let leads = quoted(&self.leads(path)?);
        self.undo(
            "## Links that are plain files now. This deletes what you changed in them since",
            &format!("rm -rf ~/{place} && ln -s {leads} ~/{place}"),
        )?;
        plain::make_plain(self.setup, self.system, path)
    }

    pub(super) fn leads(&self, path: &str) -> io::Result<PathBuf> {
        let full = self.setup.home.join(path);
        full.canonicalize().map_err(|error| at(&full, error))
    }

    fn about_links(&self, links: &[String]) -> io::Result<String> {
        let mut list = String::new();
        for path in links {
            list += &format!("  ~/{path} leads to {}\n", self.short(&self.leads(path)?));
        }
        Ok(format!(
            "\nThese are links, so something else may look after them, and `one` doesn't sync them:\n{list}\
             Put a copy in the place of each link? What it leads to stays as it is, and is no longer \
             used from here. Without that, `one` only writes herdr's colors, through its link."
        ))
    }

    /// Heel is to come, and what it needs isn't here.
    fn can_get_heels_need(&self) -> bool {
        self.system.no_installer().is_none() && !self.system.has(HEEL_NEEDS)
    }

    fn about_co_herdr(&self) -> String {
        format!(
            "\nHeel, co-herdr before, has Claude Code sessions work as a team in herdr. {} doesn't have \
             it. Its own installer changes this:\n  \
             {:<24} its code, from {HEELS_CODE}\n  \
             ~/.local/bin/heel        a link to its program\n  \
             ~/.config/heel/          its settings, and links to its role and dashboard\n  \
             ~/.local/state/heel/     what it remembers about this machine\n  \
             ~/.claude/               links to its skills and colors, and herdr's own skill. What is in the\n                           \
             way is kept, as <name>.before-heel\n  \
             ~/.claude/settings.json  a hook that tells herdr what Claude is doing. A copy is kept\n\
             {}Install Heel?",
            self.system.installer(),
            self.short(&self.heels_folder().0),
            if self.can_get_heels_need() {
                format!("It needs {HEEL_NEEDS}, which comes with it then.\n")
            } else {
                String::new()
            }
        )
    }

    /// Where Heel's code goes, or is already, as after a stop halfway. And is it there?
    fn heels_folder(&self) -> (PathBuf, bool) {
        let is_heel = |folder: &PathBuf| {
            let mut programs = ["bin/heel", "bin/coh"].iter();
            folder.join("install.sh").is_file()
                && programs.any(|program| folder.join(program).is_file())
        };
        let [new, before] =
            [HEELS_FOLDER, HEELS_FOLDER_BEFORE].map(|folder| self.setup.home.join(folder));
        if is_heel(&before) {
            return (before, true);
        }
        let is_there = is_heel(&new);
        (new, is_there)
    }

    fn install_co_herdr(&self, person: &mut dyn Person) -> io::Result<()> {
        let (folder, is_there) = self.heels_folder();
        let short = self.short(&folder);
        let run = |command: &mut Command, what: &str| -> io::Result<()> {
            match command.stdin(Stdio::null()).status() {
                Ok(status) if status.success() => Ok(()),
                Ok(_) => Err(io::Error::other(format!("{what} failed: see above"))),
                Err(error) => Err(io::Error::new(error.kind(), format!("{what}: {error}"))),
            }
        };
        if !is_there && folder.symlink_metadata().is_ok() {
            return Err(io::Error::other(format!(
                "{short} is there already, and isn't Heel, so it's left alone"
            )));
        }
        self.begin(CO_HERDR_BEGUN, "")?;
        self.undo(
            "## Heel",
            &format!(
                "To take it away: heel uninstall. More: {short}/docs/commands.md, under Uninstalling"
            ),
        )?;
        if !is_there {
            // Beside its place first: half a clone would be in the way the next time.
            let new = self.setup.state.join("heel.new");
            remove(&new)?;
            remove(&self.setup.state.join("co-herdr.new"))?; // from when it was called that
            // As its get.sh does. A branch that GitHub no longer has would keep `heel uninstall` from
            // taking the folder away.
            let mut clone = Command::new("git");
            clone.args(["clone", "--quiet", "--single-branch", "--branch", "main"]);
            clone.arg(HEELS_CODE).arg(&new);
            run(&mut clone, "getting Heel")?;
            if let Some(parent) = folder.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::rename(&new, &folder).map_err(|error| at(&folder, error))?;
        }
        run(
            &mut Command::new(folder.join("install.sh")),
            "Heel's installer",
        )?;
        // Begun, but not done: the hook is for the next time.
        if !self.system.has("herdr") {
            return Err(io::Error::other(
                "herdr isn't here, so its hook for Claude Code isn't either",
            ));
        }
        let hooks = ".claude/settings.json";
        if self.setup.home.join(hooks).is_file() {
            let kept = self.keep(hooks, &self.setup.home.join(hooks), &mut None)?;
            self.undo(
                "## Heel",
                &format!("~/{hooks} as it was before: {}", self.short(&kept)),
            )?;
        }
        let mut hook = Command::new("herdr");
        run(
            hook.args(["integration", "install", "claude"]),
            "herdr's hook for Claude Code",
        )?;
        self.end(CO_HERDR_BEGUN)?;
        person.say("Heel is installed\n")
    }

    /// Is Claude Code here, without anything by that name?
    fn can_link_skill(&self) -> bool {
        let is_here = self.setup.home.join(".claude").is_dir() || self.system.has("claude");
        is_here && self.setup.home.join(SKILL_LINK).symlink_metadata().is_err()
    }

    fn link_skill(&self) -> io::Result<()> {
        // Or the note would be about something of theirs.
        if !self.can_link_skill() {
            return Err(ErrorKind::AlreadyExists.into());
        }
        let link = self.setup.home.join(SKILL_LINK);
        fs::create_dir_all(link.parent().expect("it's in the home folder"))?;
        self.undo(
            "## The skill for Claude Code",
            &format!("rm ~/{SKILL_LINK}"),
        )?;
        self.system
            .link(&self.setup.home.join(defaults::SKILL_FOLDER), &link)
    }

    pub(super) fn begin(&self, what: &str, text: &str) -> io::Result<()> {
        let file = self.setup.state.join(what);
        fs::write(&file, text).map_err(|error| at(&file, error))
    }

    /// Notes how to take the colors out, before they are written.
    fn begin_theme(&self) -> io::Result<()> {
        self.begin(THEME_BEGUN, "")?;
        let here = self.apps.iter().filter(|app| app.is_here(self.system));
        for how in here.filter_map(|app| app.undo_theme()) {
            self.undo(COLORS, &how)?;
        }
        Ok(())
    }

    fn end(&self, what: &str) -> io::Result<()> {
        let file = self.setup.state.join(what);
        match fs::remove_file(&file) {
            Err(error) if error.kind() != ErrorKind::NotFound => Err(at(&file, error)),
            _ => Ok(()),
        }
    }

    /// Only what isn't there yet: the rest is of someone who had Neovim before.
    fn undo_neovims_own(&self) -> io::Result<()> {
        let new: Vec<String> = NEOVIMS_OWN
            .iter()
            .filter(|path| self.setup.home.join(path).symlink_metadata().is_err())
            .map(|path| format!(" ~/{path}"))
            .collect();
        if new.is_empty() {
            return Ok(());
        }
        let how = format!(
            "What Neovim gets by itself with that file: rm -rf{}",
            new.concat()
        );
        self.undo(NEW_FILES, &how)
    }

    /// Notes which of the tools came that were being installed.
    pub(super) fn note_tools(&self) -> io::Result<()> {
        let Ok(begun) = fs::read_to_string(self.setup.state.join(TOOLS_BEGUN)) else {
            return Ok(());
        };
        let came = begun.lines().filter(|tool| self.system.has(tool));
        let came: Vec<String> = came.map(String::from).collect();
        if !came.is_empty() {
            let command = visible(&self.system.uninstall_command(&came));
            self.undo(
                "## Tools",
                &format!("Installed. If you don't want them: {command}"),
            )?;
        }
        self.end(TOOLS_BEGUN)
    }

    /// Notes how to undo something, right before it's done.
    pub(super) fn undo(&self, title: &str, how: &str) -> io::Result<()> {
        let file = self.setup.state.join(UNDO);
        let mut text = match fs::read_to_string(&file) {
            Ok(text) => text,
            Err(error) if error.kind() == ErrorKind::NotFound => format!(
                "What `one init` did on this machine, and how to undo it.\n\n\
                 Last of all, what is only `one`'s: rm -rf ~/{}\n\
                 {} has copies of your files as they were: look there before you delete it.\n",
                defaults::FOLDER,
                self.short(&self.setup.state.join("kept"))
            ),
            Err(error) => return Err(at(&file, error)),
        };
        let how = how.trim_end();
        if text.contains(&format!("\n{how}\n")) {
            return Ok(());
        }
        let title = format!("\n{title}\n\n");
        match text.find(&title) {
            // At the end of its part, so the oldest copy of a file is the first.
            Some(place) => {
                let start = place + title.len();
                let end = text[start..].find("\n\n## ").map(|end| start + end + 1);
                text.insert_str(end.unwrap_or(text.len()), &format!("{how}\n"));
            }
            None => text += &format!("{title}{how}\n"),
        }
        let new = self.setup.state.join("undo.new");
        fs::write(&new, text).map_err(|error| at(&new, error))?;
        fs::rename(&new, &file).map_err(|error| at(&file, error))
    }

    pub(super) fn undo_has(&self, title: &str) -> io::Result<bool> {
        match fs::read_to_string(self.setup.state.join(UNDO)) {
            Ok(text) => Ok(text.contains(&format!("\n{title}\n"))),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
            Err(error) => Err(error),
        }
    }

    /// Where the theme goes here. If the machine comes from the first version, its look stays.
    fn apps_to_color(&self) -> Vec<&dyn App> {
        if first_version::was_here(self.setup) {
            self.quiet_apps()
        } else {
            self.apps.to_vec()
        }
    }

    /// A path as people write it.
    pub(super) fn short(&self, path: &Path) -> String {
        match path.strip_prefix(&self.setup.home) {
            Ok(path) => format!("~/{}", visible(&path.to_string_lossy())),
            Err(_) => visible(&path.to_string_lossy()),
        }
    }
}

/// Passes all on, and remembers what was said about the theme and the font.
struct Listening<'a> {
    person: &'a mut dyn Person,
    theme: Option<String>,
    /// Where files of theirs were kept.
    copies: Vec<String>,
}

impl Person for Listening<'_> {
    fn say(&mut self, text: &str) -> io::Result<()> {
        let says = |line: &str| {
            let mut words = PARTS.iter().filter_map(|part| line.strip_prefix(part.word));
            words.any(|rest| rest.starts_with(": "))
        };
        if text.lines().any(says) {
            let theme = text.strip_prefix("theme: ").unwrap_or(text);
            self.theme = Some(theme.to_string());
        }
        let copies = text
            .lines()
            .filter(|line| line.contains(" as it was here is kept: "));
        self.copies.extend(copies.map(String::from));
        self.person.say(text)
    }

    fn is_there(&self) -> bool {
        self.person.is_there()
    }

    fn ask(&mut self, question: &str) -> io::Result<bool> {
        self.person.ask(question)
    }

    fn ask_or(&mut self, question: &str) -> io::Result<Answer> {
        self.person.ask_or(question)
    }
}

struct Outcome {
    failed: Vec<String>,
    /// Not tried.
    later: Vec<String>,
    /// The repo has no setup yet, so this machine's is sent next: what to say before that.
    sends: Option<&'static str>,
    /// No repo.
    alone: bool,
}

impl Plan {
    /// The terminal app that this picks for them, if it does.
    fn new_terminal<'a>(&self, apps: &[&'a dyn App]) -> Option<&'a dyn App> {
        let mut starts = self.starts.iter();
        starts.find(|start| start.file.path == TERMINAL.path)?;
        let name = start_of(&TERMINAL);
        apps.iter().find(|app| app.terminal() == name).copied()
    }

    fn is_done(&self) -> bool {
        self.missing.tools.is_empty()
            && !self.ours
            && self.starts.is_empty()
            && self.outdated.is_empty()
            && self.theme.is_none()
            && !matches!(self.zshrc, Zshrc::Write(_))
            && self.first.is_none()
    }
}

/// What a new machine has of this part, if `one init` chooses for it.
fn start_of(part: &Part) -> Option<&'static str> {
    let start = STARTS.iter().find(|start| start.file.path == part.path)?;
    Some(start.file.text.trim())
}

/// Does the shared setup bring this file, or one that a tool would read in its place?
fn comes_with(start: &Start, files: &Files) -> bool {
    if start.file.path.starts_with(NEOVIM) && files.keys().any(|path| path.starts_with(NEOVIM)) {
        return true;
    }
    files.contains_key(start.file.path)
        || defaults::instead(start.file.path)
            .iter()
            .any(|path| files.contains_key(*path))
}

/// Its installer has to come first, and without it the file is of no use.
fn is_co_herdrs(start: &Start) -> bool {
    start.file.path == defaults::CO_HERDR
}

/// zsh reads another one if ZDOTDIR says so. Outside of the home folder, `zshrc::look` leaves it alone.
fn zshrc_file(home: &Path) -> PathBuf {
    let folder = env::var_os("ZDOTDIR").filter(|folder| !folder.is_empty());
    folder
        .map_or_else(|| home.to_path_buf(), PathBuf::from)
        .join(".zshrc")
}

/// The git address for what the person typed.
fn address(place: &str, ssh: bool) -> io::Result<String> {
    let is_name = !place.is_empty()
        && place.len() <= 39
        && !place.starts_with('-')
        && place.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    if is_name {
        return Ok(if ssh {
            format!("git@github.com:{place}/{NAME}.git")
        } else {
            format!("https://github.com/{place}/{NAME}.git")
        });
    }
    let error = |why: String| Err(io::Error::other(why));
    if place.is_empty() || place.starts_with('-') || place.chars().any(char::is_control) {
        return error(format!(
            "\"{}\" is no GitHub name or git address",
            visible(place)
        ));
    }
    if ssh {
        return error(
            "--ssh is for a GitHub name. A git address says by itself how to get there".into(),
        );
    }
    if let Some((_, rest)) = place.split_once("://") {
        let host = rest.split('/').next().unwrap_or_default();
        // On the web, a token may stand where the name is.
        let is_web = place.to_lowercase().starts_with("http");
        if host
            .rsplit_once('@')
            .is_some_and(|(login, _)| is_web || login.contains(':'))
        {
            return error(
                "this address has a login in it, and `one` keeps none. Leave out all up to the @: git \
                 asks for it, or has it saved"
                    .into(),
            );
        }
        return Ok(place.to_string());
    }
    // As git reads it: a server only if the first colon comes before any slash.
    if place
        .split('/')
        .next()
        .is_some_and(|start| start.contains(':'))
    {
        return Ok(place.to_string());
    }
    match Path::new(place).canonicalize() {
        Ok(folder) if folder.is_dir() => Ok(folder.to_string_lossy().into_owned()),
        _ => error(format!(
            "there is no folder {}. For GitHub, give only your name: one init <name>. Your repo there \
             is always {NAME}",
            visible(place)
        )),
    }
}

/// The same repo on the same server?
fn same(one: &str, other: &str) -> bool {
    let plain = |address: &str| {
        let address = address.trim_end_matches('/').trim_end_matches(".git");
        let address = address.replace("git@github.com:", "https://github.com/");
        address.to_lowercase()
    };
    plain(one) == plain(other)
}

/// Git has said by now what is wrong. This is what to do about it.
fn no_repo(origin: &str) -> String {
    let shown = visible(origin);
    let start = format!("git can't get {shown}: see above. Nothing was changed.\n");
    if !origin.contains("github.com") {
        return start
            + "`one` uses the login that git has on this machine, and asks for none itself";
    }
    let login = if origin.starts_with("http") {
        "gh auth login, and say yes to using it for git. If gh isn't here: one tools gh\n    \
         Or with an SSH key that GitHub knows: one init --ssh <name>"
    } else {
        "GitHub has to know this machine's SSH key: https://github.com/settings/keys"
    };
    format!(
        "{start}  \
         If there is no such repo yet, make it, and leave it empty: {FORM}\n  \
         If it is there, git isn't signed in, and GitHub then says \"not found\" too: {login}\n  \
         Then again: one init"
    )
}

/// Lines of at most this many signs, broken at spaces.
fn wrapped(text: &str, width: usize) -> Vec<String> {
    let mut lines = vec![String::new()];
    for word in text.split(' ') {
        let line = lines.last_mut().expect("there is one");
        if !line.is_empty() && line.chars().count() + 1 + word.chars().count() > width {
            lines.push(word.to_string());
        } else {
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
    }
    lines
}

/// A path that can be pasted into a shell.
fn quoted(path: &Path) -> String {
    format!("'{}'", path.to_string_lossy().replace('\'', r"'\''"))
}

/// Takes a folder of our own away, also if a git of an `one` that was killed still writes in it. It
/// may do that for as long as its network takes, so the folder first goes out of the way. What can't
/// be deleted by then goes the next time.
fn remove(folder: &Path) -> io::Result<()> {
    let name = folder.file_name().unwrap_or_default().to_string_lossy();
    let start = format!("{name}.gone-");
    let Some(parent) = folder.parent().filter(|parent| parent.is_dir()) else {
        return Ok(());
    };
    let mut gone = Vec::new();
    for entry in fs::read_dir(parent).map_err(|error| at(parent, error))? {
        let entry = entry.map_err(|error| at(parent, error))?;
        if entry.file_name().to_string_lossy().starts_with(&start) {
            gone.push(entry.path());
        }
    }
    let free = (0..).map(|number| parent.join(format!("{start}{number}")));
    let away = free.into_iter().find(|away| !gone.contains(away));
    let away = away.expect("there is always another number");
    match fs::rename(folder, &away) {
        Ok(()) => gone.push(away),
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => return Err(at(folder, error)),
    }
    for folder in gone {
        for _ in 0..TRIES {
            match fs::remove_dir_all(&folder) {
                Err(error) if error.kind() != ErrorKind::NotFound => thread::sleep(PAUSE),
                _ => break,
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_repo() {
        let https = "https://github.com/octo-cat/one-terminal-live.git";
        let ssh = "git@github.com:octo-cat/one-terminal-live.git";
        assert_eq!(address("octo-cat", false).unwrap(), https);
        assert_eq!(address("octo-cat", true).unwrap(), ssh);
        assert!(same(https, "git@github.com:Octo-Cat/one-terminal-live"));
        for place in ["me@example.com:/srv/x", "ssh://me@example.com/x"] {
            assert_eq!(address(place, false).unwrap(), place);
            assert!(address(place, true).is_err());
        }
        for place in [
            "",
            "-x",
            "--upload-pack=x",
            "https://me:secret@example.com/x",
            "HTTPS://secret@example.com/x",
            "octo/cat",
            "a\nb",
        ] {
            let error = address(place, false).unwrap_err().to_string();
            assert!(!error.contains("secret"));
        }
    }
}
