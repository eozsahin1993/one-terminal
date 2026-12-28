//! How each app takes a theme: one file per app, each with its own `core::App`.
//! The terminal app isn't here: that is another one on each system, so it's in `system`.

mod claude;
mod herdr;

use std::env;

pub use claude::Claude;
pub use herdr::Herdr;

/// Is there such a program to run?
fn on_path(program: &str) -> bool {
    env::var_os("PATH")
        .is_some_and(|path| env::split_paths(&path).any(|folder| folder.join(program).is_file()))
}
