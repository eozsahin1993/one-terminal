# Editors

What opens files: `n`, and `EDITOR` for git, herdr, Claude Code and all else that asks for one.

| Name | What it is |
|---|---|
| `lazyvim` | Neovim with LazyVim, which `one` starts with |
| `neovim` | Neovim without plugins, or with the person's own setup, if `~/.config/nvim` is theirs |
| `vim` | the Vim that macOS has |
| `helix` | Helix |
| `vscode`, `zed` | VS Code and Zed, in windows of their own. `EDITOR` has `--wait`, so git waits for them |

## Switch

1. Find the exact name in `one editor --json`, under `editors`. Another one, such as Cursor or Emacs, isn't in it: the person can have it as `EDITOR`, see below.
2. One that isn't on this machine yet gets installed with Homebrew: say so before you run it.
3. Run `one editor <editor>`. If it can't be installed, nothing has changed: say why.
4. New windows have it. An open one needs `exec zsh`, which only the person can type there.
5. Pass on what it says is left to do, such as a line for settings that are the person's own.

It changes this machine only. `one editor shared` goes back to the editor of all machines, or to LazyVim if there is none. An editor that was tried stays installed: `brew uninstall helix` takes Helix away again, for example.

LazyVim, Neovim, Vim and Helix have the colors of `one theme`. VS Code and Zed keep their own.

## The person's own setup

`one` never writes over `~/.config/nvim`, `~/.vimrc` or `~/.config/helix/config.toml`. If `~/.config/nvim` is theirs, `one editor lazyvim` says so and changes nothing: don't move that folder away unless they ask for exactly that.

Between `lazyvim` and `neovim` nothing in `~/.config/nvim` changes, and LazyVim's plugins stay. In `neovim`, the files in its `lua/` folder aren't loaded: what they want there goes below the first line of `init.lua`.

## If another editor opens

An `EDITOR` or `VISUAL` that the person has set wins, and `one editor` says so. To find the line, search for the name only: `grep -nE '^ *export (EDITOR|VISUAL)=' ~/.zshrc ~/.zprofile ~/.zshenv ~/.config/one/shell.zsh`. Git also has `core.editor`. Take such a line out only if they want that.

For an editor that isn't in the list, `export EDITOR='…'` goes into `~/.config/one/shell.zsh`, below the line that loads ours. If there is a "vi" in its name, zsh takes vi's keys in the next shell: `bindkey -e` on the same line keeps the usual ones.
