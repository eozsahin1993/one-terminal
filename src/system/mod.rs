//! What differs between operating systems: installing packages and fonts, the terminal app.
//! One file per system, each with its own `core::System`.

mod mac;
mod unix;

pub use mac::Mac;
