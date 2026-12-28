# The skill's part about syncing

For whoever builds diff, push, pull, back and add. Not part of the skill yet, as it describes what isn't there.

To turn it on, once the commands are in `HELP`:

1. Move all below the line to `skills/one/sync.md`, and correct it where the commands came out differently: this was written before them.
2. In `SKILL.md`, add the commands to the table, which the test wants:

   ```
   | `one diff` | what was changed here and not sent. Changes nothing |
   | `one add <file>` | syncs one more file from now on. Read [sync.md](sync.md) before this and the next three |
   | `one push` | sends the changes to the person's private repo, and so to all their machines |
   | `one pull` | gets the newest settings, and installs missing tools |
   | `one back` | undoes the last change, on this machine only |
   ```

   And these two lines to the rules:
   - After a change, run `one diff` and show the person the result.
   - Never run `one push` without the person's yes to what it would send.
3. In `settings.md`, say which files sync now: today it says only those in `~/.config/one/`, and that they can't be sent yet. Also let `one pull` install tools instead of `brew install`, and correct where the setup keeps `tools`, if that moved.
4. Check that `one add` and `one push` both look for keys, stop at one, and name only the file, the line's number and the kind of key, never the line. The skill leaves that to them, so that there is one check and not two.
5. Run `cargo test --test skill`: it wants every command of `HELP` in the table of `SKILL.md`, and no others in the skill.
6. Delete this file, and the sentence in `docs/code.md` that links to it.

Still open: how `one push` takes the person's yes from an agent. Step 3 under *Send* waits for that.

---

# Sync

The files stay where they are in the home folder. `one push` sends what changed in them, and `one pull` gets what the other machines sent.

## Add a file

1. Don't add a file that is made for secrets, such as `~/.netrc`, `~/.env` or anything in `~/.ssh`. Nor `~/.zshrc`, which each machine keeps for itself: what all machines should have from it goes into `~/.config/one/shell.zsh`. Offer to move that, but no key.
2. Run `one add <file>`. It looks for keys itself: don't search or print the file to do that. If it stops at one, tell the person the line's number and what it says, and see "Keys and passwords" in [settings.md](settings.md). The person moves the key, not you. Don't work around it.
3. Run `one diff`, and show the result. It isn't sent yet.

`one` knows only the usual forms of keys. If the person says that a file has a secret in it, believe them and not the check.

## Send

1. Run `one diff`, and show the person what would go to all their machines. It is everything that was changed, not only your last change.
2. Ask whether to send it. "Change my prompt" isn't a yes to sending. Never answer `one push`'s own question for them.
3. After their yes, run `one push`.

If it stops at a key or a token, or at a public repo, don't work around it: tell the person.

## Get

`one pull` brings shell lines and tools that then run on this machine, so run it only when the person asks. What was changed here is kept.
