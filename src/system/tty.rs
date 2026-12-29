//! The terminal that a person sits at, for the menu: a screen of its own, and each key as it is
//! typed. Whatever ends `one`, the terminal is as it was before.

use std::env;
use std::ffi::c_void;
use std::fs::File;
use std::io::{self, IsTerminal, Read, Write};
use std::mem::ManuallyDrop;
use std::os::fd::FromRawFd;
use std::panic;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU8, Ordering};

use super::unix::{SIGHUP, SIGINT, SIGQUIT, SIGTERM, kill, raise, signal};
use crate::menu::{Colors, Key, Screen};

#[cfg(target_os = "macos")]
mod os {
    pub type Flags = u64;
    pub const ISIG: Flags = 0x80;
    pub const TIOCGWINSZ: u64 = 0x4008_7468;
    pub const SIGTSTP: i32 = 18;
}
#[cfg(not(target_os = "macos"))]
mod os {
    pub type Flags = u32;
    pub const ISIG: Flags = 0x1;
    pub const TIOCGWINSZ: u64 = 0x5413;
    pub const SIGTSTP: i32 = 20;
}

/// The system's `struct termios`. Only `local` is looked at. The rest is as large as it gets.
#[repr(C)]
#[derive(Clone, Copy)]
struct Termios {
    input: os::Flags,
    output: os::Flags,
    control: os::Flags,
    local: os::Flags,
    rest: [u64; 8],
}

unsafe extern "C" {
    fn tcgetattr(fd: i32, to: *mut Termios) -> i32;
    fn tcsetattr(fd: i32, when: i32, from: *const Termios) -> i32;
    fn cfmakeraw(termios: *mut Termios);
    fn tcgetpgrp(fd: i32) -> i32;
    fn tcsetpgrp(fd: i32, group: i32) -> i32;
    fn getpgrp() -> i32;
    fn ioctl(fd: i32, request: u64, ...) -> i32;
    fn select(
        count: i32,
        read: *mut [u64; 16],
        write: *mut [u64; 16],
        error: *mut [u64; 16],
        limit: *mut [i64; 2],
    ) -> i32;
    fn write(fd: i32, from: *const c_void, count: usize) -> isize;
}

const STDIN: i32 = 0;
const STDOUT: i32 = 1;

/// For `tcsetattr`.
const NOW: i32 = 0;
const AFTER_OUTPUT: i32 = 1;
/// And without what was typed until then.
const AFTER_OUTPUT_FRESH: i32 = 2;

/// Comes to a program that sets the terminal up while another one has it.
const SIGTTOU: i32 = 22;

/// What `kill` says if nobody is there.
const ESRCH: i32 = 3;

/// For `signal`.
const DEFAULT: usize = 0;
const IGNORE: usize = 1;

/// A screen of our own, no cursor, and what is too long for a row doesn't go on in the next.
const ENTER: &str = "\x1b[?1049h\x1b[?25l\x1b[?7l";
const LEAVE: &str = "\x1b[0m\x1b[?7h\x1b[?25h\x1b[?1049l";

/// How long until the size is looked at again, and how long the rest of a key may take, in
/// microseconds.
const A_MOMENT: i64 = 100_000;
const REST_OF_A_KEY: i64 = 30_000;

/// The terminal as it was.
static BEFORE: OnceLock<Termios> = OnceLock::new();

/// What has to be put back.
static CHANGED: AtomicU8 = AtomicU8::new(NOTHING);
const NOTHING: u8 = 0;
const KEYS: u8 = 1;
const KEYS_AND_SCREEN: u8 = 2;

/// Also called when a signal comes, so it may do only what is allowed then: these two calls are.
fn put_back(when: i32) {
    let changed = CHANGED.swap(NOTHING, Ordering::SeqCst);
    // SAFETY: plain system calls, on what lives as long as the program.
    unsafe {
        if changed == KEYS_AND_SCREEN {
            write(STDOUT, LEAVE.as_ptr().cast(), LEAVE.len());
        }
        if changed != NOTHING
            && let Some(before) = BEFORE.get()
        {
            tcsetattr(STDIN, when, before);
        }
    }
}

/// Some programs take the terminal for themselves, such as an interactive bash, and end without giving
/// it back. Whoever sets it up then is stopped. Not from one that is still there: that may be the
/// shell, with `one` in the background.
fn take_from_the_gone() {
    // SAFETY: plain system calls. Signal 0 does nothing but ask whether anyone is there.
    unsafe {
        let front = tcgetpgrp(STDIN);
        let gone =
            || kill(-front, 0) != 0 && io::Error::last_os_error().raw_os_error() == Some(ESRCH);
        if front > 1 && front != getpgrp() && gone() {
            signal(SIGTTOU, IGNORE);
            tcsetpgrp(STDIN, getpgrp());
            signal(SIGTTOU, DEFAULT);
        }
    }
}

extern "C" fn end(number: i32) {
    put_back(NOW);
    // SAFETY: plain system calls. The signal waits until this returns, and then ends `one`.
    unsafe {
        signal(number, DEFAULT);
        raise(number);
    }
}

pub struct Tty {
    colors: Colors,
    size: (usize, usize),
    /// Typed, and not a whole key yet or not asked for.
    typed: Vec<u8>,
    /// The screen may have something else on it.
    clear: bool,
}

impl Tty {
    /// Takes the terminal over until this is dropped. None if nobody is there, or if it can't do more
    /// than print.
    pub fn here() -> io::Result<Option<Self>> {
        let dumb = env::var_os("TERM").is_none_or(|term| term.is_empty() || term == "dumb");
        if dumb || !io::stdin().is_terminal() || !io::stdout().is_terminal() {
            return Ok(None);
        }
        let mut before = Termios {
            input: 0,
            output: 0,
            control: 0,
            local: 0,
            rest: [0; 8],
        };
        // SAFETY: it's at least as large as the system's.
        if unsafe { tcgetattr(STDIN, &mut before) } != 0 {
            return Err(io::Error::last_os_error());
        }
        BEFORE.get_or_init(|| before);
        for number in [SIGHUP, SIGINT, SIGQUIT, SIGTERM] {
            // SAFETY: the handler does only what is allowed in one.
            unsafe { signal(number, end as extern "C" fn(i32) as usize) };
        }
        let hook = panic::take_hook();
        panic::set_hook(Box::new(move |info| {
            put_back(NOW);
            hook(info);
        }));
        let mut tty = Tty {
            colors: colors(|name| env::var(name).unwrap_or_default()),
            size: (0, 0),
            typed: Vec::new(),
            clear: true,
        };
        tty.take()?;
        Ok(Some(tty))
    }

    /// Each key as it's typed, and not shown. Ctrl-C still ends `one`, and Ctrl-Z does nothing.
    fn take_keys(&self, when: i32) -> io::Result<()> {
        take_from_the_gone();
        let mut raw = *BEFORE.get().expect("`here` did that");
        // SAFETY: plain system calls, on a copy of what the system gave us.
        unsafe {
            cfmakeraw(&mut raw);
            raw.local |= os::ISIG;
            signal(os::SIGTSTP, IGNORE);
        }
        // SAFETY: as above.
        while unsafe { tcsetattr(STDIN, when, &raw) } != 0 {
            let error = io::Error::last_os_error();
            // It was stopped here, in the background, and goes on now.
            if error.kind() != io::ErrorKind::Interrupted {
                return Err(error);
            }
        }
        Ok(())
    }

    /// Waits this long for more to be typed. False if nothing was. An error once the terminal is gone.
    fn wait(&mut self, limit: i64) -> io::Result<bool> {
        let mut stdin = [0; 16];
        stdin[0] = 1;
        let (none, mut limit) = (std::ptr::null_mut(), [0, limit]);
        // Not `poll`: on a Mac, that can't wait for /dev/tty.
        // SAFETY: a set with only the first one in it, and as large as the system's.
        let ready = unsafe { select(STDIN + 1, &mut stdin, none, none, &mut limit) };
        if ready < 1 {
            // Or else a signal came, such as for another size of the window.
            return Ok(false);
        }
        // SAFETY: it's open as long as the program runs, and this doesn't close it.
        let mut stdin = ManuallyDrop::new(unsafe { File::from_raw_fd(STDIN) });
        // Not through std's own: what that reads ahead, a later question would take for its answer.
        let mut some = [0; 256];
        match stdin.read(&mut some)? {
            0 => Err(io::ErrorKind::UnexpectedEof.into()),
            count => {
                self.typed.extend_from_slice(&some[..count]);
                Ok(true)
            }
        }
    }

    fn print(&self, text: &str) -> io::Result<()> {
        let mut stdout = io::stdout().lock();
        stdout.write_all(text.as_bytes())?;
        stdout.flush()
    }
}

impl Drop for Tty {
    fn drop(&mut self) {
        put_back(AFTER_OUTPUT);
    }
}

impl Screen for Tty {
    fn size(&self) -> (usize, usize) {
        let mut size = [0u16; 4];
        // SAFETY: the system fills in four numbers.
        let done = unsafe { ioctl(STDOUT, os::TIOCGWINSZ, &mut size) };
        match size {
            [rows, columns, ..] if done == 0 && rows > 0 && columns > 0 => {
                (columns.into(), rows.into())
            }
            _ => (80, 24),
        }
    }

    fn colors(&self) -> Colors {
        self.colors
    }

    fn draw(&mut self, rows: &[String]) -> io::Result<()> {
        let mut text = String::from("\x1b[0m");
        let size = self.size();
        if self.clear || size != self.size {
            text += "\x1b[2J";
        }
        (self.clear, self.size) = (false, size);
        for (at, row) in rows.iter().enumerate() {
            // What was there goes first: after a full row, that would take its last letter.
            text += &format!("\x1b[{};1H\x1b[0m\x1b[K{row}", at + 1);
        }
        text += "\x1b[0m\x1b[J";
        self.print(&text)
    }

    fn key(&mut self) -> io::Result<Key> {
        loop {
            if let Some((key, length)) = read_key(&self.typed, false) {
                self.typed.drain(..length);
                return Ok(key);
            }
            let limit = if self.typed.is_empty() {
                A_MOMENT
            } else {
                REST_OF_A_KEY
            };
            if self.wait(limit)? {
                continue;
            }
            if let Some((key, length)) = read_key(&self.typed, true) {
                self.typed.drain(..length);
                return Ok(key);
            }
            if self.size() != self.size {
                return Ok(Key::Resized);
            }
        }
    }

    fn take(&mut self) -> io::Result<()> {
        CHANGED.store(KEYS_AND_SCREEN, Ordering::SeqCst);
        self.clear = true;
        self.take_keys(AFTER_OUTPUT)?;
        self.print(ENTER)
    }

    fn give_back(&mut self) -> io::Result<()> {
        put_back(AFTER_OUTPUT);
        // SAFETY: a plain system call. What runs now can be stopped for a while, as always.
        unsafe { signal(os::SIGTSTP, DEFAULT) };
        Ok(())
    }

    fn pause(&mut self, text: &str) -> io::Result<()> {
        CHANGED.store(KEYS, Ordering::SeqCst);
        // Not a key from before this text is there, and each one from then on.
        self.typed.clear();
        self.take_keys(AFTER_OUTPUT_FRESH)?;
        // By now, a new line alone doesn't go back to the start of it.
        self.print(&text.replace('\n', "\r\n"))?;
        let key = self.key_or_size();
        put_back(AFTER_OUTPUT);
        self.print("\n")?;
        key
    }
}

impl Tty {
    /// Until a key is typed, whatever the window does.
    fn key_or_size(&mut self) -> io::Result<()> {
        while self.key()? == Key::Resized {
            self.size = self.size();
        }
        Ok(())
    }
}

/// How many colors it shows, by what it says of itself.
fn colors(variable: impl Fn(&str) -> String) -> Colors {
    let (color, term) = (variable("COLORTERM"), variable("TERM"));
    // Over SSH, COLORTERM stays behind.
    let all = ["direct", "ghostty", "kitty", "alacritty"];
    if ["truecolor", "24bit"].contains(&color.as_str())
        || all.iter().any(|name| term.contains(name))
    {
        Colors::All
    } else if term.contains("256color") {
        Colors::Many
    } else {
        Colors::Sixteen
    }
}

/// The first key in what was typed, and its length. None if there is more to come, unless that is all.
fn read_key(typed: &[u8], is_all: bool) -> Option<(Key, usize)> {
    let first = *typed.first()?;
    let key = match first {
        b'\r' | b'\n' => Key::Enter,
        0x7f | 0x08 => Key::Backspace,
        // Ctrl-N and Ctrl-P, as in many lists.
        0x0e => Key::Down,
        0x10 => Key::Up,
        0x1b => return read_escape(typed, is_all),
        b' '..=b'~' => Key::Letter(first.into()),
        _ => Key::Other,
    };
    Some((key, 1))
}

/// Esc itself, or a key that starts with it, such as `\x1b[A` or `\x1bOA`.
fn read_escape(typed: &[u8], is_all: bool) -> Option<(Key, usize)> {
    match typed.get(1) {
        None => return is_all.then_some((Key::Esc, 1)),
        Some(b'[' | b'O') => {}
        Some(_) => return Some((Key::Esc, 1)),
    }
    let Some(end) = typed[2..]
        .iter()
        .position(|byte| (b'@'..=b'~').contains(byte))
    else {
        return is_all.then_some((Key::Other, typed.len()));
    };
    let (number, end) = (&typed[2..2 + end], 2 + end);
    let key = match (typed[end], number) {
        (b'A', _) => Key::Up,
        (b'B', _) => Key::Down,
        (b'C', _) => Key::Right,
        (b'D', _) => Key::Left,
        (b'H', _) | (b'~', b"1" | b"7") => Key::Home,
        (b'F', _) | (b'~', b"4" | b"8") => Key::End,
        (b'~', b"5") => Key::PageUp,
        (b'~', b"6") => Key::PageDown,
        _ => Key::Other,
    };
    Some((key, end + 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_as_terminals_send_them() {
        let all = |mut typed: &[u8]| {
            let mut keys = Vec::new();
            while let Some((key, length)) = read_key(typed, true) {
                keys.push(key);
                typed = &typed[length..];
            }
            keys
        };
        assert_eq!(
            all(b"\x1b[A\x1bOB\x1b[1;5C"),
            [Key::Up, Key::Down, Key::Right]
        );
        assert_eq!(
            all(b"\x1b[5~\x1b[6~\x1b[H\x1b[4~"),
            [Key::PageUp, Key::PageDown, Key::Home, Key::End]
        );
        assert_eq!(
            all(b"j\r\x7f\x1b"),
            [Key::Letter('j'), Key::Enter, Key::Backspace, Key::Esc]
        );
        // Alt-q, and what no list has a use for.
        assert_eq!(all(b"\x1bq"), [Key::Esc, Key::Letter('q')]);
        assert_eq!(all(b"\x1b[15~\t"), [Key::Other, Key::Other]);
        // Half a key may come first, as over a slow line.
        for half in [&b"\x1b"[..], b"\x1b[", b"\x1b[5"] {
            assert_eq!(read_key(half, false), None);
        }
    }

    #[test]
    fn colors_that_a_terminal_says_it_has() {
        let of = |color: &str, term: &str| {
            colors(|name| if name == "TERM" { term } else { color }.to_string())
        };
        assert_eq!(of("truecolor", "xterm-256color"), Colors::All);
        assert_eq!(of("", "xterm-ghostty"), Colors::All);
        assert_eq!(of("", "xterm-256color"), Colors::Many);
        assert_eq!(of("", "xterm"), Colors::Sixteen);
    }
}
