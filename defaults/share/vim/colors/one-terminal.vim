" Any theme of `one`, for Vim and for Neovim without LazyVim. `one theme` writes its colors to the file
" below. Where those can't be shown, it's the terminal's own 16, which follow `one theme` too.
highlight clear
if exists('syntax_on')
  syntax reset
endif
let g:colors_name = 'one-terminal'
unlet! g:one_terminal_colors
silent! source ~/.local/state/one/vim.vim

" What it's called in that file, and its number in the terminal
let s:numbers = {
      \ 'red': 1, 'green': 2, 'yellow': 3, 'blue': 4, 'purple': 5, 'cyan': 6, 'orange': 3, 'muted': 8,
      \ 'lighter_bg': 0, 'dark_bg': 0, 'selection': 8,
      \ }

function! s:set(group, fg, bg, ...) abort
  let l:line = 'highlight ' . a:group . ' term=NONE'
  for [l:where, l:name] in [['fg', a:fg], ['bg', a:bg]]
    let l:color = exists('g:one_terminal_colors') ? get(g:one_terminal_colors, l:name, 'NONE') : 'NONE'
    let l:line .= ' gui' . l:where . '=' . l:color . ' cterm' . l:where . '=' . get(s:numbers, l:name, 'NONE')
  endfor
  let l:style = a:0 ? a:1 : 'NONE'
  execute l:line 'gui=' . l:style 'cterm=' . l:style
endfunction

" Windows
call s:set('Normal', 'fg', 'bg')
call s:set('NormalFloat', 'fg', 'dark_bg')
call s:set('FloatBorder', 'muted', 'dark_bg')
call s:set('LineNr', 'muted', '')
call s:set('CursorLineNr', 'yellow', '', 'bold')
call s:set('CursorLine', '', 'lighter_bg')
call s:set('CursorColumn', '', 'lighter_bg')
call s:set('ColorColumn', '', 'lighter_bg')
call s:set('SignColumn', 'muted', '')
call s:set('FoldColumn', 'muted', '')
call s:set('Folded', 'muted', 'lighter_bg')
call s:set('EndOfBuffer', 'muted', '')
call s:set('NonText', 'muted', '')
call s:set('SpecialKey', 'muted', '')
call s:set('Whitespace', 'muted', '')
call s:set('Conceal', 'muted', '')
call s:set('VertSplit', 'muted', '')
call s:set('WinSeparator', 'muted', '')
call s:set('StatusLine', 'fg', 'lighter_bg', 'bold')
call s:set('StatusLineNC', 'muted', 'lighter_bg')
call s:set('TabLine', 'muted', 'lighter_bg')
call s:set('TabLineFill', 'muted', 'lighter_bg')
call s:set('TabLineSel', 'fg', '', 'bold')
call s:set('Visual', '', 'selection')
call s:set('Search', 'yellow', '', 'reverse')
call s:set('IncSearch', 'orange', '', 'reverse')
call s:set('CurSearch', 'orange', '', 'reverse')
call s:set('MatchParen', 'orange', '', 'bold,underline')
call s:set('Pmenu', 'fg', 'dark_bg')
call s:set('PmenuSel', 'blue', '', 'reverse')
call s:set('PmenuSbar', '', 'lighter_bg')
call s:set('PmenuThumb', '', 'selection')
call s:set('WildMenu', 'blue', '', 'reverse')
call s:set('Directory', 'blue', '')
call s:set('Title', 'blue', '', 'bold')
call s:set('Question', 'green', '')
call s:set('MoreMsg', 'green', '')
call s:set('ModeMsg', 'fg', '', 'bold')
call s:set('ErrorMsg', 'red', '')
call s:set('WarningMsg', 'yellow', '')

" Code
call s:set('Comment', 'muted', '')
call s:set('Constant', 'orange', '')
call s:set('String', 'green', '')
call s:set('Character', 'green', '')
call s:set('Identifier', 'fg', '')
call s:set('Function', 'blue', '')
call s:set('Statement', 'purple', '')
call s:set('Operator', 'cyan', '')
call s:set('PreProc', 'purple', '')
call s:set('Type', 'yellow', '')
call s:set('Special', 'cyan', '')
call s:set('Delimiter', 'fg', '')
call s:set('Underlined', 'cyan', '', 'underline')
call s:set('Ignore', 'muted', '')
call s:set('Error', 'red', '')
call s:set('Todo', 'yellow', '', 'bold')

" Changes, and what is wrong
call s:set('Added', 'green', '')
call s:set('Changed', 'yellow', '')
call s:set('Removed', 'red', '')
call s:set('DiffAdd', 'green', 'lighter_bg')
call s:set('DiffChange', '', 'lighter_bg')
call s:set('DiffText', 'yellow', 'lighter_bg', 'bold')
call s:set('DiffDelete', 'red', 'lighter_bg')
highlight! link diffAdded Added
highlight! link diffRemoved Removed
for [s:name, s:color] in [['Error', 'red'], ['Warn', 'yellow'], ['Info', 'blue'], ['Hint', 'cyan'], ['Ok', 'green']]
  call s:set('Diagnostic' . s:name, s:color, '')
endfor
for s:group in ['SpellBad', 'SpellCap', 'SpellRare', 'SpellLocal']
  call s:set(s:group, 'red', '', 'underline')
endfor
