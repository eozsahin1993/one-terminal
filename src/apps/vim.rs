//! Vim: a file with the theme's colors, for the colorscheme that comes with `one`, in
//! defaults/share/vim. Neovim without LazyVim has the same one.

use std::io;
use std::path::PathBuf;

use super::neovim::colors;
use super::write_new;
use crate::core::{App, Editor, Look, Setup, System, Theme, Took};

pub struct Vim {
    setup: Setup,
}

impl Vim {
    pub fn here(setup: &Setup) -> Self {
        Vim {
            setup: setup.clone(),
        }
    }

    fn loads_ours(&self) -> bool {
        Editor::chosen(Some("vim")).loads_ours(&self.setup.home)
    }
}

impl App for Vim {
    fn name(&self) -> &'static str {
        "Vim"
    }

    /// Every Mac has one. It counts for those who use it.
    fn is_here(&self, _: &dyn System) -> bool {
        self.loads_ours() || Editor::here(&self.setup).is_ok_and(|editor| editor.name == "vim")
    }

    fn editors(&self) -> &'static [&'static str] {
        &["vim"]
    }

    fn take(&self, look: &Look, _: &dyn System) -> io::Result<Took> {
        write_colors(&self.setup, &look.theme)?;
        Ok(if self.loads_ours() {
            Took::new("switched, from its next start")
        } else {
            Took::new("left as it is: you have settings of your own for it").note(
                "To give it the theme, add this line to them: \
                 source ~/.local/share/one/defaults/vim/theme.vim",
            )
        })
    }
}

/// Where the colorscheme looks for them.
fn file(setup: &Setup) -> PathBuf {
    setup.state.join("vim.vim")
}

pub(super) fn write_colors(setup: &Setup, theme: &Theme) -> io::Result<()> {
    let mut text = format!(
        "\" From `one theme`, which writes this file: {}\nlet g:one_terminal_colors = {{}}\n",
        theme.name
    );
    for (name, color) in colors(theme) {
        text += &format!("let g:one_terminal_colors.{name} = '{color}'\n");
    }
    write_new(&file(setup), &text)
}
