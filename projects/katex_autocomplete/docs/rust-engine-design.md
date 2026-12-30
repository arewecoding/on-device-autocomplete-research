# M4 design: completion engine

Status: implemented (T1 to T15), 2026-12-28, on branch `rust-engine` from
7881325 (this design) to 2d07dc1; results in sections 12 and 13. Builds on
[the plan](rust-engine-plan.md), [the M2 design](rust-grammar-design.md) and
[the M3 design](rust-checker-design.md). It merges three competing designs; the
decisions below say which idea won and why.

The code now targets KaTeX 0.19.1; the M5 changes are in
[the M5 design](rust-tauri-design.md). KaTeX facts are for 0.17.0, as measured
then, with `throwOnError: true`. `‸` marks the cursor.
Source paths are under `rust/crates/`. Section 15 lists what was not verified.

## 1. Scope and principles

M4 delivers the `engine` module of `katex-complete`, the `katex-complete-cli`
crate, a ranking fixture file and a KaTeX oracle for completions.

1. **The grammar decides.** Every candidate, built in or from a provider, passes
   one validator (section 8). Providers only propose; the engine validates,
   scores, deduplicates and converts positions.
2. **The list is for choosing a word.** It opens for a command, an environment
   name, a delimiter or a script. Closing text is computed and returned in a
   separate slot.
3. **Enter is not stolen.** Each response says whether the first item may be
   preselected.
4. **Checked before cut.** Candidates are validated in rank order until the list
   is full (the TypeScript engine's `takeValidCandidates`, `engine.ts:664`).

Out of M4: memory store (M8), model, fuzzy matching, environment renaming,
analysis windowing, frequency learning, LSP and Tauri adapters.

## 2. Decisions

| #   | Decision                                                                  | Why                                                                                                                                   |
| --- | ------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------- |
| E1  | Providers return `Proposal`s in bytes; only the engine makes `Candidate`s | A model or memory store cannot emit text the grammar refuses, or get UTF-16 offsets wrong.                                            |
| E2  | The engine feeds its own state up to the replaced range                   | `analyze` leaves a control word at the cursor unread (`grammar/analyze.rs:65-72`): `analyze("\\frac")` has not read `\frac`.          |
| E3  | `Analysis::closers()` is never shown as a candidate                       | With a partial word it substitutes the shortest name: `\al` gives `\alef`, `\sq` gives `\sqcap` (probed).                             |
| E4  | Validation also reads the text after the cursor, against a baseline       | Without it `\sum_{}^{}` before `_{i}` is offered (double subscript) and an auto-paired `}` is doubled.                                |
| E5  | `close` is its own response field                                         | It is computed, not chosen; a host can bind it to a key or ghost text.                                                                |
| E6  | Ranking is one band plus small bonuses, no snippet boost                  | The TypeScript fixed snippet score (`engine.ts:59`) puts `\begin{aligned}` above `\alpha` for `\al`.                                  |
| E7  | A short hand-written popularity list, inside the bands                    | Core tier alone orders `\s` as sin, sum, sqrt and leaves `\cdots` below `\cdotp`.                                                     |
| E8  | Environment names include those the catalog gives no completion           | `align`, `equation`, `gather`, `split`, `CD` have `completion: None`; display blocks in Lattice need them. `permits` filters by mode. |
| E9  | Prefix matching is case-sensitive, with a low-ranked fallback             | `\S` and `\s` are different commands; the fallback still finds `\Sigma`.                                                              |
| E10 | The only selection wrap is `(sel)`                                        | It keeps one ported test unchanged. More wraps are not completion.                                                                    |
| E11 | `serde` is an optional feature, off by default                            | The library keeps no third-party runtime dependency; Tauri (M5) and the CLI turn it on.                                               |
| E12 | Sync, `Engine: Send + Sync`, no interior mutability                       | Plan D4. A slow provider runs off-thread and hands its result to `complete_with`.                                                     |

## 3. Layout

```text
katex-complete/src/
  engine/
    mod.rs          Engine, orchestration, dedup, preselect
    types.rs        public types
    context.rs      state at the replaced range, trigger detection
    commands.rs     commands, macros, delimiters
    env.rs          environment names and templates
    structure.rs    closers, script braces, selection wrap
    validate.rs     the validator
    rank.rs         score, order
    popular.rs      the popularity and environment order lists
  grammar/view.rs   crate-only access to the state
katex-complete-cli/ binary `katex-complete`, publish = false
```

## 4. Public API

Re-exported from the crate root. All result structs and enums are
`#[non_exhaustive]`.

```rust
#[derive(Clone, Debug, Default)]
#[non_exhaustive]
pub struct EngineConfig {
    pub strictness: Strictness,     // Default = KaTeX's own
    pub macros: Vec<Macro>,         // host-wide
}
// with_strictness, with_macros

pub struct Engine { /* config, [Arc<Grammar>; 2], Vec<Box<dyn CandidateProvider>> */ }

impl Engine {
    /// Compiles the inline and display grammars.
    pub fn new(config: EngineConfig) -> Result<Self, MacroError>;
    #[must_use]
    pub fn with_provider(self, provider: Box<dyn CandidateProvider>) -> Self;
    pub fn complete(&self, request: &CompletionRequest<'_>)
        -> Result<CompletionResponse, MacroError>;
    /// The same, plus proposals the host computed itself (a slow model).
    pub fn complete_with(&self, request: &CompletionRequest<'_>, extra: Vec<Proposal>)
        -> Result<CompletionResponse, MacroError>;
    /// What `complete` would give its providers, owned and `Send`, for a host
    /// that runs a provider off-thread. `None` where the gate (5.2) is shut.
    pub fn context(&self, request: &CompletionRequest<'_>)
        -> Result<Option<RequestContext>, MacroError>;
    pub fn analyze(&self, request: &AnalyzeRequest<'_>)
        -> Result<Analysis, MacroError>;
    pub fn check(&self, request: &CheckRequest<'_>)
        -> Result<CheckResult, MacroError>;
    /// The config's grammar, without request macros. For `Vocabulary` and a
    /// decoder.
    pub fn grammar(&self, mode: MathMode) -> &Arc<Grammar>;
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TriggerKind {
    #[default]
    Automatic,   // typing
    Invoked,     // asked for, e.g. Ctrl+Space
}

#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct CompletionRequest<'a> {
    pub source: Cow<'a, str>,
    pub selection: Span,              // in `encoding` units; empty = cursor
    pub encoding: PositionEncoding,
    pub mode: MathMode,
    pub trigger: TriggerKind,
    pub max_candidates: usize,        // `new` sets 5; 0 returns none
    pub macros: Cow<'a, [Macro]>,     // added to the config's; same name wins
}
// CompletionRequest::new(source, cursor) and with_* for the other fields

#[non_exhaustive]
pub struct AnalyzeRequest<'a> {
    pub source: Cow<'a, str>,
    pub cursor: usize,                // in `encoding` units
    pub encoding: PositionEncoding,
    pub mode: MathMode,
    pub macros: Cow<'a, [Macro]>,     // as in CompletionRequest
}
// AnalyzeRequest::new(source, cursor) and with_*

#[non_exhaustive]
pub struct CheckRequest<'a> {
    pub source: Cow<'a, str>,
    pub encoding: PositionEncoding,
    pub mode: MathMode,
    pub macros: Cow<'a, [Macro]>,     // as in CompletionRequest
}
// CheckRequest::new(source) and with_*

#[non_exhaustive]
pub struct CompletionResponse {
    pub candidates: Vec<Candidate>,   // best first
    pub close: Option<Candidate>,     // closes the innermost open construct
    pub replace: Span,                // the range built-in candidates replace
    pub preselect: bool,              // may Enter accept candidates[0]
    pub is_incomplete: bool,          // more passed the prefix than were returned
}

#[non_exhaustive]
pub struct Candidate {
    pub label: String,
    pub filter_text: String,          // what the replaced text matches against
    pub kind: CandidateKind,
    pub source: CandidateSource,
    pub edit: TextEdit,               // plain text, no placeholders
    pub tab_stops: Vec<TabStop>,      // visit order; the final caret is implicit
    pub score: f32,                   // 0..=1
    pub detail: String,
    pub data: Option<String>,         // opaque provider payload
}

pub struct TextEdit { pub range: Span, pub new_text: String }
pub struct TabStop { pub index: u8, pub range: Span }   // inside new_text, request units

impl Candidate {
    /// LSP snippet syntax, escaping `\`, `$` and `}`.
    pub fn lsp_snippet(&self, encoding: PositionEncoding) -> String;
}

#[non_exhaustive]
pub enum CandidateKind { Command, Snippet, Environment, Delimiter, Closer, Script, Wrap, Macro, Formula }
#[non_exhaustive]
pub enum CandidateSource { Catalog, HostMacro, Structure, Memory, Model, Other }

pub trait CandidateProvider: Send + Sync {
    fn propose(&self, context: &CompletionContext<'_>, out: &mut Vec<Proposal>);
}

/// All offsets are bytes.
#[non_exhaustive]
pub struct CompletionContext<'a> {
    pub source: &'a str,
    pub selection: Span,
    pub cursor: usize,
    pub replace: Span,
    pub mode: MathMode,
    pub trigger: TriggerKind,
    pub max_candidates: usize,
    pub kind: ContextKind<'a>,
    /// Has read `source[..replace.start]`, with error recovery.
    pub state: &'a GrammarState,
    pub grammar: &'a Arc<Grammar>,
}

/// An owned copy of a `CompletionContext`: the source, the byte offsets, the
/// kind, the state and the grammar. `Send + Sync + 'static`.
pub struct RequestContext { /* private */ }

impl RequestContext {
    pub fn view(&self) -> CompletionContext<'_>;
}

#[non_exhaustive]
pub enum ContextKind<'a> {
    Command { prefix: &'a str },                    // with the `\`
    EnvironmentName { prefix: &'a str, end: bool },
    Delimiter { prefix: &'a str },
    Script { operator: char },
    Selection { text: &'a str },
    Other,
}

#[non_exhaustive]
pub struct Proposal {
    pub replace: Span,
    pub new_text: String,
    pub tab_stops: Vec<TabStop>,      // byte offsets into new_text
    pub kind: CandidateKind,
    pub source: CandidateSource,
    pub confidence: f32,              // 0..=1, the provider's own
    pub label: Option<String>,
    pub detail: Option<String>,
    pub data: Option<String>,
}
// Proposal::new(replace, new_text, source) and with_*
```

A host with a slow model calls `context` on the editor thread, runs
`provider.propose(&snapshot.view(), &mut out)` elsewhere and passes `out` to
`complete_with` with the request of that moment. Proposals that the text has
outgrown fail the checks of 8.1.

Differences from the plan's sketch, and other library changes:

- `complete` and `new` return `Result`: host macros can fail to compile.
- `analyze` returns `Analysis`, which holds the `GrammarState`.
- `analyze` and `check` take request structs, so both see the same request
  macros as `complete` and can gain fields without a breaking change.
- `Span` is reused for caller units, as `analyze` already does. Fix its doc
  comment (`token.rs`, "A range of UTF-8 bytes").
- Add `Macro::new(name, expansion)`, which counts the parameters, and
  `Display` and `Error` for `MacroError`.
- Feature `serde`: derives on the requests, response, candidate, `Span`,
  `Macro`, `MathMode`, `PositionEncoding`, `Diagnostic`, `ErrorKind`,
  `CheckResult`, `OpenConstruct`, `Closers`, `CloserPiece` and `Strictness`
  (through `katex-catalog/serde`). Field and variant names are camelCase.

## 5. Context and triggers

### 5.1 State at the replaced range

Normalize the selection to bytes (reversed is swapped, past the end is
clamped). Lex the source up to the cursor, feeding the crate's `Recovery`, and
remember the last tokens. The replaced range starts at the unfinished word or
name, else at the selection start. `state` is the state before it.

`grammar/view.rs` gives the crate:

- `position()`: what the next token is, from the private `role()`
  (`grammar/allowed.rs`, `Verbatim`, `Color`, `Size`, `Number`, `DefName`,
  `Delimiter`, `Operand`, `EnvName`, `List`);
- `defined_names()`: names defined in the formula, with parameter counts;
- the recovering feed.

### 5.2 Gate

No built-in candidates and no providers when the cursor is in a `%` comment or
an open `\verb`, or `position()` is `Verbatim`, `Color`, `Size`, `Number` or
`DefName`. This matters: in `\url{\al‸` the grammar permits `\alpha`.
It is also shut when no word is being replaced and a number is still being
typed (`in_number()`, as in `\char6‸`). For a non-empty selection the comment
and `\verb` test applies at both of its ends; the `position()` test applies at
its start.

In the name of `\begin{` or `\end{` (row 3 of 5.3), the gate is also shut when
the grammar refuses that `\begin` or `\end` where it stands, as in text or
after a `^`.

### 5.3 Triggers, first match wins

| #   | Condition                                                             | Context         | Automatic         | Invoked            | Replaces                       |
| --- | --------------------------------------------------------------------- | --------------- | ----------------- | ------------------ | ------------------------------ |
| 1   | Selection is a command word, or letters after an odd number of `\`    | Command         | list              | list               | the `\` to the selection end   |
| 2   | Any other selection                                                   | Selection       | `(sel)`           | `(sel)`            | the selection                  |
| 3   | `\begin{` or `\end{`, then only letters or `*`, up to the cursor      | EnvironmentName | list              | list               | the name (section 6.4)         |
| 4   | A control word or lone `\` ends at the cursor, or the cursor is in it | Command         | list              | list               | the word (mid-word rule below) |
| 4a  | As 4, but the state before it wants a delimiter                       | Delimiter       | list              | list               | the word                       |
| 5   | `position()` is `Delimiter` (`\left ‸`, `\big ‸`)                     | Delimiter       | list              | list               | nothing                        |
| 6   | A `^` or `_` waits for its operand                                    | Script          | `{}`              | `{}`               | nothing                        |
| 7   | Otherwise                                                             | Other           | `close` slot only | the closer, listed | nothing                        |

- Parity of backslashes comes from the lexer: `\\sq` gives nothing, `\\\sq`
  replaces from byte 2.
- **Mid-word** (`\al‸pha`): if the typed part plus the letters after the cursor
  is a command or a prefix of one, the range covers those letters too.
  Otherwise they stay (`\al‸x`).
- **Script** (row 6) only if the text after the cursor, trimmed, is empty or
  starts with `}`, `\right`, `&`, `\\`, `\end` or `\endgroup`. Otherwise `x^‸2` would become
  `x^{}2`, which renders but changes the meaning.
- Plain letters open nothing. Providers are still called (ghost text).

## 6. Candidates

### 6.1 Commands

Sources: `commands_with_prefix` over entries with `completion` (blocked ones
have none), host macros, and names defined in the formula. A second pass
matches without case. Each prospect gets its score first (section 9), then
**shapes** are tried in order; the first that validates wins, so one name gives
one candidate.

1. The template: the catalog snippet with its `${n}` removed, or the insert
   text if there is no snippet.
2. The bare name.
3. After `^` or `_` only: `{template}`. KaTeX rejects `x^\sqrt{}` and
   `x^\sum` and accepts `x^{\sqrt{}}`.

Rules:

- **Argument reuse.** If the text after the replaced range starts with `{` (or
  `[` for an optional argument), past spaces and comments, and the command
  takes arguments, try the bare name first. `\sqrt{}{x}` renders, so validity alone would not catch it.
- **Glue.** If the new text ends in a control word and the next source
  character is a letter, append a space (`\alpha x`, not `\alphax`).
- **Refused empty slots.** The grammar refuses five stripped snippets:
  `\color`, `\colorbox`, `\fcolorbox`, `\textcolor`, `\hspace` (probed over all
  catalog entries). Their insert text (`\color{x}`, `\hspace{1em}`) is
  accepted: use it, with the tab stop covering the filler. So `new_text` is
  always text the grammar accepts.
- **Macros** are offered as `\name{}…{}`, then bare. A host macro replaces the
  catalog entry of the same name.
- **`\left`** is offered as a pair, `\left(‸\right)`. When `\left` is typed in
  full, the pairs `()`, `[]`, `\{\}`, `||` are all listed. When a `\right`
  already follows, the opener alone is used (section 8, step 3). If an opening
  delimiter already follows the word (past spaces and comments), bare `\left`
  is offered with no pair; delimiters that only close (`)`, `]`, `\rangle`)
  do not count, so `(\lef‸)` still gives `\left(\right)`.
- **`\beg`**: `\begin` has no completion entry, so from 3 letters of `\begin`
  the templates of the five core environments are listed. Before an unmatched
  `\end{name}` of another environment, that environment's template is listed.
  When a `{` follows the word (past spaces), no template or shortcut is
  listed; bare `\begin` is, if it validates.
- **Environment shortcut**: from 2 letters, `\pma` offers
  `\begin{pmatrix}…`, ranked below every command.
- **`\exp`**: the catalog's snippet is `\exp(${1})` and its insert text
  `\exp{}`. Both come from the `\exp` entry of
  `packages/katex-language-profile/data/profile-source.json`. Make that entry
  bare, like `\sin` (`insertText` `\exp`, no `snippetTemplate`), and
  regenerate. The TypeScript engine reads the same entry through
  `generated-profile.ts`, so its behaviour changes too.

### 6.2 Delimiters

`katex_catalog` delimiters and `.` that `permits` accepts, in the order `(`,
`[`, `\{`, `|`, `\langle`, `\lVert`, `\lfloor`, `\lceil`, `.`, then the rest.
After `\left` each is offered as `d‸\right<mate>`, falling back to `d`. The
mate is read from `closers()` of a state that has read `d`, so the table in
`grammar/closers.rs` stays the only one. After `\big` and `\middle`, `d` alone.

### 6.3 Script and selection

- Script: insert `{}` at the cursor with one stop. The `^` or `_` is not
  rewritten.
- Selection: `(sel)`, if the selection opens and closes nothing: the open
  constructs, with their argument indices, are the same before and after it.
  Not wrapped: a selection over 1,024 bytes, one that is only whitespace or
  comments, one that starts with `^`, `_` or `'`, or one standing where a
  command or script waits for its argument (the `(` would be consumed).

### 6.4 Environments

- **In `\begin{`**: every environment whose name starts with the typed part and
  that `permits` accepts in this mode. Text: `aligned} ‸ \end{aligned}`, then
  `aligned}` alone (used when the matching `\end` already follows; section 8,
  step 3). None is offered, by the engine or a provider, where the grammar
  refuses the `\begin` or `\end` itself (section 5.2).
- **Arguments**: `array`, `darray` and `subarray` take `{c}` from the catalog
  snippet; `alignedat` `{1}`; `alignat` and `alignat*` get `{1}`, because the
  catalog has no completion for them. KaTeX rejects an `array` without its
  preamble.
- **Range**: the typed name, plus name characters after the cursor if the whole
  word prefixes an environment, plus a directly following `}`.
- **In `\end{`**: the grammar allows only the open name, so one item appears.
- The label is the environment name alone.
- **Layout**: in display mode a template breaks lines, as
  `aligned}\n  ‸\n\end{aligned}` (two-space indent, one line per row of the
  catalog template); inline it stays on one line. Newlines are whitespace to
  KaTeX, so validation is the same.

### 6.5 Closers

The closer is the first step of `state.closers()`. Only that step is built
(the crate-private `GrammarState::first_closer()`): the whole closer text grows
with the square of the nesting depth. If it is `}` and the same
command still needs braced arguments, they are appended with stops (`\frac{a‸`
gives `}{‸}`). It is offered only if it starts with `}`, `]`, `\right`, `\end`,
`\endgroup`, `\)` or `$`, and only after validation, which removes a closer
that the text after the cursor already has.

- It fills `close` when there is no partial word, or when the partial word is a
  prefix of its command (`\ri`, `\en`); then its range replaces the word.
- It is also listed when the word matches at least two letters of its command,
  or on `Invoked` with no word. After a lone `\` or one letter (`\e`, `\r`) it
  stays in `close` only: listed above the commands, it would make Enter close
  the construct while `\epsilon` or `\rho` is being typed.
- Closers are never chained and `\begin{` closers (`array}{}\end{array}`) are
  never shown in a name position.
- No closer after a lone `\` directly followed by a non-space character (it
  would split `\}` or `\)`), and none for a typed word whose argument already
  follows: `{` after an `\end` word, the mate delimiter after a partial
  `\right` word, any delimiter after a complete one. Spaces and comments
  before the argument are skipped.
- No close slot and no closer candidate after a refused command that may take
  input: it may take the next `}` or `\right` as its argument, so the closer
  the grammar computes can be one KaTeX rejects. "May take input" means
  unsupported commands (`\[` included), commands with arguments, computed and
  definition commands, host, user and KaTeX-reserved names (`@` names
  included), unknown names, anything refused inside the arguments of
  `\tmspace`, and anything refused inside a macro call or definition.
  `\right`, `\middle`, `\end`, `\egroup`, `\endgroup` and `\)` are
  excluded. The guard lifts only when
  a `}` closes the braces around the refusal. It never lifts at top level,
  after a lost `{`, after a refusal inside a macro call or definition, or after
  a refused name that stands for a token (a `\let` or `\futurelet` alias, an
  unusable meaning, a definition the grammar cannot use). `$` and `\right` do
  not lift it. Code: `Recovery::owner` (`grammar/recover.rs`),
  `Reader::owns_what_follows` (`grammar/view.rs`), `Site::owned`
  (`engine/context.rs`), checked in `closer()` (`engine/structure.rs`).
- The accepted cost: an over-strict refusal can remove closers for the rest of
  a formula KaTeX renders, as in `x^\TextOrMath ab \frac{y`,
  `\def\a#1{#1} \sqrt\a x + {y`, `\def\a#1{#1}\a{\tag{1}} \frac{a` (display
  mode) and a refused alias inside braces. Section 8 still holds, because the
  grammar reads none of these. Ranking recall did not change.
- Unknown names were added on 2026-12-30. KaTeX itself refuses such a name,
  but it may be a macro of the host that the library was not told of, and that
  macro may take input. The price is that a misspelt command takes away the
  closers until it is fixed, or until the braces around it close:
  `\left(\foo\ ` no longer gives `\right)`. The guard is that of the engine's
  close slot: the `closers` of `analyze` do not apply it.

## 7. Snippets and tab stops

The canonical form is plain `new_text` plus `tab_stops`. Catalog templates are
not valid LSP snippets as written (`\\` and `}` need escaping) and CodeMirror
has another syntax, so each adapter renders its own; `lsp_snippet` covers LSP.

- `\dfrac{}{}` has stops at 7 and 9; `\sum_{}^{}` in each brace.
- A stop with a filler has a non-empty range.
- The final caret is at the end of `new_text` and has no entry.
- Hosts without snippet support insert `new_text`.

## 8. Validity filtering

A candidate replaces the range `r`, and `state` is as in section 5.1.
`source[context.replace.start..r.start]` (empty for built-in candidates) is
lexed together with `new_text`, so a word that one begins and the other ends is
one word. A range that starts inside a word, for example after a lone `\`, is
judged from the start of that word: the source up to there is read again, and
the first part of the word is lexed with the new text. A range that starts
before the combining marks of a character is judged in the same way from the
start of that character, which is lexed with the new text.

**Never break a formula that reads.** If the source as it stands reads without
error to its end (closers allowed), every candidate, provider proposals
included, must also read to the end. Otherwise the relative rule of step 2
applies. This is the oracle's O2 gate applied inside the engine. The rules for
the word under step 2 apply in both cases.

1. Clone `state` and feed `new_text`, token by token with `lex_mode()`. Any
   refusal rejects the shape. An accepted state is completable, since the
   grammar never accepts a dead prefix.
2. Where the source reads, feed all the text after `r.end` to that clone and
   reject on any refusal. Otherwise feed it to the clone and to a **baseline**
   (`state` without `new_text`, so the replaced text is deleted), in step.
   Reject if the candidate refuses a token before the baseline does. Stop when
   the baseline refuses, the states are equal (`GrammarState: Eq`), the source
   ends, or, if `new_text` opens and closes nothing, 64 tokens have been read.
   A new text that opens or closes a group, a `\left`, an environment or math is
   read to the source end, because its refusal is only at the closer, however
   far that is.

   Four rules for the word under the cursor also apply:

   - **Opener.** The word is a `\left`, `\begingroup` or `\begin{n}` (or the
     name in `\begin{`) whose closer follows the range. The candidate must read
     up to the end of that closer and be there in the same state as the source
     as it stands. If the source itself is refused before that end, the
     candidate must instead write the same opener (for `\begin`, the same name)
     and no closer for it. In the name position the same name is always
     required. The search for the closer stops at the end of an enclosing group
     or environment, and, for `\left` and `\begingroup`, at a `&` of the
     enclosing cell.
   - **Closer word.** The whole word is a `\right`, `\end` or `\endgroup` that
     closes an open construct (`\right` with its delimiter, `\end` with an open
     name). The new text must write that word again, so a cut such as
     `\en‸d{matrix}` keeps the `\end`.
   - **`\limits`.** A `\limits` or `\nolimits` follows the range, with at most
     braced arguments between. The candidate must still read through it. This
     holds when the range is the operator being typed, or the source as it
     stands reads that far.
   - **Lone `\` before a brace.** The range is a lone `\` that makes `\{` or
     `\}` with the next character, and that brace would have no partner as a
     brace of its own. Every candidate is rejected.

3. Some shapes write their own closer or scripts and have a smaller shape:

   | Larger                         | Smaller        |
   | ------------------------------ | -------------- |
   | `\left` pair, `d‸\right<mate>` | `\left(`, `d`  |
   | `\begin{name}‸\end{name}`      | `\begin{name}` |
   | `name} ‸ \end{name}`           | `name}`        |
   | template adding only scripts   | bare name      |

   Step 2 alone passes the larger one when the baseline refuses the same token:
   in `\left‸ x \right)` neither the pair nor the empty baseline accepts the
   `\right`. So also feed the text after `r.end` to each of the two alone, not
   stopping where the baseline does, and count the tokens each accepts (up to
   the source end, or 64 when neither shape opens or closes anything). If the smaller accepts more, the larger is rejected.
   The smaller is then used only if it passes step 2 and also reads through the
   first `\right` and its delimiter, or `\end{name}`, whose opener is not in
   that text, if there is one. Otherwise neither is offered. On a tie the
   larger stays.

   One exception to the tie. The larger shape writes an `\end` or `\right`, and
   the text after `r.end` has a closer of that kind that neither a construct
   there nor one open at `r` waits for. The larger is taken to write it a second
   time, even if an error keeps both shapes from reaching it. Unless the larger
   reads through that closer, it is not offered. The smaller is offered if it
   passes step 2 and either reads through the closer, or stops before it at an
   error and the closer has the same name. Otherwise neither is.

4. Run lazily in score order until `max_candidates` pass.

Where the source does not read, the comparison is relative, so an error later
in the formula does not suppress suggestions.

Reading the rest once per candidate is too slow, so the validator shares the
work:

- Candidates walk the rest from the state their new text leaves. Walks that
  reach a state reading the same way are joined. States that differ only in a
  `\left`'s delimiter read alike. States that differ only in the open
  environment, its rules and columns included, are walked as one up to the
  first token that asks which environment is open (`&`, `\\`, `\newline`,
  `\cr`, `\end`, `\hline`, `\hdashline`, `\tag`); `CD` is kept apart.
- Names are sifted before they are ranked: `rank::may_fit` drops names the
  typed word does not fit, and in text mode a name is set aside when step 1
  would refuse any new text that starts with it (`Validator::may_start`).
  Names set aside still count for `is_incomplete`.
- The reading of the source up to an opener's closer is kept as a walk, so a
  candidate that writes the same opener does not read it again.
- A walk stops where its state is the baseline's. Once the baseline is read to
  its end, states that differ only in the expansion count also converge, if the
  count stays far below the budget (at most `MAX_EXPAND / 2`).
- A proposal with another range gets its own validator. It is kept for later
  proposals with that range and shares the answer to "does the source read".

Invariant, tested: for every candidate where the text before the edit can be
completed or renders, `source[..r.start] + new_text` plus its closers renders
in KaTeX. This is the O1 gate of 13.3, with its skip rule. A source that
cannot render gets no such promise: `\left(\par\ ` is still offered `\right)`
(section 15, still open). The closer guard of 6.5
only removes closers after a refusal, so it does not touch a source the grammar
reads.

Validator tests, which are also ranking fixtures: `\left‸ x \right)`,
`\lef‸ x \right)`, `\begin{al‸ x \end{aligned}`, `\begin{‸} x \end{aligned}`,
`\beg‸ x \end{aligned}`, `\pma‸ a & b \end{pmatrix}` and `\su‸\limits_{i}`
take the smaller shape. `\begin{aligned} \beg‸ x \end{aligned}` and
`\left( \lef‸ x \right)` keep the larger one: the closer there belongs to the
outer construct.

### 8.1 Proposals from providers

A proposal is dropped, silently, unless:

- both ends are on character boundaries;
- `context.replace.start <= replace.start <= cursor <= replace.end`;
- its tab stops lie inside `new_text`;
- if it is from memory or a model and it replaces typed text, `new_text` starts
  with that text (the TypeScript `evidence.prefix > 0` rule);
- it contains no command the catalog blocks, and for `Model`, nothing in
  `DenySet::default()`;
- it passes steps 1 and 2, with the never-break rule and the rules for the word
  (step 3 is for built-in shapes).

### 8.2 Merging

Deduplicate by `(replace, new_text)`: keep the higher score, and the built-in
one on a tie; keep the other's `data` if the winner has none. A closer equal to
a command keeps kind `Closer`. A candidate that would change nothing is dropped
if it is the only one and nothing more matched: with `max_candidates` 1, `\in`
still gives `\in`. `close` does not count against `max_candidates`.

## 9. Ranking

A row of the table below marked "band" scores
`band + 0.15 * pop - 0.001 * min(len - typed, 40)`, clamped to 0..=1. The other
rows are the score itself.

- `len` and `typed` are the byte lengths of the name and the typed word, with
  the `\`.
- `pop = (N - i) / N` for index `i` in `POPULAR` (`N` entries), else 0.
- Order: score descending, then shorter label, then byte order.

| Candidate                                                              | Score or band                     |
| ---------------------------------------------------------------------- | --------------------------------- |
| Closer matching 2 or more typed letters (listed only then, see 6.5)    | 0.99                              |
| Command or macro typed in full; environment name typed in full         | 0.98                              |
| Script braces; delimiters (`0.95 - 0.005 * i` in the order of 6.2)     | 0.95                              |
| Closer on `Invoked` with no word                                       | 0.93                              |
| Host or formula macro, prefix                                          | 0.90                              |
| Command: case matches, and core tier or in `POPULAR`                   | band 0.70                         |
| Selection wrap                                                         | 0.68                              |
| `\beg` templates                                                       | `0.60 - 0.005 * i`                |
| Command: case matches, other                                           | band 0.50                         |
| Command outside its native mode (`facts.modes` lacks the current mode) | `0.40 + 0.05 * pop - length term` |
| Command: case differs only                                             | band 0.30                         |
| Environment shortcut: core / other                                     | `0.20` / `0.15`, `- 0.001 * len`  |
| Environment in `\begin{`: core or in `ENV_ORDER` / other               | band 0.70 / 0.50, see below       |
| Provider proposal                                                      | `min(0.55 + 0.40 * conf, 0.93)`   |

Further rules:

- The `\left` pairs take `\left`'s score minus `0.0005 * i`.
- A command outside its native mode never gets the exact, core or popular
  score. This keeps `\c` (a text cedilla that KaTeX's default lets into math)
  from beating `\cdot`.
- In `\begin{`, `pop` is `(M - i) / M` for `ENV_ORDER`: `aligned pmatrix cases
bmatrix matrix align vmatrix gathered array equation`.
- For an environment, `len` and `typed` are the lengths of the name and of the
  typed part of it.
- `conf` that is NaN counts as 0.

`POPULAR`, in order:

```text
frac sqrt left sum int text alpha beta mathbf mathbb mathcal mathrm partial
cdot times in infty lim leq geq neq to sin cos log ln exp gamma delta theta
lambda mu pi sigma epsilon phi nabla pm exists forall prod right cdots ldots
quad langle rangle varepsilon vec hat overline binom mid min max rightarrow
Rightarrow approx equiv subset cup cap operatorname middle hline vdots ddots
omega tau rho varphi bar dot circ
```

### 9.1 Preselect

True only if all hold: the context is Command, Delimiter or EnvironmentName;
at least one letter is typed (not needed in `\end{`); the first candidate
changes something; it is not a typed-in-full command whose template adds
only scripts (`\sum`, `\int`, `\lim`), so that Tab adds `_{}^{}` and Enter
stays a newline; and the first candidate's source is not `Memory`
([memory design](rust-memory-design.md), M10).

### 9.2 Expected results

Inline math unless said. The order comes from a throwaway prototype of sections
6 and 9 over the current grammar and catalog; it is the first content of the
ranking fixture file. "pair" means the `\left` pair.

| Input                               | Top 3                                           | Why the first                              |
| ----------------------------------- | ----------------------------------------------- | ------------------------------------------ |
| `\al‸`                              | `\alpha` `\alef` `\aleph`                       | only core name; environments rank last     |
| `\s‸`                               | `\sqrt` `\sum` `\sin`                           | `POPULAR` order among core names           |
| `\sq‸`                              | `\sqrt` `\sqcap` `\sqcup`                       | core                                       |
| `\fr‸`                              | `\frac` `\frak` `\frown`                        | core, head of `POPULAR`                    |
| `\df‸`                              | `\dfrac`                                        | only name the prefix has                   |
| `\e‸`                               | `\exp` `\epsilon` `\exists`                     | `POPULAR` order (weakest evidence, see 15) |
| `\le‸`                              | `\le` pair `\leq`                               | typed in full                              |
| `x \in \R‸`                         | `\R` `\Rightarrow` `\Re`                        | typed in full                              |
| `\R‸`, host macro `\RR`             | `\R` `\RR` `\Rightarrow`                        | exact (0.98) above macro (0.90)            |
| `\be‸`                              | `\beta` `\beth` `\because`                      | core                                       |
| `\in‸`                              | `\in` `\int` `\infty`                           | typed in full                              |
| `\su‸`                              | `\sum` `\subset` `\subseteq`                    | core, popular                              |
| `\int‸` (no preselect)              | `\int` `\intop` `\intercal`                     | typed in full                              |
| `\c‸`                               | `\cdot` `\cos` `\cdots`                         | `\c` demoted outside its native mode       |
| `\cd‸`                              | `\cdot` `\cdots` `\cdotp`                       | popular                                    |
| `\m‸`                               | `\mathbf` `\mathbb` `\mathcal`                  | `POPULAR` order                            |
| `\p‸`                               | `\partial` `\pi` `\phi`                         | `POPULAR` order                            |
| `\l‸`                               | pair `\lim` `\leq`                              | `\left` heads the `l` names in `POPULAR`   |
| `\left‸`                            | `()` `[]` `\{\}` pairs                          | `\left` typed in full                      |
| `\th‸`                              | `\th` `\theta` `\thetasym`                      | `\th` renders in math; typed in full       |
| `\ne‸`                              | `\ne` `\neq` `\neg`                             | typed in full                              |
| `\la‸`                              | `\lambda` `\langle` `\land`                     | core                                       |
| `\pm‸`                              | `\pm` `\pmb` `\pmod`                            | typed in full; `pmatrix` comes after       |
| `\pma‸`                             | `pmatrix` `pmatrix*` templates                  | no command matches                         |
| `\beg‸`                             | `aligned` `pmatrix` `cases` templates           | environment order                          |
| `\al‸pha + 1`                       | `\alpha` `\alef` `\aleph`                       | replaces the whole word                    |
| `{ \begin{matrix} a & \al‸`         | `\alpha` `\alef` `\aleph`                       | open constructs do not change the order    |
| `\text{\a‸`                         | `\aa` `\ae` `\AA`                               | math commands are refused in text          |
| `x^\sq‸`                            | `{\sqrt{}}` `\sqcap` `\sqcup`                   | bare `\sqrt` cannot be a script            |
| `\su‸ _{i=1}`                       | `\sum` (bare) `\subset` `\subseteq`             | the template would double the subscript    |
| `\sq‸{x}`                           | `\sqrt` (bare) `\sqcap` `\sqcup`                | the argument is already there              |
| `\left( x \ri‸`                     | `\right)` `\right` `\rightarrow`                | matching closer                            |
| `\left( \mi‸`                       | `\mid` `\min` `\middle`                         | `\mid` is earliest in `POPULAR`            |
| `\ri‸`                              | `\rightarrow` `\risingdotseq` `\rightarrowtail` | `\right` is refused outside `\left`        |
| `\begin{aligned} a \end‸`           | `\end{aligned}`                                 | closer is the only fit                     |
| `\begin{‸`                          | `aligned` `pmatrix` `cases`                     | environment order                          |
| `\begin{p‸`                         | `pmatrix` `pmatrix*`                            | core                                       |
| `\begin{al‸` (display)              | `aligned` `align` `align*`                      | display-only names are offered here only   |
| `\begin{aligned} a \end{‸`          | `aligned}`                                      | the only legal name                        |
| `\left ‸`                           | `(` `[` `\{` pairs                              | delimiter order                            |
| `a_‸`                               | `{}`                                            | pending script                             |
| `\left‸ x \right)`                  | `\left(` `\left[` `\left\{`, no pair            | a `\right` already follows                 |
| `\begin{al‸ x \end{aligned}`        | `aligned}` only                                 | no second `\end`                           |
| `\beg‸ x \end{aligned}`             | `\begin{aligned}`, no other environment         | the opener for that `\end`                 |
| `\pma‸ a & b \end{pmatrix}`         | `\begin{pmatrix}`                               | the same                                   |
| `\su‸\limits_{i}`                   | `\sum` (bare) first                             | the template doubles the subscript         |
| `\begin{aligned} a \e‸`             | `\exp` `\epsilon` `\exists`                     | `\end{aligned}` is in `close` only         |
| `\left( \r‸`                        | `\right` `\rangle` `\rightarrow`                | `\right)` is in `close` only               |
| `x^‸2`, `\\sq‸`, `\unknowncommand‸` | nothing                                         | changes meaning; row break; no name fits   |

Every row holds in `fixtures/complete/ranking.jsonl` (13.2). A `\left` pair
that falls back to its opener is labelled with the text it inserts (`\left(`).
A word typed in full stays when the list is cut short: with `max_candidates` 1,
`\in‸` gives `\in` (8.2).

## 10. Edits and positions

All internal work is in bytes. Input offsets go through
`PositionEncoding::to_byte`, which clamps and rounds down to a character
boundary. Output ranges and `replace` are converted in one ascending pass
(reuse `Spans` in `grammar/analyze.rs`); tab stops are converted relative to
`new_text`. Every edit range contains the cursor. LSP line and column mapping
belongs to the LSP adapter (M7).

## 11. CLI

```text
katex-complete complete|analyze|check [--cursor N | --selection A:B]
    [--encoding utf8|utf16] [--display] [--strict default|error] [--max N]
    [--invoked] [--macro '\RR=\mathbb{R}']... (SOURCE | --stdin)
katex-complete complete --request-json < request.json
```

Without `--cursor`, a `‸` in the source sets it, else the end. Arguments are
parsed by hand. `--cursor` goes with `complete` and `analyze`; `--selection`,
`--max` and `--invoked` with `complete` only. Any other pairing is refused with
exit 2. `--request-json` also takes `--strict` and `--macro`, which configure
the engine and are not part of the request. With `--stdin`, a leading byte
order mark is dropped for every command; `complete` and `analyze` also drop one
trailing line break (LF or CRLF), while `check` keeps the input as given. Exit
codes: 0 ok, 1 `check` found errors, 2 usage or macro error. The binary has
`doc = false`, because its rustdoc name collides with the library's. Output is
the serde form, with the top-level fields of `complete` in this order:

```json
{
  "schemaVersion": 1,
  "candidates": [
    {
      "label": "\\sqrt",
      "filterText": "\\sqrt",
      "kind": "snippet",
      "source": "catalog",
      "edit": { "range": { "start": 0, "end": 3 }, "newText": "\\sqrt{}" },
      "tabStops": [{ "index": 1, "range": { "start": 6, "end": 6 } }],
      "score": 0.84,
      "detail": "roots",
      "data": null
    }
  ],
  "close": null,
  "replace": { "start": 0, "end": 3 },
  "preselect": true,
  "isIncomplete": true
}
```

`analyze` prints `{schemaVersion, diagnostics, partial, mode, open, closers}`;
its `mode` is `math` or `text`, the grammar mode at the cursor. `check` prints
`{schemaVersion, valid, diagnostics}`.

## 12. Performance

Budget per keystroke (one `complete` call), from the plan: under 1 ms at 200
characters, under 5 ms at 4,000.

Measured on the release build on 2026-12-30 (b58e6d7 plus the grammar changes
of that day, not yet committed then), with a temporary probe on the public API
that was not kept: the best of 200 timings, on an AMD Ryzen 7 7730U laptop that
was not idle. The laptop runs at two speeds about a factor of 2 apart (below),
and which one the probe ran at was not recorded, so these values are good to a
factor of 2 and cannot be compared closely with other measurements.
`analyze` reads repeated `\frac{a+b}{\sqrt{x_1}} + ` text, `permits` and
`allowed_next` are asked at the start of a formula, and the last two after
`\left( \begin{matrix} {`:

| Operation                         | Time    |
| --------------------------------- | ------- |
| `analyze`, 200 characters         | 45 µs   |
| `analyze`, 4,000 characters       | 0.89 ms |
| `permits` over all 1,035 commands | 0.19 ms |
| `allowed_next`, one state         | 57 µs   |
| `closers`, three open constructs  | 6.1 µs  |
| state clone                       | 0.08 µs |

So one call makes one pass over the prefix, never calls `check` or
`allowed_next` per candidate, and runs `permits` only on names that match the
prefix. Two measures check the budget.

**Chosen inputs.** `benches/complete.rs` has every input this section named in
the design, at about 200 and 4,000 characters, mostly on the text above. Run
on 2026-12-30 on b58e6d7 plus the grammar changes of that day (not yet committed
then), release build, default limit 5 unless said, on the same laptop with
other programs running:

- "best" is the median of three runs with `KATEX_BEST_OF=100`, each the best
  of 100 calls;
- "mean" is criterion's estimate from one run without it (20 samples in 1 s
  of measurement per case, after 0.3 s of warm-up).

The two selection rows are newer: 71f639c plus the change to how a selection
is read (below, not yet committed when measured), all from the slower speed.

```sh
cargo bench -p katex-complete --bench complete                    # mean
KATEX_BEST_OF=100 cargo bench -p katex-complete --bench complete  # best
```

Times in ms:

| Case                                                              | 200 chars, best / mean | 4,000 chars, best / mean |
| ----------------------------------------------------------------- | ---------------------- | ------------------------ |
| `lone_end`: lone `\` at the end                                   | 0.38 / 0.32            | 1.17 / 1.20              |
| `lone_middle`: lone `\` in the middle                             | 0.41 / 0.34            | 1.26 / 1.30              |
| `lone_start`: lone `\` at cursor 0                                | 0.36 / 0.36            | 1.31 / 1.36              |
| `al_end`: `\al` at the end                                        | 0.12 / 0.12            | 0.99 / 1.05              |
| `al_start`: `\al` at cursor 0                                     | 0.13 / 0.15            | 0.28 / 0.29              |
| `begin_end`: `\begin{` at the end                                 | 0.14 / 0.14            | 1.88 / 1.97              |
| `begin_start`: `\begin{` at cursor 0                              | 0.05 / 0.05            | 0.19 / 0.19              |
| `text_s_end`: `\s` in text, at the end                            | 0.11 / 0.12            | 1.25 / 1.35              |
| `text_s_start`: `\s` in text, at cursor 0                         | 0.12 / 0.13            | 0.24 / 0.26              |
| `beg_start`: `\beg` at cursor 0                                   | 0.08 / 0.09            | 0.21 / 0.22              |
| `beg_middle`: `\beg` in the middle                                | 0.09 / 0.09            | 0.59 / 0.61              |
| `left_start`: `\left ` at cursor 0                                | 0.10 / 0.11            | 1.06 / 1.10              |
| `left_middle`: `\left ` in the middle                             | 0.10 / 0.11            | 1.05 / 1.11              |
| `left_pair`: `\left( \left‸ … \right) \right)`                    | 0.23 / 0.24            | 2.82 / 2.89              |
| `left_pair_comment`: the same with a `% c` line                   | 0.23 / 0.25            | 2.87 / 2.98              |
| `pma_amp`: `\pma‸ … &`                                            | 0.16 / 0.17            | 1.89 / 1.96              |
| `beg_stray_brace`: `\beg‸ … }`                                    | 0.08 / 0.09            | 0.21 / 0.22              |
| `beg_real_end`: `\begin{aligned} \beg‸ … \end{aligned}`           | 0.10 / 0.11            | 0.38 / 0.41              |
| `beg_stray_amp`: `\beg‸ … &`                                      | 0.18 / 0.19            | 1.89 / 1.94              |
| `al_mid_word`: `\al‸pha + …`, a formula that reads                | 0.13 / 0.14            | 1.09 / 1.12              |
| `fr_rows`: `\fr‸ac{a}{b}` then `x \\` rows                        | 0.10 / 0.11            | 1.22 / 1.25              |
| `cd_begin_over`: `\begin{CD}\begin{‸ … \over y \end{CD}`, display | 0.77 / 0.81            | 3.62 / 3.68              |
| `left_begin`: `\left(\begin{‸ … & y\right)`                       | 0.47 / 0.52            | 2.32 / 2.37              |
| `left_left_d`: `\left( \left\d‸ … \right) \right)`                | 0.25 / 0.26            | 3.43 / 3.49              |
| `nested_matrices`: 8 / 154 nested `matrix` around `\left ‸`       | 0.10 / 0.11            | 1.07 / 1.11              |
| `begin_over_50`: `\begin{‸ … \over y`, limit 50                   | 0.44 / 0.47            | 2.40 / 2.48              |
| `text_limits`: `\text{… \‸ \limits}`                              | 0.74 / 0.80            | 1.89 / 2.03              |
| `matrix_row_50`: `\begin{matrix}\m‸ {x} & …`, limit 50            | 0.69 / 0.68            | 0.86 / 0.91              |
| `providers_end`: 20 provider proposals, `\al‸` at the end         | 0.16 / 0.17            | 1.03 / 1.08              |
| `providers_start`: the same at cursor 0                           | 0.18 / 0.19            | 0.38 / 0.40              |
| `selection_closed`: 1,024 bytes selected in 2,000 closed braces   | –                      | 2.12 / 2.29              |
| `selection_open`: the same, braces left open                      | –                      | 1.84 / 2.06              |

The laptop runs at two speeds. In one, every case takes about half as long as
in the other, and it can switch between two cases of one bench process: in one
best-of-100 run of 2026-12-30 the selection cases took 2.7 and 2.5 ms while the
cases before them took the usual time, and in the next run the reverse (for
example `left_left_d/4000` 1.69 ms, `selection_closed` 5.22 ms). Best-of
timing does not remove this. The cause is Assumed to be a power or clock state
(the laptop was on mains power with the Balanced plan); the clock speed was
not measured.

The "best" values in the table are from the slower speed. There, every case is
under budget, by best time and by mean. "best" is not a lower limit: the
criterion run was partly faster than the best-of runs, so some means are below
it. In the run of the other rows, the means were 0.84 to 1.13 times the best
(half of them within 1.05). An earlier criterion run the same day had means of
up to 4.7 times the best (half of them 2.3 times or more) and put eleven cases
over budget, with other programs running, so one mean run does not show the
code's cost.

**Selections.** The two selection cases select 1,024 bytes inside 2,000 braces;
their sources are 5,024 bytes (`selection_closed`, over the budget length) and
3,024 bytes (`selection_open`, within it). The grammar's nesting limit refuses
1,745 of the braces (255 stay open). Until 2026-12-30 both took over 5 ms at
the slower speed. Two things cost much of that time, and both were changed
without changing any result:

- A selection read its prefix twice: to the cursor, for the comment and
  `\verb` check, and to the start of the selection. The part that the two
  share is now read once (`engine/context.rs`, `locate`).
- Each refused `{` counted the open groups twice, over the whole stack of 256
  frames (`Recovery::feed` in `grammar/recover.rs`). The count only tells
  whether a refused command may still take input. It is now left out once that
  answer cannot change: after a refused `{` has opened nothing, or a refusal
  has met no braces around it or was inside a macro call or a definition.

Locating the range of `selection_open`, at the slower speed, best of 60 calls
with temporary timers that were not kept: 4.0 ms before (2.2 ms to the cursor,
1.8 ms to the start), 2.3 ms with the first change only, 0.81 ms with both.
The wrap candidate and its checks, 1.1 to 1.3 ms, were not changed and are now
the larger part.

The second change is the larger one. The two are not additive, because the
count was paid in each read. A later measurement built each change alone and
ran the builds in turns (median of the slower-speed rounds among 36 per build,
each the best of 30 calls, in ms):

| Build                   | `selection_open` | `selection_closed` | `analyze`, 2,000 braces |
| ----------------------- | ---------------- | ------------------ | ----------------------- |
| neither change          | 5.08             | 5.32               | 1.89                    |
| shared read only        | 3.35             | 3.61               | 1.95                    |
| group count change only | 2.14             | 2.38               | 0.45                    |
| both                    | 1.89             | 2.15               | 0.46                    |

The builds before and after were run in turns, each process measuring the two
controls `left_left_d/4000` and `cd_begin_over/4000` next to the selection
cases. Slower speed: `KATEX_BEST_OF=100`, median of three processes. Faster
speed: one process per build with `KATEX_BEST_OF=30 KATEX_ROUNDS=6`, the median
of the rounds that ran at that speed (four before, six after). Times in ms:

| Case                 | Slower, before | Slower, after | Faster, before | Faster, after |
| -------------------- | -------------- | ------------- | -------------- | ------------- |
| `selection_closed`   | 5.34           | 2.12          | 2.66           | 1.07          |
| `selection_open`     | 5.06           | 1.84          | 2.53           | 0.90          |
| `left_left_d/4000`   | 3.46           | 3.46          | 1.76           | 1.69          |
| `cd_begin_over/4000` | 3.59           | 3.62          | 1.87           | 1.77          |

At the slower speed `selection_open` went from 1.46 to 0.53 times
`left_left_d/4000`, and `selection_closed` from 1.54 to 0.61 times. The faster
columns rest on few rounds, and the speed can change within a round, so read
them as approximate. One other measurement also had some best times about twice
the slower ones (`left_left_d/4000` 6.65 ms, `selection_open` 3.53 ms with both
changes). Whether that was a third speed or other programs is not known.

On 2026-12-28 (2d07dc1 plus the MSRV fixes of section 14) the selection cases
took either 2.0 to 2.3 ms or 4.5 to 5.3 ms from one run to the next. Both
timings appeared again on 2026-12-30, before the change above, so the split is
the two speeds and not something in the selection code: these two cases run
last in the bench, so a change of speed during a run often falls on them. The
code changed between the two dates (among others, how a braced `\big{(}`
delimiter is read), so the times of the two days do not compare exactly. Page
faults are too few to matter (about 6,000 in a process of 100 calls of
`selection_closed`, 1,700 of `selection_open`), and pinning the process to any
one of the 16 logical processors did not change the time.

The remaining cost is one read of the rest per class of environment rules or
per refused candidate. The speed passes a5d1e28 and 712d369 compared full
responses before and after on generated inputs and found no difference (about
410,000 inputs for a5d1e28 and 3.2 million for 712d369, as their commit
messages record); the commit message of c4b61ed records only timings. A cursor
near the start of a valid formula costs one full read of the source, because
the never-break rule needs to know whether the source reads.

**Typing the corpus.** `tests/engine_latency.rs`, an ignored release test,
types every corpus formula one character at a time (2,431 rows), and 24 long
sources of about 1,000, 2,000 and 4,000 characters, four per length and mode,
made of corpus formulas and timed at every 41st character. Each keystroke is
the best of three calls. Gate: p99 under the budget. Five runs on 2026-12-30
(b58e6d7 plus the grammar changes of that day), without
`KATEX_LATENCY_REPORT_ONLY`
(`cargo test --release -p katex-complete --test engine_latency -- --ignored
--nocapture`), all passed; the range over the runs:

| Source length      | Keystrokes | p50          | p99          | Maximum      | Budget |
| ------------------ | ---------- | ------------ | ------------ | ------------ | ------ |
| up to 200 chars    | 39,816     | 24–25 µs     | 0.32–0.34 ms | 0.49–0.71 ms | 1 ms   |
| 201 to 4,000 chars | 1,365      | 0.19–0.20 ms | 1.03–1.10 ms | 1.53–2.30 ms | 5 ms   |

The figures depend on machine load. Runs on 2026-12-28 saw p99 of 0.32–0.54 ms
and 0.75–1.50 ms, p50 up to 39 µs and 0.32 ms, and one maximum of 1.08 ms at
200 characters, over the 1 ms budget; the gate is on p99. Against the worst
p99 of 2026-12-30, the gate holds with a margin of about 3 at 200 characters
and 4.5 at 4,000.

## 13. Test plan

### 13.1 Ported TypeScript tests

`tests/engine_ported.rs` ports the 22 `it` cases of `engine.test.ts`. Fourteen
keep their expectation. The changes, listed in the test file:

| Case                | New expectation                                                   |
| ------------------- | ----------------------------------------------------------------- |
| `\s`, 5             | `\sqrt \sum \sin \sigma \subset`, all core; no `\Sigma`           |
| `\text{\a`, 2       | `\aa \ae`; the closer takes no list slot                          |
| `a_`                | inserts `{}` at 2..2; `a_` is not rewritten                       |
| memory record       | a stub provider; its candidate follows the exact `\mathcal`       |
| mock retriever      | a stub provider returning `\alpha` for `\unknowncommand`: nothing |
| `\al` (three cases) | `\alpha` is first, not merely present                             |

`(x+y)` stays (E10). `eval.test.ts` is not ported: metrics are M9, retrieval
M8. `fixtures.ts` ranges that start after the backslash are wrong (applied,
`\sq` becomes `\\sqrt`): use the corrected ranges.

### 13.2 Ranking fixtures

`fixtures/complete/ranking.jsonl`, one case per line: `input` (with `‸`, two
of them for a selection), `mode`, `trigger`, `macros`, `top` (labels),
`absent`, `preselect`, `close`, and `row` (where the case comes from), `exact`,
`insert`, `inserts`, `replaced`. It holds every row of 9.2, every row of 5.3,
the inputs named in section 8 and every "nothing" case: comment, `\verb`,
`\url{`, `\color{`, plain letters. 106 cases; `tests/ranking.rs` checks them.

Ranking eval (`ranking_eval_does_not_fall` in `tests/ranking.rs`), on the 373
non-catalog corpus rows (193 distinct formulas; 180 rows inline, 193 display):
every command occurrence is typed with 1, 2 and 3 letters, the text after the
cursor dropped, list limit 5. A hit at rank k is a candidate there whose edit
writes the command. Measured 2026-12-28:

| Letters | Words | recall@1 | recall@5 | MRR    | Gates (r@1, r@5, MRR) |
| ------- | ----- | -------- | -------- | ------ | --------------------- |
| 1       | 1,614 | 0.3389   | 0.5248   | 0.4097 | 0.33, 0.52, 0.40      |
| 2       | 1,544 | 0.5460   | 0.7558   | 0.6308 | 0.54, 0.75, 0.63      |
| 3       | 1,472 | 0.6420   | 0.8098   | 0.7105 | 0.64, 0.80, 0.71      |

The gates are the first measurement rounded down and may not fall. The test
also prints the fully typed words that got an empty list, for any cause: 28,
18 and 82.

### 13.3 KaTeX oracle

`examples/completions.rs` cuts each distinct corpus formula at every token
boundary and inside each control word, with the text after the cut kept and
dropped, in both modes and strictness settings, and asks the engine (automatic
trigger; invoked too at token boundaries). It writes the top 5 and `close` as
JSONL. `rust/oracle/completion-check.mjs` (npm `oracle:completions`) builds it
in release and renders each edit as its plain text, so a filler stays
(`\color{x}`):

- **O1** (text after the cut dropped): prefix, `new_text`, then the closers of
  that text renders. Skipped where the text before the edit cannot be
  completed and the formula does not render in that mode either (a display
  environment in inline mode).
- **O2** (text after the cut kept): if the original renders, as it stands or
  with its closers, the source with the edit applied, plus closers, renders. A
  source that renders as it stands but not with its closers is a failure too.

Each run first judges planted lines and stops if a check or an allow class
misses one. It exits with status 1 on a failure the allow file does not cover,
on a listed case that no longer fails (full run only), and if the producer dies
or writes nothing. The method is in `rust/oracle/README.md`.

Allow file: `rust/fixtures/complete/oracle-allow.jsonl`. It has one class,
`grammar-refuses-source` (O2 only: KaTeX renders the source but the grammar
refuses it, so section 8 does not promise to keep it), and no cases. A class
for the grammar's expansion budget ("Too many expansions") was dropped: it
would also excuse an edit that loops. Such a case would be listed one by one.

Result, full run on 2026-12-28 (2d07dc1 plus the MSRV fixes of section 14): 1,222
of 1,222 formulas, 239,048 requests (74,368 invoked), 352,904 candidates and
28,116 closes; 239,858 O1 and 138,600 O2 checks, 2,562 skipped; **0
failures**, 0 allowed. 40 s after the build with 8 workers.

### 13.4 Robustness

`tests/engine_fuzz.rs`, with a small seeded generator and no new dependency:
every byte cursor and random selections over the corpus and random mutations of
it, both encodings, with astral characters inserted; also providers returning
bad ranges, offsets inside a character and NaN confidence. Assert no panic,
ranges on boundaries, every edit containing the cursor, UTF-16 and UTF-8
results agreeing.

Also: `Engine: Send + Sync`, a serde round trip, `lsp_snippet` escaping, and a
sweep that every catalog template is accepted at a fitting state.

A default run samples the rows. Two ignored tests take more, in release: on
2026-12-28 `many_mutated_rows` (200,000 mutations) passed in 50 s and
`every_byte_cursor_of_every_row` in about 8 minutes. CI runs the first
(section 14).

`every_byte_cursor_of_every_row` passed again on 2026-12-30 on b58e6d7 plus the
working-tree grammar changes, with the default seed, in 367 s: 21,580 rows
(the corpus and the check fixtures), 901,690 byte cursors and one random
selection per row (rows and cursors counted from the fixtures; the test prints
no count).

## 14. Tasks

Cargo runs from PowerShell, `--offline`, in the shared `rust/target`, one build
at a time: disk C: is nearly full. No new target directory. Tasks in a
wave own disjoint files; T1 creates every module as a stub.

| Task | Files                                                                                                                                                                                  | Done when                                                                                                                     | Depends |
| ---- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------- | ------- |
| T1   | `engine/{mod,types}.rs`, engine stubs, `lib.rs`, `token.rs`, `position.rs`, `grammar/{types,checker}.rs`, `katex-catalog/src/lib.rs`, both `Cargo.toml`s, a stub `benches/complete.rs` | API of section 4 compiles with and without `serde`; `Macro::new`, error impls tested; bench declared                          | -       |
| T2   | `grammar/{view,mod,recover,allowed}.rs`                                                                                                                                                | `position()`, `defined_names()`, recovering feed tested per gate case                                                         | -       |
| T3   | `profile-source.json`, then regenerated `generated-profile.ts`, `katex-grammar.json`, `generated.rs` (`profile:generate`, `grammar:extract`, `grammar:rust`)                           | `\exp` is bare; `npm run profile:check` and `npm test` pass                                                                   | -       |
| T4   | `engine/context.rs`                                                                                                                                                                    | one test per row of 5.3, the gate and the mid-word rule                                                                       | T1, T2  |
| T5   | `engine/validate.rs`                                                                                                                                                                   | section 8 steps 1 to 3; double subscript, auto-pair, broken suffix and smaller shape tests                                    | T1      |
| T6   | `engine/{rank,popular}.rs`                                                                                                                                                             | section 9 formula and order, unit tests                                                                                       | T1      |
| T7   | `engine/commands.rs`                                                                                                                                                                   | 6.1 and 6.2 with shapes and tab stops; catalog sweep passes                                                                   | T3-T6   |
| T8   | `engine/env.rs`                                                                                                                                                                        | 6.4 tests in both modes; before an unmatched `\end{name}` only `name` is tried (each rejection there reads to the source end) | T4-T6   |
| T9   | `engine/structure.rs`                                                                                                                                                                  | 6.3 and 6.5 tests                                                                                                             | T4-T6   |
| T10  | `engine/mod.rs`, the `RequestContext` constructor in `engine/types.rs`                                                                                                                 | `complete`, `complete_with`, `context`, `analyze`, `check`; 8.1, 8.2, 9.1; positions                                          | T7-T9   |
| T11  | `katex-complete-cli/**`                                                                                                                                                                | the three commands print the JSON of section 11                                                                               | T10     |
| T12  | `tests/engine_ported.rs`, `tests/ranking.rs`, `fixtures/complete/**`                                                                                                                   | ported and ranking cases pass                                                                                                 | T10     |
| T13  | `tests/engine_fuzz.rs`, `benches/complete.rs`                                                                                                                                          | 13.4 passes; section 12 budget met                                                                                            | T10     |
| T14  | `examples/completions.rs`, `oracle/completion-check.mjs`, `package.json`                                                                                                               | oracle gate passes                                                                                                            | T11-T13 |
| T15  | this file, the plan, `.github/workflows/katex-rust.yml`                                                                                                                                | status and results recorded; CI runs tests and oracle                                                                         | T14     |

Waves: (1) T1, T2, T3; (2) T4, T5, T6; (3) T7, T8, T9; (4) T10; (5) T11, T12,
T13; (6) T14; (7) T15.

M4 is done when the plan's row holds, the oracle has no unlisted failure and
section 12 is met.

Status (2026-12-28): all tasks are done, and so is M4: the plan's row holds,
the oracle has no failure, and the latency gate of section 12 holds. Commits:
T1 87d6317, T2 10d9e2b, T3 f819566, T4 841f1e9, T5 0d14b28, T6 09e5994, T7
078972c, T8 c6361ec, T9 6e6282e, T10 38be9fd, T11 302f568, T12 84cd157 and
cdae998, T13 81a7efb and 1b5ca7e, T14 2d07dc1. T15 is this record and the CI change. Work
outside the table: the never-break rule (41dc1ce), speed passes (c4b61ed,
a5d1e28, 712d369), fixes found by review and fuzzing (a031cf4, c6aaef4,
30b2ba3, 332a6b7), and `\TextOrMath` in the grammar (a183f86, M2 section 13).
Results:

- Ported tests: the 22 cases of 13.1 pass, with the changes listed there.
- Ranking: every fixture passes; the eval is in 13.2.
- Oracle: 0 failures, 0 allowed (13.3).
- Robustness: 13.4 passes, the long runs included.
- Budget: the latency gate holds (p99 0.39–0.53 ms at up to 200 characters,
  0.85–1.50 ms up to 4,000, over nine runs that day). By best time the chosen
  inputs are under budget, except the selection cases in some runs;
  criterion's means are over for several cases on the measuring laptop
  (section 12).
- T15 also replaced the two let chains in the crates, in `grammar/defs.rs`
  and `grammar/check.rs`. Let chains need Rust 1.88, and the MSRV is 1.85.
  With Rust 1.85.1 the whole workspace builds (`--all-targets`) and
  `cargo test --workspace --locked`, the MSRV job's command, passes.

CI (`.github/workflows/katex-rust.yml`) runs fmt, clippy (workspace, with all
features, and the library alone), the workspace tests, a build of the
library's tests and a run of its doc tests without `serde` (the workspace run
already runs those tests with it, and `serde` only adds serialization code
and its tests), rustdoc, the bench build, the release differential, the release
mask test and `many_mutated_rows`, `profile:check` and every oracle gate,
including the full completion oracle. It also runs the latency gate and prints
its figures. A shared runner's timing is noisy and its speed unknown, so the
step sets `KATEX_LATENCY_REPORT_ONLY=1`: a p99 budget miss is a warning on the
run and does not fail the job; an engine error or a corpus that does not load
fails it.

## 15. Not verified, risks and open questions

Verified since the design: the ranking fixtures (13.2), p50 and p99 over typed
corpus formulas (section 12), and the oracle gates, with O2 holding without
listed cases (13.3). The oracle's cuts after a typed `\left` also cover the
`d‸\right<mate>` shapes of step 3, which were only probed before.

Not verified:

- How Lattice's editor handles snippets, auto-pairs and preselection. M5 left
  this to Lattice's own process ([the guide](lattice-integration.md), section 5).
- CI has run and passed, last at 50322e8. The commits after it have not run
  there.
- The latency gate on a CI runner. CI runs it without failing the job
  (section 14).
- Mean times on a quiet machine. On the measuring laptop, with other programs
  running, one criterion run of 2026-12-30 had every mean under budget but the
  selection cases', and another run that day had eleven over (section 12).
- What switches the laptop between its two speeds (section 12): Assumed to be a
  power or clock state, not measured. The selection cases are under budget at
  both speeds; at the slower one `selection_open` takes 1.84 ms and
  `selection_closed` 2.12 ms (best, 2026-12-30).

Still open:

- None of the earlier items. `\tmspace` is read since 2026-12-30 (M2 section
  13 lists what is still refused), and the closer guard of 6.5 now counts
  unknown names, so `\left(\par\ ` and `\left(\foo\ ` get no `\right)`.

Risks:

- `POPULAR` rests on about 370 non-catalog corpus rows, mostly test cases.
  `\e` giving `\exp` before `\epsilon` and `\m` giving `\mathbf` before `\mu`
  are guesses.
- The grammar's known refusals hide some valid host macros. This is the safe
  direction.
- KaTeX accepts some results nobody wants. Argument reuse and the script rule
  are heuristics that the oracle cannot check; they rely on their own tests.

Decided after wave 3 (2026-12-24), both done (section 8):

- **A cut inside a word that opens a construct closed later.** `\le‸ft( x
\right)` used to rank `\le` first, because the relative check of section 8
  compares with the source minus the word, which is already broken. A candidate
  must now keep that closer matched, or it is dropped.
- **Never break a formula that reads.** The rule above covers openers only; cuts
  inside closer words (`\en‸d{matrix}`), inside commands whose arguments follow
  (`\de‸f\x{1}\x`, `\c‸olorbox{red}{x}`) and after a lone `\` before a brace
  still broke formulas that read. Where the source reads, a candidate must now
  read to the end. (The T12 fixtures showed that `\c‸olorbox{red}{x}` broke
  only when the second argument is text-only.)

Limit of the never-break rule: it applies only where the grammar itself reads
the source. Where KaTeX renders a formula that the grammar refuses, the relative
rule applies and candidates can still break it. A KaTeX sweep of about 27.5
million edits had 46,255 failures: none on sources the grammar reads, 85 of them
preselected. Fixing these is grammar (M3) work. Known kinds:

| Kind                                                                         | Failures    |
| ---------------------------------------------------------------------------- | ----------- |
| `\def`, `\newcommand`                                                        | 11,902      |
| `\expandafter`, `\noexpand`                                                  | 9,848       |
| `\renewcommand`                                                              | 7,485       |
| `\gdef`, `\edef`, `\xdef`                                                    | 2,230       |
| `\futurelet`, `\let`                                                         | 2,076       |
| `\set`                                                                       | 1,670       |
| `\genfrac`, `\tag` inside text `$`, `\TextOrMath`, `\tmspace`, CD, ©/®       | about 1,300 |
| Other, mostly one mutant aligned formula with `\\[1em\hline]` and font cases | 9,742       |

Other known cases: a macro parameter used twice (`\def\x#1{#1#1}`), and a host
macro whose body leaves `\sqrt[` open. The grammar has read `\TextOrMath` since
a183f86 (M2 section 13); the counts above predate that.

Decided (2026-12-24, defaults the owner may overrule):

1. `{}` after `^` and `_` is offered as a candidate, not inserted
   automatically.
2. In display mode, environment templates put each row on its own line;
   inline templates stay on one line.
3. The ported expectations that 13.1 changes on purpose count as "ported tests
   pass", provided each change states its reason there.
