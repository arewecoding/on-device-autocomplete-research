//! The data of the grammar state (design sections 3, 6, 7 and 9).

use std::hash::{Hash, Hasher};
use std::sync::Arc;

use crate::MathMode;
use crate::token::{CmdId, Span};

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
    /// Used only by a literal on top of the stack.
    pub(super) literal_text: SmallText,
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
            literal_text: SmallText::new(),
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
            && self.literal_text == other.literal_text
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
        self.literal_text.hash(state);
        self.leftright_depth.hash(state);
        self.expansions.hash(state);
        self.flags.hash(state);
        self.defs.hash(state);
        self.saved_defs.hash(state);
    }
}

/// The text a literal has read.
pub(super) type SmallText = String;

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
}

/// Facts inherited from the enclosing frames.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(super) struct Ctx(pub(super) u8);

impl Ctx {
    /// Inside a scanned argument or option. Never clears.
    pub(super) const SCANNED: u8 = 1;
    /// Inside `[...]`. Clears inside a group.
    pub(super) const IN_BRACKET: u8 = 1 << 1;
    /// `\cr` is defined.
    pub(super) const HAS_CR: u8 = 1 << 2;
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
    Bracket,
    SemiSimple,
    LeftRight { open: DelimId },
    Cell(Cell),
    Dollar,
    Paren,
    CdLabel { arrow: u8, second: bool },
}

/// A delimiter, identified in T5.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct DelimId(pub(super) u16);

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
    pub(super) as_operand: bool,
}

/// A `^` or `_` that waits for its operand.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum ScriptKind {
    Sup,
    Sub,
}

/// An argument that is not parsed as math. T3 adds the state of each
/// automaton.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Literal {
    Color,
    Size,
    Number,
    EnvName,
    Preamble,
    Verbatim,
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

/// What `check` decided to do. T5 adds the variants.
#[derive(Clone, Copy, Debug)]
pub(super) enum Action {}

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
