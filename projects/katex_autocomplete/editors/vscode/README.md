# katex-lsp for VS Code (development only)

A local client for the language server in `rust/crates/katex-lsp`. It is not
published. It needs VS Code 1.91 or later, and Node (24.5 or later avoids an
engine warning) for `npm ci` and the smoke test.

## Run

From `projects/katex_autocomplete`, in PowerShell (Git Bash's `link.exe`
shadows the MSVC one):

```powershell
cd rust; cargo build --release -p katex-complete-lsp; cd ..
cd editors\vscode; npm ci; cd ..\..
& "$env:LOCALAPPDATA\Programs\Microsoft VS Code\bin\code.cmd" `
  --disable-extensions `
  --extensionDevelopmentPath="$PWD\editors\vscode" "$PWD\editors\sample"
```

That is the per-user install; with a system-wide install, or `code` on `PATH`,
use that `code.cmd` instead. Or open `editors/vscode` in VS Code and start "Run
katex-lsp".

The server binary is the first of: the `katex.server.path` setting; the
`KATEX_LSP_PATH` environment variable; `rust/target/release/katex-lsp`;
`rust/target/debug/katex-lsp`; `katex-lsp` on `PATH`. On Windows a running
server locks its binary: close the window before you build again.

Settings are `katex.*`. VS Code's `markdown.math.macros` are passed on too
(`katex.macros` wins). A change restarts the server. `katex.server.path` must be
an absolute path (`~` is not expanded). Its log and its stderr are in the
"KaTeX" output channel.

To trace the messages, set that channel's log level to Trace ("Developer: Set
Log Level..." and pick "KaTeX"); `katex.trace.server` then picks `messages` or
`verbose`. At any other log level nothing is traced. A trace holds document
text.

## Test

`npm test` runs a smoke test in the installed VS Code, with its own user data
and extensions folders and synthetic files. It never downloads VS Code; set
`KATEX_VSCODE_PATH` if `Code.exe` is not in
`%LOCALAPPDATA%\Programs\Microsoft VS Code`. Build the server first: a release
build, if there is one, is used before a debug build. `npm run check` type
checks the JavaScript.

## Hand trial

Use `editors/sample/sample.md` and `sample.tex`.

1. `$\` opens the list; typing `fr` narrows it; `\frac` is first; Tab inserts
   `\frac{}{}` with the caret in the first brace; Tab moves to the second.
2. `\s` lists `\sqrt`, `\sum`, `\sin` in the engine's order.
3. In `$$`, `\begin{` lists `aligned` first; accepting gives an indented
   three-line block, also inside a `>` quote and a list item.
4. `\left(x\ri` puts `\right)` first.
5. `x^` shows `{}`; typing `2` closes the list.
6. `$\frac{a}{b$` shows a squiggle on the `{`, and it clears when fixed.
7. `.tex`: with `\newcommand{\RR}{\mathbb{R}}`, `$\RR$` is not flagged and
   `\RR` is offered; `\label{…}` in `equation` is not flagged.
8. A code span and a fenced block get no completion; a ` ```math ` block does.
9. An astral character (`𝑥`) before the cursor, a CRLF file, undo after
   accepting a snippet.
10. A settings change (`katex.maxCandidates`) takes effect.
11. Neovim only; skip it here.
12. Mid-word completion (`\al‸pha`) and `\begin{‸}` with an auto-closed `}`
    are clean.
13. In notes that already hold math, type a new `$\fr` before an existing
    formula (the list opens) and a new `$$` above one (no flood of squiggles).

The numbers are those of design 15.4. Record the results in the design's results section.

## Known limits

- Markdown has quick suggestions off by default, so the list opens on trigger
  characters or Ctrl+Space only.
- VS Code selects the first item even without `preselect` (assumed
  `editor.suggestSelection: first`), so Enter after a fully typed `\int`
  accepts `\int_{}^{}`. LSP cannot say "Enter must not accept"; set
  `editor.acceptSuggestionOnEnter` to `off` if it bothers you (Tab still
  accepts).
- VS Code's preview renders with its own older KaTeX, so a command new in
  KaTeX 0.17-0.19 passes the check but may fail in the preview.
