-- Autocmds are automatically loaded on the VeryLazy event
-- Default autocmds that are always set: https://github.com/LazyVim/LazyVim/blob/main/lua/lazyvim/config/autocmds.lua
--
-- Add any additional autocmds here
-- with `vim.api.nvim_create_autocmd`
--
-- Or remove existing autocmds by their group name (which is prefixed with `lazyvim_` for the defaults)
-- e.g. vim.api.nvim_del_augroup_by_name("lazyvim_wrap_spell")

do
  local hover_group = vim.api.nvim_create_augroup("InsertHover", { clear = true })
  local hover_win = nil
  local hover_buf = nil
  local hover_seq = 0

  local function close_hover()
    hover_seq = hover_seq + 1
    if hover_win and vim.api.nvim_win_is_valid(hover_win) then
      vim.api.nvim_win_close(hover_win, true)
    end
    hover_win = nil
    if hover_buf and vim.api.nvim_buf_is_valid(hover_buf) then
      vim.api.nvim_buf_delete(hover_buf, { force = true })
    end
    hover_buf = nil
  end

  vim.api.nvim_create_autocmd("CursorHoldI", {
    group = hover_group,
    callback = function()
      close_hover()

      local clients = vim.lsp.get_clients({ bufnr = 0, method = "textDocument/hover" })
      if #clients == 0 then
        return
      end

      local params = vim.lsp.util.make_position_params(0, clients[1].offset_encoding)
      local seq = hover_seq

      vim.lsp.buf_request(0, "textDocument/hover", params, function(err, result)
        if seq ~= hover_seq then
          return
        end
        if err or not result or not result.contents then
          return
        end
        if not vim.api.nvim_get_mode().mode:find("i") then
          return
        end

        local lines = vim.lsp.util.convert_input_to_markdown_lines(result.contents)
        lines = vim.split(table.concat(lines, "\n"), "\n")
        if #lines == 0 then
          return
        end

        hover_buf = vim.api.nvim_create_buf(false, true)
        local max_width = 0
        for _, l in ipairs(lines) do
          max_width = math.max(max_width, vim.fn.strdisplaywidth(l))
        end
        local width = math.min(max_width, 80)
        local height = math.min(#lines, 12)

        hover_win = vim.api.nvim_open_win(hover_buf, false, {
          relative = "cursor",
          row = 1,
          col = 0,
          width = math.max(width, 1),
          height = height,
          style = "minimal",
          border = "rounded",
          focusable = false,
        })
        vim.api.nvim_buf_set_lines(hover_buf, 0, -1, false, lines)
        vim.bo[hover_buf].modifiable = false
        vim.wo[hover_win].foldenable = false
        vim.treesitter.start(hover_buf, "markdown")
      end)
    end,
  })

  vim.api.nvim_create_autocmd({ "CursorMovedI", "InsertLeave" }, {
    group = hover_group,
    callback = close_hover,
  })
end
