//! Neovim: a file with the theme's colors, which the setup that comes with `one` loads and watches.
//!
//! One plugin, aether.nvim, draws any theme from its colors, as in Omarchy. Only for the themes of
//! the two plugins that LazyVim always has are those used: they know more colors than a terminal's.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::{on_path, write};
use crate::core::{App, Color, Look, Setup, System, Theme, Took};

/// Our themes, and what LazyVim's own plugins call them.
const IN_LAZYVIM: &[(&str, &str)] = &[
    ("catppuccin", "catppuccin-mocha"),
    ("catppuccin-frappe", "catppuccin-frappe"),
    ("catppuccin-macchiato", "catppuccin-macchiato"),
    ("tokyo-night", "tokyonight-night"),
    ("tokyo-night-moon", "tokyonight-moon"),
    ("tokyo-night-storm", "tokyonight-storm"),
];

const BLACK: Color = Color(0, 0, 0);
const WHITE: Color = Color(255, 255, 255);

pub struct Neovim {
    /// The person's own init.lua.
    init: PathBuf,
    /// Ours. defaults/share/nvim/lua/one/theme.lua reads it.
    colors: PathBuf,
}

impl Neovim {
    pub fn in_home(home: &Path, setup: &Setup) -> Self {
        let config = std::env::var_os("XDG_CONFIG_HOME")
            .filter(|folder| !folder.is_empty())
            .map_or_else(|| home.join(".config"), PathBuf::from);
        Neovim {
            init: config.join("nvim/init.lua"),
            colors: setup.state.join("nvim.lua"),
        }
    }
}

impl App for Neovim {
    fn name(&self) -> &'static str {
        "Neovim"
    }

    fn take(&self, look: &Look, system: &dyn System) -> io::Result<Took> {
        // Written in any case, so it's there for a Neovim that comes later.
        let text = colorscheme(&look.theme);
        if fs::read_to_string(&self.colors).ok().as_ref() != Some(&text) {
            write(&self.colors, &text).map_err(|error| {
                let message = format!("{}: {error}", self.colors.display());
                io::Error::new(error.kind(), message)
            })?;
        }
        if !system.has("neovim") && !on_path("nvim") {
            return Ok(Took::new("not installed"));
        }
        let loads_ours = fs::read_to_string(&self.init).is_ok_and(|init| {
            init.lines().any(|line| {
                line.contains("one/defaults/nvim/init.lua") && !line.trim().starts_with("--")
            })
        });
        Ok(if loads_ours {
            Took::new("switched, open windows too")
        } else {
            Took::new("left as it is: it doesn't load the setup that comes with `one`")
        })
    }
}

/// The file for a theme: the name of a colorscheme, or the colors for aether.nvim.
fn colorscheme(theme: &Theme) -> String {
    let start = format!(
        "-- From `one theme`, which writes this file: {}\n",
        theme.name
    );
    if let Some((_, name)) = IN_LAZYVIM.iter().find(|(ours, _)| *ours == theme.name) {
        return format!("{start}return {{ colorscheme = \"{name}\" }}\n");
    }
    let colors: String = colors(theme)
        .iter()
        .map(|(name, color)| format!("    {name} = \"{color}\",\n"))
        .collect();
    format!("{start}return {{\n  colors = {{\n{colors}  }},\n}}\n")
}

/// All colors that aether.nvim asks for, so none of its own shows through.
fn colors(theme: &Theme) -> Vec<(&'static str, Color)> {
    let (back, text) = (theme.background, theme.text);
    let color = |number: usize| readable(theme.ansi[number], theme, 3.0);
    let orange = readable(theme.ansi[1].mix(theme.ansi[3], 0.5), theme, 3.0);
    vec![
        ("bg", back),
        ("background", back),
        ("dark_bg", back.mix(BLACK, 0.15)),
        ("darker_bg", back.mix(BLACK, 0.3)),
        ("lighter_bg", back.mix(text, 0.1)),
        ("fg", text),
        ("foreground", text),
        ("dark_fg", readable(text.mix(back, 0.25), theme, 3.0)),
        ("light_fg", text.mix(WHITE, 0.2)),
        ("bright_fg", text.mix(WHITE, 0.4)),
        // Comments and line numbers
        ("muted", readable(theme.ansi[8], theme, 2.5)),
        ("cursor", theme.cursor),
        ("accent", color(4)),
        ("selection", back.mix(text, 0.2)),
        ("selection_background", theme.selection),
        ("selection_foreground", text),
        ("red", color(1)),
        ("green", color(2)),
        ("yellow", color(3)),
        ("blue", color(4)),
        ("purple", color(5)),
        ("cyan", color(6)),
        ("orange", orange),
        ("brown", readable(orange.mix(back, 0.25), theme, 3.0)),
        ("bright_red", color(9)),
        ("bright_green", color(10)),
        ("bright_yellow", color(11)),
        ("bright_blue", color(12)),
        ("bright_purple", color(13)),
        ("bright_cyan", color(14)),
    ]
}

/// The color, with as much of the text's in it as it takes to be read on the background.
fn readable(color: Color, theme: &Theme, contrast: f64) -> Color {
    (0..=10)
        .map(|tenths| color.mix(theme.text, f64::from(tenths) / 10.0))
        .find(|color| color.contrast(theme.background) >= contrast)
        .unwrap_or(theme.text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_theme_can_be_read() {
        for theme in Theme::all() {
            for (name, color) in colors(&theme) {
                let is_text = !name.contains("bg")
                    && !["background", "selection", "selection_background", "cursor"]
                        .contains(&name);
                let least = if name == "muted" { 2.5 } else { 3.0 };
                assert!(
                    !is_text || color.contrast(theme.background) >= least,
                    "{}: {name}",
                    theme.name
                );
            }
        }
    }

    #[test]
    fn the_themes_in_lazyvim_are_ours_too() {
        for (name, _) in IN_LAZYVIM {
            assert!(Theme::named(name).is_ok(), "{name}");
        }
    }
}
