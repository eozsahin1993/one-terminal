use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

/// The tools that come with `one`, by their plain names. A person's own are in their setup.
const BASE_TOOLS: &[&str] = &[
    "git",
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
/// `folder` is the setup, the same on every machine once it is shared. In it:
/// - `theme`: the name of the theme
/// - `tools`: the person's own tools, one on a line
///
/// `state` is this machine's own and never sent. In it:
/// - `theme`: the theme of this machine alone, if it has one
///
/// In all of these files, `#` starts a comment.
pub struct Setup {
    pub folder: PathBuf,
    pub state: PathBuf,
}

impl Setup {
    pub fn in_home(home: &Path) -> Self {
        Setup {
            folder: home.join(".config/one"),
            state: home.join(".local/state/one"),
        }
    }

    /// Does it sync? Only after `one init`.
    pub fn is_shared(&self) -> bool {
        // Not left to git, which would also take a repo that the home folder itself is in.
        self.folder.join(".git").exists()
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

    /// The tools that belong on every machine: those of `one`, then the person's own.
    pub fn tools(&self) -> io::Result<Vec<String>> {
        let mut tools: Vec<String> = BASE_TOOLS.iter().map(|tool| tool.to_string()).collect();
        for tool in lines(&self.folder.join("tools"))? {
            if !tools.contains(&tool) {
                tools.push(tool);
            }
        }
        Ok(tools)
    }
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
    Ok(text
        .lines()
        .map(|line| line.split('#').next().unwrap_or_default().trim())
        .filter(|line| !line.is_empty())
        .map(String::from)
        .collect())
}
