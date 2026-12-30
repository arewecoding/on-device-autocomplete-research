# KaTeX playground

A one-page SvelteKit app for trying the library by hand. It runs the **Rust
engine**, compiled to WebAssembly, in the browser through the
[`katex-complete`](../../packages/katex-complete-wasm/README.md) package. There
is no server API, and the TypeScript prototype packages are not used. It is not
deployed.

Type math in the box to see:

- suggestions, applied with their tab stops
- what is open at the cursor, and the errors in the formula
- a preview drawn by KaTeX
- how long the engine calls take, and optionally the request and response JSON

Math mode, strictness, definitions, the number of suggestions, macros and
ready-made examples can be changed on the page.

## Run it

You need Node 22.12 or later, Rust 1.85 or later with the
`wasm32-unknown-unknown` target, and wasm-pack 0.14. On Windows use PowerShell.
From `projects/katex_autocomplete`:

```sh
npm ci
npm run playground
```

This builds the WASM, starts Vite and opens the browser (normally
<http://localhost:5173/>). `npm run playground:dev` does the same without
opening it. After changing Rust code, stop the server and run the command again.

| Command                    | Does                                     |
| -------------------------- | ---------------------------------------- |
| `npm run playground:check` | type-checks the app with `svelte-check`  |
| `npm run playground:build` | builds it with Vite                      |
| `npm test`                 | runs its unit tests with the other tests |

## Keys

Tab accepts a suggestion and moves through its tab stops. Enter accepts only a
preselected row or one you moved to with the arrows. Ctrl+Space asks for
suggestions, Ctrl+Enter closes what is open and Escape dismisses the list.
