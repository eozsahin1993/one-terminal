//! How each app takes a theme: one file per app, each with its own `core::App`.
//! The terminal app isn't here: that is another one on each system, so it's in `system`.

mod claude;
mod helix;
mod herdr;
mod neovim;
mod vim;

use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub use claude::Claude;
pub use helix::Helix;
pub use herdr::Herdr;
pub use neovim::Neovim;
pub use vim::Vim;

/// Is there such a program to run?
pub(crate) fn on_path(program: &str) -> bool {
    env::var_os("PATH")
        .is_some_and(|path| env::split_paths(&path).any(|folder| folder.join(program).is_file()))
}

/// Writes a file of ours, if there is something new in it.
fn write_new(file: &Path, text: &str) -> io::Result<()> {
    if fs::read_to_string(file).is_ok_and(|before| before == text) {
        return Ok(());
    }
    write(file, text)
        .map_err(|error| io::Error::new(error.kind(), format!("{}: {error}", file.display())))
}

/// Writes a file in one go: a stop halfway leaves the old one. A link stays a link.
pub(crate) fn write(file: &Path, text: &str) -> io::Result<()> {
    let real = match file.canonicalize() {
        Ok(real) => real,
        Err(_) => {
            fs::create_dir_all(file.parent().unwrap_or(Path::new("")))?;
            file.to_path_buf()
        }
    };
    let mut new = real.as_os_str().to_owned();
    new.push(format!(".one-{}", std::process::id()));
    let new = PathBuf::from(new);
    let write = || {
        fs::write(&new, text)?;
        if let Ok(before) = real.metadata() {
            fs::set_permissions(&new, before.permissions())?;
        }
        fs::rename(&new, &real)
    };
    write().inspect_err(|_| _ = fs::remove_file(&new))
}
