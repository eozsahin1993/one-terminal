# The code

One Rust crate without dependencies: the program `one`, and a library that the tests use too. Git is the `git` program.

| Where | What |
|---|---|
| `src/main.rs` | the commands: one line in `run` and one in `HELP` for each |
| `src/core/` | the setup, and one file per command or topic. `System` is all it asks of an operating system |
| `src/apps/` | how each app takes a theme, one file per app. The terminal app is in `src/system/` |
| `src/system/` | one file per operating system |
| `defaults/` | the settings that come with `one`: [defaults.md](defaults.md). `src/core/defaults.rs` lists them |
| `themes/` | the colors of all themes, whose they are, and `import.sh`, which takes them over |
| `skills/one/` | the skill that tells a coding agent how to use `one`. It describes only what works: `tests/skill.rs` holds it to the commands in `HELP`. Which file holds what, in its `settings.md`, has to follow the default settings once they ship with `one` |
| `tests/common/` | a throwaway home, with stand-ins for the setup repo, Homebrew, herdr, co-herdr and Terminal |

## On a machine

| Where | What |
|---|---|
| `~/.config/one/` | the setup, a git repo after `one init`. `theme` has the theme's name, `tools` one tool on a line |
| `~/.local/state/one/` | this machine's own, never sent. `theme` is there if this machine has a theme of its own |
| `~/.local/state/one/nvim.lua` | the theme for Neovim |
| `~/.local/share/one/defaults/` | the settings that come with `one`, replaced by each version |
| `~/.local/state/one/terminal/` | the profiles that `one` made for Terminal, and `before`: the commands that go back to the profiles that were chosen before |

A machine's own theme isn't in the setup folder, so what git calls changed there is what `one push` would send.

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

## What comes next

Each of these has files of its own, and shares only its lines in `src/main.rs`, `src/core/mod.rs` and the `System` trait:

- **sync**: pull, diff, push and back in `src/core/sync.rs`, with what they need of git in `src/core/git.rs`. Its `fetch_for_status` gives up after 10 seconds and never asks for a login: sync needs a fetch of its own. A command that comes into `HELP` has to come into the skill too, or its test fails: [skill-sync.md](skill-sync.md) has the part for these, and says how to turn it on
- **init and installing**: `src/core/init.rs`, and packages in `src/system/`

## `--json`

`one status --json` and `one theme --json` say the same as without it, on one line, for scripts and agents. The keys are always there, and null if they don't apply. Agents rely on their names: add keys, but don't rename any.

## Checks

`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test`, the same as in CI.
