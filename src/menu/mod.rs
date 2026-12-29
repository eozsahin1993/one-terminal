//! `one` alone, in a terminal: a menu of all parts, what each is now, and a way to swap it.
//!
//! It goes over `PARTS`, so a new part shows up by itself. It changes nothing on its own: a swap is
//! `Syncing::swap`, as for `one theme nord`, and the rows below the parts are commands too. One that
//! has something to say or to ask before it's done gets the usual screen for that, and then the menu
//! is back.

mod draw;
mod paint;
mod tasks;
#[cfg(test)]
mod tests;

use std::io;
use std::time::SystemTime;

use crate::core::{
    About, Answer, Choice, PARTS, Part, Person, SHARED, Syncing, Yes, last_known, status,
};
use tasks::{Task, tasks};

/// How many colors a terminal shows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Colors {
    Sixteen,
    /// 256
    Many,
    All,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Key {
    Up,
    Down,
    Left,
    Right,
    PageUp,
    PageDown,
    Home,
    End,
    Enter,
    Esc,
    Backspace,
    /// Also a digit, a sign or a space.
    Letter(char),
    /// One that the menu has no use for.
    Other,
    /// No key: the window has another size now.
    Resized,
}

/// The terminal, as long as the menu has it.
pub trait Screen {
    /// Columns and rows.
    fn size(&self) -> (usize, usize);

    fn colors(&self) -> Colors;

    /// Shows these rows, and nothing else. None is wider than the screen.
    fn draw(&mut self, rows: &[String]) -> io::Result<()>;

    /// Waits for the next one. `UnexpectedEof` once the terminal is gone.
    fn key(&mut self) -> io::Result<Key>;

    /// Until `take`, the terminal is as it was before the menu, for a command to use.
    fn give_back(&mut self) -> io::Result<()>;

    fn take(&mut self) -> io::Result<()>;

    /// Says this below what a command has said, and waits for any key. After `give_back`.
    fn pause(&mut self, text: &str) -> io::Result<()>;
}

/// The command that a row runs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Run {
    Init,
    Pull,
    Push,
    Status,
}

impl Run {
    fn command(self) -> &'static str {
        match self {
            Run::Init => "one init",
            Run::Pull => "one pull",
            Run::Push => "one push",
            Run::Status => "one status",
        }
    }
}

const BACK: &str = "\nAny key: back to the menu";

/// Opens the menu, until the person leaves it. `person` is who sits at `screen`.
pub fn open(syncing: &Syncing, screen: &mut dyn Screen, person: &mut dyn Person) -> io::Result<()> {
    let mut menu = Menu::new(syncing)?;
    let ended = menu.run(screen, person);
    screen.give_back()?;
    // What the menu showed is gone with it, and there may be something in it that is still to do.
    for (command, said) in &menu.done {
        person.say(&format!("{command}\n{said}\n"))?;
    }
    ended
}

struct Menu<'a> {
    syncing: &'a Syncing<'a>,
    choices: Vec<(&'static Part, Choice)>,
    tasks: Vec<Task>,
    /// `tasks` may not be true any more.
    is_old: bool,
    /// The row that is picked: first the parts, then the tasks.
    at: usize,
    list: Option<List>,
    /// What came of the last key, until the next one.
    news: Option<News>,
    /// The last swap of each part, with what came of it.
    done: Vec<(String, String)>,
}

/// The choices of a part, open.
struct List {
    part: &'static Part,
    names: Vec<Name>,
    /// What was typed to find one.
    find: Option<String>,
    /// The place in what `find` leaves.
    at: usize,
    /// This has to be installed first, and the person is asked.
    installs: Option<Vec<&'static str>>,
}

struct Name {
    name: String,
    /// Kept, as it's needed for each time that the list is drawn.
    about: About,
    /// The tools that it takes are here.
    is_here: bool,
}

enum News {
    Doing(String),
    /// Lines, as `Switched` has them.
    Done(Vec<(Option<&'static str>, String)>),
    Failed(String),
}

impl List {
    /// The names that have what was typed in them. "tokyo n" finds `tokyo-night`.
    fn found(&self) -> Vec<&Name> {
        let find = self.find.as_deref().map(only_letters).unwrap_or_default();
        let has = |name: &&Name| only_letters(&name.name).contains(&find);
        self.names.iter().filter(has).collect()
    }

    fn picked(&self) -> Option<&Name> {
        self.found().get(self.at).copied()
    }

    fn go_to(&mut self, is_it: impl Fn(&str) -> bool) {
        self.at = self
            .found()
            .iter()
            .position(|name| is_it(&name.name))
            .unwrap_or(0);
    }

    fn set_find(&mut self, find: Option<String>) {
        let before = self.picked().map(|name| name.name.clone());
        let start = find.as_deref().map(only_letters).unwrap_or_default();
        self.find = find;
        if start.is_empty() {
            self.go_to(|name| Some(name) == before.as_deref());
        } else {
            self.go_to(|name| only_letters(name).starts_with(&start));
        }
    }
}

fn only_letters(name: &str) -> String {
    let letters = name.chars().filter(|c| c.is_ascii_alphanumeric());
    letters.map(|c| c.to_ascii_lowercase()).collect()
}

impl<'a> Menu<'a> {
    fn new(syncing: &'a Syncing<'a>) -> io::Result<Self> {
        let mut menu = Menu {
            syncing,
            choices: Vec::new(),
            tasks: Vec::new(),
            is_old: true,
            at: 0,
            list: None,
            news: None,
            done: Vec::new(),
        };
        menu.look()?;
        Ok(menu)
    }

    /// What is chosen by now.
    fn look(&mut self) -> io::Result<()> {
        let setup = self.syncing.setup;
        let choices = PARTS
            .into_iter()
            .map(|part| Ok((part, setup.choice(part)?)));
        self.choices = choices.collect::<io::Result<_>>()?;
        self.is_old = true;
        Ok(())
    }

    /// Asks git, which takes a moment. So the menu is there before that.
    fn look_at_tasks(&mut self) {
        let Syncing {
            setup,
            system,
            apps,
        } = *self.syncing;
        self.tasks = match last_known(setup, system, apps) {
            Ok(status) => tasks(setup.is_set_up(), &status, SystemTime::now()),
            Err(error) => vec![Task {
                label: "Sync",
                state: "can't tell how things are".to_string(),
                about: error.to_string(),
                run: Run::Status,
            }],
        };
        self.is_old = false;
        self.at = self.at.min(self.choices.len() + self.tasks.len() - 1);
    }

    fn run(&mut self, screen: &mut dyn Screen, person: &mut dyn Person) -> io::Result<()> {
        loop {
            self.draw(screen)?;
            if self.is_old && self.list.is_none() {
                self.look_at_tasks();
                self.draw(screen)?;
            }
            let key = match screen.key() {
                Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => return Ok(()),
                key => key?,
            };
            if key == Key::Resized {
                continue;
            }
            let news = self.news.take();
            if self.list.is_none() {
                if self.at_top(key, screen, person)? {
                    return Ok(());
                }
            } else if matches!(news, Some(News::Done(_))) && key == Key::Enter {
                // They have read it. It isn't to be done once more.
                self.list = None;
            } else if !(matches!(news, Some(News::Failed(_))) && key == Key::Enter) {
                self.in_list(key, screen, person)?;
            }
        }
    }

    fn draw(&self, screen: &mut dyn Screen) -> io::Result<()> {
        let rows = self.rows(screen.size(), screen.colors());
        screen.draw(&rows)
    }

    /// True to leave.
    fn at_top(
        &mut self,
        key: Key,
        screen: &mut dyn Screen,
        person: &mut dyn Person,
    ) -> io::Result<bool> {
        let count = self.choices.len() + self.tasks.len();
        match key {
            Key::Esc | Key::Letter('q') => return Ok(true),
            Key::Enter | Key::Right => match self.choices.get(self.at) {
                Some(_) => self.open_list(),
                None => self.start(self.tasks[self.at - self.choices.len()].run, screen, person)?,
            },
            key => self.at = moved(self.at, count, key),
        }
        Ok(false)
    }

    fn open_list(&mut self) {
        let (part, choice) = &self.choices[self.at];
        let mut list = List {
            part,
            names: self.names(part),
            find: None,
            at: 0,
            installs: None,
        };
        let now = choice.now().or(part.default);
        list.go_to(|name| Some(name) == now);
        self.list = Some(list);
    }

    /// All there is to choose from now.
    fn names(&self, part: &Part) -> Vec<Name> {
        let choice = self.choice(part);
        let has_shared = choice.shared.is_some() || part.default.is_some();
        let mut names = part.names();
        // Only then there is something to go back to.
        if choice.own.is_some() && has_shared && self.syncing.setup.is_shared() {
            names.insert(0, SHARED.to_string());
        }
        let names = names.into_iter().map(|name| Name {
            about: part.about(&self.meant(part, &name).unwrap_or_default()),
            is_here: self.missing(part, &name).is_empty(),
            name,
        });
        names.collect()
    }

    /// The tools that this choice takes and that aren't here.
    fn missing(&self, part: &Part, name: &str) -> Vec<&'static str> {
        let mut tools = part.tools(self.meant(part, name).as_deref());
        tools.retain(|tool| !self.syncing.system.has(tool));
        tools
    }

    /// The choice itself, also for `shared`.
    fn meant(&self, part: &Part, name: &str) -> Option<String> {
        if name != SHARED {
            return Some(name.to_string());
        }
        let shared = self.choice(part).shared.clone();
        shared.or(part.default.map(String::from))
    }

    fn choice(&self, part: &Part) -> &Choice {
        let (_, choice) = self
            .choices
            .iter()
            .find(|(other, _)| *other == part)
            .expect("all parts are in it");
        choice
    }

    fn in_list(
        &mut self,
        key: Key,
        screen: &mut dyn Screen,
        person: &mut dyn Person,
    ) -> io::Result<()> {
        let list = self.list.as_mut().expect("it's open");
        if list.installs.take().is_some() {
            return match key {
                Key::Enter | Key::Letter('y') => self.swap(screen, person),
                _ => Ok(()),
            };
        }
        let count = list.found().len();
        match (key, &mut list.find) {
            (Key::Enter | Key::Right, _) => return self.choose(screen, person),
            (Key::Esc | Key::Left, Some(_)) => list.set_find(None),
            (Key::Esc | Key::Left | Key::Letter('q'), None) => self.list = None,
            (Key::Backspace, Some(find)) => {
                let mut find = find.clone();
                find.pop();
                list.set_find(Some(find).filter(|find| !find.is_empty()));
            }
            (Key::Letter('/'), None) => list.set_find(Some(String::new())),
            (Key::Letter('j' | 'k' | ' '), None) => list.at = moved(list.at, count, key),
            (Key::Letter(letter), find) => {
                let find = find.clone().unwrap_or_default() + &letter.to_string();
                list.set_find(Some(find));
            }
            (key, _) => list.at = moved(list.at, count, key),
        }
        Ok(())
    }

    /// Switches to the one that is picked, or first asks whether to install it.
    fn choose(&mut self, screen: &mut dyn Screen, person: &mut dyn Person) -> io::Result<()> {
        let list = self.list.as_ref().expect("it's open");
        let Some(Name { name, .. }) = list.picked() else {
            return Ok(());
        };
        let missing = self.missing(list.part, name);
        if self.follows(list.part, name) && missing.is_empty() {
            self.news = Some(News::Done(vec![(
                None,
                format!("{name} is in use already"),
            )]));
            return Ok(());
        }
        // Without an installer, the swap says what to do.
        if missing.is_empty() || self.syncing.system.no_installer().is_some() {
            return self.swap(screen, person);
        }
        self.list.as_mut().expect("it's open").installs = Some(missing);
        Ok(())
    }

    /// Is it that of all machines, and this one has none of its own?
    fn follows(&self, part: &Part, name: &str) -> bool {
        let choice = self.choice(part);
        choice.own.is_none() && choice.shared.as_deref() == Some(name)
    }

    fn swap(&mut self, screen: &mut dyn Screen, person: &mut dyn Person) -> io::Result<()> {
        let list = self.list.as_ref().expect("it's open");
        let Some(Name { name, .. }) = list.picked() else {
            return Ok(());
        };
        let part = list.part;
        self.news = Some(News::Doing(format!("Switching to {name}…")));
        // Then it's only to be installed. To pick it by its name would have this machine keep it when
        // the others change.
        let name = if self.follows(part, name) {
            SHARED
        } else {
            name
        }
        .to_string();
        let command = format!("{} {name}", part.command);
        self.draw(screen)?;
        let mut aside = Aside {
            screen,
            person,
            command: &command,
            is_out: false,
        };
        let swapped = self.syncing.swap(part, &mut aside, &name);
        let is_out = aside.is_out;
        if is_out {
            person.say(&match &swapped {
                Ok(switched) => switched.to_string(),
                Err(error) => format!("one: {error}\n"),
            })?;
            screen.pause(BACK)?;
            screen.take()?;
        }
        self.look()?;
        // `shared` comes and goes, and what was installed is here now.
        let names = self.names(part);
        let now = self.choice(part).now().or(part.default).map(String::from);
        let list = self.list.as_mut().expect("it's open");
        list.names = names;
        list.go_to(|other| other == name || (name == SHARED && Some(other) == now.as_deref()));
        self.news = Some(match swapped {
            Ok(switched) => {
                self.done.retain(|(done, _)| !is_of(done, part));
                let mut lines = switched.lines();
                if is_out {
                    // They have just read all of it.
                    lines.truncate(1);
                } else {
                    self.done.push((command, switched.to_string()));
                }
                News::Done(lines)
            }
            Err(error) => News::Failed(error.to_string()),
        });
        Ok(())
    }

    /// Runs a command, with the usual screen all for it.
    fn start(
        &mut self,
        run: Run,
        screen: &mut dyn Screen,
        person: &mut dyn Person,
    ) -> io::Result<()> {
        let syncing = self.syncing;
        screen.give_back()?;
        person.say(&format!("{}\n", run.command()))?;
        let done = match run {
            Run::Init => syncing.init(person, None, false),
            Run::Pull => syncing.pull(person, Yes::Ask),
            Run::Push => syncing.push(person, Yes::Ask),
            Run::Status => status(syncing.setup, syncing.system, syncing.apps)
                .and_then(|status| person.say(&status.to_string())),
        };
        if let Err(error) = done {
            person.say(&format!("one: {error}\n"))?;
        }
        screen.pause(BACK)?;
        screen.take()?;
        self.look()
    }
}

/// Is this a command of that part? `one font size 14` isn't one of the font.
fn is_of(command: &str, part: &Part) -> bool {
    command
        .rsplit_once(' ')
        .is_some_and(|(command, _)| command == part.command)
}

fn moved(at: usize, count: usize, key: Key) -> usize {
    const PAGE: usize = 10;
    let last = count.saturating_sub(1);
    match key {
        Key::Up | Key::Letter('k') => at.saturating_sub(1),
        Key::Down | Key::Letter('j') => (at + 1).min(last),
        Key::PageUp => at.saturating_sub(PAGE),
        Key::PageDown => (at + PAGE).min(last),
        Key::Home => 0,
        Key::End => last,
        _ => at,
    }
}

/// The person, while the menu is there. Once there is something to say or to ask, all goes on on the
/// usual screen, where what an installer prints goes too.
struct Aside<'a> {
    screen: &'a mut dyn Screen,
    person: &'a mut dyn Person,
    command: &'a str,
    is_out: bool,
}

impl Aside<'_> {
    fn go_out(&mut self) -> io::Result<()> {
        if !self.is_out {
            self.is_out = true;
            self.screen.give_back()?;
            self.person.say(&format!("{}\n", self.command))?;
        }
        Ok(())
    }
}

impl Person for Aside<'_> {
    fn say(&mut self, text: &str) -> io::Result<()> {
        if text.is_empty() {
            return Ok(());
        }
        self.go_out()?;
        self.person.say(text)
    }

    fn is_there(&self) -> bool {
        self.person.is_there()
    }

    fn ask(&mut self, question: &str) -> io::Result<bool> {
        self.go_out()?;
        self.person.ask(question)
    }

    fn ask_or(&mut self, question: &str) -> io::Result<Answer> {
        self.go_out()?;
        self.person.ask_or(question)
    }
}
