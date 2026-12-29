#!/bin/sh
# Puts the first version of one-terminal back, as it was before `one init` took its place.
#
# It needs no `one`, also works if the switch was stopped halfway, and can itself be stopped and run
# again. It deletes nothing: what took the place of the first version goes into a folder, with all
# that was changed in it since, and it says which.
set -eu
export LC_ALL=C

home=@HOME@
clone=@CLONE@
state=@STATE@
zshrc=@ZSHRC@
line=@LINE@
# Each link of the first version: its place in the home folder, a tab, and where it leads.
links=@LINKS@
# What wasn't there before.
files=@FILES@
tab=$(printf '\t')

for file in bin/one shell/one.zsh my/herdr.toml; do
  if [ ! -f "$clone/$file" ]; then
    echo "The first version isn't in $clone any more: there is no $file. Nothing was changed." >&2
    exit 1
  fi
done

number=1
while [ -e "$state/kept/$number" ]; do number=$((number + 1)); done
kept=$state/kept/$number
changed=

# there <path>: is there anything, a link that leads nowhere too?
there() { [ -e "$1" ] || [ -L "$1" ]; }

# away <place in the home folder>: moves it to the folder for that
away() {
  there "$home/$1" || return 0
  mkdir -p "$(dirname "$kept/$1")"
  mv "$home/$1" "$kept/$1"
  changed=1
}

# --- The shell first: each new window reads it. A look at it, before anything is changed
has_line() { LINE=$line awk '$0 == ENVIRON["LINE"] { n++ } END { print n + 0 }' "$1"; }
has=0 start=0 end=0
if [ -f "$zshrc" ]; then
  has=$(has_line "$zshrc")
  # Where the section of `one` starts and ends. 0 if there is none, or if its marks aren't in order.
  start=$(awk '/^[ \t]*# >>> one-terminal/ { n++; at = NR } END { print (n == 1 ? at : 0) }' "$zshrc")
  end=$(awk '/^[ \t]*# <<< one-terminal/ { n++; at = NR } END { print (n == 1 ? at : 0) }' "$zshrc")
  if [ "$start" = 0 ] || [ "$end" -le "$start" ]; then start=0 end=0; fi
fi
if [ "$has" = 0 ] || [ "$start" != 0 ]; then
  if [ -e "$zshrc" ] && { [ ! -f "$zshrc" ] || [ ! -w "$zshrc" ]; }; then
    echo "The line of the first version has to go back into $zshrc, which can't be written to: it may be" >&2
    echo "read only, or locked. Nothing was changed. Change that, and then the same again." >&2
    exit 1
  fi
  shell=1
else
  shell=
fi

# From here on. If this is stopped, `one` changes nothing before it has been run to its end: it couldn't
# tell which links are missing.
: >"$state/switch-back-begun"

# In the place of the section, or else at the end.
with_line() {
  if [ -f "$zshrc" ]; then
    LINE=$line awk -v has="$has" -v start="$start" -v end="$end" '
      NR == start && has == 0 { print ENVIRON["LINE"]; has = 1 }
      NR < start || NR > end' "$zshrc"
  fi
  if [ "$has" = 0 ] && [ "$start" = 0 ]; then printf '\n%s\n' "$line"; fi
}
if [ -n "$shell" ]; then
  new=$state/zshrc.new
  if [ -f "$zshrc" ]; then
    mkdir -p "$kept"
    cp -p "$zshrc" "$kept/.zshrc"
    cp -p "$zshrc" "$new"
  fi
  with_line >"$new"
  if [ "$(has_line "$new")" = 0 ]; then
    echo "Couldn't write $new, so $zshrc is as it was. To go on: the same again" >&2
    exit 1
  fi
  if [ -L "$zshrc" ]; then
    cat "$new" >"$zshrc"
    rm "$new"
  else
    mv -f "$new" "$zshrc"
  fi
  changed=1
fi
if grep -aq '^[[:space:]]*# [<>][<>][<>] one-terminal' "$zshrc"; then
  echo "In $zshrc, the marks around one-terminal's section aren't in order: take that section out yourself."
fi

# --- The links
while IFS=$tab read -r place to; do
  [ -n "$place" ] || continue
  # Copies that were being made when the switch was stopped
  away "$place.one-copying"
  away "$place.one-copy"
  if [ -L "$home/$place" ] && [ "$(readlink "$home/$place")" = "$to" ]; then continue; fi
  away "$place"
  mkdir -p "$(dirname "$home/$place")"
  ln -s "$to" "$home/$place"
  changed=1
done <<END
$links
END

# --- What is new
while read -r place; do
  [ -n "$place" ] || continue
  away "$place"
  rmdir "$(dirname "$home/$place")" 2>/dev/null || :
done <<END
$files
END
away .config/one
skill=.claude/skills/one
if [ -L "$home/$skill" ]; then
  case $(readlink "$home/$skill") in */one/defaults/skills/one) away "$skill" ;; esac
fi
# With its own records, `one` would take all this for deleted.
synced=
if there "$home/.local/share/one/setup.git"; then
  synced=1
  away .local/share/one/setup.git
fi

# --- The colors of what is open
@COLORS@
if command -v herdr >/dev/null; then herdr server reload-config >/dev/null 2>&1 || :; fi

# --- Last, what `one` knew about this machine: all above can be done again without it
for file in "$state"/* "$state"/.[!.]*; do
  case ${file##*/} in kept | lock | switch-back | switch-back-begun) continue ;; esac
  there "$file" || continue
  mkdir -p "$kept/state"
  mv "$file" "$kept/state/"
  changed=1
done

rm -f "$state/switch-back-begun"

if [ -z "$changed" ]; then
  echo "The first version of one-terminal is in place already. Nothing was changed."
  exit
fi
echo "The first version of one-terminal is back. A new terminal window has it."
echo "What was in its place is kept, with all that was changed in it since: $kept"
if [ -n "$synced" ]; then
  echo "This machine did sync already. If your setup repo has the new form by now, the first version can't"
  echo "sync with it: don't run its \`one pull\`. Its files are in the repo's history."
fi
echo "Tools that were installed since stay."
