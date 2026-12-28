use std::env;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use one_terminal::core::{Setup, status};
use one_terminal::system::Mac;

const HELP: &str = "\
one status          is this machine the same as the others?
one --version       which version of one this is
";

fn main() -> ExitCode {
    let args: Vec<String> = env::args_os()
        .skip(1)
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match run(&args) {
        Ok(code) => code,
        // `one status | head -1` closes the pipe early, which is fine.
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("one: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: &[&str]) -> io::Result<ExitCode> {
    match args {
        ["status"] => print(&status(&setup()?, &Mac::here())?.to_string())?,

        [] | ["help" | "-h" | "--help"] => print(HELP)?,
        ["-V" | "--version"] => print(concat!("one ", env!("CARGO_PKG_VERSION"), "\n"))?,
        _ => {
            eprintln!("one: no command \"{}\". See: one help", args.join(" "));
            return Ok(ExitCode::from(2));
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn print(text: &str) -> io::Result<()> {
    io::stdout().write_all(text.as_bytes())
}

fn setup() -> io::Result<Setup> {
    match env::var_os("HOME").filter(|home| !home.is_empty()) {
        Some(home) => Ok(Setup::in_home(&PathBuf::from(home))),
        None => Err(io::Error::other("HOME isn't set")),
    }
}
