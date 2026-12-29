# Fonts

One font and one text size for the terminal app, whatever the theme. All fonts have the icons that prompts and Neovim use (Nerd Fonts), and an open license. JetBrains Mono comes with `one`.

## Switch

1. Find the exact name in `one font --json`, under `fonts`. If the person's word fits several, ask.
2. A font that isn't on this machine yet gets installed with Homebrew: say so before you run it.
3. Run `one font <font>`, or `one font size <number>` for the size: a whole number from 8 to 40. In macOS's Terminal, a font, a size or a theme that is new there opens a window: that is how it gets its profile. In Ghostty, all open windows have it at once.
4. Pass on what it says is left for the person to do, such as choosing the profile in a window that was open. If the font can't be installed, nothing has changed: say why.

Both change this machine only, and switching the theme keeps them. `one font shared` goes back to the font of all machines, or to JetBrains Mono if there is none. `one font size shared` does the same for the size, if there is one for all machines.

Only the font that is in use has to be there. A font that was tried stays installed: `brew uninstall font-hack-nerd-font` takes Hack away again, for example.

Don't change the font in one of Terminal's profiles that begin with `One `: the next switch makes a new profile.

## If the font is gone

`one status` names it under the missing tools. Until it's back, the terminal has JetBrains Mono. `one font <font>` with its name installs it again.

## Another font

The list is built into the program, so a new font is a change to the program, not to someone's settings. In a clone of the one-terminal repo, `fonts/fonts.txt` says what a line needs, and `fonts/LICENSES.md` has the license of each. It has to be in Homebrew as `font-…-nerd-font`, under an open license.
