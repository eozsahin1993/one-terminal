# Terminal apps

The app that the windows are in: `apple` is the Terminal that comes with macOS, `ghostty` is [Ghostty](https://ghostty.org). herdr, the shell and Neovim are the same in both. A new Mac gets Ghostty at `one init`, unless the person answers `a` there. A Mac that had `one` before stays with what it has.

## Switch

1. Find the exact name in `one terminal --json`, under `terminals`.
2. If Ghostty isn't on this machine yet, it gets installed with Homebrew: say so before you run it.
3. Run `one terminal ghostty`. It changes this machine only. Ghostty gets the theme, the font and the text size that are in use.
4. Tell the person how to open it, as `one` says. Don't open it for them: their session stays in the window that they are in. The first time, macOS asks them if they want to open it.

`one terminal apple` goes back. Ghostty stays installed: `~/.local/state/one/undo` says how to take it away. `one terminal shared` goes back to the one of all machines.

## What differs

- **Ghostty**: a new theme, font or text size is in all open windows at once, also when `one` runs in herdr. A window whose text someone made larger or smaller by hand keeps that size.
- **Terminal**: only windows outside herdr change at once. In herdr, it has it from its next start.
- With `ghostty` chosen, `one` leaves Terminal as it is, unless it runs in one of its windows.
- Who has Ghostty already gets the theme there too, whichever app is chosen.

## Ghostty's settings

They are the person's: see [settings.md](settings.md). `one` writes only a theme of its own, `~/.config/ghostty/themes/one-terminal`, and their config has one line that names it: `theme = one-terminal`. What they set themselves wins over it, colors too. Without that line, `one` leaves Ghostty alone. To have it back, put the line there again, and run `one theme <theme>`.

On a server that has never heard of Ghostty, programs may say `unknown terminal type` after `ssh`. The line `shell-integration-features = ssh-env,ssh-terminfo` in their config takes care of it.
