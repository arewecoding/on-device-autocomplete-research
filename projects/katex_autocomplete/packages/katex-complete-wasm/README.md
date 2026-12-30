# katex-complete

The `katex-complete` engine compiled to WebAssembly: completion, analysis and
checking of KaTeX source, synchronous and in the calling thread. Private and
unpublished; the name is not reserved. This project is not affiliated with
KaTeX.

## Build

From the project root, with Rust, the `wasm32-unknown-unknown` target and
wasm-pack 0.14 (on Windows, from PowerShell):

```sh
npm run wasm:build                     # the .wasm and its glue, into wasm/
npx tsc -b --force packages/katex-complete-wasm  # the wrapper, into dist/
```

## Use

```ts
import { createEngine, init } from "katex-complete";

await init(); // in Node: initNode() from "katex-complete/node"
const engine = createEngine({
  macros: [{ name: "\\RR", expansion: "\\mathbb{R}" }],
});
const source = "\\frac{\\al";
const { candidates, close } = engine.complete({
  source,
  selection: { start: source.length, end: source.length },
});
engine.check({ source });
engine.analyze({ source, cursor: source.length });
engine.dispose();
```

- Positions are UTF-16 code units, as the indices of a JavaScript string,
  unless a request says `encoding: "utf8"`. Tab stops are offsets into the
  edit's `newText`.
- A lone surrogate counts as U+FFFD.
- A field that is `undefined` is left out. At the top level of a request or of
  the options, `null` and unknown fields are refused; an unknown field inside
  `selection` or a macro is ignored.
- Engine macros compile once; request macros compile on every call.
- A failure is a `KatexError` whose `code` is `invalidMacro`, `invalidRequest`,
  `notInitialized`, `disposed` or `crashed`. After `crashed` the module refuses
  every call: reload the page or restart the process.
- `init()` fetches the `.wasm` beside the glue. To serve it from elsewhere,
  pass a URL, a `Response` or the bytes; `./wasm` is exported for bundlers.

## Vite

An installed copy needs this for `vite dev`:

```js
// vite.config.js
export default { optimizeDeps: { exclude: ["katex-complete"] } };
```

Without it, Vite pre-bundles the package, the request for the `.wasm` returns
an HTML page, and `init()` fails with `expected magic word`. `vite build` works
without it. Tried on the `npm pack` tarball with Vite 7.3.6.

A linked copy (a workspace package outside the app's folder) is different. Under
SvelteKit, which narrows `server.fs.allow`, or when the package is outside
Vite's workspace root, add its `wasm/` folder to `server.fs.allow`.

## Long input

The calls block the calling thread. In Chromium on the development laptop,
`complete` took p99 about 2 ms on 2,000 characters and 3 ms on 4,000 (the time
also depends on what the text holds). A host
with longer input, or a tighter frame budget, can run the engine in a Web
Worker. Each worker calls `init()` for its own instance:

```ts
// worker.ts, started with:
// new Worker(new URL("./worker.ts", import.meta.url), { type: "module" })
import { createEngine, init } from "katex-complete";

const ready = init().then(() => createEngine());

onmessage = async ({ data: { id, source, selection } }) => {
  const engine = await ready;
  postMessage({ id, response: engine.complete({ source, selection }) });
};
```

The answer arrives after the text may have changed: send an `id` with each
request and drop any answer that is not for the latest one.

## Keeping the types in step

- `UPDATE_GOLDEN=1 cargo test -p katex-complete-wasm --test golden` (in
  `rust/`) rewrites `golden/`. Read the diff, then check it from the project
  root with `npx tsc -p packages/katex-complete-wasm/tsconfig.golden.json`.
  In PowerShell, set `$env:UPDATE_GOLDEN = "1"` first, then
  `Remove-Item env:UPDATE_GOLDEN` after the run.
  The run writes LF line endings. With `core.autocrlf=true`, `git status` then
  lists every golden file, even one whose content did not change; `git diff`
  shows only real changes.
- The Tauri plugin's `tests/golden/wasm-types.ts` requires these types to equal
  its own.
- `src/drift.test.ts` compares the unions with the Rust enums.

The design is in
[`docs/rust-wasm-design.md`](https://github.com/arewecoding/on-device-autocomplete-research/blob/main/projects/katex_autocomplete/docs/rust-wasm-design.md).

## License

`Apache-2.0 AND MIT`: the project is under Apache-2.0 (`LICENSE`, `NOTICE`), and
the module holds tables generated from KaTeX and a lexer that reimplements
KaTeX's, under the MIT License (`THIRD_PARTY_NOTICES.md`). The licenses of the
Rust code compiled into the `.wasm` are in `THIRD_PARTY_WASM.md`.
