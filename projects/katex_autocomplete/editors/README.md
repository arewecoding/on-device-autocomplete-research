# Editors

`katex-lsp` offers completion and diagnostics for KaTeX math in Markdown and
LaTeX documents. Nothing is published: build the server from this repository,
from `projects/katex_autocomplete/`. It needs Rust 1.85 or later; on Windows use
the MSVC toolchain from PowerShell (Git Bash's `link.exe` shadows MSVC's):

```sh
cd rust
cargo build --release -p katex-complete-lsp
```

The binary is `rust/target/release/katex-lsp` (`katex-lsp.exe` on Windows). Put
it on `PATH`, or give the editor its absolute path. The settings are listed in
[the server's README](../rust/crates/katex-lsp/README.md#settings).

## VS Code

A private development extension: see [`vscode/README.md`](vscode/README.md).

## Line endings

In a snippet of several lines, such as an environment, the server breaks lines
with `\n` alone, and the editor writes the document's line ending. Neovim's
`vim.snippet` splits only on `\n`, and the smoke test checks that no `\r` is left
in a `dos` buffer. For VS Code and Helix this comes from reading their source;
it has not been tried in either. A client without snippet support gets plain
text with the document's first line ending.

## Neovim (0.11 or later)

Try it from `projects/katex_autocomplete/`, without loading your own
configuration (PowerShell):

```powershell
$env:PATH = "$PWD\rust\target\release;$env:PATH"
nvim --clean -u editors/nvim/example-init.lua editors/sample/sample.md
```

Instead of `PATH`, you can set
`vim.lsp.config('katex_lsp', { cmd = { '<absolute path>' } })` before
`vim.lsp.enable`. The hand-trial items are in section 15.4 of
[the design](../docs/rust-lsp-design.md); record them in the Neovim column of
its section 21.

To keep it, add `editors/nvim` to the runtimepath, or copy
[`nvim/lsp/katex_lsp.lua`](nvim/lsp/katex_lsp.lua) to
`~/.config/nvim/lsp/` (Windows: `%LocalAppData%\nvim\lsp\`), then:

```lua
vim.lsp.enable('katex_lsp')
```

Built-in completion also has to be turned on for the client, as
[`nvim/example-init.lua`](nvim/example-init.lua) does. With
`completeopt` holding `noselect`, nothing is selected until you move into the
list: `<C-n>` then `<C-y>` accepts, and Enter stays a newline. The snippet
sets one example macro, `\RR`, in `init_options`: change or remove it.

The smoke test CI runs, from `rust/` (PowerShell: set `$env:KATEX_LSP` first):

```sh
KATEX_LSP=target/release/katex-lsp nvim --clean --headless -l crates/katex-lsp/tests/nvim/smoke.lua
```

It checks the server's completion and diagnostic answers in one Neovim, then
accepts completions in a second one with `<C-y>` and compares the buffer and the
cursor: tab stops, a completion in the middle of a word, and a snippet of several
lines on an indented line, with `fileformat=unix` and `dos`. The smoke test reads
`KATEX_LSP`; the VS Code extension reads `KATEX_LSP_PATH`.

Known limits of Neovim's built-in completion:

- It ignores the end of the edit range. Completing in the middle of a word
  keeps the tail (`\al` completed to `\alpha` in front of `pha` gives
  `\alphapha`), and with an autopair plugin an auto-closed `}` stays after an
  inserted `\end{…}`. A completion plugin that honours ranges (nvim-cmp,
  blink.cmp) is recommended; neither has been tested with this server.
- With `fileformat=unix` a lone `\r` is not a line end in Neovim but is one for
  the server, so positions after it are off by a line.

## Helix

**Untested**: nobody has run this in Helix yet. Copy
[`helix/languages.toml`](helix/languages.toml) to `%AppData%\helix\` (Linux and
macOS: `~/.config/helix/`) or to a project's `.helix/`. It keeps `marksman` for
Markdown and `texlab` for LaTeX beside `katex-lsp`. The list replaces Helix's
own, so its other default Markdown servers (`markdown-oxide` and `rumdl` at the
time of writing) are dropped: add them back to the list if you use them.

## Zed

Not supported yet: Zed registers a new language server only through an
extension, which has not been written. Whether to write one is the owner's
decision on how the editor support is distributed.
