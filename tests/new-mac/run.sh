#!/bin/bash
# What someone with a new Mac goes through, for real: Homebrew, Terminal, herdr, Neovim, and all of
# it taken away again. Only for a machine that is thrown away: .github/workflows/new-mac.yml.
#
#   run.sh <one> <folder> [init]    the program, and where the texts and pictures go. With init, only
#                                   up to the end of `one init`: times.txt says what took how long
#
# It goes on after something that fails, so that one run says as much as it can. The pictures are
# worth a look also if all is well: nothing here can tell if something looks odd.
set -uo pipefail
if [[ ${RUNNER_ENVIRONMENT-} != github-hosted && ! -e ${HOME:?}/.thrown-away ]]; then
  echo "run.sh changes Terminal's settings, installs with Homebrew and deletes files: not here" >&2
  exit 2
fi
here=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$2"
out=$(cd "$2" && pwd)
one=$HOME/.local/bin/one
mkdir -p "$HOME/.local/bin"
cp "$1" "$one"
failed=0

# --- What it says

say() { printf '%s\n' "$*" | tee -a "$out/report.txt"; }
flow() { say "" "== $*"; }
# check <what should be> <command>...
check() {
  local what=$1 said
  shift
  if said=$("$@" 2>&1); then
    say "ok      $what"
  else
    say "FAILED  $what"
    [[ -z $said ]] || say "        ${said//$'\n'/$'\n        '}"
    failed=$((failed + 1))
  fi
}
picture() { limit 30 screencapture -x "$out/$1.png" || say "no picture: $1"; }

# --- What may wait for a person

# limit <seconds> <program>...: macOS asks things, and nobody is here to answer.
limit() { perl -e 'alarm shift; exec @ARGV or exit 127' "$@"; }
open() { limit 30 /usr/bin/open "$@"; }
herdr() { limit 60 herdr "$@"; }
ghostty() { limit 60 /Applications/Ghostty.app/Contents/MacOS/ghostty "$@"; }

# --- Windows of Terminal

# start_window <name> <rows>x<columns>, or - for a new one's <command>...: as someone's own shell
# there would run it.
start_window() {
  local name=$1 size=$2 file=$out/$1.command
  shift 2
  {
    echo '#!/bin/bash'
    [[ $size == - ]] || printf "printf '\\\\e[8;%s;%st'; sleep 1\n" "${size%x*}" "${size#*x}"
    echo clear
    printf '%q ' "$@"
    [[ $name != profile ]] || printf '>%q 2>&1' "$out/$name.said"
    printf '\necho $? >%q\n' "$out/$name.code"
  } >"$file"
  chmod +x "$file"
  rm -f "${out:?}/${name:?}.code"
  open -a Terminal "$file"
}
# The same in Ghostty, <columns>x<rows> at a place on the screen, and as one more of it: it takes
# what to run from its command line only when it starts, and asks before it opens a file.
start_ghostty() {
  local name=$1 size=$2 place=$3 file=$out/$1.command
  shift 3
  {
    echo '#!/bin/bash'
    printf 'export PATH=%q\n' "$HOME/.local/bin:$PATH"
    printf '%q ' "$@"
    printf '\necho $? >%q\n' "$out/$name.code"
  } >"$file"
  chmod +x "$file"
  rm -f "${out:?}/${name:?}.code"
  open -na Ghostty --args "--initial-command=$file" "--window-width=${size%x*}" \
    "--window-height=${size#*x}" "--window-position-x=${place%x*}" "--window-position-y=${place#*x}"
}
# wait_window <name> <seconds>: for its end. Takes the pictures that person.exp wants.
wait_window() {
  local name=$1 end=$((SECONDS + $2)) wanted number
  while [[ ! -e $out/$name.code ]] && ((SECONDS < end)); do
    for wanted in "$out/$name.log."*.wanted; do
      [[ -e $wanted ]] || continue
      number=${wanted%.wanted}
      sleep 0.5
      picture "$name-${number##*.}"
      rm "${wanted:?}"
    done
    sleep 0.2
  done
  sleep 0.5
  picture "$name-end"
  check "$name is done in time" test -e "$out/$name.code"
}
# person <name> <seconds> answer|type <what>...: in a window of its own, with someone at its keys.
# <seconds> is how long nothing may happen in it.
person() {
  local name=$1 seconds=$2
  shift 2
  start_window "$name" - "$here/person.exp" "$out/$name.log" "$seconds" "$@"
  wait_window "$name" 1500
}
# with_times <log>: each line that Homebrew and `one` begin something with, and the second it came in
with_times() {
  : >"$1"
  tail -f "$1" | perl -MTime::HiRes=time -ne 'BEGIN { $| = 1; $start = time }
    s/\e\[[0-9;?]*[a-zA-Z]//g; s/.*\r(?!\n)//;
    printf "%6.1f  %s", time - $start, $_ if /^(==>|\xf0\x9f\x8d\xba|\S.*\?|Done|[a-z]+ {2,})/ || /was successfully installed/'
}
# What was on the screen, without the codes for colors and the cursor
plain() {
  perl -pe 's/\e\][^\a\e]*(\a|\e\\)//g; s/\e[\[(][0-9;?<>=]*[a-zA-Z]//g; s/\e[=>78]//g; s/.\x08//g; s/\r//g' "$out/$1.log"
}
shows() { plain "$1" | grep -F -- "$2" || { plain "$1" | tail -25 && false; }; }
shows_no() { ! plain "$1" | grep -F -- "$2"; }
shows_no_in() { ! grep -F -- "$2" "$1"; }
# All before the first prompt. zsh itself starts with a % and spaces, which it then writes over.
starts_quietly() { is "$(plain "$1" | sed '/❯/,$d' | grep -vE '^%? *$|^~ *$')" ""; }

# --- What it looks at

is() { [[ $1 == "$2" ]] || { echo "it is: $1, and not: $2" && false; }; }
# until_true <seconds> <command>...
until_true() {
  local end=$((SECONDS + $1))
  shift
  until "$@"; do
    ((SECONDS < end)) || return 1
    sleep 1
  done
}
# The background that an open window has by now. ghostty-colors.sh asks for it.
ghostty_is() { is "$(tail -1 "$out/ghostty-colors.txt")" "$1"; }
ghostty_is_off() { ! pgrep -x ghostty; }
is_let_in() { ! xattr "$1" | grep -F com.apple.quarantine; }
ghostty_has() { ghostty +show-config | grep -xF -- "$1"; }
# ghostty_knows <font's file>: by the name that `one` tells it
ghostty_knows() {
  local family="${1%%NerdFont*} Nerd Font"
  ghostty +list-fonts --family="$family" | grep -xF "$family"
}
# What Terminal says of a new window. Its settings alone don't tell: it reads them when it starts.
new_window() {
  start_window profile - osascript -e \
    "tell application \"Terminal\" to get $1 of current settings of selected tab of front window"
  until_true 15 test -e "$out/profile.code"
  is "$(cat "$out/profile.said")" "$2"
}
window_has() { new_window name "$1"; }
# window_shows <picture> <number> <text>: the window that is this far from the front. It goes there.
window_shows() {
  start_window profile - osascript -e 'tell application "Terminal"' \
    -e "set frontmost of window $2 to true" -e 'get contents of selected tab of window 1' -e 'end tell'
  until_true 15 test -e "$out/profile.code"
  picture "$1"
  grep -F -- "$3" "$out/profile.said"
}
# letters_are <font, as macOS calls it> <size>
letters_are() { new_window 'font name' "$1" && new_window 'font size' "$2"; }
# From one of its own windows: nothing else may tell it to without a question.
restart_terminal() {
  start_window quit - perl -MPOSIX -e \
    'exit if fork; setsid; sleep 3; exec "osascript", "-e", "quit application \"Terminal\""'
  sleep 4
  check "Terminal quits" until_true 20 terminal_is_off
  open -a Terminal
  sleep 4
}
terminal_is_off() { ! pgrep -x Terminal; }
profile() { defaults read com.apple.Terminal 'Default Window Settings' 2>/dev/null || echo "none chosen"; }
has_profile() { is "$(profile)" "$1"; }
has_all_tools() { "$one" status --json | grep -F '"missing_tools":[]' || { "$one" status && false; }; }
# n_opens <name> <program>: what `n` opens in a new shell, with the theme in it
n_opens() {
  start_window "$1" 40x130 /bin/zsh -ic 'cd ~/code/hello && n main.rs'
  check "n opens $2" until_true 15 pgrep -x "$2"
  sleep 3
  picture "$1"
  pkill -x "$2"
  wait_window "$1" 20
}
# git_waits_for <name> <program>: git has it open for a commit's text, and doesn't go on by itself.
git_waits_for() {
  start_window "$1" 40x130 /bin/zsh -ic 'cd ~/code/hello && git commit --allow-empty'
  check "git opens $2" until_true 30 pgrep -f "$2.*COMMIT_EDITMSG"
  sleep 12
  picture "$1"
  check "git waits for it" pgrep -f "$2.*COMMIT_EDITMSG"
  check "nothing is committed" bash -c '! git -C ~/code/hello log 2>/dev/null | grep .'
}
# What this could have made in the home folder
listing() {
  (cd "$HOME" && find . -maxdepth 5 \( -path ./Library -o -path ./work -o -path ./actions-runner -o \
    -path './.local/share/nvim/*' \) -prune -o -print | sort)
}
# Asks the open Neovim. Not for long: one that waits for a key doesn't answer.
vim() { perl -e 'alarm 10; exec @ARGV' nvim --server "$out/nvim.sock" --remote-expr "$1"; }
vim_quiet() { ! vim 'execute("messages")' | tee "$out/nvim-messages.txt" | grep -iE 'error|E[0-9]+:|fail'; }
vim_colors() { is "$(vim g:colors_name)" "$1"; }
vim_has_plugins() { [[ $(vim "luaeval('_G.one_ready and _G.one_ready() or 0')" 2>/dev/null) == 1 ]]; }
herdrs_pane() { herdr pane list | grep -oE '"pane_id": ?"[^"]+"' | head -1 | cut -d'"' -f4; }
# herdr's config without the part with the theme, which `one` writes at its end
herdrs_own() {
  is "$(sed '/^# From `one theme`/,$d' "$HOME/.config/herdr/config.toml")" \
    "$(cat "$HOME/.local/state/one/defaults/.config/herdr/config.toml")"
}

flow "before"
listing >"$out/home-before.txt"
open -a Terminal
sleep 5
picture before
before=$(profile)
defaults export com.apple.Terminal - >"$out/terminal-before.plist"
say "macOS $(sw_vers -productVersion), Terminal's profile: $before"

flow "one init, on a Mac without Homebrew"
with_times "$out/init.log" >"$out/times.txt" &
start=$SECONDS
person init 600 answer "$one" init
say "it took $((SECONDS - start)) seconds"
pkill -f "tail -f $out/init.log"
check "one init gets to its end" shows init "Done. Go on in Ghostty, which has it all."
# The window that asks is the first one.
check "its window is in front" window_shows init-front 2 "Done. Go on in Ghostty"
# Now there are two that asked, and that of init, in front of it.
check "the one that Terminal opened has the prompt" window_shows init-opened 4 "❯"
PATH=${HOMEBREW_PREFIX:-/opt/homebrew}/bin:$PATH
check "Terminal's settings have the theme" has_profile "One Tokyo Night"
check "nothing is missing" has_all_tools
check "the plan says what comes later" shows init "  later      gh, lazygit, btop, fastfetch, tmux, tldr, dust, lazydocker, mise."
check "Ghostty is there" test -d /Applications/Ghostty.app
check "Ghostty is the choice" grep -x ghostty "$HOME/.config/one/terminal-app"
check "Heel is there" test -x "$HOME/.local/bin/heel"
defaults export com.apple.Terminal - >"$out/terminal-after.plist"
cp "$HOME/.local/state/one/undo" "$out/undo.txt"

finish() {
  local log name
  for log in "$out"/*.log; do
    name=$(basename "$log" .log)
    plain "$name" >"$out/$name.txt"
  done
  say "" "$failed failed"
  ((failed == 0))
}
if [[ ${3-} == init ]]; then
  finish
  exit
fi

flow "a new window"
# All up to the flow with Ghostty is for whoever stays with Apple's Terminal.
"$one" terminal apple
open -a Terminal "$HOME"
sleep 5
picture new-window
check "it has the theme" window_has "One Tokyo Night"
person day 40 type 'one status #picture' \
  'mkdir -p ~/code/hello && cd ~/code/hello && git init -q' \
  "printf '// says hello\\nfn main() {\\n    println!(\"hello\");\\n}\\n' >main.rs" \
  'll' 'bat main.rs #picture' 'one theme' 'one theme nord #picture' 'cd' 'z hello' 'pwd' \
  'one status #picture'
check "the shell starts without a word" starts_quietly day
check "one status is all well" shows day "tools    all installed"
check "one theme switches" shows day "nord, on this machine only"
check "open windows too" shows day "switched, open windows too"
check "nothing failed" shows_no day "failed"
check "no command is missing" shows_no day "command not found"
check "z finds the folder" shows day "$HOME/code/hello"
check "new windows have nord" window_has "One Nord"
check "nobody is told again to go back to a profile of their own" shows_no day "a profile of your own"

flow "the first btop, and then all that comes later"
check "btop isn't here yet" bash -c '! command -v btop'
# It runs until someone quits it.
{
  until_true 120 pgrep -x btop >/dev/null
  sleep 4
  picture later-btop
  pkill -x btop
} &
person later 120 type 'btop' 'one status #picture' 'one tools' 'lazygit --version' 'one status #picture'
check "btop asks first" shows later "btop isn't here yet: about 1 MB, with Homebrew. Install it now?"
check "the others are still to come" shows later "later    lazygit, fastfetch, tmux, tldr, dust, lazydocker, mise: once you type their name"
check "one tools gets them all" bash -c "'$one' status --json | grep -F '\"later_tools\":[]'"
check "no command is missing" shows_no later "command not found"

flow "Neovim"
start=$SECONDS
ready='lua _G.one_ready = function() for _, p in pairs(require("lazy.core.config").plugins) do if not p._.installed then return 0 end end return 1 end'
start_window nvim 40x130 bash -c "cd ~/code/hello && nvim --listen '$out/nvim.sock' -c '$ready' main.rs"
sleep 5
picture nvim-first
check "it gets its plugins" until_true 120 vim_has_plugins
say "after $((SECONDS - start)) seconds"
sleep 40
picture nvim-ready
check "it says nothing of an error" vim_quiet
check "it has the theme" vim_colors aether
"$one" theme tokyo-night >"$out/theme-with-nvim.txt" 2>&1
sleep 3
check "an open window follows the theme" vim_colors tokyonight-night
vim 'feedkeys("q")' >/dev/null 2>&1 # closes the list of plugins
sleep 1
picture nvim-theme
vim 'execute("qa!")' >/dev/null 2>&1
wait_window nvim 20
check "the versions of the plugins are still ours" \
  cmp "$HOME/.config/nvim/lazy-lock.json" "$HOME/.local/share/one/defaults/nvim/lazy-lock.json"
start_window nvim-again 40x130 bash -c "cd ~/code/hello && nvim --listen '$out/nvim.sock' main.rs"
sleep 6
picture nvim-again
check "the second start says nothing of an error" vim_quiet
vim 'execute("qa!")' >/dev/null 2>&1
wait_window nvim-again 20

flow "herdr"
start_window herdr-small - herdr
sleep 6
picture herdr-small
start_window herdr 45x150 herdr
sleep 5
check "it runs" until_true 20 herdr workspace list
pane=$(herdrs_pane)
herdr pane run "$pane" 'cd ~/code/hello && ll && one theme nord'
sleep 6
picture herdr-theme
herdr pane run "$pane" 'clear; nvim main.rs'
sleep 6
picture herdr-nvim
herdr pane send-keys "$pane" Escape
herdr pane send-text "$pane" ':qa!'
herdr pane send-keys "$pane" Enter
sleep 2
# A theme that is new to Terminal, which opens a window for it.
herdr pane run "$pane" 'one theme catppuccin'
sleep 8
herdr pane read "$pane" --source recent-unwrapped --lines 80 >"$out/herdr-pane.txt"
check "one theme works in it" grep -F "catppuccin, on this machine only" "$out/herdr-pane.txt"
check "herdr takes the theme" grep -E '^herdr +switched' "$out/herdr-pane.txt"
check "its config is fine" herdr config check
check "only the theme is changed in its config" herdrs_own
herdr server stop
wait_window herdr 20
restart_terminal
check "Terminal has the theme from its next start, as one theme says in herdr" window_has "One Catppuccin"

flow "Ghostty"
person ghostty 300 type 'one terminal' 'one terminal ghostty #picture' 'one status #picture'
check "it has the theme" grep -x 'background = #1e1e2e' "$HOME/.config/ghostty/themes/one-terminal"
cp "$HOME/.config/ghostty/themes/one-terminal" "$out/ghostty-theme.txt"
check "its config is fine" ghostty +validate-config
ghostty +show-config >"$out/ghostty-config.txt" 2>&1
say "Ghostty $(defaults read /Applications/Ghostty.app/Contents/Info CFBundleShortVersionString)"
# macOS asks at the first start of what comes from the internet, and `open` waits for the answer.
# Nobody can say yes here.
open -a Ghostty &
sleep 12
picture ghostty-first
# Or else the question stays in front of all that follows.
killall -9 CoreServicesUIAgent ghostty 2>/dev/null
wait $!
xattr -dr com.apple.quarantine /Applications/Ghostty.app
check "it's let in" is_let_in /Applications/Ghostty.app
open -a Ghostty
sleep 6
picture ghostty-new-window
check "it starts" pgrep -x ghostty
check "it started no config of its own" \
  test ! -e "$HOME/Library/Application Support/com.mitchellh.ghostty/config.ghostty"
killall ghostty
check "Ghostty quits" until_true 20 ghostty_is_off
rm -f "$out/ghostty-colors.txt"
start_ghostty ghostty-colors 60x12 60x700 "$here/ghostty-colors.sh" "$out/ghostty-colors.txt"
check "its window has the background of the theme" until_true 20 ghostty_is 1e1e/1e1e/2e2e
start_ghostty ghostty-herdr 110x40 60x60 herdr
sleep 6
check "herdr runs in it" until_true 20 herdr workspace list
pane=$(herdrs_pane)
herdr pane run "$pane" 'cd ~/code/hello && ll && nvim main.rs'
sleep 6
picture ghostty-herdr
herdr pane split "$pane" --direction down >"$out/herdr-split.txt" 2>&1
sleep 2
other=$(herdr pane list | grep -oE '"pane_id": ?"[^"]+"' | cut -d'"' -f4 | grep -vxF "$pane" | head -1)
herdr pane run "$other" 'one theme nord'
sleep 8
herdr pane read "$other" --source recent-unwrapped --lines 80 >"$out/ghostty-pane.txt"
picture ghostty-herdr-nord
check "one theme in herdr reaches the open windows" \
  grep -E '^Ghostty +switched, open windows too' "$out/ghostty-pane.txt"
check "they have the new background" until_true 5 ghostty_is 2e2e/3434/4040
check "one theme leaves Terminal alone, as Ghostty is the choice" \
  shows_no_in "$out/ghostty-pane.txt" Terminal
herdr pane run "$other" 'clear; one font fira-code && one font size 16'
check "one font too" until_true 60 ghostty_has 'font-size = 16'
check "by the name that Ghostty knows" ghostty_has 'font-family = FiraCode Nerd Font'
sleep 5
herdr pane read "$other" --source recent-unwrapped --lines 80 >>"$out/ghostty-pane.txt"
picture ghostty-herdr-font
start_window beside 30x80 bash -c 'one theme nord; sleep 6'
sleep 5
picture ghostty-beside-terminal
wait_window beside 20
herdr server stop
sleep 2
killall ghostty
check "Ghostty quits again" until_true 20 ghostty_is_off
# As if nobody had chosen a font yet: that comes further down.
rm "$HOME/.local/state/one/font" "$HOME/.local/state/one/font-size"
person apple 30 type 'one terminal apple' 'one theme catppuccin' 'one status #picture'
check "back to Apple's Terminal" shows apple "apple, on this machine only"

flow "a setting of one's own, and one init again"
echo "alias hi='echo hello from me'" >>"$HOME/.config/one/shell.zsh"
sed -i '' 's/^sidebar_width = .*/sidebar_width = 40/' "$HOME/.config/herdr/config.toml"
person again 120 answer "$one" init
check "it is set up already" shows again "this machine is set up already"
person own 30 type 'hi' 'one diff' 'one theme shared' 'one status #picture'
check "one's own short command works" shows own "hello from me"
check "herdr's own setting stays" grep -x 'sidebar_width = 40' "$HOME/.config/herdr/config.toml"
check "back to the theme of the setup" window_has "One Tokyo Night"

flow "fonts"
person fonts 180 type 'one font #picture' 'one font hack #picture' 'one font size 16 #picture' \
  'one theme gruvbox #picture' 'clear; bat ~/code/hello/main.rs #picture' 'one status #picture'
check "one font says that it installs it" shows fonts "Hack isn't here yet. Homebrew installs it now"
check "one font switches" shows fonts "hack, on this machine only"
check "nothing failed" shows_no fonts "failed"
check "new windows have the theme, the font and the size" window_has "One Gruvbox + Hack 16"
check "the letters are Hack's" letters_are HackNF-Regular 16
rm "$HOME"/Library/Fonts/HackNerdFont*
sleep 5
person font-gone 180 type 'one status' 'one theme nord #picture' 'one font hack #picture'
check "a font that was deleted is missing" shows font-gone "missing: hack-nerd-font"
check "JetBrains Mono takes its place" shows font-gone "Hack isn't installed, so this has JetBrains Mono for now"
check "one font gets it again" test -e "$HOME/Library/Fonts/HackNerdFont-Regular.ttf"
check "nothing failed" shows_no font-gone "failed"
check "the letters are Hack's again" letters_are HackNF-Regular 16
person font-back 60 type 'one theme gruvbox'
check "also in a profile from before" window_has "One Gruvbox + Hack 16"
check "with Hack's letters" letters_are HackNF-Regular 16
start_window all-fonts 22x76 "$here/fonts.sh" "$one" "$here/../../fonts/fonts.txt" "$out/all-fonts.log"
wait_window all-fonts 900
check "Terminal shows each of them" bash -c "! grep -A5 FAILED '$out/all-fonts.log'"
say "$(tail -1 "$out/all-fonts.log")"
grep -oE '[^ ]+NerdFont-[^ ]+$' "$here/../../fonts/fonts.txt" >"$out/font-files.txt"
while IFS= read -r file; do
  check "Ghostty knows $file" ghostty_knows "$file"
done <"$out/font-files.txt"
start_window herdr-font 45x150 herdr
check "herdr runs" until_true 20 herdr workspace list
herdr pane run "$(herdrs_pane)" 'one font fira-code'
sleep 8
picture herdr-font
herdr server stop
wait_window herdr-font 20
restart_terminal
check "Terminal has a font from its next start, as one font says in herdr" letters_are FiraCodeNF-Reg 16

flow "editors"
git -C "$HOME/code/hello" config user.name Someone
git -C "$HOME/code/hello" config user.email someone@example.com
nvims() { (cd "$HOME" && find .config/nvim .local/share/nvim/lazy -type f -not -path '*/.git/*' -exec md5 -r {} + | sort); }
nvims >"$out/nvim-before.txt"
check "tmux has its usual keys, though EDITOR is Neovim" is \
  "$(/bin/zsh -ic 'tmux new -d "sleep 9" \; show -gv status-keys; tmux kill-server' 2>&1 | tail -1)" emacs
# shellcheck disable=SC2016 # it's for the shell in that window
person editor 180 type 'one editor #picture' 'echo "[$EDITOR]"' 'one editor vim #picture' 'exec zsh' \
  'echo "[$EDITOR]"' 'zsh' 'bindkey -lL main' 'exit' 'one theme rose-pine' 'one theme nord #picture'
check "EDITOR is Neovim before anyone chooses" shows editor "[nvim]"
check "then it's Vim" shows editor "[vim]"
check "a shell inside has the usual keys" shows editor "bindkey -A emacs main"
n_opens editor-vim vim
git_waits_for editor-vim-git vim
pkill -x vim
wait_window editor-vim-git 20
"$one" editor neovim >>"$out/editors.txt" 2>&1
start_window editor-neovim 40x130 /bin/zsh -ic "cd ~/code/hello && n --listen '$out/nvim.sock' main.rs"
sleep 5
check "plain Neovim has the theme" vim_colors one-terminal
check "it has no plugins" is "$(vim "exists(':Lazy')")" 0
check "it says nothing of an error" vim_quiet
picture editor-neovim
"$one" theme rose-pine >>"$out/editors.txt" 2>&1
sleep 2
check "an open one follows the theme" is "$(vim "synIDattr(hlID('Normal'),'bg#','gui')")" "#191724"
picture editor-neovim-theme
vim 'execute("qa!")' >/dev/null 2>&1
wait_window editor-neovim 20
"$one" editor lazyvim >>"$out/editors.txt" 2>&1
nvims >"$out/nvim-after.txt"
check "all of LazyVim is still there" cmp "$out/nvim-before.txt" "$out/nvim-after.txt"
person editor-helix 300 type 'one theme rose-pine' 'one editor helix #picture'
check "one editor says that it installs it" shows editor-helix "Helix isn't here yet. Homebrew installs it now: helix"
n_opens editor-helix-open hx
check "Helix finds nothing wrong with its settings" bash -c "! grep -iE 'config|theme' ~/.cache/helix/helix.log"
"$one" editor lazyvim >>"$out/editors.txt" 2>&1
check "nothing failed" bash -c "! grep failed '$out/editors.txt'"

flow "taking it away, as ~/.local/state/one/undo says"
cp "$HOME/.local/state/one/undo" "$out/undo.txt"
sed -i '' '/^# >>> one-terminal/,/^# <<< one-terminal/d' "$HOME/.zshrc"
# The commands in it, in its order. The one at its top is for the end, as it says there.
sed '1,/^## /d' "$out/undo.txt" | grep -oE '(^ *|: )(rm|defaults|brew uninstall) .*' |
  sed 's/^[: ]*//' >"$out/undo-commands.txt"
sed -n 's/^Last of all, .*: \(rm .*\)/\1/p' "$out/undo.txt" >>"$out/undo-commands.txt"
while IFS= read -r command; do
  check "$command" /bin/zsh -c "$command"
done <"$out/undo-commands.txt"
restart_terminal
check "Terminal is as before" window_has "$before"
open -a Terminal "$HOME"
sleep 4
picture gone-window
person gone 20 type 'printenv PATH' 'which nvim herdr starship #picture'
check "the shell has nothing to complain about" shows_no gone "no such file"
listing >"$out/home-after.txt"
diff "$out/home-before.txt" "$out/home-after.txt" | grep '^[<>]' >"$out/home-left.txt"
say "still in the home folder: see home-left.txt, $(grep -c '' "$out/home-left.txt") lines"

finish
