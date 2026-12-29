#!/bin/bash
# Runs in a window of Ghostty, for run.sh: asks that window for its background, again and again, and
# writes what it says to a file, such as 2e2e/3434/4040.
#
#   ghostty-colors.sh <file>
trap 'stty sane' EXIT
stty raw -echo
for _ in {1..120}; do
  printf '\e]11;?\a'
  IFS= read -r -t 2 -d $'\a' said
  printf '%s\n' "${said##*rgb:}" >>"$1"
  sleep 1
done
