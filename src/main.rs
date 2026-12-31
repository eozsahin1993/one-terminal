use std::env;
use std::io::{self, BufRead, IsTerminal, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use one_terminal::apps::{Claude, Helix, Herdr, Neovim, Vim};
use one_terminal::core::{
    Answer, App, EDITOR, FONT, PROMPT, Part, Person, SIZE, Setup, Status, Syncing, TERMINAL, THEME,
    Whom, Yes, editors, list_prompts, parts_json, prompts_json, status,
};
use one_terminal::menu;
use one_terminal::system::{Ghostty, Mac, Terminal, Tty};

const HELP: &str = "\
one                 opens a menu: your theme, font, prompt and so on, each to look at and to switch
one init            sets this machine up: tools, settings and theme. It shows it first, and asks
one init <repo>     the same, with your setup from your private git repo. Your GitHub name will do
one init --ssh <name>  the same, over SSH
one status          is this machine the same as the others?
one diff            what was changed on this machine
one push            shows that, asks, and sends it to your other machines
one pull            gets what is new from them. It asks first
one back            undoes the last change, on this machine only
one add <file>      has a file or a folder of yours go with the setup
one add <file> --only here  the same, but no other machine gets it
one add <file> --only <machines>  only for these, by the names in one files
one add <file> --everywhere  for all machines again
one remove <file>   has it go with the setup no more. It stays where it is, on all machines
one files           what is in your setup, and which machines have it
one push --show     only shows it, with a code for exactly that. For agents
one push --yes <code>  sends it, if it is still the same
one pull --show     only shows what one pull would change here, with a code
one pull --yes <code>  does it, if it is still the same
one theme           lists the themes
one theme <theme>   switches to it, on this machine only
one theme shared    goes back to the theme of all your machines
one font            lists the fonts
one font <font>     switches to it, on this machine only. Installs it first if it isn't here
one font size <number>  how large the letters are, on this machine only
one font shared     goes back to the font of all your machines. Also: one font size shared
one prompt          lists the looks of the prompt
one prompt <prompt>  switches to it, on this machine only
one prompt shared   goes back to the prompt of all your machines
one editor          lists the editors: LazyVim, plain Neovim, Vim and others
one editor <editor>  switches to it, on this machine only. Installs it first if it isn't here
one editor shared   goes back to the editor of all your machines
one terminal        lists the apps that your windows can be in: Apple's Terminal or Ghostty
one terminal <terminal>  switches to it, on this machine only. Installs it first if it isn't here
one terminal shared  goes back to the one of all your machines
one tools           gets the tools that else come when you first type their name. It asks first
one tools <tool>    only this one. one status names those that aren't here yet
one status --json   the same as one status, for scripts and agents
one theme --json    the same as one theme, for scripts and agents
one font --json     the same as one font, with the size
one prompt --json   the same as one prompt, for scripts and agents
one editor --json   the same as one editor
one terminal --json  the same as one terminal, for scripts and agents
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
        ["add", rest @ ..] if let Some((files, whom)) = to_add(rest) => {
            for file in files {
                sync(|syncing| syncing.add(&mut Typing, file, whom))?;
            }
        }
        ["remove", files @ ..] if are_files(files) => {
            for file in files {
                sync(|syncing| syncing.remove(&mut Typing, file))?;
            }
        }
        ["files"] => sync(|syncing| syncing.files(&mut Typing))?,
        ["theme"] => print(&THEME.list(&setup()?)?)?,
        ["theme", "--json"] => print(&parts_json(&[&THEME], &setup()?)?)?,
        ["theme", name] => return swap(&THEME, name),
        ["font"] => {
            let setup = setup()?;
            print(&format!(
                "{}size: {}\n",
                FONT.list(&setup)?,
                SIZE.now(&setup)?
            ))?;
        }
        ["font", "--json"] => print(&parts_json(&[&FONT, &SIZE], &setup()?)?)?,
        ["font", "size"] => print(&SIZE.list(&setup()?)?)?,
        ["font", "size", number] => return swap(&SIZE, number),
        ["font", name] => return swap(&FONT, name),
        ["prompt"] => print(&list_prompts(&setup()?)?)?,
        ["prompt", "--json"] => print(&prompts_json(&setup()?)?)?,
        ["prompt", name] => return swap(&PROMPT, name),
        ["editor"] => print(&editors(&setup()?)?)?,
        ["editor", "--json"] => print(&parts_json(&[&EDITOR], &setup()?)?)?,
        ["editor", name] => return swap(&EDITOR, name),
        ["terminal"] => print(&TERMINAL.list(&setup()?)?)?,
        ["terminal", "--json"] => print(&parts_json(&[&TERMINAL], &setup()?)?)?,
        ["terminal", name] => return swap(&TERMINAL, name),

        ["tools"] => return tools(None),
        ["tools", name] if !name.starts_with('-') => return tools(Some(name)),

        [] => open_menu()?,
        ["help" | "-h" | "--help"] => print(HELP)?,
        ["-V" | "--version"] => print(concat!("one ", env!("CARGO_PKG_VERSION"), "\n"))?,
        _ => {
            eprintln!("one: no command \"{}\". See: one help", args.join(" "));
            return Ok(ExitCode::from(2));
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn are_files(args: &[&str]) -> bool {
    !args.is_empty() && !args.iter().any(|arg| arg.starts_with("--"))
}

/// The files after `one add`, and for which machines they are. None if it isn't said right.
fn to_add<'a>(args: &[&'a str]) -> Option<(Vec<&'a str>, Whom<'a>)> {
    let mut files = args.to_vec();
    let mut whom = Whom::Unsaid;
    if let Some(at) = files.iter().position(|arg| arg.starts_with("--")) {
        whom = match files.remove(at) {
            "--everywhere" => Whom::Everyone,
            "--only" if at < files.len() => match files.remove(at) {
                "here" => Whom::Here,
                names => Whom::Only(names),
            },
            _ => return None,
        };
    }
    are_files(&files).then_some((files, whom))
}

/// Does it for this machine, and says what came of it in each app.
fn swap(part: &Part, name: &str) -> io::Result<ExitCode> {
    let switched = sync(|syncing| syncing.swap(part, &mut Typing, name))?;
    print(&switched.to_string())?;
    Ok(if switched.all_well() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

/// The shell goes by the code: it runs the tool after that.
fn tools(name: Option<&str>) -> io::Result<ExitCode> {
    let are_here = sync(|syncing| syncing.get_tools(&mut Typing, name))?;
    Ok(if are_here {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

fn state() -> io::Result<Status> {
    sync(|syncing| status(syncing.setup, syncing.system, syncing.apps))
}

/// The menu, if someone sits at a terminal that can show it. Or else the help.
fn open_menu() -> io::Result<()> {
    match Tty::here()? {
        Some(mut tty) => sync(|syncing| menu::open(syncing, &mut tty, &mut Typing)),
        None => print(HELP),
    }
}

fn sync<T>(run: impl FnOnce(&Syncing) -> io::Result<T>) -> io::Result<T> {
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
    let (vim, helix) = (Vim::here(setup), Helix::here(setup));
    run(&[&herdr, &terminal, &ghostty, &neovim, &vim, &helix, &claude])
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
        Ok(self.answer(question, "y/n")? == Answer::Yes)
    }

    fn ask_or(&mut self, question: &str) -> io::Result<Answer> {
        self.answer(question, "y/n/a")
    }
}

impl Typing {
    fn answer(&self, question: &str, answers: &str) -> io::Result<Answer> {
        // A yes from a script would be to something that nobody has read.
        if !self.is_there() {
            return Err(io::Error::other(format!(
                "nobody is here to answer, so nothing was changed: {question}\n\
                 Run it in a terminal. Agents: --show, for one push and one pull"
            )));
        }
        loop {
            print(&format!("{question} [{answers}] "))?;
            io::stdout().flush()?;
            let mut answer = String::new();
            if io::stdin().lock().read_line(&mut answer)? == 0 {
                return Err(io::Error::other("no answer, so nothing more was done"));
            }
            match answer.trim().to_lowercase().as_str() {
                "y" | "yes" => return Ok(Answer::Yes),
                "n" | "no" => return Ok(Answer::No),
                "a" if answers.ends_with('a') => return Ok(Answer::Other),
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
