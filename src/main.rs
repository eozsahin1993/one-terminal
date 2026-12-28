use std::env;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use one_terminal::apps::{Claude, Herdr, Neovim};
use one_terminal::core::{App, Setup, list, status, switch, themes_json};
use one_terminal::system::{Mac, Terminal};

const HELP: &str = "\
one status          is this machine the same as the others?
one theme           lists the themes
one theme <theme>   switches to it, on this machine only
one theme shared    goes back to the theme of all your machines
one status --json   the same as one status, for scripts and agents
one theme --json    the same as one theme, for scripts and agents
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
        ["status", "--json"] => print(&status(&setup()?, &Mac::here())?.to_json())?,
        ["theme"] => print(&list(&setup()?)?)?,
        ["theme", "--json"] => print(&themes_json(&setup()?)?)?,
        ["theme", name] => return switch_theme(name),

        [] | ["help" | "-h" | "--help"] => print(HELP)?,
        ["-V" | "--version"] => print(concat!("one ", env!("CARGO_PKG_VERSION"), "\n"))?,
        _ => {
            eprintln!("one: no command \"{}\". See: one help", args.join(" "));
            return Ok(ExitCode::from(2));
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn switch_theme(name: &str) -> io::Result<ExitCode> {
    let (home, setup) = (home()?, setup()?);
    let terminal = Terminal::here(&setup);
    let (herdr, claude) = (Herdr::in_home(&home), Claude::in_home(&home));
    let neovim = Neovim::in_home(&home, &setup);
    let apps: [&dyn App; 4] = [&herdr, &terminal, &neovim, &claude];
    let switched = switch(&setup, &Mac::here(), &apps, name)?;
    print(&switched.to_string())?;
    Ok(if switched.all_well() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

fn print(text: &str) -> io::Result<()> {
    io::stdout().write_all(text.as_bytes())
}

fn setup() -> io::Result<Setup> {
    Ok(Setup::in_home(&home()?))
}

fn home() -> io::Result<PathBuf> {
    env::var_os("HOME")
        .filter(|home| !home.is_empty())
        .map(PathBuf::from)
        .ok_or_else(|| io::Error::other("HOME isn't set"))
}
