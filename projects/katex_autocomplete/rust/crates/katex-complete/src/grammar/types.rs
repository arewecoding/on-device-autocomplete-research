//! The data of the grammar state (design sections 3, 6, 7 and 9).

use std::hash::{Hash, Hasher};
use std::sync::Arc;

use super::literal::color::Color;
use super::literal::number::CharNumber;
use super::literal::size::Size;
use super::literal::verbatim::{HtmlData, IncludeOptions, Verbatim};
use crate::MathMode;
use crate::token::{CmdId, Span};
/// Which of `KaTeX`'s `strict` settings the grammar follows. The default is
/// `strict: "warn"`; the other setting is `strict: "error"`.
pub use katex_catalog::Strictness;

/// A macro that the host defines, such as `\RR` as `\mathbb{R}`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Macro {
    /// The name, including the backslash.
    pub name: String,
    /// The replacement text.
    pub expansion: String,
}

/// Why a host macro cannot be compiled. Stub until T7: nothing returns it yet.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum MacroError {
    /// The macro with this name is not valid.
    Invalid(String),
}

/// What the grammar is fixed to for a whole input.
#[derive(Debug)]
pub struct Grammar {
    pub(super) mode: MathMode,
    pub(super) strictness: Strictness,
    pub(super) macros: Vec<Macro>,
}

/// Whether tokens are read as math or as text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Mode {
    /// Math mode.
    #[default]
    Math,
    /// Text mode.
    Text,
}

/// The state after some input. Equal states allow the same continuations.
#[derive(Clone, Debug)]
pub struct GrammarState {
    /// `stack[0]` is the root.
    pub(super) stack: Vec<Frame>,
    pub(super) leftright_depth: u16,
    pub(super) expansions: u16,
    pub(super) flags: StateFlags,
    /// Definitions made in the formula; almost always `None`.
    pub(super) defs: Option<Arc<Defs>>,
    pub(super) saved_defs: Vec<(u16, Option<Arc<Defs>>)>,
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
            defs: None,
            saved_defs: Vec::new(),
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
            && self.defs == other.defs
            && self.saved_defs == other.saved_defs
    }
}

impl Eq for GrammarState {}

impl Hash for GrammarState {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.stack.hash(state);
        self.leftright_depth.hash(state);
        self.expansions.hash(state);
        self.flags.hash(state);
        self.defs.hash(state);
        self.saved_defs.hash(state);
    }
}

/// A definition made in the formula, as a persistent list. T7 adds the body
/// and the argument modes.
#[derive(Debug, PartialEq, Eq, Hash)]
pub(super) struct Defs {
    pub(super) name: String,
    pub(super) previous: Option<Arc<Defs>>,
}

/// Flags of the whole state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(super) struct StateFlags(pub(super) u8);

impl StateFlags {
    pub(super) const TAG_SET: u8 = 1;
    pub(super) const OPEN_COMMENT: u8 = 1 << 1;
    /// The last terminal was `\\`, so an adjacent `[` opens its size.
    pub(super) const AFTER_CR: u8 = 1 << 2;
    /// The last terminal was `}`.
    pub(super) const AFTER_CLOSE_BRACE: u8 = 1 << 3;

    pub(super) fn has(self, flag: u8) -> bool {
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

    pub(super) fn has(self, flag: u8) -> bool {
        self.0 & flag != 0
    }
}

/// Facts inherited from the enclosing frames.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(super) struct Ctx(pub(super) u16);

impl Ctx {
    /// Inside a scanned argument or option. Never clears.
    pub(super) const SCANNED: u16 = 1;
    /// Inside `[...]`. Clears inside a group.
    pub(super) const IN_BRACKET: u16 = 1 << 1;
    /// `\cr` is defined.
    pub(super) const HAS_CR: u16 = 1 << 2;
    /// An argument that is spliced into the outer expression (`\pod`), so an
    /// infix command in it could be a second one there.
    pub(super) const NO_INFIX: u16 = 1 << 3;
    /// The math style of `\genfrac` or the option of `\smash`: letters and
    /// digits only.
    pub(super) const STYLE: u16 = 1 << 4;
    /// The text weight is bold.
    pub(super) const BOLD: u16 = 1 << 5;
    /// The text shape is italic.
    pub(super) const ITALIC: u16 = 1 << 6;
    /// The text family is sans serif.
    pub(super) const SANS: u16 = 1 << 7;
    /// The text family is typewriter.
    pub(super) const MONO: u16 = 1 << 8;
    /// The text family was set to roman.
    pub(super) const ROMAN: u16 = 1 << 9;
    /// The bits of the family; none is set until a command names one.
    pub(super) const FAMILY: u16 = Self::ROMAN | Self::SANS | Self::MONO;

    pub(super) fn has(self, flag: u16) -> bool {
        self.0 & flag != 0
    }

    pub(super) fn with(self, flag: u16) -> Self {
        Self(self.0 | flag)
    }

    pub(super) fn without(self, flag: u16) -> Self {
        Self(self.0 & !flag)
    }

    pub(super) fn toggled(self, flag: u16) -> Self {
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
    Def(DefStage),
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
    pub(super) max_cols: u16,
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
}

/// A `^` or `_` that waits for its operand.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum ScriptKind {
    Sup,
    Sub,
}

/// An argument that is not parsed as math, with the state of its automaton.
/// T6 adds the environment name and the preamble.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Literal {
    Color(Color),
    Size(Size),
    Number(CharNumber),
    Verbatim(Verbatim),
    HtmlData(HtmlData),
    Include(IncludeOptions),
}

/// How far a definition has been read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum DefStage {
    Name,
    ParameterText,
    Body,
    ArgumentCount,
    LetName,
    LetTarget,
    FutureletName,
    FutureletFirst,
    FutureletSecond,
}

/// The most frames one terminal can push.
pub(super) const MAX_PUSH: usize = 4;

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
}

/// Why `check` refused a terminal.
pub(super) type Reject = ErrorKind;

/// A problem found while reading the input.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Diagnostic {
    /// The token at fault.
    pub span: Span,
    /// What is wrong with it.
    pub kind: ErrorKind,
}

/// Why a terminal cannot follow.
#[allow(missing_docs)] // The names say it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ErrorKind {
    UnknownCommand,
    WrongMode,
    DisplayOnly,
    BlockedByStrict,
    NotAllowedAsArgument,
    MissingArgument,
    UnmatchedCloser,
    DoubleSuperscript,
    DoubleSubscript,
    LimitsWithoutOperator,
    DoubleInfix,
    InvalidDelimiter,
    MiddleWithoutLeft,
    UnknownEnvironment,
    EnvironmentMismatch,
    AmpersandOutsideAlignment,
    TooManyColumns,
    MisplacedHline,
    MultipleTag,
    InvalidSize,
    InvalidColor,
    InvalidNumber,
    InvalidCharacter,
    UnterminatedVerb,
    UnterminatedComment,
    ExpansionLimit,
    AlreadyDefined,
    NotDefined,
    UnreachableClose,
    TooDeep,
}

/// A class of token, for [`Allowed`].
#[allow(missing_docs)] // The names say it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum TokenClass {
    OpenBrace,
    CloseBrace,
    OpenOption,
    CloseOption,
    Symbol,
    Function,
    Operand,
    BareArgument,
    Delimiter,
    Sup,
    Sub,
    Prime,
    UnicodeScript,
    Limits,
    Infix,
    Declaration,
    Ampersand,
    RowSeparator,
    Hline,
    Tag,
    Begin,
    End,
    Right,
    Middle,
    MathOpen,
    MathClose,
    EnvNameChar,
    ColorChar,
    SizeChar,
    Digit,
    Verbatim,
    DefName,
    Space,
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
pub struct Allowed {
    /// The classes of token.
    pub classes: ClassSet,
    /// The mode they are read in.
    pub mode: Mode,
}

/// One part of a [`Closers`] suffix, such as `\right)`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CloserPiece {
    /// The text of this part.
    pub text: String,
}

/// Text that completes an input. The default is empty and incomplete.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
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
