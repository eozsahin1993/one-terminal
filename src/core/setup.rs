use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

/// The tools that come with `one`, by their plain names. A person's own are in their setup.
const BASE_TOOLS: &[&str] = &[
    "git",
    "chezmoi",
    "gh",
    "herdr",
    "co-herdr",
    "starship",
    "eza",
    "zoxide",
    "fzf",
    "bat",
    "fd",
    "ripgrep",
    "jq",
    "neovim",
    "tree-sitter-cli",
    "lazygit",
    "btop",
    "fastfetch",
    "tmux",
    "jetbrains-mono-nerd-font",
];

/// Where the settings are on this machine.
///
/// `folder` is the setup, the same on every machine once it is shared, with the files that the
/// person added from elsewhere in `home`. In it:
/// - `theme`: the name of the theme
/// - `tools`: the person's own tools, one on a line
///
/// `state` is this machine's own and never sent. In it:
/// - `theme`: the theme of this machine alone, if it has one
/// - `added`: files that go with the next `one push`, by their place in the home folder
/// - `kept/`: files as they were before `one` replaced them, in numbered folders
///
/// `repo` is a git repo, there after `one init`. See `sync`.
///
/// In `theme` and `tools`, `#` starts a comment.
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

    /// The theme for all machines.
    pub fn shared_theme(&self) -> io::Result<Option<String>> {
        Ok(lines(&self.folder.join("theme"))?.into_iter().next())
    }

    /// The theme of this machine alone.
    pub fn own_theme(&self) -> io::Result<Option<String>> {
        Ok(lines(&self.state.join("theme"))?.into_iter().next())
    }

    /// Gives this machine a theme of its own, or none.
    pub fn set_own_theme(&self, theme: Option<&str>) -> io::Result<()> {
        let file = self.state.join("theme");
        let done = match theme {
            Some(theme) => fs::create_dir_all(&self.state)
                .and_then(|()| fs::write(&file, format!("{theme}\n"))),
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

    /// The tools that belong on every machine: those of `one`, then the person's own.
    pub fn tools(&self) -> io::Result<Vec<String>> {
        Ok(tools_with(lines(&self.folder.join("tools"))?))
    }
}

/// The tools of `one`, then these.
pub fn tools_with(own: Vec<String>) -> Vec<String> {
    let mut tools: Vec<String> = BASE_TOOLS.iter().map(|tool| tool.to_string()).collect();
    for tool in own {
        if !tools.contains(&tool) {
            tools.push(tool);
        }
    }
    tools
}

/// Does it come with `one`?
pub fn is_base(tool: &str) -> bool {
    BASE_TOOLS.contains(&tool)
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
