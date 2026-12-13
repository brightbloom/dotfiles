local query_driver = "--query-driver=" .. vim.fn.expand("~/zephyr-sdk-*/arm-zephyr-eabi/bin/arm-zephyr-eabi-gcc")

local function register_lsp(name, config)
  local configs = require("lspconfig.configs")
  if not configs[name] then
    configs[name] = { default_config = config }
  end
  require("lspconfig")[name].setup({})
end

return {
  {
    "nvim-treesitter/nvim-treesitter",
    opts = {
      ensure_installed = { "cpp", "devicetree", "kconfig" },
    },
  },

  {
    "LazyVim/LazyVim",
    init = function()
      vim.filetype.add({
        extension = {
          overlay = "dts",
          dts = "dts",
          dtsi = "dts",
        },
        filename = {
          ["Kconfig"] = "kconfig",
        },
        pattern = {
          ["Kconfig%..*"] = "kconfig",
        },
      })

      vim.api.nvim_create_autocmd("FileType", {
        pattern = { "conf", "cfg" },
        callback = function(ev)
          vim.keymap.set("n", "gd", function()
            local sym = vim.api.nvim_get_current_line():match("^%s*#?%s*CONFIG_([%w_]+)")
            if not sym then return end
            local root = vim.fs.root(0, ".git") or vim.fn.getcwd()
            local results = vim.fn.systemlist({ "rg", "-n", "--no-ignore", "--glob", "Kconfig*", "^\\s*(menu)?config\\s+" .. sym .. "$", root })
            if #results == 0 then
              vim.notify("Kconfig definition not found: " .. sym, vim.log.levels.WARN)
              return
            end
            local file, lnum = results[1]:match("^(.+):(%d+):")
            if file and lnum then
              vim.cmd("edit " .. vim.fn.fnameescape(file))
              vim.api.nvim_win_set_cursor(0, { tonumber(lnum), 0 })
            end
          end, { buffer = ev.buf, desc = "Go to Kconfig definition" })
        end,
      })
    end,
  },

  {
    "neovim/nvim-lspconfig",
    opts = {
      servers = {
        clangd = {},
      },
      setup = {
        clangd = function(_, server_opts)
          server_opts.on_new_config = function(config, root_dir)
            config.cmd = vim.deepcopy(config.cmd)
            table.insert(config.cmd, query_driver)
            for _, subdir in ipairs({ "app/build", "build" }) do
              if vim.uv.fs_stat(root_dir .. "/" .. subdir .. "/compile_commands.json") then
                table.insert(config.cmd, "--compile-commands-dir=" .. root_dir .. "/" .. subdir)
                break
              end
            end
          end
          server_opts.handlers = server_opts.handlers or {}
          server_opts.handlers["textDocument/publishDiagnostics"] = function(err, result, ctx)
            if result and result.diagnostics then
              result.diagnostics = vim.tbl_filter(function(d)
                return d.code ~= "drv_unknown_argument"
              end, result.diagnostics)
            end
            vim.lsp.handlers["textDocument/publishDiagnostics"](err, result, ctx)
          end
        end,
      },
    },
  },

  {
    "neovim/nvim-lspconfig",
    opts = function()
      register_lsp("dts_lsp", {
        cmd = { "devicetree-language-server", "--stdio" },
        filetypes = { "dts" },
        root_dir = require("lspconfig.util").root_pattern(".git", "zephyr"),
        settings = {
          devicetree = {
            defaultBindingType = "Zephyr",
            autoChangeContext = true,
            allowAdhocContexts = true,
            defaultIncludePaths = {
              "./zephyr/dts",
              "./zephyr/dts/arm",
              "./zephyr/dts/common",
              "./zephyr/dts/vendor",
              "./zephyr/include",
              "./modules/hal/stm32/dts",
            },
            defaultZephyrBindings = {
              "./zephyr/dts/bindings",
            },
            defaultShowFormattingErrorAsDiagnostics = false,
          },
        },
      })

      register_lsp("kconfig_lsp", {
        cmd = { "kconfig-lsp" },
        filetypes = { "kconfig" },
        root_dir = require("lspconfig.util").root_pattern(".git", "Kconfig"),
      })
    end,
  },
}
