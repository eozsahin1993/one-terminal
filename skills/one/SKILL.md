---
name: one
description: Change this machine's terminal settings and run `one`, the command that keeps them the same on all of a person's machines. Use when the person asks to switch or list terminal themes, fonts, prompts or editors, move to Ghostty or back to Apple's Terminal, change the text size, their prompt, shell aliases, herdr, Neovim or command line tools, or set a shell variable or an API key, asks whether this machine is up to date or the same as the others, or wants a dotfile synced, on all machines or only on some.
---

# one

`one` sets a machine's terminal up and keeps it the same as the person's other machines.

| Command | What it does |
|---|---|
| `one` | a menu to look at all this and to switch it, for people: tell them of it if they want to choose for themselves. Without a terminal, as you have it, it prints the help |
| `one status`, `one status --json` | how this machine differs from the others. Changes nothing |
| `one diff` | what was changed here and not sent. Changes nothing |
| `one files` | what is synced, and which machines have it. Changes nothing |
| `one add <file>` | syncs one more file or folder from now on. Read [sync.md](sync.md) before this and all below |
| `one add <file> --only here` | the same, but no other machine gets it. If it was for all, it no longer is |
| `one add <file> --only <machines>` | only these have it, by the names in `one files`, with commas between them |
| `one add <file> --everywhere` | all machines have it again |
| `one remove <file>` | syncs it no more. It stays where it is, on all machines |
| `one push --show` | what would be sent to the person's private repo, and so to all their machines, with a code. Changes nothing |
| `one push --yes <code>` | sends exactly that |
| `one pull --show` | what is new from the other machines, with a code. Changes nothing |
| `one pull --yes <code>` | takes over exactly that |
| `one push`, `one pull` | the same for people: they show it, and ask in the terminal |
| `one back` | undoes the last change, on this machine only |
| `one theme`, `one theme --json` | all themes, and the one in use. Changes nothing |
| `one theme <theme>` | switches to it, on this machine only. Read [themes.md](themes.md) first |
| `one theme shared` | goes back to the theme of all machines |
| `one font`, `one font --json` | all fonts, the one in use, and the text size. Changes nothing |
| `one font <font>` | switches to it, on this machine only, and installs it first if it isn't here. Read [fonts.md](fonts.md) first |
| `one font size <number>` | sets the text size, on this machine only |
| `one font shared`, `one font size shared` | goes back to the font, or the size, of all machines |
| `one prompt`, `one prompt --json` | the looks of the prompt, and the one in use. Changes nothing |
| `one prompt <prompt>` | switches to it, on this machine only. Open windows have it from their next prompt. Read "Prompt" in [settings.md](settings.md) first |
| `one prompt shared` | goes back to the prompt of all machines |
| `one editor`, `one editor --json` | the editors to choose from, and the one in use. Changes nothing |
| `one editor <editor>` | switches to it, on this machine only: what `n` opens, and `EDITOR` for git and the like. Installs it first if it isn't here. Read [editors.md](editors.md) first |
| `one editor shared` | goes back to the editor of all machines |
| `one terminal`, `one terminal --json` | the terminal apps to choose from, and the one in use. Changes nothing |
| `one terminal <terminal>` | switches to it, on this machine only, and installs it first if it isn't here. Read [terminals.md](terminals.md) first |
| `one terminal shared` | goes back to the terminal app of all machines |
| `one init` | sets a new machine up: installs what is missing, starts the settings, puts one section into `~/.zshrc`. It shows it all and asks, so only the person can run it, in a terminal. Safe to run again |
| `one init <repo>` | the same, and ties the machine to the person's private setup repo: their GitHub name, for `one-terminal-live` there, or any git address |
| `one init --ssh <name>` | the same with a GitHub name, over SSH |
| `one tools` | gets the tools that else come when the person first types their name: `later_tools` in `one status --json`. It asks, so only the person can run it, in a terminal |
| `one tools <tool>` | only this one |
| `one --version` | which version this is |

With `--json` it's for you, without it for people. `one help` lists all that this version can do. What isn't in it isn't built yet, even if `one status` names it: say so, and don't do its work by hand with git or chezmoi.

To change a setting, read [settings.md](settings.md) first: it says which file holds what.

## Is this machine up to date?

`one status --json` prints one line like this:

```json
{"theme":"nord","own_theme":"nord","shared_theme":"tokyo-night","font":"jetbrains-mono","own_font":null,"shared_font":null,"font_size":null,"own_font_size":null,"shared_font_size":null,"prompt":"two-lines","own_prompt":null,"shared_prompt":null,"editor":"lazyvim","own_editor":null,"shared_editor":null,"terminal":"apple","own_terminal":null,"shared_terminal":null,"missing_tools":[],"later_tools":[],"old_defaults":false,"syncs":true,"changed":["tools"],"server":"reached","version":"compared","to_get":0,"to_send":1}
```

It is up to date if `server` is `reached`, `version` is `compared`, `to_get` and `to_send` are 0, and `changed` and `missing_tools` are empty.

- `syncs` is false: it isn't tied to other machines yet, so there is nothing to compare with. All after it is null.
- `server` is `wants-login`, `not-found` or `not-reached`: nobody can tell now, and the numbers are from the last time. Say that, not "up to date".
- `version` is anything but `compared`: it can't be compared, and the word says why.
- `missing_tools`: `one pull` installs them, or `one init` if `syncs` is false. `heel`, co-herdr before, always comes with `one init`.
- `later_tools`: these come with `one` too, but only once the person types their name in a terminal, and says yes. That is no fault. In your shell they are just not found: ask the person before you install one that you need, with `brew install <tool>`. `tldr` is called `tlrc` there.
- `old_defaults`: `one` was updated, and the settings that come with it weren't yet. `one pull` does that, or `one init` if `syncs` is false.
- `changed`: files that were changed here and not sent. `to_send` is how many.
- `own_theme`, `own_font`, `own_font_size`, `own_prompt`, `own_editor`, `own_terminal`: a choice for this machine only. That is no fault.

## Undo what `one init`, `one editor` and `one terminal` did

`~/.local/state/one/undo` says what they did on this machine, and how to undo each part. Show it to the person, and do only what they pick.

## Rules

- Never put a key, token or password in anything that `one` syncs, such as `~/.config/one/`: it would go to a git repo and to every machine. It belongs on this machine only: see "Keys and passwords" in settings.md.
- Never read or print a secret. Shell files often have keys in them: search them for the names you need instead of printing them.
- Change the person's own files, never what `one` writes itself. settings.md lists both.
- Say which file you changed, and show the difference. For files that sync, `one diff` does.
- Never send without the person's yes to what `one push --show` showed.
