//! `one`'s own section in ~/.zshrc. Nothing else in that file is ever changed.

use std::fs;
use std::io::{self, ErrorKind};
use std::path::Path;

use super::sync::at;
use super::{System, chezmoi};

const START: &str = "# >>> one-terminal";
const END: &str = "# <<< one-terminal";

pub const SECTION: &str = "\
# >>> one-terminal: managed by `one`, don't edit by hand >>>
[[ ! -r ~/.config/one/shell.zsh ]] || source ~/.config/one/shell.zsh
# <<< one-terminal <<<
";

/// What there is to do with the file.
#[derive(Debug, PartialEq)]
pub enum Zshrc {
    /// It loads the shared part already.
    Has,
    /// The whole file with the section in it.
    Write(Vec<u8>),
    /// `one` can't be sure that the file is only the person's. This says why.
    Leave(String),
}

/// Looks at the file, and changes nothing.
pub fn look(file: &Path, home: &Path, system: &dyn System) -> io::Result<Zshrc> {
    // Asked before the file is read, as this takes a while.
    let why = whose(file, home, system)?;
    let text = match fs::read(file) {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => Vec::new(),
        Err(_) if why.is_some() => Vec::new(),
        Err(error) => return Err(at(file, error)),
    };
    let new = with_section(&text);
    Ok(match why {
        Some(why) if new != Zshrc::Has => Zshrc::Leave(why.to_string()),
        _ => new,
    })
}

/// Why it may not be only the person's to change, if so.
fn whose(file: &Path, home: &Path, system: &dyn System) -> io::Result<Option<&'static str>> {
    let mut folders = file
        .ancestors()
        .skip(1)
        .take_while(|folder| *folder != home);
    if folders.any(Path::is_symlink) {
        return Ok(Some(
            "it's in a folder that is a link, so another dotfiles tool may look after it",
        ));
    }
    let about = match file.symlink_metadata() {
        Ok(about) => about,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(at(file, error)),
    };
    Ok(if about.is_symlink() {
        Some("it's a link, so another dotfiles tool may look after it")
    } else if !about.is_file() {
        Some("it's no plain file")
    } else if about.permissions().readonly() {
        Some("it's set to read only")
    } else if system
        .access(file)
        .map_err(|error| at(file, error))?
        .has_twin
    {
        Some("the same file has another name too, so another dotfiles tool may look after it")
    } else if chezmoi::has(file, system) {
        Some("your own chezmoi looks after it")
    } else {
        None
    })
}

fn with_section(text: &[u8]) -> Zshrc {
    let lines: Vec<&[u8]> = text.split_inclusive(|byte| *byte == b'\n').collect();
    let find = |mark: &str| -> Vec<usize> {
        let starts = |line: &&[u8]| line.trim_ascii_start().starts_with(mark.as_bytes());
        (0..lines.len()).filter(|i| starts(&lines[*i])).collect()
    };
    match (&find(START)[..], &find(END)[..]) {
        ([], []) => {}
        ([start], [end]) if start < end => {
            if lines[*start..=*end].concat().trim_ascii_end() == SECTION.trim_end().as_bytes() {
                return Zshrc::Has;
            }
            let (before, after) = (lines[..*start].concat(), lines[*end + 1..].concat());
            return Zshrc::Write([before, SECTION.into(), after].concat());
        }
        _ => {
            let why = "the marks around one-terminal's section are no longer in order";
            return Zshrc::Leave(why.to_string());
        }
    }
    let loads = |line: &&[u8]| {
        let line = String::from_utf8_lossy(line);
        let line = line.trim();
        !line.starts_with('#')
            && line.contains("/.config/one/shell.zsh")
            && (line.contains("source ") || line.contains(". "))
    };
    if lines.iter().any(loads) {
        return Zshrc::Has;
    }
    let mut new = text.to_vec();
    if !new.is_empty() {
        new.extend(if new.ends_with(b"\n") {
            &b"\n"[..]
        } else {
            b"\n\n"
        });
    }
    new.extend(SECTION.bytes());
    Zshrc::Write(new)
}

/// Writes it in one go. A stop halfway leaves the old one. `state` is where only the person can
/// look into, for the new one until then.
pub fn write(file: &Path, state: &Path, text: &[u8]) -> io::Result<()> {
    let put = |new: &Path| {
        fs::write(new, "")?;
        // First, as it may hold keys.
        if let Ok(before) = file.metadata() {
            fs::set_permissions(new, before.permissions())?;
        }
        fs::write(new, text)?;
        fs::rename(new, file)
    };
    let mut beside = file.as_os_str().to_owned();
    beside.push(".one-new");
    // Beside it only if the state folder is on another disk.
    let new = [state.join("zshrc.new"), beside.into()];
    put(&new[0])
        .or_else(|_| put(&new[1]))
        .inspect_err(|_| new.iter().for_each(|new| _ = fs::remove_file(new)))
        .map_err(|error| at(file, error))
}

/// Lines of theirs that start a tool which ours starts too, by their numbers.
pub fn starts_too(text: &[u8]) -> Vec<(usize, &'static str)> {
    const SIGNS: &[(&str, &str)] = &[
        ("starship init", "starship"),
        ("fzf --zsh", "fzf"),
        (".fzf.zsh", "fzf"),
        ("fzf/shell/", "fzf"),
        ("zoxide init", "zoxide"),
    ];
    let text = String::from_utf8_lossy(text);
    let lines = text.lines().enumerate();
    lines
        .filter(|(_, line)| !line.trim_start().starts_with('#'))
        .filter_map(|(number, line)| {
            let (_, tool) = SIGNS.iter().find(|(sign, _)| line.contains(sign))?;
            Some((number + 1, *tool))
        })
        .collect()
}

/// Does it load the bash model that came before this program?
pub fn has_bash_model(text: &[u8]) -> bool {
    String::from_utf8_lossy(text)
        .lines()
        .any(|line| !line.trim_start().starts_with('#') && line.contains("/shell/one.zsh"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn written(text: &str) -> String {
        match with_section(text.as_bytes()) {
            Zshrc::Write(new) => String::from_utf8(new).unwrap(),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn all_else_stays() {
        assert_eq!(written(""), SECTION);
        assert_eq!(written("a\n"), format!("a\n\n{SECTION}"));
        assert_eq!(written("a"), format!("a\n\n{SECTION}"));
        let new = [b"\xff\n\n".as_slice(), SECTION.as_bytes()].concat();
        assert_eq!(with_section(b"\xff\n"), Zshrc::Write(new));
    }

    #[test]
    fn a_folder_that_is_a_link_is_left() {
        struct Nothing;
        impl System for Nothing {
            fn has(&self, _: &str) -> bool {
                false
            }
            fn run_within(
                &self,
                _: &mut std::process::Command,
                _: std::time::Duration,
            ) -> io::Result<Option<std::process::ExitStatus>> {
                Ok(None)
            }
        }
        // On a Mac, /etc is a link to a folder.
        if Path::new("/etc").is_symlink() {
            let found = look(Path::new("/etc/no-such-file"), Path::new("/"), &Nothing).unwrap();
            assert!(matches!(found, Zshrc::Leave(_)));
        }
    }

    #[test]
    fn only_one_section() {
        for text in [
            format!("a\n{SECTION}b\n"),
            SECTION.trim_end().to_string(),
            "a\n source ~/.config/one/shell.zsh\n".to_string(),
        ] {
            assert_eq!(with_section(text.as_bytes()), Zshrc::Has, "{text}");
        }
        assert_eq!(
            written(&format!("a\n{START}: older\nold\n{END} <<<\nb")),
            format!("a\n{SECTION}b")
        );
        let commented = "# source ~/.config/one/shell.zsh\n";
        assert_eq!(written(commented), format!("{commented}\n{SECTION}"));
    }

    #[test]
    fn broken_marks_are_left() {
        for text in [
            format!("{START}\nmine\n"),
            format!("{END}\n{START}\n"),
            format!("{SECTION}{SECTION}"),
        ] {
            assert!(matches!(with_section(text.as_bytes()), Zshrc::Leave(_)));
        }
    }

    #[test]
    fn finds_what_starts_twice() {
        let text = b"# starship init zsh\neval \"$(starship init zsh)\"\n\n[ -f ~/.fzf.zsh ] && source ~/.fzf.zsh\n";
        assert_eq!(starts_too(text), [(2, "starship"), (4, "fzf")]);
    }
}
