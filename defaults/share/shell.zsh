# What comes with `one` for zsh. `one` replaces this file when it updates, so don't change it:
# yours is ~/.config/one/shell.zsh, which loads this one first.
# Whatever is set before or after it wins. So this sets nothing that you may have turned off without
# zsh showing it, such as an option: ~/.config/one/shell.zsh has a list of those to turn on.
[[ -o interactive ]] || return 0
_one=${${(%):-%x}:A:h}

# --- Where commands are: what isn't on the PATH goes before the system's folders, after yours
_one_brew=$HOMEBREW_PREFIX
for _one_name in /opt/homebrew /usr/local; do
  [[ -n $_one_brew || ! -x $_one_name/bin/brew ]] || _one_brew=$_one_name
done
for _one_name in ~/.local/bin ${_one_brew:+$_one_brew/bin} ${_one_brew:+$_one_brew/sbin}; do
  (( ! $path[(Ie)$_one_name] )) || continue
  _one_place=${path[(i)(/usr/local/bin|/usr/bin|/bin|/usr/sbin|/sbin)]}
  path=($path[1,_one_place-1] $_one_name $path[_one_place,-1])
done
unset _one_place
(( $fpath[(Ie)$_one/functions] )) || fpath+=($_one/functions)

# --- History: longer, if all of it is as macOS sets it
if [[ -n $HISTFILE && $HISTSIZE == 2000 && $SAVEHIST == 1000 ]]; then
  HISTSIZE=32768 SAVEHIST=32768
fi

# --- Up and down search for what is typed already, if they do what they do without any settings
if [[ -t 0 && -o zle ]]; then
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

# --- Tools. All of them take the terminal's own colors, so they follow `one theme`.
if (( ! $+BAT_THEME )) && [[ ! -e ${BAT_CONFIG_PATH:-${BAT_CONFIG_DIR:-${XDG_CONFIG_HOME:-~/.config}/bat}/config} ]]; then
  export BAT_THEME=ansi
fi
if (( $+commands[bat] && ! $+MANPAGER && ! $+PAGER )); then
  export MANPAGER="sh -c 'col -bx | bat -l man -p'"
fi
# Yours go last, as the last one counts. Only once, also in a shell inside a shell
if (( ! $+FZF_DEFAULT_OPTS_FILE )) && [[ $FZF_DEFAULT_OPTS != *--color=* ]]; then
  export FZF_DEFAULT_OPTS="--color=16 --height=40% --layout=reverse${FZF_DEFAULT_OPTS:+ $FZF_DEFAULT_OPTS}"
fi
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
    [[ ! -d $_one_brew/share/zsh/site-functions ]] || fpath+=($_one_brew/share/zsh/site-functions)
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
  if (( ! $+functions[fzf-history-widget] )); then
    # Ctrl-R past commands, Ctrl-T files, Alt-C folders, but not a key that does something of yours
    _one_keys="$(for map in emacs viins vicmd; do
      for key in '^R' '^T' '\ec' '^I'; do bindkey -M $map -L $key; done
    done)"
    _one_load fzf --zsh
    for _one_name in ${(f)_one_keys}; do
      case ${_one_name##* } in
        history-incremental-search-backward | redisplay | redo | transpose-chars | capitalize-word) ;;
        expand-or-complete | self-insert | undefined-key) ;;
        *) eval $_one_name ;;
      esac
    done
    unset _one_keys
  fi
  # Only in place of a prompt that nobody chose: zsh's and macOS's
  case $PROMPT$RPROMPT in
    '%m%# ' | '%n@%m %1~ %# ') (( $+functions[p10k] )) || _one_load starship init zsh --print-full-init ;;
  esac
fi
if (( $+functions[z] + $+aliases[z] == 0 )); then
  # It takes zi too, which zinit has
  _one_zi=(${(kv)aliases[(I)zi]} "$functions[zi]")
  _one_load zoxide init zsh  # z <part of a folder's name>
  (( $#_one_zi < 3 )) || alias zi=$_one_zi[2]
  [[ -z $_one_zi[-1] ]] || functions[zi]=$_one_zi[-1]
  unset _one_zi
fi

# --- Short commands. ls, cd and all other names that macOS has stay as they are, for scripts and agents.
function _one_free { (( $+aliases[$1] + $+functions[$1] + $+commands[$1] + $+builtins[$1] == 0 )) }
# Functions, not aliases: zsh can't read a function of your own by the name of an alias.
function _one_short {
  _one_free $1 || return 0
  functions[$1]="$2 \"\$@\""
  # Tab does what it does after the long one, if that has only options.
  [[ $2 == *' '[^-]* ]] || (( ! $+_comps[${2%% *}] )) || compdef $1=${2%% *}
}

_one_short l 'eza --icons=auto --group-directories-first'
_one_short ll 'eza --icons=auto --group-directories-first -l --git'
_one_short la 'eza --icons=auto --group-directories-first -l --git -a'
_one_short lt 'eza --icons=auto --group-directories-first --tree --level=2'
_one_short lta 'eza --icons=auto --group-directories-first --tree --level=2 -a'
_one_short .. 'cd ..'
_one_short ... 'cd ../..'
_one_short .... 'cd ../../..'

_one_short n nvim
_one_short g git
_one_short gcm 'git commit -m'
_one_short gcam 'git commit -a -m'
_one_short gcad 'git commit -a --amend'
_one_short lg lazygit
_one_short d docker
_one_short t 'tmux attach || tmux new -s Work'
_one_short h herdr

# Agents, each as it starts by itself, and herdr tabs with Neovim, an agent and a shell
_one_short c opencode
_one_short cx claude
_one_short cy codex
_one_short ic 'hdl c'
_one_short ix 'hdl cx'
_one_short icx 'hdl c cx'

# Each file in functions/ is one command. zsh reads it when it is first used.
autoload -Uz _one_split
for _one_name in $_one/functions/[a-z]*(N:t); do
  ! _one_free $_one_name || autoload -Uz $_one_name
done
unset _one _one_name _one_brew
unfunction _one_free _one_short _one_load
