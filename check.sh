#!/bin/bash
# The checks of CI, on this machine: run it before each push. docs/code.md says what each part is.
#
#   ./check.sh            all that this system can do, side by side
#   ./check.sh <part>...  only these: lint, test, package, secrets, linux
#
# BASE is what the search for secrets starts after: origin/main, if it isn't set.
set -euo pipefail
cd "$(dirname "$0")"

lint() {
  cargo fmt --check
  cargo clippy --locked --all-targets -- -D warnings
  local tools
  tools=$(packaging/tools.sh shellcheck)
  "$tools/shellcheck" check.sh packaging/*.sh themes/*.sh src/core/*.sh
}

test() {
  local tools
  tools=$(packaging/tools.sh chezmoi nvim starship fzf zoxide)
  # A tool that is missing fails its tests, instead of skipping them.
  PATH=$tools:$PATH ONE_TEST_NEEDS_TOOLS=1 cargo test --locked
}

package() {
  local target built=target/check/built out=target/check/packages
  target=$(rustc -vV | sed -n 's/^host: //p')
  cargo build --release --locked
  rm -rf "$built" "$out"
  mkdir -p "$built/$target"
  cp target/release/one "$built/$target"
  # Rustup and Homebrew keep it in different folders.
  cp "$(rustc --print sysroot)"/share/doc/rust*/COPYRIGHT-library.html "$built/$target"
  node packaging/pack.mjs "$built" "$out"
  node packaging/try.mjs "$out"
  node packaging/try-install.mjs "$out"
}

secrets() {
  local base=${BASE:-origin/main} commits tools
  tools=$(packaging/tools.sh gitleaks)
  # Not there after a forced push, or for a new branch: then all there is
  if git rev-parse -q --verify "$base^{commit}" >/dev/null; then commits=$base..HEAD; else commits=HEAD; fi
  # Merges too: something may have been added while solving a conflict.
  "$tools/gitleaks" git --no-banner --redact=60 --verbose --log-opts="--diff-merges=first-parent $commits"
  # It reads only what the commits change, not what they say.
  git log --format='%h %B' "$commits" | "$tools/gitleaks" stdin --no-banner --redact=60 --verbose
}

# What works on Linux so far.
linux() {
  cargo clippy --locked --all-targets -- -D warnings
  cargo test --locked --lib --test layers --test status
}

if [[ $# == 1 ]]; then
  case $1 in
    lint | test | package | secrets | linux) "$1"; exit ;;
    *) sed -n '2,7s/^# \{0,1\}//p' "$0"; exit 2 ;;
  esac
fi

if [[ $# -gt 0 ]]; then parts=("$@")
elif [[ $(uname) == Darwin ]]; then parts=(lint test package secrets)
else parts=(lint linux secrets); fi

mkdir -p target/check
running=()
for part in "${parts[@]}"; do
  "./$(basename "$0")" "$part" >"target/check/$part.log" 2>&1 &
  running+=($!)
done
failed=()
for at in "${!parts[@]}"; do
  part=${parts[at]}
  if wait "${running[at]}"; then
    echo "ok      $part"
  else
    echo "FAILED  $part"
    failed+=("$part")
  fi
done
for part in ${failed[@]+"${failed[@]}"}; do
  printf '\n--- %s: target/check/%s.log\n' "$part" "$part"
  tail -60 "target/check/$part.log"
done
[[ ${#failed[@]} == 0 ]]
