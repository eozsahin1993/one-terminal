//! The settings that come with `one`, from the folder defaults/. docs/defaults.md says what is in them.

/// A file that comes with `one`. `path` starts at the home folder.
#[derive(Debug, PartialEq)]
pub struct File {
    pub path: &'static str,
    pub text: &'static str,
}

/// A start for a file that is the person's own.
#[derive(Debug, PartialEq)]
pub struct Start {
    pub file: File,
    /// If one of these is there, they have settings of their own for this, and don't get ours.
    pub unless: &'static [&'static str],
}

macro_rules! ours {
    ($path:literal) => {
        File {
            path: concat!(".local/share/one/defaults/", $path),
            text: include_str!(concat!("../../defaults/share/", $path)),
        }
    };
}

macro_rules! start {
    ($path:literal, unless $($unless:literal),+) => {
        Start {
            file: File {
                path: $path,
                text: include_str!(concat!("../../defaults/home/", $path)),
            },
            unless: &[$($unless),+],
        }
    };
}

/// Ours: each version of `one` puts its own in their place, and takes away what else is in
/// that folder.
pub const OURS: &[File] = &[
    ours!("LICENSES.md"),
    ours!("functions/_one_split"),
    ours!("functions/dip"),
    ours!("functions/eff"),
    ours!("functions/ff"),
    ours!("functions/fip"),
    ours!("functions/ga"),
    ours!("functions/gd"),
    ours!("functions/hdl"),
    ours!("functions/hdlm"),
    ours!("functions/hsl"),
    ours!("functions/lip"),
    ours!("functions/sff"),
    ours!("git.conf"),
    ours!("nvim/init.lua"),
    ours!("nvim/lazy-lock.json"),
    ours!("nvim/lua/one/theme.lua"),
    ours!("shell.zsh"),
    ours!("starship.toml"),
    ours!("start.zsh"),
    ours!("tmux.conf"),
];

/// Theirs: written once, where there is none, and never again. Those of a tool that can load a
/// second file load ours, and what the person adds wins. Look at what is there for all of them before
/// writing any: one of these may be another's `unless`.
pub const STARTS: &[Start] = &[
    start!(".claude/co-herdr/settings.md", unless ".claude/co-herdr/settings.md"),
    start!(".config/btop/btop.conf", unless ".config/btop/btop.conf"),
    start!(".config/fastfetch/config.jsonc", unless ".config/fastfetch/config.jsonc"),
    start!(".config/git/config", unless ".config/git/config"),
    start!(".config/herdr/config.toml", unless ".config/herdr/config.toml"),
    start!(".config/nvim/init.lua", unless ".config/nvim"),
    // Without it, `git config --global user.email` would write into the file above.
    start!(".gitconfig", unless ".gitconfig", ".config/git/config"),
    start!(".config/one/shell.zsh", unless ".config/one/shell.zsh"),
    start!(".config/one/theme", unless ".config/one/theme"),
    start!(".config/tmux/tmux.conf", unless ".config/tmux/tmux.conf", ".tmux.conf"),
];
