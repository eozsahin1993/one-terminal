# Releasing

One version tag makes one release: a GitHub release with a program for each system, `install.sh`, and the formula in our Homebrew tap. `.github/workflows/release.yml` runs the checks on every system that a release is for, Macs with Apple's chips and with Intel's, and on Linux as far as they work there. Only if all are green, it waits for your yes, and then publishes. Nothing has been published yet.

The version, the owner, the description and the license are in `Cargo.toml`, and only there. The tap is called `<owner>/tap`.

## Once

1. **GitHub:** the repo has to be public. The formula and `install.sh` get their files from it, and the publishing jobs are skipped while it's private. Also make a public repo `homebrew-tap` with a README in it.
2. **Your yes:** in the repo's settings, make an environment `release`. Set yourself as required reviewer, and allow only tags `v*`.
3. **Homebrew:** make a key with `ssh-keygen -t ed25519 -N "" -f tap-key`. `tap-key.pub` becomes a deploy key of `homebrew-tap`, with write access. `tap-key` becomes the secret `TAP_KEY` of the environment `release`, not of the repo. Then delete both files.
4. **README:** see "People install it with" below.
5. **Last:** rehearse once, as below, and then set the repo variable `PUBLISH` to `yes`. Without it, a tag only builds and tests.

## Each release

1. Change `version` in `Cargo.toml`, run `cargo check` so that `Cargo.lock` follows, and merge that.
2. `git tag v0.2.0 && git push origin v0.2.0`, on that commit of `main`.
3. When the run waits, look at its artifact `release` if you like, and approve `release`. That is for both, GitHub and Homebrew.

The run stops before that if the tag isn't on `main`, isn't the version in `Cargo.toml`, or is one like `0.2.0-rc.1`: everyone would get that. If a job fails, re-run the failed jobs of that run: what is out already is left alone, so a mistake needs a new version.

To rehearse, or to have the checks on every system before there is a tag, run the workflow by hand on a branch, `main` too: `gh workflow run release.yml --ref main`. It never publishes from one. On a Mac, `packaging/pack.mjs` and `packaging/try-install.mjs` do the same with programs that you built; they say how at the top.

### If GitHub has no Mac

The jobs on a Mac may wait long for a machine, and at times get none. After 15 to 20 minutes GitHub gives up by itself, whatever `timeout-minutes` says, and the run says `The job was not acquired by Runner of type hosted`. Then no check has failed, and nothing is published. Run only those jobs again, later if need be, until all are green: `gh run rerun <run> --failed`. What has passed counts, and the tag stays as it is.

## People install it with

One of two ways. `README.md` has neither of them before the first release, as neither would work: it has people build `one` with Rust. In the commit of the first release, put this in its place there. A tag stops if the README still says that there is no release yet.

````md
For macOS, also a new one with nothing on it:

```sh
curl -fsSL https://github.com/eozsahin1993/one-terminal/releases/latest/download/install.sh | sh && ~/.local/bin/one init
```

The first half puts `one` in `~/.local/bin`, without sudo, and changes no file of your shell. [Read it first](packaging/install.sh), if you like.

Or with Homebrew: `brew install eozsahin1993/tap/one-terminal`, and then `one init`.

| | To update | To remove |
|---|---|---|
| curl | the same line again | `rm -r ~/.local/bin/one ~/.local/share/one/installed` |
| Homebrew | `brew update && brew upgrade one-terminal` | `brew uninstall one-terminal` |

After an update, `one init` brings the new settings. Use only one of the two: with both, the older `one` may be the one that runs. Removing `one` leaves your settings as they are: to undo those too, see [Undo](#undo) first.
````

Who has built it with Rust before takes that one away first, as `install.sh` replaces no `one` that it didn't put there: `cargo uninstall --root ~/.local one-terminal`.

`install.sh` works only once the repo is public and has a release: its address always gives the one of the latest release, which knows its version. It checks the program against `SHA256SUMS` of the same release: that finds a broken download, not someone who can change the release.

## Another system

A line in `packaging/targets.json`, once `src/system/` knows that system. The formula and the workflow follow from it. `install.sh` needs a line of its own, beside `Darwin)`: for Linux, `Linux) system=unknown-linux-musl ;;`, as in the target's name. The rest of it works there.
