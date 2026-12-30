# katex-complete-lsp

The package is `katex-complete-lsp`; the program it installs is `katex-lsp`.

A language server for KaTeX math in Markdown and LaTeX documents. It offers
completion inside the math and reports the first error of each closed formula,
over stdio, to any editor that speaks LSP. The math is checked by
[`katex-complete`](https://github.com/arewecoding/on-device-autocomplete-research/blob/main/projects/katex_autocomplete/rust/crates/katex-complete/README.md), not by KaTeX itself. Nothing is
published, and the name is not reserved. It is not affiliated with the KaTeX
project. The design and its results are in
[the M7 design](https://github.com/arewecoding/on-device-autocomplete-research/blob/main/projects/katex_autocomplete/docs/rust-lsp-design.md).

## Build

It needs Rust 1.85 or later, and on Windows the MSVC toolchain. On Windows build
from PowerShell: Git Bash's `link.exe` shadows the MSVC one.

From `projects/katex_autocomplete/rust`, install it into cargo's `bin` folder:

```sh
cargo install --path crates/katex-lsp --locked
```

Or build it in place:

```sh
cargo build --release -p katex-complete-lsp
```

The binary is then `target/release/katex-lsp` (`katex-lsp.exe` on Windows).
`katex-lsp --version` prints the version, and `katex-lsp --help` prints:

```text
katex-lsp: language server for KaTeX math in Markdown and LaTeX

Usage: katex-lsp [--stdio]

Options:
  --stdio    accepted and ignored: stdio is the only transport
  --version  print the version
  --help     print this help
```

With no argument it serves one client on stdio; `--stdio` is accepted and
ignored.

## Editors

[`editors/README.md`](https://github.com/arewecoding/on-device-autocomplete-research/blob/main/projects/katex_autocomplete/editors/README.md) has the setup for VS Code (a
development extension), Neovim and Helix, and their known limits.

## Settings

The settings are one `katex` object. Give it as `initializationOptions`, or
push it as `settings.katex` with `workspace/didChangeConfiguration`; a push
overrides the initialization options key by key and replaces the push before
it. A dot in a key below is one level of nesting:
`{"diagnostics": {"delay": 300}}`.

| Key                   | Value                                                                   | Default     |
| --------------------- | ----------------------------------------------------------------------- | ----------- |
| `strictness`          | `"default"` or `"error"`: KaTeX's `strict: "warn"` or `strict: "error"` | `"default"` |
| `definitions`         | `"allow"` or `"refuse"` the commands that define macros                 | `"allow"`   |
| `macros`              | your macros, in KaTeX's `macros` shape: `{"\\RR": "\\mathbb{R}"}`       | `{}`        |
| `maxCandidates`       | the most completion items, 1 to 50                                      | `20`        |
| `diagnostics.enable`  | report errors                                                           | `true`      |
| `diagnostics.delay`   | milliseconds to wait after a change before reporting, 0 to 5000         | `300`       |
| `markdown.mathFences` | info words of the code fences that hold display math                    | `["math"]`  |
| `markdown.brackets`   | read `\(…\)` and `\[…\]` as math in Markdown                            | `true`      |
| `latex.harvestMacros` | use the `\newcommand`s (and the like) of a LaTeX document               | `true`      |
| `logLevel`            | `"error"`, `"warn"`, `"info"` or `"debug"`                              | `"warn"`    |

A bad value takes the default, and the server says so in one warning message. A
macro the engine cannot take is dropped by name. An unknown key is only logged,
at `info` level. Logs never hold document or formula text.

## Test

From `projects/katex_autocomplete/rust`:

```sh
cargo test -p katex-complete-lsp
cargo test --release -p katex-complete-lsp --test latency -- --ignored --nocapture
```

The second prints latency figures against the budgets of the design; it does
not fail on them. The headless Neovim smoke test and the VS Code smoke test are
described in [`editors/README.md`](https://github.com/arewecoding/on-device-autocomplete-research/blob/main/projects/katex_autocomplete/editors/README.md) and
[`editors/vscode/README.md`](https://github.com/arewecoding/on-device-autocomplete-research/blob/main/projects/katex_autocomplete/editors/vscode/README.md).
