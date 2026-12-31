#!/bin/bash
# Makes a runner of GitHub like a new Mac: no Homebrew, nothing in the home folder, zsh, and a
# Terminal that was never opened. run.sh comes after it.
#
#   prepare.sh            Apple's command line tools stay
#   prepare.sh bare       without them too: Homebrew's installer then gets them, which takes minutes
set -euo pipefail
if [[ ${GITHUB_ACTIONS-} != true || ${RUNNER_ENVIRONMENT-} != github-hosted ]]; then
  echo "prepare.sh takes the home folder and Homebrew away: only on a runner of GitHub" >&2
  exit 2
fi
away=/Users/Shared/away
sudo mkdir -p "$away/home" "$away/bin" "$away/paths.d" "$away/apps"
sudo chown -R "$USER" "$away"

sudo mv /opt/homebrew "$away/homebrew"
rm -rf "$HOME/Library/Caches/Homebrew"
sudo find /usr/local/bin -mindepth 1 -maxdepth 1 -exec mv {} "$away/bin/" \;
# 10-cryptex is macOS's own.
sudo find /etc/paths.d -mindepth 1 ! -name 10-cryptex -exec mv {} "$away/paths.d/" \;
find "$HOME" -mindepth 1 -maxdepth 1 -name '.*' ! -name .Trash ! -name .CFUserTextEncoding \
  -exec mv {} "$away/home/" \;
if [[ ${1-} == bare ]]; then
  sudo mv /Library/Developer/CommandLineTools "$away/CommandLineTools"
  sudo find /Applications -maxdepth 1 -name 'Xcode*' -exec mv {} "$away/apps/" \;
  sudo xcode-select --reset
fi

sudo chsh -s /bin/zsh "$USER"
killall Terminal 2>/dev/null || true
defaults delete com.apple.Terminal 2>/dev/null || true
rm -rf "${HOME:?}/Library/Saved Application State/com.apple.Terminal.savedState"

echo "left in the home folder:"
ls -A "$HOME"
for name in brew git gh node nvim starship; do
  echo "$name: $(PATH=/usr/local/bin:/usr/bin:/bin command -v "$name" || echo none)"
done
