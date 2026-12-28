#!/bin/bash
# Makes the public copy of this repo: main as it is now, as the one commit of a new history. The old
# history stays here. It searches the copy for what is private, and only then pushes it.
#
#   packaging/public-copy.sh <folder>                   makes the copy there, and searches it
#   packaging/public-copy.sh <folder> <owner>/<repo>    the same, and pushes main to that GitHub repo,
#                                                       if it is private and has nothing in it
#
# ALLOW="<word> <word>" lets names pass that it finds and that are fine. This file isn't in the copy:
# it is for one time only. The names it looks for come from this machine, so none is written here.
set -euo pipefail
export TZ=UTC # A commit has the time zone in it.
# Nothing of the shell that starts this may lead git elsewhere.
unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE GIT_AUTHOR_NAME GIT_AUTHOR_EMAIL GIT_COMMITTER_NAME GIT_COMMITTER_EMAIL

stop() { printf 'public-copy: %s\nNothing was pushed.\n' "$1" >&2; exit 1; }

[[ $# == 1 || $# == 2 ]] || { sed -n '2,10s/^# \{0,1\}//p' "$0"; exit 2; }
folder=$1 to=${2:-}
[[ ! -e $folder ]] || stop "$folder is there already"
[[ -z $to || $to =~ ^[A-Za-z0-9-]+/[A-Za-z0-9._-]+$ ]] || stop "a GitHub repo is written <owner>/<repo>, not $to"
folder=$(cd "$(dirname "$folder")" && pwd -P)/$(basename "$folder")
cd "$(dirname "$0")/.."
from=$(pwd -P)
address=https://github.com/$to.git

# --- Who commits: as this repo's settings say, but never with a private address
name=$(git config user.name)
email=$(git config user.email)
[[ $email == *@users.noreply.github.com ]] ||
  stop "git commits here as $email, which would become public. GitHub has an address for that: https://github.com/settings/emails"

# --- The new repo: looked at before all else, and again right before the push
is_private_and_empty() {
  local private there
  private=$(gh api "repos/$to" --jq '.private') || stop "GitHub doesn't show $to: is it made, and is gh signed in?"
  [[ $private == true ]] || stop "$to isn't private"
  there=$(git ls-remote "$address") || stop "git can't reach $address"
  [[ -z $there ]] || stop "$to isn't empty: make it without a README, a license or a .gitignore"
}
if [[ -n $to ]]; then
  # The new repo has the old one's address, so a push from any old folder would put the old history there.
  shopt -s nocasematch
  while read -r remote url; do
    remote=${remote#remote.} remote=${remote%.*}
    [[ $url != *[:/]"$to" && $url != *[:/]"$to.git" ]] ||
      stop "'$remote' of $from leads to $to, so its old branches could still be pushed there. First: git -C '$from' remote remove $remote"
  done < <(git config --get-regexp '^remote\..*url$' || true)
  shopt -u nocasematch
  is_private_and_empty
fi

# --- The copy
echo "The copy is of main as it is here: $(git log -1 --date=iso --format='%h, %cd, %s' main)"
git init -q -b main "$folder"
git archive main | tar -xf - -C "$folder"
# Only for the old history: this file, and the lines of old commits that the search for keys may skip
rm -f "$folder/packaging/public-copy.sh" "$folder/.gitleaksignore"
cd "$folder"
# For this folder only. Work goes on here, and the address that git has for all others may be private.
git config user.name "$name"
git config user.email "$email"
git add -A
git -c commit.gpgsign=false commit -q -m "one-terminal: one command that sets a Mac's terminal up, and keeps all of them the same"

# --- What is in it, and only that
[[ $(git rev-list --all --count) == 1 && $(git for-each-ref --format='%(refname)') == refs/heads/main ]] ||
  stop "there is more in $folder than one commit on main"
differs=$(git -C "$from" ls-tree -r main | grep -vE $'\t(packaging/public-copy\\.sh|\\.gitleaksignore)$' | diff - <(git ls-tree -r main)) ||
  stop "the copy isn't what main has:"$'\n'"$differs"

# --- The search
found=0
report() { printf '\nFOUND  %s\n%s\n' "$1" "$2"; found=1; }

echo "Searching with gitleaks: keys, home folders, email and network addresses"
gitleaks=$("$from/packaging/tools.sh" gitleaks)/gitleaks
"$gitleaks" git --no-banner --redact=60 --verbose --log-opts=--all . || found=1
git log --all --format='%an %cn%n%B' | "$gitleaks" stdin --config .gitleaks.toml --no-banner --redact=60 --verbose || found=1

# The whole of the copy as text: each commit with its author, each tag, each file and its name. Pictures too: their
# notes are in there as text.
everything() {
  git log --all --format='commit: %an <%ae> %cn <%ce> %s %b'
  git for-each-ref --format='ref: %(refname) %(contents)'
  git ls-files | sed 's/^/name: /'
  git grep -a -n '' main -- .
}
search() { # <what it is> <grep's options>... : shows the first places
  local what=$1 lines
  shift
  lines=$(LC_ALL=C grep -a "$@" .git/everything | LC_ALL=C cut -c1-160 || true)
  [[ -z $lines ]] || report "$what, $(wc -l <<<"$lines" | tr -d ' ') times" "$(head -5 <<<"$lines")"
}
everything >.git/everything
search "links to Claude sessions" -iE 'claude\.ai/(code|chat|share)|claude-session|session_[A-Za-z0-9]{10,}'

echo "Searching for the names of this machine, this person and their other projects"
# "dotfiles" is what everyone calls theirs.
allowed=" ${ALLOW:-} dotfiles one-terminal one-terminal-live co-herdr ${from##*/} ${folder##*/} "
{
  # This machine, those it knows by name, and its person
  for key in ComputerName LocalHostName HostName; do scutil --get "$key" 2>/dev/null || true; done
  hostname -s
  awk 'tolower($1) == "host" { for (i = 2; i <= NF; i++) if ($i !~ /[*?!]/) print $i }' ~/.ssh/config 2>/dev/null || true
  id -un
  id -F 2>/dev/null || true
  git config --global user.email || true
  # Their projects: on GitHub, and beside the first checkout of this one
  gh repo list --limit 1000 --json name --jq '.[].name' || echo '!'
  ls "$(dirname "$(cd "$(git -C "$from" rev-parse --path-format=absolute --git-common-dir)/.." && pwd)")" || echo '!'
} | sort -u >.git/names
! grep -qx '!' .git/names || stop "it can't list the other projects: is gh signed in?"
count=0
while IFS= read -r word; do
  [[ -n $word && $allowed != *" $word "* ]] || continue
  count=$((count + 1))
  # A whole word: "notes" isn't in "footnotes".
  search "a name of yours: $word" -inwF -e "$word"
done <.git/names
rm .git/names .git/everything
echo "Searched for $count names in $(git ls-files | wc -l | tr -d ' ') files"

[[ $found == 0 ]] || stop "see above. What is fine goes into ALLOW. What isn't: change it on main. Then remove $folder and start again"
echo "Nothing private found. Pictures can only be looked at:"
git ls-files | grep -iE '\.(png|jpe?g|gif|webp|svg|mp4)$' | sed "s|^|  $folder/|" || echo "  there are none"

if [[ -z $to ]]; then
  printf '\nThe copy is in %s. Nothing was pushed.\n' "$folder"
  exit
fi
is_private_and_empty
git remote add origin "$address"
git push -q origin refs/heads/main:refs/heads/main
[[ $(git ls-remote origin) == "$(git rev-parse main)"$'\t'HEAD$'\n'"$(git rev-parse main)"$'\t'refs/heads/main ]] ||
  stop "pushed, but $to has something else than main now: look at it before you make it public"
git branch -q --set-upstream-to=origin/main
printf '\nmain is on https://github.com/%s, still private. Work goes on in %s\n' "$to" "$folder"
