# Which file holds what

| Setting | File |
|---|---|
| prompt | one of the looks that come with `one`: `one prompt <prompt>`. Anything else, in the person's own `~/.config/one/starship.toml`: see "Prompt" below |
| aliases, functions, variables without a secret | `~/.config/one/shell.zsh`, below the line that loads `defaults/shell.zsh`, if `~/.zshrc` loads it, or else `~/.zshrc` |
| keys, tokens, passwords | `~/.zshrc`, never `~/.config/one/`: see below |
| herdr: keys, sidebar and so on | `~/.config/herdr/config.toml`, but not its `[theme]` tables |
| Neovim | `~/.config/nvim/`: plugins in `lua/plugins/`, the rest in `lua/config/`. If its `init.lua` loads `one/defaults/nvim/init.lua`, leave that line |
| Vim, Helix | `~/.vimrc`, below what is there; `~/.config/helix/config.toml` |
| git | `~/.config/git/config`, below the include. Name, email and what is only for this machine: `~/.gitconfig` |
| Ghostty | `~/.config/ghostty/config.ghostty`, or whichever is there of `~/.config/ghostty/config` and those two names in `~/Library/Application Support/com.mitchellh.ghostty/`. If there are several, it reads that folder last, and the last one wins. Leave the line `theme = one-terminal` |
| tmux | `~/.config/tmux/tmux.conf`, below the line that loads ours, or `~/.tmux.conf` if there is one |
| btop, fastfetch | `~/.config/btop/btop.conf` with btop closed, as it writes it when it ends; `~/.config/fastfetch/config.jsonc` |
| the color of the person's messages in Heel's sessions | `~/.config/heel/settings.md`, the line `Message color`. If `~/.claude/co-herdr` is a folder and no link, Heel reads the one in there |
| tools and apps to install | `~/.config/one/tools`: one Homebrew name on a line, `#` starts a comment |
| theme | none by hand: see [themes.md](themes.md) |
| font, text size | none by hand: see [fonts.md](fonts.md) |
| which editor opens | none by hand: see [editors.md](editors.md) |
| which terminal app | none by hand: see [terminals.md](terminals.md) |

A file that is still as `one` put it there isn't sent, and gets replaced by an update of `one`. Once it's changed, it's the person's. These sync by themselves then: all in `~/.config/one/` that isn't hidden, `~/.config/nvim/` without what Neovim makes on each machine, and herdr's `config.toml` without its `[theme]` tables. So do the files for git, tmux, Ghostty, Vim, Helix, fastfetch and Heel, if `one` started them here. Any other file in the table syncs only after `one add <file>`. Never `~/.zshrc` and `~/.gitconfig`: these stay with each machine. Don't suggest `btop.conf`: btop rewrites it. A change is on the others only after it is sent and they get it: see [sync.md](sync.md). A change to a file that doesn't sync stays on this machine: say so. `one diff` names what it left out, such as a folder that is a link.

If there is no such file yet, make it. If it is a link, another dotfiles tool may own the file: change what it points to, and tell the person.

## Keys and passwords

They stay on this machine: `one` leaves `~/.zshrc` to each machine. Don't ask for the value, and don't write it yourself, as it would stay in this chat. Give the person the line to put into `~/.zshrc` in their own editor, such as `export OPENAI_API_KEY='...'`, and tell them that each machine needs its own.

If `~/.zshrc` is a link, another tool may sync it. Then the line goes into `~/.zshrc.local`, readable only by them (`chmod 600`), and `~/.zshrc` loads that.

To see whether it's there, look for the name only: `grep -nEo '^ *export OPENAI_API_KEY=' ~/.zshrc`.

## Never change

`one` or another program writes these:

- the line or section in `~/.zshrc` that names `one` or one-terminal
- the `[theme]` tables in herdr's `config.toml`
- everything in `~/.local/share/one/`. What comes with `one` is in `defaults/` there, and each update replaces it: change the person's file from the table instead, which wins
- `~/.config/ghostty/themes/one-terminal`
- `theme`, `font`, `font-size`, `prompt`, `editor` and `terminal-app` in `~/.config/one/`, and everything in `~/.local/state/one/`
- `~/.claude/themes/heel-theme.json`, which is Heel's
- `~/.config/helix/themes/one-terminal.toml`
- Terminal's profiles that begin with `One `

## How to

- **Before:** look at what is there, and change only what was asked. Copy the file with `cp -p` to `~/.local/state/one-before/` first (`mkdir -p -m 700`), under a new name with the time in it. Never beside the file: what is in `~/.config/one/` gets synced.
- **After:** show the difference with `diff -U0`, as the lines around a change may have keys in them, and tell the person where the copy is. Put a new line beside similar ones, not at the end: a last line without a line break would show up as changed too.
- **Search shell files for names, don't print them:** `grep -nEo '^ *(alias|export) [^=]*' ~/.zshrc` leaves the values out, which may have keys in them.
- **Prompt:** first see whether one of the looks is what they want: `one prompt` says what each has. If `prompt_file` in `one prompt --json` isn't null, that file is the person's own and wins, so no look shows until it's moved away: ask before you do that.
- **A prompt of their own:** change the file in `prompt_file`. If that is null, copy `~/.local/share/one/defaults/starship.toml`, the look in use, to `~/.config/one/starship.toml` and change the copy: new windows take it. A `format` with only the parts to keep makes it short, for example `format = "$directory$git_branch$git_status$character"`. Say what you took out. Check it with `STARSHIP_CONFIG=<file> starship prompt`, if starship is installed.
- **Shell files:** check with `zsh -n <file>`. New windows have the change; an open one needs `exec zsh`.
- **herdr:** `herdr server reload-config` has the open windows take it.
- **Ghostty:** check with `ghostty +validate-config`, or `/Applications/Ghostty.app/Contents/MacOS/ghostty +validate-config`. Its open windows take the change with Cmd-Shift-Comma.
- **Tools:** `one status --json` then has a new one in `missing_tools`. `one pull` installs it, after it has asked: see [sync.md](sync.md). Without syncing, `one init` does. A tool in `later_tools` needs no line: it comes when the person first types its name.
