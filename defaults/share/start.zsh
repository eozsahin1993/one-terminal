# What shell.zsh loads, from inside a function: all but what is exported or global ends with it.
# Whatever someone sets before or after it wins. So this sets nothing that they may have turned off
# without zsh showing it, such as an option: ~/.config/one/shell.zsh has a list of those to turn on.
local one=$1 brew=$HOMEBREW_PREFIX name map key editor keymap
local -a lines keys
local -i place

# --- Where commands are: what isn't on the PATH goes before the system's folders, after theirs
for name in /opt/homebrew /usr/local; do
  [[ -n $brew || ! -x $name/bin/brew ]] || brew=$name
done
for name in ~/.local/bin ${brew:+$brew/bin} ${brew:+$brew/sbin}; do
  (( ! $path[(Ie)$name] )) || continue
  place=${path[(i)(/usr/local/bin|/usr/bin|/bin|/usr/sbin|/sbin)]}
  path=("${(@)path[1,place-1]}" $name "${(@)path[place,-1]}")
done
(( $fpath[(Ie)$one/functions] )) || fpath+=($one/functions)

# --- History: longer, if all of it is as macOS sets it
if [[ -n $HISTFILE && $HISTSIZE == 2000 && $SAVEHIST == 1000 ]]; then
  HISTSIZE=32768 SAVEHIST=32768
fi

# --- Tools. All of them take the terminal's own colors, so they follow `one theme`.
if (( ! $+BAT_THEME && ! $+BAT_THEME_DARK && ! $+BAT_THEME_LIGHT )) && [[ $BAT_OPTS != *--theme* &&
  ! -e ${BAT_CONFIG_PATH:-${BAT_CONFIG_DIR:-${XDG_CONFIG_HOME:-$HOME/.config}/bat}/config} ]]; then
  export BAT_THEME=ansi
fi
if (( $+commands[bat] && ! $+MANPAGER )); then
  # man prefers it to PAGER, so it looks for that itself.
  export MANPAGER="sh -c 'if [ -n \"\$PAGER\" ]; then exec \$PAGER; fi; col -bx | bat -l man -p'"
fi
# Theirs go last, as the last one counts. Only once, also in a shell inside a shell
if (( ! $+FZF_DEFAULT_OPTS_FILE )) && [[ $FZF_DEFAULT_OPTS != *--color=* ]]; then
  export FZF_DEFAULT_OPTS="--color=16 --height=${FZF_TMUX_HEIGHT:-40%} --layout=reverse${FZF_DEFAULT_OPTS:+ $FZF_DEFAULT_OPTS}"
fi
# The first prompt that is there: theirs, which syncs, starship's usual place, ours, which
# `one prompt` writes. Also if the one that this shell was handed is gone.
if [[ ! -r $STARSHIP_CONFIG || $STARSHIP_CONFIG == $one/starship.toml ]]; then
  for name in ~/.config/one/starship.toml ~/.config/starship.toml $one/starship.toml; do
    [[ -r $name ]] || continue
    export STARSHIP_CONFIG=$name
    break
  done
fi

# _one_load <tool> <arguments>: runs the shell lines that a tool prints. They are kept until the
# tool changes, as starting each tool for them takes longer than all the rest here.
function _one_load {
  local tool=${commands[$1]:A} kept=~/.cache/one/$1.zsh first
  [[ -n $tool ]] || return 0
  # zoxide writes these two into its lines.
  local about="# $tool $_ZO_ECHO $_ZO_RESOLVE_SYMLINKS"
  [[ ! -r $kept ]] || IFS= read -r first <$kept
  if [[ $first != $about || $tool -nt $kept ]]; then
    local lines new=$kept.$$
    lines=$("$@") || return 0
    # It may be a folder that can't be written to.
    if ! { mkdir -p ${kept:h} && print -r -- $about$'\n'$lines >$new && mv -f $new $kept } 2>/dev/null; then
      eval $lines
      return
    fi
  fi
  source $kept
}

# Have they chosen vi's keys, in what was read before this?
function _one_vi {
  setopt local_options extended_glob
  local file=${ZDOTDIR:-~}/.zshrc line
  [[ -r $file ]] || return
  for line in ${(f)"$(<$file)"}; do
    [[ $line != [[:space:]]#\#* && $line == *(bindkey[[:space:]]##-v|vi-mode|-o[[:space:]]##vi)* ]] && return
  done
  return 1
}

# --- Editor: what `one editor` has, for git, herdr and all else that asks for one, and for `n`
for name in ~/.local/state/one/editor ~/.config/one/editor; do
  [[ -z $editor && -r $name ]] || continue
  lines=(${${${(f)"$(<$name)"}%%\#*}//[[:space:]]})
  editor=$lines[1]
done
case $editor in  # src/core/editor.rs has the same list
  vim) ;;
  helix) editor=hx ;;
  *) editor=nvim ;;
esac
# One that isn't installed, as after a `one pull`, is no use: then what there is.
for name in $editor nvim vim; do
  (( $+commands[$name] )) || continue
  editor=$name
  break
done
# zsh takes vi's keys if there is a "vi" in EDITOR. It looks when it loads its keys, which this has it
# do before EDITOR is set. A shell inside this one has it from the start, so _ONE_EDITOR tells that one
# that it's ours, and which keys there were without it.
keymap=${${(z)"$(bindkey -lL main)"}[3]}
if [[ $keymap == viins && $_ONE_EDITOR == "emacs $EDITOR" && $VISUAL != *vi* ]] && ! _one_vi; then
  # Back, with the keys that were set by now, such as macOS's: they went to vi's.
  lines=("${(@f)$(bindkey -d; bindkey -M viins -L)}")
  keys=("${(@f)$(bindkey -M viins -L)}")
  bindkey -e
  for key in ${keys:|lines}; do
    [[ $key == *' self-insert' ]] || eval ${key/-M viins/-M emacs}
  done
  keymap=emacs
fi
# One that they have set themselves wins.
if [[ -z $EDITOR || $EDITOR == "${_ONE_EDITOR#* }" ]]; then
  if (( $+commands[$editor] )); then
    export EDITOR=$editor _ONE_EDITOR="$keymap $editor"
  else
    unset EDITOR _ONE_EDITOR
  fi
fi

# --- Keys, completion and prompt. Without a terminal, as in an agent's shell, there is nothing to set.
if [[ -t 0 && -o zle && $TERM != dumb ]]; then
  # Up and down search for what is typed already, if they do what they do without any settings.
  # macOS sets the second pair.
  name="$(for key in '^[[A' '^[[B' '^[OA' '^[OB'; do bindkey $key; done)"
  if [[ ${(j: :)${(f)name}##* } == 'up-line-or-history down-line-or-history up-line-or-'(history|search)' down-line-or-'(history|search) ]]; then
    autoload -Uz up-line-or-beginning-search down-line-or-beginning-search
    zle -N up-line-or-beginning-search
    zle -N down-line-or-beginning-search
    bindkey '^[[A' up-line-or-beginning-search '^[OA' up-line-or-beginning-search
    bindkey '^[[B' down-line-or-beginning-search '^[OB' down-line-or-beginning-search
  fi

  if (( ! $+functions[compdef] )); then
    [[ ! -d $brew/share/zsh/site-functions ]] || fpath+=($brew/share/zsh/site-functions)
    autoload -Uz compinit
    local dump=~/.cache/one/zcompdump
    local -a fresh=($dump(N.mh-24))
    if (( $#fresh )) && [[ -r $dump.for && "$(<$dump.for)" == "$fpath" ]]; then
      compinit -C -d $dump
    else  # looks for new completions, once a day and when there are other folders with some
      mkdir -p ${dump:h} 2>/dev/null
      compinit -i -d $dump
      { touch $dump && print -r -- "$fpath" >$dump.for } 2>/dev/null
    fi
    zmodload zsh/complist
    bindkey -M menuselect '^[[Z' reverse-menu-complete
    local -A styles=(menu select list-colors '' matcher-list 'm:{a-zA-Z}={A-Za-z}')
    for name in ${(k)styles}; do
      [[ -n "$(zstyle -L '*' $name)" ]] || zstyle ':completion:*' $name $styles[$name]
    done
  fi

  if (( ! $+functions[fzf-history-widget] )); then
    # Ctrl-R past commands, Ctrl-T files, Alt-C folders, but not a key that someone has changed.
    # These are zsh's own, in the order of the loop.
    local -a untouched=(
      history-incremental-search-backward transpose-chars capitalize-word expand-or-complete
      redisplay self-insert undefined-key expand-or-complete
      redo undefined-key undefined-key undefined-key
    )
    keys=("${(@f)$(for map in emacs viins vicmd; do
      for key in '^R' '^T' '\ec' '^I'; do bindkey -M $map -L $key; done
    done)}")
    _one_load fzf --zsh
    for (( place = 1; place <= $#keys; place++ )); do
      [[ ${keys[place]##* } == $untouched[place] ]] || eval $keys[place]
    done
  fi

  # A tool that comes when it's first used: `one` asks, installs it, and then it runs. Where nobody can
  # answer, such as in a script or a pipe, it fails as always.
  if (( ! $+functions[command_not_found_handler] )); then
    function command_not_found_handler {
      emulate -L zsh
      # src/core/setup.rs has the same list
      if [[ $1 == (gh|lazygit|btop|fastfetch|tmux|tldr|dust|lazydocker|mise) ]] &&
        [[ -o interactive && -t 0 && -t 1 && -t 2 ]] && (( $+commands[one] )); then
        command one tools $1 || return 127
        rehash
        if (( $+commands[$1] )); then
          command "$@"
          return
        fi
      fi
      print -ru2 -- "zsh: command not found: $1"
      return 127
    }
  fi

  # Only in place of a prompt that nobody chose: zsh's and macOS's
  if [[ $PROMPT$RPROMPT == ('%m%# '|'%n@%m %1~ %# ') ]] && (( ! $+functions[p10k] )); then
    name=$PROMPT2
    _one_load starship init zsh --print-full-init
    [[ $name == '%_> ' ]] || PROMPT2=$name
  fi
fi

# Not kept, as fzf's lines are: mise writes this shell's PATH into its own. After our handler for unknown
# commands, which it calls.
if (( $+commands[mise] && ! $+functions[mise] )); then
  eval "$(command mise activate zsh)"
fi

if (( $+functions[z] + $+aliases[z] == 0 )); then
  # It takes zi too, which zinit has.
  local had=$+aliases[zi] alias=$aliases[zi] function=$functions[zi]
  _one_load zoxide init zsh  # z <part of a folder's name>
  (( ! had )) || aliases[zi]=$alias
  [[ -z $function ]] || functions[zi]=$function
fi

# --- Short commands. ls, cd and all other names that macOS has stay as they are, for scripts and agents.
function _one_free { (( $+aliases[$1] + $+functions[$1] + $+commands[$1] + $+builtins[$1] == 0 )) }
# Functions, not aliases: zsh can't read a function of someone's own by the name of an alias. It
# looks when it runs, so a program or an alias that came after this counts too.
function _one_short {
  _one_free $1 || return 0
  functions[$1]="if (( \$+commands[$1] )); then command $1 \"\$@\"; else eval ${(qq):-$2 \"\$@\"}; fi"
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

_one_short n $editor
_one_short g git
_one_short gcm 'git commit -m'
_one_short gcam 'git commit -a -m'
_one_short gcad 'git commit -a --amend'
_one_short lg lazygit
_one_short d docker
_one_short t 'tmux attach || (( $? == 127 )) || tmux new -s Work'  # 127: it isn't here
_one_short h herdr

# Agents, each as it starts by itself, and herdr tabs with your editor, an agent and a shell
_one_short c opencode
_one_short cx claude
_one_short cy codex
_one_short ic 'hdl c'
_one_short ix 'hdl cx'
_one_short icx 'hdl c cx'

# Each file in functions/ is one command. zsh reads it when it is first used.
autoload -Uz _one_split
for name in $one/functions/[a-z]*(N:t); do
  ! _one_free $name || autoload -Uz $name
done
unfunction _one_free _one_short _one_load _one_vi
