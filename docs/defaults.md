# What comes with `one`

What someone gets without choosing anything. Three sources, and where they differ on the same thing, the first wins:

1. **The bash model** that `one` replaces: its look and feel is the default, as its user is happy with it.
2. **[Omarchy](https://github.com/omacom/omarchy)**, for what the model doesn't have: v4.6.3, commit `470ba00`. Its zsh options are from [omarchy-zsh](https://github.com/omacom/omarchy-zsh), commit `734b1d4`. How it sets up Neovim is from [omarchy-pkgs](https://github.com/omacom/omarchy-pkgs), commit `a2d6bab`.
3. The tools' own defaults.

Both of Omarchy's repos that something is taken from are MIT. Their notices come with the files, in `defaults/share/LICENSES.md`.

## Whose file is it

| In this repo | On the machine | Whose |
|---|---|---|
| `defaults/share/` | `~/.local/share/one/` | ours: each version of `one` replaces all of it |
| `defaults/home/` | the home folder | theirs: a start, written only where there is none, and never again |

`src/core/defaults.rs` has the list of both, for `one init`. It also says which other files mean that someone has their own already: any `~/.config/nvim`, or a `~/.tmux.conf`.

Theirs load ours first, so what is in theirs wins:

| Theirs | loads ours | Their own go |
|---|---|---|
| `~/.config/one/shell.zsh`, which `~/.zshrc` loads with one line | `shell.zsh`, `functions/` | below the line that loads ours. Only for one machine: `~/.zshrc` |
| `~/.config/nvim/init.lua` | `nvim/` | in `lua/plugins/` and `lua/config/` beside it |
| `~/.config/git/config` | `git.conf` | below the include, or in `~/.gitconfig` |
| `~/.config/tmux/tmux.conf` | `tmux.conf` | below the line that loads ours |
| `~/.config/starship.toml`, if they make one | in its place, `starship.toml` | there: copy ours to start from it |
| `~/.config/herdr/config.toml`, `~/.config/btop/btop.conf`, `~/.config/fastfetch/config.jsonc`, `~/.claude/co-herdr/settings.md` | nothing: these tools can't load a second file | anywhere in it. An update of `one` can't change these |

In the shell, what `~/.zshrc` has set before our line stays too: an alias, function or program of the same name, a prompt, completion, `EDITOR`, `BAT_THEME`. One exception: vi keys. zsh turns them on by itself when `EDITOR` is nvim, and ours turns them off again. Who wants them puts `bindkey -v` in `~/.config/one/shell.zsh`.

## What is taken

| | From | What |
|---|---|---|
| Prompt | **model**, not Omarchy | folder, branch, changes, time of long commands, on two lines. Omarchy's is one line, all cyan |
| `ls`, `cd` | **model**, not Omarchy | stay macOS's own. Omarchy makes `ls` eza, and `cd` jump to another folder if there is none of that name: both break scripts' and agents' expectations |
| `l` `ll` `la` `lt`, `n`, `lg` | **model**, not Omarchy | Omarchy's `lt` is long, its `n` opens the folder if no file is named, and it has `lsa` for `la` |
| fzf, zoxide | **model**; Omarchy sets nothing | the terminal's colors, list below the prompt; Ctrl-R, Ctrl-T, Alt-C; `z` |
| Neovim | **model**, not Omarchy | LazyVim with its defaults. Omarchy turns off relative line numbers, formatting on save and smooth scrolling, takes neo-tree for files, and makes the background see-through |
| herdr | **model**, not Omarchy | the narrow sidebar, names in the frames, plan limits at the right, no sounds or pop-ups. Omarchy's has tmux's keys (Ctrl-Space first) and no frames |
| btop | **model** | the terminal's colors. From Omarchy: vi keys |
| Claude Code | **model** | see below |
| `..` `...` `....`, `lta`, `g` `gcm` `gcam` `gcad`, `d` `t` `h`, `c` `cx` `cy` | Omarchy | as there. If the tool is missing, zsh names it |
| `ff` `eff` `sff`, `ga` `gd`, `fip` `dip` `lip` | Omarchy | find a file, git worktrees, ports over ssh |
| `hdl` `hdlm` `hsl`, `ic` `ix` `icx` | Omarchy | herdr tabs with Neovim, an agent and a shell |
| History, completion, arrow keys, man pages in color, `EDITOR` | Omarchy | 32768 lines, shared by all windows; Up searches for what is typed |
| git, tmux | Omarchy | all but the lines named below |
| fastfetch | Omarchy | its layout, with modules that macOS has |
| Neovim's theme | Omarchy | any theme from its colors, with aether.nvim. No news at the start |

## What is left out

| | Why |
|---|---|
| Window manager, bar, launcher, menus, installers, all `omarchy-*` commands | the desktop, and Linux |
| `open` | would hide macOS's |
| `r` for rails | hides zsh's own `r`, which repeats a command |
| `compress`, `decompress` | macOS has another `compress` |
| the `ssh` that connects again by itself | hides `ssh`, and may surprise |
| `ca` | starts an agent with all its checks off |
| `iso2sd`, `format-drive` | Linux disks, and they erase |
| `rsw` `lsw` `dsw` | need Linux's inotify |
| `a`, `mup`, `try`, `hds`, mise | tools that don't come with `one` |
| `tdl` `tdlm` `tsl` | tmux's version of `hdl` and the others. `ic` `ix` `icx` use herdr's |
| the hook that names herdr's tabs by folder | asks herdr at each new folder |
| git's `defaultBranch = master` | git's own setting decides |
| zsh's `CHASE_LINKS`, `EXTENDED_GLOB`, `NO_HASH_CMDS` | change what paths and `^` mean, or are slow |
| lazygit, eza, ripgrep, fd | Omarchy has no settings for them |

## What differs on macOS

- `sff`, `lip` and `gd` are written anew: they used Linux's `find` and `pgrep`, and `gum`. `gd` also shows what would be lost before it asks.
- Neovim uses macOS's clipboard by itself, so Omarchy's own code for that isn't needed.
- tmux: the Alt keys need Terminal's "Use Option as Meta key". It's off, as many keyboards type @ or [ with Option. All of them also have a key after the prefix. macOS may use Ctrl-Space to switch keyboards: Ctrl-B works too.
- Homebrew's folder goes on the `PATH` if no profile has put it there.

## Neovim

**The first start** needs the network and git. It gets lazy.nvim and 33 plugins, then builds 24 parsers and gets two formatters in the background: about 7 seconds in all on a fast line with an M4, 140 MB in `~/.local/share/nvim`. Without a network it says so, opens as plain Neovim, and tries again at the next start.

**Versions** are those in `defaults/share/nvim/lazy-lock.json`, which the first start copies to `~/.config/nvim/`. From then on that copy is the person's: `:Lazy update` gets newer versions, an update of `one` doesn't.

**Themes:** `one theme` writes `~/.local/state/one/nvim.lua`, and open windows follow. The Tokyo Nights and Catppuccins are drawn by the plugins that LazyVim has anyway. The other 43 are drawn by [aether.nvim](https://github.com/omacom/aether.nvim) from the theme's own colors, as Omarchy does. Neovim needs a terminal with 24-bit color: macOS's Terminal has it since macOS 26.

Who has a Neovim setup of their own keeps it, and `one theme` leaves it alone.

## Claude Code

`one` changes none of its settings. co-herdr does this:

- With `Message color: theme`, the sessions that co-herdr starts get a theme that fits herdr's, and lines of at most 90 characters. It hands both over at the start, and writes `~/.claude/themes/co-herdr-theme.json`. A `claude` or `cx` that someone starts by hand looks as before, unless they pick that theme in `/config`.
- Its installer links its skills into `~/.claude/skills`, its colors into `~/.claude/themes` and its own files into `~/.claude/co-herdr`.
- `herdr integration install claude`, which co-herdr asks for, adds a hook to `~/.claude/settings.json`.

## Time

A new shell takes 42 ms with all of it and 19 ms with nothing, on an M4 Pro: 24 ms more. It would be 49 ms more if fzf, starship and zoxide were asked for their shell lines each time: these are kept in `~/.cache/one/`, until the tool changes.
