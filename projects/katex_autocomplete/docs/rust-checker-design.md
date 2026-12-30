# M3 design: checker and oracle harness

Status: implemented (T1 to T7), 2026-12-23; results in 5.3. Builds on [the plan](rust-engine-plan.md) and
[the M2 design](rust-grammar-design.md) (sections 6, 9, 11, 13 and "Changes
found during implementation").

The code now targets KaTeX 0.19.1; the M5 changes are in
[the M5 design](rust-tauri-design.md). KaTeX facts below are for 0.17.0, as
measured then, with `throwOnError: true` and `trust: false`.
"warn" is `Strictness::Default`, "error" is `Strictness::Error`. The six rows of
table 6.4 from "Redefining a name" down are measured on 0.19.1.

## 1. Scope

M3 delivers:

- `check`: whole-formula checking with error spans, in both settings.
- An oracle that labels a committed corpus with real KaTeX.
- A Rust differential test that reports and gates agreement.
- A local run over the owner's note formulas.
- The diagnostic and grammar fixes in section 6.

M3 leaves to later:

| Item                                        | Milestone |
| ------------------------------------------- | --------- |
| `Engine`, `Engine::check`, candidates       | M4        |
| Human-readable messages and quick fixes     | M4        |
| Tauri `check` command                       | M5        |
| Incremental checking (checkpoint cache)     | if needed |
| Matching KaTeX's message text or its length | never     |

## 2. Public API

### 2.1 Signatures

New module `grammar/checker.rs` (`grammar/check.rs` already exists), declared
`pub(crate)`. The crate root re-exports `check`, `CheckOptions` and
`CheckResult` straight from it. `grammar` itself cannot re-export `check`: it
already imports `check::check` under that name.

```rust
/// Settings for one `check` call.
#[derive(Clone, Copy, Debug)]
pub struct CheckOptions<'a> {
    pub mode: MathMode,                 // Inline | Display
    pub strictness: Strictness,         // Default = KaTeX "warn"
    pub macros: &'a [Macro],            // host macros
    pub encoding: PositionEncoding,     // of the returned spans
}
impl Default for CheckOptions<'_> { /* Inline, Default, no macros, Utf8 */ }

#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct CheckResult {
    /// Errors in the order they are met, then one per open construct. Two
    /// come later (section 2.2). Empty means KaTeX is expected to render the
    /// source.
    pub diagnostics: Vec<Diagnostic>,
}
impl CheckResult {
    pub fn is_valid(&self) -> bool;
}

/// Compiles the macros, then checks. For one-off calls.
pub fn check(source: &str, options: &CheckOptions<'_>)
    -> Result<CheckResult, MacroError>;

impl Grammar {
    /// The same check with an already compiled grammar. For hosts that call
    /// often, and for M4's `Engine`.
    pub fn check(self: &Arc<Self>, source: &str, encoding: PositionEncoding)
        -> CheckResult;
}

#[non_exhaustive]
pub struct Diagnostic {
    pub span: Span,
    pub kind: ErrorKind,
    /// Where the unfinished construct begins. Set for end-of-input errors.
    pub opener: Option<Span>,
}
```

Before 0.1.0 `CheckOptions` became `#[non_exhaustive]` too: outside the crate
it is built with `Default` and `with_*` methods
([release design](rust-release-design.md), section 16).

`ErrorKind` gains `Unclosed`. It is already `non_exhaustive`. `Diagnostic`
gains a field, which is breaking, but nothing is published yet.

### 2.2 Relation to `analyze` and the grammar

|                      | `analyze`                    | `check`                      |
| -------------------- | ---------------------------- | ---------------------------- |
| Input                | text up to the cursor        | the whole source             |
| Unfinished last word | held back as `partial`       | fed like any other token     |
| Open constructs      | no diagnostic, use `closers` | one diagnostic each          |
| Purpose              | completion                   | validity and error reporting |

`check` lexes every token with `state.lex_mode()` and passes each to
`Recovery`. It must not call `analyze`: today `analyze("\\foo")` returns no
diagnostic, because the word is partial (probed).

Invariant, tested over every fixture and corpus line:

```text
check(s).is_valid()  ==  (feed_source(s) is Ok  &&  state.is_complete())
```

Only the first diagnostic is meant to match KaTeX, which stops at its first
error. Later diagnostics are best effort.

`check`, unlike `analyze`, holds back two diagnostics that KaTeX raises only
after reading on:

- `\tag` in inline math is listed last (`x\tag}` gives `UnmatchedCloser`, then
  `DisplayOnly`).
- A `{` where a delimiter belongs is listed when its group closes. It goes
  before what was found in the group if that is only commands of the catalog or
  redefined characters that the library does not follow; its other refusals
  there (a command in a braced size, size lookahead, the expansion budget) stay
  first.

`analyze` reports both at once.

### 2.3 Macros and strictness

Both are compiled into `Grammar` by `Grammar::new(mode, strictness, macros)`.
`check` adds nothing: it starts a state from that grammar. An invalid host macro
is a `MacroError`, never a diagnostic. An error inside a host macro's expansion
is reported at the use site.

### 2.4 End of input

After the last token, if the state is not complete, `check` emits:

| State at the end                        | `kind`                                           | `span`               | `opener`    |
| --------------------------------------- | ------------------------------------------------ | -------------------- | ----------- |
| `%` comment open (error only)           | `UnterminatedComment`                            | the comment          | none        |
| `\verb` open                            | `UnterminatedVerb`                               | the verb token       | none        |
| pending `^` or `_`                      | `MissingArgument`                                | the operator         | none        |
| unbraced size or number, not acceptable | `InvalidSize`, `InvalidNumber` or `InvalidColor` | literal start..`len` | none        |
| command, `\def` or name short           | `MissingArgument`                                | `len..len`           | the command |
| `{`, `\left`, `\begin`, etc.            | `Unclosed`                                       | `len..len`           | that token  |

One diagnostic per open construct, innermost first. They are emitted also when
earlier errors exist: the comparison rule in 3.3 needs the openers.

The literal row is needed because KaTeX points at the literal, not at the end
(probed: `\kern1` 5+1, `\hskip 2` 7+1, `\rule{1em}1` 10+1, `\kern1e` 5+2,
`{\kern1` 6+1). Today every token of these is accepted and the state is only
incomplete. An empty literal (`\kern`, KaTeX 5+0) is "command short":
`MissingArgument` at `len..len`. A braced literal left open (`\kern{1em`) is
`Unclosed` with its `{`.

### 2.5 Opener offsets

M2 keeps no positions. The checker keeps them beside the state, not in it, so
equality, hashing and the vocabulary mask are untouched.

- A `Vec<u32>` parallel to `state.stack`, plus one offset per splice (macro
  arguments live in `state.splices`, not on the stack).
- After each accepted token, truncate to the new depth. New entries take the
  token's start.
- An entry keeps its offset when the same construct replaces its frame: a cell
  advance, `\left`'s call becoming its list, `\begin`'s name becoming the first
  cell.
- Two more offsets: the last `^`/`_`, and the start of the current literal
  (`{name}`, colour, size, number; the brace if it has one).

The exact frame transitions for `\begin` are unverified. A test per construct
must pin them.

## 3. Span semantics

### 3.1 What KaTeX reports

- `position` and `length` are UTF-16 units. Some errors have neither.
- A missing closer or argument gives `position = source length`, `length = 0`.
- An error inside a macro body points into the body text, not the source.
  Probed: with `\dbl` = `x^1^2`, `abc\dbl` reports position 3, which is an
  offset into the expansion.
- Some invalid inputs throw a plain `Error` or `TypeError`. Any throw is
  invalid.

The oracle detects a foreign position by rebuilding the `at position N: …`
message from the source, `position` and `length`, as `ParseError.ts` does. A
mismatch means foreign. Research flagged all its spot checks this way; a chance
match is possible.

### 3.2 Rust span per error class

"K" is where KaTeX points. Rows were probed for this document unless marked
(R), which come from the M3 research probes.

| Error                                    | Rust span                    | K                      |
| ---------------------------------------- | ---------------------------- | ---------------------- |
| Unknown command                          | the command                  | same                   |
| Lone `\` at the end                      | the `\`                      | same                   |
| Wrong argument count (too few)           | the token that cannot be one | same, or end (R)       |
| `&` outside an alignment                 | the `&`                      | same                   |
| Stray `}`, `\right`, `\end`, `$`         | the closer                   | same                   |
| Unclosed construct                       | `len..len` with `opener`     | end                    |
| Double superscript or subscript          | the second `^`, `_` or `'`   | same                   |
| `^`/`_` before `}`, `&`, `^`, `_` or end | **the first operator**       | same                   |
| Function as a script                     | the function                 | same                   |
| `\limits` without operator               | `\limits`                    | same                   |
| Unknown environment                      | **the whole `{name}`**       | same                   |
| Mismatched `\end`                        | **`\end{name}`**             | `\end`                 |
| Bad colour, size, unit, number           | **the whole argument**       | same                   |
| `\middle` without `\left`                | `\middle`                    | the delimiter after it |
| Display-only environment inline          | **`\begin{name}`**           | no position            |
| `\hline` not at row start                | `\hline`                     | no position            |
| `\tag` inline, second `\tag`             | `\tag`                       | no position (R)        |
| `\verb` without its end                  | the verb token               | no position            |
| `%` at the end under "error"             | the comment                  | no position            |
| Character refused under "error"          | the character                | same                   |

Bold rows change today's behaviour (section 6). A control word's span keeps its
trailing whitespace, as KaTeX's does.

### 3.3 Comparison rule

Let K be KaTeX's record and R the first diagnostic of `check` in UTF-16. An
"end diagnostic" is an `Unclosed` or `MissingArgument` with span `len..len`.

1. **Validity** must always agree.
2. **Token class** (`K.position < len`, message check passes): agree if
   `R.start == K.position`. Ends are not compared: they differ only by group
   width and trailing space. Overlap is not enough.
3. **End class** (`K.position == len`): agree if R is an end diagnostic. One
   other case agrees. KaTeX reads the whole argument of a command or macro
   before it parses any of it, so it can report the missing `}` while we report
   an error inside. The row then carries `scan`, the offset of that argument's
   `{` or `[`, and agrees if `R.start > scan` and some end diagnostic is
   `Unclosed` with its opener at `scan`. A wrong error before `scan` still
   fails. A row without `scan` (a plain group, `\left`, an environment) has no
   second case: in `{a x` only an end diagnostic agrees.
4. **Validity only:** no position, foreign position, non-`ParseError` throw.
5. **Span exceptions.** They apply only to a row that fails rule 2 or 3, and
   are counted, not listed:

| Id  | Condition, all parts required                                                                 | Case                                                  |
| --- | --------------------------------------------------------------------------------------------- | ----------------------------------------------------- |
| E1  | `R.kind` is `MiddleWithoutLeft` and `R.start < K.position`                                    | we keep `\middle`; KaTeX points at its delimiter      |
| E3  | `K.position` is inside the body of a definition command (`def_end`) and `R.start` is after it | KaTeX points into the definition, we point at the use |

Each exception may cover at most 1% of the positioned invalid rows, pooled per
setting; above that the test fails. In the research samples E1 covers about
0.3% and E3 at most 0.6%.

There is no exception by KaTeX message class. `\def\a{x^1^2}\a` (K 10, R 13)
has the class of any double superscript, so a class rule would drop all of
them. Infix and colour errors need no exception: 17 of 18 infix rows in the
research mutants already agree (the other has no position), and the colour
misses are the anchor fixed in 6.2.

## 4. Differential harness

### 4.1 Corpus

| Stratum                | Source                                             | Rows (about)  | Committed |
| ---------------------- | -------------------------------------------------- | ------------- | --------- |
| `corpus`               | `rust/fixtures/corpus.jsonl` (catalog, TS, nested) | 2,431         | yes       |
| `fixtures`             | `rust/fixtures/grammar/*.jsonl`                    | 1,256 / 1,260 | yes       |
| `composed`             | valid formulas composed from corpus formulas       | 3,000         | yes       |
| `composed-definitions` | the same, with a definition or expansion trick     | up to 200     | yes       |
| `mutants-corpus`       | one edit on 500 corpus formulas                    | 4,800         | yes       |
| `mutants-composed`     | one edit on 500 composed formulas                  | 6,300         | yes       |
| `notes`                | the owner's notes                                  | about 69,000  | **never** |

About 17,800 rows per setting.

**Composed formulas.** Pick two or three corpus formulas and put them in one of
ten wrappers (`\frac`, `\left\right`, `aligned`, `\sqrt`, `\text`, `\over`,
`pmatrix`, `\sum`, a font, a script). Keep those KaTeX renders under "warn". They
are built without the Rust grammar, so they can find over-strictness. The
random walk cannot.

Picks that use `\def`-family commands, `\newcommand`, `\let`, `\futurelet`,
`\expandafter`, `\noexpand` or `\TextOrMath` **go to a stratum of their own**,
`composed-definitions`, of up to 200 rows. Wrapping multiplies known refusals
(design section 13): in the 3,000-row research sample such rows are 186, and 42
of the 47 misses (144 of 186 agree, 77.4%). The stratum is printed but is not
in the pooled figure and has no percentage floor. Every miss in it must be in
`allow.jsonl`, so it cannot get worse unnoticed. It is not mutated. See open
question 1.

**Mutation kinds.** Delete, duplicate, insert, replace, swap adjacent,
truncate; delete `{`, delete `}`, stray `}`; break `\left`/`\right`/`\middle`;
insert `&` or `\\`; second script; `\hline`; change an environment name;
misspell a command; flip display mode. Token spans come from KaTeX's `Lexer`,
and the edit is spliced into the source so comments and spaces survive. Each RNG
is seeded from `(seed, source, display, kind, round)`. Rare kinds
(`left-right`, `env-name`, `double-script`) get three rounds. `\hline` gets half
a round: it was 10% of mutants and mostly invalid.

### 4.2 Files

```text
rust/oracle/label.mjs               KaTeX call, position kind, error class
rust/oracle/mutate.mjs              composed and mutated sources
rust/oracle/build-expectations.mjs  writes the files below; --check
rust/oracle/notes.mjs               local notes run
rust/fixtures/check/{corpus,fixtures,composed,composed-definitions,mutants-corpus,mutants-composed}.jsonl
rust/fixtures/check/spans.jsonl     hand-written span cases
rust/fixtures/check/allow.jsonl     listed disagreements
```

One row per source and mode: `build-expectations.mjs` removes duplicates of
`(source, display)` within a stratum, merging their settings (the research
mutants-corpus sample has 4,760 rows but 4,234 distinct ones, fixtures 1,212 and
about 1,153). `error` is left out when equal to `warn`.

```json
{
  "source": "x^}",
  "display": false,
  "kind": "insert",
  "warn": ["token", 1, 1, "expected-group"]
}
```

- `warn`/`error`: `["ok"]` or `[position_kind, position, length, class]`.
- `position_kind`: `token`, `eof`, `foreign`, `none`, `crash`.
- `position`, `length`: UTF-16; `null` where unused.
- `class`: an id from a closed table of KaTeX messages in `label.mjs`; an
  unknown message is `other`. The message itself is not stored, since it quotes
  the input.
- An optional fifth element holds `{"scan": n}` or `{"def_end": n}` for 3.3.
  `scan` is set when the message starts "Unexpected end of input in a macro
  argument". To find it, `label.mjs` inserts an undefined command after each
  unmatched `{` or `[`, leftmost first. The first brace after which KaTeX still
  reports the same end error was not parsed: that is the argument (probed:
  `\frac{`, `\text{`, `\mathrm{`, `\sqrt[` keep the end error; `{`, `x^{`,
  `\sqrt{`, `\left(` report the inserted command). No such brace (`\hat`) means
  no `scan`. `def_end` is the closing brace of the definition body that holds
  `position`.
- KaTeX writes input text to the console (`\message`, `\show`, missing
  character metrics), so the scripts silence `console` and write with
  `process.stdout`.
- A fixtures row with a `strict` field keeps only that setting, and the row
  keeps the field (`"strict":"default"` with only `warn`, `"strict":"error"`
  with only `error`), so it cannot be mistaken for "both equal".
- `foreign`, `none` and `crash` records have `null` position and length; a
  `crash` record's class is `crash`.
- `scan` detection treats `%` as an ordinary character inside a raw url
  argument (`\url`, `\href`, `\includegraphics`) read directly, which a KaTeX
  probe decides. An unmatched `[` inside a group that later closed is tried
  after all still-open openers, and only if inserting `]` after it changes the
  outcome.

The plan's `{source, mode, valid, error_position}` shape cannot tell "end",
"foreign" and "none" apart, so it is replaced.

Expected size is about 3 MB (research: 4,760 rows are 1.2 MB with a longer
shape).

`spans.jsonl` holds hand cases with the expected Rust `kind`, `span` and
`opener`: the full diagnostic list, at least one row per `ErrorKind` and per
unclosed construct, unfinished literals, inputs where an early error would be
wrong (`{a x`), host macro use sites, and cases with a non-BMP prefix in both encodings. Positionless
classes can only be tested here.

`allow.jsonl`:

```json
{
  "source": "\\pmod\\frac12",
  "display": false,
  "strict": "both",
  "reason": "expansion-lookahead"
}
```

Reasons are a closed list in `compare.rs`, each with a sentence and a pointer to
design section 13: `expansion-lookahead`, `expand-tricks`, `size-lookahead`,
`size-contents`, `definition-place`, `redefined-character`, `cd`, `tag-font`,
`other` (needs a `note`). `text-or-math` was dropped in M4, when the grammar
began to read `\TextOrMath` (a183f86), and `tmspace` on 2026-12-30, when it
began to read `\tmspace`. A row that now agrees
makes the test fail, so the list cannot go stale. The test also fails on an
entry whose `(source, display)` is not a row of a committed stratum, which keeps
note formulas out of the file.

### 4.3 How comparison runs

- `tests/support/compare.rs` holds the rule of 3.3. `tests/support/json.rs`
  takes over the small parser in `core_fixtures.rs` (written in T1, since both
  `tests/check.rs` and the differential test need it). No new dependency.
- `tests/differential.rs` reads the committed files. It needs no Node.
- `examples/check.rs` reads the same rows from stdin and uses the same
  `compare.rs`. It serves the notes run and fresh seeds. By default it prints
  row numbers, class ids and counts only. `--show-sources` adds the formulas,
  for fresh seeds. A panic hook prints only the row number.

### 4.4 Report

Per setting and stratum:

- validity: rows, agreements, over-strict, over-lenient;
- the same per mutation kind;
- span: token class, end class without `scan` and end class with `scan`
  separately, with misses per error class;
- in the `scan` group, how many agreed by an end diagnostic and how many by an
  error inside the argument;
- exclusions: ok, none, foreign, crash, and exceptions E1 and E3.

The test prints this table with `--nocapture`, and prints up to 50 unlisted
disagreements on failure.

### 4.5 Notes run

`KATEX_NOTES_DIR` enables `node rust/oracle/notes.mjs`. Unset means skip. It
extracts `$…$` and `$$…$$` in memory, labels them and pipes rows to
`examples/check.rs`. It never runs in CI. It reports "all" and "unique"
separately, with a folder filter.

**Pass criterion.** For each setting, over unique formulas: validity agreement
at least 99.5% and no over-lenient row, else a non-zero exit. Misses are
reported by KaTeX class id, Rust `ErrorKind` and construct (a catalog command or
environment name, otherwise `other`).

**Privacy.** The output holds counts and these closed ids only:

- `notes.mjs` never passes `--show-sources`.
- It silences `console`, captures the child's stderr and discards it, and
  catches every error, printing its type only (Node, JSON and Rust panic
  messages can quote input).
- Formula text is written only to the file named by `KATEX_NOTES_REPORT`, which
  must resolve outside the repository. `notes.mjs` writes it from the row
  numbers.
- **A note formula is never copied into a repository file** (`allow.jsonl`,
  `spans.jsonl`, fixtures, tests, docs or a commit message). To explain a miss,
  write a minimal synthetic reproduction.

Research measured 69,019 formulas (32,623 unique), not the plan's "about
4,500", and 100% validity agreement with today's grammar (not rerun here).
`\(…\)` and `\[…\]` were not extracted; `notes.mjs` should add them.

## 5. Targets

### 5.1 Validity

Under **each** setting:

1. Pooled agreement over the committed strata, without `composed-definitions`,
   is at least **99.5%**. Listed rows count as disagreements.
2. Every disagreement is in `allow.jsonl` with a reason.
3. Zero over-lenient rows, listed or not. That is true of the samples today.
4. Floors: 99.5% for `corpus`, `composed`, `mutants-corpus` and
   `mutants-composed`. `fixtures` has no floor: it grows with every edge case,
   and its 18 misses in 1,153 distinct rows are already 98.44%. Rule 2 gates it.
5. The notes run has its own criterion (4.5).

Baseline with today's grammar (first refusal plus `is_complete`):

| Stratum          | Agreement ("warn")             | Source             |
| ---------------- | ------------------------------ | ------------------ |
| corpus           | 99.75% (6 misses)              | research, rerun    |
| fixtures         | 98.51% (18 misses)             | research, rerun    |
| mutants-corpus   | 99.62% (18 misses)             | rerun for this doc |
| mutants-composed | 99.54% (29 misses)             | research, rerun    |
| composed         | 98.43% (47 misses), unfiltered | rerun for this doc |

Pooled, unfiltered, that is about 99.3%: **not enough**.

With the composed split of 4.1, measured on the research sample by dropping the
rows that move to `composed-definitions`:

| Stratum          | Rows left | Misses                             |
| ---------------- | --------- | ---------------------------------- |
| composed         | 2,814     | 5 (99.82%), all macros as a script |
| mutants-composed | 5,997     | 2 (99.97%)                         |

Pooled that is about 99.7%. The real generator refills to 3,000 rows and removes
duplicates, so T3 measures it again.

### 5.2 Spans

Each measure is gated under **each** setting. The denominator is every row where
KaTeX gives a usable position (token or end class), less the rows under E1 and
E3. A missing Rust diagnostic, including a row Rust accepts, is a miss.

| Measure                                 | Baseline                      | Target |
| --------------------------------------- | ----------------------------- | ------ |
| Token class, mutants-corpus, same start | 86.2% (93.7% overlap widened) | ≥ 95%  |
| Token class, mutants-composed           | 74.3% (90.2% overlap widened) | ≥ 90%  |
| End class without `scan`, both mutants  | 97.2% (630 of 648), proxy     | ≥ 98%  |
| End class with `scan`, both mutants     | 99.6% (1,072 of 1,076), proxy | ≥ 99%  |
| `spans.jsonl`                           | none                          | 100%   |

"Overlap widened" is an upper-bound hint, not the rule of 3.3, so the two token
targets are estimates. The end-class proxies ran under "warn" on the research
mutants, counting a row where `feed_source` refuses nothing as an end
diagnostic (today none is actually emitted), before E1. Of the 1,072, 808 are
end diagnostics and 264 are errors inside the argument. T7 sets the gate to the
target, or, if higher, to the measured value minus 0.5 points. A miss below a
target is a bug to fix, not a reason to lower it. Span misses are reported by
class, not listed row by row.

`spans.jsonl` is the real proof that "error spans point at the right token". The
percentages guard against drift.

### 5.3 Results

Measured on 2026-12-24 on the committed strata, under "warn" / "error", and
measured again on 2026-12-28 after the grammar began to read `\TextOrMath` in
M4 (a183f86; `cargo test --release -p katex-complete --test differential --
--nocapture`). The tables give the 2026-12-28 figures. Every disagreement is
listed in `allow.jsonl`, listed rows count as disagreements, and no row is
over-lenient.

| Stratum                    | Rows ("warn" / "error") | Over-strict | Agreement       |
| -------------------------- | ----------------------- | ----------- | --------------- |
| corpus                     | 2,431 / 2,431           | 4 / 4       | 99.84% / 99.84% |
| fixtures                   | 1,256 / 1,260           | 18 / 15     | 98.57% / 98.81% |
| composed                   | 3,000 / 3,000           | 1 / 1       | 99.97% / 99.97% |
| composed-definitions       | 200 / 200               | 36 / 36     | 82.00% / 82.00% |
| mutants-corpus             | 4,545 / 4,545           | 11 / 11     | 99.76% / 99.76% |
| mutants-composed           | 6,975 / 6,975           | 8 / 8       | 99.89% / 99.89% |
| pooled (without the trick) | 18,207 / 18,211         | 42 / 39     | 99.77% / 99.79% |

On 2026-12-24 corpus had 6 / 6 misses, composed-definitions 44 / 44,
mutants-corpus 13 / 13 and the pooled figure was 99.75% / 99.76%.

"Without the trick" means without `composed-definitions`. Spans, as agreeing
rows of all rows:

| Measure                  | "warn"               | "error"              | Gate   |
| ------------------------ | -------------------- | -------------------- | ------ |
| Token, mutants-corpus    | 1,942/1,954 (99.39%) | 1,952/1,965 (99.34%) | 98.53% |
| Token, mutants-composed  | 3,633/3,662 (99.21%) | 3,635/3,670 (99.05%) | 98.55% |
| End without `scan`, both | 727/729 (99.73%)     | 714/717 (99.58%)     | 99.08% |
| End with `scan`, both    | 957/958 (99.90%)     | 945/946 (99.89%)     | 99.08% |

Each span gate is the lower of the two values measured on 2026-12-24 minus 0.5
points, which is above the target of 5.2 in every case. The validity gates are
those of 5.1.
The `fixtures` spans are lower (token 83.90% / 85.92%; end 35% / 21% without
`scan` on 20 / 19 rows), mostly refusals inside `CD` and unfinished macro
arguments; they are printed and not gated.

Exceptions, of 7,618 / 7,651 positioned rows: E1 29 rows (0.38%), E3 12
(0.16%), under each setting; the cap is 1%.

On 2026-12-28 `allow.jsonl` had 77 entries (153 disagreements counted per
setting). It had 88
(177) until the 11 `text-or-math` entries left with a183f86.

| Reason                | Entries |
| --------------------- | ------- |
| `expand-tricks`       | 27      |
| `redefined-character` | 9       |
| `size-contents`       | 6       |
| `tmspace`             | 6       |
| `expansion-lookahead` | 4       |
| `cd`                  | 4       |
| `definition-place`    | 3       |
| `tag-font`            | 3       |
| `size-lookahead`      | 1       |
| `other`, section 13   | 7       |
| `other`, `bug:`       | 7       |

The `bug:` entries are over-strict refusals that section 13 of the grammar
design does not list (the `bug:` rows of 6.4). After M9, four `bug:` rows
(three kinds) left the file with the fixes of 6.5, which leaves 72 entries, 5 of
them `bug:`.

On 2026-12-30 the definition fixes (below 6.4) removed four more `bug:` rows and
kept one, which leaves 68 entries. The same day the grammar began to read
`\tmspace`, and its 6 entries left, which leaves 62.

Notes run (4.5), repeated after the review fixes of 6.5 with the same counts:
68,982 formulas (32,629 unique), 100% validity agreement under both settings, no
over-strict and no over-lenient row. KaTeX rejects 992 / 997 formulas (802 / 807
unique) and crashes on none. The criterion passes under both settings.

## 6. Fixes the baseline showed

### 6.1 Diagnostics and recovery (required)

| Fix                                | Evidence (Rust today, KaTeX)                                                                                                                                        |
| ---------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Script operator before `&` or `^`  | `x^&`, `x^^`: `MissingArgument` plus a second diagnostic, both on the second token. KaTeX: one error, on the first `^`.                                             |
| Report at end of input             | `\frac{a}`, `{x`, `\sqrt`, `x^`, `\verb\|a`: no diagnostic. KaTeX rejects all five.                                                                                 |
| Keep the real kind                 | `\kern{1em\color}`: first `MissingArgument`, then `InvalidSize`. `x_\pmod{x}`: `MissingArgument` for `NotAllowedAsArgument`.                                        |
| No cascade after a bad environment | Inline `\begin{align}x\end{align}`: `DisplayOnly` then `UnknownEnvironment` on `x`. `\begin{foo}a\end{foo}`: extra `UnmatchedCloser`. KaTeX reports one error each. |
| No cascade inside a bad literal    | `\color{#ab}{x}`: `InvalidColor` then `MissingArgument`. Skip to the matching `}`.                                                                                  |
| Feed the last word                 | `\foo`, `x \`: no diagnostic. KaTeX: "Undefined control sequence" at 0, "Unexpected character" at 2.                                                                |

`MissingArgument` should be reported only when a construct really lacks an
argument. `tests/closers.rs` (near line 496) expects it today and needs
updating.

### 6.2 Anchors (required for the span target)

| Input                          | Rust today           | KaTeX (position, length) | Fix                  |
| ------------------------------ | -------------------- | ------------------------ | -------------------- |
| `x^}`, `x_}`                   | the `}`              | 1, 1 (the operator)      | span the operator    |
| `\begin{foo}…`                 | one letter           | 6, 5 (`{foo}`)           | span `{name}`        |
| `\begin{matrix}a\end{pmatrix}` | a letter in the name | 15, 4 (`\end`)           | span `\end{name}`    |
| `\color{#ab}{x}`               | the `}`              | 6, 5                     | span the argument    |
| `\kern1xx`                     | the first `x`        | 5, 3 (`1xx`)             | span from the number |
| inline `\begin{align}`         | the `}`              | none                     | span `\begin{name}`  |

A script operator is also the anchor before `&` (`x^&`, position of `^`) and a
second operator (`x^^`). Before `\right` or `\\`, KaTeX points at that token
("Got function … with no arguments"), so it stays.

### 6.3 Validity (done)

The gate did not need these. Both are fixed: the commands below are accepted,
by a fact per command in the catalog ("its expansion starts with one atom"),
taken by probing.

| Case                    | KaTeX renders, and so does the grammar                         |
| ----------------------- | -------------------------------------------------------------- |
| Some macros as a script | `x_\pmod{x}`, `x^\colon`, `x_\pod{x}`, `a_\mod{x}`, `x^\dotsx` |
| `_` inside `\pmod`      | `\pmod{_}`                                                     |

`x^\bmod` and `x_\sin` are correctly refused; keep them so.

`$x` is refused as `WrongMode`, in line with KaTeX's "Can't use function '$'
in math mode". `\def x{y} \grayH{x}` is different: KaTeX renders it, so
refusing it (`NotAllowedAsArgument`) is one of the over-strict refusals of 6.4,
"A KaTeX macro after a character is redefined".

### 6.4 Not fixed: allow-listed

| Refusal                                                                                     | Evidence: KaTeX renders                                                       |
| ------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------- |
| Expansion tricks                                                                            | `\expandafter`, `\noexpand`, `'\noexpand`                                     |
| A command inside a braced size                                                              | `\kern{1em\color}`, `\kern{\hline 1em}`, `\kern{1em\foo}`                     |
| Trailing content in `\hspace`                                                               | `\hspace{1em1em}`                                                             |
| Lookahead loses or reorders a token                                                         | `\rule1em}{1em}`, `\raisebox1em xy`                                           |
| A KaTeX macro after a character is redefined                                                | `\def[x]{x} \grayH{x}`, `\sum_{\xdef[x]{x}}^{\Eqcolon}`                       |
| Definitions inside `[...]`, `\futurelet` of a structural token                              | research mutant samples (not reprobed here)                                   |
| A catalog macro that looks ahead, or gets a command that does                               | `\pmod\frac12`, `\mod\mod{x}`                                                 |
| `\\` as the argument of `\mod` or `\pmod`                                                   | `\pmod \\ y`, `\pmod{\\} y`                                                   |
| A space, brace or `\\` after `\futurelet` of a character                                    | `x \futurelet y , z`, `x \futurelet y\\`                                      |
| A redefined character that occurs in the environment's name (`\end{...}`)                   | `\begin{matrix}\def a{a}\end{matrix}`                                         |
| A definition beside a `\tag`                                                                | `a\tag{1}\def\foo{x}` (display)                                               |
| A command, braces, parameter or left-over text in an argument of `\tmspace`                 | `\tmspace+{1mu}{\alpha}`, `\tmspace{+}{1mu x}{}`                              |
| Some forms in `CD`                                                                          | `\begin{CD}a\over b\end{CD}`, `@_`                                            |
| `\tag` in a font the grammar does not follow                                                | `\textbf{\texttt{$\tag{1}$}}` (display)                                       |
| `\genfrac` delimiter, `\mathchoice` with `\dotsb`                                           | `\genfrac{}{a!}{0pt}{}{a}{b}`, `\mathchoice\dotsb{}{}{}`                      |
| `alignedat` above 512 columns                                                               | `\begin{alignedat}{513}a\end{alignedat}`                                      |
| `\hline` or `&` in `\substack`                                                              | `\sum_{\substack{0 \\ \hline 1}} x`                                           |
| A macro parameter as an unbraced argument                                                   | `\def\d#1{\operatorname#1} \d{x}`                                             |
| A scanned argument's closing brace taken as a token, where something else must still follow | `\mathrm{\text{\show}}`, `x^\text{\show}`, `\mathrm{\def\a{y}\show}`          |
| Redefining a name that KaTeX's own macros use                                               | `\renewcommand\mapsfrom{x}\mapsfrom`, `\renewcommand{\mathreflectbox}[1]{#1}` |
| A macro that reads arguments as an unbraced argument                                        | `\set\set{x}`                                                                 |
| `bug:` `\futurelet` inside a braced `\big` delimiter                                        | `\big{\futurelet\s(}`                                                         |

Two kinds of definition were refused until 2026-12-30 and are accepted now:

- `\let`, `\show` and `\futurelet` with the closing brace of a scanned
  argument. `KaTeX` then reads the rest of the input as part of the argument
  (`\mathrm{\show} y`, `\frac{\iota}{\show} + \colon`). The library accepts the
  `}` where nothing but the end of the input must follow the argument: the
  command is in the outermost list, takes no further argument, and the argument
  made no local definition. `\futurelet` puts the `}` back, so
  `\mathrm{\futurelet\a x}` closes as usual.
- A definition inside the braces of a `\big` delimiter
  (`\big{\def\x{y} (}`). A local one ends with the braces. `\futurelet` is
  still refused there: the closers could not finish every such prefix, and error
  recovery expects the refusal. After `\global` or `\long` it is refused and
  recovered from in the same way.

`\TextOrMath{x}{y}` left this table in M4: the grammar reads it as a macro call
(a183f86, grammar design section 2), and its remaining refusals are in grammar
design section 13. The notes self-test plants `\raisebox1em xy` as its known
disagreement.

The `\rule` case is the `parseStringGroup` path (`Parser.ts` line 639): the
cached `}` joins the size string, whose regex is unanchored. The research flagged
this refusal of `\grayH` as a possible bug. It is the documented rule: the
same `\grayH{x}` is accepted alone and refused after `\def x{y}`.

Two refusals are also kept although KaTeX renders:

- `x^\dots` and `\sqrt\dots`. `\dots` looks at what follows it and starts with a
  space before an integral, so it is not accepted as an operand.
- A macro with parameters whose body ends the group that holds its definition
  while an argument is still to be read, as in
  `\begin{matrix}\def\a#1#2{#1&#2}\a{x}{y}\end{matrix}`. The call reads the
  definition until its last argument (`NotAllowedAsArgument`).

### 6.5 Fixed after the review

Each has a row in `rust/fixtures/grammar/arguments.jsonl`, or a test.

- After M9: characters past ASCII can be given a meaning, `\@char{65}` is
  accepted and never completed, a `\genfrac` style may hold `' . ? "`, and
  `\relax`, `\nonumber`, `\notag` and `\DOTSB/I/X` are accepted in an
  environment name. What is still refused is listed in the grammar design,
  "Changes found during implementation".

- `\includegraphics`: a marked `,` or `=` separates, as in KaTeX, which splits
  the raw string; a mark after a unit, and a second `=` after `alt`, are
  accepted.
- `|` is no `CD` arrow character inside `\set`, `\Set` and `\Braket`.
- `\operatorname*` and `\hspace*` cost one expansion more than the unstarred
  forms, and `\hspace*` more inside a walker.
- A complete colour, size or number ends before a following macro is expanded
  or a `|` is walked, so `feed` agrees with `check()`.
- A local definition replaces the one of its name that ends where it does, so
  redefining a name no longer makes reading quadratic.

## 7. Work breakdown

T1 to T7 are done (2026-12-23).

Core paths are under `rust/crates/katex-complete/`. All cargo runs use the one
`rust/target`, from PowerShell. No worktrees. Commit per topic on
`rust-engine`.

| #   | Task                   | Files                                                                                                                                                         | Acceptance                                                                                                                                                                         | After  |
| --- | ---------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------ |
| T1  | Checker core           | `src/grammar/{checker,mod,types,recover,analyze}.rs`, `src/lib.rs`, `tests/{check,core_fixtures}.rs` , `tests/support/json.rs`                                | section 2; end-of-input diagnostics and openers per construct; `analyze` converts `opener` under UTF-16 (non-BMP test); invariant of 2.2 on all fixtures; random bytes never panic | none   |
| T2  | Oracle                 | `rust/oracle/{label,mutate,build-expectations}.mjs`, `README.md`, `rust/fixtures/check/*.jsonl` except `spans` and `allow`, `package.json`                    | deterministic `--check`; fixtures labels match their `valid`; foreign, `scan` and `def_end` detection have test cases; no duplicate rows; row counts near 4.1                      | none   |
| T3  | Comparison harness     | `tests/{differential.rs,support/compare.rs}`, `examples/check.rs`                                                                                             | prints the report of 4.4; per-stratum counts equal the file line counts; at the T1 commit corpus misses are 6 and 6, fixtures 18 ("warn") and 15 ("error"); records the rest       | T1, T2 |
| T4  | Recovery and anchors   | `src/grammar/{recover,checker}.rs`, `tests/{check,closers}.rs`, `rust/fixtures/check/spans.jsonl`                                                             | 6.1 and 6.2; `spans.jsonl` passes; `analyze` tests pass                                                                                                                            | T1     |
| T5  | Script operand facts   | `src/grammar/{check,script,args}.rs`, `scripts/{extract-katex-grammar,generate-rust-catalog}.mjs`, generated catalog, `rust/fixtures/grammar/arguments.jsonl` | a fixture row per 6.3 accept and per keep-refused case (`x^\bmod`, `x_\sin`); differential test has no over-lenient row; `profile:check`, mask, prefix and walk gates pass         | T2, T3 |
| T6  | Notes run              | `rust/oracle/notes.mjs`, `README.md`                                                                                                                          | skips without the variable; the canary test below; runs on the owner's folder and meets 4.5                                                                                        | T2, T3 |
| T7  | Triage, gate, CI, docs | `rust/fixtures/check/allow.jsonl`, gate constants in `differential.rs`, `katex-rust.yml`, plan and design docs                                                | targets of section 5 met; every disagreement listed                                                                                                                                | T3-T6  |

**T1 notes.** `recover.rs` builds every `Diagnostic`, so it sets
`opener: None`. `analyze.rs` converts only `span` today and must convert
`opener` too, or byte offsets leak under UTF-16. Its converter is cheapest in
source order, so convert each opener with a second converter.

**T6 canary test.** Run `notes.mjs` on a temporary folder outside the repository
whose formulas hold a canary string, including `\message{…}`, a forced
disagreement and a forced child crash. The canary must be absent from stdout and
stderr, and `git status` must be unchanged.

Parallel:

- T1 with T2.
- Then T3 with T4. T3 touches only `differential.rs`, `compare.rs` and the
  example; T4 only `src`, `tests/{check,closers}.rs` and `spans.jsonl`.
- T5 after T3, beside T4 or T6. T4 and T5 change different files, but the
  working tree is shared, so a broken build in one blocks the other briefly.
- T6 after T3. T7 alone.

**CI additions** (`katex-rust.yml`):

- `npm run oracle:expectations -- --check` beside `oracle:check`.
- `cargo test --release -p katex-complete --test differential -- --nocapture`,
  so the report is in the log.
- `npm run oracle:notes:selftest` after `npm ci` (it needs cargo).
- `package.json`: add `oracle:expectations` and `oracle:notes`.

The existing path filters already cover the new files.

## 8. Risks and open questions

**Risks**

1. The gate depends on the composed split and on corpus proportions. A small
   stratum change moves the pooled figure. Per-stratum floors limit this.
2. Mutants of one formula are correlated, so the real confidence is lower than
   the row count suggests. The committed gate is exact; it says less about new
   seeds. Run other seeds locally.
3. Opener tracking infers frame transitions from outside the grammar. A wrong
   one gives a wrong opener silently. Test each construct.
4. Recovery after an error may leave frames that produce extra `Unclosed`
   diagnostics. Test with `spans.jsonl`; only the first diagnostic is gated.
5. Adding a corpus line changes which composed formulas are picked, so the
   diff of the committed files can be large.
6. Disk is small. Keep one target directory.

**Decisions on the open questions** (made for the owner on 2026-12-23; easy to
revisit)

1. `composed-definitions` stays out of the pooled figure, with every miss
   listed. Supporting `\TextOrMath`, `\noexpand`, `\expandafter` and
   definitions inside `[...]` costs a lot and helps almost nobody typing.
   (`\TextOrMath` was supported in M4 after all, because the completion engine
   guessed closers after it that KaTeX cannot render; a183f86.)
2. `\middle` keeps its own span, and a mismatched `\end` spans `\end{name}`.
   The checker points at what the person typed wrong; the comparison rule
   allows for KaTeX's anchor.
3. All notes folders count. The pass criterion is over unique formulas, and the
   report can be split by folder.

**Checked since this was written**

The oracle, the differential test and the span fixtures exist and run in CI
(T2, T3, T4). Validity under both settings and the span targets are measured by
them (5.3), and the notes run was made (5.3).

**Not verified**

- The KaTeX position-class table and the 8,160-mutant survey (section 3.2)
  come from research on 0.17.0 and were only spot-checked.
- The `scan` probe was run on the mutant samples (1,076 rows with a brace), not
  on the notes.
