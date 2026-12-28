# Releasing

One version tag makes one release: a GitHub release with a program for each system, `install.sh`, the npm packages, and the formula in our Homebrew tap. `.github/workflows/release.yml` builds and tests all of it, then waits for your yes before it publishes. Nothing has been published yet.

The version, the owner, the description and the license are in `Cargo.toml`, and only there. The npm package is called `@<owner>/<repo>`, the tap `<owner>/tap`.

## Once

1. **License:** add the file `LICENSE`, and `license = "..."` to `Cargo.toml`. Put the real owner in `repository` there, in place of `OWNER`, and in `README.md`.
2. **GitHub:** the repo has to be public. The formula and `install.sh` get their files from it, and the publishing jobs are skipped while it's private. Also make a public repo `homebrew-tap` with a README in it.
3. **Your yes:** in the repo's settings, make an environment `release`. Set yourself as required reviewer, and allow only tags `v*`.
4. **Homebrew:** make a key with `ssh-keygen -t ed25519 -N "" -f tap-key`. `tap-key.pub` becomes a deploy key of `homebrew-tap`, with write access. `tap-key` becomes the secret `TAP_KEY` of the environment `release`, not of the repo. Then delete both files.
5. **npm:** make an account with two-factor login, and own the scope `@<owner>`: it's your user name, or a free organization. npm lets a workflow publish only packages that exist, so the first version goes out by hand:
   - Set the version to `0.1.0-rc.1`, run the workflow by hand on `main`, and download its artifact `release`.
   - `npm login`, then `npm publish ./npm/<file> --access public --tag next` for each file in the artifact's folder `npm`, the one without a system in its name last.
   - For each of the three packages: `npm trust github <package> --file release.yml --repo <owner>/one-terminal --env release --allow-publish`. It needs npm 11.15.0 or newer: `npm --version`. The trust lapses if the workflow hasn't published within 2 days, so do it right before the first real release.
   - After that release, choose "Require two-factor authentication and disallow tokens" in each package's settings.
6. **Last:** set the repo variable `PUBLISH` to `yes`. Without it, a tag only builds and tests.

## Each release

1. Change `version` in `Cargo.toml`, run `cargo check` so that `Cargo.lock` follows, and merge that.
2. `git tag v0.2.0 && git push origin v0.2.0`, on that commit of `main`.
3. When the run waits, look at its artifact `release` if you like, and approve `release`. That is for all three.

The run stops before that if the tag isn't on `main`, isn't the version in `Cargo.toml`, or is one like `0.2.0-rc.1`: everyone would get that. If a job fails, re-run the failed jobs of that run: what is out already is left alone. A version on npm can't be replaced, so a mistake needs a new version.

To rehearse, run the workflow by hand on a branch: it never publishes from one. On a Mac, `packaging/pack.mjs` and `packaging/try.mjs` do the same with programs that you built; they say how at the top.

## People install it with

The three ways in the README: take out there that none works yet, with the first release. `install.sh` works only once the repo is public and has a release: its address always gives the one of the latest release, which knows its version. It checks the program against `SHA256SUMS` of the same release: that finds a broken download, not someone who can change the release.

## Another system

A line in `packaging/targets.json`, once `src/system/` knows that system. npm, the formula and the workflow follow from it. `install.sh` needs a line of its own, beside `Darwin)`: for Linux, `Linux) system=unknown-linux-musl ;;`, as in the target's name. The rest of it works there.
