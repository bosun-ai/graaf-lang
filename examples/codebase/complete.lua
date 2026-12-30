-- Run from the repository root after building the codebase example.
local binary = (vim.env.CARGO_TARGET_DIR or 'target') .. '/debug/examples/codebase'
vim.opt_local.completeopt = { 'menuone', 'noselect' }
vim.keymap.set('i', '<C-x><C-u>', function()
  local lines = vim.fn.getline(1, '.')
  local col = vim.fn.col('.')
  lines[#lines] = lines[#lines]:sub(1, col - 1)
  local prefix = lines[#lines]:match('[%w_-]*$')
  local result = vim.fn.system({ binary, '--complete' }, table.concat(lines, '\n'))
  assert(vim.v.shell_error == 0, result)
  local matches = {}
  for _, item in ipairs(vim.json.decode(result)) do
    if vim.startswith(item.label, prefix) then
      table.insert(matches, item.insert_text)
    end
  end
  if #matches > 0 then vim.fn.complete(col - #prefix, matches) end
end, { buffer = true })
