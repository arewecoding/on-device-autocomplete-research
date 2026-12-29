-- katex-lsp for Neovim 0.11 or later: put editors/nvim on the runtimepath, or
-- copy this file to ~/.config/nvim/lsp/. Then: vim.lsp.enable('katex_lsp')
return {
  cmd = { 'katex-lsp' }, -- or the absolute path to rust/target/release/katex-lsp(.exe)
  filetypes = { 'markdown', 'tex', 'plaintex' },
  root_markers = { '.git' },
  -- Your own KaTeX macros; remove or replace the example.
  init_options = { macros = { ['\\RR'] = '\\mathbb{R}' } },
}
