//! What the menu looks like, in any size: the rows to pick from, and more about the one that is
//! picked, beside them or below.

use super::paint::{
    ACCENT, BAD, BOLD, DIM, GOOD, OFF, clip, pad, plain, preview, swatch, width, wrap,
};
use super::{Colors, List, Menu, Name, News};
use crate::core::{SHARED, SIZE, Shows, Theme};

/// From this width on, what there is to say about a choice is beside the list.
const WIDE: usize = 72;
/// The list then: a theme's name, and its colors.
const LIST: usize = 36;
/// No wider than this, so that it's easy to read.
const TEXT: usize = 76;

impl Menu<'_> {
    pub(super) fn rows(&self, (columns, height): (usize, usize), colors: Colors) -> Vec<String> {
        let (mut head, mut foot) = (vec![self.title(columns)], vec![self.keys()]);
        match height {
            0 => return Vec::new(),
            1..3 => (head, foot) = (vec![], vec![]),
            3..8 => head.clear(),
            _ => {
                head.push(String::new());
                foot.insert(0, String::new());
            }
        }
        let body = height - head.len() - foot.len();
        let mut is_beside = self.list.is_some() && columns >= WIDE;
        let mut more = Vec::new();
        if is_beside {
            more = self.more((columns - LIST - 2).min(TEXT), colors);
            // What came of a swap can be long, and there may be something in it to do.
            is_beside = self.news.is_none() || more.len() <= body;
        }
        if !is_beside {
            more = self.more(columns.saturating_sub(2).min(TEXT), colors);
        }
        let (rows, at) = self.choices_shown(if is_beside { LIST } else { columns }, colors);
        let mut shown = if is_beside {
            let more = cut(more, body);
            let rows = window(rows, at, body);
            let line = |at: usize| {
                let row = rows.get(at).map_or("", |row| row);
                let more = more.get(at).map_or("", |line| line);
                format!("{}{OFF}  {more}", pad(row, LIST))
            };
            (0..body).map(line).collect()
        } else {
            // Something new has to be seen. All else gives way to the list in a small window.
            let least = match (self.is_news(), body) {
                (true, _) => 1,
                (false, 0..8) => body,
                (false, _) => rows.len().min(body / 2),
            };
            let below = (more.len() + 1).min(body - least.min(body));
            let mut shown = window(rows, at, body - below);
            if below > 0 {
                shown.push(String::new());
                shown.extend(cut(more, below - 1).iter().map(|line| format!("  {line}")));
            }
            shown.resize(body, String::new());
            shown
        };
        shown.splice(0..0, head);
        shown.extend(foot);
        shown.iter().map(|row| clip(row, columns)).collect()
    }

    fn is_news(&self) -> bool {
        self.news.is_some()
            || self
                .list
                .as_ref()
                .is_some_and(|list| list.installs.is_some())
    }

    fn title(&self, columns: usize) -> String {
        let Some(list) = &self.list else {
            return format!(" {ACCENT}one{OFF}  {DIM}What your terminal is made of{OFF}");
        };
        let (found, all) = (list.found().len(), list.names.len());
        let left = format!(
            " {ACCENT}one{OFF} {DIM}›{OFF} {BOLD}{}{OFF}",
            list.part.word
        );
        let right = match &list.find {
            Some(find) => format!("find: {BOLD}{find}▏{OFF} {found} of {all} "),
            None if all > 10 => format!("{DIM}type to find one of {all} {OFF}"),
            None => String::new(),
        };
        let gap = columns.saturating_sub(width(&left) + width(&right)).max(2);
        left + &" ".repeat(gap) + &right
    }

    /// Which keys do something now.
    fn keys(&self) -> String {
        let keys: &[(&str, &str)] = match (&self.list, &self.news) {
            (_, Some(News::Doing(_))) => &[],
            (Some(_), Some(News::Done(_))) => {
                &[("Enter", "back to the menu"), ("↑↓", "pick another")]
            }
            (Some(_), Some(News::Failed(_))) => &[("↑↓", "pick another"), ("Esc", "back")],
            (
                Some(List {
                    installs: Some(_), ..
                }),
                _,
            ) => &[("Enter", "install it and switch"), ("Esc", "leave it")],
            (Some(List { find: Some(_), .. }), _) => &[
                ("↑↓", "move"),
                ("Enter", "switch to it"),
                ("Esc", "show all again"),
            ],
            (Some(_), _) => &[("↑↓", "move"), ("Enter", "switch to it"), ("Esc", "back")],
            (None, _) if self.at < self.choices.len() => &[
                ("↑↓", "move"),
                ("Enter", "see all and switch"),
                ("q", "leave"),
            ],
            (None, _) => &[("↑↓", "move"), ("Enter", "start it"), ("q", "leave")],
        };
        let keys = keys
            .iter()
            .map(|(key, what)| format!(" {BOLD}{key}{OFF} {DIM}{what}{OFF}"));
        keys.collect::<Vec<_>>().join("  ")
    }

    /// The rows to pick from, and which of them is picked.
    fn choices_shown(&self, columns: usize, colors: Colors) -> (Vec<String>, usize) {
        match &self.list {
            Some(list) => (self.names_shown(list, colors), list.at),
            None => self.top_shown(columns, colors),
        }
    }

    fn top_shown(&self, columns: usize, colors: Colors) -> (Vec<String>, usize) {
        const LABEL: usize = 14;
        let row = |at: usize, label: &str, state: &str| {
            let (sign, label) = picked(at == self.at, label);
            let state = clip(state, columns.saturating_sub(LABEL + 2));
            format!("{sign}{}{state}", pad(&label, LABEL))
        };
        let mut rows = Vec::new();
        for (at, (part, choice)) in self.choices.iter().enumerate() {
            let now = choice.now().or(part.default).map(plain);
            let state = match (&now, Theme::named(now.as_deref().unwrap_or_default())) {
                (Some(now), Ok(theme)) if columns >= 48 => {
                    format!("{}{}", pad(now, 22), swatch(&theme, colors))
                }
                (Some(now), _) => now.clone(),
                // Then nothing is missing: the terminal app has a size in any case.
                (None, _) if **part == SIZE => format!("{DIM}as your terminal has it{OFF}"),
                (None, _) => format!("{DIM}not chosen yet{OFF}"),
            };
            rows.push(row(at, &capital(part.word), &state));
        }
        let mut at = self.at;
        if !self.tasks.is_empty() {
            at += usize::from(at >= rows.len());
            rows.push(String::new());
        }
        for (number, task) in self.tasks.iter().enumerate() {
            rows.push(row(self.choices.len() + number, task.label, &task.state));
        }
        (rows, at)
    }

    fn names_shown(&self, list: &List, colors: Colors) -> Vec<String> {
        const NAME: usize = 21;
        let choice = self.choice(list.part);
        let now = choice.now().or(list.part.default);
        let mut rows = Vec::new();
        for (at, name) in list.found().into_iter().enumerate() {
            let (sign, label) = picked(at == list.at, &name.name);
            let dot = if Some(name.name.as_str()) == now {
                format!("{GOOD}●{OFF} ")
            } else {
                "  ".to_string()
            };
            let more = match &name.about.shows {
                Shows::Theme(theme) => swatch(theme, colors),
                _ if !name.is_here => format!("{DIM}not here{OFF}"),
                _ => String::new(),
            };
            rows.push(format!("{sign}{dot}{}{more}", pad(&label, NAME)));
        }
        if rows.is_empty() {
            rows.push(format!("  {DIM}none has that in its name{OFF}"));
        }
        rows
    }

    /// What there is to say now: what came of a swap, a question, or more about what is picked.
    fn more(&self, room: usize, colors: Colors) -> Vec<String> {
        match (&self.news, &self.list) {
            (Some(news), _) => self.news_shown(news, room),
            (None, None) => self.about_row(room),
            (None, Some(list)) => match (list.picked(), &list.installs) {
                (None, _) => Vec::new(),
                (Some(name), Some(tools)) => {
                    let title = titled(name);
                    let mut lines = wrap(&format!("{title} isn't on this machine yet."), room);
                    lines.push(String::new());
                    let with = self.syncing.system.installer();
                    lines.extend(wrap(
                        &format!(
                            "{with} can install it now, which may take a few minutes: {}",
                            tools.join(", ")
                        ),
                        room,
                    ));
                    lines.push(String::new());
                    lines.push(format!("{BOLD}Enter{OFF}  install it and switch"));
                    lines.push(format!("{BOLD}Esc{OFF}    leave all as it is"));
                    lines
                }
                (Some(name), None) => self.about_choice(list, name, room, colors),
            },
        }
    }

    fn news_shown(&self, news: &News, room: usize) -> Vec<String> {
        const APP: usize = 13;
        let said = match news {
            News::Doing(what) => return vec![what.clone()],
            News::Failed(why) => {
                let mut lines = vec![format!("{BAD}That didn't work{OFF}"), String::new()];
                lines.extend(wrap(why, room));
                return lines;
            }
            News::Done(said) => said,
        };
        let is_only_here = self.list.as_ref().is_some_and(|list| {
            let choice = self.choice(list.part);
            let shared = choice.shared.as_deref().or(list.part.default);
            choice.own.is_some() && choice.own.as_deref() != shared
        });
        let mut lines = Vec::new();
        for (at, (app, line)) in said.iter().enumerate() {
            if at == 1 {
                lines.push(String::new());
            }
            match app {
                None if at == 0 => {
                    let title = wrap(line, room).into_iter();
                    lines.extend(title.map(|line| format!("{BOLD}{line}{OFF}")));
                    // Before all else, as the rest may be long.
                    if is_only_here && self.syncing.setup.is_shared() {
                        let how = "To have it on all your machines: one push, or \"Send changes\" in the menu.";
                        lines.extend(wrap(how, room));
                    }
                }
                None => lines.extend(wrap(line, room)),
                Some(app) => {
                    for (at, line) in wrap(line, room.saturating_sub(APP)).iter().enumerate() {
                        let app = if at == 0 { app } else { "" };
                        lines.push(format!("{DIM}{app:<APP$}{OFF}{line}"));
                    }
                }
            }
        }
        lines
    }

    fn about_row(&self, room: usize) -> Vec<String> {
        let Some((part, choice)) = self.choices.get(self.at) else {
            let Some(task) = self.tasks.get(self.at - self.choices.len()) else {
                return Vec::new();
            };
            let mut lines = wrap(&task.state, room);
            lines.push(String::new());
            lines.extend(wrap(&task.about, room));
            lines.push(String::new());
            lines.push(same_as(task.run.command()));
            return lines;
        };
        let mut lines = wrap(part.about, room);
        if let Ok(now) = part.now(self.syncing.setup) {
            lines.extend(wrap(&format!("Now: {now}"), room));
        }
        lines.push(same_as(part.command));
        // A theme shows in its row already.
        if let Some(now) = choice.now().or(part.default)
            && let Shows::Prompt(sample) = part.about(now).shows
        {
            lines.push(String::new());
            lines.extend(sample_shown(sample));
        }
        lines
    }

    fn about_choice(&self, list: &List, row: &Name, room: usize, colors: Colors) -> Vec<String> {
        let (part, name) = (list.part, row.name.as_str());
        let choice = self.choice(part);
        let meant = self.meant(part, name).unwrap_or_default();
        let mut lines = vec![format!("{BOLD}{}{OFF}", titled(row))];
        let is_shared = self.syncing.setup.is_shared();
        let everyones = choice.shared.as_deref().or(part.default) == Some(name);
        let state = if name == SHARED {
            Some(format!(
                "Goes back to what your other machines have: {meant}"
            ))
        } else if choice.own.as_deref() == Some(name) && is_shared {
            Some("In use, on this machine only".to_string())
        } else if choice.now().or(part.default) == Some(name) {
            Some("In use".to_string())
        } else if everyones && is_shared {
            Some("Your other machines have it".to_string())
        } else {
            None
        };
        if let Some(state) = state {
            lines.extend(
                wrap(&state, room)
                    .iter()
                    .map(|line| format!("{GOOD}{line}{OFF}")),
            );
        }
        let missing = self.missing(part, name);
        if !missing.is_empty() {
            lines.extend(wrap(
                &format!(
                    "Not on this machine yet. Enter asks, and installs: {}",
                    missing.join(", ")
                ),
                room,
            ));
        }
        lines.push(String::new());
        match looks(&row.about.shows, room, colors) {
            Ok(looks) if !looks.is_empty() => {
                lines.extend(looks);
                lines.push(String::new());
            }
            Ok(_) => {}
            Err(why) => lines.extend(wrap(why, room)),
        }
        let text = row.about.text;
        lines.extend(wrap(
            if text.is_empty() && lines.len() < 4 {
                part.about
            } else {
                text
            },
            room,
        ));
        lines
    }
}

fn titled(name: &Name) -> &str {
    match name.about.title {
        // `shared` is another one tomorrow.
        title if !title.is_empty() && name.name != SHARED => title,
        _ => &name.name,
    }
}

/// What a choice looks like. Nothing for one that can't be shown. The error says why, if it's up to
/// this terminal.
fn looks(shows: &Shows, room: usize, colors: Colors) -> Result<Vec<String>, &'static str> {
    match shows {
        Shows::Nothing => Ok(Vec::new()),
        Shows::Theme(theme) => preview(theme, colors, room).ok_or(
            "This terminal shows only 16 colors, so you see a theme once you have switched to it.",
        ),
        Shows::Prompt(sample) => Ok(sample_shown(sample)),
    }
}

fn sample_shown(sample: &str) -> Vec<String> {
    sample.lines().map(|line| line.to_string() + OFF).collect()
}

fn same_as(command: &str) -> String {
    format!("{DIM}The same as typing:{OFF} {command}")
}

/// The sign before a row, and its label.
fn picked(is_picked: bool, label: &str) -> (String, String) {
    if is_picked {
        (format!("{ACCENT}❯{OFF} "), format!("{BOLD}{label}{OFF}"))
    } else {
        ("  ".to_string(), label.to_string())
    }
}

fn capital(word: &str) -> String {
    let mut letters = word.chars();
    let first = letters.next().map(|c| c.to_ascii_uppercase());
    first.into_iter().chain(letters).collect()
}

/// As many of the rows as there is room for, with the picked one in the middle where that goes.
fn window(rows: Vec<String>, at: usize, room: usize) -> Vec<String> {
    let start = at
        .saturating_sub(room / 2)
        .min(rows.len().saturating_sub(room));
    rows.into_iter().skip(start).take(room).collect()
}

/// The first lines. If there are more, that shows.
fn cut(mut lines: Vec<String>, room: usize) -> Vec<String> {
    if lines.len() > room {
        lines.truncate(room.saturating_sub(1));
        while lines.last().is_some_and(String::is_empty) {
            lines.pop();
        }
        if room > 0 {
            lines.push(format!("{DIM}…{OFF}"));
        }
    }
    lines
}
