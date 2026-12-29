# Themes

One theme sets the colors of herdr, the terminal app, and Claude Code's messages through co-herdr. All are dark.

## Switch

1. Find the exact name in `one theme --json`, under `themes`. If the person's word fits several, such as "catppuccin", take the one with just that name, or else ask.
2. Run `one theme <theme>`. In macOS's Terminal, a theme that is new there opens a window: that is how it gets its profile. In Ghostty, all open windows have it at once.
3. Pass on what it says is left for the person to do, such as choosing the profile in a window that was open. If it fails for one app, the others have switched all the same: say which one failed, and why.

It changes this machine only. `one theme shared` goes back to the theme of all machines, if there is one.

Don't set colors in an app's own settings: the next switch would write over them.

## Add one

The themes are built into the program, so a new one is a change to the program, not to someone's settings. In a clone of the one-terminal repo:

1. It has to be dark, in [mbadolato/iTerm2-Color-Schemes](https://github.com/mbadolato/iTerm2-Color-Schemes), and under a license of its own author that lets anyone pass it on. No license, no theme.
2. Add a line `name | Scheme` to `themes/themes.txt`, in order of the names, and the author's license to `themes/LICENSES.md`.
3. Run `themes/import.sh <clone of iTerm2-Color-Schemes>`, which fills in the colors, then `cargo test`.
