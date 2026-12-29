-- Your Neovim. This line loads what comes with `one`: LazyVim, in the colors of `one theme`. With
-- `one editor neovim`, it's only those colors, and none of the files below.
dofile(vim.env.HOME .. "/.local/share/one/defaults/nvim/init.lua")

-- What is yours goes in files beside this one, and wins:
--   lua/plugins/<any name>.lua   plugins, and settings of those that LazyVim has: lazyvim.org/configuration/plugins
--   lua/config/options.lua, keymaps.lua, autocmds.lua
-- lazy-lock.json there says which version of each plugin you have. :Lazy update gets newer ones.
