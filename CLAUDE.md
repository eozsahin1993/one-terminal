# one-terminal

A command, `one`, that sets a machine's terminal up and keeps it the same as the others. Rust, macOS first.

- Read `docs/decisions.md` before planning anything: what's decided there isn't asked again.
- A working model in bash is in `~/one-terminal` on this machine, which is another repo than this one. It's in daily use and holds the user's real settings: read it, never change it or run it from tests.
- Tests never touch the real home folder, Homebrew, Terminal's settings, herdr or GitHub: a throwaway home and stand-ins.
- This repo may become public: no personal settings, machine names, addresses or names of other projects.
