# chezmoi or links?

Tried on 2026-12-28 with chezmoi 2.75.0, git 2.98 and two pretend machines on one Mac. Nothing of this is built, and nothing is decided until the user says so.

**Recommendation: use chezmoi underneath, but never leave the order or the safety to it.** For plain files it's a tie: both ways passed the same checks. chezmoi wins on settings for some machines only, on taking over an existing chezmoi repo, and on a person who can stop using `one` and keep everything. The price is a second program of 41 MB, and more guards.

**What speaks most against it:** copies plus chezmoi's private state file make a third version of every file, and the silent traps below come from that; with links, the live file is the file in the repo. And what chezmoi wins on, settings per machine and existing dotfiles repos, is under *Later* in decisions.md.

Still chezmoi, because changing from links to copies later would mean moving every machine over, and replacing a dotfiles repo is something the user has asked for. If that may stay far off, links are the simpler start.

- **chezmoi**: the setup is a chezmoi source folder; the files in the home folder are copies.
- **Links**: the setup is a git folder; the files in the home folder are links into it, as in the bash model.

## What happened

| | chezmoi | Links |
|---|---|---|
| **1. Both changed something** | Different files, or different lines of one: merged. Same line: git stops, and the live file is untouched as long as nobody applies. **Trap:** `git pull` and then `re-add` silently puts the old version back over the other machine's change. `status` tells who changed what only while chezmoi's state file is intact: see below | Merged just the same. Same line: git's conflict marks are in the live file at once |
| **2. Programs that rewrite their file** | Written in place or replaced: both seen, both sent. A template can set one key and leave the program's others alone | Written in place: fine (`git config`, Neovim). Replaced by a new file (`perl -i`): the link is gone, git sees no change, and syncing stops for that file without a word. `one` has to look for this and repair it |
| **3. New files in a folder** | Not noticed by `status` or `re-add`; `unmanaged <folder>` lists them. A deleted file comes back with `apply`, and one deleted in the source stays on the other machines: `one` has to remove it | A linked folder shows both by itself. It also takes in junk, such as logs |
| **4. `one back`, unsent changes** | **Trap:** `apply --force` alone loses them for good. Saved as a commit first: nothing lost | Same: nothing lost if saved as a commit first. A link to a file that is gone has to be removed |
| **5. Some machines only** | Built in: a whole file, or a line in one. An edit to such a file (a template) isn't sent by `re-add`; `one` has to say so | Whole files, with a list of our own. Lines within a file: ours to invent |
| **6. Machine with its own version** | **Trap:** the first `apply` overwrites it without asking, even without `--force`. `one` has to copy it away first | Has to be moved away to make the link. The bash model's fixed name `.before-setup` works only once |
| **7. Someone's own chezmoi repo** | Taken as it is: see below | Would have to be converted |

With our own steps around them, trial versions of pull, push and back passed all 14 checks for 1 to 6 in both ways: shared wins on the same line, one's own is kept.

## An existing chezmoi repo

- **It works as it is.** Our part goes in a folder `.one/` (theme, tools): chezmoi skips names that start with a dot. A plain file `theme` at the top would land in the person's home folder.
- **Stopping works too**: plain `chezmoi init --apply` from the same repo gave the same files.
- If the repo has a template for chezmoi's own config, `chezmoi init` must run first, and it may ask questions.
- **If chezmoi is already used on that machine, `one` should use its folder, config and state, not a second set.** With two sets, install scripts ran twice, and each one took the other's changes for the person's own.
- Such repos are often public, and `one push` refuses a public repo.

**Our line in `~/.zshrc`**, if chezmoi manages that file. `chezmoi source-path ~/.zshrc` tells: an error means it doesn't, and the file name says which kind it is.

| Kind | Line only in `~/.zshrc` | Line also in the source |
|---|---|---|
| plain, `dot_zshrc` | the next `apply` asks, or drops it with `--force` | survives; `re-add` puts it there |
| template, `dot_zshrc.tmpl` | same, and `re-add` skips it without a word | survives, if `one` appends it to the template |
| script, `modify_dot_zshrc` | stayed, but that depends on the script | not needed; `one` should show the line and leave it to the person |

After adding it, check that `chezmoi cat ~/.zshrc` has the line exactly once. Without `one` on a machine the line does nothing. As the line then goes to all their machines, `one` should show it and ask first.

**One owner per file.** Before `one` takes a file, it asks in this order, and leaves the file alone if someone else has it:

1. Is it a link? Then what it points to has the owner: a git folder (stow and the like), or `/nix/store` (home-manager).
2. Does `chezmoi source-path <file>` know it?
3. Does a bare repo know it, as yadm's: `git --git-dir=<repo> --work-tree=$HOME ls-files --error-unmatch <file>`? Only for known places; a repo in an unknown place can't be found.

## What each costs

| | chezmoi | Links |
|---|---|---|
| Our code, as bash in the trial | 14 dense lines, and 5 shared by both | 14 dense lines, and the same 5. But this counts only the trial: most of the guards under "If it is chezmoi" are needed only because of chezmoi |
| Still to write | finding the config, wording its errors | per-machine lines, taking over other repos |
| Speed, 205 files | 23 ms for `status`, 24 ms for `apply` | 13 ms for `git status`; looking at the links about 1 ms |
| `one pull` with nothing new | about 250 ms, local server | about 140 ms |
| Needs | chezmoi: 41 MB, 16 MB to download, MIT, no dependencies of its own. In Homebrew. Its output is an interface we don't control | nothing |

## If it is chezmoi

Every call names `--config`, `--source`, `--destination`, `--persistent-state` and `--cache`, and has `--no-tty --no-pager --use-builtin-git=false`, unless `one` uses the person's own chezmoi. `mode` stays `file`. git is called directly, never through `chezmoi update`.

| `one` | Steps |
|---|---|
| save, first in each of these | `status`: `re-add` only files whose first column is `A` or `M`, `forget` those with `D`; `unmanaged <folder>` and `add` for new files; commit. The first column means "changed here", which avoids the trap in 1, but only while the state file is intact |
| put in place, last in each | copy away everything that `status` marks in its second column, whole folders with a `D` too: `exact_` folders and `.chezmoiremove` in someone's own repo delete what isn't in the setup, and our trial version lost such files; remove files that left the setup (`managed` before and after), copied away too; then `apply --force` |
| `pull` | save, keep a ref to it, `git fetch`, show what is new and may run, `git rebase -X ours` (shared wins), put in place |
| `push` | pull, look for keys, show, ask, `git push` |
| `back` | pick the older commit, save, keep a ref, `git restore` that commit, put in place, and note that a `back` is open. `push` then commits it. `pull` has to drop it first: in our trial version, in both ways, `pull` kept it as a change to send, against decisions.md |

- **Deleted on one machine, changed on the other:** `-X ours` doesn't settle that, and git stops, in both ways. `one` undoes the rebase, which leaves everything as it was, and has to ask which one to keep.
- **Keys:** chezmoi's own check only warns in `re-add`, and takes the file anyway. As saving makes local commits, `one push` has to search all unsent commits, not just the last difference.
- **Code in a chezmoi repo runs early.** `run_` scripts run on `apply`, but `modify_` scripts and templates that call programs run on `status`, `diff` and `apply --dry-run` too. So `one pull` has to show them from git, before it calls chezmoi on what it fetched.
- **State file missing:** an unsent edit then shows as ` M` instead of `MM`. Save skips it, and a plain `apply` overwrites it without asking. So `one` has to look for the state before each save (no file, or no entries in `chezmoi state dump`), and to note itself which commit it last applied. If the source is still at that commit, every difference is an edit made here, and `re-add` of everything saves it. If not, or on a new machine, `one` copies the files away and says so.
- **Stopped between rebase and `apply`:** the next save kept the other machine's change. But when the same file was edited again before that, `re-add` reverted it. So `one` marks an unfinished `apply`, and finishes it before it saves, with copies kept.

**What would change in decisions.md**

- *Sync*: chezmoi puts the files in place, git sends and gets; `one` installs chezmoi with the other tools.
- *Sync*: `one init` also takes an existing chezmoi repo, by its address. Today it stops at anything that isn't empty or a setup.
- *Sync*: what `one` does with a public dotfiles repo: refuse, or only refuse to push.
- *Later*: settings for some machines only, and replacing a dotfiles repo, come with this.
- *Open*: showing what is new before it runs gets more important, and has to cover templates and `modify_` scripts.
- In code.md, the source folder moves from `~/.config/one` to, say, `~/.local/share/one`. chezmoi refuses to add files from inside its own source folder, and `~/.config/one/shell.zsh` has to be one of them. It also refuses files in the folders of its config and its cache, so those stay out of `~/.config/one` too. So must its state: in a folder of its own, chezmoi doesn't protect it, and added a file from there. `theme` and `tools` move to `.one/`.

## Tried, and only read or not tried

- **Tried:** the seven cases, the `~/.zshrc` table and the costs, in throwaway homes with a bare repo as the server. Of the steps for `one`, the rest of save, put in place, pull, push and back ran as the trial version did them.
- **Steps not run in their final form:** copying away what `status` marks with a `D`; showing what is new before the rebase; looking for keys, showing and asking in `push`; noting an open `back` and dropping it in `pull`; noticing a missing state and noting the applied commit (only the `re-add` of everything was run); marking and finishing a stopped `apply`. The three owner checks ran one by one, not as one sequence.
- **Pretend only:** the bare repo stood in for yadm, a link into a git folder for stow.
- **Not tried:** real yadm, stow and home-manager; how Claude Code, herdr or btop write their files; Linux; encrypted files; a stop halfway through an `apply`.
- **Only read:** the bash model's code, chezmoi's help texts, and Homebrew's page for its license and dependencies.
