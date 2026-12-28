# one-terminal

A command, `one`, that sets a machine's terminal up and keeps it the same as the others. Rust, macOS first.

- Read `docs/decisions.md` before planning anything: what's decided there isn't asked again.
- `~/one-terminal`, if this machine has it, is the older model in bash, and another repo than this one. It's in daily use and holds someone's real settings: read it, never change it or run it from tests.
- Tests never touch the real home folder, Homebrew, Terminal's settings, herdr or GitHub: a throwaway home and stand-ins. The same goes for trying `one` by hand: `HOME` alone keeps nothing out of the real Terminal, see "To try `one` by hand" in `docs/code.md`.
- This repo is public, or will be soon: no personal settings, machine names, addresses or names of other projects.
