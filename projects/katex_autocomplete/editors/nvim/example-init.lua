-- Try katex-lsp without touching your own configuration (Neovim 0.11 or later):
--   nvim --clean -u editors/nvim/example-init.lua editors/sample/sample.md
vim.opt.rtp:append(vim.fn.fnamemodify(debug.getinfo(1, 'S').source:sub(2), ':p:h'))
vim.opt.completeopt = { 'menuone', 'noselect', 'popup' } -- Enter stays a newline; <C-y> accepts
vim.lsp.enable('katex_lsp')
vim.api.nvim_create_autocmd('LspAttach', {
  callback = function(args)
    local client = vim.lsp.get_client_by_id(args.data.client_id)
    if client and client.name == 'katex_lsp' then
      vim.lsp.completion.enable(true, client.id, args.buf, { autotrigger = true })
    end
  end,
})
