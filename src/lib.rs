//! `one` in three layers. `core` knows nothing of the other two; `main.rs` puts them together.
//! `menu` is another way to use the core than the commands, and knows only that.

pub mod apps;
pub mod core;
pub mod menu;
pub mod system;
