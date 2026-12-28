# The code

One Rust crate without dependencies: the program `one`, and a library that the tests use too. Git is the `git` program.

| Where | What |
|---|---|
| `src/main.rs` | the commands: one line in `run` and one in `HELP` for each |
| `src/core/` | the setup, and one file per command or topic. `System` is all it asks of an operating system |
| `src/apps/` | how each app takes a theme, one file per app |
| `src/system/` | one file per operating system |
| `tests/common/` | a throwaway home, with a stand-in setup repo and Homebrew |

## On a machine

| Where | What |
|---|---|
| `~/.config/one/` | the setup, a git repo after `one init`. `theme` has the theme's name, `tools` one tool on a line |
| `~/.local/state/one/` | this machine's own, never sent. `theme` is there if this machine has a theme of its own |

A machine's own theme isn't in the setup folder, so what git calls changed there is what `one push` would send.

## What comes next

Each of these has files of its own, and shares only its lines in `src/main.rs`, `src/core/mod.rs` and the `System` trait:

- **sync**: pull, diff, push and back in `src/core/sync.rs`, with what they need of git in `src/core/git.rs`. Its `fetch_for_status` gives up after 10 seconds and never asks for a login: sync needs a fetch of its own
- **themes**: `src/core/theme.rs`, `src/apps/`, and the terminal app in `src/system/`
- **init and installing**: `src/core/init.rs`, and packages in `src/system/`

## Checks

`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test`, the same as in CI.
