-- Load the native parser in a clean editor, without user plugins.
vim.o.termguicolors = true
vim.cmd.colorscheme('catppuccin')
local ts = vim.treesitter
assert(ts.language.add('graaf', { path = vim.fn.getcwd() .. '/codegen/graaf.so' }))
for _, name in ipairs({ 'highlights', 'folds', 'indents', 'textobjects' }) do
  local query = vim.fn.readfile('queries/' .. name .. '.scm')
  ts.query.set('graaf', name, table.concat(query, '\n'))
end

local function open(path)
  vim.cmd.edit(path)
  vim.bo.filetype = 'graaf'
  ts.start(0, 'graaf')
  local parser = ts.get_parser(0, 'graaf')
  assert(not parser:parse()[1]:root():has_error(), path)
  return parser
end

local function expect(text, name)
  local row, col = unpack(vim.fn.searchpos('\\V' .. text, 'cnw'))
  assert(row > 0, text)
  local captures = ts.get_captures_at_pos(0, row - 1, col - 1)
  assert(#captures == 1 and captures[1].capture == name, name .. ': ' .. vim.inspect(captures))
end

open('../../examples/codebase/codebase.graaf')
expect('Codebase', 'type')
expect('contains', 'function')
expect('line', 'property')
expect('12', 'number')
expect('"src/lib.rs"', 'string')
assert(ts.foldexpr(1) == '>1', 'the graph should fold')
vim.cmd.packadd('nvim.tohtml')
local html = require('tohtml').tohtml(0, { title = 'codebase.graaf', number_lines = true })
assert(vim.fn.writefile(html, 'codegen/neovim.html') == 0)

-- In the incremental fixture, deleting the closing fence absorbs the edge.
local parser = open('codegen/final.graaf')
expect('->', 'operator')
vim.api.nvim_buf_set_text(0, 3, 4, 3, 8, { '' })
assert(parser:parse()[1]:root():has_error())
expect('->', 'string')
vim.api.nvim_buf_set_text(0, 3, 4, 3, 4, { '""""' })
assert(not parser:parse()[1]:root():has_error())
expect('->', 'operator')
