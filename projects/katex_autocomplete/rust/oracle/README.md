# Oracle scripts

The real KaTeX (pinned in `package.json`) is the ground truth for the Rust
grammar. These scripts run it with `trust: false` and `throwOnError: true`. Run
them from the project root.

Each takes `--strict=error` (the default, KaTeX's `strict: "error"`) or
`--strict=default` (`strict: "warn"`, KaTeX's own default; Lattice renders with
`"ignore"`, which accepts the same input). `npm run oracle:check` covers both.

| Script               | What it does                                               |
| -------------------- | ---------------------------------------------------------- |
| `build-corpus.mjs`   | Writes `rust/fixtures/corpus.jsonl`, the prefix-gate input |
| `check-fixtures.mjs` | Verifies `rust/fixtures/grammar/*.jsonl` against KaTeX     |
| `check-prefixes.mjs` | Renders the completions the Rust engine made for prefixes  |
| `prefix-check.mjs`   | Runs the prefix gate and renders its completions           |
| `walk-check.mjs`     | Runs the random walk and renders its completions           |

The check corpus, below, always holds both settings and takes no `--strict`.

| Script                   | What it does                                   |
| ------------------------ | ---------------------------------------------- |
| `build-expectations.mjs` | Writes the labelled rows of `fixtures/check/`  |
| `label.mjs`              | Module: what KaTeX does with one source        |
| `mutate.mjs`             | Module: composed formulas and one-edit mutants |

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

A line may add `macros`, an object for KaTeX's `macros` option.

A line passes if `accepted` is true and `completed` renders in that mode. The
script prints a summary and up to 50 failures with KaTeX's message. It exits
with status 1 if any line fails, the input is empty or it cannot be read. A
UTF-8 byte order mark at the start of the input is ignored.

`npm run prefix:check` makes those lines for every character boundary of the
corpus and of the grammar fixtures, under both settings, and checks them. It
runs `prefix-check.mjs`, which fails if either the Rust producer or the checker
exits with an error, so a producer that dies halfway does not pass.

## walk-check.mjs

```sh
npm run walk:check
node rust/oracle/walk-check.mjs --seeds=4,5 --steps=20000
```

`examples/walk.rs` is a seeded random walk: it appends one piece at a time to
an accepted source, steering with `permits`, and writes the lines above for
each new source and one random prefix of it. Some walks use host macros. The
script builds it in release, runs it under both settings and both display
modes and checks the exit status of the walk and of the checker.

The default, seeds 1 to 3 with 8,000 steps each, is about 183,000 lines and
takes about a minute after the build. The same seed gives the same walk, so a
failure reproduces; other seeds look further. One known failure with other
seeds is a prefix cut between a character and its combining mark (see "Wave 5"
in [the design](../../docs/rust-grammar-design.md)).

`cargo test --test walk` runs a smaller walk without KaTeX: every accepted
prefix has complete closers, and the prefix with them is accepted and complete.
The walk itself is in `tests/support/walker.rs`.

In a PowerShell pipeline, pass a file instead of piping: Windows PowerShell may
re-encode non-ASCII text between programs.

## completion-check.mjs

```sh
npm run oracle:completions
npm run oracle:completions -- --sample 10             # every 10th formula
npm run oracle:completions -- --failures fail.jsonl   # all uncovered failures
```

The completion oracle of [the engine design](../../docs/rust-engine-design.md),
section 13.3. `examples/completions.rs` cuts every distinct formula of
`corpus.jsonl` at every token boundary and inside each control word, with the
text after the cut dropped and kept, in both modes and both strictness
settings, and asks the engine (automatic trigger; invoked too at token
boundaries). The script builds it in release and renders, for the top five
candidates and for `close`:

- **O1** (suffix dropped): the text with the edit applied, plus its closers.
- **O2** (suffix kept): the same for the whole edited source, if the source
  renders, as it stands or with its closers. A source that renders as it stands
  and not with its closers is a failure too.

An edit is applied as its plain text, so what fills a tab stop stays:
`\color{x}` renders and `\color{}` does not. O1 is skipped where the text
before the edit cannot be completed and the formula does not render in that
mode either (a display environment in inline mode).

Each run first judges a few planted lines and stops if a check or a class of
the allow file misses one.

It takes both settings at once and no `--strict`. It exits with status 1 on a
failure that the allow file does not cover, on a listed case that no longer
fails (full run only), and if the producer dies or writes nothing. A full run
is about 240,000 requests and takes about 40 seconds after the build;
`--sample 10` takes about 7. CI should run the full oracle: a sample misses
failures that only rare commands cause.

`rust/fixtures/complete/oracle-allow.jsonl` holds one JSON object a line, each
with a `reason`. It is either a class, of which there is one:

- `grammar-refuses-source`: an O2 failure on a source that the grammar refuses
  although KaTeX renders it.

or one case: `source`, `cursor` (bytes), `display`, `strict`, `kept` and
`new_text`, as `--failures` writes them. A case of the grammar's expansion
budget exception
([grammar design](../../docs/rust-grammar-design.md), section 13) is listed this
way: a class for "Too many expansions" would also excuse an edit that loops.

### --producer memory

```sh
npm run oracle:memory   # completion-check.mjs --producer memory
```

The oracle of [the memory design](../../docs/rust-memory-design.md), section
12.4. The script gives `examples/oracle.rs` of `katex-complete-memory` the
corpus formulas that KaTeX renders under both strictness settings, plus two
invented URL formulas, and checks its candidates with O1, O2 and:

- **O3**: KaTeX's HTML for the edited source equals its HTML for the record the
  candidate came from. It renders with `trust: true`, so that a URL reaches the
  HTML.

It also fails if a candidate names no record. The dead-entry check of the allow
file applies to the completions producer only.

## build-expectations.mjs

```sh
npm run oracle:expectations                  # regenerate
npm run oracle:expectations -- --check       # fail if a committed file is stale
npm run oracle:expectations -- --self-check  # test the labels themselves
```

It writes six files in `rust/fixtures/check/`, one per stratum:

| File                         | Sources                                                  |
| ---------------------------- | -------------------------------------------------------- |
| `corpus.jsonl`               | `rust/fixtures/corpus.jsonl`                             |
| `fixtures.jsonl`             | `rust/fixtures/grammar/*.jsonl`                          |
| `composed.jsonl`             | 3,000 formulas built from corpus formulas                |
| `composed-definitions.jsonl` | the same, with a definition or an expansion command      |
| `mutants-corpus.jsonl`       | one edit on each of 500 corpus formulas, several kinds   |
| `mutants-composed.jsonl`     | one edit on each of 500 composed formulas, several kinds |

The output is deterministic: every random choice is seeded with what it decides
about. Adding a corpus line changes which composed formulas are picked, so
regenerate after a change to the corpus, the grammar fixtures or KaTeX. The
design is in [rust-checker-design.md](../../docs/rust-checker-design.md),
sections 3 and 4.

`--self-check` fails unless every grammar fixture is labelled as its `valid`
says and a list of hand cases for `foreign`, `scan` and `def_end` holds.

### Row format

One line per `source` and `display` pair of a stratum:

```json
{
  "source": "x^}",
  "display": false,
  "kind": "insert",
  "warn": ["token", 1, 1, "expected-script-group"]
}
```

- `kind`: the mutation, only in the two mutant files.
- `warn`, `error`: what KaTeX does under `strict: "warn"` and `"error"`, as
  `["ok"]` or `[position_kind, position, length, class]`. `error` is left out
  when it equals `warn`.
- `strict`: only in a row labelled under one setting, from a fixture with a
  `strict` field. `"default"` has `warn` alone, `"error"` has `error` alone.
- `position_kind`: `token` (a position inside the source), `eof` (at its end),
  `foreign` (a position in a macro body, not in the source), `none` (no
  position) or `crash` (KaTeX threw something other than a `ParseError`).
- `position`, `length`: UTF-16 units, or `null` for `foreign`, `none` and
  `crash`.
- `class`: an id from the message table in `label.mjs`, `other` for a message
  it does not know, `crash` for a crash. KaTeX's message is never stored.
- A fifth element, when it applies: `{"scan": n}`, the offset of the `{` or `[`
  of the argument KaTeX was still reading at the end, or `{"def_end": n}`, the
  offset of the closing brace of the definition body that holds `position`.

To find `scan`, `label.mjs` puts an undefined command after each opener that
is still open and keeps the first that leaves the end error unchanged. A `[`
left behind by a `}` is tried last (`\substack{a\\[x}`).

Its tokens follow KaTeX in one more way: some arguments are read with `%` as an
ordinary character, not as the start of a comment. KaTeX 0.19.1 does this for
url arguments (`\url`, `\href`, `\includegraphics`) and for raw arguments
(`\htmlClass`, `\htmlData`, `\htmlId`, `\htmlStyle` and the options of
`\includegraphics`), so `\htmlClass{a%b}{x}` renders under `"warn"`. It does not
hold if an outer argument was scanned first: `\frac{\url{a%b}}{}` fails.

## allow.jsonl

`rust/fixtures/check/allow.jsonl` is written by hand. It lists every row of the
files above on which `check` and KaTeX disagree about validity.
`cargo test --release -p katex-complete --test differential` reads it, and
fails on a disagreement that is not listed. The file holds one JSON object a
line; an entry, shown here on several lines, is:

```json
{
  "source": "\\raisebox1em xy",
  "display": false,
  "strict": "both",
  "reason": "size-lookahead"
}
```

- `source`, `display`: exactly those of a committed row.
- `strict`: `"both"`, `"default"` (`warn` only) or `"error"`.
- `reason`: an id of `REASONS` in
  `rust/crates/katex-complete/tests/support/compare.rs`: `expansion-lookahead`,
  `expand-tricks`, `size-lookahead`, `size-contents`,
  `definition-place`, `redefined-character`, `cd`, `tag-font`, `tmspace` or
  `other`. The sentence beside each id says what it covers.
- `note`: free text, required with `other`. A note that starts `bug:` marks a
  refusal that the grammar design does not list as intended.

To add an entry, run the test, confirm why `check` refuses the row (remove the
suspected construct and see that the rest agrees), pick the reason and append
the line. Over-lenient rows fail even when listed. The list cannot go stale: the
test fails on an entry that now agrees, that repeats another, or that names no
committed row. The last rule also keeps note formulas out of the file.

## memory-notes.mjs

```sh
KATEX_NOTES_DIR=<folder> node rust/oracle/memory-notes.mjs
KATEX_NOTES_DIR=<folder> node rust/oracle/memory-notes.mjs --folder <top-level folder>
npm run memory:eval:selftest   # needs cargo, not KATEX_NOTES_DIR
```

For the owner of the notes only. The counts evaluation of
[the memory design](../../docs/rust-memory-design.md), section 12.8: how often
the formula memory would have offered a formula of a folder of Markdown notes.
It reads the formulas with `notes-extract.mjs` and pipes them to
`cargo run --release --example memory_eval`. Without `KATEX_NOTES_DIR` it prints
a line and exits 0.

It prints integers and closed ids only and writes no file: nothing read from the
notes reaches stdout or stderr. It exits non-zero if a safety count is not 0, the
evaluation fails or there are no formulas. Run it with `node`, not `npm run`,
whose banner would print the folder name.

`memory-notes-selftest.mjs` runs it on made-up notes in a temporary folder and
fails if anything from them reaches the output, a file is written or
`git status` changes.

`notes-extract.mjs` is a module that prints nothing: it lists the Markdown files
of a folder and takes their formulas by the extraction rules below, so that
`notes.mjs` and `memory-notes.mjs` share one set of rules.

## notes.mjs

```sh
KATEX_NOTES_DIR=<folder> npm run oracle:notes
KATEX_NOTES_DIR=<folder> npm run -s oracle:notes -- --folder <top-level folder>
npm run oracle:notes:selftest   # needs cargo, not KATEX_NOTES_DIR
```

The notes run of [the design](../../docs/rust-checker-design.md), section 4.5.
It reads the Markdown files (`.md`) of a folder, labels each formula with KaTeX
under both settings and pipes each distinct `(source, display)` once to
`cargo run --release --example check`. Without `KATEX_NOTES_DIR` it prints a
line and exits 0. It does not run in CI; its self-test can.

It reports, per setting, for all formulas and for distinct ones: rows, validity
agreement, over-strict and over-lenient rows, what KaTeX rejects (and of that,
what crashes it), and the misses by KaTeX class id, Rust `ErrorKind` and
construct. It exits non-zero unless, under each setting, agreement over distinct
formulas is at least 99.5% with no over-lenient row. With no rows the criterion
is not evaluated and the exit code is non-zero too.

Use `npm run -s` or `node rust/oracle/notes.mjs` with `--folder`: the banner of a
plain `npm run` prints the folder name. If the checker panics, the run prints the
row number and, with `KATEX_NOTES_REPORT` set, writes that formula to the report.

### Privacy

The notes are private. The output holds counts and closed ids only: top-level
folders are numbered, and a construct is a catalog command or environment name,
or `other`. The stderr of the checker is dropped, and an error is shown by its
type. Set `KATEX_NOTES_REPORT` to a file for the folder names and the formulas
of the misses. A path in the repository (or another worktree of it) or in the
notes folder is refused, as are a UNC or device path and an existing file that
is not an earlier report. Delete that file afterwards, and never copy a formula
from it into the repository: write a made-up one that shows the same miss.

### Extraction rules

- A file that is not valid UTF-8 is skipped and counted. CRLF becomes LF.
- Fenced code blocks (three or more backticks or tildes, at any indentation,
  also inside block quotes and on the line of a list marker) are skipped. An
  unclosed one runs to the end of the
  file or of its block quote. Indented code blocks are not recognised.
- Block quote and callout markers (`>`) are stripped. A formula cannot cross a
  fence or a change of quote depth. While a `$$` or `\[` that started or ended
  its line is open, up to the next blank line, only the markers of the quote it
  is in are stripped. One opened in the middle of a line, between other text,
  does not protect a `>`.
- An inline code span (a run of backticks up to an equal run in the same
  paragraph) is skipped. A formula that opens first holds its backticks.
- A backslash takes the next character with it, so `\$` is a dollar sign and
  `\\[` opens nothing.
- `$$…$$` and `\[…\]` are display formulas and may hold blank lines.
- `$…$` and `\(…\)` are inline formulas within one paragraph (paragraphs end
  at blank lines only).
- An opening `$` must not be followed by white space. The next `$` closes it
  if no white space precedes it and no digit follows it; otherwise the opening
  one is a dollar sign.
- A closing delimiter inside braces, as in `$\text{if $x$}$`, is passed over if
  there is one outside them.
- A formula is the text between its delimiters, untrimmed. One that is only
  white space is excluded as `empty`; one the labeller cannot handle, as
  `oracle-error`.
- Front matter and HTML comments are read like other text. Symbolic links are
  not followed.

### Constructs

The construct of a miss is the command or environment at an anchor token or, if
that token is none, the nearest one before it. For an over-lenient row the
anchor is the token at KaTeX's position (the last token at the end). The checker
prints no span, so for an over-strict row the script gives it every prefix of the
formula: the anchor is the token from which all longer prefixes get the same
`ErrorKind`.

## The evaluation set

```sh
npm run evalset:check                 # eval/check.mjs on every set
npm run evalset:report                # the same, writing the report files
node rust/oracle/eval/testdata/selftest.mjs   # harvest and filter, on invented files
npm run eval:notes:selftest
```

`eval/check.mjs` runs `katex-eval` (cut, run, simulate, score), renders the
edits with KaTeX (`eval/validity.mjs`) and compares the report with the
committed one. How to use it and how to submit a producer is in
[the evaluation set's README](../fixtures/eval/README.md).

The frozen set v1 is built from downloaded sources, once, with the owner's
approval (done 2026-12-30): `eval/sources.json` pins the files by commit and
SHA-256,
`eval/fetch.mjs` downloads them into a new empty folder outside the repository,
`eval/harvest.py` (run with `python -I`) takes the math out of them without
running any of it, and `eval/filter.mjs` keeps what KaTeX renders. Each script's
header gives its usage. CI runs none of them.

`eval-notes.mjs` cuts the same cases from the owner's notes and prints counts
only; only the owner runs it
([command](../fixtures/eval/README.md#your-own-notes-owner-only)).
`eval-notes-selftest.mjs` runs it on made-up notes.

## Release scripts

In `scripts/`, not here:

| Script                | What it does                                                 |
| --------------------- | ------------------------------------------------------------ |
| `release-check.mjs`   | `npm run release:check`: everything to be published is ready |
| `release-publish.mjs` | Prints the publish plan; publishes only in the workflow      |
| `sync-licenses.mjs`   | Keeps the license copies equal to the root's (`--check`)     |

See [docs/releasing.md](../../docs/releasing.md).
