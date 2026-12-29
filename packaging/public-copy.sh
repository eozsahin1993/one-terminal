#!/bin/bash
# Makes the public copy of this repo: main as the one commit of a new history. The old history stays here.
#
#   packaging/public-copy.sh make <folder>                  gets main from origin, makes the copy, and searches it
#   packaging/public-copy.sh push <folder> <owner>/<repo>   searches the copy again, and pushes it to that GitHub
#                                                           repo, if it is private and has nothing in it
#
# Between the two, look at the copy. What is pushed is that copy, and nothing else.
#
# It searches for the names of this machine, this person and their projects, which it asks this machine for, so
# none is written here. ALLOW="<name> <name>" lets some pass. This file and its test, try-public-copy.sh, aren't in
# the copy: they are for one time only.
set -euo pipefail
export TZ=UTC # A commit has the time zone in it.
# Nothing of the shell that starts this may lead git elsewhere.
unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE GIT_AUTHOR_NAME GIT_AUTHOR_EMAIL GIT_COMMITTER_NAME GIT_COMMITTER_EMAIL

outcome="Nothing was pushed."
stop() { printf 'public-copy: %s\n%s\n' "$1" "$outcome" >&2; exit 1; }

case "${1:-} $#" in
  "make 2" | "push 3") ;;
  *) sed -n '2,12s/^# \{0,1\}//p' "$0"; exit 2 ;;
esac
what=$1 folder=$2 to=${3:-}
folder=$(cd "$(dirname "$folder")" && pwd -P)/$(basename "$folder")
cd "$(dirname "$0")/.."
from=$(pwd -P)

# --- The search ---------------------------------------------------------------------------------------------------

# What gitleaks can't look at by itself: the commit, the names of the files, and the text inside of pictures and
# the like, where a program may have noted its user, the folder or the machine.
texts() {
  git log --all --format='commit: %an, %cn: %B'
  git for-each-ref --format='ref: %(refname) %(contents)'
  git ls-tree -r -z --name-only main | tr '\0' '\n' | sed 's|^|name: ./|'
  local added file
  git diff --numstat -z "$(git hash-object -t tree /dev/null)" main | while IFS=$'\t' read -r -d '' added _ file; do
    [[ $added == - ]] || continue
    # Once with each zero byte as an end, and once without them, for text with two bytes a letter. All else that is
    # no plain letter becomes a space, not an end: a name may have such in it, as in "Jo’s".
    { git cat-file blob "main:$file" | LC_ALL=C tr '\0' '\n'
      echo
      git cat-file blob "main:$file" | LC_ALL=C tr -d '\0'
    } | LC_ALL=C tr -c '[:print:]\n' ' ' | tr -s ' ' | sed "s|^|in ${file//[|&\\]/_}: |"
  done
}

found=0
report() { printf '\n%s\n%s\n' "$1" "$2"; }

search() { # <what it is> <pattern> [mention]: shows the first places, and has it stop, unless it's only to mention
  local lines status=0
  lines=$(LC_ALL=C grep -aiE -e "$2" .git/everything) || status=$?
  [[ $status -le 1 ]] || stop "the search for $1 didn't work"
  [[ -n $lines ]] || return 0
  report "${3:-FOUND}  $1, $(wc -l <<<"$lines" | tr -d ' ') times" "$(head -5 <<<"$lines" | LC_ALL=C cut -c1-160)"
  [[ -n ${3:-} ]] || found=1
}

search_name() { # <name> [project]
  local name=$1 pattern
  [[ $name == *[A-Za-z0-9]* && $allowed != *" $name "* ]] || return 0
  count=$((count + 1))
  # "Jo’s Mac mini" is also "Jo's Mac mini" and "Jos-Mac-mini".
  pattern=$(LC_ALL=C sed -E 's/[^A-Za-z0-9]+/[^A-Za-z0-9]*/g' <<<"$name")
  if grep -qixF -e "$name" /usr/share/dict/words 2>/dev/null; then
    # A project with a common word for a name: that word gives nothing away, so it's shown and no more.
    search "a name of yours: $name" "(^|[^A-Za-z0-9])$pattern([^A-Za-z0-9]|\$)" ${2:+"to look at"}
  elif [[ ${#name} -lt 5 ]]; then
    search "a name of yours: $name" "(^|[^A-Za-z0-9])$pattern([^A-Za-z0-9]|\$)"
  else
    search "a name of yours: $name" "$pattern"
  fi
}

search_all() { # in the folder of the copy
  local gitleaks name
  texts >.git/texts
  { cat .git/texts; git grep -I -n '' main -- .; } >.git/everything
  gitleaks=$("$from/packaging/tools.sh" gitleaks)/gitleaks
  echo "Searching for keys, home folders, email and network addresses: in the files"
  "$gitleaks" git --no-banner --redact=60 --verbose --log-opts=--all . || found=1
  echo "The same in their names, in pictures, in what the commit says, and in files that gitleaks skips by their names"
  # But for the licenses, as in .gitleaks.toml: they name the authors.
  { cat .git/texts; git grep -I -h '' main -- . ':!*LICENSE*'; } |
    "$gitleaks" stdin --config .gitleaks.toml --no-banner --redact=60 --verbose || found=1
  search "links to Claude sessions" 'claude\.ai/(code|chat|share)|claude-session|session_[A-Za-z0-9]{10,}'
  # PNG's packed notes: nothing above can read them.
  search "a picture with notes in it. Take them out" '^in [^:]*\.png: .*(zTXt|iTXt)'

  echo "Searching for the names of this machine, this person and their projects"
  # "dotfiles" is what everyone calls theirs. Heel is public, by its other names too.
  allowed=" ${ALLOW:-} dotfiles one-terminal one-terminal-live heel co-herdr herdr-heel herdr-coord github.com ${from##*/} ${folder##*/} "
  count=0
  # This machine, those it knows by name, and its person
  {
    for name in ComputerName LocalHostName HostName; do scutil --get "$name" 2>/dev/null || true; done
    hostname -s
    awk 'tolower($1) == "host" { for (i = 2; i <= NF; i++) if ($i !~ /[*?!]/) print $i }' ~/.ssh/config 2>/dev/null || true
    id -un
    id -F 2>/dev/null || true
    git config --global user.email || true
  } | sort -u >.git/names
  while IFS= read -r name; do search_name "$name"; done <.git/names
  # Their projects: on GitHub, and beside the first checkout of this one
  {
    gh repo list --limit 1000 --json name --jq '.[].name' || echo '!'
    ls "$(dirname "$(cd "$(git -C "$from" rev-parse --path-format=absolute --git-common-dir)/.." && pwd)")" || echo '!'
  } | sort -u >.git/names
  ! grep -qx '!' .git/names || stop "it can't list your other projects: is gh signed in?"
  while IFS= read -r name; do search_name "$name" project; done <.git/names
  rm .git/names .git/texts .git/everything
  printf '\nSearched for %s names in %s files\n' "$count" "$(git ls-tree -r --name-only main | wc -l | tr -d ' ')"
}

# --- make ---------------------------------------------------------------------------------------------------------

if [[ $what == make ]]; then
  [[ ! -e $folder ]] || stop "$folder is there already"
  # Who commits: as this repo's settings say, but never with a private address
  name=$(git config user.name) || stop "git doesn't know your name here"
  email=$(git config user.email) || stop "git doesn't know your address here"
  [[ $email == *@users.noreply.github.com ]] ||
    stop "git commits here as $email, which would become public. GitHub has an address for that: https://github.com/settings/emails"
  # Not the main that is here: that one may be old.
  git fetch -q origin main || stop "it can't get main from origin"
  main=$(git rev-parse FETCH_HEAD)
  git cat-file -e "$main:LICENSE" 2>/dev/null || stop "origin's main has no LICENSE yet"
  echo "The copy is of origin's main as it is now: $(git log -1 --date=iso --format='%h, %cd, %s' "$main")"

  git init -q -b main "$folder"
  git archive "$main" | tar -xf - -C "$folder"
  # Only for here: this file, its test, and the lines of old commits that the search for keys may skip
  rm -f "$folder"/packaging/{,try-}public-copy.sh "$folder/.gitleaksignore"
  cd "$folder"
  # For this folder only. Work goes on here, and the address that git has for all others may be private.
  git config user.name "$name"
  git config user.email "$email"
  git add -A
  git -c commit.gpgsign=false commit -q -m "one-terminal: one command that sets a Mac's terminal up, and keeps all of them the same"
  differs=$(git -C "$from" ls-tree -r "$main" | grep -vE $'\t(packaging/(try-)?public-copy\\.sh|\\.gitleaksignore)$' |
    diff - <(git ls-tree -r main)) || stop "the copy isn't what main has:"$'\n'"$differs"

  search_all
  [[ $found == 0 ]] ||
    stop "see FOUND above. Change it on main, or let a name that is fine pass with ALLOW. Then remove $folder and start again"
  git config public-copy.searched "$(git rev-parse main)"
  echo "Nothing private found. Look at these yourself, and at the README:"
  git ls-tree -r --name-only main | grep -iE '\.(png|jpe?g|gif|webp|svg|mp4)$' | sed "s|^|  $folder/|" || echo "  no pictures"
  printf '\nThe copy is in %s. Nothing was pushed\n' "$folder"
  exit
fi

# --- push ---------------------------------------------------------------------------------------------------------

[[ $to =~ ^[A-Za-z0-9-]+/[A-Za-z0-9._-]+$ ]] || stop "a GitHub repo is written <owner>/<repo>, not $to"
address=https://github.com/$to.git

is_private_and_empty() {
  local private there
  private=$(gh api "repos/$to" --jq '.private') || stop "GitHub doesn't show $to: is it made, and is gh signed in?"
  [[ $private == true ]] || stop "$to isn't private"
  there=$(git ls-remote "$address") || stop "git can't reach $address"
  [[ -z $there ]] || stop "$to isn't empty: make it without a README, a license or a .gitignore"
}

# The new repo has the old one's address, so a push from here would put the old history there.
shopt -s nocasematch
while read -r remote url; do
  remote=${remote#remote.} remote=${remote%.*}
  [[ $url != *[:/]"$to" && $url != *[:/]"$to.git" ]] ||
    stop "'$remote' of $from leads to $to, so its old branches could still be pushed there. First: git -C '$from' remote remove $remote"
done < <(git config --get-regexp '^remote\..*url$' || true)
shopt -u nocasematch
is_private_and_empty

cd "$folder" 2>/dev/null || stop "$folder isn't there: \`make\` it first"
[[ $(git rev-parse --show-toplevel) == "$folder" && $(git config public-copy.searched) == "$(git rev-parse main)" ]] ||
  stop "$folder isn't a copy that \`make\` made and found clean, or it was changed since"
[[ $(git rev-list --all --count) == 1 && $(git for-each-ref --format='%(refname)') == refs/heads/main ]] ||
  stop "there is more in $folder than one commit on main"
search_all
[[ $found == 0 ]] || stop "see FOUND above"

is_private_and_empty
git remote remove origin 2>/dev/null || true
git remote add origin "$address"
outcome="Look at https://github.com/$to before you make it public."
git push -q origin refs/heads/main:refs/heads/main || stop "the push didn't work"
[[ $(git ls-remote origin) == "$(git rev-parse main)"$'\t'HEAD$'\n'"$(git rev-parse main)"$'\t'refs/heads/main ]] ||
  stop "it was pushed, but $to has something else than main now"
git branch -q --set-upstream-to=origin/main
printf '\nmain is on https://github.com/%s, still private. Work goes on in %s\n' "$to" "$folder"
