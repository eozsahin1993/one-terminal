# The code

One Rust crate without dependencies: the program `one`, and a library that the tests use too. Git is the `git` program, and `chezmoi` puts files in place.

| Where | What |
|---|---|
| `src/main.rs` | the commands: one line in `run` and one in `HELP` for each |
| `src/core/` | the setup, and one file per command or topic. `System` is all it asks of an operating system |
| `src/apps/` | how each app takes a theme, one file per app. The terminal app is in `src/system/` |
| `src/system/` | one file per operating system |
| `defaults/` | the settings that come with `one`: [defaults.md](defaults.md). `src/core/defaults.rs` lists them |
| `themes/` | the colors of all themes, whose they are, and `import.sh`, which takes them over |
| `skills/one/` | the skill that tells a coding agent how to use `one`. It describes only what works: `tests/skill.rs` holds it to the commands in `HELP`. Which file holds what, in its `settings.md`, has to follow the default settings once they ship with `one` |
| `packaging/` | what npm, Homebrew and `install.sh` get, and that script, made from built programs: [release.md](release.md) |
| `tests/common/` | a throwaway home, with stand-ins for the setup repo, Homebrew, herdr, co-herdr and Terminal |

## On a machine

| Where | What |
|---|---|
| `~/.config/one/` | the setup. `theme` has the theme's name, `tools` one tool on a line, `shell.zsh` what every shell loads. All in it syncs, but hidden files |
| `~/.local/state/one/` | this machine's own, never sent. `theme` is there if this machine has a theme of its own, `added` lists the files that go with the next `one push`, and `kept/1`, `kept/2` and so on have files as they were before `one` replaced them |
| `~/.local/share/one/setup.git` | what is shared, a bare git repo: see Sync. `one init` will make it, with the remote `origin` |
| `~/.local/state/one/nvim.lua` | the theme for Neovim |
| `~/.local/share/one/defaults/` | the settings that come with `one`, replaced by each version of it. Only this folder: `setup.git` is beside it |
| `~/.local/share/one/installed/` | only if `one` came with `install.sh`: the notices, and `sums`, the checksum of each `one` that it put in `~/.local/bin`. It replaces no other |
| `~/.local/state/one/terminal/` | the profiles that `one` made for Terminal, and `before`: the commands that go back to the profiles that were chosen before |

A machine's own theme isn't in the setup folder, so `one push` doesn't send it unasked.

## Themes

`themes/themes.txt` has one set of 20 colors per theme, and is built into the program. An app is a `core::App`: it gets the colors, and says what it did and what is left for the person to do. A new one is a file in `src/apps/` and a place in the list in `src/main.rs`.

Each file has one owner. `one` writes files of its own and has the app load them, where the app can:

| App | What `one` changes |
|---|---|
| Terminal | adds a profile of its own per theme, `One Tokyo Night`, and sets which profile new windows get. It starts as a copy of the profile in use, with other colors and font. No profile that is there already is changed |
| herdr | only the `[theme]` tables of its `config.toml`: herdr can't load a second file. If there was anything in them that `one` didn't write, the file is first copied to `config.toml.before-one`. `herdr config check` sees the result first: if herdr couldn't read it, nothing is changed |
| Neovim | nothing of the person's: it writes a file of its own, which the setup that comes with `one` loads and watches |
| Claude Code | nothing: co-herdr reads herdr's config, and writes Claude Code's theme file, which is co-herdr's |

To add a theme, see `themes/import.sh`. Only from an author who lets anyone pass the colors on: the collection's own license doesn't cover the single themes.

## Sync

`src/core/sync.rs` has the commands, and says at its top which refs the repo has and in which order things change. The files that count are the ones in the home folder. The repo has only the shared versions, as a chezmoi source folder would have them: `dot_config/one/tools`.

- **What was changed here** is what differs from `refs/one/base`, the shared version that this machine has. `one` compares the files itself. chezmoi's own record of that is never asked: without it, or after a `git pull`, chezmoi takes old files for new ones.
- **Together** (`merge.rs`): each file with `git merge-file`, from what both started with. On the same line the shared one wins, and a copy of the other is kept. JSON isn't merged by line, and herdr is asked if it can read the result. Deleted on one side and changed on the other: the person decides.
- **In place** (`chezmoi.rs`): chezmoi gets only the files that change, in a folder made for that, and `apply` writes them. Before that, `one` copies away what would be lost, and notes what it is doing in `refs/one/unfinished`. The next command finishes it if it was stopped.
- **Which files** (`look` in `sync.rs`): `~/.config/one/`, `~/.config/nvim/`, and each app's own `core::App::file`, which is herdr's config. Of that one, everything here only sees the text without the theme (`without_theme`), and it's put together with the theme that is there when it's written (`with_theme_of`). With nothing but a theme in it, it counts as not there. After `one add`, a file is in `~/.local/state/one/added` until it is shared.
- **What may come in** (`files.rs`): only plain files, by the names that `one` itself gives them. chezmoi's templates and scripts run programs, even for `chezmoi status`, so a setup that has some is refused before chezmoi sees it. Taking over someone's chezmoi repo means letting some of these in: that check is the place, and then their edits have to be found another way.
- **Yes**: `one push` and `one pull` ask in a terminal only. For agents, `--show` gives a code, a hash of the version on the server, the files here and the files after it. `--yes <code>` works it all out again, and goes on only if the code is the same.
- **Keys** (`keys.rs`): in lines that aren't on the server yet. It knows the usual forms, If it's wrong, the person says so at the terminal: `~/.local/state/one/not-keys` has a hash of each such text.
- **Public** (`git.rs`): asks the server for the repo over HTTPS without any login, also for an SSH address.

Tests with files put in place need the real chezmoi: on the `PATH`, or `ONE_TEST_CHEZMOI=<program>`. Without it they are skipped, and say so, as are those in `tests/tools.rs` without Neovim, starship, fzf and zoxide. `ONE_TEST_NEEDS_TOOLS=1` makes that an error, as in `check.sh`, which gets all of them.

## What comes next

This has files of its own, and shares only its lines in `src/main.rs`, `src/core/mod.rs` and the `System` trait:

- **init and installing**: `src/core/init.rs`. To tie a machine to a server is `git init --bare` for `setup.git` and `git remote add origin`; then `one pull` does the rest, or `one push` if the server is empty. Pull before writing the starts of `defaults.rs`: a start that is there already counts as the person's own version, of which a copy is kept. Who comes from the bash model has links in `~/.config/nvim` and `~/.config/herdr`, which `one pull` stops at. Chezmoi is one of the tools to install, and packages in `src/system/`

## `--json`

`one status --json` and `one theme --json` say the same as without it, on one line, for scripts and agents. The keys are always there, and null if they don't apply. Agents rely on their names: add keys, but don't rename any.

## Checks

`./check.sh`, before each push: the same as in CI, which runs its parts. It keeps what it needs in `target/`, and installs nothing.

| Part | What |
|---|---|
| `lint` | `cargo fmt`, `cargo clippy` and `shellcheck`, no warnings |
| `test` | all tests, with the real chezmoi, Neovim, starship, fzf and zoxide, in the versions in `packaging/tools.sh` |
| `package` | the npm packages: built, installed in a throwaway folder, and run. `install.sh` against a stand-in for GitHub, also cut off at any line |
| `secrets` | keys, home folders and addresses in every commit, and its message, that `origin/main` doesn't have: `.gitleaks.toml`. Only what is committed |
| `linux` | on Linux only: what works there |

On Linux, all of it builds, and the tests of the core, of `one status` and of the layers pass. The others need a Mac: they use Terminal's settings (`plutil`, `PlistBuddy`), and macOS's `script` for a terminal.
