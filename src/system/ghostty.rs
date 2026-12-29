//! Ghostty: a theme file of our own, which the person's config names.
//!
//! Ghostty reads a theme first and the config after it, so all that the person sets wins over ours.
//! One that runs reads both again when it is told to, in all its windows, and that also works from
//! within herdr.

use std::env;
use std::fs;
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::terminal::{is_own_home, reaches_past_home};
use crate::apps::write;
use crate::core::defaults::{GHOSTTY, GHOSTTYS_OWN, STARTS, is_blank, put_last, put_start};
use crate::core::{App, Look, Setup, System, Took};

pub(super) const TOOL: &str = "ghostty";

/// Our theme's name. The same on every machine, as a config that names it may sync.
const NAME: &str = "one-terminal";
const THEME_FILE: &str = ".config/ghostty/themes/one-terminal";

/// The person's settings, in the order in which Ghostty reads them: the last wins. It doesn't get
/// what a shell sets, so not by XDG_CONFIG_HOME.
const CONFIGS: [&str; 4] = [
    ".config/ghostty/config",
    GHOSTTY,
    "Library/Application Support/com.mitchellh.ghostty/config",
    GHOSTTYS_OWN,
];

/// Its settings that ours always has too.
const COLORS: [&str; 7] = [
    "background",
    "foreground",
    "cursor-color",
    "cursor-text",
    "selection-background",
    "selection-foreground",
    "palette",
];
/// Those that it has once they are chosen.
const FONT: &str = "font-family";
const SIZE: &str = "font-size";

/// The first version that reads a `config.ghostty`. All from 1.2 on can be told to read it again:
/// an older one would end at that.
const OLDEST: (u32, u32) = (1, 3);

/// In the state folder, once their config names our theme, or came from another machine: whoever
/// takes that out wants it so, on all of them.
const NAMED: &str = "ghostty-named";

/// How long one that was just opened may take until it can be told something.
const START: Duration = Duration::from_secs(3);
const PATIENCE: Duration = Duration::from_secs(5);

pub struct Ghostty<'a> {
    setup: &'a Setup,
    /// The one of theirs that wins, or where it will be.
    config: PathBuf,
}

/// One of the person's files, and what it sets.
struct Config {
    file: PathBuf,
    settings: Vec<(String, String)>,
}

impl<'a> Ghostty<'a> {
    pub fn here(setup: &'a Setup) -> Self {
        let last = mains(&setup.home).pop();
        Ghostty {
            setup,
            config: last.unwrap_or_else(|| setup.home.join(GHOSTTY)),
        }
    }

    /// Has their config name our theme. If it's not to: why, for the person.
    fn name_ours(&self, look: &Look, notes: &mut Vec<String>) -> io::Result<Result<bool, String>> {
        let home = &self.setup.home;
        let mark = self.setup.state.join(NAMED);
        let mut mains = mains(home);
        let mut changed = false;
        if mains.is_empty() {
            let start = STARTS.iter().find(|start| start.file.path == GHOSTTY);
            put_start(self.setup, start.expect("it's one of them"))?;
            mains.push(home.join(GHOSTTY));
            changed = true;
        }
        self.put_template_away(notes)?;
        let configs = configs(home, &mains);
        let all = configs.iter().flat_map(|config| {
            let its = config.settings.iter();
            its.map(|(key, value)| (&config.file, key.as_str(), value.as_str()))
        });
        let theirs = all.clone().rfind(|(_, key, _)| *key == "theme");
        let named = theirs.is_some_and(|(_, _, name)| name == NAME);
        if !named {
            let line = format!("theme = {NAME}");
            let last = mains.last().expect("there is one by now");
            match theirs {
                Some((file, _, name)) if mark.exists() || !mains.contains(file) => {
                    return Ok(Err(format!(
                        "left as it is: {} has a theme of its own, {name}. For this one, write there: {line}",
                        file.display()
                    )));
                }
                None if mark.exists() => {
                    return Ok(Err(format!(
                        "left as it is: this line isn't in {} any more: {line}",
                        last.display()
                    )));
                }
                _ => {}
            }
            let text = fs::read_to_string(last).map_err(|error| about(last, error))?;
            let gap = if text.is_empty() || text.ends_with('\n') {
                "\n"
            } else {
                "\n\n"
            };
            let ours =
                "# The theme, the font and the text size from `one`. What you set yourself wins.";
            write(last, &format!("{text}{gap}{ours}\n{line}\n")).map_err(|error| {
                let kind = error.kind();
                io::Error::new(
                    kind,
                    format!("{}. Put this there: {line}", about(last, error)),
                )
            })?;
            changed = true;
            notes.push(format!(
                "{} has a new line at its end: {line}",
                last.display()
            ));
            if let Some((_, _, name)) = theirs.filter(|(_, _, name)| !name.is_empty()) {
                notes.push(format!(
                    "Take that out, and you have your own again: {name}"
                ));
            }
        }
        let is_ours = |key: &&str| {
            COLORS.contains(key)
                || (*key == FONT && look.font_is_chosen)
                || (*key == SIZE && look.size.is_some())
        };
        let mut stays: Vec<&str> = all.map(|(_, key, _)| key).filter(is_ours).collect();
        stays.sort_unstable();
        stays.dedup();
        if !stays.is_empty() {
            notes.push(format!(
                "What your own config sets stays: {}",
                stays.join(", ")
            ));
        }
        self.mark()?;
        Ok(Ok(changed))
    }

    fn mark(&self) -> io::Result<()> {
        let mark = self.setup.state.join(NAMED);
        if !mark.exists() {
            fs::create_dir_all(&self.setup.state)?;
            fs::write(&mark, "").map_err(|error| about(&mark, error))?;
        }
        Ok(())
    }

    /// Ghostty's menu opens its own empty start rather than ours, and what is written there wouldn't
    /// sync.
    fn put_template_away(&self, notes: &mut Vec<String>) -> io::Result<()> {
        let template = self.setup.home.join(GHOSTTYS_OWN);
        if put_last(self.setup, GHOSTTY).is_none() || !is_blank(&template) {
            return Ok(());
        }
        let kept = self.setup.next_kept()?.join(GHOSTTYS_OWN);
        fs::create_dir_all(kept.parent().expect("it's in `kept`"))?;
        fs::rename(&template, &kept).map_err(|error| about(&template, error))?;
        notes.push(format!(
            "Ghostty's own config had only comments in it, and is in {} now",
            kept.display()
        ));
        Ok(())
    }
}

impl App for Ghostty<'_> {
    fn name(&self) -> &'static str {
        "Ghostty"
    }

    fn tool(&self) -> Option<&'static str> {
        Some(TOOL)
    }

    fn terminal(&self) -> Option<&'static str> {
        Some(TOOL)
    }

    fn inside(&self) -> bool {
        env::var_os("TERM_PROGRAM").is_some_and(|name| name == TOOL)
    }

    fn opens(&self) -> Option<&'static str> {
        (!self.inside()).then_some(
            "To open Ghostty: open -a Ghostty, or from your Applications. The first time, macOS asks if you want to",
        )
    }

    fn is_here(&self, system: &dyn System) -> bool {
        system.has(TOOL) || self.names_ours()
    }

    fn has_font(&self) -> bool {
        true
    }

    fn file(&self) -> Option<&Path> {
        Some(&self.config)
    }

    fn reads(&self, path: &str) -> bool {
        CONFIGS.contains(&path)
    }

    fn has_own_theme(&self, text: &str) -> bool {
        let settings = settings(text);
        let last = settings.iter().rfind(|(key, _)| key == "theme");
        last.is_some_and(|(_, name)| !name.is_empty() && name != NAME)
    }

    fn undo_theme(&self) -> Option<String> {
        // One that `one` started goes as a whole: that is among the new files.
        if self.config == self.setup.home.join(GHOSTTY) && put_last(self.setup, GHOSTTY).is_some() {
            return Some(format!("rm ~/{THEME_FILE}"));
        }
        Some(format!(
            "Ghostty's: take out the line \"theme = {NAME}\" from {}, then: rm ~/{THEME_FILE}",
            self.config.display()
        ))
    }

    fn take(&self, look: &Look, system: &dyn System) -> io::Result<Took> {
        if app().is_some_and(|app| !is_new(&app)) {
            let (major, minor) = OLDEST;
            return Ok(Took::new(format!(
                "left as it is: it's older than version {major}.{minor}. After an update: one theme {}",
                look.theme.name
            )));
        }
        // First the theme: a config that names one that isn't there opens a window with an error.
        let file = self.setup.home.join(THEME_FILE);
        let text = theme_file(look, !self.sets(|key, _| key == FONT));
        let is_new = fs::read_to_string(&file).ok().as_ref() != Some(&text);
        if is_new {
            write(&file, &text).map_err(|error| about(&file, error))?;
        }
        let mut notes = Vec::new();
        let what = match self.name_ours(look, &mut notes)? {
            Err(why) => return Ok(Took::new(why)),
            Ok(_) if !system.has(TOOL) => "not installed. It has the theme once it is",
            Ok(changed) if !changed && !is_new => "has it already",
            Ok(_) if self.reload(system) => "switched, open windows too",
            Ok(_) => "switched, from its next start",
        };
        Ok(notes.into_iter().fold(Took::new(what), Took::note))
    }

    fn came(&self) -> io::Result<()> {
        self.mark()
    }

    fn reload(&self, system: &dyn System) -> bool {
        if reaches_past_home(&["ps", "kill"]) {
            return false;
        }
        let Some(running) = running() else {
            return false;
        };
        let mut all = !running.is_empty();
        for number in running {
            let mut tell = Command::new("kill");
            tell.args(["-USR2", &number])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            all &= matches!(system.run_within(&mut tell, PATIENCE), Ok(Some(status)) if status.success());
        }
        all
    }
}

impl Ghostty<'_> {
    fn names_ours(&self) -> bool {
        self.sets(|key, value| key == "theme" && value == NAME)
    }

    /// Is there such a setting in one of their files?
    fn sets(&self, this: impl Fn(&str, &str) -> bool) -> bool {
        let home = &self.setup.home;
        configs(home, &mains(home))
            .iter()
            .flat_map(|config| &config.settings)
            .any(|(key, value)| this(key, value))
    }
}

/// All that `one` sets in Ghostty. Its fonts are a list, each for what those before it don't have: one
/// of the person's own would only come after ours. So then ours isn't in it.
///
/// Without a chosen font, there is none here either: Ghostty has JetBrains Mono in it, and all icons.
fn theme_file(look: &Look, takes_font: bool) -> String {
    let theme = &look.theme;
    let mut text = format!(
        "# From `one`, which writes this file anew: {}\n\
         # Your own settings go into Ghostty's config, and win over these.\n",
        theme.name
    );
    let mut add = |key: &str, value: &str| text += &format!("{key} = {value}\n");
    add("background", &theme.background.to_string());
    add("foreground", &theme.text.to_string());
    add("cursor-color", &theme.cursor.to_string());
    add("cursor-text", &theme.background.to_string());
    add("selection-background", &theme.selection.to_string());
    add("selection-foreground", "cell-foreground");
    for (number, color) in theme.ansi.iter().enumerate() {
        add("palette", &format!("{number}={color}"));
    }
    if look.font_is_chosen && takes_font {
        add(FONT, &look.font.family());
    }
    if let Some(size) = look.size {
        add(SIZE, &size.to_string());
    }
    text
}

fn about(file: &Path, error: io::Error) -> io::Error {
    io::Error::new(error.kind(), format!("{}: {error}", file.display()))
}

/// The person's own configs, in Ghostty's order. Not one that Ghostty has started itself.
fn mains(home: &Path) -> Vec<PathBuf> {
    let all = CONFIGS.iter().map(|path| (path, home.join(path)));
    all.filter(|(path, file)| file.is_file() && !(**path == GHOSTTYS_OWN && is_blank(file)))
        .map(|(_, file)| file)
        .collect()
}

/// Those, and then the files that they load, which Ghostty reads after all of them.
fn configs(home: &Path, mains: &[PathBuf]) -> Vec<Config> {
    let mut files = mains.to_vec();
    let mut configs: Vec<Config> = Vec::new();
    while let Some(file) = files.get(configs.len()).cloned() {
        let text = fs::read(&file).unwrap_or_default();
        let settings = settings(&String::from_utf8_lossy(&text));
        for (_, path) in settings.iter().filter(|(key, _)| key == "config-file") {
            let path = path.trim_start_matches('?').trim_matches('"');
            let path = match path.strip_prefix("~/") {
                Some(path) => home.join(path),
                None => file.parent().unwrap_or(home).join(path),
            };
            if !files.contains(&path) {
                files.push(path);
            }
        }
        configs.push(Config { file, settings });
    }
    configs
}

/// The keys and values in a config.
fn settings(text: &str) -> Vec<(String, String)> {
    let lines = text.lines().map(str::trim);
    lines
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| line.split_once('='))
        .map(|(key, value)| {
            let value = value.trim();
            let plain = value.strip_prefix('"').and_then(|v| v.strip_suffix('"'));
            (key.trim().to_string(), plain.unwrap_or(value).to_string())
        })
        .collect()
}

/// Where Ghostty is. In a home that isn't the account's own, only what is in that.
pub(super) fn app() -> Option<PathBuf> {
    let home = env::var_os("HOME").map(PathBuf::from)?;
    let own = home.join("Applications/Ghostty.app");
    if own.is_dir() {
        return Some(own);
    }
    let app = PathBuf::from("/Applications/Ghostty.app");
    (app.is_dir() && is_own_home()).then_some(app)
}

/// Can `one` work with this version? Yes, if it can't be told: such as one built by hand.
fn is_new(app: &Path) -> bool {
    let mut ask = Command::new("plutil");
    ask.args(["-extract", "CFBundleShortVersionString", "raw"])
        .arg(app.join("Contents/Info.plist"))
        .stderr(Stdio::null());
    let said = ask.output().map(|output| output.stdout).unwrap_or_default();
    version(&String::from_utf8_lossy(&said)).is_none_or(|version| version >= OLDEST)
}

fn version(text: &str) -> Option<(u32, u32)> {
    let mut parts = text.trim().split('.').map(|part| part.parse().ok());
    Some((parts.next()??, parts.next()??))
}

/// The numbers of the Ghosttys that run and can be told to read their settings again. None if there
/// is one that can't: the signal for it would end that one, with all its windows.
fn running() -> Option<Vec<String>> {
    let ps = |args: &[&str]| -> Option<String> {
        let output = Command::new("ps").args(args).output().ok()?;
        Some(String::from_utf8_lossy(&output.stdout).into_owned())
    };
    let mut running = Vec::new();
    for line in ps(&["-xo", "pid=,etime=,comm="])?.lines() {
        let mut parts = line.trim().splitn(2, ' ');
        let (Some(number), Some(rest)) = (parts.next(), parts.next()) else {
            continue;
        };
        let Some((since, program)) = rest.trim().split_once(' ') else {
            continue;
        };
        let program = Path::new(program.trim());
        if !program.ends_with("Ghostty.app/Contents/MacOS/ghostty") {
            continue;
        }
        // Its commands, such as `ghostty +list-themes`, are the same program.
        if ps(&["-o", "args=", "-p", number])?.contains(" +") {
            continue;
        }
        let since = Duration::from_secs(seconds(since)?);
        if since < START {
            // It reads its settings about now.
            return None;
        }
        let app = program.ancestors().nth(3)?;
        if !is_new(app) || was_replaced(program, since) {
            return None;
        }
        running.push(number.to_string());
    }
    Some(running)
}

/// Is the program on the disk a newer one than what runs?
fn was_replaced(program: &Path, since: Duration) -> bool {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    let started = now.unwrap_or_default().saturating_sub(since).as_secs();
    // When it got there, not when it was made.
    let came = fs::metadata(program).map(|about| about.ctime());
    came.is_ok_and(|came| u64::try_from(came).unwrap_or(0) > started + 1)
}

/// What `ps` says about how long something runs, such as 02-03:04:05 or 04:05.
fn seconds(time: &str) -> Option<u64> {
    let (days, time) = match time.split_once('-') {
        Some((days, time)) => (days.parse().ok()?, time),
        None => (0, time),
    };
    let clock = time.split(':').try_fold(0u64, |sum, part| {
        let part: u64 = part.parse().ok()?;
        Some(sum * 60 + part)
    });
    Some(days * 24 * 60 * 60 + clock?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::{Font, Theme};

    #[test]
    fn reads_what_ps_says() {
        for (text, is) in [
            ("00:07", Some(7)),
            ("04:05", Some(245)),
            ("03:04:05", Some(11_045)),
            ("02-03:04:05", Some(183_845)),
            ("x", None),
        ] {
            assert_eq!(seconds(text), is, "{text}");
        }
    }

    #[test]
    fn reads_versions() {
        assert_eq!(version("1.4.0\n"), Some((1, 4)));
        assert_eq!(version("1.3"), Some((1, 3)));
        assert_eq!(version("0a1b2c3"), None);
        assert!(version("1.2.3").unwrap() < OLDEST && version("2.0").unwrap() > OLDEST);
    }

    #[test]
    fn reads_settings() {
        let text = "# theme = a\n theme=\"b c\" \nfont-size = 13\nkeybind = ctrl+a=copy\ntheme =\n";
        let is: Vec<(String, String)> = [
            ("theme", "b c"),
            ("font-size", "13"),
            ("keybind", "ctrl+a=copy"),
            ("theme", ""),
        ]
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .to_vec();
        assert_eq!(settings(text), is);
    }

    #[test]
    fn a_theme_has_all_colors() {
        let mut look = Look::new(Theme::named("nord").unwrap());
        let text = theme_file(&look, true);
        let has = settings(&text);
        for key in COLORS {
            let count = has.iter().filter(|(its, _)| its == key).count();
            assert_eq!(count, if key == "palette" { 16 } else { 1 }, "{key}");
        }
        assert!(text.contains("\npalette = 0=#3b4252\n"), "{text}");
        assert!(!text.contains("font"), "{text}");

        look.font = Font::named("cascadia-code").unwrap();
        look.font_is_chosen = true;
        look.size = Some(15);
        let text = theme_file(&look, true);
        assert!(text.ends_with("\nfont-family = CaskaydiaCove Nerd Font\nfont-size = 15\n"));
        let text = theme_file(&look, false);
        assert!(!text.contains("font-family"), "{text}");
    }
}
