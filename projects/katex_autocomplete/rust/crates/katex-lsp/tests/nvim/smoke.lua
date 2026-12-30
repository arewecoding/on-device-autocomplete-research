-- Headless Neovim (0.11 or later) drives the real katex-lsp through the shipped
-- config, editors/nvim/lsp/katex_lsp.lua (design 13.5).
--
--   KATEX_LSP=<path to the binary> nvim --clean --headless -l smoke.lua
--
-- Opens smoke.md, requests completion after `$\fr`, waits for the diagnostic of
-- `$\frac{a}{b$`, then fixes, breaks and fixes the line, each sent as an
-- incremental didChange that the diagnostics must follow.
--
-- Then a second, embedded Neovim with editors/nvim/example-init.lua accepts
-- items with <C-y> through vim.lsp.completion and checks the buffer: snippet tab
-- stops, a word tail that Neovim keeps, the indentation of a snippet of several
-- lines, also in a `dos` buffer, where no `\r` may stay in a line. It is a
-- second process because Insert mode needs a main loop that reads keys, which a
-- `-l` script does not have.
--
-- Nothing is written to disk. Exits 0, or 1 with a message.

local TIMEOUT_MS = 5000

local function say(line)
  io.stdout:write(line, '\n')
end

local function check(condition, message)
  if not condition then
    error(message, 0)
  end
end

local function await(what, condition)
  check(vim.wait(TIMEOUT_MS, condition, 10), 'timed out waiting for ' .. what)
end

-- The line number (from 0) and text of the first line that holds `needle`.
local function find_line(needle)
  for number, line in ipairs(vim.api.nvim_buf_get_lines(0, 0, -1, false)) do
    if line:find(needle, 1, true) then
      return number - 1, line
    end
  end
  error('smoke.md has no line holding ' .. needle, 0)
end

-- The override of `cmd` in `run` would define a config even without the shipped
-- file, one that attaches to every filetype. So check what the file holds.
local function check_shipped_config(path)
  check(vim.uv.fs_stat(path), 'no shipped config at ' .. path)
  local cmd = dofile(path).cmd
  check(vim.deep_equal(cmd, { 'katex-lsp' }), 'shipped cmd is ' .. vim.inspect(cmd))

  -- What Neovim itself found on the runtimepath.
  local config = vim.lsp.config.katex_lsp
  local expected = {
    filetypes = { 'markdown', 'tex', 'plaintex' },
    root_markers = { '.git' },
    init_options = { macros = { ['\\RR'] = '\\mathbb{R}' } },
  }
  for key, value in pairs(expected) do
    check(vim.deep_equal(config[key], value), ('config %s is %s'):format(key, vim.inspect(config[key])))
  end
end

-- Accepting completions, in an embedded Neovim driven over RPC.
local function apply_completions(server, project, here)
  local init = project .. '/editors/nvim/example-init.lua'
  local child = vim.fn.jobstart(
    { vim.v.progpath, '--clean', '-u', init, '--embed', '--headless' },
    { rpc = true }
  )
  check(child > 0, 'cannot start the embedded Neovim')

  local function request(method, ...)
    return vim.rpcrequest(child, method, ...)
  end
  local function lua(code, ...)
    return request('nvim_exec_lua', code, { ... })
  end
  local function keys(input)
    request('nvim_input', input)
  end
  local function mode()
    local state = request('nvim_get_mode')
    -- A prompt would make the next request hang.
    check(not state.blocking, 'the embedded Neovim waits at a prompt')
    return state.mode
  end
  local function lines()
    return request('nvim_buf_get_lines', 0, 0, -1, false)
  end
  local function await_lines(what, expected)
    local found = vim.wait(TIMEOUT_MS, function()
      return vim.deep_equal(lines(), expected)
    end, 10)
    check(found, ('%s: the buffer is %s, not %s'):format(what, vim.inspect(lines()), vim.inspect(expected)))
  end
  local function check_cursor(what, row, col)
    local cursor = request('nvim_win_get_cursor', 0)
    check(
      cursor[1] == row and cursor[2] == col,
      ('%s: the cursor is at %d,%d, not %d,%d'):format(what, cursor[1], cursor[2], row, col)
    )
  end

  -- The buffer is named but never written.
  lua(
    [[
      local server, file = ...
      vim.o.swapfile = false
      vim.lsp.config('katex_lsp', { cmd = { server } })
      vim.cmd.edit(vim.fn.fnameescape(file))
      -- The same on every platform; `dos` is checked last.
      vim.bo.fileformat = 'unix'
    ]],
    server,
    here .. '/apply.md'
  )
  await('the client to attach in the embedded Neovim', function()
    return lua([[
      local client = vim.lsp.get_clients({ bufnr = 0, name = 'katex_lsp' })[1]
      return client ~= nil and client.initialized == true
    ]])
  end)

  -- Puts `before` in the buffer, asks for completion at `row` (from 1), byte
  -- `col`, selects the item `label`, accepts it and returns it.
  local function accept(before, row, col, label)
    keys('<Esc>')
    await('Normal mode', function()
      return mode() == 'n'
    end)
    lua('vim.snippet.stop()')
    request('nvim_buf_set_lines', 0, 0, -1, false, before)
    local at_end = col == #before[row]
    request('nvim_win_set_cursor', 0, { row, at_end and 0 or col })
    keys(at_end and 'A' or 'i')
    await('Insert mode', function()
      return mode() == 'i'
    end)
    lua('vim.lsp.completion.get()')

    local found
    await('the item ' .. label, function()
      found = lua(
        [[
          local label = ...
          if vim.fn.pumvisible() == 0 then
            return false
          end
          for index, entry in ipairs(vim.fn.complete_info({ 'items' }).items) do
            local item = vim.tbl_get(entry, 'user_data', 'nvim', 'lsp', 'completion_item')
            if item and item.label == label then
              return { index = index - 1, item = item }
            end
          end
          return false
        ]],
        label
      )
      return found ~= false
    end)
    -- `noselect`: the first <C-n> selects the first item.
    keys(('<C-n>'):rep(found.index + 1))
    await('the selection of ' .. label, function()
      return lua([[return vim.fn.complete_info({ 'selected' }).selected]]) == found.index
    end)
    check(found.item.additionalTextEdits == nil, label .. ' has additionalTextEdits')
    keys('<C-y>')
    return found.item
  end

  -- A snippet: the typed word is replaced, the cursor is in the first slot and
  -- <Tab> moves to the second. No other line changes.
  local head = 'Completion: $\\'
  local item = accept({ head .. 'fr', 'next' }, 1, #head + 2, '\\frac')
  check(item.insertTextFormat == 2, '\\frac is not a snippet')
  await_lines('\\frac', { head .. 'frac{}{}', 'next' })
  check_cursor('\\frac', 1, #head + #'frac{')
  keys('a<Tab>b')
  await_lines('\\frac slots', { head .. 'frac{a}{b}', 'next' })
  say('accept: \\frac{}{}, cursor in the first slot, <Tab> to the second')

  -- In the middle of a word the server's range covers the whole word, but
  -- Neovim ignores its end and keeps the tail (editors/README.md, known
  -- limits). If this fails, Neovim has changed: update that text.
  local col = #'$\\al'
  item = accept({ '$\\alpha' }, 1, col, '\\alpha')
  check(item.textEdit.range['end'].character > col, 'the range of \\alpha ends at the cursor')
  await_lines('\\alpha in a word', { '$\\alphapha' })
  check_cursor('\\alpha in a word', 1, #'$\\alpha')
  say('accept in a word: the tail stays (\\alphapha), as documented')

  -- Several lines, on an indented line: Neovim adds the line's indentation,
  -- once.
  local line = '  \\begin{al'
  item = accept({ '  $$', line, '  $$' }, 2, #line, 'aligned')
  check(item.insertTextFormat == 2, 'aligned is not a snippet')
  await_lines('aligned', { '  $$', '  \\begin{aligned}', '    ', '  \\end{aligned}', '  $$' })
  check_cursor('aligned', 3, 4)
  keys('x')
  await_lines('aligned slot', { '  $$', '  \\begin{aligned}', '    x', '  \\end{aligned}', '  $$' })
  say('accept on an indented line: aligned keeps the indentation')

  -- The default for a new file on Windows. The server then holds CRLF text, and
  -- its snippet must still hold `\n` alone: vim.snippet splits only on that.
  keys('<Esc>')
  lua([[vim.bo.fileformat = 'dos']])
  item = accept({ '  $$', line, '  $$' }, 2, #line, 'aligned')
  await_lines('aligned in a dos buffer', { '  $$', '  \\begin{aligned}', '    ', '  \\end{aligned}', '  $$' })
  check(not item.textEdit.newText:find('\r', 1, true), 'the snippet of aligned holds `\\r`')
  check_cursor('aligned in a dos buffer', 3, 4)
  say('accept in a dos buffer: no \\r in any line')

  keys('<Esc>')
  lua([[
    for _, client in ipairs(vim.lsp.get_clients({ name = 'katex_lsp' })) do
      client:stop()
    end
  ]])
  await('the server of the embedded Neovim to stop', function()
    return lua([[return #vim.lsp.get_clients({ name = 'katex_lsp' })]]) == 0
  end)
  vim.fn.jobstop(child)
end

local function run()
  local server = vim.env.KATEX_LSP
  check(server and server ~= '', 'set KATEX_LSP to the katex-lsp binary')
  server = vim.fn.fnamemodify(server, ':p')
  check(vim.fn.executable(server) == 1, 'KATEX_LSP is not an executable: ' .. server)

  local here = vim.fn.fnamemodify(debug.getinfo(1, 'S').source:sub(2), ':p:h')
  local project = vim.fn.fnamemodify(here, ':h:h:h:h:h')

  vim.o.swapfile = false
  vim.opt.rtp:append(project .. '/editors/nvim')
  vim.cmd('filetype on')
  check_shipped_config(project .. '/editors/nvim/lsp/katex_lsp.lua')

  local exit_code
  vim.lsp.config('katex_lsp', {
    cmd = { server },
    on_exit = function(code)
      exit_code = code
    end,
  })
  vim.lsp.enable('katex_lsp')
  vim.cmd.edit(vim.fn.fnameescape(here .. '/smoke.md'))
  check(vim.bo.filetype == 'markdown', 'filetype is ' .. vim.bo.filetype)

  local client
  await('the client to attach', function()
    client = vim.lsp.get_clients({ bufnr = 0, name = 'katex_lsp' })[1]
    return client ~= nil and client.initialized == true
  end)
  check(client.offset_encoding == 'utf-8', 'encoding is ' .. client.offset_encoding)
  say('attached: katex_lsp, encoding utf-8')

  -- Keep what is sent as didChange from here on.
  local sync = client.server_capabilities.textDocumentSync
  check(sync.change == 2, 'textDocumentSync is ' .. vim.inspect(sync))
  local changes = {}
  local notify = client.notify
  client.notify = function(self, method, params, ...)
    if method == 'textDocument/didChange' then
      vim.list_extend(changes, vim.deepcopy(params.contentChanges))
    end
    return notify(self, method, params, ...)
  end

  -- The items below are not resolved, so an edit that only `resolve` returns
  -- would go unchecked.
  local completion = client.server_capabilities.completionProvider
  check(not completion.resolveProvider, 'the server resolves items: check the resolved edits')

  -- Completion with the cursor after `$\fr`; utf-8 characters are bytes.
  local row, line = find_line('$\\fr')
  local _, last = line:find('$\\fr', 1, true)
  local results, reason = vim.lsp.buf_request_sync(0, 'textDocument/completion', {
    textDocument = vim.lsp.util.make_text_document_params(0),
    position = { line = row, character = last },
    context = { triggerKind = 1 },
  }, TIMEOUT_MS)
  check(results, 'completion failed: ' .. tostring(reason))
  local answer = results[client.id]
  check(answer and not answer.err, 'completion error: ' .. vim.inspect(answer))
  local item = answer.result and answer.result.items[1]
  check(item, 'completion returned no items')
  check(item.label == '\\frac', 'first label is ' .. item.label)
  check(item.insertTextFormat == 2, 'insertTextFormat is ' .. tostring(item.insertTextFormat))
  -- From the backslash to the cursor. Neovim drops an item that starts
  -- elsewhere and ignores the range of a snippet when it accepts one.
  local range = item.textEdit.range
  check(
    vim.deep_equal(range.start, { line = row, character = last - #'\\fr' })
      and vim.deep_equal(range['end'], { line = row, character = last }),
    'the range of \\frac is ' .. vim.inspect(range)
  )
  say(('completion: %d items, first %s (snippet)'):format(#answer.result.items, item.label))

  -- One `unclosed` diagnostic on the broken formula, and no other.
  local broken, text = find_line('$\\frac{a}{b$')
  local diagnostics
  await('a diagnostic', function()
    diagnostics = vim.diagnostic.get(0)
    return #diagnostics > 0
  end)
  local found = diagnostics[1]
  check(
    #diagnostics == 1 and found.source == 'katex' and found.code == 'unclosed' and found.lnum == broken,
    'unexpected diagnostics: ' .. vim.inspect(diagnostics)
  )
  say(('diagnostic: line %d, %s %s: %s'):format(found.lnum + 1, found.source, found.code, found.message))

  local fixed = text:gsub('{b%$', '{b}$')
  vim.api.nvim_buf_set_lines(0, broken, broken + 1, true, { fixed })
  await('the diagnostic to clear', function()
    return #vim.diagnostic.get(0) == 0
  end)
  say('fixed line: 0 diagnostics')

  -- Delete one `}` in the middle of the line, then put it back.
  local column = fixed:find('}$', 1, true) - 1
  vim.api.nvim_buf_set_text(0, broken, column, broken, column + 1, {})
  await('the diagnostic to come back', function()
    return #vim.diagnostic.get(0) == 1
  end)
  local again = vim.diagnostic.get(0)[1]
  check(
    again.code == 'unclosed' and again.lnum == found.lnum and again.col == found.col,
    'unexpected diagnostic after the edit: ' .. vim.inspect(again)
  )
  vim.api.nvim_buf_set_text(0, broken, column, broken, column, { '}' })
  await('the diagnostic to clear again', function()
    return #vim.diagnostic.get(0) == 0
  end)
  check(#changes >= 3, 'didChange was sent ' .. #changes .. ' times')
  for _, change in ipairs(changes) do
    check(
      change.range and not change.text:find('# Neovim', 1, true),
      'not an incremental change: ' .. vim.inspect(change)
    )
  end
  say(('incremental sync: %d ranged changes, diagnostics followed'):format(#changes))

  client:stop()
  await('the server to exit', function()
    return exit_code ~= nil
  end)
  check(exit_code == 0, 'the server exited with ' .. exit_code)
  say('server exit code 0')

  apply_completions(server, project, here)
end

local ok, message = pcall(run)
if not ok then
  io.stderr:write('smoke test failed: ', tostring(message), '\n')
  vim.cmd('cquit 1')
end
say('smoke test passed')
