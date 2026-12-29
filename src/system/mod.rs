//! What differs between operating systems: installing packages and fonts, the terminal app.
//! One file per system, each with its own `core::System`.

mod ghostty;
mod mac;
mod terminal;
mod unix;

pub use ghostty::Ghostty;
pub use mac::Mac;
pub use terminal::Terminal;
