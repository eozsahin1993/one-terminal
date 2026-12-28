//! What differs between operating systems: installing packages and fonts, the terminal app.
//! One file per system, each with its own `core::System`.

mod mac;

pub use mac::Mac;
