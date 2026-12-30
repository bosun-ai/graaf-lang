-- Replay the code index example in Neovim's own insert-mode menu.
local api = vim.api
vim.o.lines, vim.o.columns = 18, 82
local source = vim.fn.readfile('examples/codebase/codebase.graaf')
api.nvim_buf_set_lines(0, 0, -1, false, source)
dofile('examples/codebase/complete.lua')
local row = vim.fn.search('-declares')
local before = assert(source[row]:match('^(.* )parse$'))
local output = {}

-- Capture the cells actually painted by the editor before accepting the item.
local function capture()
  vim.cmd.redraw()
  local pos = vim.fn.pum_getpos()
  assert(pos.row, 'No completion menu for ' .. api.nvim_get_current_line())
  local words = {}
  table.insert(output, api.nvim_get_current_line())
  for r = pos.row + 1, pos.row + pos.height do
    local text = string.rep(' ', pos.col)
    for c = pos.col + 1, pos.col + pos.width do
      text = text .. vim.fn.screenstring(r, c)
    end
    table.insert(words, vim.trim(text))
    table.insert(output, (text:gsub('%s+$', '')))
  end
  table.insert(output, '')
  return words
end

local function accept(prefix, wanted, after)
  api.nvim_set_current_line(before .. prefix .. (after or ''))
  if after then
    api.nvim_win_set_cursor(0, { row, #before + #prefix })
  end
  local words
  vim.keymap.set('i', '<F6>', function() words = capture() end, { buffer = true })
  local keys = (after and 'i' or 'A') .. '<C-x><C-u><F6><C-n><C-y><Esc>'
  api.nvim_feedkeys(api.nvim_replace_termcodes(keys, true, false, true), 'xt', false)
  assert(vim.deep_equal(words, wanted), vim.inspect(words))
  assert(vim.deep_equal(api.nvim_buf_get_lines(0, 0, -1, false), source))
end

accept('', { 'parse', 'verify' })
accept('pa', { 'parse' })
local after
before, after = source[row]:match('^(.*{ )line(: .*)$')
accept('li', { 'line' }, after)
row = vim.fn.search('-uses')
before, after = source[row]:match('^(.*kind: )"call"(, .*)$')
accept('', { '"call"', '"type"', '"inherit"', '"reference"' }, after)
accept('ca', { '"call"' }, after)
before, after = source[row]:match('^(.*, )site_count(: .*)$')
accept('', { 'site_count' }, after)
table.insert(output, api.nvim_get_current_line())
io.write(table.concat(output, '\n'), '\n')
