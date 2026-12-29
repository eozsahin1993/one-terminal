use std::env;
use std::io::{self, BufRead, IsTerminal, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use one_terminal::apps::{Claude, Herdr, Neovim};
use one_terminal::core::{
    App, Person, Setup, Status, Syncing, Yes, first_version, list, status, switch, themes_json,
};
use one_terminal::system::{Ghostty, Mac, Terminal};

const HELP: &str = "\
one init            sets this machine up: tools, settings and theme. It shows it first, and asks
one init <repo>     the same, with your setup from your private git repo. Your GitHub name will do
one init --ssh <name>  the same, over SSH
one status          is this machine the same as the others?
one diff            what was changed on this machine
one push            shows that, asks, and sends it to your other machines
one pull            gets what is new from them. It asks first
one back            undoes the last change, on this machine only
one add <file>      has a file of yours go with the setup
one push --show     only shows it, with a code for exactly that. For agents
one push --yes <code>  sends it, if it is still the same
one pull --show     only shows what one pull would change here, with a code
one pull --yes <code>  does it, if it is still the same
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
    find_new_tools();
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

/// What was installed a moment ago may not be on this shell's PATH yet.
fn find_new_tools() {
    let path = home().and_then(|home| Mac::here().path_with_new_tools(&home));
    if let Ok(path) = path {
        // SAFETY: nothing else runs yet that could read the environment.
        unsafe { env::set_var("PATH", path) };
    }
}

fn run(args: &[&str]) -> io::Result<ExitCode> {
    match args {
        ["status"] => print(&state()?.to_string())?,
        ["status", "--json"] => print(&state()?.to_json())?,
        ["diff"] => sync(|syncing| syncing.diff(&mut Typing))?,
        ["push"] => sync(|syncing| syncing.push(&mut Typing, Yes::Ask))?,
        ["push", "--show"] => sync(|syncing| syncing.push(&mut Typing, Yes::Show))?,
        ["push", "--yes", code] => sync(|syncing| syncing.push(&mut Typing, Yes::Code(code)))?,
        ["pull"] => sync(|syncing| syncing.pull(&mut Typing, Yes::Ask))?,
        ["pull", "--show"] => sync(|syncing| syncing.pull(&mut Typing, Yes::Show))?,
        ["pull", "--yes", code] => sync(|syncing| syncing.pull(&mut Typing, Yes::Code(code)))?,
        ["back"] => sync(|syncing| syncing.back(&mut Typing))?,
        ["init"] => sync(|syncing| syncing.init(&mut Typing, None, false))?,
        ["init", "--ssh", name] | ["init", name, "--ssh"] => {
            sync(|syncing| syncing.init(&mut Typing, Some(name), true))?
        }
        ["init", place] if !place.starts_with('-') => {
            sync(|syncing| syncing.init(&mut Typing, Some(place), false))?
        }
        ["add", file] => sync(|syncing| syncing.add(&mut Typing, file))?,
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
    let setup = setup()?;
    first_version::check_done(&setup)?;
    let switched = with_apps(&setup, |apps| switch(&setup, &Mac::here(), apps, name))?;
    print(&switched.to_string())?;
    Ok(if switched.all_well() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

fn state() -> io::Result<Status> {
    let setup = setup()?;
    with_apps(&setup, |apps| status(&setup, &Mac::here(), apps))
}

fn sync(run: impl FnOnce(&Syncing) -> io::Result<()>) -> io::Result<()> {
    let (setup, system) = (setup()?, Mac::here());
    with_apps(&setup, |apps| {
        run(&Syncing {
            setup: &setup,
            system: &system,
            apps,
        })
    })
}

/// Everything that takes a theme.
fn with_apps<T>(setup: &Setup, run: impl FnOnce(&[&dyn App]) -> T) -> T {
    let terminal = Terminal::here(setup);
    let (herdr, claude) = (Herdr::in_home(&setup.home), Claude::in_home(&setup.home));
    let neovim = Neovim::in_home(&setup.home, setup);
    let ghostty = Ghostty::here(setup);
    run(&[&herdr, &terminal, &ghostty, &neovim, &claude])
}

/// The person at the terminal.
struct Typing;

impl Person for Typing {
    fn say(&mut self, text: &str) -> io::Result<()> {
        print(text)
    }

    fn is_there(&self) -> bool {
        io::stdin().is_terminal()
    }

    fn ask(&mut self, question: &str) -> io::Result<bool> {
        // A yes from a script would be to something that nobody has read.
        if !self.is_there() {
            return Err(io::Error::other(format!(
                "nobody is here to answer, so nothing was changed: {question}\n\
                 Run it in a terminal. Agents: --show, for one push and one pull"
            )));
        }
        loop {
            print(&format!("{question} [y/n] "))?;
            io::stdout().flush()?;
            let mut answer = String::new();
            if io::stdin().lock().read_line(&mut answer)? == 0 {
                return Err(io::Error::other("no answer, so nothing more was done"));
            }
            match answer.trim().to_lowercase().as_str() {
                "y" | "yes" => return Ok(true),
                "n" | "no" => return Ok(false),
                _ => {}
            }
        }
    }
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
