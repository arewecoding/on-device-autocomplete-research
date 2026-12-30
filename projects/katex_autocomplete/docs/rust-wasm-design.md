# M6 design: WASM build, npm package and the playground on Rust

Status: built, 2026-12-29 (results in section 16). Designed on branch
`rust-engine` at `911a398`. Builds on
[the plan](rust-engine-plan.md) (M6 row, D1-D7, "Lattice integration") and
[the M5 design](rust-tauri-design.md), whose plugin this design reuses. It
merges two design reports, one library-first and one playground-first, and a
judge's checks of both (section 15). Where they disagreed, the decisions say
which won and why.

**Goal (owner's words):** a small, light environment to try the Rust engine:
"WASM build; npm package with typings; the Svelte playground runs on it
instead of the TypeScript engine." Budget 1-2 days.

**Changes to the plan.** None to its scope. The plan's crate layout already
has `katex-complete-wasm`; it says "published to npm", but nothing is
published in M6 (names are open, D7). The request types that JavaScript hosts
use move from the Tauri plugin into the core, behind a feature (W3).

Note, 2026-12-31: the names were chosen on 2026-12-30. The npm package is
`katex-complete` and the plugin `tauri-plugin-katex-complete`; this design uses
the older names, and the folders kept theirs.

Paths are relative to `projects/katex_autocomplete/` unless they start with
`.github/` (repository root). "Measured" means section 15 (the judge's runs)
or a design report's run, which section 15 names; anything else that was not
run says **Assumed**. KB is 1,000 bytes.

## 1. Goals and non-goals

Goals:

1. `rust/crates/katex-complete-wasm`, a thin binding crate, and
   `@arewecoding/katex-complete-wasm`, a small typed ESM package that the
   playground, a later web build of Lattice (plan, "Fallback") and other tools
   can use.
2. A boundary that cannot drift silently: the same answers as the native
   library, UTF-16 positions by default (D3), coded errors, and typings
   checked against Rust and against the plugin's.
3. The Svelte playground runs the engine in the browser, synchronously, per
   keystroke, with honest per-call timing on screen. No server inference.
4. `npm ci && npm run playground` works on a fresh clone that has Rust and
   wasm-pack.

Non-goals: publishing (D7; every package stays `private`); a
`CandidateProvider` written in JavaScript; a Web Worker; a CodeMirror adapter;
the language server (M7); memory (M8); deploying the playground; any change to
engine behaviour; a Node build without a bundler beyond the `./node` subpath
that tests need.

## 2. Facts that drive the design

| #   | Fact                                                                                                                                                                                                                                                                                 | Source                                                                       |
| --- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ---------------------------------------------------------------------------- |
| F1  | The playground runs the TypeScript engine and the TypeScript `katex-lsp` on the server behind `POST /api/inspect`; every input, click, keyup and select is a request.                                                                                                              | `PlaygroundShell.svelte`, `src/lib/server/services/completion-service.ts`    |
| F2  | Its preview renders with `displayMode: true`, `strict: "error"`, `maxExpand: 100`. The Rust defaults are inline, `Strictness::Default` and 1,000 expansions (KaTeX's default).                                                                                                    | `completion-service.ts`; M5 F3, F4                                           |
| F3  | Today Tab and Enter always accept while the list is open, Shift+Tab accepts too (the handler ignores Shift), only the first tab stop is used, and the caret is otherwise guessed from the first `{}`. No Ctrl+Space, closer, preselect or wrap.                                    | `PlaygroundShell.svelte` (`handleKeydown`, `getCaretOffset`)                 |
| F4  | The core's request types default to `encoding: Utf8` and ignore unknown JSON fields. The plugin's DTOs default to UTF-16, refuse unknown fields, default `maxCandidates` to 5 and cap it at 50.                                                                                     | `engine/types.rs`; `tauri-plugin-katex/src/models.rs`                        |
| F5  | JSON from the library's serde, sent through a wasm build, equals the plugin's four golden files (complete, analyze, check, bad macro message). Scores keep the f32 text (`0.7638919`).                                                                                             | Section 15, `shapes.mjs`                                                     |
| F6  | Through `serde-wasm-bindgen` 0.6.5, scores widen (`0.9900000095367432`), an unknown request field is accepted despite `deny_unknown_fields`, `mode: undefined` is an error, and a lone surrogate is accepted.                                                                     | Section 15; both reports found the same                                      |
| F7  | Through `serde_json`, an unknown field is refused with its name, `mode: null` is refused, a lone surrogate is refused ("unexpected end of hex escape"), and cursors `-1`, `1.5`, `NaN` (stringified as `null`) and `1e12` are refused. `JSON.stringify` drops `undefined` fields. | Section 15                                                                   |
| F8  | wasm-opt 117, which wasm-pack 0.14.0 runs by default, fails ("Bulk memory operations require bulk memory") when the profile has `strip = true`. Strip removes the `target_features` section, so the features rustc enables by default (bulk memory among them) are undeclared: wasm-bindgen 0.2.131 warns about it and writes back only `+reference-types`. wasm-opt succeeds without strip, or with strip and explicit `--enable-*` flags. | Section 15 (both cases, 15.1); the library report blamed Rust 1.101          |
| F9  | Without a strip, wasm-opt shrinks the raw file but not the gzip one; with `strip = true` and no wasm-opt, gzip is the smallest at every opt level (table 15.1).                                                                                                                    | Section 15.1                                                                 |
| F10 | Under Vitest 4.1.7, the glue's default `init()` fails in both the node and jsdom environments ("fetch failed"); `initSync({ module: bytes })` works in both. Under jsdom, `new URL(x, import.meta.url)` becomes `http://localhost:3000/...` while `import.meta.url` stays `file:`. | Section 15; both reports                                                     |
| F11 | Under `vite dev`, SvelteKit 2.70.2 narrows `server.fs.allow` to `src`, `src/lib`, `src/routes`, `.svelte-kit` and the `node_modules` folders. A linked workspace package's glue loads (200) but its `.wasm` gets **403**. Adding the package's `wasm/` folder to `fs.allow` fixes it. | `@sveltejs/kit/src/exports/vite/index.js:304-313`; section 15 (browser run) |
| F12 | `vite build` under SvelteKit emits `_app/immutable/assets/katex_complete_bg.<hash>.wasm` from the glue's `new URL(..., import.meta.url)`, with no plugin. SSR with the glue imported but not initialized works.                                                                  | Section 15                                                                   |
| F13 | wasm-pack writes `*` into the output folder's `.gitignore`; `npm pack` then ships no `.wasm`. Deleting that file fixes it. A package-root `.gitignore` listing `/wasm/` does not drop it (`files` wins).                                                                          | Section 15; the library report                                               |
| F14 | A composite `tsc -b` project with `rootDir: src` may import `../wasm/katex_complete.js` (with its `.d.ts`) outside its `include`; the emitted `dist/index.js` keeps the relative path, which resolves because `dist/` and `wasm/` are siblings.                                  | Section 15                                                                   |
| F15 | A type file in the plugin's golden project that imports a file outside its `rootDir` fails with TS6059 under `noEmit`; with `rootDir` widened it passes and a planted drift fails.                                                                                                 | Section 15                                                                   |
| F16 | The TypeScript workspace workflow has no Rust toolchain. A past CI failure came from generated files that existed only locally.                                                                                                                                                    | `katex-engine-phase0.yml`; commit `911a398`                                  |
| F17 | `scripts/check-workspace-lint.mjs` checks an explicit list of packages (private, ESM, version `0.0.0-phase-7`); `scripts/check-format.mjs` checks an explicit list of files, `docs/README.md` among them.                                                                         | Those scripts                                                                |
| F18 | `cargo +1.85 check` of a wasm-bindgen crate over `katex-complete` passes on the host; wasm-bindgen 0.2.131 declares Rust 1.81. `unsafe_code = "forbid"` compiles with `#[wasm_bindgen]`.                                                                                           | Section 15; both reports                                                     |

## 3. Decisions

| #   | Decision                                                                                                                                                                                                       | Rejected, and why                                                                                                                                                                                                                                                                                                                                                                                       |
| --- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| W1  | `rust/crates/katex-complete-wasm` is a **member** of the 1.85 workspace, `publish = false`, `[lints] workspace = true`. Both reports agreed.                                                                   | **Its own workspace, like the plugin (K6)**: only needed when a dependency raises the MSRV; wasm-bindgen does not (F18), so the existing fmt, clippy, test and MSRV jobs cover it for free.                                                                                                                                                                                                             |
| W2  | **JSON strings** cross the boundary; Rust parses and writes them with `serde_json`. The library report won.                                                                                                    | **serde-wasm-bindgen** (the playground report's choice): about 10 KB gzip smaller (15.1), but widened scores, silently accepted unknown fields and `undefined` errors (F6); fixing them needs mirror structs with `Option` fields and a manual key check. JSON gives output equal to the CLI and the plugin (F5) and lets the plugin's DTOs be reused (W3). **tsify**: derives on the type itself, so the core would take a wasm dependency. |
| W3  | The JavaScript-facing request DTOs (`Complete`, `Analyze`, `Check`) and a new `EngineOptions` move from the plugin into the core, as `katex_complete::host`, behind a feature `host = ["serde"]`. The plugin and the wasm crate both use them. The library report won. | **A copy in the wasm crate** (the playground report): two sets of defaults (UTF-16, 5, cap 50) that the TypeScript drift checks cannot compare, since they see types, not defaults. Sharing works only because both adapters parse with `serde_json` (Tauri does too), which W2 makes true.                                                                                                              |
| W4  | `wasm-pack build --target web`. Both agreed.                                                                                                                                                                   | **`bundler`**: fails under Vitest ("ESM integration proposal for Wasm") and needs `vite-plugin-wasm`. **`nodejs`**: no browser. **`experimental-nodejs-module`**: not in wasm-pack 0.14.0.                                                                                                                                                                                                               |
| W5  | Profile `[profile.wasm]`: `opt-level = 3` (playground report), `lto = true`, `codegen-units = 1`, `panic = "abort"`, **`strip = true` and no wasm-opt** (`--no-opt`; library report). Measured 775 KB raw, 259 KB gzip, 202 KB brotli. wasm-bindgen warns that `target_features` is missing (F8) on every build; the warning is expected and accepted, and the build script passes it through. | **`opt-level = "s"`** (library): 43 KB smaller gzip, but `complete` about 30-40% slower at p50; at 4,000 characters its p99 reached 4.2-4.9 ms against the 5 ms budget on a loaded laptop (15.2). **wasm-opt on** (without strip, or with strip and `--enable-*` flags): 676-677 KB raw but 273 KB gzip, a binaryen download, and a feature list to maintain with strip (F8, F9). **`z`**: 2-8x slower (playground report).                                       |
| W6  | Build output is **not committed**. `scripts/build-wasm.mjs` builds it; `pre*` npm scripts call it; no `postinstall`, so `npm ci` needs no Rust. Both agreed.                                                  | **Commit the `.wasm`**: 775 KB per change, and it goes stale (F16 is the lesson). **A hash stamp to skip the build** (playground report): a warm `wasm-pack` run is about 1 s (15.3); not worth the code.                                                                                                                                                                                              |
| W7  | Package `packages/katex-complete-wasm`, name `@arewecoding/katex-complete-wasm` (placeholder until D7; now `katex-complete`), `private`, built by `tsc -b` into `dist/` like the other packages, with an explicit `./node` subpath and no conditional exports. | **`exports` pointing at `src/*.ts`** (playground report): no `.d.ts`, so it is not an npm package with typings, and it breaks the repository's pattern. **`@arewecoding/katex-complete`** (library) and **`@arewecoding/katex-wasm`** (playground): the first is one letter-group away from the legacy `katex-completion-*` packages; the crate's name is the least surprising placeholder. **A `node` export condition**: `svelteTesting` adds the `browser` condition under Vitest, so it would resolve wrongly (library report). |
| W8  | Typings are hand-written, copied from the plugin's guest bindings, and kept in step by: golden files written by a Rust test and type-checked as literals; a type-equality file in the plugin's golden project (F15); a Vitest that compares the TypeScript unions with the Rust enum variants. | **Generated types** (specta, tsify): see W2 and K11. **A same-text test of the two files** (playground report): forbids different doc comments and breaks on formatting; type equality checks what matters.                                                                                                                                                                                            |
| W9  | The playground runs everything in the browser on the main thread, with `export const ssr = false` (playground report). Its API routes, server service, client, contracts and the LSP panel are deleted; the TypeScript packages stay as the reference. Both agreed on deleting. | **A switch between TypeScript and Rust**: doubles the UI contract and the tests; git keeps the old page. **SSR kept** (library): it works (F12), but the page is all client state and `ssr = false` keeps a later `adapter-static` step small. **A Worker**: p99 is under 2 ms up to 2,000 characters in the browser (15.2); a worker would add async and stale responses and hide the real cost. |
| W10 | `apps/katex-playground/vite.config.ts` adds the package's `wasm/` folder to `server.fs.allow`. No `optimizeDeps.exclude`.                                                                                     | **Nothing** (library): 403 in `vite dev` (F11, measured). **`optimizeDeps.exclude`** (playground): a linked workspace package is not pre-bundled, and dev worked without it (15.4). An installed copy does need it (section 16.1; the package README says so).                                                                                                                                                         |
| W11 | The preview follows the toggles: Default gives KaTeX `strict: "ignore"` (the same accepted set as `"warn"`, M5 F3), Error gives `"error"`; `displayMode` follows Inline/Display; `maxExpand` stays KaTeX's 1,000; `trust: false`; `throwOnError: true`; a fresh `macros` object per render. Both agreed. | **Today's fixed settings** (F2): they disagree with the engine on every Default-only formula.                                                                                                                                                                                                                                                                                                          |
| W12 | Keyboard: Tab accepts whenever the list is open, Enter only on `preselect` or after arrow navigation, then Tab walks the tab stops (library report, and the Lattice guide's rule, M5 7.4); Ctrl+Enter applies the closer; text goes in with `document.execCommand("insertText")` (playground report). | **Tab accepts only on preselect, else walks stops** (playground): differs from VS Code and from the rule Lattice will follow. **Ctrl+]** for the closer: depends on the keyboard layout. **Assigning `value`**: breaks native undo.                                                                                                                                                                 |
| W13 | A Rust failure is thrown as the JSON string `{"code","message"}`; the wrapper turns it into `KatexError` with a code. Any other throw from the wasm call itself is a trap: `KatexError("crashed")`, and the module refuses every later call. | **`JsError`**: drops the code. **A panic hook crate**: size, and `panic = "abort"` traps anyway. **Reusing the instance after a trap**: its memory may be inconsistent (**Assumed** unsafe).                                                                                                                                                                                                       |

## 4. The core's `host` module (W3)

`rust/crates/katex-complete/Cargo.toml`: `host = ["serde"]`. New
`src/host.rs`, `pub mod host` behind `#[cfg(feature = "host")]` in `lib.rs`.
Moved from `tauri-plugin-katex/src/models.rs`, unchanged in behaviour except
for one type: `max_candidates` is a `u32`, not a `usize`, which is 32 bits on
`wasm32` and would make the wasm build refuse values the native plugin accepts.
Both now refuse 2^32 and over; smaller values are converted with
`usize::try_from(..).unwrap_or(usize::MAX)` and clamped. `host.rs` tests
`maxCandidates: 4294967296`.

```rust
/// The request of `complete` from a JavaScript host. Positions are UTF-16
/// unless `encoding` says otherwise; an unknown field is refused.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[non_exhaustive]
pub struct Complete { /* source, selection, encoding = utf16, mode, trigger,
                         maxCandidates: u32 = 5 (clamped to 50), macros */ }
pub struct Analyze { /* source, cursor: u32, encoding = utf16, mode, macros */ }
pub struct Check { /* source, encoding = utf16, mode, macros */ }

impl From<Complete> for CompletionRequest<'static> { /* as models.rs */ }
impl From<Analyze> for AnalyzeRequest<'static> { /* ... */ }
impl From<Check> for CheckRequest<'static> { /* ... */ }

/// What an engine is built with, from a JavaScript host.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields, default)]
#[non_exhaustive]
pub struct EngineOptions {
    pub strictness: Strictness,     // "default" (the default) | "error"
    pub definitions: Definitions,   // "allow" | "refuse"
    pub macros: Vec<Macro>,
}
impl From<EngineOptions> for EngineConfig { /* with_strictness, ... */ }
```

The names avoid the core's own `AnalyzeRequest` and `CheckRequest`. Errors
stay with each adapter: the plugin keeps its `Error` (Tauri reports bad
arguments itself), and the wasm crate has its own (section 5). The plugin's
`Cargo.toml` asks for `features = ["serde", "host"]`, deletes `models.rs` and
its unit tests move to `host.rs` (they test the DTOs, not Tauri). Its golden
files must not change.

## 5. The crate `katex-complete-wasm`

```text
rust/crates/katex-complete-wasm/
  Cargo.toml        crate-type ["cdylib", "rlib"]; katex-complete {features = ["host"]},
                    serde, serde_json, wasm-bindgen = "0.2" (Cargo.lock pins the CLI
                    version wasm-pack downloads)
  src/lib.rs        #[wasm_bindgen] shell only
  src/api.rs        plain Rust, natively testable: &str -> Result<String, ErrorBody>
  examples/parity.rs  JSONL requests on stdin, one response line each (section 9)
  tests/golden.rs   writes and compares packages/katex-complete-wasm/golden/
```

```rust
// api.rs
pub struct ErrorBody { pub code: &'static str, pub message: String } // Serialize
pub fn engine(options: &str) -> Result<Engine, ErrorBody>;             // host::EngineOptions
pub fn complete(engine: &Engine, request: &str) -> Result<String, ErrorBody>; // host::Complete
pub fn analyze(engine: &Engine, request: &str) -> Result<String, ErrorBody>;  // AnalysisReport
pub fn check(engine: &Engine, request: &str) -> Result<String, ErrorBody>;    // CheckResult

// lib.rs
#[wasm_bindgen]
pub struct WasmEngine(Engine);

#[wasm_bindgen]
impl WasmEngine {
    #[wasm_bindgen(constructor)]
    pub fn new(options: &str) -> Result<WasmEngine, JsValue>;
    pub fn complete(&self, request: &str) -> Result<String, JsValue>;
    pub fn analyze(&self, request: &str) -> Result<String, JsValue>;
    pub fn check(&self, request: &str) -> Result<String, JsValue>;
}

#[wasm_bindgen(js_name = katexVersion)]
pub fn katex_version() -> String; // KATEX_VERSION, "0.19.1"
```

- Codes from Rust: `invalidRequest` (any `serde_json` error, with its
  message, F7) and `invalidMacro` (`MacroError`). The error is thrown as
  `JsValue::from_str(&serde_json::to_string(&body))`.
- Responses are written with `serde_json::to_string` straight from the
  library types (never through `serde_json::Value`, which sorts fields).
- No panic hook, no `Instant`, no providers, no `lsp_snippet` export.
- `[package.metadata.wasm-pack.profile.custom] wasm-opt = false` as a second
  guard beside `--no-opt` (**Assumed** honoured for a custom profile; the
  script passes `--no-opt` regardless).

`rust/Cargo.toml` (profiles in a member are ignored; a custom one leaves the
CLI, benches and tests alone):

```toml
[profile.wasm]
inherits = "release"
opt-level = 3
lto = true
codegen-units = 1
panic = "abort"
# Strip drops target_features (F8): wasm-bindgen warns, and wasm-opt 117
# fails without --enable-* flags. wasm-pack is run with --no-opt.
strip = true
```

## 6. Build and size budget

`scripts/build-wasm.mjs` (Node only, no new dependency), from the project
root:

1. Check `cargo`, `wasm-pack --version` (0.14.x) and
   `rustup target list --installed` (`wasm32-unknown-unknown`); if one is
   missing, print the install command and exit 1. On Windows, tell the user to
   run it from PowerShell if `link.exe` is Git Bash's.
2. Run
   `wasm-pack build rust/crates/katex-complete-wasm --target web --profile wasm --no-opt --no-pack --out-dir <abs>/packages/katex-complete-wasm/wasm --out-name katex_complete -- --locked`.
3. Delete `wasm/.gitignore` (F13).
4. Fail if `katex_complete_bg.wasm` is over **850,000 bytes raw or 285,000
   bytes gzip** (zlib level 9). Measured: 775,116 and 258,985.
5. Print the sizes and the seconds.

wasm-pack's output is passed through, not parsed: the `target_features`
warning (F8) is expected and does not fail the build.

Measured times (section 15.3): cold build 51-57 s with crates downloaded,
unchanged rebuild about 1 s; target folder about 105-130 MB per profile.

Root `package.json`:

```json
"wasm:build": "node ./scripts/build-wasm.mjs",
"wasm:parity": "node ./scripts/wasm-parity.mjs",
"playground": "npm run wasm:build && tsc -b packages/katex-complete-wasm && npm --workspace @arewecoding/katex-playground run dev -- --open",
"pretypecheck": "npm run wasm:build",
"prebuild": "npm run wasm:build",
"prewasm:parity": "npm run wasm:build && tsc -b packages/katex-complete-wasm",
"pretest": "npm run wasm:build && npm --workspace @arewecoding/katex-playground exec -- svelte-kit sync",
"preplayground:check": "npm run wasm:build && tsc -b packages/katex-complete-wasm",
"preplayground:build": "npm run wasm:build && tsc -b packages/katex-complete-wasm"
```

`playground` calls the workspace directly: through `playground:dev`, the inner
`npm` takes `--open` for itself and Vite never sees it (measured, npm 11.19).

Every consumer of `wasm/` or `dist/` builds it first. `lint` and `eval:check`
are not consumers and must not become them: `scripts/smoke-adapters.mjs` and
`scripts/generate-phase5-report.mjs` run `tsc -b tsconfig.json` directly, where
no `pre*` hook fires, and would fail with TS2307 on a fresh clone once the
package is referenced there. They change to build only what they import
(`tsc -b packages/katex-completion-cli packages/katex-lsp`, and
`tsc -b packages/katex-completion-core`), so linting needs no Rust. The root
`tsconfig.json` gains a reference to the package. `package-lock.json` is
updated with `npm install --package-lock-only` once the playground depends on
the package.

## 7. The npm package

```text
packages/katex-complete-wasm/
  package.json  tsconfig.json  tsconfig.golden.json  README.md
  .gitignore    /wasm/                       (dist/ is ignored at the root)
  src/index.ts  src/node.ts  src/types.ts  src/*.test.ts
  golden/       *.json and golden.ts         (written by tests/golden.rs, committed)
  wasm/         wasm-pack output             (never committed)
  dist/         tsc output
```

```json
{
  "name": "@arewecoding/katex-complete-wasm",
  "version": "0.0.0",
  "private": true,
  "license": "Apache-2.0",
  "type": "module",
  "sideEffects": false,
  "files": ["dist", "wasm"],
  "exports": {
    ".": { "types": "./dist/index.d.ts", "import": "./dist/index.js" },
    "./node": { "types": "./dist/node.d.ts", "import": "./dist/node.js" },
    "./wasm": "./wasm/katex_complete_bg.wasm"
  }
}
```

`tsconfig.json` extends `tsconfig.base.json`, `rootDir: src`,
`outDir: dist`, excludes tests; `src/index.ts` imports
`../wasm/katex_complete.js` (F14).

### 7.1 API

```ts
// index.ts
export type InitSource = URL | string | Response | BufferSource | WebAssembly.Module;
/** Idempotent; concurrent calls share one promise; a failure is not cached.
 *  No argument: the .wasm beside the glue (browsers and bundlers). */
export function init(source?: InitSource | Promise<InitSource>): Promise<void>;
/** For workers and tests that already hold the bytes. */
export function initSync(module: BufferSource | WebAssembly.Module): void;
/** Throws notInitialized, invalidMacro, invalidRequest, crashed. */
export function createEngine(options?: EngineOptions): KatexEngine;
export function katexVersion(): string; // "0.19.1"

export interface KatexEngine {
  complete(request: CompleteRequest): CompletionResponse;
  analyze(request: AnalyzeRequest): AnalysisReport;
  check(request: CheckRequest): CheckResult;
  /** Frees the Rust engine; later calls throw "disposed". */
  dispose(): void;
}

export type KatexErrorCode =
  "invalidMacro" | "invalidRequest" | "notInitialized" | "disposed" | "crashed";
export class KatexError extends Error { readonly code: KatexErrorCode }
export * from "./types.js";

// node.ts
/** Reads ../wasm/katex_complete_bg.wasm beside this file and calls initSync. */
export function initNode(): Promise<void>;
```

- `EngineOptions = { strictness?: "default" | "error"; definitions?: "allow" | "refuse"; macros?: Macro[] }`.
  Mode, encoding (default `"utf16"`), selection, trigger, `maxCandidates` and
  extra `macros` are per request, with the plugin's names and defaults.
- `initNode` builds its path with `fileURLToPath(import.meta.url)`, never
  `new URL(..., import.meta.url)`, which jsdom tests rewrite (F10). The
  `KatexError` from a failed no-argument `init()` in Node names `initNode`.
- Engine macros compile once; request macros compile on each call, so the
  playground puts its macros in the engine options. A new engine with one
  macro takes about 15 µs (15.2), so changing options rebuilds the engine.

### 7.2 Boundary correctness

- **Lone surrogates.** The wrapper stringifies requests with a replacer,
  `typeof v === "string" ? v.replace(/\p{Surrogate}/gu, "\uFFFD") : v`.
  Paired surrogates are one code point under the `u` flag and are kept. One
  unit becomes one unit, so every position still indexes the caller's string
  (measured: `"a\ud800b}"` gives the closer at 3..4).
- **`undefined` fields** are dropped by `JSON.stringify` and mean "default";
  `null` is an `invalidRequest` (F7). The types allow no `null` in requests
  (`exactOptionalPropertyTypes` is on).
- **Positions**: negative, fractional, `NaN` and over `u32` are
  `invalidRequest` (F7). Past the end clamps; inside a surrogate pair rounds
  down (core behaviour). Tab-stop ranges are UTF-16 offsets into `newText`.
- **Caller errors stay outside the trap guard.** The request (and the engine
  options) is stringified before the guarded region. If `JSON.stringify` throws
  (a `BigInt`, a cycle) or returns no string (`undefined` as the request), the
  wrapper throws `KatexError("invalidRequest")` and wasm is not called. A
  package test sends a `BigInt`, then makes a normal call that must work.
- **Traps**: the guard holds the wasm call alone, so a throw from it that is
  not a string is a trap. The wrapper throws
  `KatexError("crashed", { cause })`, marks the module crashed and does not
  call `free`. The design reports saw no trap with 100,000 nested `{`, `^{`
  or `\left(`, or a 5,000,000-character source (`tooDeep` diagnostics
  instead).

### 7.3 Typings in step (W8)

1. **Golden files.** `tests/golden.rs` in the wasm crate runs the plugin's
   four golden requests through `api.rs` (an astral character, a host macro,
   a bad macro), plus one request and one `EngineOptions` with every field set
(the options run through `api::engine`; the plugin has no
   counterpart). It compares
   `golden/*.json` and writes `golden/golden.ts` with `satisfies` literals
   (`UPDATE_GOLDEN=1`), the plugin's pattern (K11). `tsc -p
   tsconfig.golden.json` checks it, including
   `satisfies Required<CompleteRequest>` for the full request and
   `satisfies Required<EngineOptions>` for the options. The responses
   must equal the plugin's golden files too (F5): the test reads them from
   `../tauri-plugin-katex/tests/golden/` and compares parsed values.
2. **Plugin parity.** `rust/crates/tauri-plugin-katex/tests/golden/wasm-types.ts`
   imports both type sets and asserts `Equals<Plugin.X, Wasm.X>` for every
   shared type (requests, responses, enums; not the error types, which
   differ). The plugin's `tsconfig.golden.json` includes it and widens
   `rootDir` to the project root (F15). Its workflow gains a path filter for
   `packages/katex-complete-wasm/src/types.ts`.
3. **Unions.** `src/drift.test.ts` reads the variants of `ErrorKind`,
   `CandidateKind`, `CandidateSource`, `Definitions`, `MathMode`, `TriggerKind`
   and `PositionEncoding` from `rust/crates/katex-complete/src/`, and
   `Strictness` from `rust/crates/katex-catalog/src/lib.rs`, turns them into
   camelCase and compares them with `as const` arrays from which `types.ts` derives the unions. A golden sample cannot see
   a new variant; this can.

## 8. The playground

### 8.1 Files

```text
apps/katex-playground/
  package.json       + @arewecoding/katex-complete-wasm; - completion-core, - lsp
  vite.config.ts     server.fs.allow: ["../../packages/katex-complete-wasm/wasm"] (W10)
  src/routes/+page.ts                 export const ssr = false
  src/routes/+page.svelte             passes loadEngine = async (o) => { await init(); return createEngine(o); }
  src/lib/engine/session.ts           engine lifecycle; run(state) -> {completion, analysis, check, timings}
  src/lib/engine/timing.ts            last / p50 / p99 over the last 200 calls
  src/lib/editor/snippet-session.ts   tab-stop state: start, shift on edit, next, previous, end (pure)
  src/lib/editor/keys.ts              key and state -> action (pure)
  src/lib/editor/edits.ts             apply an edit, the common prefix/suffix diff (pure)
  src/lib/preview.ts                  renderPreview(source, {display, strictness, macros})
  src/lib/presets.ts                  from services/playground-inspection.ts, plus new presets
  src/lib/components/PlaygroundShell.svelte  + CandidateList.svelte, Panels.svelte
  deleted: src/routes/api/**, src/lib/server/**, src/lib/contracts.ts,
           src/lib/services/playground-client.ts, tests/api/**
```

`scripts/smoke-svelte-playground.mjs` exercises only the TypeScript packages
and is not in CI; it stays (Q4). (Since 2026-12-30 it is
`scripts/smoke-ts-engine.mjs`, run by `npm run smoke:ts-engine`.)

### 8.2 Flow

`onMount`: `loadEngine(options)`, one warm-up `complete` (so the first
keystroke is not the slow one), focus. States: loading, ready, failed (message
and a retry button), crashed (reload). One effect keyed on source, selection,
mode, candidate count and engine runs `complete`, `analyze` and `check`
synchronously. The editor listens to `input`, `compositionend`,
`selectionchange`, `select`, `keyup` and `pointerup`; all of them read the
textarea's value and selection, and the state (so the effect) changes only if
`value`, `selectionStart` or `selectionEnd` did. `selectionchange` alone is not
enough: jsdom 26.1 does not fire it for caret moves in a textarea (it fires
`select`, measured). `compositionend` is needed because Chromium fires the last
`input` of a composition while `isComposing` is still true, and none after it
(UI Events order; **Assumed**, not tried in a browser). No request versions, no
debounce. KaTeX renders in `requestAnimationFrame`, so a
slow render does not delay typing.

### 8.3 Controls and panels

| Today                                                             | New                                                                                                                                                                           |
| ----------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Preset select                                                     | kept, plus `\left(`, `\begin{`, a matrix, display `aligned`, an astral `\text{}`                                                                                              |
| Scope kind, scope ID                                              | removed                                                                                                                                                                        |
| Candidate count (1-10)                                            | 1-50, default 8                                                                                                                                                               |
| Macros box, request macros                                        | kept (`\name=expansion` per line), as **engine** options; `invalidMacro` shows under the box and the previous engine stays                                                    |
| none                                                              | Inline/Display (request `mode` and KaTeX `displayMode`); Strictness Default/Error (default Default, new engine, preview follows); Definitions Allow/Refuse                      |
| Completions panel                                                 | label, kind, source, detail, replaced range; preselect marked; "more" if `isIncomplete`; `close` as a last row "Close with ..." and a button                                  |
| Validation panel (TS validate)                                    | **Check**: kind, source slice, opener; a click selects the span                                                                                                               |
| LSP diagnostics panel                                             | removed until M7                                                                                                                                                              |
| Analyzer panel                                                    | **At the cursor** (`analyze`): mode, open constructs, partial word, closer suffix and whether it completes, diagnostics up to the cursor                                      |
| Preview (fixed settings, F2)                                      | W11, plus a badge when KaTeX and `check` disagree (expected under Refuse, which KaTeX does not know)                                                                          |
| Request/response JSON                                             | the three requests and responses                                                                                                                                              |
| Server timings, rounded to 0.1 ms                                 | timing line (8.5)                                                                                                                                                              |

### 8.4 Keyboard (W12)

| Key                 | Today (F3)       | New                                                                                                              |
| ------------------- | ---------------- | ---------------------------------------------------------------------------------------------------------------- |
| Up/Down             | move in the list | move; marks the list "navigated"                                                                                 |
| Tab                 | accept           | list open: accept the active row. List closed in a tab-stop session: next stop, then the end of the inserted text. Else the browser's default |
| Shift+Tab           | accept (bug)     | previous stop in a session, else the browser's default                                                           |
| Enter               | accept           | accept only if `preselect` or navigated; else a newline. Shift+Enter: newline                                    |
| Escape              | close the list   | close the list; pressed again, end the session (so Escape then Tab always leaves the textarea)                   |
| Ctrl+Space          | none             | `trigger: "invoked"`                                                                                             |
| Ctrl+Enter          | none             | apply `response.close`                                                                                           |
| Selection           | ignored          | always sent as `selection`; wrap candidates appear when the engine returns them                                  |
| Composition (IME)   | none             | keys ignored and no engine call while `isComposing`; one run on `compositionend`                                 |
| Click on a row      | accept           | accept                                                                                                           |

An open list is not the same as a response with candidates: an exact command
still returns itself (`\alpha‸` gives `\alpha`, `\Alpha`), so Tab would accept
it again and never reach the next stop. Visibility is its own pure function in
`keys.ts`:

- Typing, deleting and the end of a composition open or update the list, unless
  there are no candidates, or the top candidate's `newText` equals the text it
  would replace. Ctrl+Space opens it whenever there are candidates.
- Accept and Escape close it. The accept's own `input` event and later caret
  moves do not reopen it; a caret move without an edit closes it.
- With no candidates the list stays closed, and `response.close` shows only as
  the button.

Accepting replaces `edit.range` with `edit.newText` through
`document.execCommand("insertText")` (native undo, fires `input`), with
`setRangeText` as the fallback when `typeof document.execCommand` is not
`"function"`, as in jsdom (the fallback fires no `input`, so the code
dispatches one). Undo was checked in Chromium (section 16); WebView2 was not.
It selects the first tab stop (a filler is selected so typing
replaces it), else puts the caret at the end. The `{}` guessing goes.

Tab-stop session: absolute UTF-16 ranges; each input shifts the stops after
the edit by the common prefix/suffix diff; it ends when an edit or the caret
leaves the inserted text. One level: accepting inside a stop puts the new
stops before the remaining ones.

### 8.5 Honest timing

Status line:
`engine: load 19 ms, new 1.7 ms · last keystroke: complete 0.3, check <0.1, analyze 0.1 ms · p50/p99 of last 200 · KaTeX 3.2 ms`.

- Each figure wraps one wrapper call, so it includes JSON both ways; Svelte
  and KaTeX have their own figure.
- Below the timer's step (about 0.1 ms in Chromium, 15.2) show "<0.1", never
  "0.0". A "Measure this input" button runs `complete` 200 times in blocks of
  20 and shows the mean.
- The build is always the release profile; a dev wasm would mislead.

## 9. Tests

- **Rust** (`cargo test --workspace`, native): `host.rs` defaults, clamping,
  unknown fields (moved from the plugin); `api.rs` error codes and bodies;
  `tests/golden.rs` (7.3). The plugin's tests still pass with unchanged golden
  files.
- **Package** (Vitest, node environment, real wasm through `initNode`): call
  before `init`; a failed init (empty bytes) then a retry, with
  `vi.resetModules`; `dispose`; every error code; a lone surrogate; UTF-16
  in all three calls (`"\\text{\u{1d465}}\\al"` replaces 9..12, 11..14 with
  `encoding: "utf8"`; `check` of `"\\text{\u{1d465}}}"` gives 9..10); a cursor
  inside a surrogate pair; a tab stop after an astral character; the unions
  drift test.
- **Parity**, `scripts/wasm-parity.mjs` (`npm run wasm:parity`): builds
  `examples/parity.rs` (`cargo run --release --locked --example parity -p
  katex-complete-wasm`). Requests: every 8th row of `rust/fixtures/corpus.jsonl`
  (about 300) times `check`, `analyze` and `complete` at 60% of the source,
  in the row's mode, plus astral-prefixed copies, both strictness values,
  `refuse` definitions, request macros, a `maxCandidates: 4294967296` request
(both sides must write the same error) and the inputs of
  `fixtures/complete/ranking.jsonl`. The same lines go to the native example
  and to the built wasm; the outputs must be **equal strings**. A planted
  change on one side must fail it. (Design-round prototypes against the CLI:
  915 of 915 and 459 of 459 equal.)
- **Editor logic** (`snippet-session.test.ts`, `keys.test.ts`,
  `edits.test.ts`, `preview.test.ts`): pure, astral cases included.
- **Component** (`PlaygroundShell.svelte.test.ts`, keeps
  `// @vitest-environment jsdom`, the real engine through `initNode` in
  `beforeAll`, no fake client): dropdown on `\sq`; arrows; Tab accepts; Enter
  without preselect inserts a newline; Escape twice; `\frac` tab stops; accept
  `\frac`, type `\alp`, Tab accepts, Tab moves to the second stop; a caret move
  with no `input` event runs `complete` with the new selection;
  `compositionstart`, `input` with `isComposing`, `compositionend` gives one run
  afterwards; the closer; wrap; Inline/Display and Strictness change both `check` and the
  preview; a macro error keeps the old engine; a click on a diagnostic selects
  it; a `loadEngine` that rejects shows the retry state.
- `vitest.config.ts` adds, as **regular expressions anchored at both ends**,
  `^@arewecoding/katex-complete-wasm/node$` to `src/node.ts` and
  `^@arewecoding/katex-complete-wasm$` to `src/index.ts`, so neither rewrites
  the other or the `/wasm` subpath.

## 10. CI

`.github/workflows/katex-engine-phase0.yml`, job `verify` (both Node legs),
before `npm ci`:

```yaml
      - uses: dtolnay/rust-toolchain@1.101
        with:
          targets: wasm32-unknown-unknown
      - uses: Swatinem/rust-cache@v2
        with:
          workspaces: projects/katex_autocomplete/rust
      - uses: taiki-e/install-action@v2
        with:
          tool: wasm-pack@0.14.0
```

The toolchain is pinned so that the size budget (section 6), the default
wasm features and the warning text do not move on an unrelated push; raise it
deliberately.

Then: `npm ci`, format, lint, `eval:check`, profile, oracle, `wasm:build` (on
its own, for a readable log), `typecheck` (also emits `dist/`), the package's
golden `tsc`, `npm ci` in `rust/crates/tauri-plugin-katex`, the plugin's golden
`tsc`, `test`, `build`, `wasm:parity`, `playground:check` and
`playground:build`. The checks before `wasm:build` need no WASM, so a new need
for it fails there. One job, not an artifact hand-off: each leg builds once
(about a minute uncached, **Assumed** on the runner) and every generated input
(`wasm/`, `dist/`, `.svelte-kit`) is made by a step CI runs (F16). The job has
`timeout-minutes: 30`, and its rust-cache step has `key: wasm`, apart from the
`verify` job of `katex-rust.yml`.
`install-action` support for wasm-pack 0.14.0 and the wasm-bindgen CLI
download on the runner are **Assumed**; pin the actions by SHA if the owner
wants.

`katex-rust.yml`: `--workspace` already builds the new crate on stable and on
1.85 (host). Add `targets: wasm32-unknown-unknown` to the `verify` toolchain
step and one step,
`cargo clippy -p katex-complete-wasm --lib --target wasm32-unknown-unknown -- -D warnings`,
so the wasm cfg is linted. Its clippy runs with and without features also
cover `host`. Both its `push` and `pull_request` path filters gain, after the
plugin exclusion (a later positive pattern includes again),
`projects/katex_autocomplete/rust/crates/tauri-plugin-katex/tests/golden/*.json`,
and also `projects/katex_autocomplete/packages/katex-complete-wasm/golden/**`:
`tests/golden.rs` reads both, and no other workflow runs it.

`katex-tauri-plugin.yml`: add the path
`projects/katex_autocomplete/packages/katex-complete-wasm/src/types.ts`
(7.3, item 2). It already triggers on `rust/crates/katex-complete/**`.

`scripts/check-workspace-lint.mjs` gains the new package with its own version
rule (`0.0.0`); `scripts/check-format.mjs` gains its files (F17).

**Fresh-clone gate** before M6 is called done: clone to a temporary folder,
`npm ci`, then `npm run lint` at once (before any `wasm:build`, so a new need
for `wasm/` in lint shows), then every workflow step in order, then
`npm run playground`.

## 11. Developer use

Prerequisites, once: Node 22.12 or later, rustup (with the MSVC build tools on Windows),
`rustup target add wasm32-unknown-unknown`, and wasm-pack 0.14.0
(`cargo install wasm-pack --version 0.14.0 --locked`, or its installer).
Run npm scripts that call cargo from PowerShell on Windows; Git Bash's
`link.exe` shadows MSVC's.

```powershell
npm ci
npm run playground
```

| Step                                    | Time                                              |
| --------------------------------------- | ------------------------------------------------- |
| `npm ci`                                | about 10 s with a warm npm cache                  |
| first `wasm:build`, compile             | about 47 s (crates downloaded)                    |
| first `wasm:build`, downloads           | 10-60 s (**Assumed**)                             |
| `npm run playground`, WASM already built | about 12 s until the page answers                |
| **First run**                           | **about 2 minutes (Assumed for a cold machine)** |
| After a Rust change                     | about a minute (**Assumed**); then reload         |

No Rust watcher. The project README has these lines.

## 12. Tasks

Tasks in a wave own disjoint files. Cargo runs from PowerShell, one build at a
time in `rust/target` (the wasm profile adds about 130 MB; C: had under 4 GB
free during this design, so delete scratch targets first).

| Task                               | Files                                                                                                                                                                                                                                                                                                                                                       | Done when                                                                                                                                                                                                                                                                | Depends    |
| ---------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ---------- |
| T1 `host` module                   | `katex-complete/{Cargo.toml,src/lib.rs,src/host.rs}`; `tauri-plugin-katex/{Cargo.toml,Cargo.lock,src/lib.rs,src/commands.rs}`, delete `src/models.rs`                                                                                                                                                                                                     | section 4; the plugin's golden files unchanged and its tests, clippy and 1.92 check pass; core clippy with and without `host`; `cargo +1.85 test --workspace --locked` passes                                                                                            | -          |
| T2 wasm crate and build            | `rust/crates/katex-complete-wasm/{Cargo.toml,src/**}`, `rust/Cargo.toml`, `rust/Cargo.lock`, `scripts/build-wasm.mjs`, `packages/katex-complete-wasm/.gitignore`                                                                                                                                                                                                                                     | section 5; native unit tests and pedantic clippy pass on the host and on `wasm32-unknown-unknown`; `node scripts/build-wasm.mjs` exits 0 twice, under budget, the second in a few seconds; `wasm/.gitignore` is gone and `git status --porcelain packages/katex-complete-wasm` shows nothing but the new `.gitignore` | T1         |
| T3 editor logic                    | `apps/katex-playground/src/lib/editor/**`, `src/lib/preview.ts` and their tests                                                                                                                                                                                                                                                                             | 8.4 (list visibility among it) and W11 covered by pure tests, astral cases included; no engine needed (structural types: `{ edit, tabStops }`)                                                                                                                                                     | -          |
| T4 package                         | `packages/katex-complete-wasm/**` (but T2's `.gitignore`), `rust/crates/katex-complete-wasm/tests/golden.rs`, `scripts/{smoke-adapters,generate-phase5-report}.mjs`, root `package.json` (all scripts of section 6), root `tsconfig.json`, `vitest.config.ts`, `package-lock.json`, `scripts/check-workspace-lint.mjs`, `scripts/check-format.mjs`, `tauri-plugin-katex/{tsconfig.golden.json,tests/golden/wasm-types.ts}`               | section 7; `npm test` (package tests), `npm run typecheck`, both golden `tsc` runs and the plugin's golden `tsc` pass; a planted type drift fails each check; `npm pack --dry-run` in the package folder lists the `.wasm`; with `wasm/` and every `dist/` removed, `npm run lint` passes                                                                                                            | T2         |
| T5 parity                          | `rust/crates/katex-complete-wasm/examples/parity.rs`, `scripts/wasm-parity.mjs`                                                                                                                                                                                                                                                                            | `npm run wasm:parity` reports 0 differences over the section 9 set; a planted change on one side fails it                                                                                                                                                                | T2, T4     |
| T6 playground switch (**first usable**) | `apps/katex-playground/**` except T3's files, `package-lock.json`                                                                                                                                                                                                                                                                                   | section 8; component tests, `playground:check` and `playground:build` pass; `npm run playground` works in `vite dev`; the key table tried by hand in a browser, undo included                                                                                            | T3, T4     |
| T7 CI                              | `.github/workflows/{katex-engine-phase0,katex-rust,katex-tauri-plugin}.yml`                                                                                                                                                                                                                                                                                | section 10; the fresh-clone gate passes locally on a clean tree; CI green after the owner pushes                                                                                                                                                                        | T5, T6     |
| T8 docs                            | project `README.md`, `docs/rust-engine-plan.md` (M6 row, progress line), this file (results), the package `README.md` if T4 left gaps                                                                                                                                                                                                                       | section 11's commands work as written; results and what is still open recorded here                                                                                                                                                                                      | T7         |

Waves: (1) T1, T3; (2) T2; (3) T4; (4) T5, T6; (5) T7; (6) T8. T4 owns the
root `package.json`, so T5's and T6's scripts are written there in wave 3. T6
writes `package-lock.json` after T4 (different waves). The owner can try the
engine after T6, about a day in; total 1.5-2 days (**Assumed**).

## 13. Risks and what is not verified

- `wasm32-unknown-unknown` on Rust 1.85: not built (the target is installed
  for stable only). The MSRV job builds the crate on the host. Do not claim an
  MSRV for the wasm build.
- A linked package under `vite dev` was first checked in a scratch SvelteKit
  workspace (F11); the playground itself has since run under `vite dev`
  (sections 16 and 16.1).
- `execCommand("insertText")` undo: checked in Chromium (section 16),
  **Assumed** in WebView2.
- Browser timing was taken in the desktop app's browser pane, possibly in a
  background tab; per-call figures there were about twice Node's.
- `taiki-e/install-action` with wasm-pack 0.14.0, and the wasm-bindgen CLI
  download on a GitHub runner: **Assumed**.
- An installed (not linked) copy of the package under `vite dev` needs
  `optimizeDeps.exclude` (section 16). The package README says so.
- Behaviour after a trap: **Assumed** unsafe; the wrapper refuses further
  calls.
- `npm test` and `npm run typecheck` now need Rust and wasm-pack; the build
  script fails with an install hint. TypeScript-only work can run
  `npx vitest run packages/katex-completion-core`.
- wasm-pack downloads the wasm-bindgen CLI from GitHub on a cold machine;
  offline first builds fail.
- Main-thread blocking on very long input: p99 about 2 ms at 2,000 characters
  in the browser; hosts with longer input should use a Worker (the package
  README shows one).
- Disk: C: had under 4 GB free during this design.

## 14. Open questions

| #   | Question                                                                 | Recommendation                                                                                                                                                                                                                                                                                |
| --- | ------------------------------------------------------------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Q1  | Package name (D7)                                                        | Decided (D7, 2026-12-30): `katex-complete`, not reserved yet; the package stays `private`.                                                                                                                                                                                                    |
| Q2  | Optimize for size instead of speed?                                      | Decided: no, keep `3`. `s` saves 44 KB gzip but is slower (section 16.1).                                                                                                                                                                                                                     |
| Q3  | Make wasm-pack a root devDependency so `npm ci` installs it?             | Not now: every `npm ci`, including the Rust workflow's and the data tools', would download a binary. Reconsider if setup annoys.                                                                                                                                                              |
| Q4  | `smoke:playground` tests only the TypeScript packages; rename or delete? | Leave it in M6 (not in CI); rename to `smoke:ts-engine` when the legacy packages are next touched. Renamed 2026-12-30.                                                                                                                                                                        |
| Q5  | Keep a TypeScript-versus-Rust comparison view?                           | No (W9).                                                                                                                                                                                                                                                                                      |
| Q6  | Should the moved DTOs widen the core's public API?                       | Yes, behind `host`, `#[non_exhaustive]`; the crates are unpublished, so this is no semver concern yet.                                                                                                                                                                                        |
| Q7  | Deploy the playground somewhere?                                         | Out of scope. With `ssr = false` it is static, so `adapter-static` is a small later step.                                                                                                                                                                                                     |
| Q8  | Re-enable wasm-opt later?                                                | Only if raw size or browser compile time matters; it made gzip larger here. With `strip` it needs `wasm-opt = ["-O3", "--enable-bulk-memory", "--enable-nontrapping-float-to-int", "--enable-sign-ext", "--enable-multivalue", "--enable-reference-types", "--enable-mutable-globals"]` (F8). |

## 15. Measurements (judge's checks)

Scratch: `m6-design/judge/` in the session scratchpad, with a wasm crate that
wraps the real `katex-complete` (path dependency) through the plugin's DTOs.
Windows 11, Rust 1.101.0, wasm-pack 0.14.0, wasm-bindgen 0.2.131, Node 24,
Vite 7.3.6, Vitest 4.1.7, SvelteKit 2.70.2. All builds: LTO, one codegen unit,
`panic = "abort"`, `--target web`.

### 15.1 Size

| Variant (JSON strings)              | raw bytes | gzip -9 | brotli 11 |
| ----------------------------------- | --------- | ------- | --------- |
| `3`, strip, no wasm-opt (**chosen**) | 775,116   | 258,985 | 201,891   |
| `3`, no strip, wasm-opt             | 676,509   | 273,291 | 212,843   |
| `3`, no strip, no wasm-opt          | 856,229   | 270,241 | 211,839   |
| `s`, no strip, wasm-opt             | 583,996   | 234,000 | 187,158   |
| `s`, no strip, no wasm-opt          | 857,368   | 236,207 | 189,760   |
| `3`, strip, wasm-opt                | build fails (F8)                    |
| `3`, strip, wasm-opt with `--enable-*` | 676,416 | 272,629 | not run   |

serde-wasm-bindgen at `s`, no strip, wasm-opt: 561,644 / 223,869 / 178,821.
The library report's `s`, strip, no wasm-opt: 682 / 216 / 174 KB (not re-run;
its `3` row, 775 / 260 / 202, matches the chosen row). Glue: 10,860 bytes
(JSON), 20,124 (serde-wasm-bindgen). The SvelteKit build reported the asset as
775.12 kB, gzip 261.67 kB.

### 15.2 Latency

Node, p50 / p99 per call including JSON both ways, chosen build, two runs:
`complete` short 132 / 367-378 µs; about 200 characters 135-137 / 349-357 µs;
about 4,000 characters 1.58-1.60 / 3.38-3.69 ms; `analyze` and `check` at 200
characters 91-94 / 237-276 µs. Import 2.7 ms, `initSync` 3.4 ms, first engine
1.7 ms, a later engine with one macro about 15 µs. At `s` (no strip,
wasm-opt), three runs: 200 characters 174-345 / 405-460 µs, 4,000 characters
2.14-3.77 / 4.23-4.91 ms. The laptop was shared with other runs, so these are
noisy; the ordering held in every run.

Browser (the desktop app's Chromium pane, SvelteKit production build over
`vite preview` on localhost): `init()` 18.7 ms (fetch and instantiate); in
`vite dev` 29.7 ms. `complete` in blocks of 20: short p50 260 / p99 300 µs,
200 characters 300 / 325 µs, 2,000 characters 1.75 / 1.93 ms.
`performance.now()` stepped by 0.1 ms.

### 15.3 Build

Cold wasm builds with crates downloaded: 42 s at `s`, 57 s at `3`, 51 s at
`3` with strip. An unchanged rebuild with `--no-opt`: 0.9 s. The shared
scratch target grew to 1.8 GB over all variants of both design rounds; one
profile is about 105-130 MB (design reports).

### 15.4 Loading and shapes

- JSON through wasm equals the plugin's `complete`, `analyze` and `check`
  golden files (parsed comparison) and the bad-macro message (F5).
- The behaviours in F6, F7 and the lone-surrogate replacement (7.2).
- Vitest node and jsdom: default `init()` "fetch failed"; `initSync` with the
  bytes works; under jsdom `import.meta.url` is `file:` and the `new URL` is
  `http://localhost:3000/pkg/...` (F10).
- SvelteKit `vite dev`, package linked through a junction into the app's
  `node_modules`, SSR on: glue 200, `.wasm` 403; with the `wasm/` folder in
  `server.fs.allow`, both 200 and the page completed `\al` to `\alpha`. No
  `optimizeDeps.exclude` was needed. `vite build` emitted the asset (F11,
  F12).
- `npm pack --dry-run`: with wasm-pack's `.gitignore`, 2 files and no
  `.wasm`; without it, 6 files with the `.wasm` (265.2 kB packed); a
  package-root `.gitignore` with `/wasm/` kept it (F13).
- `tsc -b` of a composite package importing `../wasm/katex_complete.js`:
  exit 0, relative path kept (F14). A cross-folder `Equals` type file: TS6059
  with `rootDir: "."`, exit 0 with `rootDir` widened, a planted field-type
  change fails (F15).
- `cargo +1.85 check --locked` of the scratch crate on the host: passes (F18).

Taken from the design reports and not re-run: CLI parity (915 of 915 and 459
of 459 calls equal); no trap at 100,000 nested constructs or 5,000,000
characters; `unsafe_code = "forbid"` and pedantic clippy on
`wasm32-unknown-unknown`; the `z` latency; Vite build without SvelteKit.

### 15.5 Review round (skeptic's findings, re-checked)

- jsdom 26.1.0, focused textarea, two `setSelectionRange` calls and one
  `selectionStart` assignment: three `select` events, and the only
  `selectionchange` is the one from focus. `document.execCommand` is undefined.
- npm 11.19: `npm run dev -- --open`, where `dev` is itself
  `npm --workspace w run dev`, gives the script no arguments. Calling the
  workspace directly passes `--open`.
- A referenced project that imports a missing `../wasm/katex_complete.js`:
  `tsc -b` fails with TS2307.
- Custom sections of the built `.wasm`: with strip, `target_features` is only
  `+reference-types`; without, eight features, bulk memory among them.
  wasm-opt 117 on the stripped file fails without flags and succeeds with the
  `--enable-*` flags of Q8.
- The CLI for `\alpha‸` and `\frac{\alpha‸}{}` returns `\alpha` and `\Alpha`.

## 16. Results

M6 is built in commits `5f6b6ca` to `95253a0` (T1-T6); CI (T7) and these docs
(T8) follow. Measured on 2026-12-29 on a fresh clone at `95253a0`, on Windows 11
with Rust 1.101.0, wasm-pack 0.14.0 and Node 24.

| What                                        | Result                                                        |
| ------------------------------------------- | ------------------------------------------------------------- |
| `katex_complete_bg.wasm`, raw               | 774,896 bytes (budget 850,000)                                |
| The same, gzip level 9                      | 261,658 bytes (budget 285,000)                                |
| `npm run wasm:parity`                       | 6,781 requests compared (10 of them refusals), 0 differences  |
| `npm test`                                  | 233 tests passed, in 24 files                                 |
| `cargo test -p katex-complete-wasm`         | 16 passed: 12 unit tests and 4 golden tests                   |
| `lint`, `format:check`, `typecheck`         | pass                                                          |
| `playground:check`, `playground:build`      | pass (341 files, 0 errors, 0 warnings)                        |
| `npm run playground` (port 5199)            | the page loads the `.wasm` and shows completions in a browser |

Where the build differs from the design above:

- The `.wasm` is 220 bytes smaller and 2,673 bytes larger gzipped than the
  design's measurement (section 6). `build-wasm.mjs` also remaps home paths, so
  the builder's user name does not end up in the file.
- The root scripts run `tsc -b --force` on the package, not `tsc -b`.
- There is one more script than section 6 lists: `preplayground:dev` builds the
  WASM and the package.

### 16.1 Later checks (2026-12-30)

`opt-level` (Q2), measured on the source of `7eef469` with `strip`, no wasm-opt.
Node 24.21.0, p50 / p99 of `complete` per call, median of 5 runs that alternate
the two builds:

| What                        | `3` (kept)        | `s`               |
| --------------------------- | ----------------- | ----------------- |
| raw bytes                   | 774,906           | 680,416           |
| gzip -9 bytes               | 261,746           | 217,342           |
| brotli bytes                | 202,638           | 173,933           |
| `\frac{\al`                 | 203 / 404 µs      | 256 / 478 µs      |
| 151 characters              | 232 / 499 µs      | 352 / 562 µs      |
| 2,001 characters            | 0.93 / 2.4 ms     | 1.12 / 2.7 ms     |
| 3,999 characters            | 1.78 / 3.5 ms     | 2.44 / 4.6 ms     |

In the desktop app's Chromium pane, two passes: at 3,999 characters `3` gave p50
2.4-2.6 and p99 3.0-3.2 ms, `s` p50 3.4 and p99 4.2-4.3 ms. `3` stays: `s` is
smaller but not clearly better, and its p99 comes close to the 5 ms budget. The
p99 figures are noisy (other work ran on the laptop).

The inputs other than `\frac{\al` were made up for this run and not recorded,
and the script was not kept, so the latency rows can be compared between the two
columns but not reproduced. Latency depends on the input: another 3,999-character
text gave a p50 of 2.8-3.2 ms in Node with the `3` build. The `3` figures are
also higher than section 15.2's (short: 203 against 132 µs at p50); the two runs
did not record a shared input, and the cause was not examined.

The `npm pack` tarball (288.7 kB, 25 files), installed into a small Vite 7.3.6
app: `vite dev` failed to load the `.wasm` until
`optimizeDeps.exclude: ["katex-complete"]` was set; `vite build` with `vite
preview` worked without it. Completion worked on the main thread and in a
module worker.

The playground under `vite dev`, in the same Chromium pane, with trusted key
events:

- Ctrl+Z after an accept restored the text and the caret for Tab, Enter, a
  click on a row, Ctrl+Enter, an accept with text after the cursor and an accept
  inside a tab stop. Typing after the undo did not overwrite anything. Ctrl+Y
  redid the text; the caret went to the end of the insertion, not to the first
  tab stop.
- Tab, Shift+Tab, Enter (preselected, chosen with the arrows, neither),
  Shift+Enter, Escape (list, then session), Ctrl+Space, Ctrl+Enter and Up/Down
  with wrapping did what section 8.4 says. Left closed the list.

Still open:

- Undo in WebView2, and IME composition in a real browser or WebView2, have no
  recorded test: **Assumed**.
- Publishing. The name `katex-complete` is chosen (D7), not reserved; the
  package stays `private`.
- The wasm build on Rust 1.85 (section 13). Since 2026-12-30 CI's MSRV job
  runs `cargo check` of the WASM and memory crates for
  `wasm32-unknown-unknown`; that job change has not run on GitHub yet.
- The questions of section 14 that have no decision.

Node 22 is not open: the TypeScript workflow (`katex-engine-phase0.yml`) runs
its steps, the WASM and playground builds included, on Node 22 and 24, and
`engines` in the root `package.json` is `>=22.12.0`.

