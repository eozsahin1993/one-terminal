# What's decided

From the user, 2026-12-28.

## The idea

Omarchy for macOS. `one` installs what's missing, and keeps every machine the same. One theme changes every app. It should be robust and fast, with little overhead, and easy to maintain.

## Name

The project is **one-terminal**, the command is `one`.

## Two parts

- **The program**: this repo. Written in Rust. Installed and updated with npm or brew; the npm package carries ready-built programs, so nobody needs Rust. A package never has personal settings in it.
- **Your setup**: a private GitHub repo of each person's own, with only their settings. Not a fork: a fork of a public repo is always public on GitHub, and there would be something to merge each time the program gets better.

The program can become open source. So nothing of anyone's own setup may be in this repo or its history.

## Sync

Some people won't want to give their settings away at all, and a GitHub login can do a lot of harm. So:

- Nothing leaves the machine until `one init`. Without it, everything but syncing works.
- Sync goes through GitHub, with the login the machine already has. If there is none, `one init` opens the browser once.
- No key per machine: overkill. At most a later option, for work laptops.
- The setup repo is private, and has the same name for everyone: `one-terminal-live`. On the next machine `one init` finds it by that name. It stops if a repo of that name is public, or isn't a setup.
- `one push` sends only the setup folder. It shows what it would send, asks, stops at a key or token, and refuses a public repo.
- **Proposal, not confirmed by the user yet:** `one pull` shows new shell lines and new tools before they run.

## Commands

As git's, where git has a word for it.

| | |
|---|---|
| `one init` | makes the private repo for your setup, `one-terminal-live`, or takes the one you have |
| `one status` | how this machine differs from the others |
| `one pull` | gets the newest setup and installs what's missing |
| `one diff` | what you changed here |
| `one push` | shows what would be sent, asks, and sends it: see Sync. Its commits don't carry the machine's own git address |
| `one back` | undoes the last change to your setup, on this machine only. Then `one push` keeps it so for all, `one pull` leaves it. Again: one further |
| `one theme [<theme>]` | lists them, or switches, on this machine only. `shared` goes back to everyone's. `one pull` keeps a machine's own theme, and `one push` asks before it sends it |

- Everything happens when the user asks for it: no background sync.
- Nothing is ever lost: what was there before is kept, and so is what is undone.
- Each machine keeps its own `~/.zshrc`; `one` adds one line to it, which loads the shared part.

## Themes

- One theme is one set of colors, from which each app's theme is written: herdr, the terminal app, Claude Code's message colors (through co-herdr), Neovim, and more later. Command line tools take the terminal's colors.
- Dark themes only.
- The theme data needs a source with an open license before this is public. terminalcolors.com, the bash model's source, states none; mbadolato/iTerm2-Color-Schemes is MIT.
- Font: JetBrains Mono Nerd Font.

## Layers

The core knows nothing about the operating system, so another one can be added without changing it.

| Layer | Knows about |
|---|---|
| core | the setup, themes, push, pull, back |
| apps | how each app takes a theme |
| system | installing packages and fonts, the terminal app |

- macOS first, with Homebrew and Terminal. Linux next. Windows only through WSL, as Linux.
- The setup names a tool plainly; where a system calls it something else, a small table says so.
- Tests also run the core on a second, pretend system, so the layers stay apart.

## Learned from the bash model

- Terminal lets only its own windows change a profile that it already has, or an open window: not a process inside herdr.
- macOS needs a few seconds to see a font that was just installed.
- Background jobs can't read `~/Documents`.
- `gh` with a limited token can't create or rename a repo: say what to do by hand.
- A push to another machine's checked out folder needs `receive.denyCurrentBranch=updateInstead` there, and fails while that one has changes of its own.

## Open

- Whether two earlier ideas stay, now that sync goes through GitHub: `one init <git address>` for a repo elsewhere, and a machine without a GitHub login syncing through another machine over SSH. `one` can't tell whether a repo elsewhere is public.
- Whether `one pull` shows what is new before it runs: the proposal under Sync.
- Which license the program gets.
- How Neovim takes the rarer themes. The user has LazyVim; its settings aren't in the model yet.
- How the bash model is replaced without a gap.
