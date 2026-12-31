//! The core on a second, pretend system, and nothing of any real one in its code.

mod common;

use std::env;
use std::fs;
use std::io;
use std::path::Path;
use std::process::{Command, ExitStatus};
use std::time::Duration;

use common::{Machine, write};
use one_terminal::core::{App, Fetched, Look, Sync, System, THEME, Took, Version, status, switch};

/// A system where every tool has another name, and only some are installed.
struct Pretend {
    installed: Vec<String>,
}

impl System for Pretend {
    fn has(&self, tool: &str) -> bool {
        self.installed.contains(&format!("pretend-{tool}"))
    }

    fn run_within(&self, command: &mut Command, _: Duration) -> io::Result<Option<ExitStatus>> {
        command.status().map(Some)
    }
}

#[test]
fn status_on_a_pretend_system() {
    let machine = Machine::new();
    write(&machine.setup.folder.join("theme"), "nord\n");
    write(
        &machine.setup.folder.join("tools"),
        "bat\ngit\nhtop\nwget\n",
    );
    let nothing = Pretend { installed: vec![] };
    // All that comes with `one`, and one of the person's own.
    let system = Pretend {
        installed: (machine.setup.tools(&nothing).unwrap().into_iter())
            .filter(|tool| tool != "htop")
            .map(|tool| format!("pretend-{tool}"))
            .collect(),
    };
    let status = status(&machine.setup, &system, &[]).unwrap();
    let (part, theme) = &status.choices[0];
    assert_eq!((*part, theme.now()), (&THEME, Some("nord")));
    // Heel is there, and needs gh.
    assert_eq!(status.missing_tools, ["gh", "htop"]);
    assert_eq!(status.later_tools, [""; 0], "it isn't set up yet");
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
        status(&machine.setup, &system, &[]).unwrap().sync,
        Sync::On {
            changed: vec![],
            fetched: Fetched::Yes,
            version: Version::Compared { to_get: 0 },
        }
    );
}

/// An app that only that system has.
struct PretendApp;

impl App for PretendApp {
    fn name(&self) -> &'static str {
        "pretend"
    }

    fn take(&self, look: &Look, system: &dyn System) -> io::Result<Took> {
        assert!(system.has("git"));
        Ok(Took::new(format!("text is {}", look.theme.text)))
    }
}

#[test]
fn a_theme_on_a_pretend_system() {
    let machine = Machine::new();
    let system = Pretend {
        installed: vec!["pretend-git".to_string()],
    };
    let switched = switch(&THEME, &machine.setup, &system, &[&PretendApp], "nord").unwrap();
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
            "extern \"",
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
