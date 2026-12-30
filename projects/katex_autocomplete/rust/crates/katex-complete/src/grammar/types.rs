//! The data of the grammar state (design sections 3, 6, 7 and 9).

use std::fmt;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use super::literal::color::Color;
use super::literal::envname::EnvName;
use super::literal::number::CharNumber;
use super::literal::preamble::Preamble;
use super::literal::size::Size;
use super::literal::tmspace::Tmspace;
use super::literal::verbatim::{HtmlData, IncludeOptions, Verbatim};
use super::macros::DefRef;
use crate::MathMode;
use crate::token::{CmdId, Span};
/// Which of `KaTeX`'s `strict` settings the grammar follows. The default is
/// `strict: "warn"`; the other setting is `strict: "error"`.
pub use katex_catalog::Strictness;

/// Whether the formula may define macros.
///
/// [`Refuse`](Self::Refuse) is for a host that does not let its formulas
/// define macros. Wherever the grammar would read `\def`, `\gdef`, `\edef`,
/// `\xdef`, `\let`, `\futurelet`, `\global`, `\long`, `\newcommand`,
/// `\renewcommand` or `\providecommand` as a command, also out of a host
/// macro, it refuses it with [`ErrorKind::DefinitionRefused`]. A name that is
/// not read as a command, as in a comment, in `\verb` or after `\show`, is
/// not refused. The host's own macros stay.
///
/// A refused definition is not read, so [`check`](crate::check) goes on in
/// what would have been its name, parameters and body, and reports there, for
/// example, each use of the name as [`ErrorKind::UnknownCommand`]. A host that
/// shows one error for one cause shows the first diagnostic.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "camelCase")
)]
#[non_exhaustive]
pub enum Definitions {
    /// As `KaTeX` does.
    #[default]
    Allow,
    /// Refuse the commands that define.
    Refuse,
}

/// What [`Grammar::with_options`] is compiled from, beside the math mode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct GrammarOptions<'a> {
    /// The default is `KaTeX`'s `strict: "warn"`.
    pub strictness: Strictness,
    /// The default is [`Definitions::Allow`].
    pub definitions: Definitions,
    /// The host's macros.
    pub macros: &'a [Macro],
}

impl<'a> GrammarOptions<'a> {
    /// Sets how strict the grammar is.
    #[must_use]
    pub fn with_strictness(mut self, strictness: Strictness) -> Self {
        self.strictness = strictness;
        self
    }

    /// Sets whether a formula may define macros.
    #[must_use]
    pub fn with_definitions(mut self, definitions: Definitions) -> Self {
        self.definitions = definitions;
        self
    }

    /// Sets the host's macros.
    #[must_use]
    pub fn with_macros(mut self, macros: &'a [Macro]) -> Self {
        self.macros = macros;
        self
    }
}

/// A macro that the host defines, such as `\RR` as `\mathbb{R}`, with the
/// meaning `KaTeX`'s `macros` option gives the same name and text.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "camelCase", from = "MacroData")
)]
#[non_exhaustive]
pub struct Macro {
    /// One control sequence, including the backslash.
    pub name: String,
    /// The replacement text, with `#1` to `#9` for the arguments and `##` for
    /// `#`. Its braces must pair up.
    pub expansion: String,
    /// How many arguments it takes: the highest `n` for which `#1` to `#n` all
    /// stand in the text, as `KaTeX` counts them. Deserializing counts them if
    /// the field is left out.
    pub parameters: u8,
}

/// What a [`Macro`] is deserialized from.
#[cfg(feature = "serde")]
#[derive(serde::Deserialize)]
struct MacroData {
    name: String,
    expansion: String,
    parameters: Option<u8>,
}

#[cfg(feature = "serde")]
impl From<MacroData> for Macro {
    fn from(data: MacroData) -> Self {
        let mut read = Self::new(data.name, data.expansion);
        if let Some(parameters) = data.parameters {
            read.parameters = parameters;
        }
        read
    }
}

impl Macro {
    /// Sets how many arguments it takes, in place of what [`new`](Self::new)
    /// counted. Compiling the grammar checks it against the text.
    #[must_use]
    pub fn with_parameters(mut self, parameters: u8) -> Self {
        self.parameters = parameters;
        self
    }

    /// A macro that takes the arguments its text names: `#1` to `#n`, counted
    /// as `KaTeX` counts them. `##` is a `#` and names none.
    ///
    /// Nothing is checked here; compiling the grammar does that.
    ///
    /// ```
    /// use katex_complete::Macro;
    ///
    /// assert_eq!(Macro::new(r"\RR", r"\mathbb{R}").parameters, 0);
    /// assert_eq!(Macro::new(r"\pair", "(#1, #2)").parameters, 2);
    /// ```
    #[must_use]
    pub fn new(name: impl Into<String>, expansion: impl Into<String>) -> Self {
        let expansion = expansion.into();
        let text = expansion.replace("##", "");
        let mut parameters = 0;
        // Ten is one too many, which compiling reports.
        while parameters < 10 && text.contains(&format!("#{}", parameters + 1)) {
            parameters += 1;
        }
        Self {
            name: name.into(),
            expansion,
            parameters,
        }
    }
}

/// Why a host macro cannot be compiled. Each variant carries the name.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum MacroError {
    /// The name is not one control sequence, or stands twice.
    Name(String),
    /// `KaTeX` uses the name itself, in its parser, its environments or its
    /// own macros (such as `\smash`, `\phantom` and
    /// `\operatornamewithlimits`), or the name has an `@`, so it cannot be
    /// given a new meaning.
    Reserved(String),
    /// The text has a token that cannot be read, unpaired braces or a `#` that
    /// names no argument.
    Body(String),
    /// [`Macro::parameters`] is not what the text says.
    Parameters(String),
}

impl fmt::Display for MacroError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (name, reason) = match self {
            Self::Name(name) => (name, "is not one control sequence, or is defined twice"),
            Self::Reserved(name) => (name, "is a name that KaTeX uses itself"),
            Self::Body(name) => (name, "has a replacement text that cannot be read"),
            Self::Parameters(name) => (name, "has the wrong number of parameters"),
        };
        write!(f, "macro `{name}` {reason}")
    }
}

impl std::error::Error for MacroError {}

/// What the grammar is fixed to for a whole input.
#[derive(Debug)]
pub struct Grammar {
    pub(super) mode: MathMode,
    pub(super) strictness: Strictness,
    pub(super) definitions: Definitions,
    /// The host's macros.
    pub(super) macros: Vec<Binding>,
    /// The macros of `KaTeX`'s that are read as calls, one for each mode.
    pub(super) builtins: [Binding; 2],
}

/// Whether tokens are read as math or as text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "camelCase")
)]
pub enum Mode {
    /// Math mode.
    #[default]
    Math,
    /// Text mode.
    Text,
}

/// A `\\verb` that the input left without its end.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum OpenVerb {
    /// Not even the delimiter is there.
    Bare,
    Delimiter(char),
}

/// The state after some input. Equal states allow the same continuations.
#[derive(Clone, Debug)]
pub struct GrammarState {
    /// `stack[0]` is the root.
    pub(super) stack: Vec<Frame>,
    pub(super) leftright_depth: u16,
    pub(super) expansions: u16,
    pub(super) flags: StateFlags,
    /// The delimiter of a `\verb` that is not closed yet, if there is one.
    pub(super) open_verb: Option<OpenVerb>,
    /// Definitions made in the formula; almost always `None`.
    pub(super) defs: Option<Arc<Vec<Binding>>>,
    /// The definition that is being read.
    pub(super) pending: Option<Arc<Pending>>,
    /// The calls of macros whose arguments are being read, outermost first.
    pub(super) splices: [Splice; MAX_SPLICES],
    pub(super) splice_len: u8,
    /// Not part of equality or hashing.
    pub(super) grammar: Arc<Grammar>,
}

impl GrammarState {
    pub(super) fn new(grammar: Arc<Grammar>) -> Self {
        let mut stack = Vec::with_capacity(16);
        stack.push(Frame::Expr(Expr {
            end: End::Eof,
            mode: Mode::Math,
            atom: AtomFlags::default(),
            infix_seen: false,
            ctx: Ctx::default(),
        }));
        Self {
            stack,
            leftright_depth: 0,
            expansions: 0,
            flags: StateFlags::default(),
            open_verb: None,
            defs: None,
            pending: None,
            splices: [Splice::default(); MAX_SPLICES],
            splice_len: 0,
            grammar,
        }
    }
}

impl PartialEq for GrammarState {
    fn eq(&self, other: &Self) -> bool {
        self.stack == other.stack
            && self.leftright_depth == other.leftright_depth
            && self.expansions == other.expansions
            && self.flags == other.flags
            && self.open_verb == other.open_verb
            && self.defs == other.defs
            && self.pending == other.pending
            && self.splices() == other.splices()
    }
}

impl Eq for GrammarState {}

impl Hash for GrammarState {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.stack.hash(state);
        self.leftright_depth.hash(state);
        self.expansions.hash(state);
        self.flags.hash(state);
        self.open_verb.hash(state);
        self.defs.hash(state);
        self.pending.hash(state);
        self.splices().hash(state);
    }
}

impl GrammarState {
    pub(super) fn splices(&self) -> &[Splice] {
        self.splices
            .get(..usize::from(self.splice_len))
            .unwrap_or_default()
    }
}

/// One token of a stored body.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) enum Tok {
    Command(CmdId),
    Name(Box<str>),
    Char(char, Box<str>),
    BeginGroup,
    EndGroup,
    Sup,
    Sub,
    Amp,
    Hash,
    Space,
    ControlSpace,
    /// With [`Terminal::Verb::drawable`](crate::Terminal::Verb).
    Verb(bool),
    /// `#n` in a body.
    Param(u8),
}

/// What a definition gives a name.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) struct Definition {
    /// The tokens a use reads before the first argument.
    pub(super) prefix: Vec<Tok>,
    /// For each parameter, the token that ends its argument, if it has one.
    pub(super) delimiters: Vec<Option<Tok>>,
    pub(super) body: Vec<Tok>,
    pub(super) params: u8,
    /// Whether a use can be read; otherwise it is refused.
    pub(super) usable: bool,
}

/// What a name stands for.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) enum Meaning {
    Macro(Arc<Definition>),
    /// A token that `\let` copied; `is_macro` if it is one of `KaTeX`'s macros.
    Alias {
        target: Tok,
        is_macro: bool,
    },
    /// Something whose use the grammar does not read.
    Unusable,
}

/// The name of a definition.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) enum Key {
    Name(Box<str>),
    Char(char),
}

/// A name, its meaning and the stack index of the list it is local to.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) struct Binding {
    pub(super) key: Key,
    pub(super) meaning: Meaning,
    pub(super) depth: u16,
}

/// The parts of the definition that is being read.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) struct Pending {
    pub(super) key: Key,
    pub(super) prefix: Vec<Tok>,
    pub(super) delimiters: Vec<Option<Tok>>,
    pub(super) body: Vec<Tok>,
    /// The first token after the name of `\futurelet`.
    pub(super) first: Option<Tok>,
    pub(super) unusable: bool,
}

impl Pending {
    pub(super) fn new(key: Key) -> Self {
        Self {
            key,
            prefix: Vec::new(),
            delimiters: Vec::new(),
            body: Vec::new(),
            first: None,
            unusable: false,
        }
    }
}

/// What `apply` does to the definition that is being read, with the terminal.
#[derive(Clone, Copy, Debug, Default)]
pub(super) enum Record {
    #[default]
    Nothing,
    Name,
    Delimiter,
    Parameter,
    Unusable,
    Body,
    First,
    /// The body is complete; `token` if the terminal is all of it.
    Define {
        scope: u16,
        global: bool,
        params: u8,
        token: bool,
    },
    /// The terminal is what `\let` or `\futurelet` copies.
    Let {
        scope: u16,
        global: bool,
    },
}

/// The most calls that can read arguments at once.
pub(super) const MAX_SPLICES: usize = 4;

/// Where a call of a macro is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(super) enum Phase {
    /// Reading the delimiters before the first argument.
    #[default]
    Prefix,
    /// Before an argument.
    Start,
    /// Inside the braces of an argument.
    Braced,
    /// Inside an argument that a delimiter ends.
    Delimited,
}

/// A macro whose name has been read and which still reads input.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct Splice {
    pub(super) definition: DefRef,
    pub(super) phase: Phase,
    /// The argument being read, from zero.
    pub(super) param: u8,
    /// How many tokens of the prefix have been read.
    pub(super) matched: u16,
    /// Braces open inside the argument.
    pub(super) braces: u16,
    /// A delimiter ends this argument.
    pub(super) delimited: bool,
    /// The depth of the stack where the argument began, zero if it is not
    /// read, and that list, which the argument must leave in place.
    pub(super) floor: u16,
    pub(super) end: End,
    pub(super) infix: bool,
    /// The depth of the stack where the call began: an option opened above it
    /// is the body's own.
    pub(super) base: u16,
    /// What the rest of the body costs, already counted.
    pub(super) reserve: u16,
    /// The body ends the environment right after this argument, so the
    /// argument may go on to other cells of it.
    pub(super) cells: bool,
}

impl Default for Splice {
    fn default() -> Self {
        Self {
            definition: DefRef::default(),
            phase: Phase::default(),
            param: 0,
            matched: 0,
            braces: 0,
            delimited: false,
            floor: 0,
            end: End::Eof,
            infix: false,
            base: 0,
            reserve: 0,
            cells: false,
        }
    }
}

/// Flags of the whole state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(super) struct StateFlags(pub(super) u16);

impl StateFlags {
    pub(super) const TAG_SET: u16 = 1;
    /// The formula has a `\tag`, ever. It is parsed after the rest, without
    /// the definitions that were local, so there are none beside it.
    pub(super) const TAGGED: u16 = 1 << 5;
    pub(super) const OPEN_COMMENT: u16 = 1 << 1;
    /// The last terminal was `\\`, so an adjacent `[` opens its size.
    pub(super) const AFTER_CR: u16 = 1 << 2;
    /// The last terminal was `}`.
    pub(super) const AFTER_CLOSE_BRACE: u16 = 1 << 3;
    /// The last terminal was `\dots` in text, which looks at what follows.
    pub(super) const AFTER_DOTS: u16 = 1 << 4;
    /// A clone on which closers are being tried: what a walker keeps in
    /// reserve for them may be spent.
    pub(super) const COMPLETING: u16 = 1 << 6;
    /// The lexer would fold whitespace into the last terminal.
    pub(super) const AFTER_BLANK: u16 = 1 << 7;
    /// The last terminal was `\ `, which may or may not have taken a newline.
    pub(super) const AFTER_CONTROL_SPACE: u16 = 1 << 8;
    /// A script has passed over `\relax` and still waits for its operand,
    /// which no space may come before.
    pub(super) const SCRIPT_RELAXED: u16 = 1 << 9;

    pub(super) fn has(self, flag: u16) -> bool {
        self.0 & flag != 0
    }
}

/// Flags of the last atom of an expression.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(super) struct AtomFlags(pub(super) u8);

impl AtomFlags {
    pub(super) const OP: u8 = 1;
    pub(super) const SUP: u8 = 1 << 1;
    pub(super) const SUB: u8 = 1 << 2;
    pub(super) const PRIME: u8 = 1 << 3;
    pub(super) const INFIX_JUST: u8 = 1 << 4;
    /// There is an atom that scripts attach to.
    pub(super) const ATOM: u8 = 1 << 5;
    /// A part of a `CD` arrow, which a script would hide from `KaTeX`.
    pub(super) const SEALED: u8 = 1 << 6;
    /// Set on what an argument or an operand hands on when its flags are those
    /// of the last atom around the command: a script in the argument took the
    /// token after it, or the rest of a macro follows the atom an operand took.
    pub(super) const TAIL: u8 = 1 << 7;

    pub(super) fn has(self, flag: u8) -> bool {
        self.0 & flag != 0
    }
}

/// Facts inherited from the enclosing frames.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(super) struct Ctx(pub(super) u32);

impl Ctx {
    /// Inside a scanned argument or option. Never clears.
    pub(super) const SCANNED: u32 = 1;
    /// Inside `[...]`. Clears inside a group.
    pub(super) const IN_BRACKET: u32 = 1 << 1;
    /// `\cr` is defined.
    pub(super) const HAS_CR: u32 = 1 << 2;
    /// An argument that is spliced into the outer expression (`\pod`), so an
    /// infix command in it could be a second one there.
    pub(super) const NO_INFIX: u32 = 1 << 3;
    /// The math style of `\genfrac` or the option of `\smash`: letters and
    /// digits only.
    pub(super) const STYLE: u32 = 1 << 4;
    /// The text weight is bold.
    pub(super) const BOLD: u32 = 1 << 5;
    /// The text shape is italic.
    pub(super) const ITALIC: u32 = 1 << 6;
    /// The text family is sans serif.
    pub(super) const SANS: u32 = 1 << 7;
    /// The text family is typewriter.
    pub(super) const MONO: u32 = 1 << 8;
    /// The text family was set to roman.
    pub(super) const ROMAN: u32 = 1 << 9;
    /// Inside the argument of `\tag`, which `KaTeX` reads again later.
    pub(super) const IN_TAG: u32 = 1 << 10;
    /// A delimiter argument of `\genfrac`, outside any braces nested in it.
    pub(super) const DELIMITER: u32 = 1 << 11;
    /// Inside the argument of `\set`, `\Set` or `\Braket`.
    pub(super) const WALKED: u32 = 1 << 12;
    /// The argument of `\set`, which is spliced into the expression around it,
    /// so an infix command in it could be a second one there.
    pub(super) const NO_OVER: u32 = 1 << 13;
    /// The body of an operator name in bold or italic text: ASCII and commands
    /// that draw no glyph.
    pub(super) const PLAIN: u32 = 1 << 14;
    /// Inside the argument of `\Set` or `\Braket`, where a bar is a
    /// `\middle` delimiter.
    pub(super) const MIDDLE_BAR: u32 = 1 << 15;
    /// The body of an operator name, outside any group or argument in it: its
    /// symbols are looked up as text ones.
    pub(super) const OPERATOR: u32 = 1 << 16;
    /// The bits of the family; none is set until a command names one.
    pub(super) const FAMILY: u32 = Self::ROMAN | Self::SANS | Self::MONO;

    pub(super) fn has(self, flag: u32) -> bool {
        self.0 & flag != 0
    }

    pub(super) fn with(self, flag: u32) -> Self {
        Self(self.0 | flag)
    }

    pub(super) fn without(self, flag: u32) -> Self {
        Self(self.0 & !flag)
    }

    pub(super) fn toggled(self, flag: u32) -> Self {
        Self(self.0 ^ flag)
    }

    /// Bold or italic, where the AMS font does not exist.
    pub(super) fn heavy(self) -> bool {
        self.has(Self::BOLD | Self::ITALIC)
    }

    /// Whether `KaTeX` has no font for this family, weight and shape: there is
    /// no bold or italic typewriter and no bold italic sans serif.
    pub(super) fn lacks_font(self) -> bool {
        self.has(Self::MONO) && self.heavy()
            || self.has(Self::SANS) && self.has(Self::BOLD) && self.has(Self::ITALIC)
    }
}

/// One level of the stack.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Frame {
    Expr(Expr),
    Call(Call),
    Script(ScriptKind),
    Literal(Literal),
    Def(Def),
}

/// A list of atoms and what ends it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct Expr {
    pub(super) end: End,
    pub(super) mode: Mode,
    pub(super) atom: AtomFlags,
    pub(super) infix_seen: bool,
    pub(super) ctx: Ctx,
}

/// What ends an [`Expr`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum End {
    Eof,
    Group { bgroup: bool },
    Argument,
    Bracket(Brace),
    SemiSimple,
    LeftRight { open: Delim },
    Cell(Cell),
    Dollar,
    Paren,
    CdLabel { arrow: u8, second: bool },
}

/// How an optional `[...]` began. `KaTeX` strips the outer braces of an option
/// whose first token is `{` and whose last is `}`, even if they do not match,
/// so `[{a}{b}]` fails.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Brace {
    /// Nothing read.
    Fresh,
    /// It does not start with `{`.
    Plain,
    /// Inside the group that it started with.
    First,
    /// That group has just closed.
    Closed,
    /// Something follows that group.
    More,
}

/// A delimiter, as closers need it to find its mate.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Delim {
    Char(char),
    Command(CmdId),
}

/// An environment, as an index into the catalog's environments.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct EnvId(pub(super) u16);

/// The current cell of an environment.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct Cell {
    pub(super) env: EnvId,
    pub(super) col: u16,
    /// The most cells of a row; zero for no limit.
    pub(super) max_cols: u16,
    pub(super) row: u16,
    pub(super) row_start: bool,
    pub(super) relax_seen: bool,
}

/// A command that is called.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum CmdRef {
    Catalog(CmdId),
    /// A host macro or one defined in the formula.
    User(u16),
}

/// A command that still takes arguments.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct Call {
    pub(super) callee: CmdRef,
    pub(super) next_arg: u8,
    pub(super) star_pending: bool,
    /// An optional argument was left out.
    pub(super) skipped: bool,
    /// A size of `\rule` had no braces, so the later ones take none.
    pub(super) unbraced: bool,
    /// The group a `\big` command reads its delimiter in.
    pub(super) group: Option<DelimiterGroup>,
}

/// A group around the delimiter of a `\big` command: `KaTeX` takes the one
/// item of it, as in `\big{(}`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct DelimiterGroup {
    pub(super) opener: GroupOpener,
    /// The delimiter has been read, so the group may close.
    pub(super) read: bool,
}

/// What opened a [`DelimiterGroup`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum GroupOpener {
    Brace,
    BGroup,
    BeginGroup,
}

/// A `^` or `_` that waits for its operand.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum ScriptKind {
    Sup,
    Sub,
}

/// An argument that is not parsed as math, with the state of its automaton.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Literal {
    Color(Color),
    Size(Size),
    /// The three arguments of `\tmspace`.
    Tmspace(Tmspace),
    Number(CharNumber),
    Verbatim(Verbatim),
    HtmlData(HtmlData),
    Include(IncludeOptions),
    /// The name after `\begin`.
    Begin(EnvName),
    /// The argument of an environment.
    Preamble {
        env: EnvId,
        preamble: Preamble,
    },
    /// The name after `\end`.
    End(EnvName),
}

/// Which command a definition frame reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum DefKind {
    /// `\global` or `\long`, before the command.
    Prefix,
    Def,
    Edef,
    Let,
    Futurelet,
    New,
    Renew,
    Provide,
    Message,
    Show,
}

/// How far a definition has been read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum DefStage {
    /// The command after a prefix.
    Command,
    Name,
    Parameters,
    /// The number after `#`.
    Parameter,
    Body,
    NewName,
    BracedName,
    NameEnd,
    /// `[` or the body of `\newcommand`.
    Count,
    Digit,
    DigitEnd,
    NewBody,
    BracedBody,
    LetTarget,
    LetValue,
    LetSpace,
    /// The two tokens of `\futurelet`.
    First,
    Second,
    /// The argument of `\message`, and inside its braces.
    Argument,
    Swallow,
    /// The token of `\show`.
    Token,
}

/// A definition that is being read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct Def {
    pub(super) kind: DefKind,
    pub(super) stage: DefStage,
    pub(super) global: bool,
    /// Nothing is defined: the name of `\providecommand` exists.
    pub(super) skip: bool,
    pub(super) params: u8,
    /// Braces open in the body.
    pub(super) braces: u16,
    /// `\arraystretch`, whose body must be a positive number; `params` then
    /// holds what has been read of it.
    pub(super) stretch: bool,
    /// The stack index of the list the definition is local to.
    pub(super) scope: u16,
}

/// The most frames one terminal can add, through all it splices.
pub(super) const MAX_PUSH: usize = 16;

/// What `check` decided to do: keep the lowest `keep` frames, put
/// `added[..len]` on them and take over the counters. `apply` only writes it.
#[derive(Clone, Copy, Debug)]
pub(super) struct Action {
    pub(super) keep: usize,
    pub(super) added: [Frame; MAX_PUSH],
    pub(super) len: usize,
    pub(super) leftright_depth: u16,
    pub(super) expansions: u16,
    pub(super) flags: StateFlags,
    pub(super) open_verb: Option<OpenVerb>,
    pub(super) splices: [Splice; MAX_SPLICES],
    pub(super) splice_len: u8,
    /// Definitions local to a list at this stack index or above have ended.
    pub(super) scope_end: u16,
    pub(super) record: Record,
}

/// Why `check` refused a terminal.
pub(super) type Reject = ErrorKind;

/// A problem found while reading the input.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "camelCase")
)]
#[non_exhaustive]
pub struct Diagnostic {
    /// The token at fault.
    pub span: Span,
    /// What is wrong with it.
    pub kind: ErrorKind,
    /// Where the unfinished construct begins: the `{`, the command and so on.
    /// Set only for what is still open at the end of the input, by
    /// [`check`](crate::check).
    pub opener: Option<Span>,
}

/// Why a terminal cannot follow.
///
/// Each variant names a formula whose first diagnostic it is, in inline math
/// with `KaTeX`'s default settings unless the line says otherwise. They are all
/// checked here:
///
/// ```
/// use katex_complete::grammar::Definitions;
/// use katex_complete::{CheckOptions, ErrorKind, MathMode, Strictness, check};
///
/// let first = |source: &str, options: &CheckOptions<'_>| {
///     check(source, options).map(|result| result.diagnostics.first().map(|d| d.kind))
/// };
///
/// let plain = CheckOptions::default();
/// for (source, kind) in [
///     (r"\fooo", ErrorKind::UnknownCommand),
///     (r"\text{\frac12}", ErrorKind::WrongMode),
///     (r"\tag{1}", ErrorKind::DisplayOnly),
///     (r"x^\sum", ErrorKind::NotAllowedAsArgument),
///     (r"\frac{1}", ErrorKind::MissingArgument),
///     ("a}", ErrorKind::UnmatchedCloser),
///     ("x^1^2", ErrorKind::DoubleSuperscript),
///     ("x_1_2", ErrorKind::DoubleSubscript),
///     (r"x\limits", ErrorKind::LimitsWithoutOperator),
///     (r"a \over b \over c", ErrorKind::DoubleInfix),
///     (r"\left x", ErrorKind::InvalidDelimiter),
///     (r"\middle|", ErrorKind::MiddleWithoutLeft),
///     (r"\begin{foo}", ErrorKind::UnknownEnvironment),
///     (r"\begin{matrix} a \end{pmatrix}", ErrorKind::EnvironmentMismatch),
///     ("a & b", ErrorKind::AmpersandOutsideAlignment),
///     (r"x \hline", ErrorKind::MisplacedHline),
///     (r"\kern{1foo}", ErrorKind::InvalidSize),
///     (r"\color{12}{x}", ErrorKind::InvalidColor),
///     (r"\char'9", ErrorKind::InvalidNumber),
///     ("x\\", ErrorKind::InvalidCharacter),
///     (r"\verb|a", ErrorKind::UnterminatedVerb),
///     (r"\def\x{\x} \x", ErrorKind::ExpansionLimit),
///     (r"\newcommand\frac{x}", ErrorKind::AlreadyDefined),
///     (r"\renewcommand\zz{x}", ErrorKind::NotDefined),
///     (r"\sqrt[\left(]{x}", ErrorKind::UnreachableClose),
///     (&"{".repeat(300), ErrorKind::TooDeep),
///     ("{x", ErrorKind::Unclosed),
/// ] {
///     assert_eq!(first(source, &plain)?, Some(kind), "{source}");
/// }
///
/// let strict = plain.with_strictness(Strictness::Error);
/// for (source, kind) in [
///     (r"\htmlId{a}{x}", ErrorKind::BlockedByStrict),
///     ("a % b", ErrorKind::UnterminatedComment),
/// ] {
///     assert_eq!(first(source, &strict)?, Some(kind), "{source}");
/// }
///
/// let display = plain.with_mode(MathMode::Display);
/// for (source, kind) in [
///     (r"\begin{split} a & b & c \end{split}", ErrorKind::TooManyColumns),
///     (r"\tag{1} \tag{2}", ErrorKind::MultipleTag),
/// ] {
///     assert_eq!(first(source, &display)?, Some(kind), "{source}");
/// }
///
/// let refusing = plain.with_definitions(Definitions::Refuse);
/// let refused = first(r"\def\a{x}", &refusing)?;
/// assert_eq!(refused, Some(ErrorKind::DefinitionRefused));
/// # Ok::<(), katex_complete::MacroError>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "camelCase")
)]
pub enum ErrorKind {
    /// A command that does not exist: `\fooo`.
    UnknownCommand,
    /// A command of math in text, or the reverse: `\text{\frac12}`.
    WrongMode,
    /// Allowed in display math only: `\tag{1}` inline.
    DisplayOnly,
    /// Refused under `strict: "error"`: `\htmlId{a}{x}`.
    BlockedByStrict,
    /// Cannot stand where an argument is read: `x^\sum`.
    /// Also a command or character that this library does not follow once a
    /// character has been given a meaning, wherever it stands.
    NotAllowedAsArgument,
    /// An argument is not there: `\frac{1}`.
    MissingArgument,
    /// A closer with nothing to close: `a}`.
    UnmatchedCloser,
    /// Two superscripts on one atom: `x^1^2`.
    DoubleSuperscript,
    /// Two subscripts on one atom: `x_1_2`.
    DoubleSubscript,
    /// `\limits` that follows no operator: `x\limits`.
    LimitsWithoutOperator,
    /// Two infix commands in one group: `a \over b \over c`.
    DoubleInfix,
    /// Not a delimiter, where one belongs: `\left x`.
    InvalidDelimiter,
    /// `\middle` outside `\left`: `\middle|`.
    MiddleWithoutLeft,
    /// No such environment: `\begin{foo}`.
    UnknownEnvironment,
    /// The names differ: `\begin{matrix} a \end{pmatrix}`.
    EnvironmentMismatch,
    /// `&` outside an environment with columns: `a & b`.
    AmpersandOutsideAlignment,
    /// More cells than the environment takes:
    /// `\begin{split} a & b & c \end{split}` in display math.
    TooManyColumns,
    /// `\hline` anywhere but at the start of a row: `x \hline`.
    MisplacedHline,
    /// A second `\tag`: `\tag{1} \tag{2}` in display math.
    MultipleTag,
    /// Not a size with a unit: `\kern{1foo}`.
    InvalidSize,
    /// Not a colour: `\color{12}{x}`.
    InvalidColor,
    /// Not a number: `\char'9`, whose digits are octal.
    InvalidNumber,
    /// A character or token that cannot stand here: a `\` that ends
    /// the input.
    InvalidCharacter,
    /// A `\verb` without its closing delimiter: `\verb|a`.
    UnterminatedVerb,
    /// A `%` comment that no newline ends: `a % b` under
    /// `strict: "error"`.
    UnterminatedComment,
    /// Too many macro expansions: `\def\x{\x} \x`.
    ExpansionLimit,
    /// `\newcommand` of a name that exists: `\newcommand\frac{x}`.
    AlreadyDefined,
    /// `\renewcommand` of a name that does not: `\renewcommand\zz{x}`.
    NotDefined,
    /// What this opens could not be closed: `\sqrt[\left(]{x}`, where
    /// the first `]` would end the option.
    UnreachableClose,
    /// Nesting past the limit of this library: 300 `{` in a row.
    TooDeep,
    /// Still open at the end of the input: `{x`.
    Unclosed,
    /// A command that defines, under [`Definitions::Refuse`]:
    /// `\def\a{x}`.
    DefinitionRefused,
}

/// A class of token, for [`Allowed`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum TokenClass {
    /// `{`, `\bgroup` or `\begingroup`.
    OpenBrace,
    /// `}`, `\egroup` or `\endgroup`.
    CloseBrace,
    /// The `[` of an optional argument.
    OpenOption,
    /// The `]` of an optional argument.
    CloseOption,
    /// A character or a command without arguments.
    Symbol,
    /// A command that takes arguments or defines, or a macro's name.
    Function,
    /// The operand of `^`, `_` or a command that takes one token or group.
    Operand,
    /// The start of an argument: a `{` or a single token.
    BareArgument,
    /// The delimiter after `\left` and its kind.
    Delimiter,
    /// `^`.
    Sup,
    /// `_`.
    Sub,
    /// `'` in math.
    Prime,
    /// A Unicode superscript or subscript, such as `²`.
    UnicodeScript,
    /// `\limits` or `\nolimits`.
    Limits,
    /// An infix command such as `\over`.
    Infix,
    /// A command that changes the rest of its group, such as
    /// `\displaystyle`.
    Declaration,
    /// `&`.
    Ampersand,
    /// `\\`, `\cr` or `\newline`.
    RowSeparator,
    /// `\hline` or `\hdashline`.
    Hline,
    /// `\tag`.
    Tag,
    /// `\begin`.
    Begin,
    /// `\end`.
    End,
    /// `\right`.
    Right,
    /// `\middle`.
    Middle,
    /// `$` or `\(`, which opens math inside text.
    MathOpen,
    /// `$` or `\)`, which closes it.
    MathClose,
    /// A character of an environment's name.
    EnvNameChar,
    /// A character of a colour.
    ColorChar,
    /// A character of a size.
    SizeChar,
    /// A digit of a number.
    Digit,
    /// Text that is read as it is, such as a URL or a column
    /// specification.
    Verbatim,
    /// The name that a definition gives a meaning.
    DefName,
    /// Whitespace.
    Space,
    /// The input may end here.
    EndOfInput,
}

/// A set of [`TokenClass`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct ClassSet(u64);

impl ClassSet {
    /// Adds a class.
    pub fn insert(&mut self, class: TokenClass) {
        self.0 |= 1 << class as u32;
    }

    /// Whether the class is in the set.
    #[must_use]
    pub fn contains(self, class: TokenClass) -> bool {
        self.0 & (1 << class as u32) != 0
    }

    /// Whether the set has no class.
    #[must_use]
    pub fn is_empty(self) -> bool {
        self.0 == 0
    }
}

/// What may follow. Informative; `permits` is exact.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Allowed {
    /// The classes of token.
    pub classes: ClassSet,
    /// The mode they are read in.
    pub mode: Mode,
}

/// One part of a [`Closers`] suffix, such as `\right)`.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "camelCase")
)]
#[non_exhaustive]
pub struct CloserPiece {
    /// The text of this part.
    pub text: String,
}

/// Text that completes an input. The default is empty and incomplete.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "camelCase")
)]
#[non_exhaustive]
pub struct Closers {
    /// The text to append.
    pub suffix: String,
    /// Whether the input with the suffix is complete.
    pub complete: bool,
    /// A partial word that the suffix replaces.
    pub replace_partial: Option<Span>,
    /// The suffix in its parts.
    pub steps: Vec<CloserPiece>,
}

/// An unfinished construct around the cursor.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "camelCase")
)]
pub struct OpenConstruct {
    /// The command or environment name, if the construct has one.
    pub command: Option<String>,
    /// The index of the argument being read.
    pub argument: Option<u8>,
    /// The row of an environment, from zero.
    pub row: Option<u32>,
    /// The column of an environment, from zero.
    pub column: Option<u16>,
}

#[cfg(test)]
mod macro_tests {
    use super::{Grammar, Macro, MacroError};
    use crate::{MathMode, Strictness};

    #[test]
    fn new_counts_parameters() {
        for (expansion, parameters) in [
            ("x", 0),
            ("#1", 1),
            ("#2 #1", 2),
            ("##1", 0),
            ("###1", 1),
            // A gap ends the count.
            ("#1 #3", 1),
            ("#2", 0),
            ("#1#2#3#4#5#6#7#8#9", 9),
            ("#1#2#3#4#5#6#7#8#9#10", 10),
        ] {
            let found = Macro::new(r"\a", expansion).parameters;
            assert_eq!(found, parameters, "{expansion}");
        }
    }

    #[test]
    fn new_agrees_with_the_compiler() {
        for expansion in ["x", "#1+#2", "##", r"\def\b##1{##1}"] {
            let macros = [Macro::new(r"\a", expansion)];
            let compiled = Grammar::new(MathMode::Inline, Strictness::Default, &macros);
            assert!(
                !matches!(compiled, Err(MacroError::Parameters(_))),
                "{expansion}"
            );
        }
    }

    #[test]
    fn errors_name_the_macro() {
        let name = || r"\a".to_owned();
        for error in [
            MacroError::Name(name()),
            MacroError::Reserved(name()),
            MacroError::Body(name()),
            MacroError::Parameters(name()),
        ] {
            let error: Box<dyn std::error::Error + Send + Sync> = Box::new(error);
            assert!(error.to_string().starts_with(r"macro `\a` "), "{error}");
            assert!(error.source().is_none());
        }
    }
}
