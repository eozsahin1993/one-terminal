" Your settings for Vim.
" Vim's own defaults: colors for code, and what most people expect. macOS turns them off.
unlet! skip_defaults_vim
source $VIMRUNTIME/defaults.vim
" The colors of `one theme`
silent! source ~/.local/share/one/defaults/vim/theme.vim
" What you add below wins.
