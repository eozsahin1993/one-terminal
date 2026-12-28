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
    let path = path.to_lowercase();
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
    for c in text.chars() {
        let hides = matches!(c,
            '\u{ad}' | '\u{61c}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}' | '\u{feff}' | '\u{e0000}'..='\u{e007f}');
        if (c.is_control() && c != '\t') || hides {
            shown.extend(c.escape_unicode());
        } else {
            shown.push(c);
        }
    }
    shown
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
