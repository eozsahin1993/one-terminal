use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use super::part::{Choice, PARTS, Part};
use super::{Editor, Font, System, defaults};

/// The one tool with an installer of its own.
pub(super) const HEEL: &str = "heel";
/// What it was called before. Someone's own `tools` may still say so.
const HEEL_BEFORE: &str = "co-herdr";

/// The tools that each machine has from the start, by their plain names, next to those that a choice
/// brings: the font, the editor and the terminal app. A person's own are in their setup.
const BASE_TOOLS: &[&str] = &[
    "chezmoi", "herdr", HEEL, "starship", "eza", "zoxide", "fzf", "bat", "fd", "ripgrep", "jq",
];

/// One that comes with `one` too, but only once someone types its name, so that a new machine is ready
/// sooner.
pub struct Later {
    /// What someone types.
    pub command: &'static str,
    /// Its plain name.
    pub tool: &'static str,
    /// About how much there is to download, as of December 2026, with what it needs.
    pub megabytes: u32,
}

/// start.zsh has the same list.
pub const LATER_TOOLS: &[Later] = &[
    later(HEEL_NEEDS, HEEL_NEEDS, 14),
    later("lazygit", "lazygit", 8),
    later("btop", "btop", 1),
    later("fastfetch", "fastfetch", 1),
    later("tmux", "tmux", 5),
    later("tldr", "tlrc", 1),
    later("dust", "dust", 1),
    later("lazydocker", "lazydocker", 5),
    later("mise", "mise", 117),
];

const fn later(command: &'static str, tool: &'static str, megabytes: u32) -> Later {
    Later {
        command,
        tool,
        megabytes,
    }
}

/// Heel's skills run it by themselves, so where Heel is, it's there from the start.
pub(super) const HEEL_NEEDS: &str = "gh";

/// Those that came with `one` from the start before. Not git any more: the one of Apple's command line
/// tools does all that `one` and its tools need.
const BASE_BEFORE: &[&str] = &["git", "gh", "lazygit", "btop", "fastfetch", "tmux"];

/// Where the settings are on this machine.
///
/// `folder` is the setup, the same on every machine once it is shared, with the files that the
/// person added from elsewhere in `home`. In it:
/// - `theme`, `font`, `font-size`, `editor`, `terminal-app`: what is chosen of each `Part`, if anything
/// - `tools`: the person's own tools, one on a line
/// - `files`: folders that go along, and which machines have which file. See `list`
///
/// `state` is this machine's own and never sent. In it:
/// - the same files as in the setup, for each `Part` that this machine has a choice of its own of
/// - `added`: files that go with the next `one push`, by their place in the home folder
/// - `name`: what `files` calls this machine, once it needs a name
/// - `kept/`: files as they were before `one` replaced them, in numbered folders
///
/// `repo` is a git repo, there after `one init`. See `sync`.
///
/// In all of these, `#` starts a comment.
#[derive(Debug, Clone)]
pub struct Setup {
    pub home: PathBuf,
    pub folder: PathBuf,
    pub state: PathBuf,
    pub repo: PathBuf,
}

impl Setup {
    pub fn in_home(home: &Path) -> Self {
        Setup {
            home: home.to_path_buf(),
            folder: home.join(".config/one"),
            state: home.join(".local/state/one"),
            repo: home.join(".local/share/one/setup.git"),
        }
    }

    /// Does it sync? Only after `one init`.
    pub fn is_shared(&self) -> bool {
        self.repo.exists()
    }

    /// Has `one init` put the settings that come with `one` on this machine?
    pub fn is_set_up(&self) -> bool {
        self.home.join(defaults::FOLDER).is_dir()
    }

    /// What is chosen of a part, here and for all machines.
    pub fn choice(&self, part: &Part) -> io::Result<Choice> {
        let first = |folder: &Path| {
            let lines = lines(&folder.join(part.file));
            lines.map(|lines| lines.into_iter().next())
        };
        Ok(Choice {
            own: first(&self.state)?,
            shared: first(&self.folder)?,
        })
    }

    /// Gives this machine a choice of its own, or none.
    pub fn set_own(&self, part: &Part, name: Option<&str>) -> io::Result<()> {
        let file = self.state.join(part.file);
        let done = match name {
            Some(name) => {
                fs::create_dir_all(&self.state).and_then(|()| fs::write(&file, format!("{name}\n")))
            }
            None => match fs::remove_file(&file) {
                Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
                done => done,
            },
        };
        done.map_err(|error| {
            io::Error::new(
                error.kind(),
                format!("can't write {}: {error}", file.display()),
            )
        })
    }

    /// The next free folder for copies. Not made yet, but `kept` is.
    pub fn next_kept(&self) -> io::Result<PathBuf> {
        let all = self.state.join("kept");
        fs::create_dir_all(&all)?;
        let mut number = 1;
        while all.join(number.to_string()).exists() {
            number += 1;
        }
        Ok(all.join(number.to_string()))
    }

    /// The tools that belong on this machine: those of `one`, of what is chosen, then the person's own.
    pub fn tools(&self, system: &dyn System) -> io::Result<Vec<String>> {
        let own = lines(&self.folder.join("tools"))?;
        self.tools_with(system, |part| Ok(self.choice(part)?.shared), own)
    }

    /// What to type for those that come once they're used, and aren't here yet. `tools`: what belongs
    /// here at once.
    pub(super) fn later_tools(&self, system: &dyn System, tools: &[String]) -> Vec<String> {
        let at_once = |later: &Later| tools.iter().any(|tool| tool == later.tool);
        let later = LATER_TOOLS.iter();
        later
            .filter(|later| !at_once(later) && !system.has(later.tool))
            .map(|later| later.command.to_string())
            .collect()
    }

    /// The same for a setup that isn't here yet: what it has chosen for all machines, and its own.
    pub fn tools_with(
        &self,
        system: &dyn System,
        shared: impl Fn(&Part) -> io::Result<Option<String>>,
        own: Vec<String>,
    ) -> io::Result<Vec<String>> {
        let mut tools: Vec<String> = BASE_TOOLS.iter().copied().map(String::from).collect();
        for part in PARTS {
            let name = match self.choice(part)?.own {
                Some(own) => Some(own),
                None => shared(part)?,
            };
            tools.extend(part.tools(name.as_deref()).into_iter().map(String::from));
        }
        if system.has(HEEL) {
            tools.push(HEEL_NEEDS.to_string());
        }
        for tool in own {
            if !tools.contains(&tool) && tool != HEEL_BEFORE {
                tools.push(tool);
            }
        }
        Ok(tools)
    }
}

/// Does it come with `one` from the start, or did it?
pub fn is_base(tool: &str) -> bool {
    BASE_TOOLS.contains(&tool)
        || BASE_BEFORE.contains(&tool)
        || Font::of(tool).is_some()
        || Editor::chosen(None).tools.contains(&tool)
}

/// Does `one` name it itself, so that the name is right?
pub(super) fn is_known(tool: &str) -> bool {
    let brings = |part: &&Part, name: &String| part.tools(Some(name)).contains(&tool);
    let brought = |part: &&Part| part.names().iter().any(|name| brings(part, name));
    is_base(tool) || LATER_TOOLS.iter().any(|later| later.tool == tool) || PARTS.iter().any(brought)
}

/// The lines of a file, without comments and empty ones. None if there is no such file.
fn lines(file: &Path) -> io::Result<Vec<String>> {
    let text = match fs::read_to_string(file) {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => {
            let message = format!("can't read {}: {error}", file.display());
            return Err(io::Error::new(error.kind(), message));
        }
    };
    Ok(entries(&text))
}

/// What a file such as `theme` or `tools` lists.
pub fn entries(text: &str) -> Vec<String> {
    text.lines()
        .map(|line| line.split('#').next().unwrap_or_default().trim())
        .filter(|line| !line.is_empty())
        .map(String::from)
        .collect()
}
