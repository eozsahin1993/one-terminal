# What comes with `one` for zsh. `one` replaces this file when it updates, so don't change it:
# yours is ~/.config/one/shell.zsh, which loads this one first.
# Whatever your ~/.zshrc has set before stays: names that are taken, your prompt, your completion.
[[ -o interactive ]] || return 0
_one=${${(%):-%x}:A:h}

typeset -U path fpath
# Homebrew's folder, if no profile has added it: /opt/homebrew on Apple Macs, /usr/local on Intel ones
if [[ -z $HOMEBREW_PREFIX ]]; then
  for _one_name in /opt/homebrew /usr/local; do
    [[ -x $_one_name/bin/brew ]] || continue
    export HOMEBREW_PREFIX=$_one_name
    path=($_one_name/{bin,sbin} $path)
    break
  done
fi
path=(~/.local/bin $path)
fpath+=($_one/functions)

# --- Keys and history. Without a terminal, as in an agent's shell, there is nothing to set.
if [[ -t 0 && -o zle ]]; then
  # zsh takes vi's keys by itself if EDITOR has "vi" in it, as the nvim from below has in a shell
  # inside a shell. Not if ~/.zshrc asks for them.
  if [[ $EDITOR == nvim && -z $VISUAL && "$(<${ZDOTDIR:-~}/.zshrc)" != *(bindkey -v|vi-mode)* ]] 2>/dev/null; then
    bindkey -e
  fi
  # Up and down search for what is typed already, if they are still zsh's or macOS's
  _one_keys="$(bindkey '^[[A'; bindkey '^[OA'; bindkey '^[[B'; bindkey '^[OB')"
  for _one_name in {up,down}-line-or-{history,search} undefined-key; do
    _one_keys=${_one_keys//\" $_one_name/}
  done
  if [[ $_one_keys != *'" '* ]]; then
    autoload -Uz up-line-or-beginning-search down-line-or-beginning-search
    zle -N up-line-or-beginning-search
    zle -N down-line-or-beginning-search
    bindkey '^[[A' up-line-or-beginning-search '^[OA' up-line-or-beginning-search
    bindkey '^[[B' down-line-or-beginning-search '^[OB' down-line-or-beginning-search
  fi
  unset _one_keys
fi
: ${HISTFILE:=~/.zsh_history}
(( HISTSIZE >= 32768 )) || HISTSIZE=32768
(( SAVEHIST >= 32768 )) || SAVEHIST=32768
setopt share_history hist_ignore_all_dups hist_ignore_space hist_reduce_blanks hist_verify
setopt auto_cd interactive_comments complete_in_word always_to_end no_beep

# --- Tools. All of them take the terminal's own colors, so they follow `one theme`.
if (( $+commands[nvim] )); then
  export EDITOR=${EDITOR:-nvim}
  export SUDO_EDITOR=${SUDO_EDITOR:-$EDITOR}
fi
export BAT_THEME=${BAT_THEME:-ansi}
if (( $+commands[bat] )) && [[ -z $MANPAGER ]]; then
  export MANPAGER="sh -c 'col -bx | bat -l man -p'"
fi
# Only once, also in a shell inside a shell
[[ $FZF_DEFAULT_OPTS == *--color=* ]] ||
  export FZF_DEFAULT_OPTS="--color=16 --height=40% --layout=reverse${FZF_DEFAULT_OPTS:+ $FZF_DEFAULT_OPTS}"
# The first prompt that is there: theirs, which syncs, starship's usual place, ours
if [[ -z $STARSHIP_CONFIG || $STARSHIP_CONFIG == $_one/starship.toml ]]; then
  for _one_name in ~/.config/one/starship.toml ~/.config/starship.toml $_one/starship.toml; do
    [[ -r $_one_name ]] || continue
    export STARSHIP_CONFIG=$_one_name
    break
  done
fi

# _one_load <tool> <arguments>: runs the shell lines that a tool prints. They are kept until the
# tool changes, as starting each tool for them takes longer than all the rest here.
function _one_load {
  local tool=${commands[$1]:A} kept=~/.cache/one/$1.zsh first
  [[ -n $tool ]] || return 0
  [[ ! -r $kept ]] || IFS= read -r first <$kept
  if [[ $first != "# $tool" || $tool -nt $kept ]]; then
    local lines new=$kept.$$
    lines=$("$@") || return 0
    # It may be a folder that can't be written to.
    if ! { mkdir -p ${kept:h} && print -r -- "# $tool"$'\n'"$lines" >$new && mv -f $new $kept } 2>/dev/null; then
      eval $lines
      return
    fi
  fi
  source $kept
}

if [[ -t 0 && -o zle && $TERM != dumb ]]; then
  if (( ! $+functions[compdef] )); then
    [[ ! -d $HOMEBREW_PREFIX/share/zsh/site-functions ]] || fpath+=($HOMEBREW_PREFIX/share/zsh/site-functions)
    autoload -Uz compinit
    function {
      local dump=~/.cache/one/zcompdump
      local -a fresh=($dump(N.mh-24))
      if (( $#fresh )); then
        compinit -C -d $dump
      else  # looks for new completions, once a day
        mkdir -p ${dump:h} 2>/dev/null
        compinit -i -d $dump
        touch $dump 2>/dev/null
      fi
    }
    zstyle ':completion:*' menu select
    zstyle ':completion:*' matcher-list 'm:{a-zA-Z}={A-Za-z}' 'r:|=* l:|=*'
    zstyle ':completion:*' list-colors ''
    zmodload zsh/complist
    bindkey -M menuselect '^[[Z' reverse-menu-complete
  fi
  (( $+functions[fzf-history-widget] )) || _one_load fzf --zsh  # Ctrl-R past commands, Ctrl-T files, Alt-C folders
  # Only in place of a prompt that nobody chose: zsh's and macOS's
  case $PROMPT in
    '%m%# ' | '%n@%m %1~ %# ') (( $+functions[p10k] )) || _one_load starship init zsh --print-full-init ;;
  esac
fi
if (( $+functions[z] + $+aliases[z] == 0 )); then
  _one_zi=$aliases[zi]
  _one_load zoxide init zsh  # z <part of a folder's name>
  # It takes zi too, which zinit has
  [[ -z $_one_zi ]] || alias zi=$_one_zi
  unset _one_zi
fi

# --- Short commands. ls, cd and all other names that macOS has stay as they are, for scripts and agents.
function _one_free { (( $+aliases[$1] + $+functions[$1] + $+commands[$1] + $+builtins[$1] == 0 )) }
function _one_alias { ! _one_free $1 || alias -- $1=$2 }

_one_alias l 'eza --icons=auto --group-directories-first'
_one_alias ll 'eza --icons=auto --group-directories-first -l --git'
_one_alias la 'eza --icons=auto --group-directories-first -l --git -a'
_one_alias lt 'eza --icons=auto --group-directories-first --tree --level=2'
_one_alias lta 'eza --icons=auto --group-directories-first --tree --level=2 -a'
_one_alias .. 'cd ..'
_one_alias ... 'cd ../..'
_one_alias .... 'cd ../../..'

_one_alias n nvim
_one_alias g git
_one_alias gcm 'git commit -m'
_one_alias gcam 'git commit -a -m'
_one_alias gcad 'git commit -a --amend'
_one_alias lg lazygit
_one_alias d docker
_one_alias t 'tmux attach || tmux new -s Work'
_one_alias h herdr

# Agents, and herdr tabs with Neovim, an agent and a shell
_one_alias c 'opencode --auto'
_one_alias cx 'claude --permission-mode auto'
_one_alias cy 'codex --approve-for-me'
_one_alias ic 'hdl c'
_one_alias ix 'hdl cx'
_one_alias icx 'hdl c cx'

# Each file in functions/ is one command. zsh reads it when it is first used.
autoload -Uz _one_split
for _one_name in $_one/functions/[a-z]*(N:t); do
  ! _one_free $_one_name || autoload -Uz $_one_name
done
unset _one _one_name
unfunction _one_free _one_alias _one_load
