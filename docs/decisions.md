# What's decided

From the user, 2026-12-28. What is marked as a proposal or under Open isn't confirmed yet. **Decided by the coordinator** marks what the user hasn't said themselves.

## The idea

Omarchy for macOS. `one` installs what's missing, and keeps every machine the same. One theme changes every app. It should be robust and fast, with little overhead, and easy to maintain.

**Decided by the user: a strong default, and each part can be swapped.** In their words: "I think we should have a strong default but stil give people the chance to plug and play so it feels like a terminal builder + sync". So:

- What comes with `one` is complete by itself. Who never chooses anything has a good terminal.
- Each part can be swapped on its own, and the others stay: the theme, the font, the text size, the prompt, the editor and the terminal app.
- No packs of presets: one good default that people tweak.
- All parts go by the same rules, see [Parts](#parts), so there is only one thing to learn.

**Decided by the user: `one` is for choosing the parts and keeping them the same on all Macs, on top of tools that are there.** In their words: "we interface as the choice selection settings + sync product on top of it". So the terminal is Ghostty, the panes are herdr and the prompt is starship. We don't build those ourselves: `one` picks them, sets them up to fit together, and syncs what is chosen.

## Name

The project is **one-terminal**, the command is `one`.

## Two parts

- **The program**: this repo. Written in Rust. Installed and updated with a line of `curl`, or with Homebrew: both bring ready-built programs, so nobody needs Rust. They never have personal settings in them. **Decided by the user:** `curl` is the main way, and there is no npm package, as that would be overkill.
- **Your setup**: a private git repo of each person's own, with only their settings, usually on GitHub. Not a fork: a fork of a public repo is always public on GitHub, and there would be something to merge each time the program gets better.

**Decided by the user:** the program is open source, under the MIT license, "Copyright (c) 2026 The one-terminal authors". So nothing of anyone's own setup may be in this repo or its history.

## Sync

Some people won't want to give their settings away at all, or to let a tool into their GitHub. So `one` does as chezmoi does, and syncs with the person's own git. Why, and what else was tried: [github-app.md](github-app.md).

- Nothing leaves the machine until `one init`. Without it, everything but syncing works.
- `one` runs plain git, with the login that git already has on that machine. It never asks for access to GitHub, keeps no token, and doesn't need `gh`. If git can't sign in, `one` says so, and how to fix it.
- No GitHub App. No key per machine either: overkill. Who wants GitHub to hold a machine to the one repo can add a deploy key by hand, for a work laptop for example.
- The setup repo is private, and on GitHub it has the same name for everyone: `one-terminal-live`. The person makes it once, from a link that fills in GitHub's form: `https://github.com/new?name=one-terminal-live&visibility=private`.
- `one init <GitHub name>` takes it, on each machine, and finds it by that name. The short name means HTTPS, and an option picks SSH.
- `one init <git address>` takes a repo anywhere else: any address that git understands, another machine over SSH too.
- `one init` alone sets the machine up and stays off the network but for installing. It then says how to share.
- `one init` takes a repo that is still empty, or a setup. It stops at anything else, and at a public repo.
- The person only ever types `one`. Underneath, chezmoi puts the files in place, and git sends and gets them. chezmoi is installed with the other tools. `one` never uses or changes a chezmoi that the person has already: its config, source, cache and state are apart, and not in `~/.config/one` either. Why chezmoi, and its traps: [sync-trial.md](sync-trial.md).
- **Decided by the user: `one` comes with everything set up, unless you modify it. The setup repo only holds what is yours.** In their words: "one terminal should have everything btw, live only holds the current settings thats all. We wanna ship one-terminal with everything preconfigured for you unless you modify?" So:
  - In the repo is only what the person changed or added, and small choices such as the names of the theme and the font. No program, no themes, no copies of our defaults. Who changes nothing has a repo with only the names of the theme and the terminal app in it, and still gets the full look on every machine.
  - A file that `one` starts from its defaults stays ours until the person changes it: an update of `one` brings its new version, and it isn't sent. Once they change it, it's theirs: it wins, it syncs, and no update touches it. Made the same as ours again, it is ours again, and goes from the repo.
  - `one` tells them apart by comparing with what it put on that machine last, by whichever version.
- Files and folders that the person adds with `one add <file>` go along too. In a folder, so do new files, but no hidden ones.
- **`one` can replace a dotfiles repo.** The user, about their own: "I am hoping we can migrate those to one-terminal". How, **decided while building it, and not by the user yet:**
  - `one add` on a link asks, and puts a plain copy in its place, as `one init` does. The link is kept, and what it leads to isn't touched. If that is only for some machines and the copy would be for more, both leave the link.
  - Some files are only for some machines: `one add <file> --only here`. On another machine, `one add <file>` adds that one. So nobody has to know the names of machines, or write a list. `--only <names>` and `--everywhere` change it from anywhere.
  - Which machine has what is in `~/.config/one/files`, which syncs. A machine gets its name there the first time that it's needed: what macOS calls it, with four random characters after it, such as `air-x7kd`. Two Macs may be called the same and not know of each other yet, and each would get what is only for the other one.
  - Where the list can't be read, or two machines changed it, a file goes to too few machines and never to too many. If two machines each say that the same file is only for them, it's for the one that sent it first, as there is one place for it, and the other one keeps its own. What is said of a file counts more than what is said of its folder: who opens the folder on another machine, without knowing of it, doesn't get that file. What was only for some and is taken out isn't for all once it's added again. `one back` never undoes that something is only for some, sent or not: whoever goes back may not even have the file, and in a folder that is for all it would go to all. `one add` does. And an old version of a file doesn't come back for a machine that it wasn't for then.
  - Such a file is in the same private repo, and so in the copy of the repo on each machine. `one` only doesn't put it in place, nor show it. Leaving it out of that copy would protect nothing: each machine can read the repo anyway. The README says so.
  - `one remove` takes a file out of the setup, and leaves it on every machine. To delete it everywhere, delete the file and `one push`.
- **What syncs by itself**, without `one add`, once it isn't as `one` put it there. For the files in [defaults.md](defaults.md):

  | File | Syncs |
  |---|---|
  | `~/.config/one/`: `shell.zsh`, `theme`, `font`, `font-size`, `prompt`, `editor`, `terminal-app`, `tools`, `starship.toml` and whatever else is put there, but not hidden files | by itself |
  | `~/.config/nvim/`: all files that the person has there, new ones too, with `lazy-lock.json`, and with `lazyvim.json` once it has extras in it, as LazyVim writes the rest by itself. Not what is made on each machine: compiled files, undo, swap, sessions, plugins that are git repos | by itself |
  | `~/.config/herdr/config.toml` | by itself, but for the `[theme]` part: that stays with its machine, and a change of theme alone is nothing to send |
  | `~/.config/git/config`, `~/.config/tmux/tmux.conf`, `~/.config/ghostty/config.ghostty`, `~/.config/fastfetch/config.jsonc`, `~/.vimrc`, `~/.config/helix/config.toml`, `~/.config/heel/settings.md`, which is Heel's | by itself if `one` started it on that machine. If the person had one before: after `one add` |
  | `~/.config/starship.toml` | after `one add` |
  | `~/.config/btop/btop.conf` | after `one add`, but btop writes it anew each time it ends, so machines would keep changing it for each other |
  | `~/.gitconfig` | never: it's for one machine only, with the name, the email address and what `git config --global` writes |
  | `~/.zshrc`, and what is made for secrets | never: see below |

- **Decided by the coordinator:** if something else looks after one of them, or after a part of it, `one` leaves that part alone on that machine, and says so: nothing of it is sent, written or taken for deleted, and the rest syncs as always. That is a link, a git repo of its own, or a folder in the place of a file. Only `one theme` writes herdr's colors, through its link. Once it's a plain folder or file, the next `one pull` brings it in.
- **Decided by the coordinator:** if a second machine has a version of its own, the first `one pull` puts the shared one there, keeps a copy of the other, and says where.
- **Decided by the coordinator:** a new file over 5 MB isn't sent. `one` says so.
- A file that is saved while `one` replaces it: `one` moves the old one aside and looks at it then, so that a copy is kept, and never overwrites one that appeared meanwhile. One gap stays, and can't be closed: a program that has the old file open, and goes on writing into it after `one` looked. Editors don't do that, they write the whole file at once.
- `~/.zshrc` is never uploaded: it often holds keys, and each machine's own paths. `one add ~/.zshrc` stops and explains that. `one add` also refuses a file with a key or token in it.
- **What comes in is shown before it can run.** All of it, also a text that looks like a key, with a note: it can say what runs, or be what is run. `one push` never sends a key, so there should be none. Only the person's own lines with a key in them are never shown. A file with zero bytes, control characters, terminal escapes, marks that turn the direction of the text, or in UTF-16 is refused, as it can hide what it does. Pictures, fonts and the like, by name and content, are shown as "not text". Such a file isn't sent either.
- If `~/.config` or `~/.config/one` is a link, `one init` with a setup repo stops before it changes anything, as there would be nothing to sync. Without one it works, and the list says that its files go through that link.
- What looks like a key and isn't one: the person can say so, in a terminal only, for exactly that text. `one` remembers a code of it, not the text, and never shows the line. An agent is told to ask the person.
- In `~/.zshrc`, `one` changes only a section of its own. `one init` writes it:

  ```
  # >>> one-terminal: managed by `one`, don't edit by hand >>>
  [[ ! -r ~/.config/one/shell.zsh ]] || source ~/.config/one/shell.zsh
  # <<< one-terminal <<<
  ```

- `one push` shows what it would send, asks, and stops at a key or token. It asks separately before it shares this machine's own theme, font, text size, prompt, editor or terminal app, once for each. It refuses a repo that is public.
- `one pull` keeps a machine's own theme, font, text size, prompt, editor and terminal app, and else switches to the shared ones.
- **Proposal, not confirmed by the user yet:** `one pull` shows new shell lines, scripts and tools before they run, and asks. It is built so: it shows every line that would change, and asks unless only the theme, the font, the text size, the prompt, the editor or the terminal app does: these run nothing. It asks before it installs a font, an editor or a terminal app.

## Commands

As git's, where git has a word for it.

| | |
|---|---|
| `one` | a menu of all parts, in a terminal. Else it prints the help: see [The menu](#the-menu) |
| `one init` | sets this machine up: tools, settings, theme. Nothing leaves it |
| `one init <GitHub name or git address>` | the same, and takes the private repo that you made for your setup, and syncs with it from then on. `--ssh` before a GitHub name: over SSH |
| `one status` | how this machine differs from the others |
| `one pull` | gets the newest setup and installs what's missing. It asks before both |
| `one diff` | what you changed here |
| `one add <file>` | has one more file or folder go with the setup. `--only here`, `--only <machines>` and `--everywhere` say which machines have it |
| `one remove <file>` | has it go with the setup no more. It stays on every machine |
| `one files` | what is in the setup, and which machines have it |
| `one push` | shows what would be sent, asks, and sends it: see Sync. Its commits don't carry the machine's own git address |
| `one back` | undoes the last change to your setup, on this machine only. It shows what it would put back, and asks. Then `one push` keeps it so for all, `one pull` leaves it. Again: one further |
| `one theme [<theme>]` | lists them, or switches, on this machine only. `shared` goes back to everyone's. `one pull` keeps a machine's own theme, and `one push` asks before it sends it |
| `one font [<font>]` | the same for the font. It installs the one that is picked, after saying so |
| `one font size [<number>]` | the same for the size of the text |
| `one prompt [<prompt>]` | the same for the look of the prompt |
| `one editor [<editor>]` | the same for the editor. It installs the one that is picked, after saying so |
| `one terminal [<terminal>]` | the same for the app that the windows are in: `apple` or `ghostty` |
| `one tools [<tool>]` | gets the extras, which else come when they're first used, all or one. It asks before that |

- Everything happens when the user asks for it: no background sync.
- Nothing is ever lost: what was there before is kept, and so is what is undone.
- Where `one` can't be sure that nothing gets lost, it stops and says so.
- Each machine keeps its own `~/.zshrc`; `one` adds a section to it, which loads the shared part: see Sync.

## What `one init` does to a machine

- It shows all of it in one list, and asks once. Heel, which was co-herdr before, the skill for Claude Code and links have a question each, right after that.
- What is there stays: a file is only started where there is none. `~/.zshrc` gets one section. If it's a link or in a folder that is one, has a second name, is read only, or belongs to the person's own chezmoi, `one` leaves it alone and shows the lines.
- Only what is missing gets installed, with Homebrew. A tool that came in another way counts as there.
- **Decided by the user: only the defaults at once, all else later.** "Also why is one terminal takes so long to setup? Maybe we install a handful themes and feaults and rest is downloaded on the go or something idk how big this is", and then: "Yeah maybe get defaults first and anything can be downloaded later on".
  - **Decided by the user: the things of the terminal, and no utilities that aren't.** "But some. So why do we need lazy docker or dust? I know those come with a marquee, but is that specific to our terminal instance here?", and then: "I want to distinguish the terminal things from like non-terminal utility things, I think. No." (both 2026-12-31, dictated: "a marquee" is Omarchy, and the "No" most likely "no?"). So:
    - **The terminal** comes at once: the window, the font, the prompt, the shell, the panes and the editor, and what our settings for those use.
    - **Extras** come when someone first types their name, after a yes: only tools that `one` brings settings or a look for, so lazygit, btop, fastfetch and tmux, and gh, which Heel needs. Nothing is installed in the background.
    - **Not ours** are general utilities that only happen to run in a terminal, such as tldr, mise, dust and lazydocker, also if Omarchy has them. Who wants them has them in their own `tools`. A Mac that has them keeps them.
  - The user had also said: "The terminal should also come 2ith starship basically whatever omarchy has" (2026-12-31). starship was there, and the prompt stays the one of the bash model. For the tools, what they said after it counts.
  - What a person picks or has in their own `tools` comes at once. So does gh with Heel, which needs it.
  - Homebrew's git isn't installed any more: Apple's is there by then, and does all that is needed. It was 25 MB of the downloads. Who has Homebrew's keeps it.
  - The themes are part of `one`, and of the fonts only the picked one was ever downloaded, so there was nothing to save.
- **Decided by the user: a new Mac with nothing on it gets there too.** Without Homebrew, `one init` says what it is, that its installer asks for the Mac's password and gets Apple's command line tools, and that this takes minutes. After a yes it runs Homebrew's official installer, which asks its own questions, and goes on in the same run. Never as root, and never without a person at a terminal. (No command that writes runs as root: its files would lock the person out.) After a no it does all that works without it, and says what is missing.
- git comes with those command line tools. Without it, `one init` offers them on their own too, and no command runs the `git` of a new Mac, which only opens a window.
- Homebrew's installer has stopped taking Intel Macs (seen 2026-12-28). There `one` uses a Homebrew that is there already, and else says so and does the rest.
- Where herdr's config or `~/.config/nvim` is a link, it asks whether to put a copy in its place, so that it can sync. What the link leads to stays as it is. A git repo of its own is left alone.
- Heel has its own installer, so `one init` says what that changes.
- It can be stopped anywhere, and run again.
- `~/.local/state/one/undo` says what it did, and how to undo each part. `one terminal` and `one tools` add to it.

## Parts

What people can swap: the theme, the font, the text size, the prompt, the editor and the terminal app, and later more.

- `one <part>` lists the choices and says which one is on. `one <part> <choice>` switches, on this machine only. `one <part> shared` goes back to everyone's. `--json` says it for agents.
- A choice for one machine never leaves it, unless `one push` asks and the person says yes. `one pull` keeps it.
- Only what is picked gets installed, after saying so. If that fails, everything stays as it was.
- Switching one part never changes another.

## The menu

`one` alone, in a terminal, opens a menu of all parts: what each is now, and a way to swap it. Below them is whether this machine is up to date, and how to send and get changes.

- The commands stay, and the menu does what they do: nothing can be done only there. It asks where they ask, such as before something gets installed.
- A swap is for this machine, as with the commands. The menu says that `one push` makes it that of all.
- A theme shows its colors, and a prompt what it looks like. A font can't be shown before the terminal has it, so the menu says what gets installed.
- It opens at once, so it doesn't ask the server: what it says about the other machines is from the last time.
- Without a terminal, such as in a script or for an agent, `one` prints the help. So does `one help`.

## Themes

- One theme is one set of colors, from which each app's theme is written: herdr, the terminal app, Claude Code's message colors (through Heel), Neovim, Vim, Helix, and more later. Command line tools take the terminal's colors.
- Dark themes only.
- People may keep their own dotfiles beside `one`, so each file has one owner: where an app can load a second file, the colors go into one of our own. Where it can't, `one` changes only its own part.
- The colors come from mbadolato/iTerm2-Color-Schemes, which is MIT. terminalcolors.com, the bash model's source, states no license. Each theme in it is still under its own author's license, so only those with an open one are taken.

## Fonts

- JetBrains Mono comes with `one`. **Decided by the user:** about 20 to choose from.
- Only fonts that people use for code, under an open license, that Homebrew has as a Nerd Font, so that all have the same icons: [whose they are](../fonts/LICENSES.md). `one` carries none of them.
- The names are the ones that people know, also where the Nerd Font has another: `cascadia-code`, not Caskaydia Cove.
- Terminal never gets a font that macOS doesn't find, as it would show another one without a word. If the chosen one is gone, new profiles have JetBrains Mono, and `one` says so.
- The size is a part of its own, as a font that one likes on every machine may need another size on each. Until someone chooses one, it's the one that they have in their terminal.
- A font that is no longer used stays installed: someone may use it elsewhere.

## Prompt

- **Decided by the user:** a few looks of starship, and no other prompt programs. Four to start with: `two-lines`, which `one` starts with, `blocks`, `omarchy` and `plain`.
- They take their colors from the terminal's own 16, so any theme fits, and their icons from Nerd Fonts, so any of our fonts does.
- A starship.toml of the person's own wins, and stays. `one prompt` says so.
- Open shells have another one from their next prompt, without doing anything more for it at each prompt.

## Editors

- LazyVim comes with `one`. **Decided by the user:** beside it plain Neovim, plain Vim, and the person's own setup, which is never overwritten.
- **Decided by the user:** only editors that run inside the terminal, as `one` is for the terminal. So not VS Code, Zed or Cursor, which Omarchy has too. Whoever wants another one sets `EDITOR`, which wins. Only `n` stays with the one from `one editor`.
- So `one editor` has `lazyvim`, `neovim`, `vim` and `helix`. `neovim` is without plugins, or with the person's own setup if `~/.config/nvim` is theirs. LazyVim would need that folder: there `one editor lazyvim` says so and changes nothing.
- Between LazyVim and plain Neovim no file changes: ours looks at the choice when Neovim starts.
- The choice is what `n` opens, and `EDITOR`, by which git, herdr, Claude Code and others open one. An `EDITOR` or `VISUAL` that the person has set wins.
- `EDITOR` is set for everyone, also without a choice. Else `git commit` would open another editor than `n`: macOS's Vim. What spoke against it was only that zsh and tmux take vi's keys if there is a "vi" in it. Ours keeps the keys as they were, but tmux gets vi's with a `tmux.conf` of the person's own that doesn't load ours: see [defaults.md](defaults.md).
- Vim, Neovim and Helix have the theme, as each loads a small file of ours.
- macOS's own Vim will do, so none is installed.

## Terminal app

**Decided by the user: a new Mac gets [Ghostty](https://ghostty.org), and Apple's Terminal stays a choice.** In their words: "using ghostty would be great, i think omarchy uses as well".

- `one init` says so in its list, and its one question takes a third answer for it: `a`, for all but Ghostty. Nothing more is asked.
- New is a Mac where no theme and no terminal app is chosen yet, and whose setup repo, if there is one, is still empty. All others stay with what they have until someone picks Ghostty. A new Mac that joins a setup gets what that has, also if the setup has to wait as git or Homebrew isn't there yet: then it's Apple's Terminal until it has joined.
- The choice is a file in the setup, `~/.config/one/terminal-app`, so the Macs that join later have it too. Without that file it's Apple's Terminal.
- If Ghostty can't be installed, Apple's Terminal is set up, and `one init` says how to go on with either.
- At its end, `one init` says where to go on: which app to open, or that a new window has it all if they are in that app.
- Who stays with Apple's Terminal doesn't get Ghostty installed. Who has it already gets the theme there, whichever app is chosen.
- Their config stays theirs. `one` writes a theme of its own, and has their config name it, with one line at its end. Ghostty reads a theme before all else, so what they set themselves wins. If they take the line out, `one` leaves Ghostty alone, on all their machines once that has synced.
- Whoever has chosen Ghostty doesn't want Terminal's windows to open for a new profile: `one` leaves Terminal alone then, unless it runs in one of its windows.
- `one` never opens Ghostty, and never closes a window. It says how to open it.
- Going back to `apple` takes nothing away: the undo notes say how.
- Ghostty from version 1.3 on. Older ones don't read the file that `one` starts, and end if they are told to read their settings again.

What is better in which, for someone with a new Mac. Seen on a real one on 2026-12-29, with Ghostty 1.4: the first line, the first start, and that Ghostty asks about updates. The rest is from its docs and code:

| | Apple's Terminal | Ghostty |
|---|---|---|
| A new theme, font or text size | in open windows only from outside herdr. In herdr from its next start. Each new look opens a window once | in all open windows at once, also from within herdr |
| Icons | need a patched font | has them in it, with any font |
| Keys in Claude Code | Ctrl-J for a new line, and the Option key needs a setting | Shift-Enter makes a new line, [without any setup](https://code.claude.com/docs/en/terminal-config) |
| First start | nothing | macOS asks once if you want to open an app from the internet |
| Updates | with macOS | its own, and it asks |
| Over ssh | known everywhere | older servers don't know it, until one line in its config takes care of that |

## Layers

The core knows nothing about the operating system, so another one can be added without changing it.

| Layer | Knows about |
|---|---|
| core | the setup, themes, push, pull, back |
| apps | how each app takes a theme |
| system | installing packages and fonts, the terminal apps |

- macOS first, with Homebrew, Terminal and Ghostty. Linux next. Windows only through WSL, as Linux.
- The setup names a tool plainly; where a system calls it something else, a small table says so.
- Tests also run the core on a second, pretend system, so the layers stay apart.

## Checks

- **Decided by the user:** for pull requests and `main`, GitHub runs them on Linux only, for speed. Those that need a Mac run with `./check.sh` on one of ours, before a merge.
- **Decided by the user:** a release has them on every system that it's for, and on Linux as far as they work there. Nothing is published unless all are green. Not on Windows, as `one` doesn't run there.

## Learned from the bash model

- Terminal lets only its own windows change a profile that it already has, an open window, or which profile new windows get: not a process inside herdr.
- macOS needs a few seconds to see a font that was just installed.
- Background jobs can't read `~/Documents`.
- A push to another machine's checked out folder needs `receive.denyCurrentBranch=updateInstead` there, and fails while that one has changes of its own.

## From the bash model

How it works: [code.md](code.md).

- It looks the same after the switch as before, and one command goes back: `sh ~/.local/state/one/switch-back`. That also works if the switch was stopped halfway, and what was changed since is kept.
- **Decided by the coordinator, from the plan in #11:** first `one init` on each Mac, without the repo. Only once all have it, `one init <GitHub name>` on each, which puts the new form into the repo as one more commit. In between, they don't sync with each other: a Mac on the bash model can't use the new form, and the repo can't hold both.
- What the person never changed there isn't taken along, as it comes with `one`.
- Terminal isn't touched until the person chooses a theme.
- Heel's settings stay on each Mac.

## Later

- `one` should be able to take over someone's own chezmoi repo. That needs templates and scripts, which `one pull` refuses for now.

## Open

- A server that `one push` can't ask without a login, such as one that is only reached over SSH: it can't tell if the repo is public there. For now it says so, and asks as always. For all others it asks for the repo as a stranger would, and refuses if it gets it.
- Whether `one pull` shows what is new before it runs: the proposal under Sync.
- On a Mac that comes from the bash model, whether `git pull` rebases as on any other. Until the user says so, it does what it did there.
