# What comes with `one`

What someone gets without choosing anything. Three sources, and where they differ on the same thing, the first wins:

1. **The bash model** that `one` replaces: its look and feel is the default, as its user is happy with it.
2. **[Omarchy](https://github.com/omacom/omarchy)**, for what the model doesn't have: v4.6.3, commit `470ba00`. Its zsh options are from [omarchy-zsh](https://github.com/omacom/omarchy-zsh), commit `734b1d4`. How it sets up Neovim is from [omarchy-pkgs](https://github.com/omacom/omarchy-pkgs), commit `a2d6bab`.
3. The tools' own defaults.

All three of these repos are MIT. Their notices come with the files, in `defaults/share/LICENSES.md`.

## Whose file is it

| In this repo | On the machine | Whose |
|---|---|---|
| `defaults/share/` | `~/.local/share/one/defaults/` | ours: each version of `one` replaces all of it. Only this folder: the setup's own repo is beside it |
| `defaults/home/` | the home folder | a start, written only where there is none. Ours until the person changes it, and then theirs: see "Whose is it now" |

`src/core/defaults.rs` has the list of both, for `one init`. `one pull` replaces ours too, once there is a new version of `one`. It also says which other files mean that someone has their own already: any `~/.config/nvim`, or a `~/.tmux.conf`.

### Whose is it now

A start that nobody has changed is replaced when `one` gets a new version of it, by `one pull` or `one init`, and is never sent to the setup repo. For that, `~/.local/state/one/defaults/<path>` has the file as `one` put it on this machine last, by whichever version. A file that is the same as that, or as this version of `one` has it, is ours. Whoever goes back to an older text has chosen that, so it's theirs. herdr's theme doesn't count, as `one` writes it. Any other text is the person's, and stays.

- `~/.config/nvim/lazy-lock.json`, which Neovim copies from ours, is treated the same. `:Lazy restore` in Neovim then gets the plugins in these versions.
- btop writes its file anew each time it ends, so it soon counts as changed. It never syncs by itself, nor does `~/.gitconfig`.
- `theme`, `font`, `font-size`, `prompt`, `editor` and `terminal-app` in `~/.config/one/` are choices, and always the person's.

Theirs load ours first, so what is in theirs wins:

| Theirs | loads ours | Their own go |
|---|---|---|
| `~/.config/one/shell.zsh`, which `~/.zshrc` loads with one line | `shell.zsh`, which loads `start.zsh` and `functions/` | below the line that loads ours. Only for one machine: `~/.zshrc` |
| `~/.config/nvim/init.lua` | `nvim/` | in `lua/plugins/` and `lua/config/` beside it. With plain Neovim: below the line that loads ours |
| `~/.vimrc`, only with `one editor vim` | `vim/` | below the line that loads ours |
| `~/.config/git/config` | `git.conf` | below the include. Name, email and what is only for this machine: `~/.gitconfig`, which `one` starts too, so that `git config --global` writes there |
| `~/.config/tmux/tmux.conf` | `tmux.conf` | below the line that loads ours |
| `~/.config/ghostty/config.ghostty`, only where Ghostty is | the theme `one-terminal`, which `one theme` writes. No other setting: Ghostty's own defaults are fine | anywhere in it: Ghostty reads a theme before all else |
| `~/.config/one/starship.toml` or `~/.config/starship.toml`, if there is one | in its place, `starship.toml`, which `one prompt` writes | there: copy ours to start from it. The first one syncs. `one prompt` changes nothing then, and says so |
| `~/.config/herdr/config.toml`, `~/.config/btop/btop.conf`, `~/.config/fastfetch/config.jsonc`, `~/.config/heel/settings.md`, which is Heel's, and `~/.config/helix/config.toml` with `one editor helix` | nothing: these tools can't load a second file. Helix takes its theme from one | anywhere in it. From then on, an update of `one` doesn't change that file |

In the shell, whatever someone has set wins, before our line or after it:

- A name, key, prompt or setting that is taken stays. What is as macOS sets it counts as not set.
- Our short commands are functions, as zsh can't read someone's own function by the name of an alias.
- Folders go on the `PATH` only if they aren't there, after theirs and before the system's.
- zsh can't show that someone turned an option off, or chose vi keys. So ours turns no option on, and leaves the keymap as it is. `~/.config/one/shell.zsh` lists the ones of Omarchy's that are worth having, each with a `#` before it.
- An `EDITOR` that someone has set stays. Else ours sets it to what `one editor` has. If that isn't installed, as after a `one pull` without it, it's Neovim until then, or macOS's Vim. `n` opens the same.
- zsh takes vi's keys if `EDITOR` or `VISUAL` has "vi" in it, as `nvim` has. It looks when it starts, so the shell that sets `EDITOR` keeps its keys, but each one inside it would have vi's. There ours goes back to the usual ones, and takes the keys along that macOS and `~/.zshrc` have set by then. Not for those who chose vi's: the first shell had them too, or `~/.zshrc` says so. If a file that it loads says so, and only since that shell was opened, it takes a new window.
- tmux goes by `EDITOR` too. Ours keeps the usual keys on its command line, and has vi's for copying, as before. A `tmux.conf` that doesn't load ours gets vi's for both, unless it has `set -g status-keys emacs` and `setw -g mode-keys emacs`.
- Ours is read with zsh's own options and without aliases, whatever theirs are.

Three things can't be told from our side, if they come **after** our line: `BAT_CONFIG_PATH` with a theme in that file needs `unset BAT_THEME`, `FZF_DEFAULT_OPTS_FILE` needs `unset FZF_DEFAULT_OPTS`, and `autoload` of a function with one of our names needs its folder in front, as in `fpath=(~/functions $fpath)`.

Which of them sync, and which stay on each machine: "What syncs by itself" in [decisions.md](decisions.md).

## What is taken

| | From | What |
|---|---|---|
| Prompt | **model**, not Omarchy | folder, branch, changes, time of long commands, on two lines. Omarchy's is one line, all cyan: `one prompt omarchy` |
| `ls`, `cd` | **model**, not Omarchy | stay macOS's own. Omarchy makes `ls` eza, and `cd` jump to another folder if there is none of that name: both break scripts' and agents' expectations |
| `l` `ll` `la` `lt`, `n`, `lg` | **model**, not Omarchy | Omarchy's `lt` is long, its `n` opens the folder if no file is named, and it has `lsa` for `la` |
| fzf, zoxide | **model**; Omarchy sets nothing | the terminal's colors, list below the prompt; Ctrl-R, Ctrl-T, Alt-C; `z` |
| Neovim | **model**, not Omarchy | LazyVim with its defaults. Omarchy turns off relative line numbers, formatting on save and smooth scrolling, takes neo-tree for files, and makes the background see-through |
| herdr | **model**, not Omarchy | the narrow sidebar, names in the frames, plan limits at the right, no sounds or pop-ups. Omarchy's has tmux's keys (Ctrl-Space first) and no frames |
| btop | **model** | the terminal's colors. From Omarchy: vi keys |
| Claude Code | **model** | see below |
| `..` `...` `....`, `lta`, `g` `gcm` `gcam` `gcad`, `d` `t` `h`, `c` `cx` `cy` | Omarchy | as there, but see [Agents](#agents). If the tool is missing, zsh names it |
| `ff` `eff` `sff`, `ga` `gd`, `fip` `dip` `lip` | Omarchy | find a file, git worktrees, ports over ssh |
| `hdl` `hdlm` `hsl`, `ic` `ix` `icx` | Omarchy | herdr tabs with the editor, an agent and a shell |
| History, completion, arrow keys, man pages in color | Omarchy | 32768 lines; Up searches for what is typed |
| git, tmux | Omarchy | all but the lines named below. That `git pull` rebases is in `~/.config/git/config` itself, so that it's seen, and easy to take out |
| fastfetch | Omarchy | its layout, with modules that macOS has |
| Neovim's theme | Omarchy | any theme from its colors, with aether.nvim. No news at the start |
| `EDITOR` | Omarchy | Neovim, or what `one editor` has. `eff` and `hdl` open it too |

The font is JetBrains Mono, as in the bash model, with the icons of Nerd Fonts, and its size is the one that Terminal has already. `one font` has 19 more. Only the one that is picked gets installed.

## Which tools come with it

**The terminal** comes at once, with `one init`: the window, the font, the prompt, the shell, the panes and the editor, and what our settings for those use.

| | What for |
|---|---|
| Ghostty, or the terminal app that is there | the window |
| `font-jetbrains-mono-nerd-font` | the font |
| `starship` | the prompt |
| `fzf`, `zoxide`, `eza`, `bat`, `fd`, `ripgrep`, `jq` | what our lines for the shell and LazyVim use |
| `herdr`, and Heel after a question of its own | the panes |
| `neovim`, `tree-sitter-cli` | the editor. Others only with `one editor` |
| `chezmoi` | `one` itself, to put the files in place |

**Extras** are tools that work without the rest, and that `one` has settings or a look for, or that Heel needs. Their settings are there from the start, and each tool comes when someone first types its name, or a short command for it such as `lg` or `t`:

| | About | From | What | What `one` has for it |
|---|---|---|---|---|
| `gh` | 14 MB | model | GitHub | nothing: Heel needs it |
| `lazygit` | 8 MB | model, Omarchy | git, on the whole screen | `lg`, and the theme through the terminal's colors |
| `btop` | 1 MB | model, Omarchy | what the Mac is busy with | the terminal's colors, vi keys |
| `fastfetch` | 1 MB | Omarchy | what Mac it is | Omarchy's layout |
| `tmux` | 5 MB | Omarchy | panes and sessions | Omarchy's keys and look, `t` |

**Nothing else.** General utilities that only happen to run in a terminal aren't ours. Who wants them has them in `~/.config/one/tools`.

So an extra comes:

```
~ ❯ btop
btop isn't here yet: about 1 MB, with Homebrew. Install it now? [y/n]
```

- After a yes it gets installed, and then runs as it was typed. After a no, nothing happens, and the next time asks again.
- Only in a terminal where someone can answer. In a script, a pipe or `$(…)`, zsh says `command not found`, as always.
- Whoever has a `command_not_found_handler` of their own keeps it. Then `one tools btop` does the same.
- `one tools` gets all of them at once.
- A tool that is in `~/.config/one/tools` is no extra: it comes with `one init` or `one pull`. `gh` comes with Heel, whose skills run it by themselves.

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
| mise, `tldr`, `dust`, `lazydocker` | general utilities: see [Which tools come with it](#which-tools-come-with-it) |
| `a`, `mup`, `try`, `hds` | tools that don't come with `one` |
| `tdl` `tdlm` `tsl` | tmux's version of `hdl` and the others. `ic` `ix` `icx` use herdr's |
| the hook that names herdr's tabs by folder | asks herdr at each new folder |
| git's `defaultBranch = master` | git's own setting decides |
| git's `diff.mnemonicPrefix` | scripts and agents look for `a/` and `b/` in a diff |
| git's `rerere.autoupdate` | adds a file that git solved by itself, before anyone has looked at it |
| History shared by all windows, `cd` by a folder's name alone, and zsh's other options | see above: the person turns them on |
| zsh's `CHASE_LINKS`, `EXTENDED_GLOB`, `NO_HASH_CMDS` | change what paths and `^` mean, or are slow |
| lazygit, eza, ripgrep, fd | Omarchy has no settings for them |

## What differs on macOS

- `sff`, `lip` and `gd` are written anew: they used Linux's `find` and `pgrep`, and `gum`. `gd` also shows files that aren't committed, ignored ones too, and commits that are on no other branch, before it asks. It then removes both by force. `dip` and `lip` only see what `fip` started.
- Neovim uses macOS's clipboard by itself, so Omarchy's own code for that isn't needed.
- tmux: the Alt keys need Terminal's "Use Option as Meta key". It's off, as many keyboards type @ or [ with Option. All of them also have a key after the prefix. macOS may use Ctrl-Space to switch keyboards: Ctrl-B works too.
- Homebrew's folder goes on the `PATH` if no profile has put it there.

## Neovim

**The first start** needs the network and git. It gets lazy.nvim and 33 plugins, then builds 24 parsers and gets two formatters in the background: about 7 seconds in all on a fast line with an M4, 140 MB in `~/.local/share/nvim`. Without a network it says so, opens as plain Neovim, and tries again at the next start.

**Versions** are those in `defaults/share/nvim/lazy-lock.json`, which the first start copies to `~/.config/nvim/`. As long as that copy is as `one` has it, an update of `one` brings its newer list, and `:Lazy restore` gets the plugins in these versions. After a `:Lazy update` it's the person's: it syncs, and no update of `one` touches it.

**Themes:** `one theme` writes `~/.local/state/one/nvim.lua`, and open windows follow. The Tokyo Nights and Catppuccins are drawn by the plugins that LazyVim has anyway. The other 43 are drawn by [aether.nvim](https://github.com/omacom/aether.nvim) from the theme's own colors, as Omarchy does. Neovim needs a terminal with 24-bit color: macOS's Terminal has it since macOS 26.

Who has a Neovim setup of their own keeps it, and `one theme` leaves it alone.

**Without LazyVim:** `one editor neovim`. The same `init.lua` then loads only the theme's colors, no plugins, and nothing from `lua/plugins/` and `lua/config/`. All of it stays there, with the plugins and their versions, for the way back.

## Other editors

`one editor` has Vim and Helix too, and installs the one that is picked. macOS has Vim.

- **Vim** gets a `~/.vimrc` if there is none: Vim's own `defaults.vim`, with the colors for code, which macOS turns off, and the theme. It's the same colorscheme as in plain Neovim, `defaults/share/vim/colors/one-terminal.vim`. Without 24-bit color it has the terminal's 16.
- **Helix** gets a `~/.config/helix/config.toml` if there is none, with nothing but the theme. An open one takes a new theme with `:config-reload`.
- Someone's own settings for Vim or Helix stay as they are. A `~/.vim/vimrc` that comes with the setup takes the place of our `~/.vimrc`, as Vim would read only ours otherwise. Settings that are only for other machines don't count: this one has ours then, as if there were none. `one editor` says which line gives them the theme.

## Agents

`c`, `cx` and `cy` start opencode, Claude Code and Codex as they start by themselves. Omarchy's start them in a mode that asks less (`--auto`, `--permission-mode auto`, `--approve-for-me`): nobody gets that here without having chosen it. To choose it, put this in `~/.config/one/shell.zsh`, below our line:

```zsh
cx() { claude --permission-mode auto "$@" }
```

The bash model has none of the three. The sessions that Heel starts have a setting of their own for this, `Permissions`, and its default is `auto`.

## Claude Code

`one` changes none of its settings. Heel does this:

- With `Message color: theme`, the sessions that Heel starts get a theme that fits herdr's, and lines of at most 90 characters. It hands both over at the start, and writes `~/.claude/themes/heel-theme.json`. A `claude` or `cx` that someone starts by hand looks as before, unless they pick that theme in `/config`.
- Its installer links its skills into `~/.claude/skills`, its colors into `~/.claude/themes`, its command into `~/.local/bin` and its own files into `~/.config/heel`. Up to version 0.3, when it was co-herdr, these were in `~/.claude/co-herdr`. Where that was, it is a link to the new folder since.
- `herdr integration install claude`, which Heel asks for, adds a hook to `~/.claude/settings.json`.

## Time

A new shell takes 47 ms with all of it and 18 ms with nothing, on an M4 Pro: 29 ms more. It would be 49 ms more if fzf, starship and zoxide were asked for their shell lines each time: these are kept in `~/.cache/one/`, until the tool changes.
