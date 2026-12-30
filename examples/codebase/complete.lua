-- Run from the repository root after building the codebase example.
local binary = (vim.env.CARGO_TARGET_DIR or 'target') .. '/debug/examples/codebase'
vim.opt_local.completeopt = { 'menuone', 'noselect' }
vim.keymap.set('i', '<C-x><C-u>', function()
  local lines = vim.fn.getline(1, '.')
  local col = vim.fn.col('.')
  lines[#lines] = lines[#lines]:sub(1, col - 1)
  local prefix = lines[#lines]:match('[%w_-]*$')
  local ids = vim.fn.systemlist({ binary, '--complete' }, table.concat(lines, '\n'))
  assert(vim.v.shell_error == 0, table.concat(ids, '\n'))
  local matches = vim.tbl_filter(function(id) return vim.startswith(id, prefix) end, ids)
  if #matches > 0 then vim.fn.complete(col - #prefix, matches) end
end, { buffer = true })
