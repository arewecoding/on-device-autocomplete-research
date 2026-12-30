# M8 design: remembered formulas (`katex-complete-memory`)

Status: done, 2026-12-30, on branch `rust-engine` (design made at
`c4d9d59`); CI passed at `0753b4a` and later at `50322e8`. Results are in
section 18.
Commits after `7eef469`, among them the later closers fix in section 18, are
not pushed, so CI has not run on them (note of 2026-12-31).
Builds on [the plan](rust-engine-plan.md) (M8 row, D4, D5, "Lattice
integration"), [the M4 engine](rust-engine-design.md) (providers,
section 8.1 validation, section 9 ranking), [the Lattice
guide](lattice-integration.md) and ADR 0005 (authoritative records, derived
indexes). It merges three design reports ("feel": what the writer sees;
"api": the crate's shape; "correctness": what may be inserted) and an
inventory of the old TypeScript memory and of Lattice, with a judge's checks
of the claims that mattered and a skeptic's review of the result, whose
findings are fixed here (section 16). Where the reports disagreed, the
decisions say which won and why.

**Goal (plan, M8 row):** "Optional `katex-complete-memory` provider;
remembered formulas offered as candidates in Lattice." Budget 1-2 days.

The packages were renamed after this design: `tauri-plugin-katex` below is now
`tauri-plugin-katex-complete`, and `katex-lsp` is the binary of
`katex-complete-lsp`.

**Changes to the plan.**

- The plan's architecture line says `katex-complete-memory/ optional:
remembered formulas (rusqlite + FTS5)`. There is no SQLite and no FTS5: an
  in-memory sorted index, and a snapshot type the host saves (M2, M12).
- "Offered as candidates in Lattice" cannot be done in this repository:
  Lattice has no completion integration yet (F14), and Lattice is changed only
  under its own process. In M8, this repository delivers the provider, its
  tests, an owner-only evaluation and a memory section in the Lattice guide.
  The plan's M8 row is reworded to say so (T8), as M5's was.

Paths are relative to `projects/katex_autocomplete/` unless they start with
`.github/` (repository root). `KC:` is `rust/crates/katex-complete/src/`,
`MEM:` is the new `rust/crates/katex-complete-memory/`, and `L:` is
`C:\Users\ADMIN\Development\Lattice` (read only, at `cc83036` on
`feat/LAT-010-notes-editing`, into which `feat/LAT-010-editor-core` was merged
at `e180f5d`). "Verified" means the judge, the skeptic or the fixer read or
ran it (section 16); "report" means a design report says so and nobody
re-checked it; anything else is **Assumed**.

## 1. Goals and non-goals

Goals:

1. `rust/crates/katex-complete-memory`, a `CandidateProvider` that offers the
   rest of a formula the user has written before: typed `\int_0`, it offers
   `^1 x^n \, dx = \frac{1}{n+1}`.
2. Memory is what the notes contain, as far as the host has seen them. A
   formula is remembered while some place in the notes holds it, and
   forgotten when the last one stops holding it; a host that persists memory
   also forgets notes deleted or changed outside the app when it next lists
   them (section 9, step 6).
3. Nothing offered changes the user's text outside the edit, and the formula
   after the edit is exactly a remembered one that the request's grammar
   accepts.
4. No formula text in logs, errors, `Debug` output, telemetry or committed
   fixtures.
5. Proof: fixtures with the expected results of section 11, property and
   privacy tests, the KaTeX oracle over every memory candidate, and an
   owner-only evaluation that prints counts.

Non-goals (section 13 has the full list): fuzzy, substring or "any part"
recall; matching after `=` or `&`; learning slots or tab stops from families of
formulas; personal ranking of catalog commands; a vault scan of closed notes;
WASM, LSP or CLI exposure; any change to Lattice.

## 2. Facts that drive the design

| #   | Fact                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            | Source                                                                                                                                                                                                                                                                                                                                                                   |
| --- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| F1  | `CandidateProvider: Send + Sync` has one method, `propose(&self, &CompletionContext, &mut Vec<Proposal>)`: synchronous, no error, no per-request host data. `Proposal` is `non_exhaustive`, built with `Proposal::new` and `with_*` (`with_data` at `KC:engine/types.rs:726`). `data` passes through to the `Candidate`; `label` defaults to `new_text`.                                                                                                                                                                                                                                                        | `KC:engine/types.rs:483-486`, `:649-730`; `KC:engine/mod.rs:283-320` (`view()` at `:283`, `proposed()` at `:308`). Verified.                                                                                                                                                                                                                                             |
| F2  | A proposal is dropped unless `replace.start <= cursor <= replace.end`; a range other than `context.replace` that starts before it is refused; a `Memory` proposal's `new_text` must start with `source[replace.start..cursor]`; blocked commands are refused. Probe: after `x+\al`, a proposal over `0..5` was dropped.                                                                                                                                                                                                                                                                                         | `KC:engine/validate.rs:322-378`; probe. Verified.                                                                                                                                                                                                                                                                                                                        |
| F3  | The validator does **not** require a complete result. Probe: after `x+` the proposal `\frac{a}{` was accepted; after `\frac{a` the proposal `}{` was accepted. It does refuse an edit that breaks what follows: `}{b}` before an auto-paired `}` was dropped, and so was an insertion before an empty `}{}` that left it unbalanced. It refuses duplicated braces only: `) = y` inserted before an auto-paired `)` in `\sigma(x‸)` is accepted and gives `))`, so M7's key check is the only guard there.                                                                                                       | Probe (judge; the `)` case by the skeptic and the fixer). Verified.                                                                                                                                                                                                                                                                                                      |
| F4  | A proposal whose range ends after the cursor (fill mode, M8) is accepted: `\frac{\partial L‸}{}` (`16..19`), `\sum_{i‸}^{}`, `\frac{a=b‸}{}`, `\sum_{i=1‸}^{}` (`9..13`, `}^{n} i = \frac{n(n+1)}{2}`, score 0.75), `\sum_{i=n‸}^{}`, `x_{i=1‸}^{}` and `x_{a+b‸}^{}` (`6..10`), `\frac{ab‸}` (`8..9`), `\mathbb{E}_{x \sim p}[‸]` (`22..23`) and `\sigma(x‸)` (`8..9`). A range that ends past the end of the source is refused (`of_range` at `KC:engine/validate.rs:382-384` calls `after`, `:129`, whose `Site::new` returns `None` when `source.get(start..end)` fails, `:1262-1264`).                     | Probe (fixer, `m8-design/fixer/probe`). Verified. The judge's probe reported four of these as refused; its cursors were one byte too far, so its ranges ended past the source (section 16).                                                                                                                                                                              |
| F5  | A proposal scores `min(0.55 + 0.40 * confidence, 0.93)`. Probe: after `\al`, `\alpha` scores 0.835; a typed-in-full `\partial` 0.98; script braces `{}` 0.95. Built-ins win ties. Equal scores are then ordered by shorter label, then bytes, so memory's own order is lost on a tie. A lone candidate that changes nothing is dropped: on `Automatic`, `\int_0^\infty‸` and `\frac{\partial L}{\partial‸` give an empty list.                                                                                                                                                                                  | `KC:engine/rank.rs:163-180`; `KC:engine/mod.rs:130-148`; probe (judge; the empty lists by the skeptic and the fixer). Verified.                                                                                                                                                                                                                                          |
| F6  | `preselect` looks only at the context kind and the first candidate's text. Probe: a memory proposal with confidence 1.0 after `\al` ranked first (0.93) and `preselect` was **true**, so Enter would insert a whole formula.                                                                                                                                                                                                                                                                                                                                                                                    | `KC:engine/rank.rs:186-197`, called at `KC:engine/mod.rs:152-155`; probe. Verified.                                                                                                                                                                                                                                                                                      |
| F7  | Providers are called on plain letters, after a digit in a script, after `x^` (kind `Script`) and on an empty formula, on `Automatic` too, with kind `Other` and an empty `replace` at the cursor. They are not called in a comment.                                                                                                                                                                                                                                                                                                                                                                             | Probe; `docs/rust-engine-design.md` section 5.3; `KC:engine/context.rs:130-143`. Verified.                                                                                                                                                                                                                                                                               |
| F8  | A control word that ends at the cursor with no space after it is a `Command` context that replaces the word, even when it is complete (`\alpha‸`, `\int_0^\infty‸`). With a space after it, the context is `Other`.                                                                                                                                                                                                                                                                                                                                                                                             | `KC:engine/context.rs:115-124`, `:165-177`; probe. Verified.                                                                                                                                                                                                                                                                                                             |
| F9  | The engine refuses `\begin{align}` in inline math and accepts `\begin{aligned}` in display; refuses `\href`; accepts `\def` under the default `Definitions` and refuses it under `Definitions::Refuse` (Lattice's setting).                                                                                                                                                                                                                                                                                                                                                                                     | Probe. Verified.                                                                                                                                                                                                                                                                                                                                                         |
| F10 | Cost, release build, this machine: `complete` on a 210-byte formula took 45-48 µs with no proposal, 65-68 µs with one accepted 66-byte proposal and about 125 µs with five. The plan's budget is 1 ms at 200 characters.                                                                                                                                                                                                                                                                                                                                                                                        | Probe (2,000 calls each, three runs). Verified.                                                                                                                                                                                                                                                                                                                          |
| F11 | The public API is enough to build keys: `next_token` (`KC:lexer.rs:29`), `Token::terminal` (`KC:token.rs:181`), `GrammarState::feed`, `lex_mode`, `mode` (`KC:grammar/mod.rs:125`, `:165`, `:202`), `Grammar::new` (`KC:grammar/mod.rs:66`) and `Grammar::check` (`KC:grammar/checker.rs:101`).                                                                                                                                                                                                                                                                                                                 | Read. Verified (signatures only).                                                                                                                                                                                                                                                                                                                                        |
| F12 | The owner's notes had 32,629 unique formulas at M3.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             | `docs/rust-engine-plan.md`, progress paragraph. Verified.                                                                                                                                                                                                                                                                                                                |
| F13 | The TypeScript memory stored records in SQLite with an FTS5 table (`formula_fts`), queried with `MATCH` and an `instr` fallback, and scored `0.4 prefix + 0.25 lexical + ...`. Its `InMemoryFormulaRetriever` serves its own record list whenever that is non-empty, so it can be stale after `rebuild` (inventory). Only the record/index split (ADR 0005), use counts and the `min(0.93, 0.55 + 0.4 hit)` score carry over.                                                                                                                                                                                   | `packages/katex-memory-sqlite/src/index.ts:105`, `:324`, `:348-349`; `packages/katex-completion-core/src/memory.ts:117`, `:169`. Verified (lines); inventory (the rest).                                                                                                                                                                                                 |
| F14 | Lattice has no math completion yet: no `complete_math`, `completeMath` or `katex_complete` in `L:app/src`, `L:app/backend/src` or `L:app/src-tauri/src`.                                                                                                                                                                                                                                                                                                                                                                                                                                                        | grep. Verified.                                                                                                                                                                                                                                                                                                                                                          |
| F15 | Lattice pins `rusqlite = "0.37"` for its format crate. Two `libsqlite3-sys` versions cannot share one build graph (`links`) (**Assumed**, general Cargo rule).                                                                                                                                                                                                                                                                                                                                                                                                                                                  | `L:app/Cargo.toml:31-33`. Verified (the pin).                                                                                                                                                                                                                                                                                                                            |
| F16 | Lattice's inline math (Pandoc's rule): no newline or backtick inside, no white space after the opening `$` or before the closing one, no digit after it; an unclosed `$` is not math. The CodeMirror language has the same rule. Lattice has no display math yet ("slice 6f"), and no `$` or bracket auto-pairing (no `closeBrackets` in `L:app/src`). The renderer refuses formulas over 2,000 UTF-16 units.                                                                                                                                                                                                   | `L:app/src/lib/features/notes/markdown/rules.ts:13-34`; `L:app/src/lib/features/notes/editor/language.ts:38-52` (`:47` the closing rule); `L:app/src/lib/features/notes/markdown/math.ts:4`; `git grep` at HEAD. Verified.                                                                                                                                               |
| F17 | Lattice notes are files in a user folder: `NotesService::list` reads the vault's top folder for note file names. A note's `file_id` is stored inside the file and known once it is opened. The backend has `delete_block` but no command that deletes a note, so a note is deleted, renamed or synced from another device outside the app. Lattice holds one vault and at most one open document; `set_vault` switches vaults. Working copies live in `work/<vault_id>/...` in app data; a `VaultId` type exists; only `AppPaths` names files in app data; `platform/atomic_file.rs` replaces files atomically. | `L:app/backend/src/notes/service.rs:49-69` (list), `:190` (`file_id` from the opened document), `:25`, `:116`; `L:app/backend/src/notes/blocks.rs:126`; `git grep` for delete commands at HEAD; `L:agent_docs/storage-and-config.md:92`; `L:app/backend/src/platform/document/mod.rs:30`; `L:app/backend/src/platform/app_paths.rs:11-12`; `atomic_file.rs:1`. Verified. |
| F18 | Lattice rules: never log document content; no silent fallbacks; a damaged file never blocks start-up and is kept beside the new one; one owner per piece of state.                                                                                                                                                                                                                                                                                                                                                                                                                                              | `L:agent_docs/rust-rules.md:56`, `:41`, `:47`; `L:agent_docs/storage-and-config.md:37`, `:85`. Verified.                                                                                                                                                                                                                                                                 |
| F19 | ADR-0026 (Proposed) makes the focused text block a CodeMirror 6 editor; unfocused blocks have no editor view. Tab runs `indentMore` and Escape leaves the block. The Lattice guide (sections 2.3 and 5) still assumes a textarea.                                                                                                                                                                                                                                                                                                                                                                               | `L:build_docs/permanent/adr/ADR-0026-live-preview-editor.md:3`; `L:app/src/lib/features/notes/editor/keymap.ts:48,50`. Verified, except that unfocused blocks have no view (skeptic; **Assumed** here).                                                                                                                                                                  |
| F20 | Lattice settings are `Settings { vault_folder, skip_block_delete_confirmation }`; a missing key takes its default.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              | `L:app/backend/src/platform/settings/mod.rs:15-24`. Verified.                                                                                                                                                                                                                                                                                                            |
| F21 | The guide's `MathCandidate` has no `source` and no `data`, so the frontend cannot tell a memory candidate or report an accept. It derives `Debug` while holding `new_text`.                                                                                                                                                                                                                                                                                                                                                                                                                                     | `docs/lattice-integration.md:229-242`. Verified.                                                                                                                                                                                                                                                                                                                         |
| F22 | `tauri-plugin-katex` already has `Builder::provider`. CI lints the WASM crate for `wasm32-unknown-unknown`, runs `cargo test --workspace`, `oracle:notes:selftest` and `oracle:completions`. `rust/oracle/notes.mjs` exports nothing. A workspace run turns an optional feature on only through a member that asks for it (the workflow's own comment says `katex-complete`'s `serde` is on only because the CLI asks for it), and no member will depend on the memory crate, so `cargo test --workspace` builds it without `serde`.                                                                            | `rust/crates/tauri-plugin-katex/src/lib.rs:75`; `.github/workflows/katex-rust.yml:76-79`, `:82`, `:84`, `:129`, `:138`; grep. Verified (the lines; the unification rule is Cargo's).                                                                                                                                                                                     |

## 3. Decisions

| #   | Decision                                                                                                                                                                                                                                                                                                                                                                                                                                   | Why                                                                                                                                                                                                                                                                                                                                                                           |
| --- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| M1  | **A new crate `katex-complete-memory`** in the 1.85 workspace, `publish = false`, `[lints] workspace = true`, depending on `katex-complete` and, behind a `serde` feature, `serde`. No I/O, no clock, no logging, no `unsafe`.                                                                                                                                                                                                             | The core stays free of state (`docs/rust-engine-design.md` E12). All three reports agreed. The api report's `serde_json` dependency is dropped: the host already has one and serializes the snapshot itself.                                                                                                                                                                  |
| M2  | **No SQLite, no FTS5.** Records in a `HashMap`, keys in a `BTreeSet<(key, id)>`, rebuilt on load.                                                                                                                                                                                                                                                                                                                                          | FTS5 matches words, not token prefixes (F13); a second `rusqlite` would clash with Lattice's (F15); a database file is a second copy of private text with its own remnants to erase. A range scan over 50,000 short keys is enough (F12). All three reports agreed. ADR 0005 still holds: records are authoritative, keys derived.                                            |
| M3  | **Records are learned by origin.** `set_origin(origin, formulas)` replaces what one opaque host key (in Lattice `<file_id>/<block_id>`) holds. A record lives while at least one origin holds it; its count is the number of origins. `remove_origin`, `retain_origins` and `clear` forget. A persisting host reconciles origins with the notes when a vault opens (section 9, step 6), so deleted and outside-edited notes are forgotten. | Deleting or correcting a formula in the notes removes it from memory, and re-opening a note cannot inflate counts. All three reports had this shape (sources, origins, documents). Cut: the feel report's `forget` with a hash block list and the api report's origin-less `remember`; both are later.                                                                        |
| M4  | **A record is one exact spelling**; matching is by token key; at most one proposal per key, from the best spelling.                                                                                                                                                                                                                                                                                                                        | The correctness report wanted per-document spellings so that removing a document erases its exact bytes. Keying records by their text gets the same erasure with a simpler store.                                                                                                                                                                                             |
| M5  | **Continuation only.** The whole text before the cursor must equal the start of a record, token by token, from the start of the formula.                                                                                                                                                                                                                                                                                                   | A provider cannot rewrite text before the word being typed (F2). Cut: the api report's anchors after relations, the feel report's "contains" search; the owner evaluation (12.8) says whether they are worth adding.                                                                                                                                                          |
| M6  | **When memory speaks.** Only in contexts `Other` and `Script`, and in `Command` on `Invoked` only (matching the typed word as a prefix). `Automatic` needs evidence of at least 4 (control word 2; space, `{`, `}` 0; any other token 1); `Invoked` needs none. Never for a selection, an environment name or a delimiter. The offer must add at least 2 non-space tokens (defined in 6.5).                                                | The list is for choosing a word (`docs/rust-engine-design.md` principle 2): while a command is typed, memory stays out unless asked. The evidence rule is the feel report's and makes `E = ‸` and `x^2‸` silent but `E = mc‸` and `\int_0‸` speak. One-token offers are ordinary completion's job (correctness).                                                              |
| M7  | **The result is a remembered formula.** With the edit applied, the formula's key must equal the record's key, and `context.grammar.check(result)` must be valid.                                                                                                                                                                                                                                                                           | The validator accepts half formulas (F3), so memory checks completeness itself. Checking with the request's grammar judges mode, host macros and definitions now, not at ingest (correctness R4 and R5).                                                                                                                                                                      |
| M8  | **Three tail modes, tried in this order**: end (only white space after the cursor), fill (only closers, `)` included, and empty groups after the cursor; the edit replaces them) and suffix (the tokens after the cursor end the record; they are cut from the insertion). The engine's verdict is final.                                                                                                                                  | Fill handles a snippet's empty braces, the common case after accepting `\frac` (feel), and auto-paired closers; it comes before suffix because it leaves the caret after the formula, where suffix would leave it inside the last group (`\sqrt{d‸}`). Suffix handles tails that are not only closers (correctness). The engine accepts fill edits in script groups too (F4). |
| M9  | **Ranking.** One memory proposal on `Automatic`, up to three on `Invoked`. Order inside memory: origins, accepts, recency, shorter, bytes. Confidence `0.45 + 0.05 * min(origins - 1, 3) + 0.05 * min(accepted, 2)` (score 0.73 to 0.83), capped at 0.35 (score 0.69) when a word is replaced, then lowered by `0.0125` per place in memory's order (score 0.005), so the engine's tie order (F5) cannot reorder memory's candidates.      | The cap keeps core and popular commands (band 0.70; `\alpha` 0.835) above memory while a word is typed (api report; F5). A logical clock orders recency: deterministic, and no `std::time` on WASM.                                                                                                                                                                           |
| M10 | **One core change: never preselect a `Memory` candidate.** `preselect` is false when the first candidate's source is `Memory`.                                                                                                                                                                                                                                                                                                             | F6. The api and correctness reports proposed it. The feel report's alternative, a new `recall: Option<Candidate>` response field, is rejected: it changes the response shape of every adapter (serde, WASM, plugin, npm types), while M6's rules already keep memory out of the list where words are chosen.                                                                  |
| M11 | **Memory candidates stay in `candidates`**, with `source: Memory`, `kind: Formula`, `detail: "from your notes"`, `data: "mem:<epoch>.<serial>"` and the whole formula as `label`. The host decides how to show them. Ids are never reused in a process: each `Memory` takes a new epoch from a process-wide counter when it is made or restored, so an accept from a candidate of a replaced memory is refused.                            | No adapter changes. The guide recommends ghost text for `Automatic` and list rows for `Invoked` (section 9), the feel report's design, done by the host.                                                                                                                                                                                                                      |
| M12 | **A snapshot type, persisted by the host.** `Memory::snapshot()` and `Memory::restore()` behind the `serde` feature; versioned format of section 7, with a `SnapshotHeader` the host reads and checks first. Whether Lattice persists at all is the owner's choice (Q2).                                                                                                                                                                   | Accept counts cannot be rebuilt from notes, and without a vault scan an unpersisted memory knows only the notes opened this session. The correctness report wanted no persistence; feel and api wanted a host-written file. The library supports both, cheaply.                                                                                                               |
| M13 | **`SharedMemory`**, a clonable `Arc<RwLock<Memory>>`. The provider uses `try_read` and offers nothing while a write runs or the lock is poisoned. The next `read`, `write` or `replace` that finds the lock poisoned clears the memory and the poison: a write that panicked may have left the index and the origins out of step, which could keep a removed formula.                                                                      | `propose` takes `&self` (F1), so learning goes through the host's handle. A keystroke never waits for a bulk load (correctness); a bulk load is built off the lock and swapped in.                                                                                                                                                                                            |
| M14 | **Privacy is built in** (section 8): no text in errors, reports or `Debug`; strict lints against panics that quote strings; synthetic fixtures; canary tests.                                                                                                                                                                                                                                                                              | The owner's formulas are private, and a Rust slice panic message quotes the string.                                                                                                                                                                                                                                                                                           |
| M15 | **Hosts**: the Tauri plugin needs no code (README example); WASM and npm are not exposed but the crate must build for `wasm32-unknown-unknown`; `katex-lsp` and the CLI are unchanged.                                                                                                                                                                                                                                                     | Section 10. Exposure is additive later; M8 stays in 1-2 days.                                                                                                                                                                                                                                                                                                                 |
| M16 | **Lattice gets a guide section, not code.** M8 is done in this repository when the crate, its tests, the oracle, the evaluation scripts and the guide are in; "candidates appear in Lattice" happens under Lattice's process.                                                                                                                                                                                                              | F14; Lattice's own rules. As in M5.                                                                                                                                                                                                                                                                                                                                           |
| M17 | **An owner-only counts evaluation** on the real notes, which agents never run.                                                                                                                                                                                                                                                                                                                                                             | Whether memory is useful, and whether v2 needs anchors, brace normalisation or other weights, can only be measured on the owner's notes. The correctness report's design, trimmed.                                                                                                                                                                                            |

## 4. Crate layout and dependencies

```text
rust/crates/katex-complete-memory/
  Cargo.toml        katex-complete (path), serde (optional, feature "serde")
  README.md
  src/lib.rs        public types, crate lints, redacting Debug
  src/key.rs        token keys, evidence, ingest rules
  src/store.rs      records, origins, index, limits
  src/recall.rs     matching, tail modes, cutting, checks, ordering
  src/shared.rs     SharedMemory and MemoryProvider
  src/snapshot.rs   Snapshot, restore (feature "serde")
  examples/oracle.rs        producer for rust/oracle/completion-check.mjs
  examples/memory_eval.rs   counts producer for the owner evaluation
  tests/  benches/
```

Dev-dependencies: `serde_json` (golden snapshot, already in the lockfile) and
`criterion` 0.7 as `katex-complete` uses it. Crate-level
`#![cfg_attr(not(test), deny(clippy::string_slice, clippy::indexing_slicing,
clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::print_stdout,
clippy::print_stderr, clippy::dbg_macro))]`.

## 5. Public API

```rust
/// Bounds. `Default` gives the values in the comments.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct MemoryConfig {
    pub max_formulas: usize,      // 50_000 (F12)
    pub max_formula_bytes: usize, // 2_000 (Lattice's renderer limit, F16)
    pub max_origin_bytes: usize,  // 256
}

/// Opaque, valid for the `Memory` that gave it. Holds no text. The epoch
/// comes from a process-wide counter when a `Memory` is made or restored, so
/// an id is never reused across `replace` or `restore`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FormulaId { epoch: u32, serial: u32 }
impl FormulaId {
    /// Parses a candidate's `data` ("mem:<epoch>.<serial>"); `None` for
    /// anything else.
    pub fn from_data(data: &str) -> Option<Self>;
}

/// What an update did. Counts only.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Ingest {
    pub added: usize,
    pub removed: usize,
    pub too_long: usize,
    pub too_short: usize,
    pub comment: usize,
    pub definition: usize,
    pub over_capacity: usize,
}

pub struct Memory { /* records, index, origins, clock, config, key grammar */ }
// Debug is hand-written: record and origin counts only.

impl Memory {
    pub fn new(config: MemoryConfig) -> Self;
    /// Replaces everything `origin` held. Formulas that stay keep their
    /// accept counts. An origin over `max_origin_bytes` is ignored and its
    /// formulas counted as `too_long`.
    pub fn set_origin<'a>(&mut self, origin: &str,
        formulas: impl IntoIterator<Item = &'a str>) -> Ingest;
    pub fn remove_origin(&mut self, origin: &str) -> Ingest;
    pub fn retain_origins(&mut self, keep: impl FnMut(&str) -> bool) -> Ingest;
    /// The user took a memory candidate. False if the id is unknown or of
    /// another epoch.
    pub fn accepted(&mut self, id: FormulaId) -> bool;
    pub fn clear(&mut self);
    pub fn len(&self) -> usize;
    pub fn is_empty(&self) -> bool;
    /// What `MemoryProvider` proposes; for hosts that call providers
    /// themselves (`Engine::context` then `complete_with`).
    pub fn proposals(&self, context: &CompletionContext<'_>, out: &mut Vec<Proposal>);

    #[cfg(feature = "serde")]
    pub fn snapshot(&self) -> Snapshot;
    #[cfg(feature = "serde")]
    pub fn restore(snapshot: Snapshot, config: MemoryConfig)
        -> Result<(Self, Ingest), RestoreError>;
}

/// The engine owns one clone, through its provider; the host keeps another.
/// A call that finds the lock poisoned clears the memory and the poison first.
#[derive(Clone)]
pub struct SharedMemory(/* Arc<RwLock<Memory>> */);
impl SharedMemory {
    pub fn new(memory: Memory) -> Self;
    pub fn read<R>(&self, f: impl FnOnce(&Memory) -> R) -> R;
    pub fn write<R>(&self, f: impl FnOnce(&mut Memory) -> R) -> R;
    /// Swaps in a memory built off the lock (restore, vault change).
    pub fn replace(&self, memory: Memory);
    pub fn provider(&self) -> MemoryProvider;
}

pub struct MemoryProvider { /* SharedMemory */ }
impl CandidateProvider for MemoryProvider { /* try_read, then proposals */ }

/// Serialized form (section 7). Debug prints counts only. `snapshot()`
/// writes records sorted by text and each record's origins sorted, so the
/// same memory always gives the same bytes.
#[cfg(feature = "serde")]
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Snapshot { /* format, version, clock, records */ }

/// The first two fields alone; other fields are ignored when it is read. The
/// host deserializes this first, so that a newer file whose fields changed
/// is refused by `check` before a full parse can fail inside serde.
/// Debug prints the version only: `format` is read from a file.
#[cfg(feature = "serde")]
#[derive(Clone, serde::Deserialize)]
pub struct SnapshotHeader { pub format: String, pub version: u32 }
#[cfg(feature = "serde")]
impl SnapshotHeader {
    pub fn check(&self) -> Result<(), RestoreError>;
}

/// Never holds formula text or origin keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum RestoreError {
    NotAMemory,
    UnsupportedVersion { found: u32 },
}
```

Use:

```rust
let memory = SharedMemory::new(Memory::new(MemoryConfig::default()));
let engine = Engine::new(config)?.with_provider(Box::new(memory.provider()));
memory.write(|m| m.set_origin("file-7/block-3", formulas));
// On accept: candidate.data -> FormulaId::from_data -> m.accepted(id).
// Loading: parse SnapshotHeader, header.check()?, then parse Snapshot and
// Memory::restore. Report a parse failure by kind (`serde_json::Error::
// classify`), never by its message, which can quote the file.
```

`Memory::new` builds its own default display-mode grammar for keys, which also reads the display-only environments. With no macros
it cannot fail; the `Err` arm keys every token in math mode rather than
panicking.

## 6. Matching, cutting and ranking

### 6.1 Token keys

A key is the record's tokens, lexed with `next_token` while a `GrammarState`
of the memory's own grammar is fed, so that `lex_mode` (a `%` in a URL) and
math or text mode are known (F11). Token texts are joined with U+001F after
each token.

- Math mode: white space is dropped, so `x^2+y` and `x^2 + y` share a key.
- Text mode: a run of white space is one space token, so `\text{a b}` and
  `\text{ab}` differ.
- Exception, white space in math mode that KaTeX reads, is one space token:
  after `\\` before `[`, and beside a group in `[...]` (between `[` and `{`,
  or `}` and `]`), so `\\ [2pt]` and `\sqrt[ {[a]}]{x}` differ from their
  unspaced forms.
- A control word's text excludes the space after it.
- Case-sensitive; no Unicode normalisation; no structural rewriting:
  `x^2` and `x^{2}` differ in v1 (the evaluation counts how often that matters).

Keys use the memory's grammar, not the request's, so a key never depends on a
request. Each record also keeps the byte offset of each of its tokens.

**Evidence** of a token list: 2 per control word; 0 per space, `{` or `}`; 1
per other token.

### 6.2 Ingest rules (counted in `Ingest`, never reported by content)

A formula is trimmed, then skipped if it:

- is over `max_formula_bytes` (`too_long`);
- has evidence under 6 (`too_short`): `\alpha` and `x^2` are skipped,
  `E = mc^2` is kept;
- holds a `%` comment (`comment`): removing it could glue tokens, and comments
  may hold private remarks;
- holds U+001F (`too_short`, as unusable);
- holds a definition command, whatever the host allows: `\def`, `\gdef`,
  `\edef`, `\xdef`, `\let`, `\futurelet`, `\global`, `\long`, `\newcommand`,
  `\renewcommand`, `\providecommand` (`definition`);
- would be record number `max_formulas + 1` (`over_capacity`). Nothing is
  evicted: every record is still in a note.

`set_origin` counts each distinct formula (after trimming) once per call; for an
origin over `max_origin_bytes` it counts every one as `too_long`. `restore`
counts a skipped text once, however many records and origins have it, and adds
one `too_long` for each over-long origin of a record.

Validity is **not** checked at ingest: it depends on the request's mode and
macros (M7).

### 6.3 When memory speaks

Given the context (F7): source `S`, cursor `c`, replaced range `R`, kind,
trigger, mode.

1. Nothing for a non-empty selection, or for kinds `Selection`,
   `EnvironmentName` and `Delimiter`.
2. Kind `Command` (a word is being typed, `R.start < c`): nothing on
   `Automatic`. On `Invoked`, the typed word `S[R.start..c]` is the
   **partial** token: it matches a record token of which it is a string
   prefix.
3. `H` = the complete tokens of `S[..R.start]`. On `Automatic` the evidence of
   `H` must be at least 4. On `Invoked` there is no minimum; with an empty
   formula, the best three records are offered whole, taken from the front of
   the order index (section 7), not from a key scan.
4. Otherwise the candidates are the records whose key starts with `key(H)`
   (plus the partial token as a prefix of the next key token), found by one
   range scan of at most 4,096 index entries.

### 6.4 Tail modes

`T` = `S[R.end..]`. For each record `F`, the first mode that applies, in this
order:

| Mode   | When                                                                                                        | Replaced range     | Inserted text ends              |
| ------ | ----------------------------------------------------------------------------------------------------------- | ------------------ | ------------------------------- |
| end    | `T` is only white space                                                                                     | `R`                | at the end of `F`               |
| fill   | `T` is only `}`, `]`, `)`, empty `{}` or `[]` groups, `^{}`, `_{}` and white space, in any order of nesting | `R.start..S.len()` | at the end of `F`               |
| suffix | `key(T)` is a suffix of `key(F)` that starts after the matched prefix (below)                               | `R`                | where that suffix starts in `F` |
| none   | anything else                                                                                               | -                  | -                               |

A record is used in fill mode only if it has every closer that the edit would
delete: the `}`, `]` and `)` of `T` outside its empty groups must be found, in
`T`'s order, among the closers of the rest of `F` (from the token aligned with
`R.start`) that close something typed. So `\sigma(x‸))` is not offered
`\sigma(x) = y`, which has one `)` for the two. Which closer closes what:

- braces pair with braces;
- `(` and `[` pair with `)` and `]`, either with either, so that `(0, 1]` and
  `[0, 1)` are pairs, and only inside one brace group. So the `)` of
  `\text{)}` in the rest is not the user's, and a `(` inside `\text{ (}` takes
  no closer from outside it;
- `\left` to `\right` is a group too: the delimiter of `\right` closes its
  `\left`, typed or not, and those of `\left` and `\middle` are no brackets.

Such a record is left out, with no fall back to suffix mode, and takes none of
the 16 probes. Empty groups are placeholders: they are replaced whether or not
`F` has them. Each record keeps the closers of its key, made at ingest
(`MEM:src/key.rs`), so recall does not read the formula again for this.

`\right` and `\end{name}` in `T` are not fill tokens in v1. The matched
prefix is `H` plus the partial token, if any; with `k` its token count, suffix
needs `k + |key(T)| <= |key(F)|`, so the inserted part and the suffix never
overlap. Fill replaces the user's closers with the record's own, so the caret
ends after the formula; hosts that track snippet fields over those closers
must end the snippet on accept (section 9). If the validator refuses a fill
edit, it is not offered; the probe found no such case (F4).

### 6.5 Cutting the inserted text

1. Find the token of `F` aligned with `R.start` (index `|H|`). The inserted
   text is `F`'s own bytes from that token to the end given by the mode. In
   end and fill modes trailing white space is dropped. In suffix mode `F`'s
   white space before the suffix is kept unless `T` starts with white space,
   so a control word is never glued to a letter of the tail (`F` =
   `a + 2\alpha b`, `S` = `a + ‸b` inserts `2\alpha `, not `2\alpha`; row 51).
2. If `R` is empty and `S[..c]` does not end in white space, prefix `F`'s
   white space just before that token (`x^2+‸` gets ` y^2 = r^2`). If `S[..c]`
   ends in white space, add none.
3. In inline mode, skip a record holding a newline, a backtick or an unescaped
   `$`: such a record would break the host's inline math (F16), and records
   learned from inline math cannot hold them anyway.
4. The text must start with `S[R.start..c]` byte for byte (the engine's rule,
   F2); with the alignment above it always does, and the provider checks it.
5. It must add at least 2 tokens: the number of non-space tokens of
   `key(F)` minus that of `key(S)` is at least 2. A partial word that the text
   completes counts as one token on both sides, and closers that fill
   replaces count on both sides, so neither adds anything.

### 6.6 Checks before proposing

- `result = S[..R.start] + text + S[replaced end..]`.
- `key(result) == key(F)` (M7). This also rejects any duplicated closer.
- `context.grammar.check(result)` is valid. At most 8,000 bytes are checked
  per request; then the provider stops.
- Then the engine validates the proposal as any other (F2, F3).

### 6.7 Order and confidence

Records are probed in the order: origins descending, accepts descending, tick
descending, shorter, bytes; at most 16 are probed; the first spelling of each
key wins. On `Automatic` the first accepted one is proposed; on `Invoked` up to
three. `rank` is the proposal's place among memory's proposals (0, 1, 2).

```text
c = 0.45 + 0.05 * min(origins - 1, 3) + 0.05 * min(accepted, 2)   // 0.45..0.70
if R is not empty: c = min(c, 0.35)                                // score <= 0.69
c = c - 0.0125 * rank                                              // score -0.005 each
```

The step keeps memory's order in the list: the engine orders equal scores by
label length (F5), which would otherwise decide between two records with the
same origins and accepts.

The proposal: `replace` from 6.4, the text from 6.5, no tab stops,
`kind: Formula`, `source: Memory`, `label` the whole formula on one line (new
lines as spaces) cut at 80 characters on a character boundary, `detail` "from
your notes", `data` "mem:<epoch>.<serial>".

`tick` is a logical clock in the memory: it advances when `set_origin` adds a
record or finds it again, and on `accepted`.

### 6.8 Cost

One range scan, at most 16 probes, at most 8,000 checked bytes and at most 3
validations by the engine. In fill mode, also at most one look at each closer
of each scanned record (6.4); the 8,000 bytes do not bound that. The probe
(F10) puts one accepted proposal at about 20 µs on a 210-byte formula. Target
(**Assumed** until T5's bench): p99 of `complete` with 50,000 synthetic records
stays within the plan's 1 ms at 200 characters and 5 ms at 4,000. RAM for
50,000 records of about 100 bytes: a few tens of MB (**Assumed** then; measured
in section 18).

## 7. Storage and persistence

The crate does no I/O. In memory (`MEM:src/store.rs`):

- `records: HashMap<u32, Record>`, keyed by a serial that is never reused, and
  `by_text: HashMap<Arc<str>, u32>`.
- `Record` holds the trimmed `text`, its `key`, `token_starts` (the byte offset
  of each key token), `origins: BTreeSet<Arc<str>>`, `accepted: u32`,
  `tick: u64` and the serial.
- `index: BTreeSet<(Arc<str>, u32)>` of `(key, serial)`, for range scans by key
  prefix.
- `order: BTreeSet` of `(Reverse(origins), Reverse(accepted), Reverse(tick),
text length, Arc<str> text, serial)`, updated with each record change.
- `origins: HashMap<Arc<str>, Vec<u32>>`, the serials each origin holds.

For an empty typed formula (no token before the replaced range and no partial
word) recall reads up to 4,096 entries of the order index, keeps the records
that fit the tail and takes the best 16. A record with no origin is removed with
its index entries.

The snapshot, as `serde_json` writes `Snapshot` (golden file
`MEM:tests/golden/snapshot-v1.json`):

```json
{
  "format": "katex-complete-memory",
  "version": 1,
  "clock": 812,
  "records": [
    {
      "tex": "a^2 + b^2 = c^2",
      "origins": ["file-1/block-3"],
      "accepted": 1,
      "tick": 790
    }
  ]
}
```

- Records are written sorted by text (byte order) and each record's origins
  sorted, so the golden file is stable.
- Ids and keys are not stored; they are rebuilt on restore, under a new epoch
  (M11).
- The host reads `SnapshotHeader` first and calls `check`; only then does it
  parse the whole `Snapshot`. A newer version whose fields changed is so
  refused as `UnsupportedVersion` instead of failing inside serde, whose
  error message can quote the file.
- `restore` refuses a wrong `format` (`NotAMemory`) and a higher `version`
  (`UnsupportedVersion`); the host must then leave the file alone. It applies
  the ingest rules and limits again, merges duplicate texts and drops records
  with no origin, so a hand-edited file cannot get past them. What it skips is
  counted in `Ingest`. Records with the same trimmed text are merged first, so
  a skipped text counts once; each over-long origin of a record adds one
  `too_long` (6.2).
- If the clock or a tick exceeds `u64::MAX / 2`, `restore` replaces the ticks
  by their ranks, which keeps their order.
- A new field means a new version; older versions are migrated on restore.
- The bytes are plaintext private data. Writing them atomically, where, and
  whether at all, is the host's job (section 9).

## 8. Privacy rules

- The crate depends on no logging, telemetry or network crate and prints
  nothing.
- `Ingest`, `RestoreError` and every count hold no text. `Memory`,
  `SharedMemory`, `MemoryProvider` and `Snapshot` have hand-written `Debug`
  that prints counts only, and `SnapshotHeader` one that prints the version
  only. No type of the crate holds a formula and derives
  `Debug`.
- No panicking slices (the lints of section 4; `str::get` only), because a
  slice panic message quotes the string. The core engine does slice the
  source, so hosts must not log panic payloads (**Assumed**: whether Lattice's
  logger records them is unknown and Lattice must check).
- `Proposal`, `Candidate` and `CompletionResponse` derive `Debug` with formula
  text (F1). The README and the guide say never to format them, a snapshot or
  a host's deserialization error into a log; a `serde_json` error can quote
  its input.
- Every fixture is invented. No test, example or CI job reads the owner's
  notes. The owner evaluation (12.8) prints integers only and writes no file.
- `remove_origin` and `clear` drop every byte the store owns. Freed heap is
  not zeroed; swap, crash dumps and SSD remnants of a snapshot file are outside
  the library (**Assumed**, not checked).

## 9. Lattice integration (a guide; Lattice decides under its process)

T8 writes this as a "Memory" section of [the guide](lattice-integration.md),
with compiled backend snippets (a scratch crate with Lattice's denials, as M5
did). It also marks the guide's textarea sections out of date for CodeMirror
(F19) without rewriting them.

**Prerequisites.**

- The completion service of guide section 2.1, which Lattice has not built
  (F14). Memory plugs into it.
- **A math region while a formula is typed.** With Lattice's `$` rule an
  unclosed `$\int_0‸` is not math, nor is `$\int_0^\infty ‸$` (white space
  before the closing `$`), and Lattice does not auto-pair `$` (F16). Memory
  needs at least 4 evidence tokens already typed, so typing a new formula left
  to right, its main use, would almost never reach it: rows 11, 33 and 41 of
  section 11 end in a space and could never be asked in Lattice. Lattice needs
  `$` auto-pairing, or a completion-only lenient region around the caret (the
  renderer's rule unchanged), before memory is worth turning on there (Q4).

What Lattice must do:

1. **Setting.** `mathMemory: bool` in `Settings`, default off (F20, Q1), with a
   sentence saying that formulas are copied from notes into memory on this
   device only. Turning it off calls `clear` and deletes the file.
2. **Owner.** The `math_completion` service owns the `SharedMemory` and builds
   its engine with `.with_provider(Box::new(memory.provider()))` (one owner,
   F18).
3. **Feeding.** The frontend extracts formulas with the editor's own Markdown
   parser (the `InlineMath` nodes of `editor/language.ts`), so memory and
   renderer share one `$` rule (F16), and later from LaTeX blocks. An
   unfocused block has no editor view (F19), so extraction runs the parser on
   the block's text without a view (**Assumed** possible with Lezer's
   `parser.parse`), the same code for a focused block. It sends one block at a
   time to a new command (for example
   `remember_math { noteId, blockId, formulas }`):
   - when a block loses focus, not on each keystroke, so half-typed formulas
     are never learned;
   - when a note is opened, for all its text blocks, in idle time;
   - when a deferred block delete becomes final (with an empty list).

   The backend maps `noteId` to the `file_id` and calls
   `set_origin("<file_id>/<block_id>", ...)`. Only live blocks: never history
   snapshots or comments. `max_formula_bytes` (2,000 bytes) is stricter than
   the renderer's 2,000 UTF-16 units for non-ASCII formulas, which are then
   skipped: on the safe side.

4. **Accept.** The guide's `MathCandidate` gains `source` and `data` (F21);
   accepting a memory candidate calls a command that parses `data` with
   `FormulaId::from_data` and calls `accepted`.
5. **Vault switch.** Where `set_vault` runs (F17), save the old memory if
   persisted, then `replace` it with the new vault's (restored or empty). One
   vault's formulas never show in another.
6. **Persistence (if Q2 is yes).** One file per vault in app data, for example
   `<data_dir>/math-memory/<vault_id>.json`, named by a new `AppPaths` method
   (F17), written with `platform/atomic_file.rs` a few seconds after a change
   and on exit, never inside the vault. A damaged or newer-version file is kept
   beside, memory starts empty and a warning is logged by kind (F18). "Clear"
   deletes it and any kept copies.

   **Reconcile, required with persistence.** Notes are deleted, renamed and
   synced outside the app (F17), and a persisted memory would otherwise keep
   their formulas for good, suggest them and hold `max_formulas` places
   (nothing is evicted, 6.2). Beside the snapshot the host keeps, per
   `file_id`, the note's file name and last-seen modification time (taken
   when it feeds the note). When a vault opens and whenever it lists notes, it
   calls `retain_origins` to drop every origin of a `file_id` whose file is
   gone or has changed since; those formulas come back when the note is
   opened. A renamed note is so forgotten until reopened. (**Assumed**: that
   the backend can read a file's modification time beside `list`.)

7. **Logs.** Counts only (`math_memory_saved records=...`). No `Debug` of
   candidates, requests or snapshots in logs; the guide's `#[derive(Debug)]` on
   `MathCandidate` should go or be hand-written (F21).
8. **Editor (recommendation, Q3).** Show an `Automatic` memory candidate as
   ghost text at the caret, not as a list row: a CodeMirror decoration, keys at
   `Prec.highest` that are active only while a ghost shows. Tab accepts (with
   no ghost, Tab indents as today, F19); Escape dismisses the ghost first;
   Enter never accepts it (`preselect` is false, M10). On `Invoked`
   (Ctrl+Space), memory rows come below the built-ins with their detail. No
   ghost during IME composition; stale responses are dropped; an accept is one
   undo step. A fill edit replaces closers such as the `}{}` of an accepted
   `\frac` snippet, so accepting one ends any active snippet fields.
9. **Math region.** See the prerequisite above (guide section 5.4, Q4).
   Lattice has no display math yet (F16), so rows 35 and 46 of section 11 are
   library behaviour only.
10. **Closed notes.** Without a vault scan, memory grows as notes are opened.
    A scan of closed notes is not part of M8.

## 10. Tauri plugin, WASM, LSP and CLI

| Host                  | M8                        | Reason                                                                                                                                                                 |
| --------------------- | ------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `tauri-plugin-katex`  | No code; a README example | `Builder::provider` exists (F22). The app keeps its `SharedMemory` clone and exposes its own commands to feed it. The plugin keeps its own workspace and Rust version. |
| `katex-complete-wasm` | Not exposed               | The crate must build for `wasm32-unknown-unknown` (a CI lint line, T8). `setOrigin`, `snapshot` and `restore` bindings can be added later without breaking anything.   |
| `katex-lsp`           | Not exposed               | No consent or persistence story for editors, and the server never handles document text outside a request. Session memory from open documents could come later.        |
| `katex-complete-cli`  | No change                 | The oracle and evaluation examples (section 12) cover the checks; a `--memory` flag for hand trials is later.                                                          |

## 11. Expected results

Memory, all invented. Ticks grow with the row number; origins and accepts as
given. The engine has the default config unless said; "inline" and
"automatic" unless said. `‸` is the cursor. Scores follow M9. These are
designed by hand and are **Assumed** until they are fixtures in
`rust/fixtures/complete/memory.jsonl`; the last column says where the judge's
probe ran the same proposal through the real engine.

| Id  | Record                                                                | Origins | Accepted |
| --- | --------------------------------------------------------------------- | ------- | -------- |
| R1  | `E = mc^2`                                                            | 1       | 0        |
| R2  | `\int_0^1 x^n \, dx = \frac{1}{n+1}`                                  | 3       | 2        |
| R3  | `\int_0^\infty e^{-x^2} dx = \frac{\sqrt{\pi}}{2}`                    | 1       | 0        |
| R4  | `\sigma(x) = \frac{1}{1 + e^{-x}}`                                    | 2       | 0        |
| R5  | `\frac{\partial L}{\partial w_i} = \sum_{j} (y_j - \hat{y}_j) x_{ij}` | 1       | 0        |
| R6  | `\frac{\partial L}{\partial b} = \sum_{j} (y_j - \hat{y}_j)`          | 1       | 0        |
| R7  | `x^2 + y^2 = r^2`                                                     | 1       | 0        |
| R8  | `\sum_{i=1}^{n} i = \frac{n(n+1)}{2}`                                 | 1       | 0        |
| R9  | `\mathbb{E}_{x \sim p}[f(x)]`                                         | 1       | 0        |
| R10 | `\text{if } x > 0`                                                    | 1       | 0        |
| R11 | `\begin{align} a &= b \\ c &= d \end{align}`                          | 1       | 0        |
| R12 | `\RR^n \times \RR^m`                                                  | 1       | 0        |
| R13 | `\frac{ab}{c} + \sqrt{d}`                                             | 1       | 0        |

| #   | Memory                                                 | Source, mode, trigger                           | Expected memory candidates (replaced range: text, score)                                              | Probe                            |
| --- | ------------------------------------------------------ | ----------------------------------------------- | ----------------------------------------------------------------------------------------------------- | -------------------------------- |
| 1   | R1-R13                                                 | `E = ‸`                                         | none (evidence 2)                                                                                     |                                  |
| 2   | R1-R13                                                 | `E = mc‸`                                       | `6..6`: `^2`, 0.73                                                                                    | engine accepts                   |
| 3   | R1-R13                                                 | `E=mc‸`                                         | `4..4`: `^2` (spacing ignored)                                                                        |                                  |
| 4   | R1-R13                                                 | `E = m‸`                                        | none (evidence 3)                                                                                     |                                  |
| 5   | R1-R13                                                 | `E = m‸`, invoked                               | `5..5`: `c^2`                                                                                         |                                  |
| 6   | R1-R13                                                 | `E = mc^‸`, invoked                             | none (adds 1 token)                                                                                   |                                  |
| 7   | R1-R13                                                 | `\int_0‸`                                       | `6..6`: `^1 x^n \, dx = \frac{1}{n+1}`, 0.81 (R2: more origins)                                       | engine accepts                   |
| 8   | R1-R13                                                 | `\int_0‸`, invoked                              | R2 as row 7, 0.81; then `^\infty e^{-x^2} dx = \frac{\sqrt{\pi}}{2}`, 0.725 (rank step)               | engine accepts both (fixer)      |
| 9   | R1-R13                                                 | `\int_0^‸`                                      | `7..7`: `1 x^n \, dx = \frac{1}{n+1}`, 0.81, after the built-in `{}` (0.95)                           | similar case (`x^‸`) accepts     |
| 10  | R1-R13                                                 | `\int_0^\infty‸`                                | none (a word is typed); the engine's list is empty (F5)                                               | empty list (skeptic, fixer)      |
| 11  | R1-R13                                                 | `\int_0^\infty ‸`                               | `14..14`: `e^{-x^2} dx = \frac{\sqrt{\pi}}{2}` (no leading space)                                     |                                  |
| 12  | R1-R13                                                 | `\sigma(‸`                                      | none (evidence 3)                                                                                     |                                  |
| 13  | R1-R13                                                 | `\sigma(x‸`                                     | `8..8`: `) = \frac{1}{1 + e^{-x}}`, 0.75                                                              | engine accepts                   |
| 14  | R1-R13                                                 | `\sigma(z‸`                                     | none                                                                                                  |                                  |
| 15  | R1-R13                                                 | `\sigma(x‸)` (auto-paired)                      | fill, `8..9`: `) = \frac{1}{1 + e^{-x}}`, 0.75                                                        | engine accepts (fixer)           |
| 16  | R1-R13                                                 | `\frac{\partial L}{\partial ‸`                  | `27..27`: `b} = \sum_{j} (y_j - \hat{y}_j)` (R6, newer than R5)                                       | engine accepts                   |
| 17  | R1-R13                                                 | `\frac{\partial L}{\partial w‸`                 | `28..28`: `_i} = \sum_{j} (y_j - \hat{y}_j) x_{ij}`                                                   |                                  |
| 18  | R1-R13                                                 | `\frac{\partial L}{\partial‸`                   | none; the engine's list is empty (F5)                                                                 | empty list (skeptic, fixer)      |
| 19  | R1-R13                                                 | `\frac{\partial L}{\partial‸`, invoked          | after `\partial` (0.98): `18..26`: `\partial b} = \sum_{j} (y_j - \hat{y}_j)`, 0.69; then R5's, 0.685 | engine accepts (at 0.75)         |
| 20  | R1-R13                                                 | `\frac{\partial L‸}{}` (snippet braces)         | fill, `16..19`: `}{\partial b} = \sum_{j} (y_j - \hat{y}_j)`                                          | engine accepts                   |
| 21  | R1-R13                                                 | `\sum_{i=1‸}^{}`                                | fill, `9..13`: `}^{n} i = \frac{n(n+1)}{2}`, 0.73                                                     | engine accepts (skeptic, fixer)  |
| 22  | R1-R13                                                 | `\frac{ab‸}` (auto-paired)                      | fill, `8..9`: `}{c} + \sqrt{d}`; the result is R13, caret at its end                                  | engine accepts (fixer)           |
| 23  | R1-R13                                                 | `\mathbb{E}_{x \sim p}‸`                        | `21..21`: `[f(x)]`                                                                                    |                                  |
| 24  | R1-R13                                                 | `\mathbb{E}_{x \sim p}[‸]`                      | fill, `22..23`: `f(x)]`                                                                               | engine accepts (fixer)           |
| 25  | R1-R13                                                 | `x^2‸`                                          | none (evidence 3)                                                                                     |                                  |
| 26  | R1-R13                                                 | `x^2+‸`                                         | `4..4`: ` y^2 = r^2`                                                                                  | engine accepts                   |
| 27  | R1-R13                                                 | `x^{2}+‸`                                       | none (`x^{2}` and `x^2` differ in v1)                                                                 |                                  |
| 28  | R1-R13 and `x^2+y^2=r^2` (newer)                       | `x^2+‸`                                         | `4..4`: `y^2=r^2` only (one proposal per key, newest spelling)                                        |                                  |
| 29  | R1-R13                                                 | `E = mc‸ + 1`                                   | none (the tail is not the record's end); the engine alone would accept `^2`                           | engine accepts `^2`              |
| 30  | R1-R13                                                 | `x % E = mc‸`                                   | none (comment; the provider is not called)                                                            | provider not called              |
| 31  | R1-R13                                                 | `E = mc` with selection `4..6`                  | none (selection)                                                                                      |                                  |
| 32  | R1-R13                                                 | `x^‸`                                           | none (evidence 2); the built-in `{}` stays                                                            |                                  |
| 33  | R1-R13                                                 | `\text{if ‸`                                    | `9..9`: `} x > 0` (text-mode space matched)                                                           |                                  |
| 34  | R1-R13                                                 | `\text{if‸`                                     | `8..8`: ` } x > 0`                                                                                    |                                  |
| 35  | R1-R13                                                 | `\begin{align} a‸`, display                     | `15..15`: ` &= b \\ c &= d \end{align}`                                                               | similar case (`aligned`) accepts |
| 36  | R1-R13                                                 | `\begin{align} a‸`, inline                      | none (`check` refuses a display-only environment)                                                     | engine refuses `align` inline    |
| 37  | R1-R13                                                 | `\RR^n ‸`                                       | none (`\RR` unknown; `check` refuses)                                                                 |                                  |
| 38  | R1-R13, engine macro `\RR` = `\mathbb{R}`              | `\RR^n ‸`                                       | `6..6`: `\times \RR^m`                                                                                |                                  |
| 39  | R1-R13                                                 | empty, invoked                                  | `0..0`: R2 (0.81), R4 (0.745), R13 (0.72), from the order index; R12 and R11 fail `check`             |                                  |
| 40  | R1-R13                                                 | empty, automatic                                | none                                                                                                  |                                  |
| 41  | R1-R13                                                 | `\frac{\partial L}{\partial b} = ‸`             | `32..32`: `\sum_{j} (y_j - \hat{y}_j)`                                                                |                                  |
| 42  | `a + b + \href{x}{y}`                                  | `a + b + ‸`                                     | none (the engine blocks `\href`)                                                                      | engine refuses (`\href`)         |
| 43  | `\gdef\RR{\mathbb{R}} \RR` set                         | `\gdef‸`, invoked                               | none; `Ingest.definition` = 1, nothing stored                                                         |                                  |
| 44  | `a + b % note` set                                     | `a + b‸`, invoked                               | none; `Ingest.comment` = 1                                                                            |                                  |
| 45  | `\begin{aligned} p &= q \\⏎ r &= s \end{aligned}`      | `\begin{aligned} p‸`, inline                    | none (a newline in inline mode)                                                                       |                                  |
| 46  | as row 45                                              | `\begin{aligned} p‸`, display                   | `17..17`: ` &= q \\⏎ r &= s \end{aligned}`                                                            |                                  |
| 47  | R1-R13, then `remove_origin` of R1's origin            | `E = mc‸`                                       | none                                                                                                  |                                  |
| 48  | R1-R13, then `clear()`                                 | `\sigma(x‸`                                     | none                                                                                                  |                                  |
| 49  | R1-R13, then `set_origin` of R7's origin with `[]`     | `x^2+‸`                                         | none                                                                                                  |                                  |
| 50  | R1-R13, R2's accept count 2 kept                       | R2's origin set again with R2 and a new formula | `\int_0‸` still gives R2 at 0.81 (counts survive)                                                     |                                  |
| 51  | R1-R13 and `a + 2\alpha b`                             | `a + ‸b`, invoked                               | suffix, `4..4`: `2\alpha ` (the space before the suffix kept, 6.5), 0.73                              |                                  |
| 52  | R1-R13, then a fresh `Memory` restored from a snapshot | an accept with a `data` id of the old memory    | `accepted` returns false (another epoch, M11)                                                         |                                  |

`⏎` is a newline. Rows 35 and 46 are display math, which Lattice does not
have yet (F16). In every row with
candidates, `preselect` is false. Rows 9
and 19 name the built-ins that come first; in the other rows with candidates
the memory candidates are the only ones (`close` is a separate field).

## 12. Test plan

All data is synthetic. Gates: fmt, clippy pedantic `-D warnings`, `cargo test`
on stable and `cargo +1.85 test --workspace --locked`,
`cargo test -p katex-complete-memory --all-features` (no member turns the
crate's `serde` on, F22), and the WASM lint. A run without `serde` still
compiles: `tests/snapshot.rs` is declared with `required-features = ["serde"]`
and is skipped without a message, while P7, the short snapshot fuzz test and
the snapshot privacy test show as ignored. Among others, the
unit tests `restore_record_applies_the_rules_and_merges` and
`header_debug_holds_no_text` and the long test
`many_random_snapshot_files_do_not_panic` are left out too; `tests/fixtures.rs`
fills a fresh memory in place of restoring.

### 12.1 Unit tests (in their modules)

Keys (math and text spaces, `\verb`, a `%` in `\url`, control-space forms,
astral characters, combining marks, CRLF), evidence, every ingest rule and
`Ingest` count, origin replace and remove (counts survive, orphans removed, no
orphan index entries), tail classification, cutting and white space, the
order of 6.7 and the order index, confidence and its rank step,
`FormulaId::from_data`, ids of another epoch refused by `accepted`, `try_read`
contention offering nothing, and a panic inside a `write` closure leaving an
empty memory and no poison.

### 12.2 Fixtures (`rust/fixtures/complete/memory.jsonl`, `MEM:tests/fixtures.rs`)

One line per row of section 11: memory (records with origins and accepts),
source with a marked cursor, mode, trigger, engine macros, and the expected
memory candidates (range, text, score) or none, plus `preselect`. Run through
`Engine::complete` with a `MemoryProvider`, UTF-8 and UTF-16.

### 12.3 Properties (`MEM:tests/properties.rs`)

Over a seeded generator (catalog-built formulas in families with shared
prefixes, repeats, spacing variants, text mode, environments, host macros,
near-limit lengths) and the committed corpus, at every character boundary,
with the suffix dropped, kept and replaced by fill tokens, and with
auto-paired `)`, `]` and `}` tails. Responses are compared with each memory
candidate's `data` replaced by the text of the record it names, since ids
depend on insertion order and epoch:

| P   | Property                                                                                                                                       |
| --- | ---------------------------------------------------------------------------------------------------------------------------------------------- |
| P1  | Applying any memory candidate gives a source that `check` accepts and whose key is a stored key                                                |
| P2  | Text outside the replaced range is unchanged, and the new text starts with the replaced typed text                                             |
| P3  | No response preselects a memory candidate                                                                                                      |
| P4  | An empty memory gives responses identical to an engine without the provider, over `ranking.jsonl` (M4)                                         |
| P5  | After `remove_origin` or `clear`, no candidate, label or count reveals that origin's canary formula                                            |
| P6  | Insertion order of origins does not change any response, except where two records tie on origins and accepts (recency then decides, by design) |
| P7  | `snapshot` then `restore` gives identical responses, and `snapshot` of the restored memory gives the same bytes                                |

### 12.4 KaTeX oracle

`MEM:examples/oracle.rs` loads, as memory, every corpus formula that KaTeX
renders in its mode (one origin per corpus line), then cuts each formula at
every token boundary with the suffix dropped, kept, and replaced by its fill
tokens, in both modes, `Automatic` and `Invoked`, and writes each memory
candidate in the line format of `KC:../examples/completions.rs`.
`rust/oracle/completion-check.mjs` gets `--producer memory`. The script first
renders each corpus formula under both strictness settings and gives the
producer those that render under both, so memory and check agree on
strictness. Besides the formula's own prefix, the producer types each cut
again with the white space between math tokens removed and with a space
added between tokens, so that results differ from records in spacing. Each
output line names the record its candidate came from. The script renders
every candidate with KaTeX 0.19.1, `throwOnError: true` and KaTeX's default
`maxExpand`, under both strictness settings: the existing O1 and O2 checks
(`trust: false`, as for the corpus filter), plus **O3: KaTeX's HTML for the edited source equals its HTML
for the record**. O3 renders with `trust: true`, since untrusted KaTeX drops
a URL's address; this only builds a string. The memory also holds two invented
URL formulas. O3 is what tests the key: a key that drops white space KaTeX keeps (for
example in a URL argument such as `\url{a b}`, which the self-test case "O3,
white space in a URL" in the script checks) gives a result that renders but
differs. `\url` is blocked, so no candidate inserts it, and the two URL
formulas only test cuts after `\url{…}`. Gate: zero
failures not covered by `oracle-allow.jsonl`; run in CI as
`npm run oracle:memory`.

### 12.5 Privacy

A canary string in every stored formula and origin key. Drive every ingest
refusal, capacity overflow, lock contention, a restore of each bad kind and
the proposal path; format every public type of the crate with `{:?}`; assert
the canary is absent (the engine's candidate types are excluded by design).

### 12.6 Robustness

No panic on arbitrary bytes as formulas, origins, snapshot texts and sources
(a seeded fuzz test, as `KC:../tests/engine_fuzz.rs`). `Send + Sync`
assertions; reads while a writer updates.

### 12.7 Bench (`MEM:benches/recall.rs`)

100, 1,000, 10,000 and 50,000 synthetic records, with a shared prefix such as
`\frac{`; `complete` at 200 and 4,000 characters. Budget 6.8; if missed,
lower the scan limit and record the numbers.

### 12.8 Owner-only counts evaluation

`rust/oracle/memory-notes.mjs`, run by the owner only, directly with
`node rust/oracle/memory-notes.mjs --folder <name>` (not through `npm run`,
whose banner would print the folder name). **Agents never run it and never
set its environment.** Its privacy rules are those of `rust/oracle/notes.mjs`:

- output is integers and closed identifiers only;
- `console.*` is silenced; errors are reported as type and code;
- the Rust child's stderr is dropped except a `panic at row N` number; only
  lines matching a closed pattern are read from it;
- **no report file at all**.

The extraction code moves from `notes.mjs` into `rust/oracle/notes-extract.mjs`
so both runs share one rule set; `oracle:notes:selftest` must still pass. The
script gives each file an integer index and pipes formulas to
`MEM:examples/memory_eval.rs`, which runs the real engine with a
`MemoryProvider`.

Two leave-one-out variants:

- **formula out**: hide one occurrence, keep other copies (a formula seen once
  can never be found; that count is printed as the ceiling);
- **file out**: hide every formula of the file (reuse across notes: the
  honest number).

For each hidden formula, type its first k characters, k in {2, 4, 8, 12, 20}
(down to a character boundary), with the cursor at the end, `Automatic` and
`Invoked`. Counts per variant, mode, trigger and k: eligible cuts; cuts with a
memory candidate; hit as the first memory candidate; hit within three; wrong
only; characters saved on hits; ingest refusals by reason; distinct spellings
and distinct keys, and how many more keys would merge if single-token braces
were dropped. **Safety counters that must be zero**: results that fail
`check`, results whose key is not a record's, preselected memory, panics. It
also prints ingest time and latency percentiles, and exits 1 on a non-zero
safety counter.

`rust/oracle/memory-notes-selftest.mjs` runs it on a synthetic folder full of
canaries, in a temporary directory, and asserts that stdout and stderr hold
none, also when the child crashes or forges lines (as
`notes-selftest.mjs` does). It runs in CI as `npm run memory:eval:selftest`.

The results decide v2: anchors after `=`, brace normalisation, the evidence
threshold and the weights.

## 13. Out of scope (later)

- `forget` of one formula with a block list; origin-less records.
- Matching after a relation, `&` or `\\`; "contains" search; fuzzy matching.
- Brace normalisation (`x^{2}` = `x^2`); trailing punctuation folding.
- Same-note boost (needs per-request host data the trait lacks, F1).
- A common-prefix offer when several records diverge; partial accept by chunk.
- Learned tab stops; personal ranking of catalog commands.
- `\right` and `\end{name}` as fill tokens.
- A vault scan of closed notes; recall in `katex-lsp`; WASM and CLI bindings.

## 14. Risks and what is Assumed

- **Lattice's `$` rule** keeps a formula being typed out of math (F16), so
  memory is almost unreachable in Lattice until Q4 is settled (section 9,
  prerequisites).
- **Persisted memory without the reconcile step** of section 9 keeps the
  formulas of deleted and outside-edited notes for good.
- **Noise.** Memory now answers on plain letters, where the engine used to
  return nothing (F7). The evidence threshold and the one-proposal limit are
  the only guards; their value is untested until 12.8 (**Assumed**).
- **Weights** of M9 are untested.
- **Session-only memory** (if Q2 is no) is weak until notes are opened.
- **Snapshot** files are plaintext; erasure on SSDs is not guaranteed.
- **Panics in the core** can quote the source; hosts must not log panic
  payloads.
- **Cost at 50,000 records** with a common prefix: over budget in some cases
  (section 18); the scan limit biases toward low keys when it is hit with a
  short prefix (the empty formula uses the order index instead).
- **Lattice facts** are read at `cc83036` on a branch not yet merged to its
  main line; ADR-0026 is still Proposed.
- **Effort**: about 2 days of agent work as cut here (**Assumed**; M7's 14
  tasks took one day by `git log`). The weight is in T6, T7 (it changes the
  privacy-critical `notes.mjs`) and T8 (a Tauri scratch crate on a newer
  Rust). If it runs long, cut in this order: the KaTeX oracle (T6; P1 still
  checks with the Rust checker), the bench, `Invoked` partial-word matching,
  then the snapshot (T4; session-only then, against Q2's recommendation).

## 15. Open questions for the owner

| #   | Question                                                                                                                                                      | Recommendation                                                                                                                                                                                                                                                                  |
| --- | ------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Q1  | Should formula memory in Lattice be off until the user turns it on?                                                                                           | Off by default. Suggestions can show one note's formulas while another is on screen, for example when sharing the screen.                                                                                                                                                       |
| Q2  | Should Lattice keep memory across restarts, as a plaintext file per vault in app data, or rebuild it each session from the notes that are opened?             | Keep it, with the reconcile step of section 9 (step 6): without a vault scan a session-only memory knows little, and working copies already hold note text in app data (**Assumed** unencrypted). Without the reconcile step, a persisted memory keeps deleted notes' formulas. |
| Q3  | In Lattice, should a memory suggestion appear as ghost text at the caret (Tab accepts) or as a row in the completion list?                                    | Ghost text while typing; list rows on Ctrl+Space.                                                                                                                                                                                                                               |
| Q4  | Lattice's `$` rule hides a formula while it is typed (F16). Should Lattice auto-pair `$`, or find a lenient math region around the caret for completion only? | Both: auto-pair `$` so the common case is math at once, and a completion-only region (from an unclosed `$` to the caret, white space before the closing `$` allowed) for the rest. The renderer's rule stays. Without one of them memory is not worth turning on in Lattice.    |

## 16. Judge's and skeptic's checks

Scratch: `m8-design/judge/` in the session scratchpad, a probe crate with a
path dependency on `katex-complete` at `c4d9d59`, built in `rust/target`
(release). Its provider recorded the context and proposed fixed `Memory`
proposals; the cases and results are F2-F10.

What was verified, and how:

- Engine, by the probe: providers called on plain letters, digits in scripts,
  `Script` and empty formulas, on `Automatic`; not in comments; context kinds
  and replaced ranges; a range before `context.replace` refused; half formulas
  accepted; duplicated closers refused; suffix insertion before an
  auto-paired `}` accepted; fill accepted (F4; the judge's refusals were its
  own offset errors, see below); `preselect` true
  for a memory candidate first; scores; `align`, `\href` and `\def` under both
  definition settings; timings.
- Engine, by reading: `CandidateProvider`, `CompletionContext`, `Proposal` and
  its builders, `accepts_proposal`, `rank::proposal`, `rank::preselect`,
  `complete_with`, `locate` and the gate, the public grammar API of F11.
- Repository: the plan's M8 row, architecture line and the 32,629 count; the
  TypeScript memory lines of F13; ADR 0005; the guide's `MathCandidate`; the
  plugin's `Builder::provider`; the CI lines; `notes.mjs` exports nothing.
- Lattice (read only; HEAD and branch read with `git rev-parse` and
  `git branch`, the editor-core files with `git show`): every L: citation in
  F14-F20, re-read at `cc83036` by the skeptic and the fixer.

Where the reports were wrong or incomplete:

- feel: its fill row `\sum_{i=1‸}^{}` is accepted by the engine (F4). Its
  `recall` field was not needed (M10, M11).
- correctness: right that the validator accepts half formulas (F3) and that a
  memory candidate can be preselected (F6); both confirmed.
- api: right that the 0.35 cap keeps `\alpha` above memory (0.69 against
  0.835), but rare commands (band 0.50) still fall below memory, so the core
  change (M10) is needed as well.
- inventory: its **Assumed** "definitions under `Refuse` are rejected" is now
  verified (F9).

Skeptic review (at `c4d9d59`, its own probe in `m8-design/skeptic/`) and the
fixer's re-checks (probe in `m8-design/fixer/probe`, release build):

- The judge's "fill refused" cases put the cursor one byte past the
  intended place, so each range ended past the source; with correct offsets
  the engine accepts all four, and the judge's offsets still reproduce the
  refusal. F4, M8, rows 21, 22, 24 and 15 and section 14 were corrected; the
  judge's summary line that fill-mode edits are refused is withdrawn.
- P6 and P7 could not hold with ids and recency from insertion order: the
  properties now compare `data` by record and except recency ties (12.3).
- A persisted memory never learned of deleted or outside-edited notes:
  section 9 step 6 adds the reconcile step, Q2 says it is required.
- Lattice's `$` rule is now a prerequisite and Q4, not a "consider".
- Smaller fixes: rows 10 and 18 (empty lists), F3 (`)` duplicated), fill
  before suffix and `)` as a fill token, suffix white space and overlap
  (6.4, 6.5), the "adds 2 tokens" rule (6.5), the rank step (6.7), the order
  index for an empty formula, epochs in ids, sorted snapshots, CI's
  `--all-features` run, `SnapshotHeader`, clearing on a poisoned lock, O3 as
  HTML equality with spacing variants, the cut order and T3's rule, and three
  points in section 9 (parser without a view, snippet fields, bytes against
  UTF-16 units).

Not checked (all **Assumed**): that `libsqlite3-sys`'s `links` forbids two
versions in one graph; FTS5's tokenizer behaviour on `\`; that bundled SQLite
is hard on `wasm32-unknown-unknown`; that `std::time::Instant` panics on
`wasm32-unknown-unknown`; Lattice's release `panic` setting; that Shift+Delete,
ghost decorations and the preview behave in WebView2; Lattice's plans for a
vault scan; the shape of a text block's data in Lattice's registry; whether
Lattice's working copies are encrypted; RAM and latency at 50,000 records
(both measured since, section 18); that KaTeX keeps white space in raw string
arguments; that Lezer's parser can run on a block without a view; that Lattice
can read a note's modification time beside `list`; that `AtomicU32` is
available on `wasm32-unknown-unknown`; that
the expected results of section 11 hold, except the probe column.

## 17. Tasks

Tasks in a wave own disjoint files. Cargo runs from PowerShell, one build at a
time in `rust/target`. "Gates" as in section 12. Paths in the crate are under
`MEM:`.

**Owner steps**, which no agent task waits on: run 12.8 on the notes and
report the counts; push the branch and see CI green; Q1-Q4. M8 is marked done
in the plan after CI is green; the evaluation and the Lattice wiring follow.

| Task                                | Owned files                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        | Done when                                                                                                                                                                                                                                                       | Depends    |
| ----------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------- |
| T1 Core: never preselect memory     | `KC:engine/mod.rs` (or `KC:engine/rank.rs`), `rust/crates/katex-complete/tests/memory_preselect.rs`                                                                                                                                                                                                                                                                                                                                                                                                | a memory proposal ranked first gives `preselect: false`; every existing test, ranking fixture and golden file is unchanged; gates green                                                                                                                         | -          |
| T2 Crate, keys and store            | `Cargo.toml`, `src/lib.rs`, `src/key.rs`, `src/store.rs`, stubs of `src/recall.rs`, `src/shared.rs`, `src/snapshot.rs`, `rust/Cargo.lock`                                                                                                                                                                                                                                                                                                                                                          | builds on 1.85 with `--locked` and for `wasm32-unknown-unknown`; the lints of section 4; unit tests of 12.1 for keys, ingest and origins pass; redacting `Debug`; gates green                                                                                   | -          |
| T3 Recall and provider              | `src/recall.rs`, `src/shared.rs`, `rust/fixtures/complete/memory.jsonl`, `tests/fixtures.rs`                                                                                                                                                                                                                                                                                                                                                                                                       | every row of section 11 passes in UTF-8 and UTF-16; a row the engine disproves is changed only with the reason in the fixture and in this file's results section, and the orchestrator reviews each such change before commit; contention test passes           | T1, T2     |
| T4 Snapshot                         | `src/snapshot.rs`, `tests/snapshot.rs`, `tests/golden/snapshot-v1.json`                                                                                                                                                                                                                                                                                                                                                                                                                            | round trip, golden file (sorted), wrong format, newer version refused through `SnapshotHeader` also when its fields changed, limits re-applied on restore, a new epoch on restore; errors hold no text; `tests/snapshot.rs` has `required-features = ["serde"]` | T2         |
| T5 Properties, privacy, fuzz, bench | `tests/properties.rs`, `tests/privacy.rs`, `tests/fuzz.rs`, `benches/recall.rs`                                                                                                                                                                                                                                                                                                                                                                                                                    | P1-P7 pass; the canary test passes; fuzz finds no panic; bench numbers recorded against 6.8                                                                                                                                                                     | T3, T4     |
| T6 KaTeX oracle                     | `examples/oracle.rs`, `rust/oracle/completion-check.mjs`                                                                                                                                                                                                                                                                                                                                                                                                                                           | `node rust/oracle/completion-check.mjs --producer memory` reports zero uncovered failures with O3; the default producer's run is unchanged                                                                                                                      | T3         |
| T7 Owner evaluation                 | `examples/memory_eval.rs`, `rust/oracle/notes-extract.mjs`, `rust/oracle/notes.mjs` (imports only), `rust/oracle/memory-notes.mjs`, `rust/oracle/memory-notes-selftest.mjs`                                                                                                                                                                                                                                                                                                                        | the selftest passes on its synthetic folder, crash and forged-line cases included; `notes-selftest.mjs` still passes; the exact owner command is written in the crate README. The real run is not made                                                          | T3         |
| T8 Docs and wiring                  | `README.md` of the crate, `docs/lattice-integration.md` (memory section with the math-region prerequisite and the reconcile step, CodeMirror note), `docs/rust-engine-plan.md` (architecture line, M8 row), `rust/crates/tauri-plugin-katex/README.md` (example), `rust/README.md`, `package.json` (`oracle:memory`, `memory:eval:selftest`), `.github/workflows/katex-rust.yml` (WASM lint line, `cargo test -p katex-complete-memory --all-features`, both scripts), this file (results section) | the guide's backend snippets compile in a scratch crate with Lattice's denials; the plan says what M8 delivers here and that Lattice's part is its own; CI configuration lists the new steps                                                                    | T5, T6, T7 |

Waves: (1) T1, T2; (2) T3, T4; (3) T5, T6, T7; (4) T8. Estimated total about
2 days (**Assumed**); the cut order is in section 14.

## 18. Results

### T3: recall and provider

All 52 rows of section 11 pass through the real engine in UTF-8 and UTF-16
(`rust/fixtures/complete/memory.jsonl`, `MEM:tests/fixtures.rs`). The engine
disproved no row, and no expected range, text or score was changed. Two rows
were added for offsets that differ between the encodings. Scores that the
table leaves out follow 6.7.

Notes on the rows and choices where section 6 is silent:

- Row 39: R12 and R11 are older than R13, the third candidate, so they are not
  reached; the row does not show that they fail `check`.
- Row 52 restores from a snapshot when `serde` is on, and fills a fresh memory
  again when it is off.
- The 16 probes (6.7) are the best 16 of the records that have a token to add
  and fit the tail mode. The inline and "adds 2 tokens" rules apply within
  them.
- A key counts as taken only when a spelling of it is proposed, so a spelling
  that fails (a newline in inline mode) leaves its turn to the next.
- A tail with no key tokens that is not white space (a comment) is in no tail
  mode.
- A fill group is exactly `{}` or `[]`, white space aside: `{{}}` is not fill.
- The 8,000 bytes are counted on each result before its key and `check`.
- An empty formula with text after the cursor still reads the order index, and
  takes the first 16 records there that fit the tail, among at most 4,096.
- Added to M13: the provider also offers nothing while a `write` or `replace`
  waits for the lock. Without this, completions on 4 threads kept a write
  waiting for up to 0.8 s (p99 under 1 ms with it).
- Fixed after M8 (6.4): fill replaced closers that the record did not have, so
  `\sigma(x‸))` lost the second `)`. Unit tests in `MEM:src/recall.rs` and
  property P2 in `MEM:tests/properties.rs` cover it.
- 6.8 is missed in some cases; see the bench below.

### T1 to T7 and T8: state on 2026-12-30

M8 is built. CI passed at `0753b4a` and later at `50322e8`. Q1-Q4 are open,
and no counts of the notes evaluation (12.8) are recorded here. Sections 1 to
17 are the design as written; where the code differs, this section holds.

**Settled before the push.**

- The key keeps the white space that KaTeX reads (6.1); without that,
  `npm run oracle:memory` failed O3.
- Recall skips a record whose inserted text has a command that the engine
  refuses (a blocked one such as `\href`), so that it takes no proposal's place.
- `Memory::with_key_prefix` reads a bounded range of the key index.
- `MEM:Cargo.toml` declares the `recall` bench with `harness = false`.

**Literal `%` and blocked commands.** Recall looks for blocked commands by
lexing the inserted text with `%` as a comment. A report that a literal `%`
could hide one did not reproduce, so the code is unchanged. In the key grammar
`%` is a comment in the argument of `\message`, so such a record is never kept.
The commands whose arguments read `%` as a character are all blocked, so in a
record one is seen before the `%`; and the engine gives no context inside such
an argument, so no inserted text starts there. The unit test
`a_literal_percent_needs_no_literal_lexing` covers the two facts about `%`. A
new command that reads a literal argument and is not blocked would need recall
to lex with `lex_mode`.

**Bench (6.8), 2026-12-30, release, 2,000 calls a case.** After the bounded
range in `Memory::with_key_prefix` and the fill rule of 6.4, on one Windows 11
laptop with rustc 1.101, not idle. p99 in ms, `Automatic` / `Invoked`, over one
to three runs; other runs have differed by up to twice:

| Case                                          | p99                   | Budget |
| --------------------------------------------- | --------------------- | ------ |
| `hit/short`, 100 to 50,000 records            | 0.2-1.1 / 0.5-1.7     | 1      |
| `hit/200`, 100 to 50,000 records              | 0.2-1.0 / 0.6-1.4     | 1      |
| `miss/4000`, 100 to 50,000 records            | 4.8-9.1 / 4.7-5.7     | 5      |
| `fill/short`, 100 to 50,000 records           | 0.2-2.8 / 0.5-2.6     | 1      |
| `long/200`, 5,000 and 50,000 records          | 1.1-4.1 / 1.8-2.1     | 1      |
| `long/1856`, 5,000 records                    | 5.3-6.2 / 10.5-20.4   | 5      |
| `long_fill/200`, 5,000 records                | 1.2-1.4 / 2.3-2.6     | 1      |
| `long_fill/1856`, 5,000 records               | 7.8-8.1 / 12.8-13.8   | 5      |
| `short_fill`, 5,000 records of 200 bytes      | 1.2 / 2.4-3.0         | 1      |
| `short_fill`, 5,000 records of 1,856 bytes    | 5.5-5.9 / 12.2-12.5   | 1      |
| `no_fill`, 5,000 records of 200 bytes         | 0.9-1.1 / 0.9-1.0     | 1      |
| `no_fill`, 5,000 records of 1,856 bytes       | 5.1-5.4 / 5.1-5.7     | 1      |

`miss/200` and `hit/4000` are within budget. Before each record kept its
closers, recall read the records' keys, and `short_fill` and `no_fill` took 41
to 70 ms with records of 1,856 bytes.

**`MAX_SCAN` stays at 4,096: a recorded trade-off.** 12.7 says to lower the
scan limit on a miss. The scan is a cause: `Invoked hit/200` is within budget at
100 and 1,000 records and misses, by up to 0.4 ms, where thousands of records
are scanned. Trials at 1,024, made before the records kept their closers, met
the budget for `hit/200` at every size and for `long/200` on `Automatic` (0.6 to
0.8 ms), and brought `long/1856` on `Automatic` to 4.8 to 5.5 ms. They still
missed it for `long/200` and `long/1856` on `Invoked` (1.3 to 1.4 and 9.6 to
10.8 ms). The price of 1,024 is what is found: the scan reads in key order, so
with more records than the limit under one typed start, only those with the
lowest keys are seen, a quarter as many as now. 4,096 is kept for that, against
misses of under 1 ms on short sources. The owner may choose otherwise.

**RAM.** `MEM:examples/ram.rs` fills a memory with 50,000 made-up records of
about 100 bytes (4.9 MB of text), 50 to an origin. The process grew by 61 MB of
private bytes, about 1.2 KB a record, in two runs on Windows. Keeping each
record's closers is 6 MB of that.

**Long tests.** The four ignored tests of `MEM:tests/properties.rs` and
`MEM:tests/fuzz.rs` passed in release with `--all-features` on 2026-12-30, with
the closers kept: properties 114 s, fuzz 81 s on the same laptop.

**Where the code differs from the design.**

- Section 6.2: a comment is checked before the evidence; orphaned records are
  removed before new ones are added, so a replacement fits a full memory. A
  final control space is stored as `\ `.
- Section 7: `restore` counts each skipped text once and refuses version 0 as
  `NotAMemory`.
- Section 12.8: `KATEX_NOTES_TEST_*` switches serve the self-test, and a run
  with one set says that it is not a real run.

**T8.** The backend code of the Lattice guide (section 7) and the plugin
README's example were compiled in scratch crates; the guide's shell and
frontend parts were not. Two additions to section 9 of this design: the host
records a note's new modification time after its own writes (`note_written`),
and reconciles before it feeds an opened note. Without the first, Lattice's own
save would look like an outside change; without the second, feeding a changed
note would keep the origins of blocks removed from it. The notes and the
snapshot are one file.

**A trap for later work.** A scratch copy of the workspace that builds into
`rust/target` can leave artifacts that Cargo then takes for those of the real
tree; `cargo clean -p` did not remove them all. Give a copy its own target
folder.
