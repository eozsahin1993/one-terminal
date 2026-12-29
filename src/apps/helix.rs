//! Helix: a theme of our own beside the person's, by the name of `one-terminal`. Their settings say
//! whether it's used.

use std::io;
use std::path::PathBuf;

use super::neovim::colors;
use super::write_new;
use crate::core::{App, Editor, Look, Setup, System, Theme, Took};

/// Which color each thing has. The same as in Vim: defaults/share/vim/colors/one-terminal.vim.
const STYLES: &str = include_str!("helix.toml");

pub struct Helix {
    setup: Setup,
    theme: PathBuf,
}

impl Helix {
    pub fn here(setup: &Setup) -> Self {
        Helix {
            setup: setup.clone(),
            theme: setup.home.join(PLACE),
        }
    }

    fn loads_ours(&self) -> bool {
        Editor::chosen(Some("helix")).loads_ours(&self.setup.home)
    }
}

const PLACE: &str = ".config/helix/themes/one-terminal.toml";

impl App for Helix {
    fn undo_theme(&self) -> Option<String> {
        Some(format!("rm ~/{PLACE}"))
    }

    fn name(&self) -> &'static str {
        "Helix"
    }

    fn is_here(&self, _: &dyn System) -> bool {
        self.loads_ours() || Editor::here(&self.setup).is_ok_and(|editor| editor.name == "helix")
    }

    fn editors(&self) -> &'static [&'static str] {
        &["helix"]
    }

    fn take(&self, look: &Look, _: &dyn System) -> io::Result<Took> {
        write_new(&self.theme, &styles(&look.theme))?;
        Ok(if self.loads_ours() {
            Took::new("switched. In open windows: :config-reload")
        } else {
            Took::new("left as it is: you have settings of your own for it").note(
                "To give it the theme, have this line first in them: theme = \"one-terminal\"",
            )
        })
    }
}

fn styles(theme: &Theme) -> String {
    let mut text = format!(
        "# From `one theme`, which writes this file: {}\n{STYLES}\n[palette]\n",
        theme.name
    );
    for (name, color) in colors(theme) {
        text += &format!("{name} = \"{color}\"\n");
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_color_is_one_of_the_theme() {
        let text = styles(&Theme::named("nord").unwrap());
        let (styles, palette) = text.split_once("[palette]").unwrap();
        for line in styles.lines().filter(|line| !line.starts_with('#')) {
            for (key, value) in line.split(',').filter_map(|part| part.split_once(" = \"")) {
                let name = value.split('"').next().unwrap();
                assert!(
                    palette.contains(&format!("\n{name} = ")) || key.ends_with("style"),
                    "{line}"
                );
            }
        }
    }
}
