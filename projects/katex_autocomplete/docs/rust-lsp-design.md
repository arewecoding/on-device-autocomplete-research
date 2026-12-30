# M7 design: the KaTeX language server

Status: done, 2026-12-30: CI passed on GitHub and the owner did the VS Code
hand trial (results in section 21). Design of 2026-12-29, made on branch
`rust-engine` at `92150a6`. Later on 2026-12-30 the server moved to incremental
sync (L6, 7.6) and gained resource-limit tests (12); that code has not run in
GitHub CI.
The package is now named `katex-complete-lsp`; `katex-lsp` is its folder and
binary. Builds on [the plan](rust-engine-plan.md) (M7 row, D3, D4, D7, "Math
regions"), [the M4 engine](rust-engine-design.md), [the M3
checker](rust-checker-design.md) and the adapter pattern of
[M5](rust-tauri-design.md) and [M6](rust-wasm-design.md): a thin crate over `katex_complete::Engine`,
golden files, drift checks. It merges three design reports (protocol
correctness, document regions, editor experience) and an inventory of the old
TypeScript `packages/katex-lsp`, with a judge's checks of the claims that
mattered (section 19). Where the reports disagreed, the decisions say which
won and why.

**Goal (plan, M7 row):** "`katex-lsp` handles completion and diagnostics in
`.tex` and Markdown math; tried in VS Code and Neovim." Budget 2-3 days.

**Changes to the plan.** The plan's architecture line says
`katex-lsp/ language server binary (tower-lsp)`. tower-lsp is unmaintained
and its successor reorders messages; the server uses rust-analyzer's
`lsp-server` instead (L1). Nothing is published (D7); the crate and binary
name `katex-lsp` is a placeholder.

Paths are relative to `projects/katex_autocomplete/` unless they start with
`.github/` (repository root). "Verified" means the judge read or ran it
(section 19); "report" means a design report checked it and the judge did not
re-run it; anything else is **Assumed**.

## 1. Goals and non-goals

Goals:

1. `rust/crates/katex-lsp`, a stdio language server binary that offers
   completion and diagnostics for KaTeX math inside Markdown and LaTeX
   documents, in any editor that speaks LSP 3.17 (VS Code, Neovim, Helix,
   Zed through an extension).
2. Correct math regions: the server finds the math in a document, with the
   right mode, and maps every engine offset back to an exact document
   position in the encoding the client negotiated.
3. A server that never dies on bad input, answers every request in order,
   and never writes document text to a log.
4. Proof: end-to-end stdio tests against the real binary in CI, a headless
   Neovim smoke test in CI, and a recorded hand trial in VS Code and Neovim.

Non-goals (section 16 has the full list): publishing; hover, code actions,
signature help; pull diagnostics; Markdown dialects other
than the one validated on the owner's notes; LaTeX outside math; Lattice,
which calls the library directly (plan, K1).

## 2. Facts that drive the design

| #   | Fact                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   | Source                                                                                     |
| --- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------ |
| F1  | `lsp-server` 0.10.0 (released 2026-07-16; crate updated 2026-10-08) is MIT OR Apache-2.0, edition 2024, declares no `rust-version`, and depends only on crossbeam-channel, log, serde, serde_derive and serde_json. There were breaking releases 0.8, 0.9 and 0.10 between June and July 2026. It builds with `cargo +1.85` (22 crates in the normal tree of a probe).                                                                                                                                 | Verified: crates.io API, registry source, scratch build                                    |
| F2  | lsp-server's stdio transport uses `bounded(0)` channels, so `Receiver::is_empty()` is always true: a backlog cannot be measured. `try_recv` and `recv_deadline` do return the one message a blocked sender holds, but nothing behind it is visible. `Connection::memory()` uses unbounded channels. `Message::read` and `Message::write` are public.                                                                                                                                                   | Verified: `lsp-server-0.10.0/src/stdio.rs:14-32`, `src/lib.rs:69-71`, `src/msg.rs:173,191` |
| F3  | lsp-server's helpers break the spec at the edges: `initialize_start` `unwrap()`s its sends and puts the whole offending message in the error; `handle_shutdown` waits 30 s for `exit` and treats any other message as an error. The reader thread stops on the first malformed body, which ends the connection. With a `log` logger at debug level it logs every message body (`log::debug!("< {buf}")`).                                                                                              | Verified: `src/lib.rs:149-190,348-375`, `src/msg.rs:293,298`, `src/stdio.rs:37-48`         |
| F4  | `RequestId` holds an `i32` or a string. The spec's `integer` is 32-bit, so this conforms.                                                                                                                                                                                                                                                                                                                                                                                                              | Verified: `src/msg.rs:43-46`                                                               |
| F5  | `lsp-types` 0.97.0 (2024-06-04, MIT) is the latest release. Its `Uri` (fluent-uri 0.1.4) rejects `file:///home/u/a[1].md`, `file:///C:/My Notes/a.md` and `file:///home/u/100%.md`, and accepts the percent-encoded forms and `untitled:Untitled-1`. A rejected URI fails the whole message.                                                                                                                                                                                                           | Verified: crates.io API; scratch program on Rust 1.85                                      |
| F6  | Neovim percent-encodes file URIs with the RFC 3986 set (spaces, `[`, `]`, `%` and non-ASCII are encoded). VS Code encodes too (report). So mainstream clients do not send the URIs of F5.                                                                                                                                                                                                                                                                                                              | Verified: `neovim/runtime/lua/vim/uri.lua` (master)                                        |
| F7  | `tower-lsp` 0.20.0 was released 2023-08-11. `tower-lsp-server` 0.23.0 (2025-12-07) declares Rust 1.85; 0.24.0-rc.1 (2026-09-11) declares 1.87. It runs every incoming message, notifications included, through `buffer_unordered(max_concurrency)`, so a `didChange` can be overtaken by a later `completion`; `concurrency_level(1)` fixes the order but disables `$/cancelRequest` (crate docs). `async-lsp` 0.2.4 declares 1.66 and needs tokio.                                                    | Verified: crates.io API; `tower-lsp-server-0.23.0/src/transport.rs:58-120`                 |
| F8  | LSP 3.17: the client lists `general.positionEncodings` in order of preference; "If the client didn't provide any position encodings the only valid value that a server can return is 'utf-16'"; a `character` past the line length "defaults back to the line length"; line ends are `\n`, `\r\n` and `\r` (report).                                                                                                                                                                                   | Verified: the 3.17 specification                                                           |
| F9  | LSP 3.17: a completion text edit range "must be a single line range and it must contain the position at which completion has been requested"; `InsertTextMode` is `asIs` (1) or `adjustIndentation` (2); a single-file language clears its diagnostics when the file closes, and "If the computed set is empty it has to push the empty array". After `shutdown`, requests get `InvalidRequest`; `exit` ends with 0 after `shutdown`, else 1 (report).                                                 | Verified (except the lifecycle sentence): the 3.17 specification                           |
| F10 | Neovim master sends `positionEncodings = { 'utf-8', 'utf-16', 'utf-32' }`, `snippetSupport = true`, no `insertTextModeSupport`, `relatedInformation = true` and no `versionSupport` for diagnostics, and `workspace.configuration = true`. The latest release is v0.13.0 (2026-12-09, report). Ubuntu noble packages 0.9.5 (report).                                                                                                                                                                   | Verified: `runtime/lua/vim/lsp/protocol.lua` (master)                                      |
| F11 | vscode-languageclient sends `positionEncodings: ['utf-16']`, `insertTextModeSupport` with both modes, and restarts a crashed server 4 times, stopping after the 5th crash in 3 minutes (report). Version 12.0.0 (2026-11-27, MIT) needs `vscode ^1.91.0`. VS Code 1.151.1 is installed.                                                                                                                                                                                                                | Verified: npm registry, `code --version`; report for the client source                     |
| F12 | Helix offers `[utf-8, utf-32, utf-16]`, sets diagnostic `versionSupport` and `workspace.configuration`, and lacks `relatedInformation` and `labelDetailsSupport` (reports).                                                                                                                                                                                                                                                                                                                            | Report: `helix-lsp/src/client.rs`                                                          |
| F13 | VS Code's Markdown auto-closes `{ [ ( <` but **not `$`**. Its LaTeX auto-closes `{`, `\(`→`\)`, `\[`→`\]` and `\left(`→`\right)`, not `$` and not `\begin`. `.tex`, `.ltx`, `.ctx` have language id `latex`; `.sty`, `.cls` have `tex`. Neither word pattern contains `\`.                                                                                                                                                                                                                             | Verified: the installed `markdown-basics` and `latex` extension files                      |
| F14 | The engine takes formula-relative positions in UTF-8 or UTF-16 and returns edits, tab stops and spans in the request's encoding. Every edit range contains the cursor. `Candidate::lsp_snippet(encoding)` escapes `\`, `$` and `}`. `CandidateKind` is `Command`, `Snippet`, `Environment`, `Delimiter`, `Closer`, `Script`, `Wrap`, `Macro`, `Formula` (`non_exhaustive`). `CompletionResponse.is_incomplete` means "more passed the prefix than were returned".                                      | Verified: `engine/types.rs`, `engine/mod.rs:163`, `rust-engine-design.md:152`              |
| F15 | `PositionEncoding` has only `Utf8` and `Utf16`; `to_byte` and `from_byte` clamp and round down to a character boundary over a flat string.                                                                                                                                                                                                                                                                                                                                                             | Verified: `position.rs`                                                                    |
| F16 | `check` returns `{span, kind, opener}` with no message text. `ErrorKind` has 32 variants (`non_exhaustive`) with camelCase serde names. Only the first diagnostic is meant to match KaTeX. `unclosed` has a zero-width span at the formula end and the opener in `opener` (`\frac{a}{b` → span 10..10, opener 8..9). A control word's span includes the whitespace after it (`\fo` before `\n  ` → 7..13).                                                                                             | Verified: `grammar/types.rs:825-881`, `checker.rs:49-61`, release CLI                      |
| F17 | A bad host macro makes every engine call fail with `MacroError` (a `Name`, `Reserved` or `Body` error carrying the name). `Engine::new` with one macro costs about 15 µs after the first engine (M6 15.2).                                                                                                                                                                                                                                                                                             | Verified: `grammar/types.rs:132-142`, `engine/mod.rs:59`                                   |
| F18 | `\label`, `\ref`, `\eqref`, `\cite`, `\intertext` and `\DeclareMathOperator` are unknown to KaTeX 0.19.1; `\nonumber` and `\notag` are known. A host macro `\label` = `\vphantom{#1}` makes `x \label{eq:a_1} y` valid; `\text{#1}` does not (`_` is `wrongMode`).                                                                                                                                                                                                                                     | Verified: release CLI                                                                      |
| F19 | `rust/oracle/notes.mjs` extracts Markdown math with rules that agreed with KaTeX on all 32,629 unique note formulas of the owner's corpus (M3): fences and code spans skipped, quote markers stripped, `$` needs a non-space after it and a closer with no whitespace before it and no digit after it, `$$` and `\[` search the rest of the segment, `$` and `\(` stop at a blank line, a closer inside braces counts only if none is outside. It normalizes CRLF and returns strings without offsets. | Verified: `notes.mjs:62-249`                                                               |
| F20 | KaTeX's lexer treats `\r` as whitespace, so CRLF documents need no normalizing.                                                                                                                                                                                                                                                                                                                                                                                                                        | Verified: `lexer.rs:36`                                                                    |
| F21 | The old `packages/katex-lsp` is an in-memory session object with LSP-shaped types: no JSON-RPC, no stdio, one line of math per document, pull diagnostics it never serves. Its trigger characters were `\ _ ^ { }`.                                                                                                                                                                                                                                                                                    | Report (inventory)                                                                         |
| F22 | The MSRV job runs `cargo build --workspace --lib --locked` and `cargo test --workspace --locked` on 1.85; `verify` runs fmt, clippy `-D warnings` and `cargo test --workspace` on stable. The workflow's path filters cover `rust/**` but not a top-level `editors/`.                                                                                                                                                                                                                                  | Verified: `.github/workflows/katex-rust.yml`                                               |
| F23 | `Engine::grammar_for` compiles a new grammar on **every** call whose request carries macros. With 206 request macros `check` took 942 µs and `complete` 857 µs per call (15 and 108 µs with none). With the same number of macros in `EngineConfig`, `Engine::new` takes 2 ms once, `check` 15 µs and `complete` 134 µs.                                                                                                                                                                               | Verified: `engine/mod.rs:230-243`; release probes                                          |

## 3. Decisions

| #   | Decision                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 | Rejected, and why                                                                                                                                                                                                                                                                                                                                                                                         |
| --- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| L1  | **`lsp-server` 0.10, one synchronous loop**, no tokio. lsp-server supplies framing, `Message` types and `Connection::memory()` for tests; the stdio threads are our own (5.1). All three reports agreed.                                                                                                                                                                                                                                                                                                 | **tower-lsp**: unmaintained since 2023 (F7). **tower-lsp-server**: reorders notifications and requests unless cancellation is given up, needs tokio, and its next line needs 1.87 (F7). **async-lsp**: correct order but tokio and lsp-types 0.95 for microsecond work, against D4.                                                                                                                       |
| L2  | **No `lsp-types`.** A hand-written serde subset (`protocol.rs`, about 15 shapes, roughly 250 lines). Incoming shapes are lenient (`#[serde(default)]`, unknown fields ignored); client capabilities are read by JSON pointer from a `serde_json::Value`. URIs are opaque strings, echoed back byte for byte. Outgoing shapes are pinned by golden files. The protocol report won.                                                                                                                        | **lsp-types 0.97** (regions and editors reports): no release since 2024-06; it pulls bitflags 1 and fluent-uri 0.1; a URI it rejects loses the whole `didOpen` (F5). Mainstream clients encode URIs (F6), so this is a robustness argument, not a known bug; the deciding facts are the age and that the server needs few shapes. **gen-lsp-types**: about one breaking release every two weeks (report). |
| L3  | **Own lifecycle state machine** (section 5). lsp-server is used only for `Connection`, `Message` and framing.                                                                                                                                                                                                                                                                                                                                                                                            | `initialize_start`, `initialize_finish`, `handle_shutdown`: `unwrap` on send, a 30 s blocking wait, and errors on legal message orders (F3).                                                                                                                                                                                                                                                              |
| L4  | **Position encoding: the first entry of the client's `general.positionEncodings` that is `utf-8`, `utf-16` or `utf-32`**; `utf-16` if the list is missing, empty, the wrong type or has none of these. Always sent in `positionEncoding`. VS Code gets utf-16, Neovim and Helix utf-8.                                                                                                                                                                                                                   | **"utf-8 whenever offered"** (editors report): ignores the client's stated order (F8). **utf-16 only**: conversions on every request for utf-8-first clients.                                                                                                                                                                                                                                             |
| L5  | **The engine always gets UTF-8 offsets relative to the region**, with `PositionEncoding::Utf8`. The server converts `{line, character}` ↔ document byte with a line index, per line, in the negotiated encoding; utf-32 counts `char`s. All reports agreed.                                                                                                                                                                                                                                              | Passing `Utf16` to the engine: its offsets are flat while LSP positions are per line, so it would convert twice; and there is no utf-32.                                                                                                                                                                                                                                                                  |
| L6  | **Incremental sync** (`change: 2`), and a Markdown document is re-extracted only around the edit (7.6). A whole text is still accepted. A LaTeX document is still analysed whole. Decided 2026-12-30: the first decision, full text sync, missed the change budgets of section 12 (21).                                                                                                                                                                                                                  | **Full text sync with the whole document re-extracted** (the first decision; the protocol and editors reports): re-extraction was most of the cost of a change, about 5 ms at 100 KB and 48 ms at 1 MB. **Incremental re-extraction for LaTeX**: not done; see the limits in 7.6.                                                                                                                         |
| L7  | **Markdown regions follow `notes.mjs`** (F19), ported to Rust with byte offsets: one rule set, validated on the owner's corpus. Additions: math fences, front matter, masking instead of stripping, open regions for completion, and no diagnostics where an unfinished `$$` or `\[` may have re-paired the delimiters (7.1). The editors report's choice.                                                                                                                                               | **Three dialects plus a pulldown-cmark oracle** (regions report): more faithful to CommonMark and VS Code's preview, but 4-6 days by its own estimate. Dialects can be added later behind a setting; the corpus rules are the ones the owner's notes are written in.                                                                                                                                      |
| L8  | **Regions keep offsets 1:1.** A region's engine text is the document slice with Markdown block-quote markers on continuation lines replaced by spaces of the same length. The markers are ASCII, so every encoding keeps its length, and KaTeX reads spaces as whitespace. Document offset = region offset + `region.start`. The protocol and editors reports won.                                                                                                                                       | **A region as a list of pieces with synthetic text** (regions report): needed only for escaped `\|` in table cells and synthetic wrappers around LaTeX environments KaTeX lacks; both are out of scope (section 7.3, 16).                                                                                                                                                                                 |
| L9  | **Open regions are first-class for completion only.** When no closed region holds the cursor, the latest qualifying opener before it starts an open region that runs to the end of the cursor's line (clipped). In Markdown this includes a `$` whose first closer does not qualify, such as a new formula typed before an existing one. `$\fr‸` completes before `$` is closed, which matters because nobody auto-closes `$` (F13). Open regions never get diagnostics. All reports agreed on the need. | No completion until the closer is typed: breaks the normal typing order in every editor.                                                                                                                                                                                                                                                                                                                  |
| L10 | **LaTeX regions stop at a blank line**; KaTeX-native display environments are passed whole (`\begin`…`\end`); a few LaTeX-only environments pass their body; verbatim, comments and `\verb` are skipped. LaTeX documents get built-in shims (`\label`, `\ref`, `\eqref`, `\cite`, `\intertext`) and macros harvested from `\newcommand` and friends, compiled into a per-document engine, never sent with a request (F23).                                                                               | Searching for a closer across paragraphs: one stray `$` would flip the rest of the file. No shims: every equation with a `\label` would be flagged (F18).                                                                                                                                                                                                                                                 |
| L11 | **Push diagnostics** (`publishDiagnostics`), with the document version, **debounced** by a deadline on the loop (`recv_deadline`), cleared with `[]` on close, **first diagnostic per formula**, cached by formula.                                                                                                                                                                                                                                                                                      | **Pull diagnostics**: not every client supports them. **Publishing when the input queue drains** (editors report): the stdio channel is zero-capacity, so `is_empty()` is always true and a drain test would coalesce nothing (F2). **Every diagnostic** (editors report): only the first matches KaTeX; later ones can be cascades (F16).                                                                |
| L12 | **Completion items**: always a plain `textEdit`, `filterText` from the engine (it starts with `\`), `sortText` = rank, `preselect` only on item 0 and only if the client supports it, snippets only for items with tab stops and only if the client supports them. Multi-line items are snippets where supported and get the cursor line's quote markers (and, for clients that support `asIs`, its indentation) after each newline (8.2). `isIncomplete` is true for any non-empty word list.           | `InsertReplaceEdit`: the "insert" variant would keep a word's tail (`\alphapha`), which the engine never validated. `insertText` alone: `\` is outside the word patterns (F13). Trusting the engine's `is_incomplete` alone (truncation): the list changes shape as a word grows (`\lef` has one pair, `\left` four), so a client filtering a stale list hides the right items (editors report).          |
| L13 | **Trigger kind**: LSP `Invoked` (1) becomes engine `Invoked` only if the character before the cursor is not an ASCII letter or digit; everything else is `Automatic`. Trigger characters: `\`, `{`, `^`, `_`.                                                                                                                                                                                                                                                                                            | Mapping kind 1 straight through: VS Code also sends kind 1 while the user types an identifier in `.tex` (quick suggestions on), so typing `a` in `\frac{a‸` would list the closer `}{}` and Enter would accept it (editors report). The prototype's `}` trigger: the engine lists nothing there (F21).                                                                                                    |
| L14 | **Settings: one `katex` object**, read **field by field and leniently** from `initializationOptions` and from `workspace/didChangeConfiguration` when `settings.katex` is an object. A bad field falls back to its default with one `window/showMessage` warning; a bad macro is dropped by name. No pull, no dynamic registration.                                                                                                                                                                      | **`host::EngineOptions` with `deny_unknown_fields`, `initializationOptions` only** (editors report): one typo would fail `initialize` and the editor would show a dead server. **Pull plus registration plus a settings gate** (protocol report): three more states for a feature only VS Code needs; the VS Code extension restarts the server on a settings change instead.                             |
| L15 | **Panics are contained**: `catch_unwind` around each dispatched message and each engine call; a document changes only after its new analysis is computed, though not atomically (6.1); the loop runs on a thread with an 8 MiB stack; `unwrap_used`, `expect_used`, `panic`, `print_stdout` and `dbg_macro` are denied outside tests (`--version` and `--help` use `writeln!(io::stdout(), …)`).                                                                                                         | Letting the process die: VS Code stops restarting after 5 crashes (F11); Neovim does not restart by default (**Assumed**).                                                                                                                                                                                                                                                                                |
| L16 | **Logs never contain document or formula text.** Logging goes through `window/logMessage` after `initialize` is answered and to stderr before that; no global `log` logger is installed, so lsp-server's message dump stays silent (F3); its error strings are not logged.                                                                                                                                                                                                                               | The `log` or `tracing` crates: they would switch on lsp-server's dump of every message.                                                                                                                                                                                                                                                                                                                   |
| L17 | **Crate `rust/crates/katex-lsp`**, member of the 1.85 workspace, `publish = false`, `[lints] workspace = true`, lib + bin, binary `katex-lsp` (placeholder, D7). Stdio only; `--stdio` is accepted and ignored, `--version` and `--help` work, anything else exits 2.                                                                                                                                                                                                                                    | A workspace of its own: only needed if a dependency raised the MSRV; none does (F1). TCP: no editor needs it.                                                                                                                                                                                                                                                                                             |
| L18 | **Editors**: a private dev extension in `editors/vscode` (plain JavaScript, `vscode-languageclient` 12.0.0, own lockfile, outside the npm workspaces), a Neovim `lsp/katex_lsp.lua` config, a Helix snippet. Zed needs an extension; whether to write one is an owner decision on editor distribution.                                                                                                                                                                                                   | A published extension or an nvim-lspconfig entry: both wait for the public name (D7).                                                                                                                                                                                                                                                                                                                     |

## 4. Crate layout and dependencies

```text
rust/crates/katex-lsp/
  Cargo.toml          publish = false; lints = workspace; [[bin]] name = "katex-lsp", doc = false
  src/main.rs         args, panic hook, 8 MiB loop thread, stdio threads, exit codes
  src/lib.rs          pub fn run(connection: Connection) -> Exit  (#[doc(hidden)], for tests)
  src/server.rs       lifecycle state machine, loop, dispatch, panic guard, debounce
  src/protocol.rs     serde subset: params, results, error codes
  src/capabilities.rs reads client capabilities (JSON pointers), negotiates, builds the result
  src/position.rs     LineIndex (with in-place edit), Encoding {Utf8, Utf16, Utf32}, ranged-change applier
  src/document.rs     Store, Document {uri, kind, version, text, index, regions, state, macros, engine}
  src/regions/mod.rs  Region, OpenRegion, DocKind, State, Edit, Patch, extract(), analyse(), update(), lookup()
  src/regions/markdown.rs
  src/regions/latex.rs
  src/config.rs       Settings, lenient parse, engine build with macro isolation
  src/validate.rs     is one macro acceptable to the engine (used by config and macros)
  src/macros.rs       LaTeX shims and the \newcommand harvest
  src/completion.rs   request → engine → CompletionList
  src/diagnostics.rs  pass, cache, ranges, publish
  src/messages.rs     ErrorKind → English message
  src/log.rs          Logger (window/logMessage, stderr), privacy rules, panic hook
  tests/              see section 13
editors/              VS Code extension, Neovim and Helix configs, samples (section 15)
```

`Cargo.toml` dependencies, each with a one-line reason in a comment:

| Crate                 | Version                | License           | Why                                                      | Notes                                                                           |
| --------------------- | ---------------------- | ----------------- | -------------------------------------------------------- | ------------------------------------------------------------------------------- |
| `katex-complete`      | path, features `serde` | Apache-2.0        | the engine; `serde` for the camelCase `ErrorKind` names  | already in the workspace                                                        |
| `lsp-server`          | `0.10`                 | MIT OR Apache-2.0 | framing, `Message`, `Connection`                         | F1; no `rust-version`, so `Cargo.lock` pins it and the MSRV job catches a raise |
| `crossbeam-channel`   | `0.5`                  | MIT OR Apache-2.0 | stdio channels; `recv_deadline` on lsp-server's receiver | already a dependency of lsp-server; named for the import                        |
| `serde`, `serde_json` | `1`                    | MIT OR Apache-2.0 | the protocol subset                                      | already used                                                                    |

Net new crates in the tree: lsp-server, crossbeam-channel, crossbeam-utils,
log. No dev-dependency is added: tests use a hand-written seeded xorshift for
random inputs, as the core's fuzz tests do.

## 5. Protocol

### 5.1 Lifecycle and error codes

| State         | Message                                                                | Reaction                                                                     |
| ------------- | ---------------------------------------------------------------------- | ---------------------------------------------------------------------------- |
| Uninitialized | `initialize`                                                           | Read leniently (never fails). Answer with section 5.2. Go to Running.        |
| Uninitialized | other request                                                          | -32002 `ServerNotInitialized`, message "the server is not initialized"       |
| Uninitialized | notification other than `exit`                                         | dropped                                                                      |
| any           | `exit`                                                                 | leave the loop: exit code 0 after `shutdown`, otherwise 1                    |
| Running       | second `initialize`                                                    | -32600 `InvalidRequest`                                                      |
| Running       | `initialized`                                                          | log the client name at debug level; nothing else                             |
| Running       | `textDocument/completion`                                              | section 8                                                                    |
| Running       | `shutdown`                                                             | answer `null`, drop pending diagnostics, go to ShuttingDown                  |
| Running       | any other request, `$/…` included                                      | -32601 `MethodNotFound`                                                      |
| Running       | request whose params do not parse                                      | -32602 `InvalidParams`; a fixed message, never a value (note below)          |
| Running       | `didOpen`, `didChange`, `didClose`, `workspace/didChangeConfiguration` | sections 6, 9, 11                                                            |
| Running       | `$/cancelRequest`, `$/setTrace`, `didSave`, unknown notification       | ignored (debug log)                                                          |
| Running       | notification whose params do not parse                                 | warning logged (no values), ignored                                          |
| ShuttingDown  | any request                                                            | -32600 `InvalidRequest` (F9)                                                 |
| ShuttingDown  | notification other than `exit`                                         | ignored                                                                      |
| any           | a handler panics during a request                                      | -32603 `InternalError`, "internal error (see the server log)"                |
| any           | stdin closed (receiver disconnected)                                   | exit code 1                                                                  |
| any           | a send fails (writer gone)                                             | `std::process::exit(1)` without joining the reader, which may block on stdin |

- serde_json's error text can quote values ("invalid type: string …"), so it
  is never forwarded. A message starting "missing field `" holds only a field
name from the server's own types and is sent as `invalid params: …`; every
  other parse failure is just "invalid params".
- `$/cancelRequest` is ignored: the loop answers each request before it reads
  the next message, so a cancel always arrives after its answer. The spec lets
  a server ignore `$/` notifications, and requests take milliseconds.
- The stdio transport is our own (`main.rs`): a reader and a writer thread on
  zero-capacity channels, as in lsp-server's, whose `IoThreads::join` returns a
  reader error before it joins the writer and so could cut the last frame.
- The server drops its `Connection` first (otherwise the writer thread never
  ends), then joins the writer, always, and then the reader, except after a
  panic of the loop thread. A join error is logged by `io::ErrorKind` only (F3:
  its text may hold a message body). The server finishes writing before it
  exits, so a client that stops reading stdout without closing it keeps it
  alive.
- A malformed body ends the connection in the reader (F3). This is accepted, as
  rust-analyzer accepts it; the client restarts the server.

### 5.2 Capabilities (exact JSON)

The `initialize` result. `positionEncoding` is the negotiated one (L4); this
is the answer to VS Code:

```json
{
  "capabilities": {
    "positionEncoding": "utf-16",
    "textDocumentSync": { "openClose": true, "change": 2 },
    "completionProvider": {
      "triggerCharacters": ["\\", "{", "^", "_"],
      "resolveProvider": false
    }
  },
  "serverInfo": { "name": "katex-lsp", "version": "0.0.0" }
}
```

`change: 2` is incremental sync (L6): the client sends ranges. A change
without a range is still accepted and replaces the text.

No `diagnosticProvider` (push only), no `codeActionProvider`, no
`hoverProvider`. Golden files: `tests/golden/initialize-utf8.json`,
`-utf16.json`, `-utf32.json`.

Negotiation (`general.positionEncodings` → `positionEncoding`):

| Client sends                             | Server answers |
| ---------------------------------------- | -------------- |
| field missing                            | `utf-16`       |
| `[]`                                     | `utf-16`       |
| `["utf-16"]` (VS Code)                   | `utf-16`       |
| `["utf-8", "utf-16", "utf-32"]` (Neovim) | `utf-8`        |
| `["utf-8", "utf-32", "utf-16"]` (Helix)  | `utf-8`        |
| `["utf-32"]`                             | `utf-32`       |
| `["utf-16", "utf-8"]`                    | `utf-16`       |
| `["bogus", "utf-32"]`                    | `utf-32`       |
| `["bogus"]` or `"utf-8"` (wrong type)    | `utf-16`       |

### 5.3 Client capabilities read

JSON pointers into `InitializeParams`; a missing value or a wrong type counts
as absent.

| Pointer                                                                               | Use                                            |
| ------------------------------------------------------------------------------------- | ---------------------------------------------- |
| `/capabilities/general/positionEncodings`                                             | L4                                             |
| `/capabilities/textDocument/completion/completionItem/snippetSupport`                 | snippet or plain text                          |
| `/capabilities/textDocument/completion/completionItem/preselectSupport`               | send `preselect` or not                        |
| `/capabilities/textDocument/completion/completionItem/insertTextModeSupport/valueSet` | send `insertTextMode: 1` if it holds 1         |
| `/capabilities/textDocument/completion/completionItemKind/valueSet`                   | kind fallbacks (section 8.3)                   |
| `/capabilities/textDocument/publishDiagnostics/relatedInformation`                    | the "formula ends here" location (section 9.2) |
| `/initializationOptions`                                                              | first settings layer (section 11)              |
| `/clientInfo/name`                                                                    | debug log only                                 |

### 5.4 Messages the server handles

```json
{"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{
  "uri":"file:///c%3A/notes/a.md","languageId":"markdown","version":1,"text":"Euler: $e^{i\\pi}\\al$"}}}
{"jsonrpc":"2.0","method":"textDocument/didChange","params":{"textDocument":{
  "uri":"file:///c%3A/notes/a.md","version":2},"contentChanges":[{"range":{"start":{"line":0,"character":19},
  "end":{"line":0,"character":19}},"text":"p"}]}}
{"jsonrpc":"2.0","method":"textDocument/didClose","params":{"textDocument":{"uri":"file:///c%3A/notes/a.md"}}}
{"jsonrpc":"2.0","id":7,"method":"textDocument/completion","params":{
  "textDocument":{"uri":"file:///c%3A/notes/a.md"},"position":{"line":0,"character":19},
  "context":{"triggerKind":2,"triggerCharacter":"\\"}}}
{"jsonrpc":"2.0","method":"workspace/didChangeConfiguration","params":{"settings":{"katex":{"maxCandidates":10}}}}
```

Errors are standard JSON-RPC errors:

```json
{"jsonrpc":"2.0","id":3,"error":{"code":-32601,"message":"unknown method: textDocument/hover"}}
{"jsonrpc":"2.0","id":4,"error":{"code":-32602,"message":"invalid params: missing field `position`"}}
```

## 6. Documents and positions

### 6.1 Store

- `HashMap<String, Document>` keyed by the URI exactly as received.
- `didOpen` stores `{kind, version, text}` and builds the line index and
  regions. A second `didOpen` for the same URI replaces the first (warning).
- `didChange` on an unknown URI is ignored (warning). A version that does not
  increase is applied anyway with a warning: the client's text is the truth
  (the old prototype threw, F21). Changes apply in order; a change without a
  range replaces the text, one with a range goes through the applier.
- `Document::update` then finds the one stretch that differs between the old
  and the new text (their common prefix and suffix), so a client that sends
  whole texts gains too. It edits the line index for those bytes and
  re-extracts a Markdown document around them (7.6). A LaTeX document is
  analysed and its macros harvested again. New settings analyse every
  document whole.
- The new analysis is computed before the document changes, so a panic there
  leaves it as it was. The region patch and then the line index are changed in
  place, which is not atomic. While the patch is applied, the extraction state
  is taken out: after a panic at that point the next update analyses the whole
  text, and the regions may be inconsistent until then. A panic in the line
  index edit would leave new regions beside the old text and a partly edited
  index, and later updates do not rebuild the index (new settings or reopening
  do). No input is known to cause either panic, and no test covers them.
- `didClose` removes the document, cancels its deadline and publishes
  `{"uri": …, "diagnostics": []}` without a version.

### 6.2 Document kind

| `languageId` (lowercased)                                                            | Kind                                                                                              |
| ------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------- |
| `markdown`                                                                           | Markdown                                                                                          |
| `latex` (VS Code `.tex`, Helix), `tex` (VS Code `.sty`, Neovim), `plaintex` (Neovim) | LaTeX                                                                                             |
| anything else                                                                        | by the URI's extension: `.md`, `.markdown` → Markdown; `.tex`, `.ltx`, `.latex` → LaTeX; else Off |

Checked first, whatever the `languageId`: a URI ending `.sty`, `.cls`, `.dtx`
or `.ins` is Off. Package code is full of catcode and `@` tricks that would
give spurious regions; VS Code calls `.sty` and `.cls` `tex` (F13), which
Neovim also uses for `.tex`, so the language id cannot tell them apart.

An Off document is tracked but never analysed: completion answers `null`,
diagnostics are `[]`.

### 6.3 Line index and conversion

- `starts: Vec<usize>`: byte offsets of line starts, after `\n`, after
  `\r\n`, and after a `\r` not followed by `\n` (F8). Built when a document
  is opened; a change then edits the stored index in place, reading only the
  changed bytes. To apply ranged changes, the server first works on a copy of
  the text and of the index.
- Position → byte: `line` past the last line gives the document end.
  Otherwise `character` is counted over the line without its line end, in the
  negotiated encoding, with `PositionEncoding::Utf16.to_byte` /
  `Utf8.to_byte` on the line slice, or a `char` count for utf-32. A value past
  the line length gives the line end (F8); a value inside a character rounds
  down, as the core does.
- Byte → position: binary search for the line, then
  `from_byte` on the line slice. A byte inside a `\r\n` maps to the line end.
- Slicing uses `str::get`, never indexing (L15).
- Caps: a document over 16 MiB is not analysed (one warning per document); a
  region over 64 KiB is neither checked nor completed (the engine's budget is
  5 ms at 4,000 characters); at most 1,000 diagnostics per document.

## 7. Region extraction

`regions` is a pure module with no protocol types, so it can move to its own
crate later.

```rust
pub enum DocKind { Markdown, Latex, Off }

pub struct Region {
    pub start: usize,              // document byte of the first content byte
    pub end: usize,                // document byte just after the content
    pub mode: MathMode,            // the engine's Inline | Display
    pub check: bool,               // false: completion only (section 7.3)
    pub masked: Vec<Range<usize>>, // document bytes the engine sees as spaces
}

pub struct OpenRegion {            // an opener with no accepted closer
    pub start: usize,              // just after the opener
    pub limit: usize,              // paragraph or segment end, clipped at the next region
    pub mode: MathMode,
    pub masked: Vec<Range<usize>>,
}

pub struct Regions { pub closed: Vec<Region>, pub open: Vec<OpenRegion> } // sorted, disjoint
pub fn extract(kind: DocKind, text: &str, settings: &RegionSettings) -> Regions;
impl Region { pub fn text<'a>(&self, doc: &'a str) -> Cow<'a, str>; } // borrows when nothing is masked
```

**Lookup at the cursor** (completion):

1. A closed region holds the cursor if `start ≤ cursor ≤ end`: `$‸x$` and
   `$x‸$` are inside, `‸$x$` and `$x$‸` are outside. A cursor in a masked
   range counts as outside.
2. Otherwise the last open region with `start ≤ cursor ≤ limit` is used, cut
   to end at the end of the cursor's line or at `limit`, whichever is first.
   Text after the cursor on that line is included, so `\al‸pha` replaces the
   whole word.
3. Otherwise the cursor is outside math.

### 7.1 Markdown rules (port of `notes.mjs`, F19)

The scan works in **segments**, stretches of lines that formulas cannot
cross, and inside a segment in **paragraphs** (separated by a line holding
only spaces, tabs and a line end).

| Rule          | Behaviour                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| ------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Line ends     | `\n`, `\r\n`, `\r`; nothing is normalized (F20).                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| Front matter  | At line 0 only: `---` up to a line `---` or `...`. Skipped. Without a closing line it is not front matter. (New; notes have none, **Assumed** harmless.)                                                                                                                                                                                                                                                                                                                                                                                    |
| Fences        | A line of optional indentation, optional list markers and optional quote markers, then 3 or more backticks (info string without backticks) or 3 or more `~`. It closes on a line of the same character, at least as long, or when its quote ends, or at the end of the document. A fence ends the segment before and after it.                                                                                                                                                                                                              |
| Math fences   | A fence whose info string's first word is in `markdown.mathFences` (default `["math"]`) is one Display region over its body lines (quote markers masked). Without a closing fence it is an open region. Other fences are skipped.                                                                                                                                                                                                                                                                                                           |
| Quote markers | A line's quote prefix is `[ \t]*` + list markers + `(>[ \t]?)+`. The count of `>` on the segment's first line is its depth. A line whose count differs ends the segment, except inside a display formula that **holds** (its opener starts or ends its line): there at most `depth` markers are taken from each line and any further `>` is math. Taken markers are masked inside regions.                                                                                                                                                  |
| Escapes       | `\` and the next character are skipped as a pair, so `\$` is a literal dollar.                                                                                                                                                                                                                                                                                                                                                                                                                                                              |
| Code spans    | A run of n backticks opens a span that closes at the next run of exactly n backticks in the same paragraph; the span is skipped. With no closing run the backticks are literal.                                                                                                                                                                                                                                                                                                                                                             |
| `$$…$$`       | Display. The closer is searched for in the rest of the segment (it may cross blank lines). See "Unfinished display openers" below.                                                                                                                                                                                                                                                                                                                                                                                                          |
| `\[…\]`       | Display, searched for in the rest of the segment. On by default (`markdown.brackets`).                                                                                                                                                                                                                                                                                                                                                                                                                                                      |
| `\(…\)`       | Inline, searched for in the paragraph. On by default (`markdown.brackets`).                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| `$…$`         | Inline. The opener must be followed by a non-whitespace character. The closer is the first `$` found by the closer search in the paragraph; if it is preceded by whitespace or followed by an ASCII digit, the opener is a literal dollar and the scan moves on one character.                                                                                                                                                                                                                                                              |
| Closer search | Skips escape pairs and counts `{` and `}`; a closer at depth ≤ 0 is taken at once; if none is found, the first closer seen inside braces is taken. The port must stay linear on openers inside unbalanced braces (the `notes.mjs` loop rescans for each).                                                                                                                                                                                                                                                                                   |
| Open regions  | A qualifying opener (`$` + non-space, `$$`, `\(`, `\[`, a math fence) with no accepted closer becomes an open region. This includes a `$` whose first closer is disqualified. It is clipped at the delimiter of the next closed region or opener. Its limit is the paragraph end, except: a math fence runs to its search limit, and `$$` or `\[` run to the segment end only if the opener holds its line (only the quote prefix before it, or nothing after it), so a stray `\[1]` in prose does not turn the rest of the file into math. |
| Not handled   | Indented code blocks, HTML blocks and comments, link destinations, tables with `\|`: as in `notes.mjs`, which the corpus validated. Listed in section 17.                                                                                                                                                                                                                                                                                                                                                                                   |

**Unfinished display openers.** While a new `$$` is being typed, it pairs with
the next existing `$$`, every later pair shifts, and prose becomes math. So:

- if a segment holds a `$$` or `\[` with no closer, all closed `$$` or `\[`
  regions of that segment get `check = false` until it is closed;
- a `\[` region whose content holds another unescaped `\[` gets
  `check = false`.

Completion is unaffected. Two unfinished `$$` in one segment give an even
count and are not detected (section 17).

Deliberate differences from VS Code's Markdown preview (report, from its
source): the preview opens `$` only when it is not preceded by a word
character (`foo$x$bar` is not math there, but is here) and has no whitespace
or brace rule. The server follows the owner's corpus; a `dialect` setting is
later work.

### 7.2 LaTeX rules

One forward byte scan in two modes. All delimiters are ASCII.

| Mode | Input                                                                                                                     | Action                                                                                                                                                                                                                                                                                                                                    |
| ---- | ------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Text | `{$}` (array column specs such as `>{$}c<{$}`), in either mode                                                            | skipped as a unit                                                                                                                                                                                                                                                                                                                         |
| Text | `\newcommand`, `\renewcommand`, `\providecommand`, `\def`, `\newenvironment`, `\renewenvironment`, `\DeclareMathOperator` | skip the name and every argument: a body such as `{\begin{equation}}` is not a region. Uses of such a shortcut (`\be … \ee`) are not detected                                                                                                                                                                                             |
| Text | `%`                                                                                                                       | comment to the end of the line                                                                                                                                                                                                                                                                                                            |
| Text | `\` + one non-letter                                                                                                      | `\(` opens Inline, `\[` opens Display; any other pair (`\$`, `\%`, `\\`, `\{`) is skipped                                                                                                                                                                                                                                                 |
| Text | `\verb` or `\verb*`                                                                                                       | the next character is the delimiter; skip to its next occurrence on the same line, or to the line end                                                                                                                                                                                                                                     |
| Text | `\begin{name}`, name in the verbatim set (`verbatim`, `verbatim*`, `Verbatim`, `lstlisting`, `minted`, `comment`)         | skip to `\end{name}`; unclosed runs to the end of the document, as in LaTeX                                                                                                                                                                                                                                                               |
| Text | `\begin{name}`, name in the environment table (7.3)                                                                       | open a region                                                                                                                                                                                                                                                                                                                             |
| Text | `\end{document}`                                                                                                          | stop: LaTeX ignores the rest                                                                                                                                                                                                                                                                                                              |
| Text | `$$` / `$`                                                                                                                | open Display / Inline                                                                                                                                                                                                                                                                                                                     |
| Math | `%`                                                                                                                       | comment to the line end: it stays in the engine text (KaTeX accepts `%` comments), but closers and braces inside it do not count                                                                                                                                                                                                          |
| Math | `{` / `}`                                                                                                                 | push / pop a brace group (a stray `}` is ignored). A group is a **text group** if the command before it, earlier `{…}` arguments skipped, is `\text`, `\textrm`, `\textsf`, `\texttt`, `\textbf`, `\textit`, `\textnormal`, `\textcolor`, `\mbox`, `\hbox`, `\fbox`, `\colorbox`, `\fcolorbox`, `\tag`, `\intertext` or `\shortintertext` |
| Math | `$` inside a text group                                                                                                   | math inside a text argument (`\text{$x$}`): not a closer                                                                                                                                                                                                                                                                                  |
| Math | `$` elsewhere                                                                                                             | closes `$`, unbalanced braces or not (the engine reports them); a `$$` region closes only on `$$`; inside `\(`, `\[` or an environment it is skipped                                                                                                                                                                                      |
| Math | `\)`, `\]`, `\end{name}` outside text groups                                                                              | closes the matching opener, unbalanced braces or not                                                                                                                                                                                                                                                                                      |
| Math | other `\` sequences                                                                                                       | skipped as a unit, `\$` and a nested `\begin` included                                                                                                                                                                                                                                                                                    |
| Math | a blank line                                                                                                              | the paragraph ends (TeX stops math at `\par`). If a closer was passed over inside a text group (an unfinished `\text{`), close at the first one and resume Text mode after it, at most once per paragraph so the scan stays linear. Otherwise the region is **open**, with its limit at the end of the last non-blank line                |
| Math | end of input or `\end{document}`                                                                                          | the same as for a blank line                                                                                                                                                                                                                                                                                                              |

The whole file is scanned, preamble included (`\title{On $x$}` is math).

### 7.3 LaTeX environments

| Environment                                                                                           | Region                                            | Mode    | Diagnostics                                                                                             |
| ----------------------------------------------------------------------------------------------------- | ------------------------------------------------- | ------- | ------------------------------------------------------------------------------------------------------- |
| `equation`, `equation*`, `align`, `align*`, `alignat`, `alignat*`, `gather`, `gather*` (KaTeX-native) | the whole `\begin{…}…\end{…}`, arguments included | Display | yes; `&`, `\\` and `\tag` are legal, and an unclosed environment gets the engine's own `\end{…}` closer |
| `math`                                                                                                | body                                              | Inline  | yes                                                                                                     |
| `displaymath`, `multline`, `multline*`                                                                | body                                              | Display | yes                                                                                                     |
| `flalign`, `flalign*`, `eqnarray`, `eqnarray*`                                                        | body                                              | Display | **no** (`check = false`): their `&` has no KaTeX equivalent without a synthetic wrapper                 |

`split`, `aligned`, `cases`, `CD` and the like appear inside math and are left
to the engine.

### 7.4 LaTeX macros

For LaTeX documents only, and **never as request macros** (F23). Each LaTeX
document holds an `Engine` built from
`EngineConfig::with_macros(settings + shims + harvest)`, one definition per
name in that order of precedence. It is rebuilt only when the macro set
changes (about 2 ms for 206 macros); requests carry no macros. Markdown
documents use the base engine.

- **Shims** (always on): `\label`, `\ref`, `\eqref`, `\cite` =
  `\vphantom{#1}` (F18: swallows the argument as math, renders nothing);
  `\intertext`, `\shortintertext` = `\text{#1}`.
- **Harvest** (`latex.harvestMacros`, default on), outside comments and
  verbatim, anywhere in the file: `\newcommand`, `\renewcommand`,
  `\providecommand` as `{\x}[n]{body}`, `\x[n]{body}` or `{\x}{body}`;
  `\def\x{body}` with no parameter text; `\DeclareMathOperator{\x}{t}` →
  `\operatorname{t}` and the starred form → `\operatorname*{t}`. Skipped:
  optional-argument defaults, `\let`, unbalanced braces.
- Each harvested macro is validated alone (`validate.rs`: `Engine::new` with
  that one macro, about 15 µs, F17), and the result is cached by (name, body). One that fails, or whose name is already a shim, a
  setting macro or an earlier harvest, is dropped and logged once by name
  only. Without this a single bad definition would make every request fail
  (F17).
- The set is recomputed when the text changes and compared by value; a
  changed set rebuilds the document's engine and clears its diagnostics cache.

### 7.5 Examples (fixture table)

Notation: `↵` is a line end, `·` a byte the engine sees as a space (masked),
`‸` the cursor. "Open" regions are used by completion only. These rows become
`tests/fixtures/regions.json`; the test finds each expected text in order in
the document to get offsets, so the table and the fixture cannot drift.

| #   | Kind | Document                                          | Expected regions                                                                                            |
| --- | ---- | ------------------------------------------------- | ----------------------------------------------------------------------------------------------------------- |
| R1  | md   | `Euler: $e^{i\pi}+1=0$.`                          | Inline `e^{i\pi}+1=0`                                                                                       |
| R2  | md   | `a $x$ and $y$ b`                                 | Inline `x`; Inline `y`                                                                                      |
| R3  | md   | `It costs $5 and $10.`                            | none closed (the closer before `10` follows a space); open Inline `5 and `; open Inline `10.`               |
| R4  | md   | `$x$5`                                            | none closed (closer followed by a digit, so the first `$` is literal); open Inline `x`; open Inline `5`     |
| R5  | md   | `$ x $`                                           | none (opener followed by a space)                                                                           |
| R6  | md   | `foo$x$bar`                                       | Inline `x` (differs from VS Code's preview, 7.1)                                                            |
| R7  | md   | `\$5 and $x$`                                     | Inline `x`                                                                                                  |
| R8  | md   | `$\$5$`                                           | Inline `\$5`                                                                                                |
| R9  | md   | `$\text{a$b}$`                                    | Inline `\text{a$b}` (the inner `$` is inside braces and another closer exists outside)                      |
| R10 | md   | `$a↵b$`                                           | Inline `a↵b`                                                                                                |
| R11 | md   | `$a↵↵b$`                                          | none closed; open Inline `a` (limit: the paragraph; the last `$` has nothing after it, so it opens nothing) |
| R12 | md   | `$$\int_0^1 f$$`                                  | Display `\int_0^1 f`                                                                                        |
| R13 | md   | `$$↵\begin{aligned}a&=b\end{aligned}↵$$`          | Display `↵\begin{aligned}a&=b\end{aligned}↵`                                                                |
| R14 | md   | `$$↵a↵↵b↵$$`                                      | Display `↵a↵↵b↵` (segment-wide, as `notes.mjs`)                                                             |
| R15 | md   | `\(a+b\)`                                         | Inline `a+b`                                                                                                |
| R16 | md   | `\[a+b\]`                                         | Display `a+b`                                                                                               |
| R17 | md   | `\(a↵↵b\)`                                        | none closed; open Inline `a`                                                                                |
| R18 | md   | `` `$x$` and $y$ ``                               | Inline `y`                                                                                                  |
| R19 | md   | ``` ``a`$x$`b`` c ```                             | none (a two-backtick code span)                                                                             |
| R20 | md   | ` ```↵$x$↵```↵$y$ `                               | Inline `y`                                                                                                  |
| R21 | md   | `~~~tex↵$x$↵~~~`                                  | none                                                                                                        |
| R22 | md   | ` ```math↵\frac12↵``` `                           | Display `\frac12↵`                                                                                          |
| R23 | md   | ` ```math↵\fr‸ ` (no closing fence)               | open Display `\fr`                                                                                          |
| R24 | md   | `> Let $x$ be`                                    | Inline `x`                                                                                                  |
| R25 | md   | `> $$↵> a\\↵> b↵> $$`                             | Display `↵··a\\↵··b↵··`                                                                                     |
| R26 | md   | `> $$↵> a > b↵> $$`                               | Display `↵··a > b↵··` (a `>` after the taken markers is math)                                               |
| R27 | md   | `> $a↵b$`                                         | none closed (the quote ends the segment); open Inline `a`                                                   |
| R28 | md   | `- $x^2$`                                         | Inline `x^2`                                                                                                |
| R29 | md   | `$x$↵↵$y$` with CRLF line ends                    | Inline `x`; Inline `y`                                                                                      |
| R30 | md   | `---↵title: $x$↵---↵$y$`                          | Inline `y`                                                                                                  |
| R31 | md   | `Let $\fr‸`                                       | open Inline `\fr`                                                                                           |
| R32 | md   | `$$↵\begin{al‸`                                   | open Display `↵\begin{al`                                                                                   |
| R33 | md   | `<!-- $x$ -->`                                    | Inline `x` (HTML comments are not handled, 7.1)                                                             |
| R34 | tex  | `Text $x$ and \(y\).`                             | Inline `x`; Inline `y`                                                                                      |
| R35 | tex  | `\[ a \]` and `$$a$$`                             | Display `a` with its two spaces (`␣a␣`); Display `a`                                                        |
| R36 | tex  | `% $x$`                                           | none                                                                                                        |
| R37 | tex  | `50\% of $x$`                                     | Inline `x`                                                                                                  |
| R38 | tex  | `\verb\|$x$\| and $y$`                            | Inline `y`                                                                                                  |
| R39 | tex  | `\begin{verbatim}$x$\end{verbatim}`               | none                                                                                                        |
| R40 | tex  | `\begin{equation}↵a=b \label{e:1}↵\end{equation}` | Display `\begin{equation}↵a=b \label{e:1}↵\end{equation}`                                                   |
| R41 | tex  | `\begin{align*}a&=b\\c&=d\end{align*}`            | Display, the whole environment                                                                              |
| R42 | tex  | `\begin{multline}a\\b\end{multline}`              | Display `a\\b`                                                                                              |
| R43 | tex  | `\begin{flalign}a&b\end{flalign}`                 | Display `a&b`, `check = false`                                                                              |
| R44 | tex  | `$\text{if $x$}$`                                 | Inline `\text{if $x$}`                                                                                      |
| R45 | tex  | `$a↵↵b$`                                          | open Inline `a`; an empty open Inline region after the last `$` (TeX has no non-space rule)                 |
| R46 | tex  | `\begin{equation}a↵↵b\end{equation}`              | open Display `\begin{equation}a`                                                                            |
| R47 | tex  | `\begin{math}x\end{math}`                         | Inline `x`                                                                                                  |
| R48 | tex  | `\title{On $x$}`                                  | Inline `x`                                                                                                  |
| R49 | tex  | `\end{document}↵$x$`                              | none                                                                                                        |
| R50 | tex  | `a $x % $↵y$ b`                                   | Inline `x % $↵y` (the `$` in the comment does not close)                                                    |
| R51 | md   | `Let $\fr and then $y$ is real.`                  | Inline `y`; open Inline `\fr and then `                                                                     |
| R52 | md   | `$\fr↵$y$`                                        | Inline `y`; open Inline `\fr↵`                                                                              |
| R53 | md   | `New $$↵↵$$↵a↵$$`                                 | Display `↵↵`, `check = false`; open Display, empty                                                          |
| R54 | md   | `see \[1]↵↵text`                                  | none closed; open Display `1]` (paragraph only)                                                             |
| R55 | tex  | `$\frac{a}{b$ and $\alpha$`                       | Inline `\frac{a}{b`; Inline `\alpha`                                                                        |
| R56 | tex  | `\begin{equation}\frac{a}{b\end{equation}`        | Display, the whole environment                                                                              |
| R57 | tex  | `\begin{tabular}{>{$}c<{$}}`                      | none                                                                                                        |
| R58 | tex  | `$\text{a$`                                       | Inline `\text{a` (closed at the paragraph end)                                                              |
| R59 | tex  | `\newcommand{\be}{\begin{equation}}↵$x$`          | Inline `x`                                                                                                  |

### 7.6 Re-extraction after an edit (L6)

While it reads a Markdown document, the extraction records a **mark** at a line
start after a blank line, where no fence is open and no formula of the segment
before it reaches across the line or could be paired anew by what follows. No
such mark is recorded in a segment after an unfinished `$$` or `\[`, or after a
display closer that counts only because it is inside braces.

After an edit, the walk starts at the last mark before it, or after the front
matter if there is none. It can stop at an old mark after the edit where the
new text is clean too, at the same quote depth. Inside one segment it tries
such a mark again only once the segment's text has doubled since the last try,
so it may pass some marks before it stops. The new regions and marks
are spliced in and the later ones shifted. If the walked part gains or loses an
unfinished `$$` or `\[`, `check` is set again for the earlier formulas of the
same segment. The whole document is analysed when an edit touches the front
matter or changes where it ends, and when the settings change.

A test in `document.rs` compares regions, marks, line index and macros with a
full analysis after random edits in the three encodings;
`tests/incremental.rs` sends ranged changes through the server and compares
diagnostics and completion with a freshly opened document.

Known limits:

- While an unclosed `$$` or `\[`, or a display closer inside braces, stays in
  the document, edits after it (or after the last mark before it) are read on
  to the next clean mark, which may be the end of the document. Section 21 has
  the figures; some are over budget.
- A Markdown document without blank lines has no marks and is extracted whole.
- Several changes far apart in one `didChange` become one stretch, so
  everything between them is read again.
- A first line `---` with no closing line is not front matter, but each change
  scans the document for the closing line.
- A LaTeX document is analysed whole on every change. Harvest and extraction
  alone measured 4.4 ms at 100 KB and 43 ms at 1 MB, before the line index and
  JSON, so a LaTeX document of those sizes would exceed the change budgets of
  section 12, which are stated for Markdown only.

The second, third and fourth limits were not timed.

## 8. Completion

### 8.1 Request flow

1. Find the document; unknown or Off → `null`. Map the position to a byte
   (6.3). Look up the region (section 7); none → `null`.
2. Build `CompletionRequest::new(region_text, cursor - start)` with
   `.with_encoding(Utf8)`, `.with_mode(region.mode)`,
   `.with_trigger(…)` (L13) and
   `.with_max_candidates(settings.maxCandidates)`, with no request macros, and
   run it on the document's engine (7.4). The call runs under `catch_unwind`; a panic or `MacroError` answers `null` and is logged
   (without text).
3. Map each candidate (8.2). Drop, with a debug log, any item whose mapped
   range is not on one line or does not contain the position (F9); the engine
   guarantees both, so this catches extractor bugs.
4. Answer `{"isIncomplete": …, "items": […]}`. An empty list is
   `{"isIncomplete": false, "items": []}`.

The engine's separate `close` slot is never turned into an item: on an
invoked request the engine already lists the closer when it is useful (engine
row 7), and on automatic requests a closer popping up after every `{` is
noise (VS Code auto-closes braces anyway, F13).

### 8.2 Item mapping

| LSP field             | Value                                                                                                                 |
| --------------------- | --------------------------------------------------------------------------------------------------------------------- |
| `label`               | `candidate.label`                                                                                                     |
| `kind`                | 8.3                                                                                                                   |
| `detail`              | `candidate.detail` (the catalog category, such as `fractions`)                                                        |
| `filterText`          | `candidate.filter_text` (starts with `\` for commands, matching the range)                                            |
| `sortText`            | `format!("{i:04}")` in engine order; without it clients sort by label                                                 |
| `preselect`           | `true` on item 0 only, if `response.preselect` and the client has `preselectSupport`; otherwise absent                |
| `insertTextFormat`    | 2 (snippet) if the client has `snippetSupport` and the candidate has tab stops or its text has a newline; otherwise 1 |
| `textEdit.newText`    | snippet: `candidate.lsp_snippet(Utf8)`; plain: `edit.new_text`; then the continuation rule below                      |
| `textEdit.range`      | `edit.range` + `region.start`, converted to LSP positions                                                             |
| `insertTextMode`      | 1, only on items whose text has a newline and only if the client lists 1 in `insertTextModeSupport`                   |
| `isIncomplete` (list) | `response.is_incomplete`, or true if any item is a `Command`, `Snippet`, `Environment`, `Delimiter` or `Macro` (L12)  |

Absent optional fields are left out, never `null`.

**Line breaks, changed 2026-12-31.** The next paragraph is the design as first
written. In the code, a snippet now breaks lines with `\n` alone, whatever the
document uses: Neovim's `vim.snippet` splits only on `\n`, so a `\r` stayed in
the buffer of a CRLF file (VS Code and Helix write the document's line ending
for a snippet: read in their source, **Assumed** until tried). Plain text, sent
to a client without snippet support, takes the document's first line ending
(`\r\n`, `\r` or `\n`). The prefix rule is unchanged. Also, an item sent as plain
text never has kind Snippet (15): it gets Function (3), because Helix parses
every item of that kind as a snippet.

**Continuation.** Every `\n` in `newText` becomes the document's first line
ending (`\r\n` or `\n`) followed by a prefix taken from the cursor line, so a
display template typed inside `> $$` stays in the quote. The prefix is the
line's leading whitespace, **only if the client lists `asIs` (1)** in
`insertTextModeSupport`, then its quote markers. Other clients indent the
continuation lines themselves: Neovim's `vim.snippet.expand` prepends the
line's leading whitespace (and sends no `insertTextModeSupport`, F10), so
adding it in the server would double it. The prefix is only spaces, tabs and
`>`, so snippet escapes stay valid.

Multi-line items are sent as snippets because Neovim's built-in completion
inserts only the first line of a plain item.

**Range end.** The range may extend past the cursor (mid-word completion, an
auto-closed `}`). Neovim's built-in completion reads only `range.start` and
never removes text after the cursor (15.2). The server does not work around
this: `additionalTextEdits` may not overlap the main edit.

### 8.3 Kinds

| `CandidateKind`       | `CompletionItemKind` | If the client's `valueSet` lacks it, or there is no `valueSet` and the kind is above 18 |
| --------------------- | -------------------- | --------------------------------------------------------------------------------------- |
| `Command`             | Function (3)         |                                                                                         |
| `Snippet`, `Wrap`     | Snippet (15)         |                                                                                         |
| `Environment`         | Module (9)           |                                                                                         |
| `Delimiter`, `Script` | Operator (24)        | Keyword (14)                                                                            |
| `Closer`              | Keyword (14)         |                                                                                         |
| `Macro`               | Variable (6)         |                                                                                         |
| `Formula`             | Value (12)           |                                                                                         |
| a future variant      | Text (1)             |                                                                                         |

A drift test reads the variants of `pub enum CandidateKind` from
`engine/types.rs` and requires a mapping row for each.

### 8.4 Trigger kind (L13)

| LSP `context`                        | Character before the cursor  | Engine trigger |
| ------------------------------------ | ---------------------------- | -------------- |
| `triggerKind: 1` (Invoked)           | not an ASCII letter or digit | `Invoked`      |
| `triggerKind: 1`                     | an ASCII letter or digit     | `Automatic`    |
| `triggerKind: 2` (trigger character) | any                          | `Automatic`    |
| `triggerKind: 3` (incomplete list)   | any                          | `Automatic`    |
| `context` missing                    | any                          | `Automatic`    |

The LSP request carries no selection, so the engine's wrap candidates are
unreachable (the old prototype had the same limit, F21).

## 9. Diagnostics

### 9.1 When

| Event                                    | Effect                                                                                                                               |
| ---------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------ |
| `didOpen`                                | publish at once                                                                                                                      |
| `didChange`                              | the document's deadline becomes now + `diagnostics.delay` (trailing debounce); with a delay of 0, publish at the end of the dispatch |
| settings change                          | rebuild the engine, clear all caches, publish every document at once                                                                 |
| `didClose`                               | publish `[]` without a version                                                                                                       |
| kind Off, or `diagnostics.enable: false` | publish `[]` once                                                                                                                    |

The loop (single thread, no extra timers):

```rust
loop {
    let next = match self.next_deadline() {                // earliest dirty document
        Some(at) => conn.receiver.recv_deadline(at),
        None => conn.receiver.recv().map_err(|_| RecvTimeoutError::Disconnected),
    };
    match next {
        Ok(msg) => self.dispatch_guarded(msg),              // catch_unwind
        Err(RecvTimeoutError::Timeout) => self.publish_due(Instant::now()),
        Err(RecvTimeoutError::Disconnected) => break Exit::Eof,
    }
    if let Some(exit) = self.exit { break exit; }
}
```

A waiting message is handled before due diagnostics: `recv_deadline` with a
past deadline still returns a waiting message. So a deadline of "now" would not
fire while messages are queued; `delay: 0` therefore publishes inside the
`didChange` dispatch, and a publish follows each change.

### 9.2 Pass and mapping

- Only closed regions with `check = true` count. For each, look up a
  per-document cache keyed by (mode, text); on a miss run
  `engine.check(CheckRequest::new(text).with_mode(mode).with_encoding(Utf8))`
  on the document's engine (7.4) under `catch_unwind`. A panic caches "no result" and
  logs the formula's length once. The new cache holds only what this pass
  used.
- **First diagnostic per formula only** (F16).
- **Range**: `opener` if set (the `{`, `\left` or `\begin{aligned}` the user
  has to close), otherwise `span`; trailing ASCII whitespace is trimmed from a
  non-empty range (F16: a control word's span swallows the newline after it),
  then `+ region.start` and conversion to LSP positions. An empty range stays
  empty.
- `relatedInformation` for `unclosed`, if the client supports it:
  `[{"location": {"uri", "range": <formula end, empty>}, "message": "the formula ends here"}]`.
- `severity`: Error (1); in LaTeX documents `unknownCommand` and
  `unknownEnvironment` are Warning (2), since LaTeX packages define what KaTeX
  lacks.
- `source`: `"katex"`. `code`: the camelCase `ErrorKind` serde name, the same
  strings as the WASM and Tauri adapters.
- `message`: from `messages.rs`, an English table with the token text cut
  from the region, such as "Unknown command `\fo`" or "`{` is not closed
  before the formula ends". A `_ =>` arm covers future variants; a drift test
  reads `pub enum ErrorKind` from `grammar/types.rs`, as M6's `drift.test.ts`
  does, and requires a specific message for each of the 32 variants.
- The notification always carries the document `version`; clients without
  `versionSupport` ignore it. A pass reads the current text, so the server
  never publishes for an outdated version.

## 10. Example requests and responses

All documents are single-line unless they show `↵`; `‸` marks the request
position; positions are `line:character`. "Snippet client" has
`snippetSupport` and `preselectSupport`. These rows become session tests
(section 13.2); the expected values come from the release CLI (section 19).

### 10.1 Completion

| #   | Document (kind, encoding)                                             | Request                                  | Expected response                                                                                                           |
| --- | --------------------------------------------------------------------- | ---------------------------------------- | --------------------------------------------------------------------------------------------------------------------------- |
| C1  | md, utf-16: `Euler: $e^{i\pi}\al‸$`                                   | 0:19, trigger `\`                        | items `\alpha` (kind 3, preselect), `\alef`, `\aleph`, …; range 0:16-0:19; format 1; `isIncomplete: true` (full JSON below) |
| C2  | md, utf-16: `𝑥+$\fr‸$`                                                | 0:7, kind 2                              | item 0 `\frac`, kind 15, preselect, format 2, `newText` `\\frac{$1\}{$2\}` (as text), range 0:4-0:7                         |
| C3  | same text, utf-8                                                      | 0:9                                      | same item, range 0:6-0:9                                                                                                    |
| C4  | same text, utf-32                                                     | 0:6                                      | same item, range 0:3-0:6                                                                                                    |
| C5  | C2 without `snippetSupport`                                           | 0:7                                      | `\frac` with format 1, `newText` `\frac{}{}`                                                                                |
| C6  | md, utf-16: `$x^‸$`                                                   | 0:3, trigger `^`                         | one item `{}`, kind 24, no preselect, format 2, `newText` `{$1\}`, range 0:3-0:3, `isIncomplete: false`                     |
| C7  | tex, utf-16: `$\begin{‸}$` (`}` auto-closed)                          | 0:8, trigger `{`                         | item 0 `aligned`, kind 9, `newText` `aligned\} $1 \\end{aligned\}`, range 0:8-0:9 (covers the `}`), `isIncomplete: true`    |
| C8  | md, utf-16: `> $$↵> \begin{al‸↵> $$`, client lists `insertTextMode` 1 | 1:11                                     | item 0 `aligned`, range 1:9-1:11, `newText` `aligned\}↵>   $1↵> \\end{aligned\}` (`↵` = `\n`), `insertTextMode: 1`          |
| C9  | tex, utf-16: `$\frac{a‸$`, VS Code quick suggestion                   | 0:8, kind 1 (after a letter → Automatic) | `{"isIncomplete": false, "items": []}`                                                                                      |
| C10 | tex, utf-16: `$\frac{a ‸$`, Ctrl+Space                                | 0:9, kind 1 (after a space → Invoked)    | one item `}{}`, kind 14, format 2, `newText` `\}{$1\}`, range 0:9-0:9                                                       |
| C11 | md: `Hello \al‸`                                                      | 0:9                                      | `null` (outside math)                                                                                                       |
| C12 | md: `` `$\al‸$` ``                                                    | 0:5                                      | `null` (code span)                                                                                                          |
| C13 | tex: `% $\al‸$`                                                       | 0:6                                      | `null` (comment)                                                                                                            |
| C14 | md, utf-16: `$\al‸pha$`                                               | 0:4                                      | item 0 `\alpha`, no preselect, range 0:1-0:7 (the whole word)                                                               |
| C15 | md, utf-16, CRLF: `a↵$$↵\sq‸↵$$`                                      | 2:3                                      | item 0 `\sqrt`, kind 15, preselect, `newText` `\\sqrt{$1\}`, range 2:0-2:3                                                  |
| C16 | md, utf-8 (Neovim): `é $\al‸$`                                        | 0:7                                      | item 0 `\alpha`, range 0:4-0:7 (utf-16 would be 0:3-0:6)                                                                    |
| C17 | tex: `\newcommand{\RR}{\mathbb{R}}↵$\RR‸$`                            | 1:4                                      | item 0 `\RR`, kind 6, range 1:1-1:4                                                                                         |
| C18 | md: `Let $\fr‸` (no closer)                                           | 0:8                                      | item 0 `\frac` (open region)                                                                                                |
| C19 | md, utf-16: `$\left(x\ri‸$`                                           | 0:11                                     | item 0 `\right)`, kind 14, preselect, range 0:8-0:11                                                                        |
| C20 | unknown URI, or before `didOpen`                                      | any                                      | `null`                                                                                                                      |

C1 in full (`maxCandidates` 3 to keep it short; the default 20 returns 8
items):

```json
{
  "jsonrpc": "2.0",
  "id": 7,
  "result": {
    "isIncomplete": true,
    "items": [
      {
        "label": "\\alpha",
        "kind": 3,
        "detail": "symbols",
        "filterText": "\\alpha",
        "sortText": "0000",
        "preselect": true,
        "insertTextFormat": 1,
        "textEdit": {
          "range": {
            "start": { "line": 0, "character": 16 },
            "end": { "line": 0, "character": 19 }
          },
          "newText": "\\alpha"
        }
      },
      {
        "label": "\\alef",
        "kind": 3,
        "detail": "macros",
        "filterText": "\\alef",
        "sortText": "0001",
        "insertTextFormat": 1,
        "textEdit": {
          "range": {
            "start": { "line": 0, "character": 16 },
            "end": { "line": 0, "character": 19 }
          },
          "newText": "\\alef"
        }
      },
      {
        "label": "\\aleph",
        "kind": 3,
        "detail": "symbols",
        "filterText": "\\aleph",
        "sortText": "0002",
        "insertTextFormat": 1,
        "textEdit": {
          "range": {
            "start": { "line": 0, "character": 16 },
            "end": { "line": 0, "character": 19 }
          },
          "newText": "\\aleph"
        }
      }
    ]
  }
}
```

C2's item in JSON (the snippet text is `\\frac{$1\}{$2\}`, so JSON doubles
each backslash):

```json
{
  "label": "\\frac",
  "kind": 15,
  "detail": "fractions",
  "filterText": "\\frac",
  "sortText": "0000",
  "preselect": true,
  "insertTextFormat": 2,
  "textEdit": {
    "range": {
      "start": { "line": 0, "character": 4 },
      "end": { "line": 0, "character": 7 }
    },
    "newText": "\\\\frac{$1\\}{$2\\}"
  }
}
```

### 10.2 Diagnostics

| #   | Document                                                   | Expected `diagnostics`                                                                                           |
| --- | ---------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------- |
| D1  | md: `$\frac{a}{b$`                                         | one: `unclosed`, Error, range 0:9-0:10 (the `{`), related "the formula ends here" at 0:11-0:11 (full JSON below) |
| D2  | md: `$\fr$`                                                | `unknownCommand`, Error, 0:1-0:4, "Unknown command `\fr`"                                                        |
| D3  | tex: `$\foo$`                                              | `unknownCommand`, **Warning**, 0:1-0:5                                                                           |
| D4  | md: `$a & b$`                                              | `ampersandOutsideAlignment`, 0:3-0:4                                                                             |
| D5  | md: `$\begin{align}x\end{align}$`                          | `displayOnly`, 0:1-0:14                                                                                          |
| D6  | md: `$$\begin{align}x\end{align}$$`                        | `[]`                                                                                                             |
| D7  | md: `$x^2^3$`                                              | `doubleSuperscript`, 0:4-0:5                                                                                     |
| D8  | md: `$\foo \baz$`                                          | one only: `unknownCommand` 0:1-0:5 (trailing space trimmed; the second error is not sent)                        |
| D9  | md: `> $$↵> a = \fo↵> $$`                                  | `unknownCommand` 1:6-1:9 (masking keeps the column; the newline the span swallowed is trimmed)                   |
| D10 | md: `Let $\frac{a` (no closer)                             | `[]` (open regions are not checked)                                                                              |
| D11 | md: `$\RR$` with setting `macros: {"\\RR": "\\mathbb{R}"}` | `[]`                                                                                                             |
| D12 | tex: `\begin{equation}↵a = b \label{eq:1}↵\end{equation}`  | `[]` (shim)                                                                                                      |
| D13 | tex: `\begin{flalign}a&b\end{flalign}`                     | `[]` (`check = false`)                                                                                           |
| D14 | any, after `didClose`                                      | `{"uri": …, "diagnostics": []}` with no `version`                                                                |
| D15 | md, three `didChange` within the delay                     | the last publish carries the last version (the number of publishes is not asserted)                              |
| D16 | tex: `$\frac{a}{b$ and $\alpha$`                           | one: `unclosed`, 0:9-0:10                                                                                        |
| D17 | tex: `\begin{equation}\frac{a}{b\end{equation}`            | `unmatchedCloser`, Error, 0:26-0:30 (the first of three engine diagnostics)                                      |
| D18 | md: `$$ new↵↵Text #1 & so.↵↵$$↵b↵$$` (an inserted `$$`)    | `[]` (`check = false`, 7.1)                                                                                      |

D1 as sent:

```json
{
  "jsonrpc": "2.0",
  "method": "textDocument/publishDiagnostics",
  "params": {
    "uri": "file:///c%3A/notes/a.md",
    "version": 3,
    "diagnostics": [
      {
        "range": {
          "start": { "line": 0, "character": 9 },
          "end": { "line": 0, "character": 10 }
        },
        "severity": 1,
        "code": "unclosed",
        "source": "katex",
        "message": "`{` is not closed before the formula ends",
        "relatedInformation": [
          {
            "location": {
              "uri": "file:///c%3A/notes/a.md",
              "range": {
                "start": { "line": 0, "character": 11 },
                "end": { "line": 0, "character": 11 }
              }
            },
            "message": "the formula ends here"
          }
        ]
      }
    ]
  }
}
```

## 11. Configuration

One object. `initializationOptions` is this object; a
`workspace/didChangeConfiguration` push applies `params.settings.katex` when
it is an object and is otherwise ignored.

```jsonc
{
  "strictness": "default", // "default" | "error" (katex_complete::Strictness names)
  "definitions": "allow", // "allow" | "refuse"
  "macros": { "\\RR": "\\mathbb{R}" }, // KaTeX's own `macros` shape
  "maxCandidates": 20, // 1..=50 (the host cap)
  "diagnostics": { "enable": true, "delay": 300 }, // delay in ms, 0..=5000
  "markdown": { "mathFences": ["math"], "brackets": true },
  "latex": { "harvestMacros": true },
  "logLevel": "warn", // "error" | "warn" | "info" | "debug"
}
```

- Layering: defaults ← `initializationOptions` ← the latest push. A push
  replaces the previous push as a whole. An unchanged result rebuilds nothing.
- Each field is read on its own: a missing field takes its default; a wrong
  type or an out-of-range value takes its default and adds one line to a
  single `window/showMessage` warning; an unknown key is logged at info level.
  `initialize` never fails because of settings.
- Engine build: `Engine::new(config)`; on `MacroError` the named macro is
  dropped and the build retried (at most once per macro); dropped names go
  into the same warning.
- A test checks that the keys in `rust/crates/katex-lsp/README.md` equal the
  keys the parser knows (`tests/readme_keys.rs`, T14).

## 12. Robustness, logging and budgets

- **Panics** (L15): `catch_unwind(AssertUnwindSafe(..))` around each
  dispatched message and each engine call. The release profile unwinds (only
  `[profile.wasm]` aborts); a test asserts a guarded panic is caught.
- **Stack**: the loop runs on a thread with 8 MiB of stack (the Windows main
  thread has 1 MiB). `tests/limits.rs` drives the built binary: 250 nested `{`
  are checked and completed; regions of nearly 64 KiB of `{`, `\frac{`,
  `\sqrt{`, `x^{`, `\left(`, `\begin{matrix}` or `\text{$`, in `.tex` and
  `.md`, report "The formula is nested too deeply"; a harvested macro with a
  250-deep body reports the same, and one with a 64 KiB body is dropped (the
  engine accepts at most 512 body tokens). No case overflowed the stack. The
  tests do not measure how much stack is left, and were run on Windows in a
  debug build.
- **Logging** (L16): `window/logMessage` after `initialize` is answered, stderr
  before and for fatal errors; level from `logLevel`. Never document or
  formula text, never lsp-server's error strings. The panic hook prints
  file:line, and the message only if it is a `&'static str` or
  `KATEX_LSP_DEBUG_PANICS=1` is set.
- **Budgets** (an ignored test prints them; not gating): `didChange` plus
  `completion` handled in under 3 ms at p99 for a 100 KB Markdown document
  and under 20 ms at 1 MB; a diagnostics pass after one edit with a warm
  cache under 5 ms at 100 KB; a cold pass over a LaTeX document with 200
  `\newcommand`s and 400 formulas under 50 ms. Section 21 has the figures: all
  are met except where an unclosed `$$` keeps edits slow (7.6).
- **Memory per open document**: what 100 open documents, each checked and
  completed once, add to the server's private bytes, divided by 100 (debug
  build, Windows; `tests/limits.rs`, ignored). Release runs were within about
  1 KiB. Larger documents and long editing sessions were not measured.

| Document                     | Text   | KiB per document |
| ---------------------------- | ------ | ---------------- |
| Markdown (the shared engine) | 2019 B | 7.1              |
| LaTeX, no macros of its own  | 29 B   | 9.2              |
| LaTeX, 10 macros             | 419 B  | 24.3             |
| LaTeX, 50 macros             | 2019 B | 80.2             |

- **A huge macro body** is costly to harvest although it is then dropped: for a
  2 MiB `.tex` document with a body 1 MiB deep, `didOpen` to diagnostics took
  1.67 s in release (**Assumed** a binary of the current source) and 13.9 s in
  debug, with no overflow. A 1 MiB unclosed body took 0.04 s and 0.3 s. The
  cost of a later change to such a document was not measured.

## 13. Tests

### 13.1 Unit tests (in their modules)

- `position.rs`: CR, LF, CRLF and mixed line ends; line and character past
  the end; a utf-16 position inside a surrogate pair; a utf-8 position inside
  a character; a seeded round-trip property over every boundary for the three
  encodings; the ranged-change applier against a reference `String` edit.
- `capabilities.rs`: the negotiation table of 5.2; capability reading with
  wrong types.
- `regions`: the 50 rows of 7.5 from `tests/fixtures/regions.json`, plus the
  non-canary Markdown fixtures of `rust/oracle/notes-selftest.mjs` rewritten
  as Rust cases (same formula list); invariants for every region (sorted,
  disjoint, character boundaries, masked bytes belong to a line's quote prefix
  (space, tab, `>` or a list marker), text length equals `end - start`);
  linear time (`#[ignore]`, run in release by T4 and T5, not on shared CI
  runners): 1 MB of `$a `, of `$a{`, of `` `a ``, of `{` and of `$` without
  closers, where doubling the input takes at most 2.5 times as long.
- `config.rs`: each field valid, invalid (default plus one warning) and
  missing; unknown keys; layering; macro isolation drops only the bad name.
- `macros.rs`: each harvest form; a bad harvested macro is dropped and
  requests still work.
- `completion.rs`, `diagnostics.rs`, `messages.rs`: the mapping tables,
  kind fallbacks, the trigger table, the continuation rule, whitespace
  trimming; drift tests for `CandidateKind` and `ErrorKind`.

### 13.2 Session tests (`tests/session.rs`, in process)

`Connection::memory()` with `katex_lsp::run` on a thread and
`diagnostics.delay` 0, so results do not depend on timing. All messages can
be queued before the loop starts. Shared helpers are in `tests/common/mod.rs`.
Covered: every row of section 10; open,
change, close, reopen; a version that does not increase; a ranged change;
with `delay` 200, after a burst of three changes the last
publish carries the last version (no exact count: it depends on real time); a settings push re-checks everything; a cache hit skips the
engine (a counter behind `#[cfg(test)]`); a panic injected through a
test-only method answers -32603 and the next request works.

### 13.3 End-to-end over stdio (`tests/stdio.rs`)

The real binary from `env!("CARGO_BIN_EXE_katex-lsp")`, with piped stdio and
`lsp_server::Message::read` / `write` for framing. A reader thread feeds a
channel read with a 10 s timeout, so a hung server fails the test instead of
hanging CI.

| Scenario                                                                              | Expected                                                                           |
| ------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------- |
| `initialize` (VS Code capabilities) → `initialized` → `shutdown` → `exit`             | result equals `tests/golden/initialize-utf16.json`; exit code 0                    |
| same with Neovim capabilities                                                         | `initialize-utf8.json`; exit 0                                                     |
| `exit` without `shutdown`                                                             | exit code 1                                                                        |
| stdin closed after `initialize`                                                       | exit code 1                                                                        |
| a request before `initialize`                                                         | -32002                                                                             |
| a request after `shutdown`                                                            | -32600                                                                             |
| `textDocument/hover` and `$/foo` requests                                             | -32601                                                                             |
| `completion` with params missing `position`                                           | -32602 naming the field; a wrong-typed value is not echoed                         |
| a malformed body containing the canary `KATEX-CANARY-7f3a`                            | exit code 1; the canary appears nowhere on stderr                                  |
| `didOpen` with the canary inside a formula and `logLevel: debug`, then a full session | the canary appears in no `window/logMessage` and nowhere on stderr                 |
| C1, C2, C7, D1 through the binary                                                     | equal to `tests/golden/completion-*.json` and `publish-*.json`                     |
| a malformed body while a 256 KiB answer is being written                              | the whole answer arrives; exit code 1                                              |
| whole session                                                                         | stdout holds only framed messages (every byte is accounted for by `Message::read`) |

Golden files are compared as parsed JSON and rewritten with `UPDATE_GOLDEN=1`
(the repository's K11 pattern).

### 13.4 Robustness (`tests/fuzz.rs`) and latency (`tests/latency.rs`)

- Fuzz (seeded xorshift, runs in `cargo test`, bounded by a fixed iteration
  count, not by time): random message
  sequences over random documents with astral characters, CR, `$`, braces,
  fences and quotes; random and out-of-range positions; interleaved close and
  reopen. Exactly one response per request, no panic, every range inside the
  document, every completion range on one line and containing the position.
- Latency: `#[ignore]`, prints p50 and p99 against section 12, with ranged
  changes at the end, in the middle and on the first line, whole texts, and an
  unclosed `$$` typed in the middle.
- Incremental sync (`tests/incremental.rs`): see 7.6.
- Resource limits (`tests/limits.rs`): deep nesting through the binary, and an
  ignored memory measurement, Windows only (section 12).

### 13.5 Headless Neovim (`rust/crates/katex-lsp/tests/nvim/smoke.lua`)

Run as `nvim --clean --headless -l smoke.lua` with `KATEX_LSP` set to the
binary. `-l` exits non-zero on a Lua error (report). The script:

1. starts the client with `vim.lsp.start` on `tests/nvim/smoke.md` and waits
   up to 5 s for it to attach; asserts the negotiated encoding is utf-8;
2. requests completion with `vim.lsp.buf_request_sync` after `$\fr` and
   asserts the first label is `\frac` with `insertTextFormat == 2`;
3. waits for one `unclosed` diagnostic with source `katex` on a line holding
   `$\frac{a}{b$`, then fixes the line and waits for zero;
4. exits 0, or 1 with a message on any failure.

The exact API calls are **Assumed** and settled while writing the script.
The script reads responses, so it cannot see how Neovim applies an edit; the
range-end limit of 15.2 is checked by hand.

Since 2026-12-30 the script has a further step that does see it: a second, embedded Neovim accepts items
with `<C-y>` and compares the buffer and the cursor (tab stops, a completion in
the middle of a word, where Neovim keeps the tail, and a multi-line snippet on
an indented line with `fileformat=unix` and `dos`; the `dos` buffer assertion
was changed on 2026-12-31 with the line-break fix).

## 14. CI

`.github/workflows/katex-rust.yml`:

- The existing `verify` and `msrv` jobs build and test the new member with no
  new steps: fmt, clippy `-D warnings`, `cargo test --workspace` (unit,
  session, stdio and fuzz tests) on stable, and `cargo test --workspace
--locked` on 1.85.
- New job `lsp-editors` (ubuntu-latest, `timeout-minutes: 10`): checkout,
  stable toolchain, rust-cache, `cargo build --release -p katex-complete-lsp`, download
  the Neovim v0.13.0 `nvim-linux-x86_64.tar.gz` and check its SHA-256 (pinned
  in the workflow), run the smoke test; then Node 24, `npm ci` and
  `npx tsc -p jsconfig.json --noEmit` in `editors/vscode`.
- Path filters add `projects/katex_autocomplete/editors/**`. The filters are
  per workflow, so an editor-only change also runs `verify` and `msrv`;
  accepted.

The VS Code extension gets no test in CI for M7 (it has a local one, 15.1):
`@vscode/test-electron` needs Node 24.5 or later, a display server on Linux (**Assumed** `xvfb-run`)
and a VS Code download per cache miss, and it cannot test what only a human
sees (popup order, Enter and Tab). The stdio goldens cover the protocol and
Neovim covers a real client.

## 15. Trying it in editors

### 15.1 VS Code (dev extension, never published)

`editors/vscode/`:

```text
package.json       name "katex-lsp-dev", private, publisher "local", engines.vscode "^1.91.0",
                   main "./extension.js",
                   activationEvents ["onLanguage:markdown", "onLanguage:latex", "onLanguage:tex"],
                   contributes.configuration: katex.server.path (string), katex.trace.server
                   (off | messages | verbose) and the server settings of section 11 under katex.*,
                   dependencies: vscode-languageclient 12.0.0 (exact);
                   devDependencies: @types/vscode 1.91.0, @vscode/test-electron 4.0.0
                   (MIT, Node 24.5 or later) (both exact), typescript (the repository's pin)
package-lock.json  own lockfile; `npm ci` here
extension.js       CommonJS with // @ts-check, about 80 lines, no bundler
jsconfig.json      checkJs, for `tsc -p jsconfig.json --noEmit`
test/run.js, test/suite.js  local smoke test (below)
.vscode/launch.json  "Run katex-lsp": extensionHost with
                   --extensionDevelopmentPath=${workspaceFolder} and ../sample
README.md          how to run, the checklist of 15.4, known limits
editors/sample/    sample.md, sample.tex (synthetic; never notes)
```

`extension.js`:

1. Server path, first hit wins: setting `katex.server.path`; environment
   `KATEX_LSP_PATH`; `../../rust/target/release/katex-lsp(.exe)`, then
   `…/debug/…` relative to the extension; `katex-lsp` on `PATH`. None → an
   error message with the `cargo build --release -p katex-complete-lsp` line.
2. `serverOptions = { command }` with no `transport`, so no `--stdio` is
   appended (report; the server accepts it anyway).
3. `documentSelector`: languages `markdown`, `latex`, `tex`, any scheme.
4. `initializationOptions`: the `katex.*` settings as the object of section
   11, with VS Code's `markdown.math.macros` merged under `macros` (setting
   wins), so squiggles agree with the preview's macros.
5. A change to `katex.*` or `markdown.math.macros` calls `client.restart()`.
6. Server stderr goes to the extension's output channel.

Run, from PowerShell (Git Bash's `link.exe` shadows MSVC):

```powershell
cd rust; cargo build --release -p katex-complete-lsp; cd ..
cd editors\vscode; npm ci; cd ..\..
& "$env:LOCALAPPDATA\Programs\Microsoft VS Code\bin\code.cmd" `
  --disable-extensions `
  --extensionDevelopmentPath="$PWD\editors\vscode" "$PWD\editors\sample"
```

**Local smoke test** (`npm test` in `editors/vscode`, not run in CI).
`runTests` from `@vscode/test-electron` with `vscodeExecutablePath` set to the
installed `%LOCALAPPDATA%\Programs\Microsoft VS Code\Code.exe` (no download),
scratch `--user-data-dir` and `--extensions-dir`, `--disable-extensions`, and
a temporary workspace with synthetic files. It asserts:

- `vscode.executeCompletionItemProvider` after `$\fr` returns `\frac` with
  `sortText` `0000`;
- `vscode.languages.getDiagnostics` shows `unclosed` for `$\frac{a}{b$`;
- a `katex.macros` entry and a `markdown.math.macros` entry in the workspace
  settings are not flagged;
- removing the macro in the test flags it again, which shows the restart on
  change.

T12 ran this against the installed VS Code on this machine (section 21).

Known limits, written in the README:

- Markdown has quick suggestions off by default, so the list opens on
  trigger characters or Ctrl+Space only.
- VS Code selects the first item even without `preselect` (**Assumed**
  `editor.suggestSelection: first`), so Enter after a fully typed `\int`
  accepts `\int_{}^{}`. LSP cannot say "Enter must not accept"; users who
  mind set `editor.acceptSuggestionOnEnter: "off"` (Tab still accepts).
- VS Code's preview renders with its own older KaTeX (report: 0.16.x), so a
  command new in 0.17-0.19 passes the check but may fail in the preview.

### 15.2 Neovim (0.11 or later; CI uses 0.13)

`editors/nvim/lsp/katex_lsp.lua` (put `editors/nvim` on the runtimepath, or
copy the file to `~/.config/nvim/lsp/`):

```lua
return {
  cmd = { 'katex-lsp' },   -- or the absolute path to rust/target/release/katex-lsp(.exe)
  filetypes = { 'markdown', 'tex', 'plaintex' },
  root_markers = { '.git' },
  init_options = { macros = { ['\\RR'] = '\\mathbb{R}' } },
}
```

`editors/nvim/example-init.lua`:

```lua
vim.opt.rtp:append(vim.fn.fnamemodify(debug.getinfo(1, 'S').source:sub(2), ':p:h'))
vim.opt.completeopt = { 'menuone', 'noselect', 'popup' }  -- Enter stays a newline; <C-y> accepts
vim.lsp.enable('katex_lsp')
vim.api.nvim_create_autocmd('LspAttach', {
  callback = function(args)
    local client = vim.lsp.get_client_by_id(args.data.client_id)
    if client and client.name == 'katex_lsp' then
      vim.lsp.completion.enable(true, client.id, args.buf, { autotrigger = true })
    end
  end,
})
```

Try it: `nvim --clean -u editors/nvim/example-init.lua editors/sample/sample.md`.
`noselect` matches the engine's intent exactly: nothing is selected unless
the user moves into the list, so accepting is `<C-n>` then `<C-y>`. `vim.lsp.config`, `vim.lsp.enable` and
`vim.lsp.completion` exist from 0.11 (report). Neovim is not installed on the
dev machine; the smoke test used a zip in scratch (open question 2).

Known limits of Neovim's built-in completion, written in `editors/README.md`:

- It ignores the end of the edit range (read in `runtime/lua/vim/lsp/completion.lua`,
  master). Completing mid-word keeps the tail (`$\al‸pha$` becomes
  `\alphapha`), and with an autopair plugin an auto-closed `}` stays after an
  inserted `\end{…}`. A completion plugin that honours ranges (nvim-cmp,
  blink.cmp) is recommended (**Assumed** to work; untested).
- With `fileformat=unix` a lone `\r` is not a line end in Neovim but is one for
  the server (F8), so positions after it are off by a line.

### 15.3 Helix and Zed

`editors/helix/languages.toml` (copy to `%AppData%\helix\` or a project
`.helix/`):

```toml
[language-server.katex-lsp]
command = "katex-lsp"
config = { maxCandidates = 20 }          # sent as initializationOptions

[[language]]
name = "markdown"
language-servers = ["marksman", "katex-lsp"]

[[language]]
name = "latex"
language-servers = ["texlab", "katex-lsp"]
```

Marked untested unless the owner tries it. Helix lacks `relatedInformation`
(F12), so it exercises that fallback. Zed registers new servers only through
an extension (report). None is written: it is an owner decision on editor
distribution, and `editors/README.md` says so.

### 15.4 Hand trial (part of done)

An **owner step**: it needs a person at the keyboard. Recorded in this file's
results section, for VS Code and Neovim on Windows:

1. `$\` opens the list; typing `fr` narrows it; `\frac` is first; Tab
   inserts `\frac{}{}` with the caret in the first brace; Tab moves to the
   second.
2. `\s` lists `\sqrt`, `\sum`, `\sin` in the engine's order (sortText
   survives the client's sort).
3. In `$$`, `\begin{` lists `aligned` first; accepting gives an indented
   three-line block, also inside a `>` quote and a list item.
4. `\left(x\ri` puts `\right)` first.
5. `x^` shows `{}`; typing `2` closes the list.
6. `$\frac{a}{b$` shows a squiggle on the `{`, and it clears when fixed.
7. `.tex`: `\newcommand{\RR}{\mathbb{R}}` then `$\RR$` is not flagged and
   `\RR` is offered; `\label{…}` in `equation` is not flagged.
8. A code span and a fenced block get no completion; a ` ```math ` block
   does.
9. An astral character (`𝑥`) before the cursor, a CRLF file, undo after
   accepting a snippet.
10. A settings change (VS Code: `katex.maxCandidates`) takes effect.
11. Neovim: items 1, 3 and 6 with `<C-n>` and `<C-y>`; Enter on an open list
    inserts a newline; an indented `\begin{al` block is indented once.
12. Mid-word completion (`\al‸pha`) and `\begin{‸}` with an auto-closed `}`:
    clean in VS Code; in Neovim record the known limit of 15.2.
13. In notes that already hold math, type a new `$\fr` before an existing
    formula (the list opens) and a new `$$` above one (no flood of squiggles).

## 16. Out of scope

- Publishing, final names, a marketplace extension, an nvim-lspconfig entry
  (D7).
- Hover, code actions (close-at-cursor, quick fixes), signature help,
  semantic tokens, formatting, document symbols.
- Incremental re-extraction of LaTeX documents (L6).
- Pull diagnostics, `workspace/configuration` pull, dynamic registration.
- Markdown dialects (CommonMark, VS Code preview, Lattice) and GitHub's
  ``$`…`$``; tables, HTML blocks, indented code and link destinations in
  Markdown.
- Diagnostics for unclosed regions (Markdown and LaTeX) and a "typing grace"
  that softens errors on the word being typed.
- LaTeX outside math, cross-file macros (`\input`, `.sty`), `\ensuremath`,
  synthetic wrappers for `flalign` and `eqnarray`.
- Zed; a headless VS Code test; notebooks as their own format.
- Memory (M8); Lattice (it uses the library, K1).

## 17. Risks and what is Assumed

- **lsp-server changes often** (F1: three breaking releases in 2026). Pinned
  by `Cargo.lock`; updates are deliberate. The server uses little of it.
- **A malformed body ends the connection** (F3); the client restarts the
  server. Neovim may not restart on its own (**Assumed**). An own framing
  layer that skips bad bodies is about 60 lines, later if needed.
- **Markdown rules differ from CommonMark and VS Code's preview** in edge
  cases (`foo$x$bar`, `$$` across blank lines, HTML comments, R6, R14, R33).
  They match the owner's corpus (F19); diagnostics may disagree with what
  VS Code's preview shows. Prices: after `$5`, a `\` typed later in the same
  line completes (R3's open region), up to the next `$` or the paragraph end;
  rare in prose.
- **Unfinished display openers** are detected by parity: two in one segment
  go unnoticed, and a stray mid-line `$$` in prose turns off display
  diagnostics for its segment.
- **Neovim's built-in completion** ignores the range end (15.2).
- **Request-free macros** mean one engine per LaTeX document; a document with
  50 harvested macros of its own costs about 80 KiB (section 12).
- **LaTeX diagnostics are KaTeX's view of LaTeX.** Package commands
  (physics, siunitx) still produce `unknownCommand`, at Warning severity.
- **VS Code's Enter behaviour** and sortText order for same-prefix items:
  **Assumed**; trial items 1 and 2 check them.
- **Neovim specifics**: whether Neovim inserts multi-line snippets as sent
  (**Assumed**; trial item 11), a Windows install (`winget`, **Assumed**
  package id `Neovim.Neovim`; the smoke test used the official zip).
- **Helix and Zed behaviour**: **Assumed**, untested.
- **Latency budgets** (section 12): measured by the ignored test on one
  laptop (section 21); an unclosed `$$` can exceed them.
- **8 MiB stack is enough** for the shapes of `tests/limits.rs` (section 12).
  The headroom is not measured; a stack overflow and out-of-memory cannot be
  caught.
- **Effort**: about 2.5-3 days of agent work as cut here. If it runs long,
  cut in this order: the macro harvest (T7, keep the shims), the continuation
  rule, `relatedInformation`, the Helix file.

## 18. Open questions for the owner

Decided 2026-12-29: Q1 keep `katex`. Q3 keep `["math"]`: Lattice today
renders inline `$...$` only (Pandoc's rule: no newline or backtick inside, no
digit after the closer), with display math and fences not built yet. Q4
document the limit. Q2's download was approved later: the official Neovim
0.13.0 Windows zip, SHA-256 checked, unpacked in scratch. Since then (noted
2026-12-30): the owner did the VS Code hand trial, and CI passed on GitHub at
`50322e8`. The Neovim hand trial is still open.

| #   | Question                                                                                                                                                                                                                          | Recommendation                                                         |
| --- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------- |
| Q1  | The settings section is named `katex` and its keys are those of section 11. They are user-facing, unlike crate names, and editors' config files will carry them.                                                                  | Keep `katex`; rename with the crates at M9 if the public name differs. |
| Q2  | Neovim is not installed here. May an agent download the official Windows zip into scratch to run the smoke test (a download, needs your approval), and will you do the hand trial (15.4) and the push that starts the GitHub run? | Approve the zip; trial and push are yours either way.                  |
| Q3  | Which fence info strings mark display LaTeX blocks in Lattice notes (if you want the server to treat them as math in other editors)?                                                                                              | Default `["math"]`; add Lattice's word if it differs.                  |
| Q4  | Neovim's built-in completion keeps the tail on mid-word completion (15.2). Accept it as a documented limit, or ship a `CompleteDone` autocmd that deletes up to the range end (**Assumed** to work)?                              | Document it for M7; the plugins that honour ranges already avoid it.   |

## 19. Judge's checks

Scratch: `m7-design/judge/` in the session scratchpad (target deleted).
Windows 11, Rust 1.85 and the existing release CLI at `92150a6`.

What was verified, and how:

- crates.io API: lsp-server 0.10.0 (2026-07-16; updated 2026-10-08; 0.8 and
  0.9 in June-July 2026; no `rust_version`); lsp-types 0.97.0 latest
  (2024-06-04); tower-lsp-server 0.23.0 declares 1.85 and 0.24.0-rc.1
  declares 1.87 (the regions report said 0.23.0 needs 1.87: wrong).
- Registry sources: lsp-server's dependencies, zero-capacity stdio channels,
  `memory()` with unbounded channels, `initialize_start` and
  `handle_shutdown` behaviour, the debug dump, `IdRepr`;
  tower-lsp-server's `buffer_unordered`; the declared MSRVs of tower-lsp,
  async-lsp and pulldown-cmark (1.71.1).
- Scratch builds on 1.85: a probe on `lsp-server = "=0.10.0"` checks (22
  crates in the normal tree); a probe on `lsp-types = "=0.97.0"` showed the
  URI rejections of F5.
- LSP 3.17 specification: the position-encoding sentences, the character
  clamp, the single-line completion range, `InsertTextMode` values, the
  diagnostics clearing rules. The lifecycle sentences (requests after
  `shutdown`, exit codes) were not re-read and come from the protocol report.
- Neovim master: `protocol.lua` capabilities and `uri.lua` encoding.
- npm registry: vscode-languageclient 12.0.0, MIT, `vscode ^1.91.0`.
- Installed VS Code 1.151.1: Markdown and LaTeX language configurations and
  language ids.
- Repository: `position.rs`, `engine/types.rs` (`lsp_snippet`,
  `CandidateKind`), `engine/mod.rs` (`is_incomplete`), `grammar/types.rs`
  (32 `ErrorKind` variants; the protocol report said 33), `MacroError`,
  `lexer.rs` (`\r` is whitespace), `notes.mjs`, the CI workflow.
- Release CLI: every completion and check result used in section 10
  (`\alpha`/`\alef`/`\aleph` at 8..11 with preselect; `\frac` as kind
  `snippet` with stops 6 and 8; `{}` with a stop at 1; `aligned` replacing
  7..8 over an auto-closed `}`; the display `aligned` template with a
  newline; `}{}` only on an invoked request; `\RR` as a macro; mid-word
  `\alpha` replacing 0..6; `unclosed` at 10..10 with opener 8..9; a control
  word's span swallowing `\n  `; `\label` and friends unknown and the
  `\vphantom{#1}` shim valid; `\text{#1}` refused for `_`).

Where the reports conflicted, the decision table says who won. The judge
found two flaws that changed the merge: the editors report's queue-drain
coalescing cannot work on lsp-server's zero-capacity stdio channel (F2), and
diagnostic spans of control words include trailing whitespace (F16), so
ranges are trimmed.

A later review and its fixes added these checks (same commit):

- Release probes: the request-macro and config-macro timings of F23; the engine
  results behind D17 and R58.
- Neovim master `completion.lua` (only `range.start` is read; only the first
  line of a plain item is inserted) and `snippet.lua` (base indentation).
- npm registry: `@vscode/test-electron` 4.0.0, MIT, Node 24.5 or later.

## 20. Tasks

Tasks in a wave own disjoint files. Cargo runs from PowerShell, one build at
a time in `rust/target`. "Gates" means fmt, clippy pedantic `-D warnings`,
`cargo test` on stable and `cargo +1.85 test --workspace --locked`. All
paths in the crate are under `rust/crates/katex-lsp/`.

**Owner steps**, which no agent task waits on except as stated: the hand trial
of 15.4, and pushing the branch and seeing CI green. M7 is marked done in the
plan only after both.

| Task                              | Owned files                                                                                                                                                                                                                                                                | Done when                                                                                                                                                                                                                                                                | Depends                |
| --------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ---------------------- |
| T1 Skeleton and shared types      | `Cargo.toml`, `src/main.rs`, `src/lib.rs`, `src/validate.rs` (written here), `src/regions/mod.rs` (types, `lookup`, and the test-only fixture loader and invariant checker), stubs of every other module with their signatures, `rust/Cargo.lock`                          | builds on 1.85 with `--locked`; the L15 deny list is crate-level `cfg_attr(not(test), deny(...))`; each dependency has a one-line reason; `--version`, `--help`, `--stdio` work and an unknown argument exits 2; gates green                                             | -                      |
| T2 Protocol and capabilities      | `src/protocol.rs`, `src/capabilities.rs`, `tests/golden/initialize-*.json`                                                                                                                                                                                                 | the negotiation table of 5.2 and capability reading tested; golden capability JSON for three encodings with `UPDATE_GOLDEN=1`; the F5 URIs pass through unchanged                                                                                                        | T1                     |
| T3 Positions                      | `src/position.rs`                                                                                                                                                                                                                                                          | the 13.1 position tests, the seeded round trip and the applier test pass                                                                                                                                                                                                 | T1                     |
| T4 Markdown regions               | `src/regions/markdown.rs`, Markdown rows of `tests/fixtures/regions.json`                                                                                                                                                                                                  | rows R1-R33 and R51-R54 and the `notes-selftest.mjs` cases pass; invariants and linear-time tests pass                                                                                                                                                                   | T1                     |
| T5 LaTeX regions                  | `src/regions/latex.rs`, LaTeX rows of `tests/fixtures/regions.json` (a second file, `regions-latex.json`, so T4 and T5 do not share one)                                                                                                                                   | rows R34-R50 and R55-R59 pass; invariants and linear-time tests pass                                                                                                                                                                                                     | T1                     |
| T6 Settings and logging           | `src/config.rs`, `src/log.rs`                                                                                                                                                                                                                                              | the 13.1 config tests pass; the engine build drops only bad macros; the known keys are a `#[doc(hidden)]` public constant; the logger never formats document text (a test with a canary)                                                                                 | T1                     |
| T7 LaTeX macros                   | `src/macros.rs`                                                                                                                                                                                                                                                            | shims and each harvest form tested; a bad harvested macro is dropped; the validation cache works                                                                                                                                                                         | T1                     |
| T8 Server loop and documents      | `src/server.rs`, `src/document.rs`, `tests/session.rs` (lifecycle and document parts), `tests/common/mod.rs`                                                                                                                                                               | the lifecycle table of 5.1 holds in session tests; open, change, close, reopen; a non-increasing version; a ranged change; the 16 MiB cap; kind detection; a LaTeX document gets its own engine, rebuilt only when its macro set changes; a guarded panic answers -32603 | T2, T3, T4, T5, T6, T7 |
| T9 Completion                     | `src/completion.rs`, completion rows of `tests/session.rs` in `tests/session_completion.rs`                                                                                                                                                                                | rows C1-C20 pass; the kind drift test; the trigger table; the continuation rule with and without `asIs`; the single-line guard                                                                                                                                           | T7, T8                 |
| T10 Diagnostics                   | `src/diagnostics.rs`, `src/messages.rs`, `tests/session_diagnostics.rs`                                                                                                                                                                                                    | rows D1-D18 pass; the `ErrorKind` drift test; debounce with `delay` 200; cache hit counter; whitespace trimming                                                                                                                                                          | T7, T8                 |
| T11 Stdio, fuzz and latency tests | `tests/stdio.rs`, `tests/fuzz.rs`, `tests/latency.rs`, `tests/golden/completion-*.json`, `tests/golden/publish-*.json`                                                                                                                                                     | every scenario of 13.3 passes against the binary, the canary checks included; fuzz passes; latency prints its figures                                                                                                                                                    | T9, T10                |
| T12 VS Code extension             | `editors/vscode/**`, `editors/sample/*`                                                                                                                                                                                                                                    | `npm ci` and `tsc -p jsconfig.json --noEmit` pass; the local smoke test of 15.1 passes (server start, settings and `markdown.math.macros`, restart on change)                                                                                                            | T9, T10                |
| T13 Neovim, Helix and CI          | `editors/nvim/**`, `editors/helix/languages.toml`, `editors/README.md`, `tests/nvim/smoke.lua`, `tests/nvim/smoke.md`, `.github/workflows/katex-rust.yml`                                                                                                                  | the `lsp-editors` job and path filters added; the smoke test passes locally with an owner-approved Neovim zip in scratch (Q2). Without approval the task is done with the script marked unrun, and the owner's CI run is its check                                       | T9, T10                |
| T14 Docs and trial                | this file (results section), `rust/crates/katex-lsp/README.md` (settings keys, editor snippets), `tests/readme_keys.rs`, `docs/rust-engine-plan.md` (M7 row; "tower-lsp" → "lsp-server"), `rust/README.md`, `packages/katex-lsp/package.json` and its README (legacy note) | the README keys test passes; the 15.4 checklist is in the file for the owner to fill; the plan says M7 code is done and the trial is pending (done only after the owner steps)                                                                                           | T11, T12, T13          |

Waves: (1) T1; (2) T2, T3, T4, T5, T6, T7; (3) T8; (4) T9, T10; (5) T11,
T12, T13; (6) T14. The owner can try completion in VS Code after wave 5's T12,
about two days in. Estimated total 2.5-3 days (**Assumed**).

## 21. Results

Measured 2026-12-30 on Windows 11, AMD Ryzen 7 7730U. The code is done. CI
passed on GitHub at `50322e8` (M7 first passed at `aafa617`, including the
`lsp-editors` job), and the owner did the VS Code hand trial. The incremental
sync of L6 and `tests/limits.rs` came after `50322e8` and have not run in CI.

### Tests and gates

`cargo test -p katex-complete-lsp` (the package; the binary is `katex-lsp`)
passes 216 tests and ignores 4 on stable (debug, 2026-12-31, after the line
break change of 8.2):

| Target                         | Passed | Ignored                |
| ------------------------------ | ------ | ---------------------- |
| unit tests (library)           | 130    | 2 (linear time)        |
| unit tests (binary)            | 1      | 0                      |
| `tests/fuzz.rs`                | 9      | 0                      |
| `tests/incremental.rs`         | 1      | 0                      |
| `tests/latency.rs`             | 0      | 1 (prints figures)     |
| `tests/limits.rs`              | 5      | 1 (memory measurement) |
| `tests/readme_keys.rs`         | 1      | 0                      |
| `tests/session.rs`             | 15     | 0                      |
| `tests/session_completion.rs`  | 17     | 0                      |
| `tests/session_diagnostics.rs` | 27     | 0                      |
| `tests/stdio.rs`               | 10     | 0                      |

The two linear-time tests pass when run in release, and
`cargo clippy -p katex-complete-lsp --all-targets -- -D warnings` passes.

### Latency

p99 in ms of release runs of `tests/latency.rs`, in process / over stdio. It
does not gate. "Before" is full text sync with the edit at the end of the
document; "after" sends ranged changes unless the row says whole text. Both
were measured on a laptop. Other agents were using it during the "before" run.
**Assumed**: it was loaded during the "after" run too, and load raises the p99
figures, over stdio most of all.

| Case (change and completion unless said) | Budget | Before        | After         |
| ---------------------------------------- | ------ | ------------- | ------------- |
| 100 KB, at the end                       | 3      | 7.98 / 8.66   | 0.67 / 0.94   |
| 1 MB, at the end                         | 20     | 90.97 / 80.11 | 1.39 / 1.69   |
| change and warm pass, 100 KB, at the end | 5      | 7.88 / 10.08  | 1.34 / 1.30   |
| 100 KB, at the end, whole text           | 3      | -             | 0.50 / 1.94   |
| 1 MB, at the end, whole text             | 20     | -             | 1.24 / 11.05  |
| 100 KB, in the middle                    | 3      | -             | 0.52 / 0.93   |
| 1 MB, in the middle                      | 20     | -             | 1.33 / 1.85   |
| 100 KB, on the first line                | 3      | -             | 0.48 / 1.07   |
| 1 MB, on the first line                  | 20     | -             | 1.62 / 2.41   |
| 100 KB, unclosed `$$` in the middle      | 3      | -             | 2.31 / 3.10   |
| 1 MB, unclosed `$$` in the middle        | 20     | -             | 15.93 / 17.02 |
| cold LaTeX pass                          | 50     | 24.11 / 26.58 | 16.91 / 23.58 |

The other warm-pass cases are under 2.5 ms (budget 5). Over budget:

- the unclosed `$$` at 100 KB over stdio, 3.10 ms against 3 (p50 2.09). An
  earlier run of the same day gave 5.17 ms there and 28.03 ms at 1 MB (p50
  2.47 and 18.08). **Assumed**: load explains part of the difference.
- a stray `$$` on line 1, measured by a review run that is not a case of
  `latency.rs`, before the last fix, and not measured again: 4.4 ms at 100 KB
  (p50 2.9) and 36 ms at 1 MB (p50 22).

The run after M7's wave 6, with full text sync, gave 5.2 / 7.2 ms at 100 KB,
47.3 / 63.9 ms at 1 MB and 5.6 / 6.2 ms for the warm pass: the miss that led to
the L6 decision (section 3).

### Editor smoke tests

- Neovim 0.13.0 (the official Windows zip), `tests/nvim/smoke.lua` against the
  release binary: passes. It attaches with utf-8, gets 3 items after `$\fr`
  with `\frac` first as a snippet, gets one `unclosed` diagnostic that clears
  when the line is fixed, and the server exits with 0.
- VS Code 1.151 (the installed one), `npm test` in `editors/vscode`: passes.
  Completion and `unclosed` work in `.md` and `.tex`; macros from
  `katex.macros` and `markdown.math.macros` are not flagged, and are flagged
  once removed; `maxCandidates` 2 turns 20 items into 2; a new
  `katex.server.path` takes effect. `npm ci` and `npm run check` pass.
- Neovim 0.13.0 again, 2026-12-31, against a debug binary on Windows: the
  extended script passes, including the accepts in `unix` and `dos` buffers
  (13.5). This version has not run in CI.
- Helix: not tried.

### Deviations from the design

- 13.2: the injected-panic test is a `#[cfg(test)]` unit test in `server.rs`
  (its trigger, `katex/testPanic`, exists in test builds only), and the
  cache-hit counter test is in `diagnostics.rs`, because integration tests
  cannot reach `cfg(test)` items. No hidden hook ships.
- 6.1: `Document::update` computes the new analysis first and then assigns it,
  or splices it into the regions, in place of a swapped-in new document.
- L6: incremental sync and partial Markdown re-extraction, first out of scope,
  are built (7.6).
- Settings: warnings and unknown keys that the client has already been told
  about are not repeated on a push. Refused settings macros are kept out of the
  settings in force, so a document's own `\newcommand` of that name is
  harvested.
- 6.2: the kind of a document is read from its URI with any `?query` and
  `#fragment` stripped before the suffix is tested.
- 8.2: the continuation of a multi-line template also takes a lone `\r` line
  ending. A list marker on the opener's line becomes spaces. (Since 2026-12-31
  only plain text takes the document's line ending; snippets use `\n`, 8.2.)
- 10.1, row C6: "kind 24" applies only to a client whose `valueSet` lists 24. A
  client with no `valueSet` gets 14. Tests check both.
- 7.1: in quote markers, only extra markers are allowed inside a holding
  display formula. Fewer markers end the segment, as `notes.mjs` does.
- 7.2: text commands have argument counts: `\fcolorbox` 3, `\textcolor` and
  `\colorbox` 2, the rest 1.
- 7.4: harvesting stops at `\end{document}`. A `\newcommand` inside a math
  region is not harvested. An unused declared argument is wrapped in
  `\vphantom{#k}`, so `\ignore{a_b_c}` still reports `DoubleSubscript` (a
  known limit).
- 9: messages show at most 40 characters of the token's first line, and control
  characters become U+FFFD. `MissingArgument` says "X is missing an argument"
  when X is the opener. The range of an unclosed `\begin` covers its `{name}`.
- 13.1: the linear-time test compares 1 MB with 4 MB against a limit of 8
  times, and never a limit under 20 ms.
- `position::LineIndex::range` and `CompletionContext.trigger_character` are
  compiled for tests only.

### Known limit found in CI

After these results, the Linux CI job failed once in `tests/stdio.rs`
(`a_malformed_message_ends_with_1_and_is_not_printed`, "failed to fill whole
buffer"): lsp-server 0.10's `IoThreads::join` returned on the reader's error
without joining the writer, so the process exited in the middle of a frame. The
server now has its own stdio threads (5.1), and
`a_malformed_message_does_not_cut_the_last_answer` covers it.

### Still open

- Neovim by hand: only the headless smoke test has run (on Windows; CI has run
  its earlier form, which did not accept items).
- The Neovim log step of the `lsp-editors` job has not run, since nothing failed.
- The latency budgets for an unclosed or stray `$$` (above).
- Incremental sync with VS Code and Helix: **Assumed** to work. The VS Code
  test and hand trial were run with full text sync and not repeated.
- Not exercised: the "Run katex-lsp" (F5) launch configuration, VS Code's
  Restricted Mode, a `katex.trace.server` trace in the UI.
- The launch command of 15.1: T12 saw VS Code, started from an agent's shell
  without `--verbose`, exit within seconds. A later review run without it, with
  its own user data and extensions folders, stayed open and started the server.
  A run from an ordinary PowerShell window with the owner's profile is not
  verified.

### Hand trial (for the owner)

Items are those of 15.4. Write pass, or what happened.

2026-12-30: the owner reports the VS Code trial done with no problems. The
results per item were not recorded. Neovim was tried only by the headless smoke
test.

| #   | Item                                   | VS Code | Neovim |
| --- | -------------------------------------- | ------- | ------ |
| 1   | `\frac` list, Tab stops                |         |        |
| 2   | order of `\sqrt`, `\sum`, `\sin`       |         |        |
| 3   | `aligned` block, in quote and list too |         |        |
| 4   | `\right)` first                        |         |        |
| 5   | `x^` shows `{}`, `2` closes it         |         |        |
| 6   | squiggle appears and clears            |         |        |
| 7   | `.tex` macros and `\label`             |         |        |
| 8   | code excluded, `math` fence included   |         |        |
| 9   | astral character, CRLF, undo           |         |        |
| 10  | a settings change takes effect         |         |        |
| 11  | `<C-n>`, `<C-y>`, Enter, indentation   | -       |        |
| 12  | mid-word and `\begin{}` completion     |         |        |
| 13  | new formula before existing ones       |         |        |
