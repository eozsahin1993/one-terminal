//! What every Unix has in common: running a program for a limited time, and stopping it
//! together with the programs that it started. And who may use a file.

use std::fs::{self, DirBuilder};
use std::io;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, ExitStatus};
use std::sync::atomic::{AtomicI32, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use crate::core::Access;

pub(super) const SIGHUP: i32 = 1;
pub(super) const SIGINT: i32 = 2;
pub(super) const SIGQUIT: i32 = 3;
const SIGKILL: i32 = 9;
pub(super) const SIGTERM: i32 = 15;

/// What `signal` calls ignoring one, as a job in the background does with Ctrl-C.
const IGNORED: usize = 1;

/// How long a program gets to clean up once it is asked to stop.
const GRACE: Duration = Duration::from_millis(300);

#[cfg(target_os = "macos")]
type Mode = u16;
#[cfg(not(target_os = "macos"))]
type Mode = u32;

unsafe extern "C" {
    pub(super) fn kill(pid: i32, signal: i32) -> i32;
    pub(super) fn raise(signal: i32) -> i32;
    pub(super) fn signal(signal: i32, handler: usize) -> usize;
    fn umask(mask: Mode) -> Mode;
}

/// The signal that `one` itself was stopped with, or 0.
static STOPPED_BY: AtomicI32 = AtomicI32::new(0);

extern "C" fn note(signal: i32) {
    STOPPED_BY.store(signal, Ordering::Relaxed);
}

/// See `core::System::run_within`.
///
/// The program gets a process group of its own, so that all of it can be stopped. Ctrl-C no longer
/// reaches it there, so that is passed on: `one` stops it first, and then itself.
pub fn run_within(command: &mut Command, limit: Duration) -> io::Result<Option<ExitStatus>> {
    let signals = [SIGHUP, SIGINT, SIGQUIT, SIGTERM];
    let handler = note as extern "C" fn(i32) as usize;
    // SAFETY: the handler only stores a number.
    let before = signals.map(|number| unsafe {
        let before = signal(number, handler);
        if before == IGNORED {
            signal(number, IGNORED);
        }
        before
    });
    let result = run(command, limit);
    for (number, before) in signals.into_iter().zip(before) {
        // SAFETY: puts back what was there.
        unsafe { signal(number, before) };
    }
    match STOPPED_BY.swap(0, Ordering::Relaxed) {
        0 => {}
        // SAFETY: a plain system call. By default this ends `one` here.
        number => _ = unsafe { raise(number) },
    }
    result
}

fn run(command: &mut Command, limit: Duration) -> io::Result<Option<ExitStatus>> {
    let mut child = command.process_group(0).spawn()?;
    let start = Instant::now();
    while start.elapsed() < limit && STOPPED_BY.load(Ordering::Relaxed) == 0 {
        if let Some(status) = child.try_wait()? {
            return Ok(Some(status));
        }
        thread::sleep(Duration::from_millis(2));
    }
    // First SIGTERM, on which git takes its lock files away. Then SIGKILL, for what ignores that.
    // The child is waited for only after both: until then nobody else can get the group's number.
    let group = -(child.id() as i32);
    // SAFETY: plain system calls, on a group that is ours.
    unsafe { kill(group, SIGTERM) };
    thread::sleep(GRACE);
    unsafe { kill(group, SIGKILL) };
    child.wait()?;
    Ok(None)
}

/// See `core::System::access`.
pub fn access(file: &Path) -> io::Result<Access> {
    const OTHERS_READ: u32 = 0o004;
    let about = fs::metadata(file)?;
    let mode = about.permissions().mode();
    // SAFETY: plain system calls. There is no other way to ask for it than to set it.
    let mask = unsafe {
        let mask = umask(0o077);
        umask(mask);
        mask
    };
    Ok(Access {
        private: (mask & (OTHERS_READ as Mode) == 0).then_some(mode & OTHERS_READ == 0),
        executable: mode & 0o100 != 0,
        has_twin: about.is_file() && about.nlink() > 1,
    })
}

/// See `core::System::private_folder`.
pub fn private_folder(folder: &Path) -> io::Result<()> {
    DirBuilder::new().recursive(true).mode(0o700).create(folder)
}

/// See `core::System::remove_folder`.
pub fn remove_folder(folder: &Path) -> io::Result<()> {
    fn open(folder: &Path) -> io::Result<()> {
        fs::set_permissions(folder, fs::Permissions::from_mode(0o700))?;
        for entry in fs::read_dir(folder)? {
            let entry = entry?;
            if entry.file_type()?.is_dir() {
                open(&entry.path())?;
            }
        }
        Ok(())
    }
    open(folder)?;
    fs::remove_dir_all(folder)
}

/// See `core::System::link`.
pub fn link(from: &Path, to: &Path) -> io::Result<()> {
    std::os::unix::fs::symlink(from, to)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn stops_all_of_it_after_a_chance_to_clean_up() {
        let folder = std::env::temp_dir().join(format!("one-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        // The program ends when it is asked to. The one that it started ignores that.
        let script = "
            trap 'echo >cleaned; exit' TERM
            sh -c 'trap \"\" TERM; echo $$ >pid; exec sleep 60' &
            wait";
        let mut command = Command::new("sh");
        command.args(["-c", script]).current_dir(&folder);

        let start = Instant::now();
        let ended = run_within(&mut command, Duration::from_millis(700)).unwrap();
        assert!(ended.is_none());
        assert!(start.elapsed() < Duration::from_secs(10));
        assert!(folder.join("cleaned").exists());

        let pid = fs::read_to_string(folder.join("pid")).unwrap();
        let runs = || {
            let kill = Command::new("kill").args(["-0", pid.trim()]).output();
            kill.unwrap().status.success()
        };
        while runs() {
            assert!(start.elapsed() < Duration::from_secs(10), "it still runs");
            thread::sleep(Duration::from_millis(10));
        }
        fs::remove_dir_all(&folder).unwrap();
    }
}
