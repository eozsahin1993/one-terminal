#!/bin/bash
# Goes through all fonts in one window of Terminal, for run.sh: `one font` gets each, and Terminal is
# asked which one the window has then.
#
#   fonts.sh <one> <list> <log>    the program, fonts/fonts.txt, and where it says what it saw
#
# run.sh takes a picture of each, as for person.exp.
set -uo pipefail
one=$1 list=$2 log=$3 number=0
tell() { osascript -e "tell application \"Terminal\" to $1"; }
window=$(tell 'get id of front window')
: >"$log"
while IFS='|' read -r name title _ postscript _; do
  name=${name// /}
  [[ -n $name && $name != \#* ]] || continue
  read -r title <<<"$title"
  read -r postscript <<<"$postscript"
  said=$("$one" font "$name" 2>&1 </dev/null) || printf 'FAILED %s\n%s\n' "$name" "$said" >>"$log"
  # The window that a new profile opens is in front of this one.
  tell "set index of window id $window to 1" >/dev/null
  has=$(tell "get font name of current settings of selected tab of window id $window")
  printf '%s: %s, and Terminal has %s\n' "$name" "$postscript" "$has" >>"$log"
  [[ $has == "$postscript" ]] || printf 'FAILED %s\n' "$name" >>"$log"
  clear
  printf '%s\n\n' "$title"
  bat --style numbers --paging never ~/code/hello/main.rs
  printf '\n0O 1lI| {} [] () -> => != >= === && :: 8B 5S\n\n'
  "$one" status | head -3
  number=$((number + 1))
  : >"$log.$number.wanted"
  while [[ -e $log.$number.wanted ]]; do sleep 0.1; done
done <"$list"
printf '%s fonts\n' "$number" >>"$log"
