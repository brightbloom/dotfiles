-- Keymaps are automatically loaded on the VeryLazy event
-- Default keymaps that are always set: https://github.com/LazyVim/LazyVim/blob/main/lua/lazyvim/config/keymaps.lua
-- Add any additional keymaps here

vim.keymap.del({ "n", "t" }, "<C-/>")

local wk = require("which-key")
wk.add({
  { "<leader>l", group = "lsp/spell" },
  { "<leader>lr", vim.lsp.buf.rename, desc = "Rename symbol" },
  { "<leader>lh", vim.lsp.buf.hover, desc = "Hover info" },
  { "<leader>la", vim.lsp.buf.code_action, desc = "Code actions" },
  { "<leader>lf", vim.lsp.buf.format, desc = "Format" },
  { "<leader>ld", vim.lsp.buf.definition, desc = "Go to definition" },
  { "<leader>lD", vim.lsp.buf.declaration, desc = "Go to declaration" },
  { "<leader>li", vim.lsp.buf.implementation, desc = "Go to implementation" },
  { "<leader>lt", vim.lsp.buf.type_definition, desc = "Go to type definition" },
  { "<leader>lR", vim.lsp.buf.references, desc = "Find references" },
  { "<leader>ls", vim.lsp.buf.signature_help, desc = "Signature help" },
  {
    "<leader>lS",
    function()
      vim.wo.spell = not vim.wo.spell
      vim.notify("Spell check " .. (vim.wo.spell and "enabled" or "disabled"))
    end,
    desc = "Toggle spell check",
  },
  { "<leader>lz", "z=", desc = "Spelling suggestions", remap = true },
  { "<leader>lg", "zg", desc = "Add to dictionary", remap = true },
  { "<leader>lG", "zG", desc = "Add to temp dictionary", remap = true },
  { "<leader>lw", "zw", desc = "Mark as misspelled", remap = true },
  { "<leader>lW", "zW", desc = "Mark as temp misspelled", remap = true },
  { "<leader>lu", "zug", desc = "Undo add to dictionary", remap = true },
  { "<leader>lU", "zuw", desc = "Undo mark misspelled", remap = true },
})

vim.keymap.set("n", "<leader>r", vim.lsp.buf.rename, { desc = "Rename symbol" })
vim.keymap.set("n", "<leader>h", vim.lsp.buf.hover, { desc = "Hover info" })

vim.keymap.set("n", "<leader>n", "<cmd>enew<cr>", { desc = "New file" })

for i = 1, 9 do
  vim.keymap.set("n", "<A-" .. i .. ">", "<cmd>BufferLineGoToBuffer " .. i .. "<cr>", { desc = "Go to buffer " .. i })
end

vim.api.nvim_create_autocmd("TermOpen", {
  callback = function()
    local passthrough = {
      "<C-a>",
      "<C-b>",
      "<C-c>",
      "<C-d>",
      "<C-e>",
      "<C-f>",
      "<C-k>",
      "<C-l>",
      "<C-n>",
      "<C-p>",
      "<C-r>",
      "<C-u>",
      "<C-w>",
      "<C-z>",
    }
    for _, key in ipairs(passthrough) do
      vim.keymap.set("t", key, key, { buffer = true })
    end
  end,
})
