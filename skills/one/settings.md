# Which file holds what

| Setting | File |
|---|---|
| prompt | starship's: `$STARSHIP_CONFIG` if that is set, or else `~/.config/starship.toml` |
| aliases, functions, variables | `~/.config/one/shell.zsh` if `~/.zshrc` loads it, or else `~/.zshrc` |
| herdr: keys, sidebar and so on | `~/.config/herdr/config.toml`, but not its `[theme]` tables |
| Neovim | `~/.config/nvim/` |
| tools and apps to install | `~/.config/one/tools`: one Homebrew name on a line, `#` starts a comment |
| theme | none by hand: see [themes.md](themes.md) |

Only what is in `~/.config/one/` belongs to the setup that all machines share. A change to any other file stays on this machine: say so.

If there is no such file yet, make it. If it is a link, another dotfiles tool may own the file: change what it points to, and tell the person.

## Never change

`one` or another program writes these:

- the line or section in `~/.zshrc` that names `one` or one-terminal
- the `[theme]` tables in herdr's `config.toml`
- `~/.config/one/theme`, and everything in `~/.local/state/one/`
- `~/.claude/themes/co-herdr-theme.json`, which is co-herdr's
- Terminal's profiles that begin with `One `

## How to

- **Before:** look at what is there, and change only what was asked. Copy the file to `<file>.bak` first, or `.bak.2` and so on if that is taken. Show the difference to it, and tell the person where it is.
- **Search shell files, don't print them:** `grep -nE '^ *alias ' ~/.zshrc`, for example.
- **Prompt:** without a file, starship shows its defaults. A `format` with only the parts to keep makes it short, for example `format = "$directory$git_branch$git_status$character"`. Say what you took out. Check it with `starship prompt`, if it is installed.
- **Shell files:** check with `zsh -n <file>`. New windows have the change; an open one needs `exec zsh`.
- **herdr:** `herdr server reload-config` has the open windows take it.
- **Tools:** `one status --json` then has a new one in `missing_tools`. This version doesn't install it: offer to run `brew install <name>`.
