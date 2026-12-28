---
name: one
description: Change this machine's terminal settings and run `one`, the command that keeps them the same on all of a person's machines. Use when the person asks to switch or list terminal themes, change their prompt, shell aliases, herdr, Neovim or command line tools, asks whether this machine is up to date or the same as the others, or wants a dotfile synced.
---

# one

`one` sets a machine's terminal up and keeps it the same as the person's other machines.

| Command | What it does |
|---|---|
| `one status --json` | how this machine differs from the others. Changes nothing |
| `one theme --json` | all themes, and the one in use. Changes nothing |
| `one theme <theme>` | switches to it, on this machine only. Read [themes.md](themes.md) first |
| `one theme shared` | goes back to the theme of all machines |
| `one --version` | which version this is |

`one status` and `one theme` say the same for people. `one help` lists all that this version can do. What isn't in it isn't built yet, even if `one status` names it: say so, and don't do its work by hand with git or chezmoi.

To change a setting, read [settings.md](settings.md) first: it says which file holds what.

## Is this machine up to date?

`one status --json` prints one line like this:

```json
{"theme":"nord","own_theme":"nord","shared_theme":"tokyo-night","missing_tools":[],"syncs":true,"changed":["tools"],"server":"reached","version":"compared","to_get":0,"to_send":0}
```

It is up to date if `server` is `reached`, `version` is `compared`, `to_get` and `to_send` are 0, and `changed` and `missing_tools` are empty.

- `syncs` is false: it isn't tied to other machines yet, so there is nothing to compare with. All after it is null.
- `server` is `wants-login`, `not-found` or `not-reached`: nobody can tell now, and the numbers are from the last time. Say that, not "up to date".
- `version` is anything but `compared`: it can't be compared, and the word says why.
- `changed`: files that were changed here and not sent.
- `own_theme`: a theme for this machine only. That is a choice, not a fault.

## Rules

- Never read or print a secret. Shell files often have keys in them: search them for the lines you need instead of printing them whole.
- Change the person's own files, never what `one` writes itself. settings.md lists both.
- Say which file you changed, and show the difference.
