//! The core on a second, pretend system, and nothing of any real one in its code.

mod common;

use std::env;
use std::fs;
use std::io;
use std::path::Path;
use std::process::{Command, ExitStatus};
use std::time::Duration;

use common::{Machine, write};
use one_terminal::core::{App, Fetched, Sync, System, Theme, Took, Version, status, switch};

/// A system where every tool has another name, and only some are installed.
struct Pretend {
    installed: Vec<&'static str>,
}

impl System for Pretend {
    fn has(&self, tool: &str) -> bool {
        self.installed.contains(&format!("pretend-{tool}").as_str())
    }

    fn run_within(&self, command: &mut Command, _: Duration) -> io::Result<Option<ExitStatus>> {
        command.status().map(Some)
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
fn syncing_on_a_pretend_system() {
    let machine = Machine::synced();
    // The core runs git with this process's own environment: keep the real home out of it.
    // SAFETY: only Rust's own functions read the environment in these tests.
    unsafe {
        env::set_var("HOME", machine.setup.folder.parent().unwrap());
        env::set_var("GIT_CONFIG_GLOBAL", "/dev/null");
        env::set_var("GIT_CONFIG_NOSYSTEM", "1");
    }
    let system = Pretend { installed: vec![] };
    assert_eq!(
        status(&machine.setup, &system).unwrap().sync,
        Sync::On {
            changed: vec![],
            fetched: Fetched::Yes,
            version: Version::Compared {
                to_send: 0,
                to_get: 0
            },
        }
    );
}

/// An app that only that system has.
struct PretendApp;

impl App for PretendApp {
    fn name(&self) -> &'static str {
        "pretend"
    }

    fn take(&self, theme: &Theme, system: &dyn System) -> io::Result<Took> {
        assert!(system.has("git"));
        Ok(Took::new(format!("text is {}", theme.text)))
    }
}

#[test]
fn a_theme_on_a_pretend_system() {
    let machine = Machine::new();
    let system = Pretend {
        installed: vec!["pretend-git"],
    };
    let switched = switch(&machine.setup, &system, &[&PretendApp], "nord").unwrap();
    assert_eq!(
        switched.to_string(),
        "nord, on this machine only\npretend      text is #d8dee9\n"
    );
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
            "std::os",
            "target_",
            "cfg(unix",
            "cfg(windows",
            "unsafe",
            "extern",
            "libc",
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
