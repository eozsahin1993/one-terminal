#!/bin/sh
# Installs `one` for you alone, without sudo, or updates it:
#
#   curl -fsSL REPOSITORY/releases/latest/download/install.sh | sh
#   curl -fsSL REPOSITORY/releases/latest/download/install.sh | sh -s -- 0.1.0
#
# It writes ~/.local/bin/one and ~/.local/share/one/installed, and changes no file of your shell.
# All of it is inside { }, so a download that is cut off runs nothing.
{
set -eu

repository=REPOSITORY
version=${1:-VERSION}
version=${version#v}
bin=$HOME/.local/bin
# The notices, and the checksum of each `one` that this put in place: any other is left alone.
record=$HOME/.local/share/one/installed

stop() {
  printf 'install: %s\nNothing was changed.\n' "$1" >&2
  exit 1
}

sum() {
  if command -v sha256sum >/dev/null; then sha256sum "$1"; else shasum -a 256 "$1"; fi | cut -d ' ' -f 1
}

case $version in
  '' | *[!0-9a-z.-]*) stop "a version is written like 0.1.0, not $version" ;;
esac

# --- Is there one already?
copy() {
  case "$1 $(readlink "$1" || :)" in
    *node_modules*) stop "you have one from npm, at $1. To update it: npm install -g NPM_NAME@latest" ;;
    *Cellar*) stop "you have one from Homebrew, at $1. To update it: brew update && brew upgrade one-terminal" ;;
    *) stop "there is another program called one, at $1. Move it away first" ;;
  esac
}
if [ -L "$bin/one" ]; then copy "$bin/one"; fi
if [ -e "$bin/one" ]; then
  if [ ! -f "$bin/one" ] || [ ! -r "$bin/one" ]; then copy "$bin/one"; fi
  if ! grep -qsxF "$(sum "$bin/one")" "$record/sums"; then copy "$bin/one"; fi
fi
# The same folder may be on the PATH by another name.
here=$(cd "$bin" 2>/dev/null && pwd -P || :)
old_ifs=$IFS
IFS=:
for folder in $PATH /opt/homebrew/bin /usr/local/bin; do
  if [ ! -f "$folder/one" ] || [ ! -x "$folder/one" ]; then continue; fi
  if [ "$(cd "$folder" && pwd -P)" != "$here" ]; then copy "$folder/one"; fi
done
IFS=$old_ifs

# --- Which program
chip=$(uname -m)
case $(uname -s) in
  Darwin)
    system=apple-darwin
    # A shell that runs as an Intel program says x86_64 on Apple silicon too.
    if [ "$(sysctl -n hw.optional.arm64 2>/dev/null || :)" = 1 ]; then chip=arm64; fi
    ;;
  *) stop "there is no one for $(uname -s) yet" ;;
esac
case $chip in
  arm64 | aarch64) chip=aarch64 ;;
  x86_64) ;;
  *) stop "there is no one for $chip" ;;
esac
file=one-terminal-$version-$chip-$system.tar.gz

# --- Get it, and look at it before anything is changed
temp=$(mktemp -d)
new=$bin/.one.$$
trap 'rm -rf "$temp" "$new"' EXIT
trap 'exit 1' HUP INT TERM
echo "Getting one $version"
for name in "$file" SHA256SUMS; do
  curl -fsSL --proto '=https' --retry 3 -o "$temp/$name" "$repository/releases/download/v$version/$name" ||
    stop "couldn't get $name of version $version"
done
wanted=$(sed -n "s/^\([0-9a-f]\{64\}\)  $file\$/\1/p" "$temp/SHA256SUMS")
if [ -z "$wanted" ] || [ "$(sum "$temp/$file")" != "$wanted" ]; then
  stop "$file isn't what its checksum says. Try again"
fi
tar -xzf "$temp/$file" -C "$temp"
if [ "$("$temp/one" --version)" != "one $version" ]; then stop "it doesn't run on this system"; fi

# --- Put it in place: the program last, and in one step
mkdir -p "$bin" "$record"
rm -rf "$record/LICENSES"
cp -R "$temp/LICENSES" "$record/LICENSES"
sum "$temp/one" >>"$record/sums"
cp "$temp/one" "$new"
mv -f "$new" "$bin/one"

# shellcheck disable=SC2016,SC2088 # Written as they are, for the person to type.
{
  next='one init'
  echo "one $version is in $bin"
  case :$PATH: in
    *":$bin:"* | *":$bin/:"*) ;;
    *)
      next='~/.local/bin/one init'
      case ${SHELL:-} in
        */zsh) start='~/.zshrc' ;;
        *) start='the file that your shell starts with' ;;
      esac
      printf '\nYour shell does not look there yet. Add this line to %s, and open a new window:\n' "$start"
      echo '  export PATH="$HOME/.local/bin:$PATH"'
      ;;
  esac
  printf '\nNext: %s\n' "$next"
}
}
