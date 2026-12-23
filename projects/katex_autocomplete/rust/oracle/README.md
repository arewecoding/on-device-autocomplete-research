# Oracle scripts

The real KaTeX (pinned in `package.json`) is the ground truth for the Rust
grammar. These scripts run it with `trust: false` and `throwOnError: true`. Run
them from the project root.

Each takes `--strict=error` (the default, KaTeX's `strict: "error"`) or
`--strict=default` (`strict: "warn"`, KaTeX's own default, which Lattice renders
with). `npm run oracle:check` covers both.

| Script               | What it does                                               |
| -------------------- | ---------------------------------------------------------- |
| `build-corpus.mjs`   | Writes `rust/fixtures/corpus.jsonl`, the prefix-gate input |
| `check-fixtures.mjs` | Verifies `rust/fixtures/grammar/*.jsonl` against KaTeX     |
| `check-prefixes.mjs` | Renders the completions the Rust engine made for prefixes  |

## build-corpus.mjs

```sh
node rust/oracle/build-corpus.mjs          # regenerate
node rust/oracle/build-corpus.mjs --check  # fail if the committed file is stale
node rust/oracle/build-corpus.mjs --strict=default  # verify it under "warn"
```

The corpus is always built under `strict: "error"`. With `--strict=default`
nothing is written: every committed line must also render under KaTeX's default.

Each line of `corpus.jsonl` is a string that renders in the stated mode:

```json
{ "source": "x+y", "display": false, "origin": "nested" }
```

Sources, in output order (a repeated `source` and `display` pair keeps the first
origin):

- `catalog`: every example in `katex-catalog.json`.
- `fixtures.ts`, `analyzer.test.ts`, `engine.test.ts`: string literals of the
  TypeScript core that contain TeX syntax or an operator and render. Test titles
  are skipped.
- `nested`: `rust/fixtures/nested.txt`.

Each source is tried inline and display. A `catalog` or `nested` source that
renders in neither mode is an error.

In `nested.txt`, formulas are separated by blank lines and may span several
lines. Lines starting with `;;` are ignored.

## check-fixtures.mjs

```sh
node rust/oracle/check-fixtures.mjs
node rust/oracle/check-fixtures.mjs --strict=default
```

One conformance case per line; `valid` says whether KaTeX must render it:

```json
{ "source": "\\frac\\sum1", "display": false, "valid": true }
```

A line may add `"strict": "error"` or `"strict": "default"` and then holds under
that setting only. Without the field, `valid` must hold under both, so anything
that reads the fixtures has to filter on it.

It lists every disagreement and exits with status 1, so a KaTeX upgrade shows
any drift.

## check-prefixes.mjs

```sh
node rust/oracle/check-prefixes.mjs prefixes.jsonl
node rust/oracle/check-prefixes.mjs --strict=default prefixes.jsonl
some-producer | node rust/oracle/check-prefixes.mjs
```

One line per prefix of a corpus entry (written by the Rust `prefixes` example):

```json
{
  "prefix": "\\frac{a",
  "display": false,
  "accepted": true,
  "completed": "\\frac{a}{}"
}
```

A line passes if `accepted` is true and `completed` renders in that mode. The
script prints a summary and up to 50 failures with KaTeX's message. It exits
with status 1 if any line fails, the input is empty or it cannot be read. A
UTF-8 byte order mark at the start of the input is ignored.

`npm run prefix:check` makes those lines for every character boundary of the
corpus and of the grammar fixtures, under both settings, and checks them.

In a PowerShell pipeline, pass a file instead of piping: Windows PowerShell may
re-encode non-ASCII text between programs.
