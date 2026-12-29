//! The menu with a pretend terminal and a pretend system, in a throwaway home.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::process::{Command, ExitStatus};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;
use std::{env, fs, process};

use super::Key::{Backspace, Down, End, Enter, Esc, Home, Left, Letter, PageDown, Resized, Up};
use super::*;
use crate::core::{Answer, App, FONT, Look, Setup, System, TERMINAL, THEME, Took, defaults};

/// A home folder, with nothing in it.
struct Throwaway(PathBuf);

impl Throwaway {
    fn new() -> Self {
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        let count = COUNT.fetch_add(1, Ordering::Relaxed);
        let home = env::temp_dir().join(format!("one-menu-{}-{count}", process::id()));
        fs::create_dir_all(home.join(defaults::FOLDER)).unwrap();
        Throwaway(home)
    }

    fn setup(&self) -> Setup {
        Setup::in_home(&self.0)
    }
}

impl Drop for Throwaway {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Has every tool but these, until they are installed.
struct Pretend {
    missing: RefCell<Vec<&'static str>>,
    has_installer: bool,
}

impl Pretend {
    fn without(missing: &[&'static str]) -> Self {
        Pretend {
            missing: RefCell::new(missing.to_vec()),
            has_installer: true,
        }
    }
}

impl System for Pretend {
    fn has(&self, tool: &str) -> bool {
        !self.missing.borrow().contains(&tool)
    }

    fn run_within(&self, _: &mut Command, _: Duration) -> io::Result<Option<ExitStatus>> {
        panic!("the menu asks no server")
    }

    fn installer(&self) -> &'static str {
        "Pretend"
    }

    fn no_installer(&self) -> Option<String> {
        (!self.has_installer).then(|| "Get Pretend first".to_string())
    }

    fn install(&self, tools: &[String]) -> io::Result<()> {
        self.missing
            .borrow_mut()
            .retain(|tool| !tools.iter().any(|name| name == tool));
        Ok(())
    }
}

struct PretendApp;

impl App for PretendApp {
    fn name(&self) -> &'static str {
        "pretend"
    }

    fn has_font(&self) -> bool {
        true
    }

    fn take(&self, look: &Look, _: &dyn System) -> io::Result<Took> {
        if look.theme.name == "dracula" {
            return Err(io::Error::other("no vampires"));
        }
        Ok(Took::new(format!("has {}", look.theme.name)))
    }
}

/// A terminal with someone who types these keys, and then closes the window.
struct Typed {
    keys: VecDeque<Key>,
    size: (usize, usize),
    colors: Colors,
    /// All that was on the screen, without colors.
    frames: Vec<String>,
    is_ours: bool,
    pauses: usize,
}

impl Typed {
    fn new(keys: &[Key]) -> Self {
        Typed {
            keys: keys.iter().copied().collect(),
            size: (80, 24),
            colors: Colors::All,
            frames: Vec::new(),
            is_ours: true,
            pauses: 0,
        }
    }

    fn last(&self) -> &str {
        self.frames.last().unwrap()
    }

    /// The name in the row that is picked.
    fn picked(&self) -> &str {
        let row = self.last().lines().find_map(|row| row.strip_prefix("❯ "));
        row.unwrap_or_else(|| panic!("{}", self.last()))
            .trim_start_matches(['●', ' '])
            .split(' ')
            .next()
            .unwrap()
    }
}

/// The row as one sees it. There may be colors in it, and nothing else that a terminal obeys.
fn without_colors(row: &str) -> String {
    let mut pieces = row.split('\x1b');
    let first = pieces.next().unwrap_or_default().to_string();
    let row = pieces.fold(first, |text, piece| {
        let (color, rest) = piece.split_once('m').unwrap_or((piece, ""));
        let numbers = color.strip_prefix('[').unwrap_or("none");
        let is_color = numbers.chars().all(|c| c.is_ascii_digit() || c == ';');
        assert!(is_color, "{color:?} is no color");
        text + rest
    });
    assert!(!row.contains(char::is_control), "{row:?}");
    row
}

impl Screen for Typed {
    fn size(&self) -> (usize, usize) {
        self.size
    }

    fn colors(&self) -> Colors {
        self.colors
    }

    fn draw(&mut self, rows: &[String]) -> io::Result<()> {
        assert!(self.is_ours, "a command has the terminal");
        let rows: Vec<String> = rows.iter().map(|row| without_colors(row)).collect();
        let (columns, height) = self.size;
        assert!(rows.len() <= height, "{} rows in {height}", rows.len());
        for row in &rows {
            assert!(
                row.chars().count() <= columns,
                "wider than {columns}: {row}"
            );
        }
        self.frames.push(rows.join("\n"));
        Ok(())
    }

    fn key(&mut self) -> io::Result<Key> {
        self.keys
            .pop_front()
            .ok_or(io::ErrorKind::UnexpectedEof.into())
    }

    fn give_back(&mut self) -> io::Result<()> {
        self.is_ours = false;
        Ok(())
    }

    fn take(&mut self) -> io::Result<()> {
        self.is_ours = true;
        Ok(())
    }

    fn pause(&mut self, _: &str) -> io::Result<()> {
        assert!(!self.is_ours);
        self.pauses += 1;
        Ok(())
    }
}

/// Keeps what was said, and says yes.
#[derive(Default)]
struct Listener(String);

impl Person for Listener {
    fn say(&mut self, text: &str) -> io::Result<()> {
        self.0 += text;
        Ok(())
    }

    fn is_there(&self) -> bool {
        true
    }

    fn ask(&mut self, question: &str) -> io::Result<bool> {
        self.say(question)?;
        Ok(true)
    }

    fn ask_or(&mut self, question: &str) -> io::Result<Answer> {
        panic!("only `one init` asks that: {question}")
    }
}

/// Opens the menu, and types. What was said on the usual screen.
fn run(home: &Throwaway, system: &Pretend, screen: &mut Typed) -> String {
    let setup = home.setup();
    let syncing = Syncing {
        setup: &setup,
        system,
        apps: &[&PretendApp],
    };
    let mut person = Listener::default();
    open(&syncing, screen, &mut person).unwrap();
    assert!(!screen.is_ours, "the terminal is given back at the end");
    person.0
}

/// The same, with all tools there.
fn typed(keys: &[Key]) -> Typed {
    let mut screen = Typed::new(keys);
    run(&Throwaway::new(), &Pretend::without(&[]), &mut screen);
    screen
}

fn letters(text: &str) -> Vec<Key> {
    text.chars().map(Letter).collect()
}

#[test]
fn a_size_that_nobody_chose_is_not_missing() {
    let screen = typed(&[]);
    let row = |label| screen.last().lines().find(|row| row.contains(label));
    let size = row("Font size").unwrap();
    assert!(size.ends_with("as your terminal has it"), "{size}");
}

#[test]
fn every_part_is_there_and_opens() {
    for (at, part) in PARTS.into_iter().enumerate() {
        let mut keys = vec![Down; at];
        keys.push(Enter);
        let screen = typed(&keys);
        let top = &screen.frames[1];
        let labels = top
            .lines()
            .map(|row| row.chars().skip(2).take(14).collect::<String>());
        let is_there = labels
            .into_iter()
            .any(|label| label.trim_end().to_lowercase() == part.word);
        assert!(is_there, "{}: {top}", part.word);
        assert!(screen.last().contains(&format!("one › {}", part.word)));
        let names = part.names();
        assert!(
            names.iter().any(|name| name == screen.picked()),
            "{}",
            screen.last()
        );
    }
}

#[test]
fn keys_move_through_the_list() {
    let picked = |keys: &[Key]| typed(&[&[Enter], keys].concat()).picked().to_string();
    let names = THEME.names();
    let at = names.iter().position(|name| *name == picked(&[])).unwrap();
    assert_eq!(picked(&[Down, Letter('j'), Up]), names[at + 1]);
    assert_eq!(picked(&[Home, Up, Letter('k')]), names[0]);
    assert_eq!(picked(&[Home, PageDown, Letter('j')]), names[11]);
    // It scrolls, and stays at its end.
    assert_eq!(&picked(&[End, Down, PageDown]), names.last().unwrap());
}

#[test]
fn typing_narrows_the_list() {
    let screen = |text: &str, more: &[Key]| typed(&[&[Enter], &letters(text)[..], more].concat());
    let found = screen("tokyo n", &[]);
    assert_eq!(found.picked(), "tokyo-night");
    assert!(!found.last().contains("nord"), "{}", found.last());
    // What starts with it comes before what only has it in it.
    assert_eq!(screen("nord", &[]).picked(), "nord");
    // After the first letter, j, k and q are letters too.
    assert_eq!(screen("tokyo", &[]).picked(), screen("/tok", &[]).picked());
    let none = screen("nothing like it", &[Enter, Down]);
    assert!(
        none.last().contains("none has that in its name"),
        "{}",
        none.last()
    );
    // Esc shows all again, and then goes back.
    let all = screen("nord", &[Esc]);
    assert_eq!(all.picked(), "nord");
    assert!(all.last().contains("tokyo-night") || all.last().contains("one-dark"));
    assert!(screen("nord", &[Esc, Esc]).last().contains("Theme"));
    assert_eq!(screen("nordx", &[Backspace]).picked(), "nord");
}

#[test]
fn a_swap_is_what_the_command_does() {
    let (home, by_command) = (Throwaway::new(), Throwaway::new());
    let system = Pretend::without(&[]);
    let mut screen = Typed::new(&[&[Enter], &letters("nord")[..], &[Enter]].concat());
    let said = run(&home, &system, &mut screen);

    let setup = by_command.setup();
    let syncing = Syncing {
        setup: &setup,
        system: &system,
        apps: &[&PretendApp],
    };
    let switched = syncing
        .swap(&THEME, &mut Listener::default(), "nord")
        .unwrap();
    assert_eq!(
        home.setup().choice(&THEME).unwrap(),
        setup.choice(&THEME).unwrap()
    );
    assert_eq!(home.setup().choice(&THEME).unwrap().now(), Some("nord"));
    // It says so in the menu, and once more when the menu is gone.
    assert!(screen.last().contains("has nord"), "{}", screen.last());
    assert_eq!(said, format!("one theme nord\n{switched}\n"));
    assert_eq!(screen.pauses, 0);
}

#[test]
fn goes_back_to_that_of_all_machines() {
    let home = Throwaway::new();
    let setup = home.setup();
    fs::create_dir_all(&setup.folder).unwrap();
    fs::write(setup.folder.join("theme"), "tokyo-night\n").unwrap();
    // As if it synced: the menu then says why it can't tell more.
    fs::create_dir_all(&setup.repo).unwrap();
    // `shared` is there right after the swap, and not without one.
    let nord = [&[Enter], &letters("nord")[..], &[Enter]].concat();
    let mut screen = Typed::new(&[&nord[..], &[Esc, Home]].concat());
    run(&home, &Pretend::without(&[]), &mut screen);
    assert_eq!(screen.picked(), "shared");
    assert!(
        screen.last().contains("Goes back to what"),
        "{}",
        screen.last()
    );
    let mut screen = Typed::new(&[Enter, Home, Enter, Down, Home]);
    run(&home, &Pretend::without(&[]), &mut screen);
    assert_ne!(screen.picked(), "shared");
    assert_eq!(setup.choice(&THEME).unwrap().own, None);
}

#[test]
fn nothing_from_a_file_gets_to_the_terminal_as_it_is() {
    let home = Throwaway::new();
    let setup = home.setup();
    fs::create_dir_all(&setup.folder).unwrap();
    for synced in [false, true] {
        if synced {
            fs::create_dir_all(&setup.repo).unwrap();
        }
        for part in PARTS {
            let bad = "nord\x1b]0;title\x07\x1b[2J\u{202e}\tx\n";
            fs::write(setup.folder.join(part.file), bad).unwrap();
        }
        for at in 0..PARTS.len() {
            // The part, its list, a swap, and then `shared`, with what that is.
            let down = vec![Down; at];
            let keys = [&down[..], &[Enter, End, Enter, Up, Home, Enter, Esc]].concat();
            // `draw` looks at each row.
            let mut screen = Typed::new(&keys);
            run(&home, &Pretend::without(&[]), &mut screen);
            let first = &screen.frames[0];
            assert!(first.contains("nord\\u{1b}]0;"), "{first}");
        }
    }
}

#[test]
fn only_the_last_swap_of_a_part_is_said_at_the_end() {
    let mut keys = [&[Enter], &letters("nord")[..], &[Enter, Esc]].concat();
    keys.extend(
        [
            &letters("vesper")[..],
            &[Enter, Enter, Down, Down, Enter, Enter],
        ]
        .concat(),
    );
    let said = run(
        &Throwaway::new(),
        &Pretend::without(&[]),
        &mut Typed::new(&keys),
    );
    let commands: Vec<&str> = said
        .lines()
        .filter(|line| line.starts_with("one "))
        .collect();
    assert_eq!(commands, ["one theme vesper", "one font size 8"]);
}

#[test]
fn asks_before_it_installs() {
    let hack = [&[Down, Enter], &letters("hack")[..], &[Enter]].concat();
    let home = Throwaway::new();
    let system = Pretend::without(&["hack-nerd-font"]);
    let run = |more: &[Key]| {
        let mut screen = Typed::new(&[&hack[..], more].concat());
        let said = run(&home, &system, &mut screen);
        (screen, said)
    };
    for no in [&[][..], &[Esc], &[Down], &[Letter('n')], &[Left]] {
        let (screen, said) = run(no);
        assert!(
            screen
                .frames
                .iter()
                .any(|frame| frame.contains("Pretend can install it now"))
        );
        assert_eq!(said, "");
        assert!(!system.has("hack-nerd-font"));
        assert_eq!(home.setup().choice(&FONT).unwrap().own, None);
    }
    // What an installer shows is for the usual screen.
    let (screen, said) = run(&[Enter]);
    assert!(said.starts_with("one font hack\nHack isn't here yet. Pretend installs it now\n"));
    assert_eq!(said.matches("one font hack").count(), 1, "{said}");
    assert_eq!(screen.pauses, 1);
    assert_eq!(home.setup().choice(&FONT).unwrap().now(), Some("hack"));
    assert!(
        screen.last().contains("back to the menu"),
        "{}",
        screen.last()
    );
}

#[test]
fn a_terminal_app_says_what_it_is() {
    let home = Throwaway::new();
    let system = Pretend::without(&["ghostty"]);
    let at = PARTS.iter().position(|part| **part == TERMINAL).unwrap();
    let mut screen = Typed::new(&[&vec![Down; at][..], &[Enter, Down]].concat());
    run(&home, &system, &mut screen);
    let has = |frame: &str, words: &[&str]| {
        for text in words {
            assert!(frame.contains(text), "no {text:?}: {frame}");
        }
    };
    // The first is from before git has said anything.
    let frames = &screen.frames[1..];
    let row = "Terminal      apple";
    has(&frames[at], &[row, "The app that your windows are in."]);
    has(
        &frames[at + 1],
        &["● apple", "Apple's Terminal", "In use", "not here"],
    );
    has(
        &frames[at + 2],
        &["Ghostty", "installs: ghostty", "A free app."],
    );
}

#[test]
fn installs_that_of_all_machines_without_making_it_its_own() {
    let home = Throwaway::new();
    let setup = home.setup();
    fs::create_dir_all(&setup.folder).unwrap();
    fs::write(setup.folder.join("font"), "hack\n").unwrap();
    let system = Pretend::without(&["hack-nerd-font"]);
    let mut screen = Typed::new(&[Down, Enter, Enter, Enter]);
    let said = run(&home, &system, &mut screen);
    assert!(
        said.starts_with("one font shared\nHack isn't here yet"),
        "{said}"
    );
    assert!(system.has("hack-nerd-font"));
    assert_eq!(screen.picked(), "hack");
    // Once it's here, there is nothing to do.
    let mut screen = Typed::new(&[Down, Enter, Enter]);
    assert_eq!(run(&home, &system, &mut screen), "");
    assert!(
        screen.last().contains("hack is in use already"),
        "{}",
        screen.last()
    );
    assert_eq!(setup.choice(&FONT).unwrap().own, None);
}

#[test]
fn says_what_went_wrong() {
    // One app of several, as the command does.
    let screen = typed(&[&[Enter], &letters("dracula")[..], &[Enter]].concat());
    assert!(
        screen.last().contains("failed: no vampires"),
        "{}",
        screen.last()
    );

    let system = Pretend {
        has_installer: false,
        ..Pretend::without(&["hack-nerd-font"])
    };
    let mut screen = Typed::new(&[&[Down, Enter], &letters("hack")[..], &[Enter]].concat());
    let home = Throwaway::new();
    run(&home, &system, &mut screen);
    assert!(
        screen.last().contains("That didn't work"),
        "{}",
        screen.last()
    );
    assert!(
        screen.last().contains("Get Pretend first"),
        "{}",
        screen.last()
    );
    assert_eq!(home.setup().choice(&FONT).unwrap().own, None);
}

#[test]
fn leaves_with_q_and_esc() {
    for leave in [Letter('q'), Esc] {
        let screen = typed(&[Enter, leave, leave, Enter]);
        assert_eq!(screen.keys, [Enter], "it goes back, and then it's over");
    }
}

#[test]
fn fits_in_any_window() {
    let hack = [&[Down, Enter], &letters("hack")[..], &[Enter, Enter, Enter]].concat();
    let theme = [&[
        Resized, Enter, Down, Enter, Resized, Down, Enter, Enter, End,
    ][..]]
    .concat();
    for keys in [hack, theme] {
        for columns in [1, 9, 30, 71, 72, 200] {
            for height in [1, 2, 3, 7, 8, 24, 60] {
                for colors in [Colors::Sixteen, Colors::All] {
                    let mut screen = Typed::new(&keys);
                    (screen.size, screen.colors) = ((columns, height), colors);
                    // `draw` looks at each row.
                    run(
                        &Throwaway::new(),
                        &Pretend::without(&["hack-nerd-font"]),
                        &mut screen,
                    );
                    let sign = screen.frames.iter().all(|frame| frame.contains('❯'));
                    assert!(
                        sign || columns == 1,
                        "nothing is picked in {columns}x{height}"
                    );
                }
            }
        }
    }
}

#[test]
fn a_question_is_seen_in_a_small_window() {
    let keys = [&[Down, Enter], &letters("hack")[..], &[Enter]].concat();
    let mut screen = Typed::new(&keys);
    screen.size = (50, 12);
    run(
        &Throwaway::new(),
        &Pretend::without(&["hack-nerd-font"]),
        &mut screen,
    );
    assert!(
        screen.last().contains("Pretend can install it now"),
        "{}",
        screen.last()
    );
    assert!(
        screen.last().contains("Enter install it and switch"),
        "{}",
        screen.last()
    );
}

#[test]
fn a_theme_that_cant_be_shown() {
    let mut screen = Typed::new(&[Enter]);
    screen.colors = Colors::Sixteen;
    run(&Throwaway::new(), &Pretend::without(&[]), &mut screen);
    assert!(
        screen.last().contains("only 16 colors"),
        "{}",
        screen.last()
    );
    assert!(!screen.last().contains("hello.rs"), "{}", screen.last());
}

#[test]
fn a_prompt_shows_what_it_looks_like() {
    let at = PARTS
        .into_iter()
        .position(|part| part.word == "prompt")
        .unwrap();
    let screen = typed(&[&vec![Down; at][..], &[Enter]].concat());
    assert!(screen.last().contains("site"), "{}", screen.last());
}

#[test]
fn a_command_gets_the_usual_screen() {
    // The last row, on a machine that isn't set up.
    let home = Throwaway::new();
    fs::remove_dir_all(home.0.join(defaults::FOLDER)).unwrap();
    let mut screen = Typed::new(&[End]);
    run(&home, &Pretend::without(&[]), &mut screen);
    assert!(screen.last().contains("❯ Set up"), "{}", screen.last());
    assert!(screen.last().contains("one init"), "{}", screen.last());
}
