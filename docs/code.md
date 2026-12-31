# The code

One Rust crate without dependencies: the program `one`, and a library that the tests use too. Git is the `git` program, and `chezmoi` puts files in place.

| Where | What |
|---|---|
| `src/main.rs` | the commands: one line in `run` and one in `HELP` for each |
| `src/core/` | the setup, and one file per command or topic. `init.rs` and `zshrc.rs` set a machine up, and `first_version.rs` replaces the bash model. `System` is all it asks of an operating system |
| `src/menu/` | `one` alone: the menu, from the parts. It uses the core as the commands do, and knows nothing of the two below |
| `src/apps/` | how each app takes a theme, one file per app. The terminal apps are in `src/system/` |
| `src/system/` | one file per operating system, and one for each terminal app |
| `defaults/` | the settings that come with `one`: [defaults.md](defaults.md). `src/core/defaults.rs` lists them |
| `themes/` | the colors of all themes, whose they are, and `import.sh`, which takes them over |
| `fonts/` | the names of all fonts, and whose they are. No font is in this repo |
| `prompts/` | the looks of the prompt, each a starship.toml, but for the one that `one` starts with: `defaults/share/starship.toml` |
| `skills/one/` | the skill that tells a coding agent how to use `one`. It describes only what works: `tests/skill.rs` holds it to the commands in `HELP`. Which file holds what, in its `settings.md`, has to follow the default settings once they ship with `one` |
| `packaging/` | what `install.sh` and Homebrew get, and that script, made from built programs: [release.md](release.md) |
| `tests/common/` | a throwaway home, with stand-ins for the setup repo, Homebrew, herdr, Heel, Terminal, and what finds and tells a Ghostty that runs |

## On a machine

| Where | What |
|---|---|
| `~/.config/one/` | the setup. `theme`, `font`, `font-size`, `prompt`, `editor` and `terminal-app` have what is chosen for all machines, `tools` one tool on a line, `shell.zsh` what every shell loads, `files` which folders go along and which machines have which file. All in it syncs, but hidden files |
| `~/.local/state/one/` | this machine's own, never sent. `theme`, `font`, `font-size`, `prompt`, `editor` and `terminal-app` are there if this machine has its own, `added` lists the files that go with the next `one push`, `name` has what this machine is called in the list `files`, once it needs a name, with the Mac's hardware UUID and the home folder that it's for, `files` has that list as `one` wrote it last, and `kept/1`, `kept/2` and so on have files as they were before `one` replaced them |
| `~/.local/share/one/setup.git` | what is shared, a bare git repo: see Sync. `one init` makes it, with the remote `origin`, first as `setup.new` beside it |
| `~/.local/state/one/nvim.lua`, `vim.vim` | the theme for Neovim, and for Vim and a Neovim without LazyVim |
| `~/.local/share/one/defaults/` | the settings that come with `one`, replaced by each version of it, with the skill in `skills/one/`, which Claude Code gets a link to. Only this folder: `setup.git` is beside it. If anything in it isn't as this version has it, the old folder goes to `kept/`. Its `starship.toml` is the prompt that is chosen here: see Prompt |
| `~/.local/state/one/defaults/` | the files that `one` started here, as it put them there last, to tell whether the person has changed them |
| `~/.local/state/one/switch-back` | only on a machine that had the first version: puts that back. `switch-begun` is there while `one init` replaces it, and `switch-back-begun` while the script puts it back |
| `~/.local/state/one/undo` | what `one init`, `one editor` and `one terminal` did here, and how to undo it, each part noted right before it's done |
| `~/.local/share/one/installed/` | only if `one` came with `install.sh`: the notices, and `sums`, the checksum of each `one` that it put in `~/.local/bin`. It replaces no other |
| `~/.local/state/one/terminal/` | the profiles that `one` made for Terminal, and `before`: the commands that go back to the profiles that were chosen before |
| `~/.local/state/one/ghostty-named` | there once `one` has put its line into Ghostty's config, or that came from another machine. If the line isn't in it then, someone took it out |

A machine's own theme, font, text size, prompt, editor and terminal app aren't in the setup folder, so `one push` doesn't send them unasked.

## Parts

What people swap, such as the theme and the font, is a `Part` in `src/core/part.rs`: its file, its command, its default, its choices, and the tool that each of them needs. `one init` and `one pull` install that one, and no other. All else goes over the list `PARTS`: `one status`, `one push`, `one pull`, `one back`, `--json`, the menu, and going back to everyone's. What is chosen now is a `Look` (`src/core/look.rs`), and each app gets all of it, so that switching one part keeps the others.

To add a part: a `Part` in `PARTS`, a field in `Look` with what the apps need of it, and its commands in `src/main.rs` and in the skill. If something has to be installed for a choice, `tools` in the `Part` says so, and `Syncing::swap` in `look.rs` then needs a branch that does it.

The menu shows it by itself: `about` says what the part is, and `choice` what there is to know about each of its choices, and what it looks like, if a terminal can show that.

## The menu

`one` alone, if both ends are a terminal, and else the help. `src/menu/mod.rs` has what each key does, `draw.rs` the rows for any size of window, `paint.rs` the colors, and `tasks.rs` the rows for syncing. The terminal itself is the trait `Screen`, so the tests in `src/menu/tests.rs` type into a pretend one. The real one is `src/system/tty.rs`.

- **It changes nothing on its own.** A swap is `Syncing::swap`, as for `one theme nord`, and the rows for syncing run `one pull` and the like. So something new is a command first.
- **It gives the terminal back** as soon as the command that it runs has something to say or to ask, such as before Homebrew installs something. Then any key goes back to the menu.
- **It opens at once**, in a few milliseconds: the parts are read from files. Git is asked after that, for the rows below, and the server never (`last_known` in `status.rs`).
- **The terminal is always as it was before**, also after Ctrl-C, a closed window or a crash: `put_back` in `tty.rs`. The menu itself only uses the 16 colors that every terminal has, so it fits any theme. Only the pictures of themes have more, where the terminal says that it can show them.

## Themes

`themes/themes.txt` has one set of 20 colors per theme, and is built into the program. An app is a `core::App`: it gets the `Look`, and says what it did and what is left for the person to do. A new one is a file in `src/apps/` and a place in the list in `src/main.rs`.

Each file has one owner. `one` writes files of its own and has the app load them, where the app can:

| App | What `one` changes |
|---|---|
| Terminal | adds a profile of its own per theme, `One Tokyo Night`, and one more for each other font or size that is chosen with it, such as `One Tokyo Night + Hack 14`. It sets which profile new windows get: in Terminal's settings, which it reads when it starts, and by telling a Terminal that runs, or else that writes its own choice over it. Terminal only takes a new profile by opening a window with it. From one of its own windows, `one` then puts the one that was in front there again. It starts as a copy of the profile in use, with other colors and font. No profile that is there already is changed: if someone gave ours another font or size, a new one with "(2)" takes its place |
| Ghostty | writes a theme of its own, `~/.config/ghostty/themes/one-terminal`, with the font and the size in it if they are chosen, and has the person's config name it: see [Ghostty](#ghostty) |
| herdr | only the `[theme]` tables of its `config.toml`: herdr can't load a second file. If there was anything in them that `one` didn't write, the file is first copied to `config.toml.before-one`. `herdr config check` sees the result first: if herdr couldn't read it, nothing is changed |
| Neovim | nothing of the person's: it writes a file of its own, which the setup that comes with `one` loads and watches |
| Vim | nothing of the person's: it writes a file of its own, with the colors for the colorscheme in `defaults/share/vim/`. It's left alone where nobody has picked it or loads that |
| Helix | the same, in `~/.config/helix/themes/one-terminal.toml`, as Helix looks nowhere else |
| Claude Code | nothing: Heel reads herdr's config, and writes Claude Code's theme file, which is Heel's |

To add a theme, see `themes/import.sh`. Only from an author who lets anyone pass the colors on: the collection's own license doesn't cover the single themes.

## Editors

`src/core/editor.rs` has the list: what to install for each, and what `EDITOR` is with it. `defaults/share/start.zsh` has the same list for the shell, and a test holds the two together. To add one, which has to run inside the terminal: a line in both, and a file for its colors in `src/apps/`.

- **Settings to start with** are in `STARTS` in `defaults.rs`, with the editors that they are for: only a machine with one of those gets them, from `one init`, `one editor` or `one pull`.
- **LazyVim or not** is up to `defaults/share/nvim/init.lua`, which reads the choice.
- **`EDITOR` and zsh's keys**: see `start.zsh`. `_ONE_EDITOR` beside it says that it's ours, and which keys zsh had without it.

## Fonts

`fonts/fonts.txt` has one line per font: its name here, its title, Homebrew's name, the name that macOS knows it by, and the file of its regular style. The last two are read from the font files, not guessed.

- **Is it there?** (`has` in `mac.rs`): its file is in one of macOS's two font folders. If Homebrew has it and it isn't there, macOS is asked, as a person can have Homebrew put fonts elsewhere.
- **Someone deleted the file**: Homebrew still takes the font for installed, so it's told to install it again.
- **Before Terminal gets one**, macOS is asked for it by name. Terminal would take another font without a word.
- **A Terminal that runs** may not know a font yet that was deleted and is back, though macOS finds it for a new program. The new profile then comes in with another one, which `one` sees. From one of Terminal's own windows it gives that profile the font as soon as Terminal knows it. Else new windows stay as they were, and `one` says so.

To add a font: a line in `fonts.txt`, and one in `LICENSES.md`, from the text that comes with the font. A test holds the two together. `tests/new-mac/run.sh` installs all of them on a Mac that is thrown away, and asks macOS for each.

## Prompt

`src/core/prompt.rs`. starship reads its settings anew at each prompt, from the file that `$STARSHIP_CONFIG` names. That is always `~/.local/share/one/defaults/starship.toml`, and `one prompt` writes the one that is chosen there. So open shells follow by themselves, and a shell does nothing more than before, neither at its start nor at a prompt. An update of `one` writes it too, as its own version of that look (`text_here` in `defaults.rs`).

It isn't a `core::App`, as it needs no theme and takes no colors: `give` in `look.rs` calls it.

To add one: a file in `prompts/`, and an entry in `PROMPTS`. Only named colors, and for letters on a color `inverted`, as black isn't readable on it in every theme.

## Ghostty

`src/system/ghostty.rs`. All of this is from Ghostty's docs and its code, versions 1.1 to 1.4.

- **Its config** can be in four files, which it reads one after the other, and the last wins: `config` and `config.ghostty` in `~/.config/ghostty/`, then the same two in `~/Library/Application Support/com.mitchellh.ghostty/`. Our line goes to the end of the last one that is there. If there is none, `one` starts `~/.config/ghostty/config.ghostty`, as that folder is what people sync.
- **If there is none, Ghostty starts one** itself at its first start, in `Application Support` and with nothing but comments. It would open that one from its menu ever after, so `one` moves it to `kept/`.
- **A theme** may have any setting in it. Ghostty reads it before the configs, so all that the person sets wins, wherever our line is. Only `font-family` is a list, in which theirs would come after ours: so if they set one, ours stays out.
- **No font** is written until one is chosen: Ghostty has JetBrains Mono in it, and the icons.
- **Open windows** follow when Ghostty gets the signal `USR2`, which has it read all of its settings again. One that doesn't know that signal ends at it. So `one` only sends it to an app from version 1.3 on that has run for some seconds, wasn't replaced since by an update, and is no command such as `ghostty +list-fonts`. If one of them can't be told, `one` says "from its next start".
- **On a new Mac** (`plan` in `init.rs`): it is started like a settings file, as `terminal-app` in `STARTS`, but only where nothing is chosen yet. `TERMINAL.default` in `part.rs` is still `apple`: that is what a machine without the file has, so nobody who runs `one` already is moved.
- **To pick it** (`terminal.rs` in the core): `one terminal ghostty` installs it, notes how to undo that, starts its config, and gives it the look.

## Sync

`src/core/sync.rs` has the commands, and says at its top which refs the repo has and in which order things change. The files that count are the ones in the home folder. The repo has only the shared versions, as a chezmoi source folder would have them: `dot_config/one/tools`.

- **What was changed here** is what differs from `refs/one/base`, the shared version that this machine has. `one` compares the files itself. chezmoi's own record of that is never asked: without it, or after a `git pull`, chezmoi takes old files for new ones.
- **Together** (`merge.rs`): each file with `git merge-file`, from what both started with. On the same line the shared one wins, and a copy of the other is kept. JSON isn't merged by line, and herdr is asked if it can read the result. Deleted on one side and changed on the other: the person decides.
- **In place** (`chezmoi.rs`, `place.rs`): `one` notes what it is doing in `refs/one/unfinished`. chezmoi gets only the files that change, and `apply` writes them to a folder made for that. Then each goes to its place: the old file is moved aside, copied if it would be lost, and the new one put there only if there is none by then. A file can take the place of a folder of the setup, if nothing else is in it, and the other way round. The next command finishes it if it was stopped.
- **Not ours** (`leave_ours` in `sync.rs`, `is_ours` in `defaults.rs`): a file that is as `one` put it there is taken out of all this. If the shared setup has one for its place, ours counts as what both began with: unchanged it's replaced without a copy, and changed it's merged by line. If a file goes from the setup, ours comes back in its place.
- **Which files** (`look` in `sync.rs`): `~/.config/one/`, `~/.config/nvim/`, and each app's own `core::App::file`, which is herdr's config. Of that one, everything here only sees the text without the theme (`without_theme`), and it's put together with the theme that is there when it's written (`with_theme_of`). With nothing but a theme in it, it counts as not there. To move: Neovim's folder and what it makes by itself are named in the core (`NEOVIM` and `made_by_neovim` in `files.rs`), and belong in `apps/neovim.rs`, behind the `App` trait. What something else looks after on a machine (`looked_after`), as a link or a git repo, is left alone, also when it's only one folder or file of the setup: it counts as unchanged, and isn't written. `~/.local/state/one/left-alone` remembers that, so that it isn't taken for deleted once it's a plain folder again: the next `one pull` takes it as new. After `one add`, a file is in `~/.local/state/one/added` until it is shared.
- **Which machines** (`list.rs`, `dotfiles.rs`): `~/.config/one/files` has a line for each folder that was added, and for each file that isn't for all: `air, mini: ~/.claude/settings.json`. The nearest line counts, and without one it's for all. `nobody` stays there for what was taken out, so that the others don't take it for deleted, and `nobody, was air` if it was only for some: added again, it's for those again and not for all. What isn't for this machine is left alone just like a link (`Alone` in `sync.rs`), so it comes in as new once it is. The list has to be known before anything else is compared: `list_after` puts both versions together, by file and not by line, and `go_by` puts that in the result. A new line about a file counts as a change even if its folder said the same: the other machine may have changed the folder meanwhile. A line that can't be read stops all of it. A list that is missing, here or on the server, counts as unchanged, and so does a line that says less than "all": only another line for the same place takes it back, which is why `--everywhere` writes `all`. A place is compared as a Mac's disk does it, by any capitals, and `find` has `one add` and `one remove` take the name that the setup or the disk has for it. An older version, after `one back`, is only read with `no_wider`: it has no file for more machines than the list does now, also what was said here and isn't sent yet, and no old text of a file that then was only for others. `files` in the state folder is a copy of the list as `one` wrote it last, for one that is gone before it was ever sent. A Mac's disk also finds a name with its accents written in another way, so `spell` limits both ways of it.
- **A machine's name** in that list stands for one machine for good: whoever else had it would get its files. So it's what macOS calls the Mac with four random characters after it, as two may be called the same and not know of each other yet. A home folder that was copied to a new Mac has the name of the old one in it: `me` only takes it if the UUID and the home folder are those that it was made for, and `start` says so and drops it. If the UUID can't be read, this machine has no name for now, and what is only for some isn't for it.
- **What may come in** (`files.rs`): only plain files, by the names that `one` itself gives them. chezmoi's templates and scripts run programs, even for `chezmoi status`, so a setup that has some is refused before chezmoi sees it. Taking over someone's chezmoi repo means letting some of these in: that check is the place, and then their edits have to be found another way.
- **Yes**: `one push` and `one pull` ask in a terminal only. For agents, `--show` gives a code, a hash of the version on the server, the files here and the files after it, and for `one push` also of the address it goes to and of whether the repo could be checked for being public. `--yes <code>` works it all out again, and goes on only if the code is the same.
- **Keys** (`keys.rs`): in lines that aren't on the server yet. It knows the usual forms: how the keys of well-known services start, names such as `DB_PASS` or `OPENAI_KEY` with a value, and passwords given to `curl`, `sshpass` and `mysql`. UTF-16 is read as well. What looks like any other text it can't find. If it's wrong, the person says so at the terminal: `~/.local/state/one/not-keys` has a hash of each such text.
- **Public** (`git.rs`): asks the server for the repo over HTTPS without any login, also for an SSH address.

Tests with files put in place need the real chezmoi: on the `PATH`, or `ONE_TEST_CHEZMOI=<program>`. Without it they are skipped, and say so, as are those in `tests/tools.rs` without Neovim, starship, fzf and zoxide. `ONE_TEST_NEEDS_TOOLS=1` makes that an error, as in `check.sh`, which gets all of them.

## `one init`

`src/core/init.rs`. It works out a plan, shows it, asks, and only then changes something.

- **Order**: tools, Heel, the setup repo, our settings, the files that `one` starts, `~/.zshrc`, the shared setup, the theme, the skill. `~/.zshrc` comes before both that can bring a theme, as Terminal opens a window for a new one, which is to be set up already. Each step looks for itself whether it's still to do, so a second run goes on where the first was stopped. A test kills it at every single call of git, and at calls of the other programs.
- **Heel before its settings file**: its installer takes a `~/.config/heel` or `~/.claude/co-herdr` that is there for an older install. If the shared setup brings that file to a machine without Heel, it's there first all the same: Heel then works with it, but follows its main branch and not its releases.
- **Where Heel has its settings** (`co_herdrs` in `defaults.rs`): in `~/.config/heel`. A machine that had it before also has a link to that at the old place, `~/.claude/co-herdr`. Up to its version 0.3 that is a plain folder, with the settings in it. `one` starts the file where the Heel that is there reads it, by the rules of Heel's own `bin/installed.sh`. It only syncs from the new place: an update of Heel takes it there. A shared one that comes before that update waits in the new place, and counts after it.
- **Heel's old name**: up to version 0.3 it was co-herdr, with the command `coh`. An update brings `heel` beside that, and a new install has only `heel`. So either one counts (`PROGRAMS` in `mac.rs`), and `co-herdr` in someone's `tools` is Heel. Its code goes where its own installer puts it, `~/.local/share/heel`, but one in `~/co-herdr`, where `one` had it before, stays there.
- **Heel's lines in herdr's config** are word for word those of its `dashboard/sidebar.sh`. Its update writes them over its older ones, and if ours were others, that would count as a change of the person's. They call `heel`, so a Mac that has only `coh` shows no plan limits in herdr's bar until `coh update`.
- **Starts before the shared setup**, but none of a file that comes with it: the shared theme is written into herdr's config, which has to be there by then.
- **A machine that was set up alone, and then gets a shared setup**: what `one` started counts as the version that both began with, so only the person's own lines are changes.
- **Links** (`plain.rs`): herdr's config or `~/.config/nvim` as a link doesn't sync. `one add` does the same for any other link, and `copy-begun` in the state folder has its place meanwhile. After a question of its own, a copy takes its place, without the `.git` of a repo, and the link goes to `kept/`. What it leads to isn't touched. Every command that takes the lock, and `one theme`, first finishes one that was stopped. If the shared setup then brings more than was shown, that is shown and asked too.
- **Something under way** that can't be told from what is there has a file in the state folder until it's done: `tools-begun`, `co-herdr-begun`, `theme-begun`.
- **The repo**: until the yes, it's in `setup.new`, and a no takes that away. `one init` stops at a repo without `dot_config/one/`.
- **Installing** (`src/system/mac.rs`): one call of `brew install` for all that `one` names itself, as Homebrew downloads side by side but only within one call. If that has a picked editor or terminal app in it and something is still missing, the tools of `one` get a second call without those. Then one for each of the person's own, as a wrong name stops a whole call. Homebrew is told not to upgrade what is there, but may upgrade a library that a new tool needs.
- **A Mac with nothing on it** (`get_basics` in `init.rs`, `offer` and `get` in `mac.rs`): asked and done before all else, as the plan needs git. Homebrew's installer is loaded whole before any of it runs, and gets the terminal for its questions. Its folder is on `one`'s own `PATH` from the start, for both chips, so no new shell is needed. Without Homebrew or git, what needs them goes to `later` in the plan.
- **What comes later** (`LATER_TOOLS` in `setup.rs`, `tools.rs`): zsh calls the `command_not_found_handler` in `start.zsh`, which runs `one tools <tool>` and goes by its exit code. The handler has the same list, so that any other unknown command costs nothing: a test holds the two together. The sizes are written down, as asking Homebrew takes seconds. mise has a handler of its own, which calls the one that it finds: so ours has to be there before `start.zsh` loads mise.
- **The font**: macOS needs a few seconds to see it, so this asks macOS for it until it's there.
- **`~/.zshrc`** (`zshrc.rs`): or the one in `$ZDOTDIR`. If that is outside of the home folder, `one` leaves it alone and shows the lines.

`one pull` installs too, with the same code.

### On a Mac with the first version

The first version was a model in bash: a clone of the person's repo, with links that lead into it. `one init` takes its place. All of that is in `src/core/first_version.rs`, with the script `switch-back.sh` and `tests/first_version.rs`. It can go, with what uses it, once nobody has that version any more.

| There | What `one init` does with it |
|---|---|
| the clone | only reads it. It stays as it is, for the way back |
| the line in `~/.zshrc` that loads `shell/one.zsh` | our section takes its place. **This comes last**: until then, each new window is as before. If that line does more than `source` or `.` that file, or another line names the file too, `one init` shows the lines and changes nothing: what is around them might not work without them, and the way back knows of one line only |
| `~/.local/bin/one`, a link | becomes this program, noted as `install.sh` does, so that it can update it. If `one` is somewhere else on the `PATH`, the link just goes |
| `~/.config/herdr/config.toml`, a link to `my/herdr.toml` | a file with the same in it. The theme part is written as `one theme` does, if that gives the same colors. Any other stays as it is |
| `~/.config/nvim`, a link to `my/nvim` | ours, if nothing was changed in it. Or else a copy |
| `~/.config/heel/settings.md`, a link, or the one in `~/.claude/co-herdr` if Heel's folder is still there | a file with the same in it. Nothing else in that folder is touched, nor the link to it at the old place. It doesn't sync, as `one` didn't start it |
| `my/shell.zsh`, `my/starship.toml`, `my/Brewfile` | only what the person added goes to `~/.config/one/`. The rest comes with `one` |
| the theme's name, in a comment in `my/herdr.toml` | as committed it's the shared one, and in the file this machine's own |
| Terminal | nothing, now or at a later `one init`. Which profile new windows have was the person's choice: `App::own_choice` |
| `git pull` | does what it did: `~/.config/git/config` starts without our lines for it (`PULL`), so it counts as changed, and syncs |

- **The way back** is `~/.local/state/one/switch-back`, written before anything else changes, with all that it needs in it. It runs without `one`, also after a switch that was stopped halfway, and can be stopped itself. It deletes nothing: what is in the way goes to the next folder in `kept/`. With it, `one`'s own records go there too, or else a second switch would take all that for deleted. If it can't write to `~/.zshrc`, it says so and stops before anything is changed.
- **The switch, stopped halfway**: `switch-begun` is there until its end. `one init` goes on, and other commands that change something say so and stop.
- **The way back, stopped halfway**: `switch-back-begun` is there until its end. All commands that change something stop, `one init` too, and say to run the script again: a link that is gone and not back yet looks like one that never was, and only the script knows of it.
- **The repo**: a Mac with the first version can't use the new form, and breaks at its next `one pull`. So `one init` first replaces the first version on each machine without the repo, and `one init <repo>` asks if that is done. A repo of the first version counts as a setup with nothing in it (`Git::files`): the first `one push` takes its files out, on top of its history.
- **Before the clone is deleted**, restart the Mac once. What was started from an old window, as herdr, still hands on where the first version's prompt is.

## To try `one` by hand

**A throwaway `HOME` isn't enough.** macOS's `defaults`, `open` and `osascript` go by the account, not by `HOME`, and `brew` installs for real. So `one theme <theme>`, `one font <font>`, `one editor <editor>` and `one init` go past it: put stand-ins for all four first on the `PATH`, as the tests do. `tests/common/mod.rs` has them.

**The real thing** runs only on a Mac that is thrown away: the workflow `New Mac`, started by hand with `gh workflow run new-mac.yml`. It makes a runner of GitHub like a new Mac, and goes through `one init`, a new window, the tools that come later, the themes, the fonts, the editors, herdr, Ghostty and taking it all away, as `tests/new-mac/run.sh` says. Look at the pictures in its artifact too. With `-f only_init=true` it stops after `one init`, and `times.txt` says what took how long. With `-f bare=true` it's without Apple's command line tools at first.

`one` leaves Terminal alone if `HOME` isn't the account's own home folder and one of the first three is macOS's own (`reaches_past_home` in `terminal.rs`). It tells no Ghostty anything then, either. That is for the time when someone forgets, not instead of the stand-ins.

## `--json`

`one status --json`, `one theme --json`, `one font --json`, `one prompt --json`, `one editor --json` and `one terminal --json` say the same as without it, on one line, for scripts and agents. The keys are always there, and null if they don't apply. Agents rely on their names: add keys, but don't rename any.

## Checks

`./check.sh`, before each push. It keeps what it needs in `target/`, and installs nothing.

**Before a pull request is handed over, `./check.sh` has passed on a Mac on its last commit, and the pull request names that commit.** A green CI doesn't say that: for pull requests and `main` it runs `lint`, `linux` and `secrets`, on Linux only, as GitHub rarely has a free Mac. Most tests need one. A release has the checks on every system that it's for: [release.md](release.md).

| Part | What |
|---|---|
| `lint` | `cargo fmt`, `cargo clippy` and `shellcheck`, no warnings |
| `test` | all tests, with the real chezmoi, Neovim, starship, fzf and zoxide, in the versions in `packaging/tools.sh` |
| `package` | what a release publishes, made from this machine's build. `install.sh` with it, in throwaway homes and against a stand-in for GitHub, also cut off at any line |
| `secrets` | keys, home folders and addresses in every commit, and its message, that `origin/main` doesn't have: `.gitleaks.toml`. Only what is committed |
| `linux` | on Linux only: the tests that work there |

On Linux, all of it builds, and the tests of the core, of the menu with a pretend terminal, of `one status` and of the layers pass. The others need a Mac: they use Terminal's settings (`plutil`, `PlistBuddy`), and macOS's `script` for a terminal.
