//! Claude Code: the background of the person's own messages, through Heel.
//!
//! Heel reads herdr's config and writes Claude Code's theme file from it. That file is
//! Heel's, so `one` only says what will come of it.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::core::defaults::co_herdrs;
use crate::core::{App, Look, System, Took};

pub struct Claude {
    /// One is there once some session has had `Message color: theme`. The second is from up to
    /// version 0.3, when it was co-herdr.
    heels_files: [PathBuf; 2],
    home: PathBuf,
}

impl Claude {
    pub fn in_home(home: &Path) -> Self {
        Claude {
            heels_files: ["heel", "co-herdr"]
                .map(|name| home.join(format!(".claude/themes/{name}-theme.json"))),
            home: home.to_path_buf(),
        }
    }
}

impl App for Claude {
    fn name(&self) -> &'static str {
        "Claude Code"
    }

    fn take(&self, _: &Look, system: &dyn System) -> io::Result<Took> {
        let is_set = || {
            let settings = self.home.join(co_herdrs(&self.home));
            let settings = fs::read_to_string(settings).unwrap_or_default();
            settings
                .lines()
                .any(|line| line.trim() == "- Message color: theme")
        };
        Ok(if !system.has("heel") {
            Took::new("left as it is: its colors come through Heel, which isn't installed")
        } else if self.heels_files.iter().any(|file| file.exists()) {
            Took::new("your messages follow herdr, through Heel")
                .note("Open chats too, within a minute, while Heel's report is open.")
        } else if is_set() {
            Took::new("your messages follow herdr, in the next session of Heel")
        } else {
            Took::new("left as it is: Heel isn't set to color your messages")
                .note("To have that, set Heel's Message color to: theme")
        })
    }
}
