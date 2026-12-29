//! herdr: the `[theme]` tables in its config.toml.
//!
//! herdr can't load a second file, so this is a part of the person's own. All else in it stays as
//! it is, and what they had in that part is kept in a copy beside it.

use std::env;
use std::fs::{self, DirBuilder, File};
use std::io::{self, ErrorKind};
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use super::{on_path, write};
use crate::core::{App, Look, System, Theme, Took};

/// The themes that herdr has itself, under the same names. Those it draws in more colors than a
/// terminal has.
const BUILT_IN: &[&str] = &[
    "catppuccin",
    "dracula",
    "gruvbox",
    "kanagawa",
    "nord",
    "one-dark",
    "rose-pine",
    "solarized",
    "tokyo-night",
    "vesper",
];

const UNCLEAR: &str =
    "can't tell which part is the theme, so it's left as it is. Is it valid TOML?";

/// The start of the line above our part.
const OURS: &str = "# From `one theme`, which writes the [theme] tables: ";

/// How long a running herdr may take to read its config again.
const PATIENCE: Duration = Duration::from_secs(5);

pub struct Herdr {
    config: PathBuf,
}

impl Herdr {
    /// herdr's config, where herdr itself looks for it.
    pub fn in_home(home: &Path) -> Self {
        let set = |name| {
            env::var_os(name)
                .filter(|value| !value.is_empty())
                .map(PathBuf::from)
        };
        Herdr {
            config: set("HERDR_CONFIG_PATH").unwrap_or_else(|| {
                set("XDG_CONFIG_HOME")
                    .unwrap_or_else(|| home.join(".config"))
                    .join("herdr/config.toml")
            }),
        }
    }
}

impl Herdr {
    /// Would herdr take this as its config? It says so itself, without a look at the one in use.
    fn check(&self, config: &str, system: &dyn System) -> io::Result<()> {
        let folder = env::temp_dir().join(format!("one-herdr-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        // For this user only: a config may hold more than colors.
        DirBuilder::new().mode(0o700).create(&folder)?;
        let new = folder.join("config.toml");
        let said = folder.join("said");
        let takes = |config: &Path| -> io::Result<bool> {
            let output = File::create(&said)?;
            let mut check = Command::new("herdr");
            check
                .args(["config", "check"])
                .env("HERDR_CONFIG_PATH", config)
                .stdin(Stdio::null())
                .stdout(output.try_clone()?)
                .stderr(output);
            // A herdr that can't be asked doesn't say no.
            let ended = system.run_within(&mut check, PATIENCE);
            Ok(!matches!(ended, Ok(Some(status)) if !status.success()))
        };
        let good = || -> io::Result<bool> {
            fs::write(&new, config)?;
            if takes(&new)? {
                return Ok(true);
            }
            // It also says no to a mere setting that it doesn't know, which it then leaves out. If
            // it said so before, that isn't the theme's doing.
            let is_toml = !String::from_utf8_lossy(&fs::read(&said)?).contains("parse error");
            Ok(is_toml && !takes(&self.config)?)
        };
        let good = good();
        let _ = fs::remove_dir_all(&folder);
        if good? {
            return Ok(());
        }
        Err(io::Error::other(
            "herdr couldn't read it with the theme in it, so it's left as it is. See: herdr config check",
        ))
    }
}

impl App for Herdr {
    fn name(&self) -> &'static str {
        "herdr"
    }

    fn file(&self) -> Option<&Path> {
        Some(&self.config)
    }

    fn place(&self) -> Option<&'static str> {
        Some(".config/herdr/config.toml")
    }

    fn has_own_theme(&self, text: &str) -> bool {
        split(text).is_some_and(|(_, theme)| !is_ours(&theme))
    }

    fn without_theme(&self, text: &str) -> Option<String> {
        let (rest, _) = split(text)?;
        let rest = rest.trim_end();
        Some(if rest.is_empty() {
            String::new()
        } else {
            format!("{rest}\n")
        })
    }

    fn with_theme_of(&self, shared: &str, here: &str) -> Option<String> {
        let (_, theme) = split(here)?;
        // Keys such as `theme.name = 1` have to stay above all tables, and tables below all keys.
        let is_table = |piece: &&str| piece.trim_start().starts_with('[');
        let pieces = pieces(&theme)?;
        let tables = pieces.iter().position(is_table);
        let (keys, tables) = pieces.split_at(tables.unwrap_or(pieces.len()));
        let mut keys = keys.to_vec();
        // The line that says whose the table is goes with it.
        let mut ours = Vec::new();
        if !tables.is_empty() {
            while keys.last().is_some_and(|piece| {
                let line = piece.trim();
                line.is_empty() || line.starts_with('#')
            }) {
                ours.insert(0, keys.pop()?);
            }
        }
        let mut text = keys.concat();
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        text += shared;
        if !tables.is_empty() {
            text.truncate(text.trim_end().len());
            if !text.is_empty() {
                text += "\n\n";
            }
            text += ours.concat().trim_start_matches('\n');
            text += &tables.concat();
        }
        let is_same = self.without_theme(&text)? == self.without_theme(shared)?;
        is_same.then_some(text)
    }

    fn undo_theme(&self) -> Option<String> {
        Some(format!(
            "herdr's: take out all from the line that starts with \"{}\" to the end of {}",
            OURS.trim_end(),
            self.config.display()
        ))
    }

    fn can_read(&self, text: &str, system: &dyn System) -> bool {
        self.check(text, system).is_ok()
    }

    fn reload(&self, system: &dyn System) -> bool {
        let mut reload = Command::new("herdr");
        reload
            .args(["server", "reload-config"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        let reloaded = system.run_within(&mut reload, PATIENCE);
        matches!(reloaded, Ok(Some(status)) if status.success())
    }

    fn take(&self, look: &Look, system: &dyn System) -> io::Result<Took> {
        if !system.has("herdr") && !on_path("herdr") {
            return Ok(Took::new("not installed"));
        }
        let failed = |error: io::Error| {
            let message = format!("{}: {error}", self.config.display());
            io::Error::new(error.kind(), message)
        };
        let before = match fs::read_to_string(&self.config) {
            Ok(text) => text,
            // Not for a link to a file that is gone: that one is the person's to mend.
            Err(error)
                if error.kind() == ErrorKind::NotFound
                    && self.config.symlink_metadata().is_err() =>
            {
                String::new()
            }
            Err(error) => return Err(failed(error)),
        };
        let (rest, theirs) = split(&before).ok_or_else(|| failed(io::Error::other(UNCLEAR)))?;
        let part = part(&look.theme);
        let rest = rest.trim_end();
        let after = if rest.is_empty() {
            part
        } else {
            format!("{rest}\n\n{part}")
        };
        if after == before {
            return Ok(Took::new("has it already"));
        }

        self.check(&after, system).map_err(failed)?;
        let mut kept = None;
        if !is_ours(&theirs) {
            kept = Some(copy_aside(&self.config).map_err(failed)?);
        }
        write(&self.config, &after).map_err(failed)?;

        let took = Took::new(if self.reload(system) {
            "switched, open windows too"
        } else {
            "switched, from its next start"
        });
        Ok(match kept {
            Some(kept) => took.note(format!(
                "It had theme settings of your own. The file as it was: {}",
                kept.display()
            )),
            None => took,
        })
    }
}

/// Our part of the config.
fn part(theme: &Theme) -> String {
    let start = format!("{OURS}{}\n[theme]\n", theme.name);
    // The terminal's own background, so there is no bar behind the tabs.
    let background = "[theme.custom]\npanel_bg = \"reset\"\n";
    if BUILT_IN.contains(&theme.name) {
        return format!("{start}name = \"{}\"\n\n{background}", theme.name);
    }
    let Theme {
        background: back,
        text,
        ansi,
        ..
    } = theme;
    let [_, red, green, yellow, blue, magenta, cyan, ..] = ansi;
    let colors: String = [
        ("accent", *blue),
        ("text", *text),
        ("subtext0", text.mix(*back, 0.2)),
        ("overlay1", text.mix(*back, 0.35)),
        ("overlay0", text.mix(*back, 0.5)),
        ("surface1", back.mix(*text, 0.2)),
        ("surface0", back.mix(*text, 0.1)),
        ("surface_dim", back.mix(*text, 0.05)),
        ("active_row_bg", back.mix(*text, 0.1)),
        ("selection_bg", theme.selection),
        ("red", *red),
        ("green", *green),
        ("yellow", *yellow),
        ("blue", *blue),
        ("mauve", *magenta),
        ("teal", *cyan),
        ("peach", red.mix(*yellow, 0.5)),
    ]
    .iter()
    .map(|(name, color)| format!("{name} = \"{color}\"\n"))
    .collect();
    format!(
        "{start}name = \"{}\"\n\n{background}{colors}",
        nearest(theme)
    )
}

/// herdr's own theme with the most similar background. None of its colors are left to see, but
/// co-herdr takes the background for its own colors from it, as `reset` doesn't say which it is.
fn nearest(theme: &Theme) -> &'static str {
    let distance = |other: &Theme| theme.background.contrast(other.background);
    Theme::all()
        .filter(|other| BUILT_IN.contains(&other.name))
        .min_by(|a, b| distance(a).total_cmp(&distance(b)))
        .map_or("catppuccin", |theme| theme.name)
}

/// Is it empty, or one of our parts as we wrote it?
fn is_ours(part_there: &str) -> bool {
    let words = |text: &str| -> Vec<String> {
        let lines = text.lines().map(str::trim).filter(|line| !line.is_empty());
        lines.map(String::from).collect()
    };
    let there = words(part_there);
    there.is_empty() || Theme::all().any(|theme| words(&part(&theme)) == there)
}

/// The config without its theme, and its theme. None if that can't be told, as in what is no TOML.
fn split(config: &str) -> Option<(String, String)> {
    let (mut rest, mut theme) = (String::new(), String::new());
    // Comments and empty lines go with what comes after them.
    let mut waiting = String::new();
    let mut table = None;
    // Some editors start a file with an invisible mark, which would hide a [theme] right after it.
    let config = config.strip_prefix('\u{feff}').unwrap_or(config);
    for piece in pieces(config)? {
        let line = piece.trim();
        if line.starts_with(OURS) {
            theme += piece;
            continue;
        }
        if line.is_empty() || line.starts_with('#') {
            waiting += piece;
            continue;
        }
        let was_theme = table == Some("theme");
        let is_table = line.starts_with('[');
        if is_table {
            table = Some(first_key(line.trim_start_matches('['))?);
        }
        if table.map_or_else(|| first_key(line), Some)? == "theme" {
            // Those above the first of the theme's tables may be about anything.
            *(if was_theme { &mut theme } else { &mut rest }) += &waiting;
            theme += piece;
        } else {
            // A theme that is put between other tables brings an empty line of its own.
            let is_gap = was_theme && (rest.is_empty() || rest.ends_with("\n\n"));
            rest += if is_gap {
                waiting.trim_start_matches(['\r', '\n'])
            } else {
                &waiting
            };
            rest += piece;
        }
        waiting.clear();
    }
    Some((rest + &waiting, theme))
}

/// `theme` of `theme.custom]` and of `"theme" = 1`, but `theme.custom` of `"theme.custom" = 1`.
/// None if it is spelled with escapes: that may be any name.
fn first_key(text: &str) -> Option<&str> {
    let text = text.trim_start();
    if text.starts_with(['"', '\'']) {
        let end = end_of_string(text, 0)?;
        let key = &text[1..end - 1];
        return (text.starts_with('\'') || !key.contains('\\')).then_some(key);
    }
    let end = text.find(['.', '=', ']']).unwrap_or(text.len());
    Some(text[..end].trim_end())
}

/// The lines of a TOML file, where a value over several lines counts as one.
fn pieces(text: &str) -> Option<Vec<&str>> {
    let mut pieces = Vec::new();
    let (mut start, mut at, mut depth) = (0, 0, 0usize);
    while let Some(next) = text[at..].chars().next() {
        match next {
            '#' => {
                at += text[at..].find('\n').unwrap_or(text.len() - at);
                continue;
            }
            '"' | '\'' => {
                at = end_of_string(text, at)?;
                continue;
            }
            '[' | '{' => depth += 1,
            ']' | '}' => depth = depth.checked_sub(1)?,
            '\n' if depth == 0 => {
                pieces.push(&text[start..=at]);
                start = at + 1;
            }
            _ => {}
        }
        at += next.len_utf8();
    }
    if start < text.len() {
        pieces.push(&text[start..]);
    }
    (depth == 0).then_some(pieces)
}

/// Where the string that starts there is over.
fn end_of_string(text: &str, start: usize) -> Option<usize> {
    let quote = &text[start..=start];
    let long = quote.repeat(3);
    let is_long = text[start..].starts_with(&long);
    let end = if is_long { long.as_str() } else { quote };
    let mut at = start + end.len();
    loop {
        let rest = &text[at..];
        if rest.starts_with(end) {
            at += end.len();
            // Up to two quotes may stand right before the closing three.
            while is_long && text[at..].starts_with(quote) {
                at += 1;
            }
            return Some(at);
        }
        let next = rest.chars().next()?;
        if next == '\n' && !is_long {
            return None;
        }
        at += next.len_utf8();
        if next == '\\' && quote == "\"" {
            at += text[at..].chars().next()?.len_utf8();
        }
    }
}

/// Copies a file to a new name beside it.
fn copy_aside(file: &Path) -> io::Result<PathBuf> {
    let mut number = 1;
    loop {
        let mut name = file.as_os_str().to_owned();
        name.push(".before-one");
        if number > 1 {
            name.push(format!(".{number}"));
        }
        let copy = PathBuf::from(name);
        if copy.symlink_metadata().is_err() {
            fs::copy(file, &copy)?;
            return Ok(copy);
        }
        number += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_theme_however_it_is_written() {
        let config = r##"theme.name = "x"
"theme".auto_switch = false
onboarding = false # [theme]
themes = '[theme]'
[ui]
rows = [
["theme", { a = "]" }], # ]
[
"b"],
]
text = """
[theme]
a = "\""""
# about the theme

[ theme ] # mine
name = "nord"

# red
[theme.custom]
red = "#112233"

# about the sidebar
[ui.sidebar]
theme = 1
"##;
        let (rest, theme) = split(config).unwrap();
        assert_eq!(
            theme,
            r##"theme.name = "x"
"theme".auto_switch = false
[ theme ] # mine
name = "nord"

# red
[theme.custom]
red = "#112233"
"##
        );
        assert_eq!(
            rest,
            r##"onboarding = false # [theme]
themes = '[theme]'
[ui]
rows = [
["theme", { a = "]" }], # ]
[
"b"],
]
text = """
[theme]
a = "\""""
# about the theme

# about the sidebar
[ui.sidebar]
theme = 1
"##
        );
    }

    #[test]
    fn finds_the_theme_after_a_byte_order_mark() {
        let (rest, theme) = split("\u{feff}[theme]\nname = \"nord\"\n").unwrap();
        assert_eq!(
            (rest.as_str(), theme.as_str()),
            ("", "[theme]\nname = \"nord\"\n")
        );
    }

    #[test]
    fn the_rest_is_shared_and_the_theme_stays() {
        let herdr = Herdr {
            config: PathBuf::new(),
        };
        let nord = part(&Theme::named("nord").unwrap());
        let vesper = part(&Theme::named("vesper").unwrap());
        for theme in [
            nord.as_str(),
            vesper.as_str(),
            "",
            "[theme]\nname = \"x\"\n",
            "theme.name = \"x\"\n",
            "theme.name = \"x\"\n# mine\n[theme.custom]\ntext = \"#fff\"\n",
        ] {
            for shared in ["", "a = 1\n", "# top\na = 1\n\n[ui]\nb = 2\n# last\n"] {
                for old in ["", "[old]\nc = 1\n"] {
                    let here = if theme.starts_with('[') || theme.starts_with('#') {
                        format!("{old}\n{theme}")
                    } else {
                        format!("{theme}{old}")
                    };
                    let both = herdr.with_theme_of(shared, &here).unwrap();
                    assert_eq!(
                        herdr.without_theme(&both).unwrap().is_empty(),
                        shared.is_empty()
                    );
                    let words = |text: &str| {
                        let lines = text.lines().map(str::trim);
                        let mut lines: Vec<String> = lines
                            .filter(|l| !l.is_empty() && *l != "# mine")
                            .map(String::from)
                            .collect();
                        lines.sort();
                        lines
                    };
                    assert_eq!(words(&both), words(&format!("{shared}{theme}")), "{here}");
                }
            }
        }
        // Only the theme differs, so there is nothing to share.
        let text = |theme: &str| herdr.without_theme(&format!("a = 1\n\n{theme}"));
        assert_eq!(text(&nord), text(&vesper));
        assert_eq!(text(&nord), text(""));
    }

    #[test]
    fn a_dot_in_quotes_is_part_of_the_name() {
        let config = "\"theme.x\" = 1\n'theme.y' = 2\n[\"theme.z\"]\na = 1\n";
        assert_eq!(split(config).unwrap(), (config.into(), String::new()));
    }

    #[test]
    fn leaves_what_is_no_toml_or_not_clear() {
        for config in [
            "[\"th\\u0065me\"]",
            "\"th\\u0065me\".name = 1",
            "a = [",
            "a = ]",
            "a = \"b\n\"",
            "a = '''b",
        ] {
            assert_eq!(split(config), None, "{config}");
        }
    }

    #[test]
    fn knows_its_own_part_from_a_changed_one() {
        for theme in Theme::all() {
            let part = part(&theme);
            let (rest, theirs) = split(&format!("a = 1\n\n{part}")).unwrap();
            assert_eq!((rest.as_str(), is_ours(&theirs)), ("a = 1\n\n", true));
            assert!(!is_ours(&(part + "red = \"#112233\"\n")));
        }
    }

    #[test]
    fn a_theme_that_herdr_lacks_starts_from_one_as_dark() {
        let nearest_to = |name| nearest(&Theme::named(name).unwrap());
        assert_eq!(nearest_to("nordfox"), "nord");
        assert_eq!(nearest_to("gruvbox-material"), "gruvbox");
    }
}
