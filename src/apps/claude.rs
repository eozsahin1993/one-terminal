//! Claude Code: the background of the person's own messages, through co-herdr.
//!
//! co-herdr reads herdr's config and writes Claude Code's theme file from it. That file is
//! co-herdr's, so `one` only says what will come of it.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::on_path;
use crate::core::defaults::co_herdrs;
use crate::core::{App, System, Theme, Took};

pub struct Claude {
    /// It is there once some session has had `Message color: theme`.
    co_herdrs_file: PathBuf,
    home: PathBuf,
}

impl Claude {
    pub fn in_home(home: &Path) -> Self {
        Claude {
            co_herdrs_file: home.join(".claude/themes/co-herdr-theme.json"),
            home: home.to_path_buf(),
        }
    }
}

impl App for Claude {
    fn name(&self) -> &'static str {
        "Claude Code"
    }

    fn take(&self, _: &Theme, _: &dyn System) -> io::Result<Took> {
        let is_set = || {
            let settings = self.home.join(co_herdrs(&self.home));
            let settings = fs::read_to_string(settings).unwrap_or_default();
            settings
                .lines()
                .any(|line| line.trim() == "- Message color: theme")
        };
        Ok(if !on_path("coh") {
            Took::new("left as it is: its colors come through co-herdr, which isn't installed")
        } else if self.co_herdrs_file.exists() {
            Took::new("your messages follow herdr, through co-herdr")
                .note("Open chats too, within a minute, while co-herdr's report is open.")
        } else if is_set() {
            Took::new("your messages follow herdr, in the next session of co-herdr")
        } else {
            Took::new("left as it is: co-herdr isn't set to color your messages")
                .note("To have that, set co-herdr's Message color to: theme")
        })
    }
}
