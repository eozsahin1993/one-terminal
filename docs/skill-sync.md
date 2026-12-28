# The skill's part about syncing

For whoever builds diff, push, pull, back and add. Not part of the skill yet, as it describes what isn't there.

To turn it on, once the commands are in `HELP`:

1. Move all below the line to `skills/one/sync.md`, and correct it where the commands came out differently: this was written before them.
2. In `SKILL.md`, add the commands to the table, and these two lines to the rules:
   - After a change, run `one diff` and show the person the result.
   - Never run `one push` without the person's yes to what it would send. Read [sync.md](sync.md) before any of `one add`, `one push`, `one pull` and `one back`.
3. In `settings.md`, say which files sync now: today it says only those in `~/.config/one/`. Also let `one pull` install tools instead of `brew install`, and correct where the setup keeps `tools`, if that moved.
4. Run `cargo test --test skill`: it wants every command of `HELP` in the skill, and no others.

Still open: how `one push` takes the person's yes from an agent. Step 3 under *Send* waits for that.

---

# Sync

The files stay where they are in the home folder. `one push` sends what changed in them, and `one pull` gets what the other machines sent.

| Command | What it does |
|---|---|
| `one diff` | what was changed here and not sent. Changes nothing |
| `one add <file>` | syncs one more file from now on, such as `~/.zshrc` |
| `one push` | sends the changes to the person's private repo, and so to all their machines |
| `one pull` | gets the newest settings, and installs missing tools |
| `one back` | undoes the last change, on this machine only |

## Add a file

1. Look for secrets first, without printing any. This shows line numbers and names, not values:

   ```sh
   grep -noEi '[a-z0-9_-]*(api_?key|_key|token|secret|passw(or)?d|credential)[a-z0-9_]*|ghp_|github_pat_|sk-|xox[a-z]-|AKIA|BEGIN [A-Z ]*PRIVATE KEY' <file>
   ```

2. If it has any, or it is a file for them, such as `~/.netrc`, `~/.env` or anything in `~/.ssh`, don't add it. Tell the person which lines, by number and name. The way out: they move those lines themselves to a file that isn't synced, such as `~/.zshrc.local`, and you add a line to the first file that loads it. Then search again.
3. Otherwise run `one add <file>`, then `one diff`, and show the result. It isn't sent yet.

## Send

1. Run `one diff`, and show the person what would go to all their machines. It is everything that was changed, not only your last change.
2. Ask whether to send it. "Change my prompt" isn't a yes to sending. Never answer `one push`'s own question for them.
3. After their yes, run `one push`.

If it stops at a key or a token, or at a public repo, don't work around it: tell the person.

## Get

`one pull` brings shell lines and tools that then run on this machine, so run it only when the person asks. What was changed here is kept.
