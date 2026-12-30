# M2 design: lexer and grammar state

Status: accepted for M2 (2026-12-23). Part of the [Rust engine plan](rust-engine-plan.md).
The code now targets KaTeX 0.19.1; the KaTeX 0.17.0 claims below are as measured
then. The M5 changes are in [the M5 design](rust-tauri-design.md).

This design came out of a review round: three independent designs (one mirroring
KaTeX's parser, one shaped as a decoder automaton for the transformer track, one
optimised for editor robustness), each required to back its claims by running
KaTeX 0.17.0. A judge spot-checked several hundred claims, scored the designs
(appendix A) and merged them, using the decoder design as the base. A further 26 claims were re-run against KaTeX when the design was
adopted, with no mismatch.

Decisions taken when adopting it:

- **Strictness.** Lattice renders with `strict: "ignore"`, which accepts what
  KaTeX's default (`"warn"`) accepts ([M5 design](rust-tauri-design.md), F1 and
  F3), so the library must accept what KaTeX's default accepts. KaTeX's
  `strict` option only gates nine non-LaTeX behaviours (`unknownSymbol`,
  `unicodeTextInMathMode`, `mathVsTextUnits`, `mathVsTextAccents`, `mathVsSout`,
  `commentAtEnd`, `textEnv` (more cells than array columns),
  `newLineInDisplayMode` and `htmlExtension`), so `Grammar` takes a
  `Strictness` option: `Default` (KaTeX's default, the library default) and
  `Error` (`strict: "error"`). The sections below describe the `Error` model;
  [what `Default` changes](#default-strictness) is listed near the end, and the
  oracle checks every fixture under both settings.
- **`\href`, `\url`, `\includegraphics`** count as valid input but are never offered
  as completions, and the decoder deny set excludes them.
- **Ranking** (`\al` offering `\alpha` before `\begin{aligned}`) is an M4 engine test;
  M2 only tests that `\al` resolves to a command.
- **Scope.** In-formula definitions (`\def`, `\newcommand`, `\let`) stay in M2,
  because catalog examples use them and the prefix gate covers every example.

All claims below were run against KaTeX 0.17.0 (`strict:"error"`, `trust:false`) or cite its source.

**Principles**

- One pure function `check(state, token) -> Result<Action, Reject>` and one `apply(Action)`. `feed` is check then apply. `permits` is check alone. This gives atomicity and mask equivalence without cloning.
- **Invariant:** every reachable state has a completion. A token leading to a dead state is rejected when it arrives.
- Where modelling KaTeX exactly is too costly, reject (never accept), and list the case in section 13. Exception: the user-macro cases listed there.

**Resolved conflicts**

| Topic                                  | Chosen                                                            | Why                                                              |
| -------------------------------------- | ----------------------------------------------------------------- | ---------------------------------------------------------------- |
| Atomicity                              | `check`/`apply` (faithful's idea, decoder's contract)             | No clone or allocation per `permits`                             |
| Errors                                 | Outside the state (decoder, faithful)                             | Cheap clones; equal positions compare equal                      |
| Stack                                  | `Vec<Frame>` with `Copy` frames                                   | Simpler than inline array plus spill                             |
| Whitespace after a control word        | Part of the token (KaTeX)                                         | Matches `Lexer.ts`; editor's separate token needs a special case |
| Mask                                   | Evaluate `check` once per command "shape" (faithful), then expand | Equivalent by construction; no hand-kept predicate tables        |
| Catalog macros                         | Not expanded; probed facts plus cost                              | Expansions use internal commands                                 |
| Parameterised user macros              | Argument mode recorded at definition, no replay                   | Replay moves to M3                                               |
| Infix in isolated slot (`\frac\over2`) | Accept                                                            | KaTeX does; editor's rejection is unnecessary                    |
| Command prefix at cursor               | Handled by the analyzer, not the lexer                            | All agree                                                        |

## 1. Token model and lexer (`Lexer.ts`)

```rust
pub struct Span { pub start: u32, pub end: u32 }   // UTF-8 bytes
pub enum TokenKind {
    ControlWord,                 // \[a-zA-Z@]+ ; span includes swallowed [ \r\n\t]*
    ControlSymbol,               // \ + one BMP scalar, including \\
    ControlSpace,                // \\(\n|[ \r\t]+\n?)[ \r\t]*
    Char,                        // one scalar plus trailing U+0300..U+036F
    BeginGroup, EndGroup, Sup, Sub, Amp, Hash,
    Space,                       // run of [ \r\n\t]
    Comment { terminated: bool },
    Verb { terminated: bool },   // whole \verb|..| is one token
    LoneBackslash, Invalid,
}
pub struct Token<'s> { pub kind: TokenKind, pub span: Span, pub text: &'s str }
pub fn next_token(src: &str, at: usize, percent_is_literal: bool) -> Option<Token<'_>>; // never fails
```

- `[` and `]` are `Char`. Their meaning is decided by the grammar.
- `\verb*`: the delimiter is **any** character, including letters and `*`. `\verb`: any character except ASCII letters and `*`. The body cannot contain `\n`, `\r`, U+2028 or U+2029. A space can be a delimiter (`\verb y `, present in the catalog corpus).
- `%` runs through `\n`. Unterminated is an error under strict.
- Invalid: other C0 controls, U+2028/9, U+E000–F8FF, and `\` before an astral character.
- Only space, CR, LF and tab are whitespace.
- **`percent_is_literal`** comes from `state.lex_mode()`. It is true only while a `url` literal is pending **and** no enclosing frame is a scanned function argument or option (context bit `SCANNED`).
- A control word ending at the cursor that names nothing is provisional. The analyzer holds it back as `Partial`.

The grammar consumes resolved terminals, so a decoder never lexes:

```rust
pub enum Terminal<'a> {
    Command(CmdId), Name(&'a str),            // Name: user, host or unknown
    Char { c: char, marks: &'a str },
    BeginGroup, EndGroup, Sup, Sub, Amp, Hash, Space, ControlSpace,
    Comment { terminated: bool },
    Verb { terminated: bool, drawable: bool },
    OpenVerb { delimiter: Option<char>, drawable: bool }, // no closing delimiter yet
    LoneBackslash, Invalid,
}
```

`drawable` says whether KaTeX's typewriter font has every glyph of the body;
`strict: "error"` refuses a `\verb` that shows any other.

## 2. Macro handling (`MacroExpander.ts`, `macros.ts`, `functions/def.ts`)

**Catalog macros** are treated by probed signature and never expanded:

- Text-mode argument: `\clap \llap \rlap \underbar \tag`.
- `\substack`: rows but no `&`. `\Bra \Ket \Set \Braket`: the body sits inside `\left…\right`.
- `\hspace`: a size. `\char`: its own number automaton.
- `\bgroup`, `\egroup`: group open and close wherever KaTeX expands (list and operand positions), never for argument scanning. A `}` may close a `\bgroup` plain group and `\egroup` may close a `{` plain group. Neither closes or opens a scanned argument.

**Built-in macro calls.** `\TextOrMath{text}{math}` (added in M4, commit a183f86) is read through the splice machinery of host macros, as two built-in bindings, one per mode (`Grammar::builtins`; `names_builtin` and `invoke_builtin` in `grammar/macros.rs`). A call costs one expansion. The argument of the current mode is read in place; the other is only brace-counted. Host macros may not define it (a name KaTeX uses itself), and a formula's own `\def` or `\renewcommand` of it is refused, although KaTeX renders it. Its refusals are those of a user macro with arguments; section 13 lists them.

**Expansion budget.** Each macro command has a probed `expansion_cost`. The state sums it and rejects above 1000 (`maxExpand`).

**Host macros** (`\RR` → `\mathbb{R}`) are compiled once into `Grammar`.

- Zero parameters: the replacement terminals are fed through the machine, so `\def\a{\left(}\a x\right)` style fragments work. In an unbraced argument slot the whole expansion must be a complete expression (`\def\a{bc}\frac\a d` renders). In a script slot only the first operand is the script.
- With parameters: each `#n` gets a mode (math, text, raw) by walking the body. Calls are then checked like a function.
- Recursion is bounded by the budget.

**Definitions in the formula.** This is required in M2: nine catalog examples use `\def`, `\let` or `\futurelet`.

- `\def \gdef \edef \xdef`: name (not `\ { } $ & # ^ _`; `\def[x]{x}` is valid), parameter text, brace-counted body. The body is not checked.
- `\newcommand` rejects an existing name and `\renewcommand` a missing one, at the name token. `\providecommand` accepts both. Then `[n]` and the body.
- `\let name [=] token`; `\futurelet name tok tok`; `\global` and `\long` must precede a definition.
- Scope: groups, argument groups and cells end a definition. `\left…\right` does not.
- Zero-parameter uses are spliced like host macros. Parameterised uses follow the host rule, and the name token is accepted only if a trial expansion with `{}` arguments succeeds on a clone (`\def\a#1{x^}\a{}` fails).
- Delimited parameters are stored and matched literally.

## 3. Grammar state

```rust
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct GrammarState {
    stack: Vec<Frame>,                 // stack[0] = root; reserve 16, cap 256
    literal_text: SmallText,           // used only by the top Literal
    leftright_depth: u16,
    expansions: u16,
    flags: StateFlags,                 // TAG_SET, OPEN_COMMENT
    defs: Option<Arc<Defs>>,           // persistent list; None almost always
    saved_defs: Vec<(u16, Option<Arc<Defs>>)>,
    grammar: Arc<Grammar>,             // excluded from Eq/Hash
}
#[derive(Clone, Copy)]
enum Frame { Expr(Expr), Call(Call), Script(ScriptKind), Literal(Literal), Def(DefStage) }
struct Expr { end: End, mode: Mode, atom: AtomFlags /*OP SUP SUB PRIME INFIX_JUST*/, infix_seen: bool, ctx: Ctx }
enum End {
    Eof, Group { bgroup: bool }, Argument, Bracket, SemiSimple,
    LeftRight { open: DelimId }, Cell(Cell), Dollar, Paren, CdLabel { arrow: u8, second: bool },
}
struct Cell { env: EnvId, col: u16, max_cols: u16, row_start: bool, relax_seen: bool }
struct Call { callee: CmdRef, next_arg: u8, star_pending: bool, as_operand: bool }
bitflags-like Ctx { SCANNED, IN_BRACKET, HAS_CR }   // hand-written u8
```

- `ctx` is inherited when a frame is pushed, so no stack walk is needed. `IN_BRACKET` clears inside a `{…}` group. `SCANNED` never clears.
- **Delivery rule:** a finished frame pops and delivers one atom. `Call` advances and may deliver again. `Script` pops and marks `SUP`/`SUB`. `Expr` gets a fresh atom with `OP` from the command. Delivery never fails.

## 4. Argument consumption (`Parser.parseArguments`, `parseGroupOfType`, `scanArgument`)

Optional arguments come first. Three slot kinds:

1. **Scanned** (`math`, `text`, `original`, `hbox`, non-primitive). `{` pushes `Expr(Argument)` in the slot's mode. Otherwise one raw token, which must be a complete expression by itself.
   - Valid: `\frac\sum1`, `\frac'1`, `\frac\bf x`, `\frac\over x`, `\frac\,x`.
   - Invalid: `\frac\sqrt2 3`, `\frac\text x`, `\frac\mathbf x`, `\hat\hat a`, `\frac x^2`.
2. **Operand** (`primitive`, `^`/`_`, and `\sqrt` body without an index). `{`, `\begingroup`, `\bgroup`, a symbol, or a command with the `operand` fact, which then reads its own arguments.
   - Valid: `x^\frac12`, `x^\mathbf{a}`, `\sqrt\frac12`.
   - Invalid: `x^\sum`, `x^\sqrt2`, `x^\left(`, `x^\color{red}`, `\sqrt[3]\frac12`, `a^\\`.
   - `\relax` is skipped in a script slot (`x^\relax2`) and rejected in other operand slots.
3. **Delimiter** (`\left \middle \right \big…`): `is_delimiter`, spaces allowed. `\big{(}`, `\left\mid` and `\left\llbracket` fail.

**Optional `[…]`** opens only when a `Call` sits at an optional index and the next non-space, non-comment raw token is `[`. Otherwise skip the slot and reprocess the token (`\frac[1]2` and `\alpha[` are symbols). The first `]` at brace depth 0 ends it.

**Bracket dead ends.** While `IN_BRACKET`, reject:

- `]` in any role other than closing the option, including as a delimiter.
- `[` that would open a nested option or size: after an optional-taking command, after `\\`, or for `matrix*`.
- Any other use of `[` stays legal (`\sqrt[[]{}` renders).

**Literals** (pure automata, each with `push`, `accepting`, `closing`):

| Literal                   | Rule                                                                                                                                            |
| ------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------- |
| Color                     | `#` + 3, 4, 6 or 8 hex, or 6 hex, or `[a-z]+` (case-insensitive). No spaces. Unbraced is one token                                              |
| Size, unbraced            | anchored `^[-+]? *(?:$\|\d+\|\d+\.\d*\|\.\d*) *[a-z]{0,2} *$` over tokens; the first non-extending token ends it and is reprocessed             |
| Size, braced or bracketed | unanchored first match of number plus two letters, braces allowed; the unit must be valid                                                       |
| Size units                | `\mkern \mskip`: only `mu`, math only. `\kern \hskip \hspace`: no `mu`. `\tmspace`: see below. Others: any                                      |
| Size blank                | mandatory `{}` is 0pt; `[]` is invalid; `\mkern{}` and `\hspace{}` fail                                                                         |
| `\char`                   | decimal, `'` octal, `"` hex, or backtick plus one token; below 0x10FFFF; no braces                                                              |
| url, raw                  | brace-counted verbatim, or one token                                                                                                            |
| Env name                  | range over the sorted environment table, filtered by display mode                                                                               |
| Preamble                  | `array`/`darray`: `l c r \| :` and spaces. `subarray`: at most one `l` or `c`. `matrix*`: optional `[l\|c\|r]`. `alignat`: digits, may be empty |

- **Unbraced size before a scanned argument** (`\raisebox`, `\genfrac` size, `\rule` later slots): KaTeX's buffered lookahead loses a token, so `\raisebox1em{x}` and `\rule1em{2em}` fail. For `\raisebox` and `\genfrac` require braces. For `\rule`, allow unbraced but then require the later slots to be unbraced (`\rule1em2em` renders).
- `\genfrac`: math, math, size, text, math, math.
- `\href`, `\url`, `\includegraphics` are valid (and blocked for completion). `\html*` commands are rejected.
- One optional `*` for `\operatorname`, `\hspace`, `\tag`; spaces allowed before it.

## 5. Special constructs

**`\left \middle \right`** (`delimsizing.ts`)

- `\right` only when `LeftRight` is on top. `\middle` when `leftright_depth > 0` in math mode, at any nesting.
- `&`, `}`, `\end` are rejected directly inside. `\\` is a plain newline.
- The closed pair does not accept `\limits`.

**Infix** (`\over \choose \atop \brace \brack \above`)

- One per expression; math only; empty operands are fine.
- `^ _ '` immediately after it are rejected (`a\over_2`, `a\over'` fail).
- `\above` takes a size.

**Declarations**

- No frame: they end where the enclosing expression ends. They reset the atom flags.
- The sizing commands (`\large` …) also reset `infix_seen` (`a\over\large b\over c` renders).
- `\color`, the style commands and old font commands do not (`a\over\displaystyle b\over c` fails).
- Not usable as operands.

**Scripts** (math only)

- Double `^` or `_` is an error. `'` counts as superscript. A run of primes may be followed by `^`.
- A space breaks the run (`x' ^2`, `x' '` fail). A comment does not.
- Unicode scripts set the flag without checking: `x^2²`, `x'²`, `x²²` pass; `x²^2`, `x²'` fail. `²` with no base fails; `{}²` passes.
- Empty base is legal.

**`\limits`, `\nolimits`** need `OP`, which survives scripts and primes. They fail after `{\sum}`, `\sum\relax`, `\sum\bf`, `\overset{a}{b}`, `\mathrel{x}`.

**Environments** (`environment.ts`, `array.ts`, `cd.ts`)

- Name: no spaces inside the braces. `\end{name}` only when a `Cell` is on top, with the matching name.
- Display only: `equation align alignat gather split CD` (and stars).
- `&` only when a `Cell` is on top and under the limit:

| Environment            | Cells per row                                                            |
| ---------------------- | ------------------------------------------------------------------------ |
| `array`, `darray`      | preamble entries **including** `\|` and `:`; empty preamble is unlimited |
| `alignat`, `alignedat` | 2n; blank or 0 is unlimited                                              |
| `split`                | 2                                                                        |
| `equation`, `subarray` | 1                                                                        |
| others                 | unlimited                                                                |

- `\\` starts a row. An immediately adjacent `[` opens a size (`a\\ [x]` is content). `\newline` takes no size.
- `\cr` needs `HAS_CR`: set by every environment except `equation`/`equation*`, and inherited. It takes no size from the adjacency rule above (test `\cr[1em]` in T6).
- `\hline`, `\hdashline`: only at row start, after spaces and at most one `\relax`.
- `\tag`: display only, one pending at a time. The flag clears at row end only in `align align* alignat alignat* gather gather*`. Not in `equation`, `split` or `aligned`.
- `CD`: `@` then one of `<>AV=|.`. The first four need two more copies in the same segment at top level. No second `@` inside a label.

**Text mode** (from `text`/`hbox` slots)

- No `^ _ &`, no infix. Commands need effective text mode.
- `$` and `\(` push a math expression; only the partner closes it. Both are errors in math.
- Characters need the probed code-point ranges, separately per mode: `\text{中é}` passes, `\text{α}` fails, `é` in math fails, `α` passes.

## 6. Error tolerance

```rust
pub struct Diagnostic { pub span: Span, pub kind: ErrorKind }
#[non_exhaustive]
pub enum ErrorKind {
    UnknownCommand, WrongMode, DisplayOnly, BlockedByStrict, NotAllowedAsArgument,
    MissingArgument, UnmatchedCloser, DoubleSuperscript, DoubleSubscript,
    LimitsWithoutOperator, DoubleInfix, InvalidDelimiter, MiddleWithoutLeft,
    UnknownEnvironment, EnvironmentMismatch, AmpersandOutsideAlignment, TooManyColumns,
    MisplacedHline, MultipleTag, InvalidSize, InvalidColor, InvalidNumber, InvalidCharacter,
    UnterminatedVerb, UnterminatedComment, ExpansionLimit, AlreadyDefined, NotDefined,
    UnreachableClose, TooDeep,
}
```

`check` never panics and never mutates. Recovery lives in the analyzer:

| Rejected token                                                 | Action                                          |
| -------------------------------------------------------------- | ----------------------------------------------- |
| `}`, `\end`, `\right` with a matching frame deeper             | pop to it, one diagnostic per abandoned frame   |
| closer with no match                                           | skip                                            |
| any token while `Call`, `Script`, `Literal` or `Def` is on top | drop that frame (`MissingArgument`), retry once |
| anything else                                                  | record and skip                                 |

"Completable" means no diagnostics and `closers().complete`. Each `Expr` frame's opener offset is kept in a side vector for M3 and M4. M2 does not keep the offsets: M3 adds the vector with its first user.

## 7. `allowed_next()` and the decoder mask

```rust
pub struct ClassSet(u64);
pub enum TokenClass {
    OpenBrace, CloseBrace, OpenOption, CloseOption, Symbol, Function, Operand,
    BareArgument, Delimiter, Sup, Sub, Prime, UnicodeScript, Limits, Infix, Declaration,
    Ampersand, RowSeparator, Hline, Tag, Begin, End, Right, Middle, MathOpen, MathClose,
    EnvNameChar, ColorChar, SizeChar, Digit, Verbatim, DefName, Space, EndOfInput,
}
pub struct Allowed { pub classes: ClassSet, pub mode: Mode }

pub struct Vocabulary { /* terminals per id, shape per id, deny set */ }
pub struct TokenMask { words: Vec<u64> }
impl Vocabulary {
    pub fn new(grammar: &Arc<Grammar>, tokens: &[&str]) -> Result<Self, VocabError>;
    pub fn mask(&self, state: &GrammarState, out: &mut TokenMask);
}
```

- `Allowed` is informative (for the engine). `permits` and `mask` are exact.
- **Shape** = everything `check` reads about a command (modes, operand, needs-args, limits, delimiter, infix, declaration kind, special handler, cost). `mask` runs `check` once per shape (expected under 150) and expands the result to token ids.
- Per-id evaluation is used for definition-name slots, user macros, and character or literal tokens.
- Multi-character vocabulary tokens are stepped on a clone.
- Detokenizing inserts a space between a control word and a following letter or `@`.
- The deny set lets a model never emit definitions, `\href`, `\url`, `\includegraphics`, `\verb` or blocked entries. Closer fillers are never denied.

**Tokenizer contract** (decided). A vocabulary token must lex into whole
terminals on its own.

- A model tokenizer keeps every control word (`\frac`, `\alpha`) in one token.
  Space tokens are fine.
- `Vocabulary::new` returns a `VocabError` that names every token that is
  empty, starts with a combining mark (it would join the character before it),
  or ends in a `\` or in a control word that names no catalog command and no
  host macro (`\fr`).
- Mask semantics are on terminals. Source text is built with
  `Vocabulary::push`, which puts a space between a control word and a following
  letter or `@`; the state is advanced with `feed_source` on the token.
- **Fallback.** A mask that holds only whitespace and comments does not mean
  that the input is a dead end: no vocabulary token can write a new name
  (`\newcommand{`, section 13). The engine then takes the text from
  `closers()`, which has to write a fresh name.

## 8. `closers()`

```rust
pub struct Closers {
    pub suffix: String,
    pub complete: bool,
    pub replace_partial: Option<Span>,
    pub steps: Vec<CloserPiece>,      // "\\right)", "\\end{aligned}" for M4
}
```

Loop: finish the partial lexeme; add `\n` if a comment is open; then, until complete, take the canonical token for the top frame, `check` and `apply` it, and append it (with a space between a control word and a letter). A rejected canonical token is a `debug_assert` failure and returns `complete: false`. It never panics in release.

| Top frame                          | Canonical                                                                                                                                   |
| ---------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------- |
| Group, Argument                    | `}` (`\egroup` if opened by `\bgroup`)                                                                                                      |
| SemiSimple, Bracket, Dollar, Paren | `\endgroup`, `]`, `$`, `\)`                                                                                                                 |
| LeftRight                          | `\right` + mate; use `.` if there is no mate or the mate is `]` while `IN_BRACKET`                                                          |
| Cell                               | `\end{name}`                                                                                                                                |
| CdLabel                            | the remaining arrow characters; after a lone `@`, `.`                                                                                       |
| Script, operand, scanned argument  | `{`                                                                                                                                         |
| Delimiter                          | `.`                                                                                                                                         |
| Optional index                     | skip                                                                                                                                        |
| Size                               | `{}` when nothing is typed (`{0mu}` for mu-only, `{0em}` for `\hspace`); otherwise the shortest DFA path (`em`, `1em`, partner unit letter) |
| Size after `\\[`                   | `0em]`                                                                                                                                      |
| Color                              | `{red}`; partial hex padded to the next legal length                                                                                        |
| `\char`                            | `65`; after `"`, `41`; after `'`, `101`; after a backtick, `a`; else digits up to a code point that renders                                 |
| Env name                           | shortest legal name with the prefix, then `}`                                                                                               |
| Preamble, url, raw                 | `{}` or the missing `}`                                                                                                                     |
| Unterminated `\verb`               | its delimiter; bare `\verb` gets `\|\|`                                                                                                     |
| Def stages                         | name `\x`; body `{}`; after a parameter `#`, the next digit; `\let` and `\futurelet` get `\x` then `\relax`                                 |

**Partial word.** Keep it if it is already an acceptable command (`\in` stays). Otherwise take accepted, unblocked commands with that prefix, ordered by shortest name plus closers. A lone `\` tries space, `{`, `|`, `}` in that order. `\begin{al` gives `igned}\end{aligned}` inline.

**Why it terminates and renders:** each step pops a frame, advances an argument or shortens an automaton's distance to acceptance. Each token passed `check`. The fillers were probed: `\frac{}{}`, `\sqrt[]{}`, `x^{}`, `x^\relax{}`, `\left.\middle.\right.`, `\big.`, `\kern{}`, `\mkern{0mu}`, `\hspace{0em}`, `\rule{}{}`, `\genfrac{}{}{}{}{}{}`, `\char65`, `\char"41`, `\char'101`, `\verb||`, `\def\x#1{}`, `\let\a\relax`, `a\\[0em]`, empty environments, and `\begin{CD}@.\end{CD}` in display. "Shortest" means greedy-minimal, not proven minimal.

## 9. Public API

```rust
pub struct Macro { pub name: String, pub expansion: String }
pub struct Grammar { /* mode, host macros, shape table */ }
impl Grammar {
    pub fn new(mode: MathMode, macros: &[Macro]) -> Result<Arc<Self>, MacroError>;
    pub fn start(self: &Arc<Self>) -> GrammarState;
}
impl GrammarState {
    pub fn feed(&mut self, t: Terminal<'_>) -> Result<(), ErrorKind>;
    pub fn permits(&self, t: Terminal<'_>) -> bool;
    pub fn allowed_next(&self) -> Allowed;
    pub fn closers(&self) -> Closers;
    pub fn is_complete(&self) -> bool;
    pub fn lex_mode(&self) -> bool;                    // '%' is literal
    pub fn mode(&self) -> Mode;                        // Math | Text
    pub fn open_constructs(&self) -> impl Iterator<Item = OpenConstruct>; // innermost first; row, column, command, arg index
}
pub struct Analysis { pub state: GrammarState, pub diagnostics: Vec<Diagnostic>, pub partial: Option<Span> }
impl Analysis { pub fn closers(&self) -> Closers; }
pub fn analyze(source: &str, cursor: usize, encoding: PositionEncoding, grammar: &Arc<Grammar>) -> Analysis;
impl PositionEncoding {
    pub fn to_byte(self, source: &str, offset: usize) -> usize;   // clamps, rounds down
    pub fn from_byte(self, source: &str, byte: usize) -> usize;
}
```

- `state_at(cursor)` is `analyze`, which lexes only `source[..cursor]`. The plan's `Engine::analyze` wraps it in M4.
- Core spans are bytes. `Diagnostic.span` and `partial` are converted to the caller's encoding.
- No checkpoint cache (`Session`) in M2. Add it if the benchmarks require it.

## 10. Performance

- Hand-written byte scanner; no regex, no allocation.
- Command lookup is a binary search; decoder terminals carry `CmdId`.
- `check`/`apply` are O(1) in the length of the input: context bits and depth counters avoid stack walks. With definitions, a token may be looked up among them; a name keeps one for each open group. No steady-state allocation.
- Trial expansion (user macros) and splicing are the only non-constant paths, bounded by the budget. Benchmark them separately from the 10 µs target.
- `mask`: about 150 checks plus bit expansion.
- No runtime dependency beyond `katex-catalog`. `criterion` is a dev-dependency, pinned to 0.7 (Rust 1.80; 0.8 needs a newer Rust than 1.85).

Measured with `cargo bench -p katex-complete` on one Windows desktop (release, `Default`; treat them as orders of magnitude):

| Bench                         | Input                                             | Time                   |
| ----------------------------- | ------------------------------------------------- | ---------------------- |
| `feed/corpus`                 | every corpus source, about 16,500 tokens          | 380 ns per token       |
| `long_formula/feed_source`    | a 10 kB `gathered` formula                        | 2.9 ms                 |
| `long_formula/analyze_at_end` | the same, cursor at the end                       | 3.0 ms                 |
| `closers`                     | `\frac{a` / twelve nested stems                   | 5.5 µs / 370 µs        |
| `allowed_next`                | the same two states                               | 71 µs / 74 µs          |
| `mask`, 1,383 tokens          | start / argument / environment name / `\def` body | 91 / 93 / 151 / 475 µs |

`feed` is well inside the 10 µs target. The mask misses 100 µs on some states, as noted under T9.

## 11. Test plan

1. **Targets** (`tests/targets.rs`), one test each:
   - `\sum \int \lim` push no `Call`.
   - `\frac12{` and `\alpha{` open plain groups.
   - `\left(` closes with `\right)`; `\middle` outside `\left` is rejected.
   - `&` and column per environment.
   - `[` is optional only directly after a command that takes one.
   - `\begin{` expects an environment name; `\al` resolves to a command, never `\begin`.
   - `\textbf`, `\hbox`, `\colorbox`, `\raisebox` give text mode.
2. **Conformance** (`rust/fixtures/grammar/*.jsonl`, `{source, display, valid}`): every example in this document and in the judge probe scripts, re-verified against KaTeX by `rust/oracle/check-fixtures.mjs` so upgrades show drift.
3. **Prefix gate (100%).** Corpus: the 1,030 catalog examples (all render in both modes), KaTeX-valid strings from `fixtures.ts`, `analyzer.test.ts` and `engine.test.ts`, and a hand-written nested file. `examples/prefixes.rs` emits `{prefix, display, accepted, completed}` for every token boundary; `rust/oracle/check-prefixes.mjs` requires `accepted` and renders `completed`. Runs in CI.
4. **Mask equivalence:** `mask == {t | permits(t)}` on all corpus states.
5. **Random walk:** seeded, biased to structural classes, both modes, at least 100k steps; every step renders `prefix + closers()`.
6. **Reverse check** (report only): masked-out tokens that KaTeX would accept.
7. **Robustness:** random bytes and truncations never panic.
8. **Benches** (`benches/grammar.rs`): per-token feed, deep nesting, `mask`, `closers` on a lone `\`, `analyze` at 200 and 4,000 characters.

The owner's formulas are an optional local run through an environment variable, never committed.

## 12. Work breakdown

Core paths are under `rust/crates/katex-complete/src/`. Commit in small topic commits on `rust-engine`.

| #   | Task                                       | Files and types                                                                                                                                                                                                                                                                                                                                                                             | Acceptance                                                                                                                                    | After                     |
| --- | ------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------- |
| T1  | Catalog grammar facts                      | `scripts/extract-katex-grammar.mjs`, `generate-rust-catalog.mjs`, grammar JSON, `katex-catalog/src/{lib,generated}.rs`. `GrammarFacts` on `Command` (strict-effective modes, `operand`, `limits`, `declaration`, argument-mode overrides, `body_kind`, `star`, `expansion_cost`, `renderable`); `max_columns`, `collects_tags`, `has_cr` on `Environment`; code-point ranges; delimiter fix | `--check` passes; tests: `\rlap` is text, `x^\sum` not operand, `\darr` is a delimiter, `\ne` cost > 1; facts probed in more than one context | none                      |
| T2  | Lexer, terminals, positions, type skeleton | `lexer.rs`, `token.rs`, `position.rs`, `grammar/types.rs` (every `Frame`, `End`, `ErrorKind`, `check`/`apply` signatures with stubs)                                                                                                                                                                                                                                                        | token texts match KaTeX's `Lexer` over the corpus (Node diff); all section 1 cases; fuzz never panics; UTF-16 round-trips                     | none                      |
| T3  | Literal automata                           | `grammar/literal/{size,color,number,envname,preamble,verbatim}.rs`                                                                                                                                                                                                                                                                                                                          | every accepted state up to length 6 has a `closing` that KaTeX renders                                                                        | T2 types                  |
| T4  | Harness and corpus                         | `rust/oracle/{check-fixtures,check-prefixes,build-corpus}.mjs`, `rust/fixtures/`, `examples/prefixes.rs` stub                                                                                                                                                                                                                                                                               | corpus contains only KaTeX-valid strings; fixtures agree with KaTeX                                                                           | none                      |
| T5  | Core machine                               | `grammar/{state,check,apply,expr,args,script,infix,leftright}.rs`                                                                                                                                                                                                                                                                                                                           | targets 1, 2, 3, 5; bracket dead-end cases rejected; section 4 fixtures                                                                       | T1–T3                     |
| T6  | Environments, CD, tags, text mode          | `grammar/{env,cd,text}.rs`                                                                                                                                                                                                                                                                                                                                                                  | targets 4, 6, 7; section 5 fixtures, including `\cr[1em]`                                                                                     | T5                        |
| T7  | Macros and definitions                     | `grammar/{macros,defs,budget}.rs`                                                                                                                                                                                                                                                                                                                                                           | section 2 fixtures; all nine def-family catalog examples; 300 `\ne` rejected, 999 `\R` accepted                                               | T5 (parallel with T6)     |
| T8  | Closers, partial words, analyze, recovery  | `closers.rs`, `recover.rs`, `analyze.rs`                                                                                                                                                                                                                                                                                                                                                    | a closer test per frame kind; `\sqrt[\left[` gives `\right.`                                                                                  | T6, T7                    |
| T9  | `allowed_next` and vocabulary mask         | `allowed.rs`, `vocab.rs`                                                                                                                                                                                                                                                                                                                                                                    | equivalence test passes                                                                                                                       | T6, T7 (parallel with T8) |
| T10 | Gate, random walk, benches, CI             | `tests/`, `benches/grammar.rs`, `.github/workflows/katex-rust.yml`                                                                                                                                                                                                                                                                                                                          | 100% prefix completability; random walk clean; under 10 µs per token; clippy pedantic and docs clean                                          | T8, T9                    |

T1, T2 and T4 run in parallel. T3 starts once T2's types are committed. T5 runs alone. T6 and T7 must edit only their own modules plus one dispatch line each in `check.rs`.

## 13. Risks and open questions

**Risks**

1. **Schedule.** This is likely at the top of or beyond the plan's 4–7 days, mainly from T1 probing and random-walk fix rounds.
2. **Probed facts may miss context effects.** The random walk is the safeguard.
3. **The catalog corpus is flat.** 100% on it proves little without the nested corpus and the walk.

**Known differences (hand to M3)**

- Over-strict:
  - `\raisebox1em xy` (lookahead quirk).
  - `\hspace{1emx}` and other trailing content in `\hspace`.
  - A command inside a braced size: `\kern{1em\color}`, `\kern{\hline 1em}`.
  - Catalog macros that depend on their expansion's lookahead (such as `\pmod\frac12`, which renders).
  - `\noexpand` and `\expandafter` tricks, and macros inside literal arguments (`\color{\c}`).
  - `\tmspace` is read since 2026-12-30: its three arguments are one literal
    (`grammar/literal/tmspace.rs`), because two of them are spliced unbraced
    into one size. Math reads that size from `#1#2`, text from `#1#3`, and the
    remaining argument takes letters, digits, `.`, `+`, `-` and spaces. Still
    refused, though KaTeX renders them: a command or a braced group in an
    argument (`\tmspace+{1mu}{\alpha}`), other characters in the dropped one
    (`\tmspace+{1mu}{,}`), and text left over after the size
    (`\tmspace{+}{1mu x}{}`). A macro parameter or a host macro's argument in
    one is refused too (`\def\x#1{\tmspace+{#1}{}}\x{1mu}`). `\tmspace` is
    also refused inside `\set`, `\Set` and `\Braket`, and at the top of a `CD`
    cell. After a refused argument, recovery passes over the rest of the three,
    as KaTeX takes them whatever they are, so the third is not read as a
    command and no candidate is offered to fill it.
  - In `CD`, at the top of a cell or a label: infix commands, declarations,
    `\mod`, `\pod`, `\pmod` and `\char`; anything but a space or a comment
    between `@` and its arrow character, so `@^`, `@_`, `@'`, `@²` and
    `@\relax`, which all render.
  - `\hline` in `\substack`, `\cr` in text, `&` in a later row of `subarray`,
    and `\begin` or `\middle` inside `\tag`.
  - `\begin` in bold, italic, sans or typewriter context while a `\tag` is
    pending (the tag is set in that font).
  - Glyphs inside `\tag` that the font around it cannot draw, although the tag
    is set in another font: `\textbf{$\tag{\text{ℝ}}$}` and
    `\textbf{\texttt{$\tag{1}$}}` render.
  - An `alignat` or `alignedat` number above 512. KaTeX builds that many
    columns and runs out of memory on a large enough number.
  - In a `\genfrac` delimiter, `!`, `?`, and the corners `┌┐└┘` anywhere
    outside nested braces, although KaTeX ignores a
    delimiter of more than one node (`{a!}`).
  - `\cdots \dotsb \dotsc \dotsm \dotso` unbraced as an argument of
    `\mathchoice`, also where nothing they look for follows.
  - In text, `\dots` followed by anything but a letter, a digit, a space, `$` or
    `}`.
  - In the body of `\operatorname` in bold or italic text, anything but ASCII
    and commands that draw no glyph: `\textbf{$\operatorname{ℝ}$}` and
    `\textit{$\operatorname{\alpha}$}` render.
  - A declaration in `\set`, `\mod`, `\pod` or `\pmod` whose result joins a
    label of `CD`, also where nothing follows that it could take.
- Over-strict in definitions and macros (all render):
  - Redefining a name that KaTeX's parser, environments or own macros use, or
    a name with `@` (`grammar/reserved.rs`). `\arraystretch` is allowed
    with a braced positive number.
  - A use of a macro whose parameters do not each stand at most once, in
    order, in a list (`#1#1`, `#2#1`, `x^#1`, `\sqrt#1`, `\color{#1}`),
    or that has `#{`, or a brace or `\relax` in its parameter text.
  - A macro that reads arguments as a script, operand or unbraced argument,
    inside a delimited argument or a `[...]`; a braced delimited argument;
    more than four calls reading arguments at once; recursion past 24 levels.
  - In an argument of a macro: definitions, `\tag` (reported as
    `NotAllowedAsArgument`, since a183f86; was `MultipleTag`), and anything
    that moves the list the body opened (`&` and `\\` are read when the body
    ends the environment right after the parameter).
  - Passing a parameter on to another macro, which `KaTeX` renders:
    `\def\a#1{\b{#1}}`, a host `\uv` as `\hat{\vect{#1}}`, or a host alias of
    `\vect`. A call cannot take its argument from outside the body segment
    that opens it.
  - A `]` from a body or a `\let` alias that would end an option opened
    outside that body or alias. `KaTeX` looks for it without expanding, so
    this is exact for `\sqrt[\a`; only an option opened by one macro and
    closed by another in the same body also fails in `KaTeX`.
  - `\futurelet` whose second or third token is a macro that could expand to
    the name being bound.
  - A macro with `\verb` in its parameter text.
  - Redefining `\smash`, `\phantom` or `\operatornamewithlimits`.
  - Definitions in a macro body, a `[...]` (also in an environment inside
    it), a `CD`, a style or `\tag`
    argument, a macro argument (`\mod`, `\Bra`, `\substack`) or beside a
    `\tag` in either order.
  - `\edef` of anything that expands, and of `\verb`.
  - `\let` and `\futurelet` of an infix or structural command.
  - Once a character has a meaning: `\begin`, `\\[`, commands with literal
    arguments, KaTeX's own macros and Unicode scripts.
  - After `\futurelet` of a character, a space, a brace or `\\`:
    `x \futurelet y , z` renders.
  - Inside `\set`, `\Set` and `\Braket`: user macros, definitions, `\verb`,
    `\begingroup`; each `|` is charged as if it were the first.
  - `|` as the arrow character of `CD` inside them, also after the one bar that
    `\set` and `\Set` replace.
  - The expansion budget charges some commands their worst case. `\dots` is
    accepted 166 times where `KaTeX` takes 500, `\dots\a ` with a defined
    `\a` 142 against 333, and pairs of `\edef` bodies 197 against 247.

- Over-strict with `\TextOrMath` (all render; M4, a183f86). Section 2 reads it
  as a macro call, so it is refused where a user macro with arguments is:
  - as a script or primitive operand, or as an unbraced argument;
  - inside `[...]`, `\set` or `\Braket`;
  - when the argument it uses adds an infix command or a definition, moves to
    another cell, or holds `\tag` (`NotAllowedAsArgument`);
  - after `\dots` in text;
  - in a nested call that takes its argument from outside the chosen group;
  - with a macro parameter or a partial call passed to it, also from host
    macros;
  - through a `\let` or `\def` alias of it, and in macro bodies that end in it;
  - when a formula redefines it with `\def` or `\renewcommand`
    (`NotAllowedAsArgument` at the name).

- Over-strict inside `\set`, `\Set` and `\Braket` (all render; wave 5):
  - A character macro of `KaTeX`'s without braces as the argument of `\url`,
    `\href` or `\includegraphics`: `\set{\url≠}`, and `\set{\url©}` under
    `Default`.
  - Macros in math inside a walker that is called in text: `\text{\set{$\ne$}}`.
  - In a `CD`, an `@` that `\set` splices into the list, also where it starts a
    whole arrow: `\begin{CD}\set{@>>>}\end{CD}`.

Over-strict refusals of closers and recovery work (wave 4):

- In a delimited macro argument, outside braces: what could not be closed
  without the delimiter (`\left` for `\right`, `\begin` for `\end`, any `[`
  for `]`, `\bgroup`, `\begingroup`, `\(`, a `CD` arrow for a character
  delimiter), and, for a character delimiter, definitions and sizes written
  without braces (`\def\a#1m{#1}\a\kern1em m`), even where the input goes on
  to render.
- An infix command in `\set` where a macro argument is read in the list around
  it: `\def\a#1.{#1}\a\set{x\over y}.`.
- `\bgroup` and `\egroup` in an option inside `\set`, `\Set` or `\Braket`:
  `\Set{\sqrt[\bgroup x\egroup ]2}` renders.
- A macro argument whose braces cannot pair with the groups it opens:
  `\def\a#1x#2{#1#2}\a'{\bgroup}x0}` renders and is refused at that `}`.
- `\message`, `\errmessage`, `\show` and `\newcommand` and its kin between
  `\begin{matrix*}` and what follows, where `[` may still come (also without
  a `[`).
- Inside `\set`, `\Set` and `\Braket`, in an option that starts with `{`: a
  `]` right after any macro (`\Set{\sqrt[{a}\quad]{}}`); and anywhere in
  an option, `\char`, `\angln` and macros that take arguments.
- Also there, a macro argument inside an option keeps the limits of the
  option (`\Set{\sqrt[\pmod{]}]{}}`).
- An `\edef` body within one expansion per open brace of `maxExpand`.
- Near `maxExpand` inside a walker, `closers()` spends what the walker rule
  keeps in reserve, so feeding its suffix back can report `ExpansionLimit`
  although `KaTeX` renders it.

- Over-strict in the mask (`permits` accepts these):
  - A token that leaves a `%` comment open, such as `%` or `a%`, although
    `x%` renders under `Default`.
  - A token that breaks the tokenizer contract of section 7 cannot be in a
    vocabulary.
  - A new name for a definition. At `\newcommand{` the default deny set and a
    vocabulary of the catalog and ASCII leave only whitespace, although
    `permits` takes `\zz`. Only a prefix the user typed gets there, since the
    mask never writes a definition under the default deny set.
- Over-strict after `\ ` and in macro arguments (all render):
  - Whitespace that follows `\ ` as a token of its own (a second newline, or a
    decoder's space token) unless the innermost construct is a list and no
    macro reads arguments: `\frac\ \n\n2`, and `\def\a#1\ \n{}` when
    the newline is fed apart.
  - An argument that leaves a command, a script or a literal open when a later
    parameter follows: `\def\a#1#2{#1#2}\a\sqrt 2`, and `\a\hat x`,
    `\a^2`, `\a{\sqrt}2` with the same `\a`.

**Questions for the owner, answered**

1. Which KaTeX `strict` setting does Lattice render with? `strict: "ignore"`,
   which accepts what `"warn"` accepts ([M5 design](rust-tauri-design.md), F1
   and F3). `Strictness::Default` models it and is the library default.
2. Will Lattice expose user macros? Not in the planned integration: it passes
   no host macros and refuses definitions in the formula
   ([M5 design](rust-tauri-design.md), 7.1). The library supports both.
3. Should `\href`, `\url` and `\includegraphics` count as valid? Yes. The
   catalog marks them as blocked and they are never offered.
4. `\al` ranking `\alpha` above `\begin{aligned}`: done in M4
   ([engine design](rust-engine-design.md); rows in
   `rust/fixtures/complete/ranking.jsonl`).

## Changes found during implementation

Four over-strict cases were fixed after M9, each compared with KaTeX 0.19.1
under both settings (rows in `rust/fixtures/grammar/arguments.jsonl`):

- A character past ASCII can be given a meaning (`\newcommand{é}{x}`,
  `\renewcommand{↤}{x}`). The catalog lists the 987 such characters that KaTeX
  already has a meaning for, so `\newcommand` and `\renewcommand` tell them
  apart. As for ASCII, KaTeX's own macros are refused afterwards.
- `\@char{65}` is accepted and never offered. Only decimal digits in braces
  are read; KaTeX also renders `\@char{65.}` and, under `"warn"`, `\@char65`.
- A `\genfrac` style may hold `' . ? "` besides letters and digits. Other
  punctuation, such as `;`, is still refused although KaTeX renders it.
- `\relax`, `\nonumber`, `\notag`, `\DOTSB`, `\DOTSI` and `\DOTSX` are
  accepted inside the braces of an environment name. Definitions, `\message`
  and user macros with an empty body there are still refused.

Wave 1 (T1, T2, T4) measured these against KaTeX and they override the
sections above:

- **Expansion budget (section 2).** `\set`, `\Set` and `\Braket` expand their
  argument token by token, so a macro inside them costs its `walked_cost`
  (for example `\ne` 42), paid once per enclosing walker, instead of its
  `expansion_cost`. Commands with `walked_cost` above 1000 (`\Bra`, `\tag`,
  `\def`, `\verb`, ...) cannot appear inside a walked argument. Text inside a
  walked argument rejects every command that costs an expansion.
- **`\set` is not delimited.** Only `\Bra \Ket \Set \Braket` put their body
  inside `\left...\right`.
- **Operands.** Integrals are script operands (`x^\int` renders) while `\sum`
  and `\prod` are not; the same split holds for the characters (∫ versus ∑).
- **Combining marks.** 59 math characters (`≠`, `∑`, `⟦`, ...) and `~ © ® ⋮` in
  text take no combining mark; the catalog exposes `takes_math_marks` and
  `takes_text_marks`.
- **`\tag` in `equation`.** `\end{equation}` consumes the pending tag:
  `\begin{equation}a\tag{1}\end{equation}\tag{2}` renders, the same with
  `aligned` gives "Multiple \tag".
- **Unreachable names.** 13 catalog names that user input cannot produce
  (`\\cdleft`, `\\globallet`, ...) were dropped; the catalog had 1,031 commands
  then. It has 1,035 now (counted 2026-12-31).
- **Over-strict lexer case (section 13).** An unterminated `\verb` that KaTeX
  only collects and never executes (`\url{\verb}`, `\def\a{\verb|}x`) is
  rejected, because the whole-verb token takes the closing brace.

Wave 2 (T3, T5) found these:

- **Spaces before delimiters (section 4).** In math, a delimiter or primitive
  slot does not skip spaces: `\big %⏎ (`, `\mathop %⏎ x` and
  `\mathchoice a b c d` fail.
- **Optional arguments lose outer braces.** KaTeX strips the braces of an
  optional argument that starts with `{` and ends with `}`, so
  `\sqrt[{a}{b}]x` fails while `\sqrt[{a}{b} ]x` renders.
- **`\mod`, `\pod`, `\pmod`** splice their argument unbraced (`\mod{x^1}^2`
  fails); `\pod` and `\pmod` leave an atom even when the argument is empty.
- **Missing fonts.** KaTeX throws "Font metrics not found" for text with no
  font: typewriter with bold or italic, sans with bold and italic, in either
  nesting order (`\textbf{\texttt{a}}`), and the AMS letters `ℂ ℍ ℕ ℙ ℚ ℝ ℤ`
  and `¥` in bold or italic text. `\textmd` and `\textup` reset weight and
  shape, `\emph` toggles italic. The machine carries the font in its context
  and refuses glyphs that have no font.
- **Sizes.** A braced size takes the first match of number plus unit, so a
  number ending in `.` starts a new candidate (`\kern{1.2.em}` renders,
  `\kern{1.2.zz1em}` fails).
- **`\htmlData`** needs `key=value` in every comma-separated part, split at
  any brace depth.
- **`\char`** stops below U+10FFFF, and U+D835 and U+1D6A4 never render.
  `\char` is not a script operand.
- **Spacing macros ending in `\relax`** (`\hspace` among them) leave no atom,
  so a following Unicode script has no base.

Wave 3 (T7) found these:

- **Unbraced scanned arguments** of a walker's contents are expanded before
  the parser reads them, so `\Set{\frac x\R}` fails while `\frac x\R`
  renders.
- **`\Set{x\middle|y}`** fails; it is refused.
- **`\tag`** is parsed after the formula, where local definitions have ended.
- **`\\[`, `*` and `[`** are looked for unexpanded, so a redefined `[`
  still opens an option.
- **Host macros** are `Macro { name, expansion, parameters }`; an invalid one
  is an error of `Grammar::new`.

Wave 4 (T8) found these:

- **Section 8 needs fallbacks**, not one canonical token a frame: `]` right
  after some `}` is `{} ]`, a macro argument may need `{}` before its `}`, and
  `\egroup` closes a group without pairing its brace, so the closer is
  `\bgroup}`. A closer never starts with a space, which a control word at the
  end of the source would take.
- **Unterminated `\verb`** is `Terminal::OpenVerb`, which carries the
  delimiter and `drawable`.
- **`matrix*`** expands while it looks for `[`: `\begin{matrix*}\message{a}[`
  fails with "Expected l or c or r".
- **A walker takes the braces off macro arguments** before an option is read,
  so `\Set{\sqrt[\Set{]}]{}}` fails; and a macro may leave `}` last, so
  `\Set{\sqrt[{}\R]{}}` fails while `\sqrt[{}\R]{}` renders.
- **A macro argument** could be left with a group that no `}` of the argument
  closes: `\def\a#1x#2{#1#2}\a'{\bgroup}` was accepted and could not be
  completed. `\dots` in an argument slot kept its pending look-ahead, and a
  later argument could not close what an earlier one had opened.
- **Text fonts** also lack glyphs for math in text: `\textit{\texttt{$\square`
  fails, as does `\textit{$\operatorname{\between}`.
- **`\set` splices its argument** into the list around it, which holds one
  infix command: `x\over\set{a\over b}` and `\set{a\over b}\over c` fail.
- **A partial word** takes the shortest command that fits, a blocked one only
  if nothing else does. Letters of `\begin{al` are read by the name automaton,
  so they are not a partial word.
- **A macro's delimiter** can be the canonical filler. After
  `\def\a#1.{#1x}\a\Big` the `.` ends the argument, so the closer is `(.`; a
  number may need `1` for `0`. What needs the delimiter itself to be closed
  is refused outside braces: `\def\a#1\end{…}\a\begin` has no completion.
- **A declaration that `\set` splices into a `CD` label** takes the arrow
  characters: `\begin{CD}@>\set\sf>>\end{CD}` fails with "Missing a >
  character". Braced or not, and through `\mod`.
- **An infix command that `\set` reads**, braced or not, is the one of the
  list around it: `\set\over\over` and `\set{\set\over}\over` fail.
- **An operator name in bold or italic text** looks up every symbol of its body
  in that font: `\textbf{$\operatorname{a}$}` renders and
  `\textbf{$\operatorname{\between}$}` fails.
- **A `\newcommand` count** has no space inside: `[0 2]` fails with "Invalid
  number of arguments", `[ 2 ]` renders.

Wave 4 (T9) found these:

- **Whitespace after a control word (sections 1 and 7).** `KaTeX`'s lexer folds
  it into the word, so a decoder's space token there is not in the input:
  `\text{\dots =}` fails, but a state that read a `Space` after `\dots` took
  the `=`. `feed` of `Space` now changes nothing after a control word or
  another `Space`.
- **A control space takes one newline only (section 1).** After `\ ` a
  `Space` terminal may be folded or real, and `feed` cannot tell which.
  `\def\a#1\ \n\n{#1}\a x\ y` fails ("expected '\ '"), and so does
  `\mathchoice\ \n\n bcd` ("Expected group"), while `x\ \n\ny` renders.
  It changes nothing in a list outside macro calls and is refused elsewhere.
- **Room for the next argument (section 2).** `\def\a#1#2{#1#2}\a\sqrt2`
  renders, but a streamed use has nowhere to read `#2` once `#1` has left
  `\sqrt` open, so nothing could follow. The end of `#1` is refused unless a
  list is on top.
- **A named family changes blackboard letters only.** `\textbf{\textrm{ℝ}}`
  renders and `\textbf{\textrm{¥}}` fails ("Font metrics not found"), so the
  mask may not treat the two as alike.
- **Open comments (section 7).** A token that leaves a `%` comment open would
  put all later output in the comment, after which the state accepts nothing,
  so the mask never allows one.
- **A shape is not only the command.** Inside a macro call the body follows the
  command, which can read it, and a command with its `{` depends on its
  argument types. So in a call every command is checked alone, and `\cmd{`
  tokens are grouped by the first arguments too.
- **Shape count.** About 150 for single commands and 210 with `\cmd{` tokens,
  not under 150. Characters are grouped as well: tokens of several terminals
  are walked as a trie in which characters that `check` cannot tell apart are
  one.
- **Speed (section 10).** `mask` is about 90 to 150 µs in the median state for
  1,500 to 2,000 tokens, 0.5 to 1 ms at the 99th percentile and up to 3 ms
  where names or characters matter (in a definition or a macro call), above the
  100 µs aim. One `check` takes about 0.4 µs, and the mask needs several
  hundred.

Merging T8 and T9 found these:

- **A token that leaves `\verb` open** is masked out like one that leaves a
  `%` comment open: what follows it would be the verb's body, so it is not a
  whole terminal (section 7). `feed` still accepts `Terminal::OpenVerb` for a
  prefix the user typed.
- **The new font rules of T8 split character and command classes.** Math in
  text without a font of its own, and an operator name in bold or italic
  text, take only ASCII and commands that draw no glyph, so the mask's
  grouping keys probe both contexts. Without them `é` was allowed after
  `\textbf{$\operatorname` and `feed` refused it.

Wave 5 (T10) found these:

- **A character macro as a bare argument or script** was not checked against
  redefined characters: `\def u){}\sqrt⟦` fails with "Use of the macro doesn't
  match its definition", because the body of `⟦` holds `-3.2mu`. The same for
  `x^⟦`, `\mathop⟦` and `\mathchoice{}⟦`. Refused.
- **An `@` that `\set` splices into a `CD` list** starts an arrow:
  `\begin{CD}\set{@}\end{CD}` fails with "Expected node of symbol group type,
  but got node of type kern", and so do `\set @`, `\set{\char64}`,
  `\set{\mod{@}}` and `@>\set{@}>>`. Refused; `\set{{@}}` renders. This also
  refuses `\set{@>>>}` and `\set{A@>>>B}` in a `CD`, which render.
- **A walker takes the braces off a character macro**, so as a URL without its
  own only the first token of the expansion is the URL: under `Error`
  `\set{\url©}`, `\set{\href©x}` and `\set{\includegraphics®}` fail with
  "\textcircled works only in text mode", and `\set{\url{©}}` renders.
  Refused.
- **A walker called in text expands with the definitions of text**, for the math
  inside it too: `\text{\set{$©$}}` and `\hbox{\set{\(\copyright\)}}` fail in
  the same way, while `\text{$©$}` renders. Math inside such a walker takes no
  macro, as text does.
- **The tokens of `\futurelet` are read before the new meaning is recorded**, so
  after a character name neither may be a macro of `KaTeX`'s:
  `{{}}\futurelet-⟦` fails with "Invalid size: 'EOF'" and `\futurelet[]⟦` with
  "Too many expansions".
- **A script that has passed over `\relax` skips no more spaces.** A comment can
  leave one there: `_\relax%⏎ x` fails with "Expected group after '\_'" and
  `_\relax%⏎{x}` renders.
- **One known exception to the prefix property is left.** A cut between a character
  (a brace included) and its combining mark gives the bare character, which may
  have a meaning that nothing can follow: `\let e\)é` (`e` and U+0301)
  renders, `\let e\)e` fails, and no suffix that `closers` writes starts with a
  mark. Long random walks meet this about once in a million steps; the
  committed seeds do not.
- **A shell pipeline hides a producer that dies.** `npm run prefix:check` took
  the exit status of the checker only, so a panic halfway through would have
  passed. Both gates now run through Node scripts (`prefix-check.mjs`,
  `walk-check.mjs`) that check the exit status of both programs.

## Default strictness

What `Strictness::Default` accepts beyond the `Error` model. It accepts a
superset: nothing valid under `Error` is invalid under `Default`. The catalog
carries the facts (`Command::facts_for`, `Environment::max_columns_for`,
`CharacterMacro::for_strictness` and the methods of `Strictness`), and
`rust/fixtures/grammar/default-strictness.jsonl` has the cases.

| Behaviour               | Under `Default`                                                                                                                                        | Where                    |
| ----------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------ | ------------------------ |
| `unknownSymbol`         | Every code point from U+0080 is a character in both modes, except U+2028/9, U+E000–F8FF, U+1D6A4 and surrogates; the new ones take marks, are operands | code point tables        |
| `unicodeTextInMathMode` | `é`, `中` and `®` work in math (`\textregistered`, `\textcopyright`, `\aa`, `\AA`, `®` gain math mode)                                                 | code point tables, facts |
| `mathVsTextUnits`       | `\mkern \mskip` take any unit and work in text; `\kern \hskip \hspace` take `mu`, as do both sizes of `\tmspace`; `\>` works in text                   | `units_of_size`, `modes` |
| `mathVsTextAccents`     | `\" \' \. \= \H \^ \` \c \r \u \v \~ \textcircled` work in math (still never operands)                                                                 | `modes`                  |
| `mathVsSout`            | `\sout` works in math                                                                                                                                  | `modes`                  |
| `commentAtEnd`          | A `Comment { terminated: false }` is accepted and hides the rest, so `{a%}` is still unclosed; closers still need the `\n`                             | grammar                  |
| `textEnv`               | `array` and `darray` rows are unlimited; `subarray`, `split`, `equation` and `alignat` keep their limits                                               | `max_columns_for`        |
| `newLineInDisplayMode`  | No difference in validity: under `Error` KaTeX only ignores the line break                                                                             | none                     |
| `htmlExtension`         | `\htmlClass \htmlData \htmlId \htmlStyle` are valid in both modes (still blocked); `\htmlData` needs `key=value` in every comma-separated part         | `modes`, grammar (raw)   |

Consequences for the grammar:

- `\tmspace{sign}{a}{b}` is the one command whose units depend on the mode per
  argument (`GrammarFacts::units_of_size`): under `Error`, math passes `a` to
  `\mskip` (`mu` only) and drops `b`; text drops `a` and passes `b` to `\kern`
  (no `mu`).
- `\mkern{}` renders under `Default` (section 4 says it fails); `\hspace{}`
  still fails. The closers `{0mu}` and `{0em}` stay valid.
- A Unicode script with no base (`²`, `₁`) renders, as an ordinary character;
  after a base it is still a script, so `x²^2` fails under both settings.
- `%` is not a character: the code point tables exclude it, and the lexer's
  comment token handles it.

## Appendix A: Design review scores

| Criterion (1–10)                            | faithful | decoder | editor |
| ------------------------------------------- | -------- | ------- | ------ |
| a. Agreement with real KaTeX                | 9        | 8       | 6      |
| b. Correctness targets and 100% prefix goal | 8        | 8       | 7      |
| c. `allowed_next()` / `closers()`           | 7        | 9       | 6      |
| d. Implementability and maintainability     | 8        | 8       | 8      |
| e. Performance plan                         | 8        | 8       | 8      |
| **Total**                                   | **40**   | **41**  | **35** |

The decoder design is the base: one transition function, a no-dead-state invariant, an expansion budget, mask equivalence and a random walk. Faithful's KaTeX modelling is grafted onto it.

I ran several hundred probes on KaTeX 0.17.0 (scripts in `C:\Users\ADMIN\AppData\Local\Temp\claude\s\543357034880\scratchpad\m2-design\judge\`). No repository file was changed. Most claims held, including the catalog delimiter bug (`\darr \Darr \uarr \Uarr \dArr \uArr \lang \rang` are missing).

### Wrong claims in the candidate designs

| Design                           | Claim                                                             | What KaTeX does                                         |
| -------------------------------- | ----------------------------------------------------------------- | ------------------------------------------------------- |
| faithful                         | `\verb*` delimiter excludes letters and `*`                       | `\verb*ab a` and `\verb**a*` render                     |
| faithful                         | Primitive slots take only `{` or `\begingroup` groups             | `x^\bgroup a\egroup` renders                            |
| decoder                          | `\tag` flag clears at row end in `equation`                       | Two tags across `\\` give "Multiple \tag"               |
| decoder                          | `\cr` is legal whenever an environment is open                    | Fails in `equation`, including `{a\cr b}`               |
| decoder (declared approximation) | Nested braces rejected in sizes; `\includegraphics` keys need `=` | `\kern{{1em}}` and `\includegraphics[width]{a}` render  |
| editor                           | `array` column limit counts only `l c r`                          | `{c\|c}` accepts `a&b&c`                                |
| editor                           | `{}` size is allowed only for `\genfrac` and `\above`             | `\kern{}` and `\rule{}{}` render                        |
| editor                           | `tagged` resets in `equation` and `split`                         | Both give "Multiple \tag"                               |
| editor                           | `\bgroup` is a group only in list position                        | `x^\bgroup a\egroup` and `\sqrt\bgroup a\egroup` render |
| editor                           | Unbraced size then a scanned argument is always fatal             | `\raisebox1em xy` renders (lookahead quirk)             |
| faithful, editor                 | Catalog macros need no expansion accounting                       | 300 `\ne` or 200 `\iff` give "Too many expansions"      |

### Cases all three candidates missed

1. **Function arguments are lexed before they are parsed** (`scanArgument`, then `parseExpression`). `%` in `\url` or `\href` is literal only when no enclosing function argument exists. `{\url{a%b}}` renders, but `\frac{\url{a%b}}{}` and `\mathrm{\href{a%b}{x}}` fail.
2. **Dead ends inside `[...]`.** The first `]` at brace depth 0 ends the option, so these can never be completed: `\sqrt[\sqrt[`, `\sqrt[a\\[`, `\sqrt[\left]`, `\sqrt[\big]`, `\sqrt[\begin{matrix*}[`. Their closers would loop or panic.
3. **The mate closer can be invalid.** `\sqrt[\left[` closed with `\right]` fails; it needs `\right.`.
4. **`\egroup` cannot close a braced function argument.** `\frac{a\egroup{}` fails, while `{x\egroup` renders.
