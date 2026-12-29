" The colors of `one theme`, for Vim, and for Neovim without LazyVim. `one` replaces this file when it
" updates: yours is ~/.vimrc, which loads this one.
if has('termguicolors') && !has('nvim') && $COLORTERM =~# '^\(truecolor\|24bit\)$'
  " Vim only knows how to say these colors to some terminals. tmux is another one.
  if empty(&t_8f)
    let &t_8f = "\<Esc>[38;2;%lu;%lu;%lum"
    let &t_8b = "\<Esc>[48;2;%lu;%lu;%lum"
  endif
  set termguicolors
endif
let &runtimepath .= ',' . fnameescape(expand('<sfile>:p:h'))
colorscheme one-terminal
