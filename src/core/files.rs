//! The files of a setup, by where they are in the home folder, and the names that chezmoi gives them.

use std::collections::BTreeMap;
use std::io;

/// Paths are relative to the home folder, with `/`.
pub type Files = BTreeMap<String, File>;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct File {
    pub content: Vec<u8>,
    /// Nobody else on the machine may read it.
    pub private: bool,
    pub executable: bool,
}

/// Where the setup's own files are. All in it belongs to the setup, but hidden files.
pub const FOLDER: &str = ".config/one/";

/// Neovim's settings, which belong to the setup too: but not what `made_by_neovim` says.
pub const NEOVIM: &str = ".config/nvim/";

/// In bytes. A disk takes 255, but chezmoi and `place` first write a file by a longer name: up to
/// 41 more for `encode`.
const LONGEST_NAME: usize = 200;

/// Is this file or folder one that Neovim or a plugin makes on each machine? `path` starts at
/// Neovim's folder. Hidden files count as such, but for the settings of tools that go with it.
pub fn made_by_neovim(path: &str) -> bool {
    // Only right in Neovim's folder: below `lua/` they are the person's modules.
    const FOLDERS: &[&str] = &[
        "backup", "plugged", "session", "sessions", "shada", "swap", "undo", "undodir", "view",
    ];
    // Lists of words that Neovim compiles from the person's own, which is `.add`.
    const ENDS: &[&str] = &[".spl", ".sug", ".swp", ".swo", ".log"];
    const SETTINGS: &[&str] = &[
        ".editorconfig",
        ".gitignore",
        ".luacheckrc",
        ".luarc.json",
        ".luarc.jsonc",
        ".neoconf.json",
        ".styluaignore",
        ".stylua.toml",
    ];
    let name = path.rsplit('/').next().unwrap_or(path);
    FOLDERS.contains(&path)
        || ["node_modules", "packer_compiled.lua"].contains(&name)
        || ENDS.iter().any(|end| name.ends_with(end))
        || (name.starts_with('.') && !SETTINGS.contains(&name))
}
/// Every word that chezmoi reads at the start of a name.
const PREFIXES: &[&str] = &[
    "after_",
    "before_",
    "create_",
    "dot_",
    "empty_",
    "encrypted_",
    "exact_",
    "executable_",
    "external_",
    "literal_",
    "modify_",
    "once_",
    "onchange_",
    "private_",
    "readonly_",
    "remove_",
    "run_",
    "symlink_",
];

/// The name of a file in the setup repo, as chezmoi wants it.
pub fn encode(path: &str, file: &File) -> String {
    let (folders, name) = match path.rsplit_once('/') {
        Some((folders, name)) => (Some(folders), name),
        None => (None, path),
    };
    let mut encoded = String::new();
    for folder in folders.iter().flat_map(|folders| folders.split('/')) {
        encoded += &plain(folder);
        encoded.push('/');
    }
    if file.private {
        encoded += "private_";
    }
    // Without this, chezmoi takes an empty file away.
    if is_blank(&file.content) {
        encoded += "empty_";
    }
    if file.executable {
        encoded += "executable_";
    }
    encoded += &plain(name);
    if name.ends_with(".tmpl") || name.ends_with(".literal") {
        encoded += ".literal";
    }
    encoded
}

/// Nothing but white space, of any alphabet: as chezmoi sees it.
fn is_blank(content: &[u8]) -> bool {
    std::str::from_utf8(content).is_ok_and(|text| text.trim().is_empty())
}

fn plain(name: &str) -> String {
    if let Some(rest) = name.strip_prefix('.') {
        format!("dot_{rest}")
    } else if PREFIXES.iter().any(|prefix| name.starts_with(prefix)) {
        format!("literal_{name}")
    } else {
        name.to_string()
    }
}

/// The file that a name in the setup repo stands for.
///
/// Only for names that `encode` gives. chezmoi knows many more: templates and scripts, which run
/// programs, even when it only looks, and names that delete files. None of them gets past here.
pub fn decode(name: &str, content: Vec<u8>) -> io::Result<(String, File)> {
    let mut file = File {
        content,
        ..File::default()
    };
    let (folders, mut last) = name.rsplit_once('/').unwrap_or(("", name));
    let mut path = String::new();
    for folder in folders.split('/').filter(|folder| !folder.is_empty()) {
        path += &unplain(folder);
        path.push('/');
    }
    for (prefix, found) in [
        ("private_", &mut file.private),
        ("empty_", &mut false),
        ("executable_", &mut file.executable),
    ] {
        if let Some(rest) = last.strip_prefix(prefix) {
            *found = true;
            last = rest;
        }
    }
    path += &unplain(last.strip_suffix(".literal").unwrap_or(last));
    if encode(&path, &file) != name {
        return Err(io::Error::other(format!(
            "the shared setup has a file that `one` didn't make and can't use: {}\n\
             It may be a template or a script of chezmoi's. Nothing was changed",
            visible(name)
        )));
    }
    Ok((path, file))
}

fn unplain(name: &str) -> String {
    match name.strip_prefix("dot_") {
        Some(rest) => format!(".{rest}"),
        None => name.strip_prefix("literal_").unwrap_or(name).to_string(),
    }
}

/// Why a file may not be part of a setup, if so. For what is sent and for what comes in.
pub fn forbidden(path: &str) -> Option<&'static str> {
    if path.split('/').any(|name| name.len() > LONGEST_NAME) {
        return Some("its name is too long, or that of its folder");
    }
    // On a Mac, .ZSHRC is the same file.
    let path = folded(path);
    if path == ".zshrc" {
        return Some(
            "each machine keeps its own ~/.zshrc, which often holds keys and paths of that machine. \
             What all machines should have goes in ~/.config/one/shell.zsh",
        );
    }
    if path == ".gitconfig" {
        return Some(
            "~/.gitconfig is only for this machine: your name, your email address and what \
             `git config --global` writes. What all machines should have goes in ~/.config/git/config, \
             which you can add",
        );
    }
    if is_for_secrets(&path) {
        return Some("it's made for keys or passwords, which stay on this machine");
    }
    if [".local/share/one", ".local/state/one"]
        .iter()
        .any(|own| path == *own || path.starts_with(&format!("{own}/")))
    {
        return Some("it's where `one` keeps its own records");
    }
    let odd = |part: &str| matches!(part, "" | "." | "..");
    if path.split('/').any(odd) || path.chars().any(char::is_control) {
        return Some("its name has signs in it that `one` can't send");
    }
    None
}

/// Something in a file that hides what it does from whoever looks at it, if there is any, in words.
/// Any file may be loaded as code by some tool, but for pictures, fonts and the like.
pub fn hides_something(path: &str, file: &File) -> Option<String> {
    if is_data(path, file) {
        return None;
    }
    let content = &file.content;
    if content.starts_with(&[0xff, 0xfe]) || content.starts_with(&[0xfe, 0xff]) {
        return Some("is in UTF-16, which a shell reads as something else".to_string());
    }
    for (number, line) in content.split(|byte| *byte == b'\n').enumerate() {
        let line = String::from_utf8_lossy(line.strip_suffix(b"\r").unwrap_or(line));
        let found = line.chars().find_map(|c| match c {
            '\t' | '\u{c}' => None,
            '\0' => Some("a zero byte"),
            '\u{1b}' | '\u{9b}' => Some("a terminal escape"),
            '\u{61c}'
            | '\u{200e}'
            | '\u{200f}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2066}'..='\u{2069}' => Some("a mark that turns the direction of the text"),
            c if c.is_control() => Some("a control character"),
            _ => None,
        });
        if let Some(what) = found {
            return Some(format!("has {what} in line {}", number + 1));
        }
    }
    None
}

/// Is it a picture, a font or the like? By its name, and by how it starts: zsh takes a file that
/// starts with `#compdef` for its own by any name.
fn is_data(path: &str, file: &File) -> bool {
    const ENDS: &[&str] = &[
        "aiff", "bmp", "gif", "heic", "icns", "ico", "jpeg", "jpg", "mov", "mp3", "mp4", "otf",
        "pdf", "png", "spl", "sug", "tif", "tiff", "ttc", "ttf", "wav", "webp", "woff", "woff2",
    ];
    const STARTS: &[&[u8]] = &[
        b"\x89PNG\r\n",
        b"\xff\xd8\xff",
        b"GIF8",
        b"RIFF",
        b"\0\0\x01\0",
        b"icns",
        b"%PDF-",
        b"\0\x01\0\0",
        b"true\0",
        b"OTTO",
        b"ttcf",
        b"wOFF",
        b"wOF2",
        b"ID3",
        b"\xff\xfb",
        b"FORM",
        b"VIMspell",
        b"VIMsug",
        b"II*\0",
        b"MM\0*",
        b"BM",
    ];
    let name = path.rsplit('/').next().unwrap_or(path).to_lowercase();
    let end = name.rsplit_once('.').map_or("", |(_, end)| end);
    let content = &file.content;
    let is_known = STARTS.iter().any(|start| content.starts_with(start))
        || content.get(4..8) == Some(b"ftyp".as_slice());
    !file.executable && ENDS.contains(&end) && is_known
}

/// Accents, each with the usual letters without it and with it. For a Mac's disk it's one name,
/// whether the accent is a character of its own or not.
const ACCENTS: &[(char, &str)] = &[
    ('\u{300}', "aàeèiìoòuù"),
    ('\u{301}', "aáeéiíoóuúyýcćnńrŕsśzź"),
    ('\u{302}', "aâeêiîoôuû"),
    ('\u{303}', "aãnñoõ"),
    ('\u{304}', "aāeēiīoōuū"),
    ('\u{306}', "aăgğ"),
    ('\u{307}', "eėzż"),
    ('\u{308}', "aäeëiïoöuüyÿ"),
    ('\u{30a}', "aåuů"),
    ('\u{30b}', "oőuű"),
    ('\u{30c}', "cčdďeěnňrřsštťzž"),
    ('\u{326}', "sștț"),
    ('\u{327}', "cçsştţ"),
    ('\u{328}', "aąeęiįuų"),
];

/// A name as a Mac compares it: these are the letters that are more to it than small ones.
pub fn folded(name: &str) -> String {
    let mut folded = String::new();
    let apart = |c: char| {
        ACCENTS.iter().find_map(|(accent, letters)| {
            let at = letters.chars().position(|letter| letter == c)?;
            let plain = letters.chars().nth(at.checked_sub(1)?)?;
            (at % 2 == 1).then_some([plain, *accent])
        })
    };
    for c in name.to_lowercase().chars() {
        match c {
            '\u{17f}' => folded.push('s'),
            '\u{df}' => folded += "ss",
            '\u{fb00}' => folded += "ff",
            '\u{fb01}' => folded += "fi",
            '\u{fb02}' => folded += "fl",
            '\u{fb03}' => folded += "ffi",
            '\u{fb04}' => folded += "ffl",
            '\u{fb05}' | '\u{fb06}' => folded += "st",
            c if c.is_ascii() => folded.push(c),
            c => match apart(c) {
                Some(both) => folded.extend(both),
                None => folded.push(c),
            },
        }
    }
    folded
}

/// Is it a file whose very use is to hold keys? `path` is in small letters.
fn is_for_secrets(path: &str) -> bool {
    const FILES: &[&str] = &[
        ".aws/credentials",
        ".config/gh/hosts.yml",
        ".docker/config.json",
        ".git-credentials",
        ".config/git/credentials",
        ".kube/config",
        ".netrc",
        ".pgpass",
    ];
    let name = path.rsplit('/').next().unwrap_or(path);
    let is_ssh_key =
        path.starts_with(".ssh/") && name.starts_with("id_") && !name.ends_with(".pub");
    FILES.contains(&path)
        || path.starts_with(".gnupg/")
        || path.starts_with(".password-store/")
        || is_ssh_key
        || name == ".env"
        || name.starts_with(".env.")
        || [".pem", ".key", ".p12", ".pfx", ".kdbx"]
            .iter()
            .any(|end| name.ends_with(end))
}

/// A file's text, whatever it is written in. What is no text becomes `\\xff` and the like, and
/// UTF-16 its letters: so nothing hides in it.
pub fn readable(content: &[u8]) -> String {
    let pairs = |to_unit: fn([u8; 2]) -> u16| {
        let units = content[2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| to_unit(*pair));
        char::decode_utf16(units)
            .map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER))
            .collect::<String>()
    };
    if content.starts_with(&[0xff, 0xfe]) {
        return pairs(u16::from_le_bytes);
    }
    if content.starts_with(&[0xfe, 0xff]) {
        return pairs(u16::from_be_bytes);
    }
    let mut text = String::new();
    for chunk in content.utf8_chunks() {
        // UTF-16 without a mark: every other byte of plain letters is a 0.
        text.extend(chunk.valid().chars().filter(|c| *c != '\0'));
        for byte in chunk.invalid() {
            text += &format!("\\x{byte:02x}");
        }
    }
    text
}

/// Text from elsewhere, with nothing in it that could change or hide what the terminal shows.
pub fn visible(text: &str) -> String {
    let mut shown = String::new();
    let mut before = None;
    let mut rest = text.chars();
    while let Some(c) = rest.next() {
        let hides = c.is_control() && c != '\t'
            || looks_blank(c)
            || is_variation(c) && !can_vary(before, rest.clone().next());
        if hides {
            shown.extend(c.escape_unicode());
        } else {
            shown.push(c);
        }
        before = (!hides).then_some(c);
    }
    shown
}

/// Shows nothing, or looks like a space, and is part of a word for a shell.
fn looks_blank(c: char) -> bool {
    matches!(c,
        '\u{a0}' | '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{115f}' | '\u{1160}' | '\u{1680}'
        | '\u{17b4}' | '\u{17b5}' | '\u{180b}'..='\u{180f}' | '\u{2000}'..='\u{200f}'
        | '\u{2028}'..='\u{202f}' | '\u{205f}'..='\u{206f}' | '\u{2800}' | '\u{3000}' | '\u{3164}'
        | '\u{feff}' | '\u{ffa0}' | '\u{fff0}'..='\u{fffb}' | '\u{13430}'..='\u{1345f}'
        | '\u{1bca0}'..='\u{1bca3}' | '\u{1d173}'..='\u{1d17a}' | '\u{e0000}'..='\u{e00ff}'
        | '\u{e01f0}'..='\u{e0fff}')
}

/// Says how the sign before it looks, as in many emoji.
fn is_variation(c: char) -> bool {
    matches!(c, '\u{fe00}'..='\u{fe0f}' | '\u{e0100}'..='\u{e01ef}')
}

/// Is it after a sign that has such forms? After a letter, a blank or nothing it only hides.
fn can_vary(before: Option<char>, after: Option<char>) -> bool {
    before.is_some_and(|before| {
        let is_keycap = after == Some('\u{20e3}') && "0123456789#*".contains(before);
        is_keycap || !before.is_ascii() && !is_variation(before)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(content: &str, private: bool, executable: bool) -> File {
        File {
            content: content.into(),
            private,
            executable,
        }
    }

    #[test]
    fn names_go_there_and_back() {
        for (path, file, name) in [
            (
                ".config/one/theme",
                file("x", false, false),
                "dot_config/one/theme",
            ),
            (
                ".ssh/config",
                file("x", true, false),
                "dot_ssh/private_config",
            ),
            ("bin/go", file("x", false, true), "bin/executable_go"),
            (
                ".a",
                file(" \n", true, true),
                "private_empty_executable_dot_a",
            ),
            ("space", file("\u{a0}\u{b}", false, false), "empty_space"),
            (
                "run_me/dot_x",
                file("x", false, false),
                "literal_run_me/literal_dot_x",
            ),
            ("a.tmpl", file("x", false, false), "a.tmpl.literal"),
            ("a.literal", file("x", false, false), "a.literal.literal"),
            (".run_x", file("x", false, false), "dot_run_x"),
        ] {
            assert_eq!(encode(path, &file), name);
            let content = file.content.clone();
            assert_eq!(decode(name, content).unwrap(), (path.to_string(), file));
        }
    }

    #[test]
    fn nothing_that_runs_or_deletes_gets_in() {
        for name in [
            "run_once_x.sh",
            "modify_dot_gitconfig",
            "dot_gitconfig.tmpl",
            ".chezmoiscripts/run_x",
            ".chezmoiremove",
            ".chezmoi.toml.tmpl",
            ".chezmoiexternal.toml",
            ".gitattributes",
            "exact_dot_config/one/theme",
            "remove_dot_gitconfig",
            "symlink_dot_x",
            "encrypted_x",
            "create_x",
            "private_dot_ssh/config",
            "executable_private_x",
            "external_x/y",
        ] {
            assert!(decode(name, "x".into()).is_err(), "{name}");
        }
        // chezmoi would delete the file.
        assert!(decode("dot_gitconfig", Vec::new()).is_err());
    }

    #[test]
    fn some_places_are_not_for_a_setup() {
        for path in [
            ".zshrc",
            ".ZSHRC",
            ".gitconfig",
            ".local/state/one/theme",
            ".Local/share/one/setup.git/config",
            "a/../.zshrc",
            "a//b",
            "a\nb",
            ".netrc",
            ".ssh/id_ed25519",
            "work/.env",
            ".config/one/server.pem",
        ] {
            assert!(forbidden(path).is_some(), "{path}");
        }
        assert!(forbidden(".config/one/shell.zsh").is_none());
        assert!(forbidden(".config/git/config").is_none());
        assert!(forbidden(".ssh/config").is_none());
    }

    #[test]
    fn finds_what_hides() {
        for text in [
            "a\0b",
            "x\u{1b}[2K",
            "x\rtouch y",
            "x\u{8}",
            "x\u{202e}y",
            "x\u{200f}",
            "x\u{9b}2K",
        ] {
            let mut file = file(&format!("ok\n{text}\n"), false, false);
            let found = hides_something(".config/one/shell.zsh", &file).unwrap();
            assert!(found.ends_with("in line 2"), "{found}");
            // The name alone doesn't make it a picture.
            assert!(hides_something(".config/one/a.png", &file).is_some());
            file.content = [b"\x89PNG\r\n".as_slice(), text.as_bytes()].concat();
            assert!(hides_something(".config/one/a.PNG", &file).is_none());
            assert!(hides_something(".config/one/a.zsh", &file).is_some());
            file.executable = true;
            assert!(hides_something(".config/one/a.PNG", &file).is_some());
        }
        for name in [
            ".z\u{17f}hrc",
            ".gitcon\u{fb01}g",
            ".\u{df}h/id_rsa",
            ".ZSHRC",
        ] {
            assert!(forbidden(name).is_some(), "{name}");
        }
        for blank in ['\u{a0}', '\u{3164}', '\u{2800}', '\u{115f}', '\u{ffa0}'] {
            let shown = visible(&format!("x{blank}# y"));
            assert_eq!(shown, format!("x{}# y", blank.escape_unicode()));
        }
        for sign in [
            '\u{fe00}',
            '\u{fe0f}',
            '\u{e0100}',
            '\u{1d173}',
            '\u{1bca0}',
            '\u{fff9}',
            '\u{13430}',
        ] {
            for before in ["", "\t", "x ", "x;", "x\u{a0}", "\u{2764}\u{fe0f}"] {
                let shown = visible(&format!("{before}{sign}# y"));
                let end = format!("{}# y", sign.escape_unicode());
                assert!(shown.ends_with(&end), "{shown}");
            }
        }
        for emoji in [
            "\u{2764}\u{fe0f}",
            "x \u{2601}\u{fe0f}  y",
            "#\u{fe0f}\u{20e3}",
            "\u{845b}\u{e0100}",
        ] {
            assert_eq!(visible(emoji), emoji);
        }
        // A system may run what these say, at login.
        let mut agent = file("", false, false);
        agent.content = b"bplist00\0".to_vec();
        assert!(hides_something("Library/LaunchAgents/x.plist", &agent).is_some());
        // As UTF-16 these are two letters of Chinese, and a shell runs them.
        let mut odd = file("", false, false);
        odd.content = b"\xff\xfe\ntouch x\n".to_vec();
        assert!(hides_something(".config/one/shell.zsh", &odd).is_some());
        let fine = "a\tb\r\n\u{c}\n\u{1f469}\u{200d}\u{1f4bb} \u{e0b0}\n";
        assert!(hides_something(".config/one/x", &file(fine, false, false)).is_none());
    }

    #[test]
    fn reads_odd_texts() {
        let little: Vec<u8> = "\u{feff}a\u{e9}\n"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        let big: Vec<u8> = "\u{feff}a\u{e9}\n"
            .encode_utf16()
            .flat_map(u16::to_be_bytes)
            .collect();
        assert_eq!(readable(&little), "a\u{e9}\n");
        assert_eq!(readable(&big), "a\u{e9}\n");
        assert_eq!(readable(b"a\0b\0\n\0"), "ab\n");
        assert_eq!(readable(b"caf\xe9\n"), "caf\\xe9\n");
    }

    #[test]
    fn nothing_hides_in_the_terminal() {
        assert_eq!(
            visible("a\x1b[2K\rb\tc\u{202e}"),
            "a\\u{1b}[2K\\u{d}b\tc\\u{202e}"
        );
    }
}
