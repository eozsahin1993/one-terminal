//! The core on a second, pretend system, and nothing of any real one in its code.

mod common;

use std::fs;
use std::path::Path;

use common::{Machine, write};
use one_terminal::core::{Sync, System, status};

/// A system where every tool has another name, and only some are installed.
struct Pretend {
    installed: Vec<&'static str>,
}

impl System for Pretend {
    fn has(&self, tool: &str) -> bool {
        self.installed.contains(&format!("pretend-{tool}").as_str())
    }
}

#[test]
fn status_on_a_pretend_system() {
    let machine = Machine::new();
    write(&machine.setup.folder.join("theme"), "nord\n");
    write(&machine.setup.folder.join("tools"), "bat\ngit\nfd\n");
    let system = Pretend {
        installed: vec![
            "pretend-git",
            "pretend-gh",
            "pretend-herdr",
            "pretend-starship",
            "pretend-eza",
            "pretend-zoxide",
            "pretend-fzf",
            "pretend-jetbrains-mono-nerd-font",
            "pretend-bat",
        ],
    };
    let status = status(&machine.setup, &system).unwrap();
    assert_eq!(status.shared_theme.as_deref(), Some("nord"));
    assert_eq!(status.missing_tools, ["fd"]);
    assert_eq!(status.sync, Sync::Off);
}

#[test]
fn the_core_names_no_system_and_no_app_layer() {
    let core = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/core");
    let mut files = 0;
    for file in fs::read_dir(core).unwrap() {
        let file = file.unwrap().path();
        let code = fs::read_to_string(&file).unwrap().to_lowercase();
        for word in [
            "crate::system",
            "crate::apps",
            "target_os",
            "homebrew",
            "macos",
            "osascript",
        ] {
            assert!(!code.contains(word), "{word} in {}", file.display());
        }
        files += 1;
    }
    assert!(files > 0);
}
