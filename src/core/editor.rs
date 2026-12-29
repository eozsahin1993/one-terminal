//! `one editor`: what opens files, by itself and for git, herdr and all else that asks for an editor.
//! Only the one that is picked gets installed.

use std::env;
use std::fs;
use std::io;
use std::path::Path;

use super::defaults::{self, STARTS};
use super::files::visible;
use super::init::TOOLS_BEGUN;
use super::look::{Switched, everyones, switch};
use super::part::{EDITOR, SHARED};
use super::{App, Person, Setup, Syncing};

/// In the notes on how to undo things.
const TITLE: &str = "## The editor";

/// What start.zsh notes beside an `EDITOR` that it has set itself: zsh's keys, then the same command.
const OURS: &str = "_ONE_EDITOR";

#[derive(Debug, PartialEq)]
pub struct Editor {
    /// What the person types.
    pub name: &'static str,
    /// What it's called.
    pub title: &'static str,
    /// What has to be installed for it. Nothing for Vim, which comes with the system.
    pub tools: &'static [&'static str],
    /// What `EDITOR` is with it. One with windows of its own has to be told to wait, or git would
    /// take the text before it's written. start.zsh has the same list.
    pub command: &'static str,
    /// Where a person's settings for it may be, if `one` has something for them to load. It starts
    /// the first if there are none.
    settings: &'static [&'static str],
    /// What a line in them has that loads it.
    loads: &'static str,
}

const NEOVIMS: Editor = Editor {
    name: "neovim",
    title: "Neovim",
    tools: &["neovim"],
    command: "nvim",
    settings: &[".config/nvim/init.lua"],
    loads: "one/defaults/nvim/init.lua",
};

static EDITORS: [Editor; 6] = [
    Editor {
        name: "lazyvim",
        title: "LazyVim",
        tools: &["neovim", "tree-sitter-cli"],
        ..NEOVIMS
    },
    NEOVIMS,
    Editor {
        name: "vim",
        title: "Vim",
        tools: &[],
        command: "vim",
        settings: &[".vimrc", ".vim/vimrc", ".config/vim/vimrc"],
        loads: "one/defaults/vim/theme.vim",
    },
    Editor {
        name: "helix",
        title: "Helix",
        tools: &["helix"],
        command: "hx",
        settings: &[".config/helix/config.toml"],
        loads: "\"one-terminal\"",
    },
    Editor {
        name: "vscode",
        title: "VS Code",
        tools: &["visual-studio-code"],
        command: "code --wait",
        settings: &[],
        loads: "",
    },
    Editor {
        name: "zed",
        title: "Zed",
        tools: &["zed"],
        command: "zed --wait",
        settings: &[],
        loads: "",
    },
];

impl Editor {
    pub fn all() -> impl Iterator<Item = &'static Editor> {
        EDITORS.iter()
    }

    /// The one that a machine has with this choice. A choice of another version of `one` may be
    /// unknown here.
    pub fn chosen(name: Option<&str>) -> &'static Editor {
        let of = |name: Option<&str>| Editor::all().find(|editor| Some(editor.name) == name);
        of(name)
            .or_else(|| of(EDITOR.default))
            .expect("the default is one")
    }

    /// The one of this machine.
    pub fn here(setup: &Setup) -> io::Result<&'static Editor> {
        Ok(Editor::chosen(setup.choice(&EDITOR)?.now()))
    }

    /// Do the person's settings for it load what comes with `one`?
    pub fn loads_ours(&self, home: &Path) -> bool {
        self.settings
            .iter()
            .any(|file| self.is_loaded_in(&home.join(file)))
    }

    /// The same for one file.
    pub fn is_loaded_in(&self, file: &Path) -> bool {
        let is_comment = |line: &str| ["--", "\"", "#"].iter().any(|sign| line.starts_with(sign));
        !self.loads.is_empty()
            && fs::read_to_string(file).is_ok_and(|text| {
                let mut lines = text.lines().map(str::trim_start);
                lines.any(|line| line.contains(self.loads) && !is_comment(line))
            })
    }

    fn is_neovim(&self) -> bool {
        self.command == NEOVIMS.command
    }
}

/// `one editor`: the list, and what a person may wonder about.
pub fn list(setup: &Setup) -> io::Result<String> {
    let mut list = EDITOR.list(setup)?;
    let editor = Editor::here(setup)?;
    let own = own_neovim(setup).filter(|_| editor.is_neovim());
    for line in own.into_iter().chain(wins(editor)) {
        list += &format!("{line}\n");
    }
    Ok(list)
}

/// If Neovim has a setup that isn't ours, says so. LazyVim is only there if that loads it.
fn own_neovim(setup: &Setup) -> Option<String> {
    let start = STARTS
        .iter()
        .find(|start| start.file.path == NEOVIMS.settings[0])?;
    let theirs = defaults::theirs(setup, start).filter(|_| !NEOVIMS.loads_ours(&setup.home))?;
    Some(format!(
        "Neovim has your own setup, ~/{theirs}. `one` leaves that as it is"
    ))
}

/// If the person has set one themselves, that wins. Says so, if it's another one than this.
fn wins(editor: &Editor) -> Option<String> {
    let set = |name: &str| env::var(name).ok().filter(|value| !value.is_empty());
    let ours = set(OURS);
    let ours = ours.as_deref().and_then(|ours| ours.split_once(' '));
    let own = set("EDITOR").filter(|own| Some(own.as_str()) != ours.map(|(_, command)| command));
    // Most programs look at this one first.
    let (name, own) = match (set("VISUAL"), own) {
        (Some(own), _) => ("VISUAL", own),
        (None, Some(own)) => ("EDITOR", own),
        (None, None) => return None,
    };
    (own != editor.command).then(|| {
        format!(
            "You have set {name} to {} yourself, so git and the like open that. `n` opens {}",
            visible(&own),
            editor.title
        )
    })
}

/// What to say of a switch that the apps don't: the shell has it.
pub(super) fn notes(setup: &Setup) -> io::Result<Vec<String>> {
    let editor = Editor::here(setup)?;
    let mut notes = vec![if setup.home.join(defaults::FOLDER).is_dir() {
        "New windows have it: `n`, git and all else that opens an editor. In this one: exec zsh"
            .to_string()
    } else {
        "Your shell has it once `one init` has set this machine up".to_string()
    }];
    notes.extend(own_neovim(setup).filter(|_| editor.is_neovim()));
    notes.extend(wins(editor));
    Ok(notes)
}

impl Syncing<'_> {
    /// Switches this machine to an editor, or with `shared` back to everyone's. Installs it first if
    /// it isn't there, and changes nothing if that fails.
    pub fn switch_editor(&self, person: &mut dyn Person, name: &str) -> io::Result<Switched> {
        let _lock = self.lock()?;
        let chosen = if name == SHARED {
            everyones(&EDITOR, self.setup)?.unwrap_or_default()
        } else {
            name.to_string()
        };
        EDITOR.check(&chosen)?;
        let editor = Editor::chosen(Some(&chosen));
        // To move it away is for them to do. `shared` is only a way back.
        if name == "lazyvim"
            && let Some(own) = own_neovim(self.setup)
        {
            return Err(io::Error::other(format!(
                "{own}, so the editor stays as it was. To have LazyVim, move that folder away first. \
                 To have Neovim as it is: one editor neovim"
            )));
        }
        self.get_editor(person, editor, name)?;
        self.start_settings(editor)?;
        switch(&EDITOR, self.setup, self.system, self.apps, name)
    }

    fn get_editor(&self, person: &mut dyn Person, editor: &Editor, name: &str) -> io::Result<()> {
        let missing = editor.tools.iter().filter(|tool| !self.system.has(tool));
        let missing: Vec<String> = missing.map(|tool| tool.to_string()).collect();
        if missing.is_empty() {
            return Ok(());
        }
        let title = editor.title;
        if let Some(how) = self.system.no_installer() {
            return Err(io::Error::other(format!(
                "{title} isn't installed, so the editor stays as it was. {how}"
            )));
        }
        let with = self.system.installer();
        let tools = missing.join(", ");
        person.say(&format!(
            "{title} isn't here yet. {with} installs it now: {tools}\n"
        ))?;
        // Those of an `one init` that was stopped while it installed.
        self.note_tools()?;
        self.begin(TOOLS_BEGUN, &missing.join("\n"))?;
        let left = self.install(person, &missing)?;
        self.note_tools()?;
        if left.is_empty() {
            return Ok(());
        }
        // An app that came in another way is in the way of a new one.
        let program = editor.command.split(' ').next().unwrap_or_default();
        let hint = if editor.command == program {
            String::new()
        } else {
            format!(
                ". If you have the app already, it's only its command that is missing: \
                 {title} can install `{program}` itself, from its command palette"
            )
        };
        Err(io::Error::other(format!(
            "{title} isn't installed, so the editor stays as it was. To try again: one editor {name}{hint}"
        )))
    }

    /// Starts the settings of an editor if there are none, and notes how to undo that. Before it gets
    /// its colors.
    pub(super) fn start_settings(&self, editor: &Editor) -> io::Result<()> {
        // They load ours, which `one init` puts there.
        if !self.setup.home.join(defaults::FOLDER).is_dir() {
            return Ok(());
        }
        for start in STARTS.iter().filter(|start| start.is_for(editor)) {
            let path = start.file.path;
            let place = self.setup.home.join(path);
            if !start.editors.is_empty()
                && place.symlink_metadata().is_err()
                && defaults::theirs(self.setup, start).is_none()
            {
                self.undo(TITLE, &format!("rm ~/{path}"))?;
                defaults::put_start(self.setup, start)?;
            }
        }
        let its = |app: &&&dyn App| app.editors().contains(&editor.name);
        let its = self.apps.iter().filter(its);
        for how in its.filter_map(|app| app.undo_theme()) {
            self.undo(TITLE, &how)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_editor_waits_until_a_text_is_written() {
        for editor in Editor::all() {
            let in_the_terminal = ["nvim", "vim", "hx"].contains(&editor.command);
            assert!(
                in_the_terminal || editor.command.ends_with(" --wait"),
                "{}",
                editor.name
            );
        }
    }

    #[test]
    fn an_editor_that_this_version_does_not_know() {
        assert_eq!(Editor::chosen(Some("emacs")).name, "lazyvim");
        assert_eq!(Editor::chosen(None).name, "lazyvim");
        assert_eq!(Editor::chosen(Some("vim")).name, "vim");
    }

    #[test]
    fn what_one_starts_loads_what_is_ours() {
        for start in STARTS.iter().filter(|start| !start.editors.is_empty()) {
            for name in start.editors {
                let editor = Editor::chosen(Some(name));
                assert_eq!(editor.settings[0], start.file.path);
                assert!(start.file.text.contains(editor.loads), "{name}");
            }
        }
    }
}
