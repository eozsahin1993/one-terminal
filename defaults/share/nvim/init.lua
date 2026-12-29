-- LazyVim with its defaults, in the colors of `one theme`. `one` replaces this file when it
-- updates: yours is ~/.config/nvim/init.lua, which loads this one.
local here = vim.fn.fnamemodify(debug.getinfo(1, "S").source:sub(2), ":p:h")
local config = vim.fn.stdpath("config")

-- The versions that `one` was tested with, until there are some of one's own
local lock = config .. "/lazy-lock.json"
if not vim.uv.fs_stat(lock) then
  vim.uv.fs_copyfile(here .. "/lazy-lock.json", lock)
end

-- lazy.nvim, and LazyVim too: it names most of the plugins. lazy.nvim forgets the versions of those
-- that it doesn't know of yet when it gets LazyVim itself.
local plugins = vim.fn.stdpath("data") .. "/lazy/"
local ok, versions = pcall(function()
  return vim.json.decode(table.concat(vim.fn.readfile(lock), "\n"))
end)
for name, fallback in pairs({ ["lazy.nvim"] = "stable", LazyVim = "origin/HEAD" }) do
  local folder = plugins .. name
  if not vim.uv.fs_stat(folder) then
    local version = ok and versions[name] and versions[name].commit or fallback
    local repo = "https://github.com/" .. (name == "LazyVim" and "LazyVim/" or "folke/") .. name .. ".git"
    -- In a folder beside it first: one that is only half there would never be mended.
    local new = folder .. ".new"
    vim.fn.delete(new, "rf")
    local said = vim.fn.system({ "git", "clone", "--quiet", "--filter=blob:none", "--no-checkout", repo, new })
    if vim.v.shell_error == 0 then
      said = vim.fn.system({ "git", "-C", new, "checkout", "--quiet", version })
    end
    if vim.v.shell_error ~= 0 then
      vim.fn.delete(new, "rf")
      vim.notify("Couldn't get Neovim's plugins, so this is plain Neovim. The next start tries again.\n" .. said, vim.log.levels.WARN)
      return
    end
    vim.uv.fs_rename(new, folder)
  end
end
vim.opt.rtp:prepend(plugins .. "lazy.nvim")

local spec = {
  { "LazyVim/LazyVim", import = "lazyvim.plugins" },
  {
    "LazyVim/LazyVim",
    opts = {
      colorscheme = function()
        require("one.theme").load()
      end,
      -- No news of LazyVim and Neovim at the start
      news = { lazyvim = false, neovim = false },
    },
  },
  -- Draws any theme from its colors
  {
    "omacom/aether.nvim",
    branch = "v3",
    name = "aether",
    lazy = true,
    opts = {
      on_highlights = function(groups, colors)
        groups.CursorLine = { bg = colors.lighter_bg }
      end,
    },
  },
}
if vim.uv.fs_stat(config .. "/lua/plugins") or vim.uv.fs_stat(config .. "/lua/plugins.lua") then
  table.insert(spec, { import = "plugins" })
end

require("lazy").setup({
  spec = spec,
  install = { colorscheme = { "tokyonight", "habamax" } },
  performance = {
    rtp = {
      paths = { here },
      disabled_plugins = { "gzip", "tarPlugin", "tohtml", "tutor", "zipPlugin" },
    },
  },
})
