<h1 align="center">one-terminal</h1>

<p align="center">One command sets your Mac's terminal up, one theme colors all of it, and all your Macs stay the same.</p>

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="docs/pictures/window.webp">
    <img src="docs/pictures/themes-window.webp" width="100%" alt="A terminal window with herdr: Neovim with Rust code at the left, a chat with Claude Code at the right, a shell below. Every few seconds all of it changes to another theme: Tokyo Night, Gruvbox, Nord, Rosé Pine.">
  </picture>
  <sub>herdr, Neovim, Claude Code and the shell, in four of the 49 themes</sub>
</p>

`one` doesn't build a terminal. It takes good tools that are there, such as [Ghostty](https://ghostty.org), [herdr](https://herdr.dev) and [starship](https://starship.rs), and sets them up to fit together. You choose the parts, and `one` keeps them the same on all your Macs.

## Install

For macOS. There is no release yet: until then, Rust builds it from the source. If you don't have Rust: `brew install rust`.

```sh
cargo install --locked --root ~/.local --git https://github.com/eozsahin1993/one-terminal
~/.local/bin/one init
```

The same two lines again update it. If the first one says that a binary `one` already exists, you have put one there by hand: add `--force` to replace it. To remove it: `cargo uninstall --root ~/.local one-terminal`. That leaves your settings as they are: to undo those too, see [Undo](#undo) first.

`one init` first shows all that it would do, and asks.

## What you get

- **The terminal**: Ghostty for the windows, herdr for the panes, Neovim with [LazyVim](https://www.lazyvim.org), starship for the prompt and the font JetBrains Mono, with what their settings use: fzf, zoxide, eza, bat, ripgrep, fd and a few more. Only what is missing gets installed, with Homebrew.
- **Extras**: lazygit, btop, tmux and fastfetch, set up to fit in, and gh come when you first type their name. It asks, installs the tool, and runs it. So a new Mac is ready sooner.
- **Your own tools**: `one` brings no other utilities. Those that you want on all your Macs go into `~/.config/one/tools`, one Homebrew name on a line.
- **Settings for all of them**, ready to use. Files that you have already stay as they are, and what you set yourself wins. [All of it, and why](docs/defaults.md).
- **One theme for everything**, switched with one command. The font, the text size, the prompt, the editor and the terminal app too: each by itself, and the rest stays.
- **The same on every Mac**, through a private git repo of your own.
- **A skill for coding agents**, so you can also just ask: "make my prompt shorter, on all my Macs".

## On your first Mac

`one init` installs what is missing, starts the settings, and adds one section to your `~/.zshrc`. Nothing leaves the Mac. At the end it says where to go on: open Ghostty, and it has it all. To stay with Apple's Terminal, answer `a` when it asks. Then type `one` to make it all yours.

To share it with your other Macs, [make a private repo](https://github.com/new?name=one-terminal-live&visibility=private) with the name `one-terminal-live`, and leave it empty. Then:

```sh
one init <your GitHub name>
one push
```

## On every other Mac

Install `one`, and then:

```sh
one init <your GitHub name>
```

From then on, `one push` sends what you changed, and `one pull` gets it on the others. Not on GitHub? `one init <git address>` takes a repo on any server.

## The menu

<p align="center">
  <img src="docs/pictures/menu.webp" width="80%" alt="The menu in a terminal, with the list of themes. Each row has a name and the theme's colors. Beside the list is a piece of code in the theme that is picked.">
</p>

`one` alone opens it: your theme, font, text size, prompt, editor and terminal app, each to look at and to switch, and whether this Mac is up to date. The arrow keys move, or `j` and `k`. Enter picks, and Esc goes back. In a long list, type a part of a name to find it.

It does nothing that the commands below don't do, and says which one it is.

## Commands

| Command | What it does |
|---|---|
| `one` | opens the menu |
| `one init` | sets this Mac up. Safe to run again |
| `one status` | says how this Mac differs from the others |
| `one theme` | lists the themes. `one theme nord` switches to one |
| `one font` | lists the fonts. `one font hack` switches to one, `one font size 14` sets the text size |
| `one prompt` | lists the looks of the prompt. `one prompt blocks` switches to one |
| `one editor` | lists the editors. `one editor helix` switches to one |
| `one terminal` | lists the terminal apps. `one terminal ghostty` switches to Ghostty |
| `one tools` | gets all the extras at once, such as before you go offline. Else each comes when you first type its name |
| `one diff` | shows what you changed here |
| `one push` | shows that, asks, and sends it to your other Macs |
| `one pull` | shows what is new from them, asks, and gets it |
| `one add <file>` | has one more file or folder go along. With `--only here`, no other Mac gets it |
| `one files` | lists what goes along, and which Macs have it |
| `one remove <file>` | has it go along no more. It stays where it is, on all your Macs |
| `one back` | undoes the last change |

Nothing runs in the background: things happen when you ask for them.

## Themes

<p align="center">
  <img src="docs/pictures/themes.webp" width="100%" alt="The same code in Neovim in six themes: tokyo-night, catppuccin, gruvbox, nord, rose-pine and everforest.">
</p>

`one theme gruvbox` changes herdr, your terminal app, your editor and your messages in Claude Code. Command line tools take the terminal's colors, so they follow. Open windows of Neovim and Ghostty follow at once, and those of Terminal too if you run it outside herdr. In herdr, Terminal has it from its next start.

All 49 are dark. They are the work of [their authors](themes/LICENSES.md), and only those with an open license are in here.

## Fonts

<p align="center">
  <img src="docs/pictures/fonts.webp" width="100%" alt="The same code in eight fonts: cascadia-code, comic-shanns, fira-code, hack, ibm-plex-mono, iosevka, monaspace and victor-mono.">
</p>

`one font fira-code` switches your terminal to another font, and installs it first if it isn't there. `one font size 14` makes the text larger or smaller. The theme stays as it is, and keeps both when you switch it.

There are 20, all with the icons that the prompt and Neovim use: 0xProto, Cascadia Code, Comic Shanns, Commit Mono, DejaVu, Fantasque, Fira Code, Geist Mono, Go Mono, Hack, IBM Plex Mono, Inconsolata, Iosevka, JetBrains Mono, Meslo, Monaspace, Mononoki, Roboto Mono, Source Code Pro and Victor Mono. They are the work of [their authors](fonts/LICENSES.md), all under open licenses, and come from [Nerd Fonts](https://www.nerdfonts.com) through Homebrew.

The font, the size, the theme and the terminal app are for the Mac you are on. `one push` asks whether to make them those of all your Macs, and `one font shared` goes back to the font of all.

A font that you tried stays installed. To take one away: `brew uninstall font-hack-nerd-font`.

## Prompt

<p align="center">
  <img src="docs/pictures/prompts.webp" width="100%" alt="The four prompts, each in a git repo and after a command that failed: two-lines, blocks, omarchy and plain.">
</p>

`one prompt blocks` switches the prompt, and `one prompt shared` goes back to the one of all your Macs. Open windows have it from their next prompt. All four are looks of [starship](https://starship.rs) in the terminal's own colors, so they fit any theme.

To make your own, start from the one in use: `cp ~/.local/share/one/defaults/starship.toml ~/.config/one/`. Your file wins over all of these from then on, in new windows, and syncs.

## Editors

`one editor` lists them, and `one editor vim` switches: `n` opens it then, and so do git, herdr, Claude Code and whatever else goes by `EDITOR`. One that isn't there gets installed first. New windows have it.

| | |
|---|---|
| `lazyvim` | Neovim with LazyVim, which `one` starts with |
| `neovim` | Neovim without plugins, or with your own setup if you have one |
| `vim` | the one that macOS has |
| `helix` | [Helix](https://helix-editor.com) |

All of them run inside the terminal, and have the colors of `one theme`. A setup of your own is never overwritten, and between LazyVim and plain Neovim your files and plugins stay where they are. For another editor, set `EDITOR` yourself: that wins, and only `n` stays with the one from here.

## Terminal app

A new Mac gets [Ghostty](https://ghostty.org), unless you say at `one init` that you stay with the Terminal that comes with macOS. If you have used `one` before, you keep the one that you have. To switch:

```sh
one terminal ghostty
one terminal apple
```

The first installs Ghostty if it isn't there, and gives it your theme, font and text size. From then on, all its open windows change at once when you switch one of them, also from within herdr. herdr, the shell and Neovim are the same in both.

If you have Ghostty already, your config stays yours: `one` adds one line at its end, which names a theme of its own, and what you set yourself wins. Take that line out, and `one` leaves Ghostty alone.

## Your own dotfiles

`one` can take the place of a dotfiles repo. Add what you want on all your Macs, a file or a whole folder:

```sh
one add ~/.inputrc
one add ~/notes
one push
```

- **A link** into your dotfiles folder: `one add` asks, and puts a plain copy in its place. The folder that it led to stays as it is.
- **Only for some Macs**: `one add ~/.claude/settings.json --only here`. To have it on another one as well, run `one add ~/.claude/settings.json` there, and `one pull`. `--everywhere` has it on all again. In a folder that all have, a file with a new name is a new file, so say it again for that one.
- **To see it all**: `one files`.
- **To take something out**: `one remove ~/notes`. It stays on each Mac, and just isn't kept the same any more.

A file that is only for some Macs is never put in place on the others. It is still in the same private repo, with the names of those Macs, and each Mac has a copy of that repo in `~/.local/share/one/`. So this keeps your settings apart, but it isn't a place for secrets. Update `one` on all your Macs before you use it: a version from before this doesn't know about it, and gets every file.

## What is synced, and what never leaves your Mac

Without a repo, nothing leaves it. With one, only what you changed or added goes there: in `~/.config/one/`, `~/.config/nvim/` and herdr's settings, in those of git, tmux, Ghostty, Vim, Helix, fastfetch and Heel if `one` started them, and what you `one add`. [The whole list](docs/decisions.md#sync).

- `~/.zshrc` and `~/.gitconfig` never go: they often have keys in them, and each Mac's own paths.
- `one push` shows what it would send, and asks. It stops at what looks like a key or a password. It knows the usual forms, not every secret, so do look.
- It refuses a repo that is public.
- `one` uses plain git, with the login that your Mac has already. It asks for no access to your GitHub, and keeps no token.

## Undo

- `one back` undoes the last change to your settings, and again the one before it.
- What `one` replaces, it first copies to `~/.local/state/one/kept/`.
- `~/.local/state/one/undo` lists what `one init`, `one tools`, `one editor` and `one terminal` did on this Mac, and how to undo each part.

## Good to know

- Only macOS for now.
- `one init` asks whether you want [Heel](https://github.com/eozsahin1993/herdr-heel), co-herdr before, which has Claude Code sessions work as a team. It is what brings the theme to Claude Code. Without it, all else works.
- To work on `one` itself: [docs/code.md](docs/code.md) says how it is built, `./check.sh` runs all checks, and [docs/decisions.md](docs/decisions.md) says what is decided and why.

## Thanks

To [Omarchy](https://github.com/omacom/omarchy), whose idea this brings to the Mac, and many of its settings. To [chezmoi](https://www.chezmoi.io), which puts the files in place, and to herdr, LazyVim and [aether.nvim](https://github.com/omacom/aether.nvim). To the authors of the themes and the fonts, to [Nerd Fonts](https://github.com/ryanoasis/nerd-fonts), and to [iTerm2-Color-Schemes](https://github.com/mbadolato/iTerm2-Color-Schemes), which collects them.

## License

[MIT](LICENSE). The [themes](themes/LICENSES.md) and [some of the settings](defaults/share/LICENSES.md) are the work of others, under open licenses of their own.
