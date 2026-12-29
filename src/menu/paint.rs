//! Text with colors in it, as a terminal gets it: how wide it is, and what a theme looks like.

use super::Colors;
use crate::core::{Color, Theme, visible};

pub const OFF: &str = "\x1b[0m";
pub const BOLD: &str = "\x1b[1m";
pub const DIM: &str = "\x1b[2m";
/// One of the terminal's own 16, so it fits any theme.
pub const ACCENT: &str = "\x1b[1;36m";
pub const GOOD: &str = "\x1b[32m";
pub const BAD: &str = "\x1b[31m";

/// The letters of a text, each with whether it's a part of `\x1b[...m`, which takes no room.
fn letters(text: &str) -> impl Iterator<Item = (char, bool)> {
    let mut escape = false;
    text.chars().map(move |c| {
        let hidden = escape || c == '\x1b';
        escape = hidden && !c.is_ascii_alphabetic();
        (c, hidden)
    })
}

pub fn width(text: &str) -> usize {
    letters(text).filter(|(_, hidden)| !hidden).count()
}

/// The text, or as much of it as there is room for, with "…" at its end.
pub fn clip(text: &str, room: usize) -> String {
    if width(text) <= room {
        return text.to_string();
    }
    let mut clipped = String::new();
    let mut left = room;
    for (c, hidden) in letters(text) {
        if hidden {
            clipped.push(c);
        } else if left > 1 {
            clipped.push(c);
            left -= 1;
        } else {
            break;
        }
    }
    if room > 0 {
        clipped.push('…');
    }
    clipped + OFF
}

/// The text in exactly this much room.
pub fn pad(text: &str, room: usize) -> String {
    let text = clip(text, room);
    let left = room - width(&text);
    text + &" ".repeat(left)
}

/// A line that may have something from a file in it, or from a server: that never gets to the
/// terminal as it is. Nor does a tab, which is as wide as it likes.
pub fn plain(line: &str) -> String {
    visible(&line.replace('\t', " "))
}

/// A plain text in lines, broken between words.
pub fn wrap(text: &str, room: usize) -> Vec<String> {
    let room = room.max(1);
    let mut lines = Vec::new();
    for line in text.lines().map(plain) {
        let mut now = String::new();
        for word in line.split(' ') {
            if !now.is_empty() && width(&now) + 1 + width(word) > room {
                lines.push(std::mem::take(&mut now));
            } else if !now.is_empty() {
                now.push(' ');
            }
            now += word;
            // An address, for one: it goes on in the next line.
            while width(&now) > room {
                let rest =
                    now.split_off(now.char_indices().nth(room).map_or(now.len(), |(at, _)| at));
                lines.push(std::mem::replace(&mut now, rest));
            }
        }
        lines.push(now);
    }
    lines
}

impl Colors {
    fn letters(self, color: Color) -> String {
        self.code(38, color)
    }

    fn behind(self, color: Color) -> String {
        self.code(48, color)
    }

    fn code(self, kind: u8, color: Color) -> String {
        match self {
            Colors::All => {
                let Color(red, green, blue) = color;
                format!("\x1b[{kind};2;{red};{green};{blue}m")
            }
            Colors::Many => format!("\x1b[{kind};5;{}m", nearest(color)),
            Colors::Sixteen => String::new(),
        }
    }
}

/// Of the 256 colors that most terminals have the one that is most like it. The first 16 are the
/// theme's own, so not those.
fn nearest(color: Color) -> u8 {
    let step = |at: u8| if at == 0 { 0 } else { 55 + 40 * at };
    let near = |part: u8| {
        (0..6)
            .min_by_key(|at| step(*at).abs_diff(part))
            .unwrap_or(0)
    };
    let Color(red, green, blue) = color;
    let (r, g, b) = (near(red), near(green), near(blue));
    let average = ((u16::from(red) + u16::from(green) + u16::from(blue)) / 3) as u8;
    let gray = (0..24u8)
        .min_by_key(|at| (8 + 10 * at).abs_diff(average))
        .unwrap_or(0);
    let level = 8 + 10 * gray;
    let far = |other: Color| {
        let part = |a: u8, b: u8| u32::from(a.abs_diff(b)).pow(2);
        part(red, other.0) + part(green, other.1) + part(blue, other.2)
    };
    if far(Color(level, level, level)) < far(Color(step(r), step(g), step(b))) {
        232 + gray
    } else {
        16 + 36 * r + 6 * g + b
    }
}

/// The colors of a theme as dots, 9 letters wide. Nothing in a terminal that can't show them.
pub fn swatch(theme: &Theme, colors: Colors) -> String {
    if colors == Colors::Sixteen {
        return String::new();
    }
    let [red, yellow, green, cyan, blue, magenta] = [1, 3, 2, 6, 4, 5].map(|at| theme.ansi[at]);
    // The last one is what most of the text has.
    let dots = [red, yellow, green, cyan, blue, magenta, theme.text];
    let dots = dots.map(|color| colors.letters(color) + "●");
    format!(
        "{} {} {OFF}",
        colors.behind(theme.background),
        dots.concat()
    )
}

/// A piece of a window with this theme. None in a terminal that can't show it.
pub fn preview(theme: &Theme, colors: Colors, room: usize) -> Option<Vec<String>> {
    if colors == Colors::Sixteen {
        return None;
    }
    let behind = colors.behind(theme.background);
    let plain = format!("{behind}{}", colors.letters(theme.text));
    let of = |at: usize, text: &str| format!("{}{text}{plain}", colors.letters(theme.ansi[at]));
    let [red, green, yellow, blue, magenta, cyan, gray] = [1, 2, 3, 4, 5, 6, 8];
    let selected = |text: &str| format!("{}{text}{plain}", colors.behind(theme.selection));
    let bar = |from: usize| (from..from + 8).map(|at| of(at, "███")).collect::<String>();
    let rows = [
        String::new(),
        format!(
            "{} {} {}",
            of(blue, "~/site"),
            of(magenta, "main"),
            of(yellow, "?")
        ),
        format!("{} cat hello.rs", of(green, "❯")),
        of(gray, "// Says hello"),
        format!(
            "{} {}(name: &{}) {{",
            of(magenta, "fn"),
            of(blue, "greet"),
            of(yellow, "str")
        ),
        format!("    {} times = {};", of(magenta, "let"), of(red, "3")),
        format!(
            "    {}({});",
            of(cyan, "println!"),
            of(green, "\"Hello, {name}\"")
        ),
        "}".to_string(),
        selected("This text is selected"),
        String::new(),
        bar(0),
        bar(8),
        String::new(),
    ];
    let row = |row: &String| format!("{plain}{}{OFF}", pad_on(&format!("  {row}"), room, &plain));
    Some(rows.iter().map(row).collect())
}

/// `pad`, where all of it has a color behind it.
fn pad_on(text: &str, room: usize, color: &str) -> String {
    let text = clip(text, room);
    let left = room - width(&text);
    format!("{text}{color}{}", " ".repeat(left))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_take_no_room() {
        let text = format!("{BOLD}nord{OFF} {}", GOOD.to_owned() + "here");
        assert_eq!(width(&text), 9);
        assert_eq!(width(&clip(&text, 6)), 6);
        assert_eq!(width(&pad(&text, 20)), 20);
        assert_eq!(clip("nord", 4), "nord");
        assert_eq!(clip("nord", 0), OFF);
    }

    #[test]
    fn breaks_between_words() {
        assert_eq!(wrap("one two three", 7), ["one two", "three"]);
        assert_eq!(wrap("a\n\nb", 7), ["a", "", "b"]);
        assert_eq!(
            wrap("see https://a.example", 8),
            ["see", "https://", "a.exampl", "e"]
        );
        assert_eq!(wrap("ab", 0), ["a", "b"]);
        assert_eq!(wrap("a\x1b[2Jb\tc", 20), ["a\\u{1b}[2Jb c"]);
    }

    #[test]
    fn colors_of_older_terminals() {
        assert_eq!(nearest(Color(0, 0, 0)), 16);
        assert_eq!(nearest(Color(255, 255, 255)), 231);
        assert_eq!(nearest(Color(255, 95, 0)), 202);
        assert_eq!(nearest(Color(30, 30, 30)), 234);
        for theme in Theme::all() {
            // A dark one stays one, and what is to be read stays apart from it.
            assert_ne!(
                nearest(theme.background),
                nearest(theme.text),
                "{}",
                theme.name
            );
        }
    }

    #[test]
    fn every_theme_is_as_wide_as_its_room() {
        for theme in Theme::all() {
            assert_eq!(width(&swatch(&theme, Colors::All)), 9);
            for room in [0, 1, 20, 50] {
                let rows = preview(&theme, Colors::Many, room).unwrap();
                assert!(rows.iter().all(|row| width(row) == room), "{room}");
            }
        }
        assert!(swatch(&Theme::all().next().unwrap(), Colors::Sixteen).is_empty());
    }
}
