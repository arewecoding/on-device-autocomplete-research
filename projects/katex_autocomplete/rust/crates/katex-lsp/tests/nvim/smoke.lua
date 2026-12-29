-- Headless Neovim (0.11 or later) drives the real katex-lsp through the shipped
-- config, editors/nvim/lsp/katex_lsp.lua (design 13.5).
--
--   KATEX_LSP=<path to the binary> nvim --clean --headless -l smoke.lua
--
-- Opens smoke.md, requests completion after `$\fr`, waits for the diagnostic of
-- `$\frac{a}{b$`, fixes the line, waits for it to clear and stops the server.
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

  client:stop()
  await('the server to exit', function()
    return exit_code ~= nil
  end)
  check(exit_code == 0, 'the server exited with ' .. exit_code)
  say('server exit code 0')
end

local ok, message = pcall(run)
if not ok then
  io.stderr:write('smoke test failed: ', tostring(message), '\n')
  vim.cmd('cquit 1')
end
say('smoke test passed')
