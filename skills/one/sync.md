# Sync

The files stay where they are in the home folder. `one push` sends what changed in them, and `one pull` gets what the other machines sent.

## Add a file

1. Don't add a file that is made for secrets, such as `~/.netrc`, `~/.env` or anything in `~/.ssh`. Nor `~/.zshrc`, which it refuses: each machine keeps its own: what all machines should have from it goes into `~/.config/one/shell.zsh`. Nor `~/.gitconfig`: what all machines should have goes into `~/.config/git/config`. Offer to move that, but no key.
2. Run `one add <file>`. It looks for keys itself: don't search or print the file to do that. If it stops at one, tell the person the line's number and what it says, and see "Keys and passwords" in [settings.md](settings.md). The person moves the key, not you. Don't work around it. If it is no key, only they can say so: they run the same command in a terminal, which asks. Never answer that for them.
3. Run `one diff`, and show the result. It isn't sent yet.

`one` knows only the usual forms of keys. If the person says that a file has a secret in it, believe them and not the check.

## Send

1. Run `one push --show`. It shows what would go to all their machines, and changes nothing. That is everything that was changed, not only your last change. It may also show what is new from the other machines, which comes along.
2. Show the person all of it, and ask whether to send it. "Change my prompt" isn't a yes to sending.
3. After their yes, run the line that it ended with, `one push --yes <code>`. The code is for exactly what was shown. If something has changed since, nothing is sent: start again at 1.

If it stops at a key or a token, or at a public repo, don't work around it: tell the person. If what it found is no key, they run `one push` in a terminal themselves, and say so there. It is remembered, so then start again at 1. If it says that it can't find out who can read the repo, tell them that before you ask.

If this machine has a theme, font, text size, prompt or terminal app of its own, only the person can send that: they run `one push` in a terminal, which asks. The same goes for a file that was deleted on one machine and changed on another.

## Get

`one pull` brings shell lines and tool names that then run on this machine, so do this only when the person asks. Run `one pull --show`, show them all of it, and after their yes run the line that it ended with, `one pull --yes <code>`. If it ends without such a line, there is nothing to ask.

What was changed here is kept. If both changed the same line, the shared one wins, and it says where the copy of theirs is. It also installs tools that are missing: `--show` lists them, and the code is for those too.

## Undo

`one back` undoes the last change on this machine: first what wasn't sent yet, then one shared version more each time. Run it only when the person asks. It shows what it would put back and asks, so the person has to run it in a terminal. Sending afterwards has all machines go back, and `one pull` undoes it. It says where it keeps a copy of what wasn't sent. If it would take a file away that wasn't in the setup before, it asks, and only the person can answer, in a terminal.
