# Changelog

All notable changes to this project are written here, in the format of
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/). All crates and npm
packages share one version. Before 1.0 a breaking change raises the minor
version and anything else the patch
([policy](docs/releasing.md#versions)). Nothing has been published yet.

## [0.1.0] - unreleased

### Added

- `katex-complete-catalog`: command and environment tables generated from KaTeX 0.19.1.
- `katex-complete`: lexer, grammar state, checker and completion engine, with
  closers, a token mask over a fixed vocabulary, candidate providers, host
  macros, strictness and definition settings, and the `serde` and `host`
  features.
- `katex-complete-memory`: formulas written before, offered as candidates.
- `katex-complete-lsp` (binary `katex-lsp`): completion and diagnostics for math in Markdown and LaTeX.
- `tauri-plugin-katex-complete` and its guest bindings
  `tauri-plugin-katex-complete-api`: the
  `complete`, `analyze` and `check` commands for Tauri v2.
- `katex-complete` on npm: the engine as WebAssembly with TypeScript
  types, for browsers and Node.
- Not published: the `katex-complete` command-line tool, and the evaluation
  harness with its evaluation sets.
- Public enums and structs that can grow are `#[non_exhaustive]`: match them
  with a wildcard arm, and build options with `Default` or `new` and the
  `with_*` methods, not with a struct literal
  ([audit](docs/rust-release-design.md#16-public-api-audit-before-010)).

### Known limits

- It does not render math and does not predict ordinary letters.
- Where `check` and KaTeX are known to disagree, the cases are listed: see the
  [checker results and listed refusals](docs/rust-checker-design.md), the
  [grammar's known refusals](docs/rust-grammar-design.md) and the
  [completion oracle's exceptions](rust/oracle/README.md#completion-checkmjs).
- The plugin has not been built for mobile.
- The package names are not reserved until the first release.
