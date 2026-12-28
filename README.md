# one-terminal

One terminal on every machine, with one command, `one`: your tools, theme, prompt and settings, the same everywhere, kept in sync with git.

## Install

Not released yet: none of these works before the first release. On a new Mac, with nothing else on it:

```sh
curl -fsSL https://github.com/OWNER/one-terminal/releases/latest/download/install.sh | sh && ~/.local/bin/one init
```

The first half puts `one` in `~/.local/bin`, without sudo, and changes no file of your shell. Run it again to update. For a certain version, end it with `| sh -s -- 0.1.0`. To read it first: [packaging/install.sh](packaging/install.sh).

Or with npm, `npm install -g @OWNER/one-terminal`, or Homebrew, `brew install OWNER/tap/one-terminal`. Pick one of the three. Then: `one init`.

`one init` sets the Mac up. It shows what it would do, and asks, also before it runs Homebrew's own installer where Homebrew is missing. Nothing leaves the machine, unless you give it a private git repo of your own: `one init <your GitHub name>` takes the one that is named `one-terminal-live`.

## More

What it is meant to become: [docs/decisions.md](docs/decisions.md). The skill that tells coding agents how to use it: [skills/one](skills/one/SKILL.md). How the code is laid out: [docs/code.md](docs/code.md).

The colors of the themes are the work of others, under open licenses: [themes/LICENSES.md](themes/LICENSES.md).
