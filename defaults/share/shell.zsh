# What comes with `one` for zsh. `one` replaces this file when it updates, so don't change it:
# yours is ~/.config/one/shell.zsh, which loads this one first.
[[ -o interactive ]] || return 0

# start.zsh is read with zsh's own options and without aliases, whatever yours are.
function _one_start {
  emulate -L zsh
  setopt no_aliases
  source "$1/start.zsh"
}
_one_start "${${(%):-%x}:A:h}"
unfunction _one_start
# starship's prompt needs it.
[[ "$PROMPT" != *starship* ]] || setopt prompt_subst
