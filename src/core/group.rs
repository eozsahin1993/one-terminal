//! Runs a program for a limited time, and stops it together with the programs that it started.

use std::io;
use std::os::unix::process::CommandExt;
use std::process::Command;
use std::sync::atomic::{AtomicI32, Ordering};
use std::thread;
use std::time::{Duration, Instant};

// The same numbers on every Unix.
const SIGHUP: i32 = 1;
const SIGINT: i32 = 2;
const SIGKILL: i32 = 9;
const SIGTERM: i32 = 15;

/// What `signal` calls ignoring one, as a job in the background does with Ctrl-C.
const IGNORED: usize = 1;

/// How long a program may take to clean up once it is asked to stop.
const GRACE: Duration = Duration::from_secs(1);

unsafe extern "C" {
    fn kill(pid: i32, signal: i32) -> i32;
    fn raise(signal: i32) -> i32;
    fn signal(signal: i32, handler: usize) -> usize;
}

/// The signal that `one` itself was stopped with, or 0.
static STOPPED_BY: AtomicI32 = AtomicI32::new(0);

extern "C" fn note(signal: i32) {
    STOPPED_BY.store(signal, Ordering::Relaxed);
}

/// Did it end well, and in time?
///
/// It gets a process group of its own, so that all of it can be stopped. Ctrl-C no longer reaches
/// it there, so that is passed on: `one` stops it first, and then itself.
pub fn run_within(command: &mut Command, patience: Duration) -> io::Result<bool> {
    let signals = [SIGHUP, SIGINT, SIGTERM];
    let handler = note as extern "C" fn(i32) as usize;
    // SAFETY: the handler only stores a number.
    let before = signals.map(|number| unsafe {
        let before = signal(number, handler);
        if before == IGNORED {
            signal(number, IGNORED);
        }
        before
    });
    let result = run(command, patience);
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

fn run(command: &mut Command, patience: Duration) -> io::Result<bool> {
    let mut child = command
        .process_group(0)
        .spawn()
        .map_err(|error| io::Error::new(error.kind(), format!("can't run git: {error}")))?;
    let group = -(child.id() as i32);
    let start = Instant::now();
    let mut asked: Option<Instant> = None;
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(status.success() && asked.is_none());
        }
        match asked {
            None if start.elapsed() > patience || STOPPED_BY.load(Ordering::Relaxed) != 0 => {
                // Not SIGKILL: git takes its lock files away when it is asked to stop.
                // SAFETY: the group is still ours, as its first process wasn't waited for yet.
                unsafe { kill(group, SIGTERM) };
                asked = Some(Instant::now());
            }
            Some(asked) if asked.elapsed() > GRACE => {
                // SAFETY: as above.
                unsafe { kill(group, SIGKILL) };
                child.wait()?;
                return Ok(false);
            }
            _ => {}
        }
        thread::sleep(Duration::from_millis(2));
    }
}
