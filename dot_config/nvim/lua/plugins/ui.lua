return {
  {
    "snacks.nvim",
    opts = {
      dashboard = { enabled = false },
    },
  },

  {
    "ray-x/aurora",
    init = function()
      vim.g.aurora_italic = 1
      vim.g.aurora_transparent = 1
      vim.g.aurora_bold = 1
      vim.g.aurora_darker = 1
    end,
    config = function()
      vim.cmd.colorscheme("tokyonight-moon")
      -- override defaults
      -- vim.api.nvim_set_hl(0, "@number", { fg = "#e933e3" })
    end,
  },

  {
    "nvim-neo-tree/neo-tree.nvim",
    opts = {
      event_handlers = {
        {
          event = "neo_tree_buffer_enter",
          handler = function()
            local state = require("neo-tree.sources.manager").get_state("filesystem")
            if state and state.path then
              vim.cmd("tcd " .. vim.fn.fnameescape(state.path))
            end
          end,
        },
      },
    },
  },

  {
    "folke/which-key.nvim",
    config = function(_, opts)
      local wk = require("which-key")
      wk.setup(opts)

      local State = require("which-key.state")
      local View = require("which-key.view")
      local orig_check = State.check

      function State.check(state, key)
        if View.valid() then
          if key == "?" then
            state.filter.expand = not state.filter.expand
            View.show()
            return state.node
          elseif key == "/" then
            View.hide()
            State.stop()
            vim.schedule(function()
              Snacks.picker.keymaps()
            end)
            return nil
          end
        end
        return orig_check(state, key)
      end
    end,
  },

  {
    "folke/noice.nvim",
    opts = {
      lsp = {
        signature = { enabled = false },
      },
    },
  },

  {
    "ray-x/lsp_signature.nvim",
    event = "LspAttach",
    opts = {
      hint_enable = false,
    },
  },

  {
    "akinsho/toggleterm.nvim",
    version = "*",
    keys = {
      { "<C-/><C-/>", desc = "Toggle terminal" },
      { "<leader>tb", desc = "Build terminal" },
      { "<leader>ts", desc = "Serial terminal" },
      { "<leader>tf", desc = "Flash terminal" },
      { "<leader>tl", desc = "List terminals" },
    },
    opts = {
      size = function(term)
        if term.direction == "horizontal" then
          return math.floor(vim.o.lines * 0.3)
        elseif term.direction == "vertical" then
          return math.floor(vim.o.columns * 0.4)
        end
      end,
      dir = "git_dir",
      direction = "horizontal",
      shade_terminals = false,
      float_opts = {
        border = "rounded",
      },
    },
    config = function(_, opts)
      require("toggleterm").setup(opts)

      local Terminal = require("toggleterm.terminal").Terminal

      local dir = "git_dir"
      local build = Terminal:new({ count = 2, display_name = "build", dir = dir })
      local serial = Terminal:new({ count = 3, display_name = "serial", dir = dir })
      local flash = Terminal:new({ count = 4, display_name = "flash", dir = dir })

      local function switch_to(term)
        for _, t in ipairs(require("toggleterm.terminal").get_all()) do
          if t:is_open() and t.id ~= term.id then
            t:close()
          end
        end
        if not term:is_open() then
          term:open()
        end
      end

      vim.keymap.set({ "n", "t" }, "<C-/><C-/>", "<cmd>ToggleTerm<cr>", { desc = "Toggle terminal" })
      vim.keymap.set("n", "<leader>tb", function()
        switch_to(build)
      end, { desc = "Build terminal" })
      vim.keymap.set("n", "<leader>ts", function()
        switch_to(serial)
      end, { desc = "Serial terminal" })
      vim.keymap.set("n", "<leader>tf", function()
        switch_to(flash)
      end, { desc = "Flash terminal" })

      vim.keymap.set("n", "<leader>tl", function()
        local terms = require("toggleterm.terminal").get_all()
        if #terms == 0 then
          vim.notify("No terminals open", vim.log.levels.INFO)
          return
        end
        vim.ui.select(terms, {
          prompt = "Terminals",
          format_item = function(term)
            return (term.display_name or ("Terminal " .. term.id)) .. (term:is_open() and " (open)" or "")
          end,
        }, function(term)
          if term then
            switch_to(term)
          end
        end)
      end, { desc = "List terminals" })

      vim.keymap.set("t", "<Esc><Esc>", "<C-\\><C-n>", { desc = "Exit terminal mode" })

      local maximized = false
      local saved_size = nil
      vim.keymap.set({ "t", "n" }, "<C-/><C-m>", function()
        if maximized then
          vim.cmd("resize " .. saved_size)
          maximized = false
        else
          saved_size = vim.api.nvim_win_get_height(0)
          vim.cmd("resize")
          maximized = true
        end
      end, { desc = "Maximize/restore terminal" })
    end,
  },
}
