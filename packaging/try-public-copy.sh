#!/bin/bash
# Tries public-copy.sh in a throwaway folder, with this folder's files as main. GitHub is bare repos there, and
# the machine, its person and their projects are made up: nothing is asked of the real ones.
#
#   packaging/try-public-copy.sh             all cases
#   ONLY="a picture" packaging/try-public-copy.sh    of those that it should find, only the ones with that in their name
# shellcheck disable=SC2016,SC1112 # The stand-ins are written as they are, and a Mac's name has such an apostrophe.
set -euo pipefail
at=@
cd "$(dirname "$0")/.."
here=$PWD
packaging/tools.sh gitleaks >/dev/null
temp=$(cd "$(mktemp -d)" && pwd -P)
trap 'rm -rf "$temp"' EXIT
mkdir -p "$temp/bin" "$temp/home" "$temp/projects"/{birdwatch,notify}

stand_in() { printf '#!/bin/sh\n%s\n' "$2" >"$temp/bin/$1"; chmod +x "$temp/bin/$1"; }
stand_in scutil 'case $2 in ComputerName) echo "Jo’s Mac mini" ;; LocalHostName) echo Jos-Mac-mini ;; *) exit 1 ;; esac'
stand_in hostname 'echo Jos-Mac-mini'
stand_in id 'case $1 in -un) echo jobloggs ;; -F) echo "Jo Bloggs" ;; *) exit 1 ;; esac'
stand_in gh 'case "$1 $2" in
  "api repos/you/one") cat "$TEMP/private" ;;
  "repo list") [ ! -e "$TEMP/no-list" ] || exit 1; printf "%s\n" one dotfiles birdwatch notify my-chess-bot ;;
  *) exit 1 ;;
esac'
export TEMP=$temp HOME=$temp/home PATH=$temp/bin:$PATH
export GIT_CONFIG_NOSYSTEM=1 GIT_CONFIG_COUNT=2
export GIT_CONFIG_KEY_0=url.$temp/old.git.insteadOf GIT_CONFIG_VALUE_0=https://github.com/you/old.git
export GIT_CONFIG_KEY_1=url.$temp/new.git.insteadOf GIT_CONFIG_VALUE_1=https://github.com/you/one.git
git config --global user.email jo.bloggs@mail.example.com

# --- The old repo, with an old history, a tag and a branch
git init -q --bare -b main "$temp/old.git"
checkout=$temp/projects/one-terminal
git init -q -b main "$checkout"
cd "$checkout"
git config user.name Jo
git config user.email "1+you${at}users.noreply.github.com"
git commit -q --allow-empty -m "old history"
git tag old-tag
git branch old-branch
(cd "$here" && git ls-files -z --cached --others --exclude-standard | tar --null -cf - -T -) | tar -xf -
rm -rf docs/pictures # They take the most time, and the cases below have their own.
mkdir -p target
ln -s "$here/target/tools" target/tools
git add -A
git commit -q -m "all of it"
git remote add origin https://github.com/you/old.git
git push -q origin main old-branch old-tag
clean=$(git rev-parse HEAD)

tried=0
fail() { printf 'FAILED  %s\n\n%s\n' "$1" "$shown"; exit 1; }
copy() { # <what it is> <how it ends> <text that it shows> <arguments>...
  local what=$1 ends=$2 text=$3 code=0
  shift 3
  shown=$(packaging/public-copy.sh "$@" 2>&1) || code=$?
  [[ $code == "$ends" && $shown == *"$text"* ]] || fail "$what: it ended with $code, and has to show: $text"
  tried=$((tried + 1))
  echo "ok      $what"
}
there() { git -C "$temp/new.git" for-each-ref | wc -l | tr -d ' '; }
new_repo() { rm -rf "$temp/new.git"; git init -q --bare -b main "$temp/new.git"; echo true >"$temp/private"; }

# finds <what it is> <text that it shows>: with the files as they are now, on origin's main
finds() {
  [[ $1 == *"${ONLY:-}"* ]] || { git clean -fdq docs; git checkout -q -- docs; return 0; }
  rm -rf "$temp/copy"
  git add -A
  git commit -q -m planted
  git push -q -f origin main
  copy "finds $1" 1 "$2" make "$temp/copy"
  [[ $shown == *"Nothing was pushed." ]] || fail "$1: what it says at the end"
  git reset -q --hard "$clean"
  git clean -fdq docs
}

# --- What is private. Put together here, so that no search finds it in this file.
key=ghp_$(printf 'a1B2c3D4e5F6g7H8i9J0k1L2m3N4o5P6q7R8')
users=/Users
other=$users/somebody
picture() { # <text>...: a picture with that in its notes, as programs leave it there
  mkdir -p docs/pictures
  { printf '\x89PNG\r\n\x1a\n\0\0\0\x20'; printf '%b' "$@"; printf '\0\0\0\0IEND\xaeB\x60\x82'; } >docs/pictures/new.png
}
wide() { # a text with two bytes a letter, as in EXIF
  local text=$1 at
  for ((at = 0; at < ${#text}; at++)); do printf '%s\\0' "${text:at:1}"; done
}

echo "$key" >>docs/code.md; finds "a key in a file" github-pat
echo "x" >"docs/$key.md"; finds "a key in the name of a file" github-pat
mkdir -p "docs$other"; echo x >"docs$other/x.md"; finds "a home folder in the name of a file" home-folder
echo "x" >"docs/jo${at}mail.org.md"; finds "an email address in the name of a file" email-address
picture "tEXtComment\\0$key"; finds "a key in a picture" github-pat
picture "tEXtSource\\0$other/Desktop/x.png"; finds "a home folder in a picture" home-folder
picture "tEXtAuthor\\0jo${at}mail.org"; finds "an email address in a picture" email-address
picture "eXIf\\0$(wide "$other/Desktop/x.png")"; finds "a home folder in a picture, two bytes a letter" home-folder
picture "tEXtSoftware\\0Jo's Mac mini"; finds "the machine in a picture" "a name of yours: Jo’s Mac mini"
picture "tEXtSoftware\\0Jo’s Mac mini"; finds "the machine in a picture, as macOS writes it" "a name of yours: Jo’s Mac mini"
picture "eXIf\\0$(wide Jo)\\x19\\x20$(wide "s Mac mini")"; finds "the same, two bytes a letter" "a name of yours: Jo’s Mac mini"
echo "<svg><desc>$other/x.svg</desc></svg>" >docs/new.svg; finds "a home folder in an SVG" home-folder
echo "{\"by\": \"$key\"}" >docs/package-lock.json; finds "a key in a file that gitleaks skips" github-pat
picture "zTXtComment\\0\\0packed"; finds "packed notes in a picture" "a picture with notes in it"
echo "see claude.ai/code/ses""sion_01abcDEFghiJK" >>docs/code.md; finds "a session link" "links to Claude sessions"
echo "on Jo's Mac mini" >>docs/code.md; finds "the machine with a plain apostrophe" "a name of yours: Jo’s Mac mini"
echo "on jos_mac_mini" >>docs/code.md; finds "the machine in another spelling" "a name of yours: Jos-Mac-mini"
echo "let birdwatch_data = 1" >>docs/code.md; finds "a project inside a longer name" "a name of yours: birdwatch"
echo "MyChessBotTest" >>docs/code.md; finds "a project in another spelling" "a name of yours: my-chess-bot"
echo "by Jo Bloggs" >>docs/code.md; finds "the person" "a name of yours: Jo Bloggs"
echo "jo.bloggs${at}mail.example.com" >>docs/code.md; finds "the person's address" "a name of yours: jo.bloggs"

# --- What stops it
git push -q -f origin "$clean:main"
rm -rf "$temp/copy"
touch "$temp/no-list"
copy "stops if it can't list the projects" 1 "can't list your other projects" make "$temp/copy"
rm -rf "$temp/copy" "$temp/no-list"
git config user.email "jo.bloggs${at}mail.example.com"
copy "stops at a private address of who commits" 1 "would become public" make "$temp/copy"
git config user.email "1+you${at}users.noreply.github.com"

# --- make: the main that is here is an old one. "notify" is a project, but also a common word that the files have.
git reset -q --hard HEAD~1
git checkout -q "$clean" -- packaging .gitleaks.toml
copy "copies origin's main, not an old one here" 0 "main as it is now: $(git rev-parse --short "$clean")" make "$temp/copy"
[[ $shown == *"Nothing private found"* && $shown != *FOUND* ]] || fail "a clean copy"
[[ $shown == *"to look at  a name of yours: notify"* ]] || fail "shows a project with a common word for a name"
diff <(git ls-tree -r "$clean") <(git -C "$temp/copy" ls-tree -r main) | grep '^[<>]' | cut -f 2 >"$temp/left-out" || true
[[ $(cat "$temp/left-out") == $'.gitleaksignore\npackaging/public-copy.sh\npackaging/try-public-copy.sh' ]] ||
  { shown=$(cat "$temp/left-out"); fail "what isn't in the copy"; }
copy "never makes it where something is" 1 "is there already" make "$temp/copy"

# --- push
stays_empty() { [[ $(there) == 0 ]] || fail "$1: something was pushed"; }
new_repo
git remote add new https://github.com/you/one.git
copy "stops while this folder could push there" 1 "remote remove new" push "$temp/copy" you/one
git remote remove new
echo false >"$temp/private"
copy "stops at a public repo" 1 "isn't private" push "$temp/copy" you/one
new_repo
copy "stops at a folder that it didn't make" 1 "isn't a copy that" push "$checkout" you/one
copy "stops at a folder that isn't there" 1 "isn't there" push "$temp/nothing" you/one
cp -R "$temp/copy" "$temp/changed"
git -C "$temp/changed" commit -q --amend --allow-empty -m "changed"
copy "stops at a copy that was changed" 1 "was changed since" push "$temp/changed" you/one
cp -R "$temp/copy" "$temp/more"
git -C "$temp/more" tag more
copy "stops at a copy with a tag" 1 "more in" push "$temp/more" you/one
stays_empty "all of these"

printf '#!/bin/sh\nexit 1\n' >"$temp/new.git/hooks/pre-receive"
chmod +x "$temp/new.git/hooks/pre-receive"
copy "says so if the push doesn't work" 1 "the push didn't work" push "$temp/copy" you/one
[[ $shown == *"before you make it public." && $shown != *"Nothing was pushed"* ]] || fail "what it says at the end"
stays_empty "a push that doesn't work"

new_repo
copy "pushes" 0 "still private" push "$temp/copy" you/one
[[ $(git -C "$temp/new.git" for-each-ref --format='%(refname)') == refs/heads/main ]] || fail "pushes only main"
[[ $(git -C "$temp/new.git" rev-list --all --count) == 1 ]] || fail "pushes one commit"
[[ $(git -C "$temp/new.git" log --format='%an <%ae>') == "Jo <1+you${at}users.noreply.github.com>" ]] || fail "who commits"
for old in "$clean" old-tag old-branch; do
  ! git -C "$temp/new.git" cat-file -e "$(git rev-parse "$old")" 2>/dev/null || fail "$old is there"
done
copy "stops at a repo with something in it" 1 "isn't empty" push "$temp/copy" you/one

echo "$tried cases, all as they should be"
