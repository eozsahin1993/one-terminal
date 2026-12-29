//! What differs between operating systems: installing packages and fonts, the terminal app, and how a
//! program gets the keys that are typed.
//! One file per system, each with its own `core::System`.

mod ghostty;
mod mac;
mod terminal;
mod tty;
mod unix;

pub use ghostty::Ghostty;
pub use mac::Mac;
pub use terminal::Terminal;
pub use tty::Tty;
