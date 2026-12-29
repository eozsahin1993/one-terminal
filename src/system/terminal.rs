//! macOS's Terminal: a profile for each theme.
//!
//! Only Terminal itself can change a profile that it has, or an open window. So a theme's profile
//! is made once, as a file that Terminal takes in, and then only the choice of profile is changed.
//! It reads that choice only when it starts, and writes its own over it when it takes a profile in:
//! so if it runs, it has to be told as well.
//! They have names of their own, starting with "One": the person's profiles stay as they are.

use std::env;
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use crate::core::{App, Color, Setup, System, Theme, Took};

const DOMAIN: &str = "com.apple.Terminal";
const PROFILES: &str = "Window Settings";
/// The profile of a new window, and of the first one.
const CHOICES: [&str; 2] = ["Default Window Settings", "Startup Window Settings"];

/// JetBrains Mono Nerd Font, as macOS calls it.
pub(super) const FONT: &str = "JetBrainsMonoNF-Regular";
pub(super) const FONT_TOOL: &str = "jetbrains-mono-nerd-font";

const ANSI: [&str; 8] = [
    "Black", "Red", "Green", "Yellow", "Blue", "Magenta", "Cyan", "White",
];

/// What a theme's profile has of its own, next to its colors. The last two are left out: one has
/// Terminal change the colors, the other is a picture in front of the background.
const OURS: [&str; 5] = [
    "name",
    "type",
    "Font",
    "DynamicANSIForegroundColors",
    "BackgroundImageBookmark",
];

/// Where the system looks for a program if there is no PATH at all.
const WITHOUT_PATH: &str = "/usr/bin:/bin";

/// How long Terminal may take, to take a profile in or to change its windows.
const PATIENCE: Duration = Duration::from_secs(5);

/// For new windows, and those that are open.
const CHANGE_WINDOWS: &str = r#"
on run {profile}
  tell application "Terminal"
    set default settings to settings set profile
    set startup settings to settings set profile
    repeat with aWindow in windows
      repeat with aTab in tabs of aWindow
        set current settings of aTab to settings set profile
      end repeat
    end repeat
  end tell
end run"#;

pub struct Terminal {
    /// Where the files are that it takes the profiles from.
    files: PathBuf,
    /// Does `one` run in one of its windows, and not in herdr?
    inside: bool,
}

impl Terminal {
    pub fn here(setup: &Setup) -> Self {
        Terminal {
            files: setup.state.join("terminal"),
            inside: env::var_os("TERM_PROGRAM").is_some_and(|name| name == "Apple_Terminal")
                && env::var_os("HERDR_ENV").is_none(),
        }
    }
}

impl App for Terminal {
    fn name(&self) -> &'static str {
        "Terminal"
    }

    /// Only if a profile of ours is the choice by then.
    fn own_choice(&self) -> Option<String> {
        let before = self
            .files
            .join("before")
            .to_string_lossy()
            .replace('\'', r"'\''");
        Some(format!(
            "if [ -f '{before}' ]; then\n  \
             case $(defaults read {DOMAIN} '{}' 2>/dev/null) in\n    \
             'One '*)\n      \
             sh '{before}'\n      \
             echo 'Terminal: quit it and open it again, and it has your own profile.'\n      \
             ;;\n  \
             esac\n\
             fi",
            CHOICES[0]
        ))
    }

    fn take(&self, theme: &Theme, system: &dyn System) -> io::Result<Took> {
        if reaches_past_home(&["defaults", "open", "osascript"]) {
            return Ok(Took::new(
                "left as it is: HOME isn't your own home folder, and Terminal's settings don't go by it",
            ));
        }
        let profile = profile_name(theme);
        let mut settings = settings()?;
        let is_new = !has(&settings, &profile);
        if is_new {
            fs::create_dir_all(&self.files)?;
            let file = self.files.join(format!("{profile}.terminal"));
            fs::write(&file, make(theme, &settings)?)?;
            run(Command::new("open").args(["-a", "Terminal"]).arg(&file))?;
            let start = Instant::now();
            while !has(&settings, &profile) {
                if start.elapsed() > PATIENCE {
                    return Err(io::Error::other(format!(
                        "it hasn't taken the profile in yet. Open {}, then run this again",
                        file.display()
                    )));
                }
                thread::sleep(Duration::from_millis(50));
                settings = self::settings()?;
            }
        }

        let root = entries(&settings, 1);
        let choice = format!("<string>{profile}</string>");
        let mut switched = false;
        let back: Vec<String> = CHOICES
            .iter()
            .filter_map(|key| way_back(key, get(&root, key)))
            .collect();
        let kept = self.files.join("before");
        if !back.is_empty() {
            // Before the choices change, so that they are never only here. At the end, as earlier
            // ones may be in it.
            fs::create_dir_all(&self.files)?;
            let mut file = File::options().create(true).append(true).open(&kept)?;
            file.write_all((back.join("\n") + "\n").as_bytes())?;
        }
        for key in CHOICES {
            if get(&root, key).map(str::trim) != Some(&choice) {
                run(Command::new("defaults").args(["write", DOMAIN, key, &profile]))?;
                switched = true;
            }
        }

        let windows_too = self.inside && {
            let mut change = Command::new("osascript");
            change
                .args(["-e", CHANGE_WINDOWS, &profile])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            matches!(system.run_within(&mut change, PATIENCE), Ok(Some(status)) if status.success())
        };
        let mut took = Took::new(match (windows_too, switched) {
            (true, _) => "switched, open windows too",
            (false, true) => "switched, from its next start",
            (false, false) => "has it already, from its next start",
        });
        if is_new {
            took = took.note(format!(
                "It has a new profile, {profile}, and opened a window with it."
            ));
        }
        if !back.is_empty() {
            took = took.note("New windows had a profile of your own. To go back to it:");
            for command in back {
                took = took.note(format!("  {command}"));
            }
            took = took.note("Then quit Terminal and open it again.");
            took = took.note(format!("Also kept in {}", kept.display()));
        }
        if !windows_too {
            took = took.note(format!(
                "Until then, in each window: Cmd-I, then Profile > {profile}"
            ));
        }
        if !system.has(FONT_TOOL) {
            took =
                took.note("Its font, JetBrains Mono Nerd Font, isn't installed. See: one status");
        }
        Ok(took)
    }
}

/// Would these change something of someone who only tries `one` in another home folder? macOS's
/// programs go by the account, whatever HOME says. Stand-ins for all of them are fine.
pub(super) fn reaches_past_home(programs: &[&str]) -> bool {
    finds_macos_own(programs, env::var_os("PATH"), WITHOUT_PATH) && !is_own_home()
}

/// Is HOME the home folder of this account?
pub(super) fn is_own_home() -> bool {
    let real = |home: PathBuf| home.canonicalize().ok();
    let home = env::var_os("HOME").map(PathBuf::from).and_then(real);
    home.is_some() && home == account_home().and_then(real)
}

/// Is one of them macOS's own, and no stand-in? `without`: where they are looked for if there is no
/// PATH.
fn finds_macos_own(programs: &[&str], path: Option<OsString>, without: &str) -> bool {
    let path = path.unwrap_or_else(|| without.into());
    programs.iter().any(|program| {
        env::split_paths(&path)
            .map(|folder| folder.join(program))
            .find(|file| file.is_file())
            .and_then(|file| file.canonicalize().ok())
            // Not only /usr/bin itself, so that a test can try this with stand-ins.
            .is_some_and(|file| {
                file.ends_with(Path::new("usr/bin").join(program))
                    || file == Path::new("/bin").join(program)
            })
    })
}

/// The home folder that macOS has for this account.
fn account_home() -> Option<PathBuf> {
    // name:password:user:group:class:change:expire:full name:home:shell
    let about = run(Command::new("/usr/bin/id").arg("-P")).ok()?;
    about.trim().rsplit(':').nth(1).map(PathBuf::from)
}

/// The command that sets a choice to what it is now. None if that is a profile of ours.
fn way_back(key: &str, now: Option<&str>) -> Option<String> {
    let Some(name) = now.and_then(text) else {
        return Some(format!("defaults delete {DOMAIN} '{key}'"));
    };
    if Theme::all().any(|theme| profile_name(&theme) == name) {
        return None;
    }
    let name = name.replace('\'', r"'\''");
    Some(format!("defaults write {DOMAIN} '{key}' -string '{name}'"))
}

/// The text in a property list's `<string>`.
fn text(value: &str) -> Option<String> {
    let text = value
        .trim()
        .strip_prefix("<string>")?
        .strip_suffix("</string>")?;
    Some(
        text.replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&amp;", "&"),
    )
}

/// `One Rose Pine` for rose-pine.
fn profile_name(theme: &Theme) -> String {
    let words = theme.name.split('-').map(|word| {
        let (first, rest) = word.split_at(1);
        format!(" {}{rest}", first.to_uppercase())
    });
    format!("One{}", words.collect::<String>())
}

/// Terminal's settings, as an XML property list. macOS indents those with one tab per level.
fn settings() -> io::Result<String> {
    run(Command::new("defaults").args(["export", DOMAIN, "-"]))
}

fn has(settings: &str, profile: &str) -> bool {
    let root = entries(settings, 1);
    get(&root, PROFILES).is_some_and(|all| get(&entries(all, 2), profile).is_some())
}

/// The profile for a theme. All but its colors and font is as in the profile that the person has
/// now: the size of the windows and letters, the keyboard, and so on.
fn make(theme: &Theme, settings: &str) -> io::Result<String> {
    let root = entries(settings, 1);
    let now = get(&root, CHOICES[0]).and_then(|name| {
        name.trim()
            .strip_prefix("<string>")?
            .strip_suffix("</string>")
    });
    let all = get(&root, PROFILES).map(|all| entries(all, 2));
    let base = now
        .zip(all.as_ref())
        .and_then(|(name, all)| get(all, name))
        .map(|profile| entries(profile, 3))
        .unwrap_or_default();

    let size = get(&base, "Font").and_then(font_size).unwrap_or(12.0);
    let mut plist = String::from(PLIST);
    let mut add = |key: &str, value: &str| {
        plist += &format!("\t<key>{key}</key>\n\t{}\n", value.trim());
    };
    for (key, value) in &base {
        let ours = key.ends_with("Color") || OURS.contains(key);
        if !ours {
            add(key, value);
        }
    }
    if get(&base, "ProfileCurrentVersion").is_none() {
        add("ProfileCurrentVersion", "<real>2.0899999999999999</real>");
    }
    add("name", &format!("<string>{}</string>", profile_name(theme)));
    add("type", "<string>Window Settings</string>");
    add("Font", &archived_font(size));
    add("BackgroundColor", &archived_color(theme.background));
    add("TextColor", &archived_color(theme.text));
    add("TextBoldColor", &archived_color(theme.text));
    add("CursorColor", &archived_color(theme.cursor));
    add("SelectionColor", &archived_color(theme.selection));
    for (index, color) in theme.ansi.iter().enumerate() {
        let bright = if index < 8 { "" } else { "Bright" };
        let key = format!("ANSI{bright}{}Color", ANSI[index % 8]);
        add(&key, &archived_color(*color));
    }
    Ok(plist + "</dict>\n</plist>\n")
}

/// The start of a property list with a dictionary.
const PLIST: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
"#;

/// The keys and values of a dictionary in a property list, at that level of it.
fn entries(plist: &str, level: usize) -> Vec<(&str, &str)> {
    let mark = format!("\n{}<key>", "\t".repeat(level));
    let end = format!("\n{}</dict>", "\t".repeat(level - 1));
    let plist = plist.split(&end).next().unwrap_or_default();
    plist
        .split(&mark)
        .skip(1)
        .filter_map(|entry| entry.split_once("</key>"))
        .collect()
}

fn get<'a>(entries: &[(&str, &'a str)], key: &str) -> Option<&'a str> {
    let entry = entries.iter().find(|(name, _)| *name == key);
    entry.map(|(_, value)| *value)
}

/// What macOS saves an object as: `objects` from number 1 on, which is the object itself.
fn archived(objects: &str) -> String {
    let archive = format!(
        "{PLIST}<key>$archiver</key><string>NSKeyedArchiver</string>\
        <key>$version</key><integer>100000</integer>\
        <key>$top</key><dict><key>root</key>{}</dict>\
        <key>$objects</key><array><string>$null</string>{objects}</array></dict></plist>",
        object(1)
    );
    data(archive.as_bytes())
}

/// Points to one of the archive's objects.
fn object(number: usize) -> String {
    format!("<dict><key>CF$UID</key><integer>{number}</integer></dict>")
}

fn class(name: &str) -> String {
    format!(
        "<dict><key>$classname</key><string>{name}</string>\
        <key>$classes</key><array><string>{name}</string><string>NSObject</string></array></dict>"
    )
}

/// An NSColor in sRGB, which is what the themes are in. Color space 7 is sRGB.
fn archived_color(Color(red, green, blue): Color) -> String {
    let [red, green, blue] = [red, green, blue].map(|part| f64::from(part) / 255.0);
    let rgb = format!("{red:.10} {green:.10} {blue:.10}");
    archived(&format!(
        "<dict><key>$class</key>{}<key>NSColorSpace</key><integer>1</integer>\
        <key>NSComponents</key>{}<key>NSRGB</key>{}<key>NSCustomColorSpace</key>{}</dict>\
        <dict><key>$class</key>{}<key>NSID</key><integer>7</integer></dict>{}{}",
        object(3),
        data(format!("{rgb} 1").as_bytes()),
        data(rgb.as_bytes()),
        object(2),
        object(4),
        class("NSColor"),
        class("NSColorSpace"),
    ))
}

fn archived_font(size: f64) -> String {
    archived(&format!(
        "<dict><key>$class</key>{}<key>NSName</key>{}<key>NSSize</key><real>{size}</real>\
        <key>NSfFlags</key><integer>16</integer></dict><string>{FONT}</string>{}",
        object(3),
        object(2),
        class("NSFont"),
    ))
}

/// The size in an archived font. None if it can't be read.
fn font_size(value: &str) -> Option<f64> {
    let text = value
        .trim()
        .strip_prefix("<data>")?
        .strip_suffix("</data>")?;
    let mut plutil = Command::new("plutil")
        .args(["-convert", "xml1", "-o", "-", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let sent = plutil.stdin.take()?.write_all(&from_base64(text)?);
    let output = plutil.wait_with_output().ok()?;
    sent.ok()?;
    let archive = String::from_utf8(output.stdout).ok()?;
    let (_, size) = archive.split_once("<key>NSSize</key>")?;
    let (_, size) = size.split_once('>')?;
    let size: f64 = size.split('<').next()?.parse().ok()?;
    (4.0..=200.0).contains(&size).then_some(size)
}

const BASE64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// A property list's `<data>`, which is in base64.
fn data(bytes: &[u8]) -> String {
    let mut text = String::from("<data>");
    for part in bytes.chunks(3) {
        let bits = (0..3).fold(0, |bits, i| {
            bits << 8 | usize::from(part.get(i).copied().unwrap_or(0))
        });
        for i in 0..4 {
            let letter = BASE64[bits >> (18 - 6 * i) & 63];
            text.push(if i <= part.len() { letter as char } else { '=' });
        }
    }
    text + "</data>"
}

fn from_base64(text: &str) -> Option<Vec<u8>> {
    let (mut bytes, mut bits, mut count) = (Vec::new(), 0u32, 0);
    for letter in text
        .bytes()
        .filter(|b| !b.is_ascii_whitespace() && *b != b'=')
    {
        let value = BASE64.iter().position(|known| *known == letter)?;
        bits = bits << 6 | value as u32;
        count += 6;
        if count >= 8 {
            count -= 8;
            bytes.push((bits >> count) as u8);
        }
    }
    Some(bytes)
}

/// Runs one of macOS's own programs, and gives what it prints.
fn run(command: &mut Command) -> io::Result<String> {
    let name = command.get_program().to_string_lossy().into_owned();
    let output = command
        .stdin(Stdio::null())
        .output()
        .map_err(|error| io::Error::new(error.kind(), format!("can't run {name}: {error}")))?;
    if !output.status.success() {
        let message = String::from_utf8_lossy(&output.stderr);
        return Err(io::Error::other(format!("{name}: {}", message.trim())));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only looks at files, and runs none of them.
    #[test]
    fn finds_macos_own_programs_without_a_path_too() {
        let root = env::temp_dir().join(format!("one-no-path-{}", std::process::id()));
        let (macos, other) = (root.join("usr/bin"), root.join("bin"));
        for folder in [&macos, &other] {
            fs::create_dir_all(folder).unwrap();
            fs::write(folder.join("open"), "").unwrap();
        }
        let (macos, other) = (macos.to_str().unwrap(), other.to_str().unwrap());
        let programs = ["defaults", "open", "osascript"];
        assert!(finds_macos_own(&programs, None, macos));
        assert!(finds_macos_own(&programs, Some(macos.into()), ""));
        assert!(finds_macos_own(&["ps", "kill"], Some("/bin".into()), ""));
        // A stand-in that comes first is the one that runs.
        assert!(!finds_macos_own(
            &programs,
            Some(format!("{other}:{macos}").into()),
            macos
        ));
        assert!(!finds_macos_own(&programs, Some(other.into()), macos));
        fs::remove_dir_all(&root).unwrap();
        assert!(env::split_paths(WITHOUT_PATH).any(|folder| folder == Path::new("/usr/bin")));
    }

    #[test]
    fn base64_there_and_back() {
        for text in ["", "a", "ab", "abc", "\u{fffd}abcd"] {
            let data = data(text.as_bytes());
            let inside = &data["<data>".len()..data.len() - "</data>".len()];
            assert_eq!(from_base64(inside).unwrap(), text.as_bytes());
        }
        assert_eq!(data(b"one"), "<data>b25l</data>");
        assert_eq!(data(b"on"), "<data>b24=</data>");
    }

    #[test]
    fn the_way_back_to_a_profile() {
        let back = |name| way_back("K", Some(name));
        assert_eq!(back("\n\t<string>One Nord</string>"), None);
        assert_eq!(
            back("<string>A&amp;'s</string>").unwrap(),
            r"defaults write com.apple.Terminal 'K' -string 'A&'\''s'"
        );
        assert_eq!(
            way_back("K", None).unwrap(),
            "defaults delete com.apple.Terminal 'K'"
        );
    }

    #[test]
    fn a_profile_has_the_themes_name() {
        let name = |theme| profile_name(&Theme::named(theme).unwrap());
        assert_eq!(name("tokyo-night"), "One Tokyo Night");
        assert_eq!(name("nord"), "One Nord");
    }
}
