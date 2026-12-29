-- The colors of `one theme`. It writes them to a file, and open windows follow when that changes.
local M = {}

local folder = vim.env.HOME .. "/.local/state/one"
local set -- the colorscheme that this set last
local watcher

local function apply()
  if not LazyVim then
    -- No plugin to draw it: the same colors as in Vim
    set = "one-terminal"
    vim.cmd.colorscheme(set)
    return
  end
  local ok, theme = pcall(dofile, folder .. "/nvim.lua")
  if not ok or type(theme) ~= "table" then
    theme = { colorscheme = "tokyonight-night" }
  end
  if theme.colors then
    -- One's own settings for aether stay, such as transparent = true.
    local opts = vim.deepcopy(LazyVim.opts("aether"))
    opts.colors = theme.colors
    require("aether").setup(opts)
  end
  set = theme.colorscheme or "aether"
  vim.cmd.colorscheme(set)
  -- What a plugin calls the theme may differ from the name it is loaded by.
  set = vim.g.colors_name
end

function M.load()
  apply()
  if watcher then
    return
  end
  -- The folder, not the file: each switch puts a new file in its place.
  vim.fn.mkdir(folder, "p")
  watcher = vim.uv.new_fs_event()
  local wait = vim.uv.new_timer()
  watcher:start(folder, {}, function(_, name)
    if name and name ~= "nvim.lua" then
      return
    end
    wait:start(50, 0, vim.schedule_wrap(function()
      -- Not if they have picked another one since, with :colorscheme
      if vim.g.colors_name == set then
        apply()
      end
    end))
  end)
end

return M
