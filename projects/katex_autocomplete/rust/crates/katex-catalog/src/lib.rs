//! Tables of the commands, symbols, macros and environments that a pinned
//! KaTeX version accepts.
//!
//! The tables are generated from KaTeX's own source: argument types, modes,
//! environments, delimiters, literal characters and the macros named by a
//! character (such as `~`), joined with completion data. Every table is
//! sorted by name, so lookups are binary searches and all commands sharing a
//! prefix form one slice. Regenerate them with `npm run grammar:rust`.
//!
//! The facts a grammar needs that KaTeX's tables do not state, such as which
//! commands can be an unbraced superscript, are probed against KaTeX itself
//! with `trust: false`: see [`GrammarFacts`], the column, tag and `\cr` fields
//! of [`Environment`], and the code point lookups such as [`is_math_char`].
//!
//! Plain fields and free functions describe `strict: "error"`. What KaTeX's
//! default setting additionally accepts is asked for with a [`Strictness`]:
//! [`Command::facts_for`], [`Environment::max_columns_for`],
//! [`CharacterMacro::for_strictness`] and the methods of [`Strictness`].
//!
//! ```
//! let frac = katex_catalog::command("\\frac").expect("KaTeX has \\frac");
//! assert_eq!(frac.required_args().len(), 2);
//! assert!(frac.facts.operand.math);
//! ```

#[rustfmt::skip]
mod generated;

/// The KaTeX version the catalog is generated from. Every grammar decision in
/// the engine is checked against this version.
pub const KATEX_VERSION: &str = "0.19.1";

/// Which of KaTeX's `strict` settings input is checked against.
///
/// The setting only gates a few behaviours that LaTeX lacks. Under
/// [`Default`](Self::Default), and unlike [`Error`](Self::Error):
///
/// - most Unicode characters KaTeX has no symbol for render, in math and in
///   text (not all: U+1D6A4 and the private use area stay rejected);
/// - text accents (`\'`, `\textcircled`, ...), `\sout` and `\textregistered`
///   work in math;
/// - `\mkern` and `\mskip` take any unit and work in text, `\kern`,
///   `\hskip` and `\hspace` take `mu`, and both sizes of `\tmspace` take any
///   unit;
/// - `array` and `darray` rows may have more cells than the preamble;
/// - `\htmlClass`, `\htmlData`, `\htmlId` and `\htmlStyle` render (with
///   `trust: false` as a red command name; `\htmlData` still needs
///   `key=value`);
/// - a `%` comment may end the input. No table states this: it is a rule of
///   the grammar.
///
/// KaTeX's `newLineInDisplayMode` only changes the layout of `\\`, never
/// whether input is accepted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "camelCase")
)]
pub enum Strictness {
    /// KaTeX's default, `strict: "warn"`.
    #[default]
    Default,
    /// `strict: "error"`.
    Error,
}

impl Strictness {
    fn pick<T>(self, default: T, error: T) -> T {
        match self {
            Self::Default => default,
            Self::Error => error,
        }
    }

    /// [`is_math_char`] under this setting.
    #[must_use]
    pub fn is_math_char(self, c: char) -> bool {
        in_ranges(
            self.pick(
                generated::DEFAULT_MATH_CODE_POINTS,
                generated::MATH_CODE_POINTS,
            ),
            c,
        )
    }

    /// [`is_text_char`] under this setting.
    #[must_use]
    pub fn is_text_char(self, c: char) -> bool {
        in_ranges(
            self.pick(
                generated::DEFAULT_TEXT_CODE_POINTS,
                generated::TEXT_CODE_POINTS,
            ),
            c,
        )
    }

    /// [`is_math_mark`] under this setting.
    #[must_use]
    pub fn is_math_mark(self, mark: char) -> bool {
        in_ranges(
            self.pick(generated::DEFAULT_MATH_MARKS, generated::MATH_MARKS),
            mark,
        )
    }

    /// [`is_text_mark`] under this setting.
    #[must_use]
    pub fn is_text_mark(self, mark: char) -> bool {
        in_ranges(
            self.pick(generated::DEFAULT_TEXT_MARKS, generated::TEXT_MARKS),
            mark,
        )
    }

    /// [`takes_math_marks`] under this setting.
    #[must_use]
    pub fn takes_math_marks(self, c: char) -> bool {
        let unmarkable = self.pick(
            generated::DEFAULT_MATH_UNMARKABLE,
            generated::MATH_UNMARKABLE,
        );
        self.is_math_char(c) && !in_ranges(unmarkable, c)
    }

    /// [`takes_text_marks`] under this setting.
    #[must_use]
    pub fn takes_text_marks(self, c: char) -> bool {
        let unmarkable = self.pick(
            generated::DEFAULT_TEXT_UNMARKABLE,
            generated::TEXT_UNMARKABLE,
        );
        self.is_text_char(c) && !in_ranges(unmarkable, c)
    }

    /// [`is_math_operand_char`] under this setting.
    #[must_use]
    pub fn is_math_operand_char(self, c: char) -> bool {
        let non_operands = self.pick(
            generated::DEFAULT_MATH_NON_OPERANDS,
            generated::MATH_NON_OPERANDS,
        );
        self.is_math_char(c) && !in_ranges(non_operands, c)
    }

    /// [`is_text_operand_char`] under this setting.
    #[must_use]
    pub fn is_text_operand_char(self, c: char) -> bool {
        let non_operands = self.pick(
            generated::DEFAULT_TEXT_NON_OPERANDS,
            generated::TEXT_NON_OPERANDS,
        );
        self.is_text_char(c) && !in_ranges(non_operands, c)
    }

    /// [`is_math_character`] under this setting.
    #[must_use]
    pub fn is_math_character(self, s: &str) -> bool {
        is_math_character(s)
            || self == Self::Default && contains(generated::DEFAULT_MATH_CHARACTERS, s)
    }

    /// [`is_text_character`] under this setting.
    #[must_use]
    pub fn is_text_character(self, s: &str) -> bool {
        is_text_character(s)
            || self == Self::Default && contains(generated::DEFAULT_TEXT_CHARACTERS, s)
    }
}

/// The units a command that takes one size allows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SizeUnits {
    /// Every unit KaTeX knows.
    Any,
    /// `mu` only (`\mkern` under `strict: "error"`).
    MuOnly,
    /// Every unit but `mu` (`\kern` under `strict: "error"`).
    NoMu,
}

/// The units one size argument allows, by the mode the command is used in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModeUnits {
    /// In math mode.
    pub math: SizeUnits,
    /// In text mode.
    pub text: SizeUnits,
}

/// How KaTeX parses one argument. The names are KaTeX's own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArgType {
    /// Parsed in math mode.
    Math,
    /// Parsed in text mode.
    Text,
    /// Parsed in the surrounding mode.
    Original,
    /// A single token, as TeX primitives take it.
    Primitive,
    /// A color name or hex code.
    Color,
    /// A dimension such as `1em`.
    Size,
    /// A URL.
    Url,
    /// Uninterpreted text.
    Raw,
    /// The contents of a horizontal box.
    Hbox,
}

/// The modes something is accepted in. Both flags can be false.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Modes {
    /// Accepted in math mode.
    pub math: bool,
    /// Accepted in text mode.
    pub text: bool,
}

/// A command that takes the rest of the enclosing expression as its body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Declaration {
    /// A size such as `\large`. It also allows a second infix command:
    /// `a\over\large b\over c` renders.
    Sizing,
    /// A math style such as `\displaystyle`.
    Style,
    /// `\color`.
    Color,
    /// An old font command such as `\bf`.
    Font,
}

impl Declaration {
    /// Whether an infix command may follow even if one came before.
    #[must_use]
    pub fn resets_infix(self) -> bool {
        matches!(self, Self::Sizing)
    }
}

/// How the braced argument of a command is structured.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BodyKind {
    /// An ordinary group, or no argument.
    Plain,
    /// Rows separated by `\\`, without columns (`\substack`).
    Rows,
    /// The inside of `\left ... \right`, so `\middle` is allowed (`\Set`).
    Delimited,
}

/// How many cells a row of an environment can have.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MaxColumns {
    /// No limit.
    Unlimited,
    /// One per entry of the preamble, `|` and `:` included; an empty preamble
    /// sets no limit.
    Preamble,
    /// Twice the number in the argument; a blank or zero argument sets no
    /// limit.
    TwiceArgument,
    /// A fixed number.
    Fixed(u8),
}

/// Probed behaviour of a command under one [`Strictness`] and `trust: false`.
///
/// Where the behaviour depends on context, the fact is the conservative one:
/// permissions hold in every probed context and costs are the highest seen.
// Independent probe results; no combination of them forms a state.
#[allow(clippy::struct_excessive_bools)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GrammarFacts {
    /// Modes in which some use of the command renders. It differs from
    /// [`Command::modes`] where the strict setting rejects a mode, or where
    /// KaTeX's default lets one through that its tables do not allow.
    pub modes: Modes,
    /// Where the command, with its arguments, can stand unbraced as a script
    /// (`math`) or as the operand of a text accent (`text`).
    pub operand: Modes,
    /// Its expansion starts with one atom that a script or a primitive takes in
    /// math, and the rest follows in the list (`x^\colon`). Not set where
    /// [`operand`](Self::operand) holds the whole command in math.
    pub operand_head: bool,
    /// A token follows its argument, which a `^` or `_` at the end of the
    /// argument takes as its operand (`\pmod{_}`).
    pub argument_script: bool,
    /// `\limits` and `\nolimits` may follow it.
    pub limits: bool,
    /// Set if the command takes the rest of the enclosing expression.
    pub declaration: Option<Declaration>,
    /// The structure of its argument.
    pub body: BodyKind,
    /// One `*` may follow the name.
    pub star: bool,
    /// The units of its size, for the commands that take exactly one;
    /// [`SizeUnits::Any`] for all others. Ask
    /// [`units_of_size`](Self::units_of_size), which covers both.
    pub size_units: SizeUnits,
    /// The units of each size argument, for the commands that take several and
    /// restrict some (`\tmspace` under [`Strictness::Error`]). Empty otherwise.
    /// A mode that discards an argument has [`SizeUnits::Any`] for it, though
    /// KaTeX then accepts any text there.
    pub size_arg_units: &'static [ModeUnits],
    /// How much of KaTeX's `maxExpand` (1000) one use costs when each argument
    /// is a single character. Zero for commands that are not macros.
    pub expansion_cost: u16,
    /// Extra cost of each further token in an argument. Non-zero for the
    /// commands that walk their argument: `\set`, `\Set` and `\Braket` expand
    /// it themselves and pay for every token of the result.
    pub arg_token_cost: u8,
    /// Extra cost of each `|` in an argument, as `\Set` rewrites them.
    pub arg_bar_cost: u8,
    /// How often the cost of a macro inside an argument is paid; at least 1.
    /// Not used by the commands that walk their argument, see
    /// [`walked_cost`](Self::walked_cost).
    pub arg_copies: u8,
    /// What one use adds inside an argument that is walked
    /// ([`arg_token_cost`](Self::arg_token_cost) is non-zero), in place of the
    /// `arg_token_cost` of its token and of its `expansion_cost`. It is paid
    /// once for each walking command around the use. Zero if the command counts
    /// as a plain token; above 1000 if it cannot be used there at all.
    ///
    /// Measured in math only. Text inside a walked argument is expanded with the
    /// math-mode definitions (`\Set{\text{\,}}` is rejected), so a grammar should
    /// reject every command with an [`expansion_cost`](Self::expansion_cost) or
    /// a walked cost there.
    pub walked_cost: u16,
}

impl GrammarFacts {
    /// Whether any use renders under the setting these facts are for.
    #[must_use]
    pub fn renderable(&self) -> bool {
        self.modes.math || self.modes.text
    }

    /// The units of the command's size argument number `index`, counting only
    /// size arguments, from 0.
    #[must_use]
    pub fn units_of_size(&self, index: usize) -> ModeUnits {
        let uniform = ModeUnits {
            math: self.size_units,
            text: self.size_units,
        };
        self.size_arg_units.get(index).copied().unwrap_or(uniform)
    }
}

/// Where KaTeX defines a command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// The function table.
    Function,
    /// The symbol table.
    Symbol,
    /// The macro table.
    Macro,
    /// Handled directly by KaTeX's parser.
    Parser,
}

/// Ranking tier of a completion.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tier {
    /// Curated, everyday entries.
    Core,
    /// Everything else that can be offered.
    Extended,
}

/// Where an environment renders.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Placement {
    /// In inline and display math.
    Inline,
    /// In display math only.
    DisplayOnly,
    /// In neither under the strict policy.
    Unrenderable,
}

/// What to offer when completing a command or environment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Completion {
    /// Ranking tier.
    pub tier: Tier,
    /// Text to insert when snippets are not supported.
    pub insert_text: &'static str,
    /// Snippet with `${n}` tab stops, if the entry has slots.
    pub snippet: Option<&'static str>,
}

/// The definition of a macro.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MacroBody {
    /// The replacement text, with `#n` standing for argument `n`.
    Expansion(&'static str),
    /// KaTeX computes the replacement with code.
    Computed,
}

/// A control sequence that user input can contain.
// Each flag is an independent fact copied from KaTeX; no combination of them
// forms a state that an enum could name.
#[allow(clippy::struct_excessive_bools)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Command {
    /// The name, including the leading backslash.
    pub name: &'static str,
    /// Where KaTeX defines it.
    pub source: Source,
    /// KaTeX's parse node type, for functions.
    pub katex_type: Option<&'static str>,
    /// All argument types, the optional ones first. For macros, `Math` and
    /// `Text` are probed, as in `\rlap`, whose argument is text.
    pub args: &'static [ArgType],
    /// How many of the leading entries of `args` are optional.
    pub optional_args: u8,
    /// Modes KaTeX's tables accept it in; [`GrammarFacts::modes`] is what the
    /// strict policy lets through.
    pub modes: Modes,
    /// Renders in display math only.
    pub display_only: bool,
    /// Splits the surrounding group, like `\over`.
    pub infix: bool,
    /// Is a TeX primitive.
    pub primitive: bool,
    /// Can be used as an argument without braces.
    pub allowed_in_argument: bool,
    /// KaTeX's symbol group in math mode, if it has a glyph there.
    pub math_symbol_group: Option<&'static str>,
    /// KaTeX's symbol group in text mode, if it has a glyph there.
    pub text_symbol_group: Option<&'static str>,
    /// The definition, for macros.
    pub macro_body: Option<MacroBody>,
    /// The command that must accompany this one, like `\egroup`.
    pub pairs_with: Option<&'static str>,
    /// Note on a command that is parsed specially, such as a macro definition
    /// or a command that KaTeX's parser handles itself.
    pub parser_note: Option<&'static str>,
    /// Catalog category.
    pub category: &'static str,
    /// Why the command must not be offered, if it is blocked.
    pub blocked: Option<&'static str>,
    /// Completion data, if the command can be offered.
    pub completion: Option<Completion>,
    /// Probed behaviour under [`Strictness::Error`].
    pub facts: GrammarFacts,
    /// Probed behaviour under [`Strictness::Default`], where it differs; see
    /// [`facts_for`](Self::facts_for).
    pub default_facts: Option<GrammarFacts>,
}

impl Command {
    /// The probed behaviour under `strictness`.
    #[must_use]
    pub fn facts_for(&self, strictness: Strictness) -> GrammarFacts {
        match strictness {
            Strictness::Default => self.default_facts.unwrap_or(self.facts),
            Strictness::Error => self.facts,
        }
    }

    /// The types of the arguments that must be given.
    #[must_use]
    pub fn required_args(&self) -> &'static [ArgType] {
        &self.args[usize::from(self.optional_args)..]
    }

    /// The types of the optional arguments, which precede the required ones.
    #[must_use]
    pub fn optional_arg_types(&self) -> &'static [ArgType] {
        &self.args[..usize::from(self.optional_args)]
    }
}

/// An environment usable with `\begin` and `\end`.
// Independent facts copied from KaTeX and its behaviour.
#[allow(clippy::struct_excessive_bools)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Environment {
    /// The name as written between the braces.
    pub name: &'static str,
    /// All argument types, the optional ones first.
    pub args: &'static [ArgType],
    /// How many of the leading entries of `args` are optional.
    pub optional_args: u8,
    /// Modes it is accepted in.
    pub modes: Modes,
    /// Where it renders.
    pub placement: Placement,
    /// Accepts `&`.
    pub columns: bool,
    /// Accepts `\\`.
    pub rows: bool,
    /// The most cells a row can have under [`Strictness::Error`].
    pub max_columns: MaxColumns,
    /// The limit under [`Strictness::Default`], where it differs.
    pub default_max_columns: Option<MaxColumns>,
    /// Each row may carry its own `\tag`. Elsewhere a second tag is an error
    /// even after `\\`.
    pub collects_tags: bool,
    /// `\cr` ends a row.
    pub has_cr: bool,
    /// Catalog category.
    pub category: &'static str,
    /// Completion data, if the environment can be offered.
    pub completion: Option<Completion>,
}

impl Environment {
    /// The most cells a row can have under `strictness`.
    #[must_use]
    pub fn max_columns_for(&self, strictness: Strictness) -> MaxColumns {
        match strictness {
            Strictness::Default => self.default_max_columns.unwrap_or(self.max_columns),
            Strictness::Error => self.max_columns,
        }
    }
}

/// A macro named by a literal character rather than a control sequence, such as
/// `~` or `≠`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CharacterMacro {
    /// The character that invokes the macro.
    pub name: &'static str,
    /// Modes it is accepted in. Neither, if the strict policy rejects it.
    pub modes: Modes,
    /// The definition.
    pub body: MacroBody,
    /// Where it can stand unbraced as a script or accent operand.
    pub operand: Modes,
    /// `\limits` and `\nolimits` may follow it.
    pub limits: bool,
    /// How much of `maxExpand` one use costs.
    pub expansion_cost: u16,
    /// What one use adds inside a walked argument, as
    /// [`GrammarFacts::walked_cost`].
    pub walked_cost: u16,
    /// The entry that holds under [`Strictness::Default`], where it differs;
    /// see [`for_strictness`](Self::for_strictness).
    pub default_variant: Option<&'static CharacterMacro>,
}

impl CharacterMacro {
    /// The entry as it holds under `strictness`.
    #[must_use]
    pub fn for_strictness(&self, strictness: Strictness) -> Self {
        match (strictness, self.default_variant) {
            (Strictness::Default, Some(variant)) => *variant,
            _ => *self,
        }
    }
}

/// All commands, sorted by name.
#[must_use]
pub fn commands() -> &'static [Command] {
    generated::COMMANDS
}

/// All environments, sorted by name.
#[must_use]
pub fn environments() -> &'static [Environment] {
    generated::ENVIRONMENTS
}

/// All macros named by a literal character, sorted by name.
#[must_use]
pub fn character_macros() -> &'static [CharacterMacro] {
    generated::CHARACTER_MACROS
}

/// Looks up a macro named by a literal character.
#[must_use]
pub fn character_macro(name: &str) -> Option<&'static CharacterMacro> {
    let table = character_macros();
    let index = table.binary_search_by(|entry| entry.name.cmp(name)).ok()?;
    Some(&table[index])
}

/// Looks up a command by its full name, including the backslash.
#[must_use]
pub fn command(name: &str) -> Option<&'static Command> {
    let table = commands();
    let index = table.binary_search_by(|entry| entry.name.cmp(name)).ok()?;
    Some(&table[index])
}

/// Looks up an environment by name.
#[must_use]
pub fn environment(name: &str) -> Option<&'static Environment> {
    let table = environments();
    let index = table.binary_search_by(|entry| entry.name.cmp(name)).ok()?;
    Some(&table[index])
}

/// The commands whose names start with `prefix`, sorted by name.
#[must_use]
pub fn commands_with_prefix(prefix: &str) -> &'static [Command] {
    let table = commands();
    let start = table.partition_point(|entry| entry.name < prefix);
    let tail = &table[start..];
    &tail[..tail.partition_point(|entry| entry.name.starts_with(prefix))]
}

/// Every token that [`is_delimiter`] accepts, sorted.
#[must_use]
pub fn delimiters() -> &'static [&'static str] {
    generated::DELIMITERS
}

/// Whether `token` can follow `\left`, `\right`, `\middle` or `\big`.
#[must_use]
pub fn is_delimiter(token: &str) -> bool {
    contains(generated::DELIMITERS, token)
}

/// Whether `s` is a literal (non-command) symbol in math mode.
#[must_use]
pub fn is_math_character(s: &str) -> bool {
    contains(generated::MATH_CHARACTERS, s)
}

/// Whether `s` is a literal (non-command) symbol in text mode. Ligatures such
/// as `--` are single entries.
#[must_use]
pub fn is_text_character(s: &str) -> bool {
    contains(generated::TEXT_CHARACTERS, s)
}

/// Whether `s` is a literal character that KaTeX treats as a function, such as
/// a Unicode big operator.
#[must_use]
pub fn is_function_character(s: &str) -> bool {
    contains(generated::FUNCTION_CHARACTERS, s)
}

/// Whether KaTeX renders the character `c` alone in math mode under the strict
/// policy. Whitespace and `\` are never included.
#[must_use]
pub fn is_math_char(c: char) -> bool {
    in_ranges(generated::MATH_CODE_POINTS, c)
}

/// Whether KaTeX renders the character `c` alone in text mode under the strict
/// policy. Whitespace and `\` are never included.
#[must_use]
pub fn is_text_char(c: char) -> bool {
    in_ranges(generated::TEXT_CODE_POINTS, c)
}

/// Whether `mark` is a combining accent accepted after a character in math,
/// for the characters that pass [`takes_math_marks`].
#[must_use]
pub fn is_math_mark(mark: char) -> bool {
    in_ranges(generated::MATH_MARKS, mark)
}

/// Whether `mark` is a combining accent accepted after a character in text,
/// for the characters that pass [`takes_text_marks`].
#[must_use]
pub fn is_text_mark(mark: char) -> bool {
    in_ranges(generated::TEXT_MARKS, mark)
}

/// Whether a combining accent may follow the character `c` in math. KaTeX
/// rejects one after `~`, `'` and the other characters it does not parse as
/// plain symbols.
#[must_use]
pub fn takes_math_marks(c: char) -> bool {
    is_math_char(c) && !in_ranges(generated::MATH_UNMARKABLE, c)
}

/// Whether a combining accent may follow the character `c` in text.
#[must_use]
pub fn takes_text_marks(c: char) -> bool {
    is_text_char(c) && !in_ranges(generated::TEXT_UNMARKABLE, c)
}

/// Whether the character `c` can be an unbraced script: `x^+` renders, a prime
/// or `\u{2211}` after `^` does not.
#[must_use]
pub fn is_math_operand_char(c: char) -> bool {
    is_math_char(c) && !in_ranges(generated::MATH_NON_OPERANDS, c)
}

/// Whether the character `c` can be the unbraced operand of a text accent.
#[must_use]
pub fn is_text_operand_char(c: char) -> bool {
    is_text_char(c) && !in_ranges(generated::TEXT_NON_OPERANDS, c)
}

/// The font that `KaTeX` looks a glyph up in, as far as it decides whether
/// there is one: the text weight, shape and family around the glyph, or the
/// body of an operator name.
///
/// Under [`Strictness::Error`] `KaTeX` refuses a glyph that this font, and the
/// one it falls back to, lack (`symbolNotInFont`); the `lacks_*` functions say
/// which. Under [`Strictness::Default`] it draws them all.
///
/// A family matters in text only. A font that does not exist at all, such as
/// bold typewriter, is not a matter of these functions.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FontContext {
    /// Upright, medium, with no family of its own.
    #[default]
    Regular,
    /// Bold.
    Bold,
    /// Italic.
    Italic,
    /// Bold italic.
    BoldItalic,
    /// Sans serif.
    Sans,
    /// Bold sans serif.
    SansBold,
    /// Italic sans serif.
    SansItalic,
    /// Typewriter.
    Typewriter,
    /// The body of `\operatorname`, in math: its symbols are looked up as text
    /// ones, in the upright roman font or the one around.
    OperatorName,
}

impl FontContext {
    fn bit(self) -> u16 {
        1 << self as u16
    }
}

/// Whether strict `"error"` refuses the command `name` there, for a glyph that
/// it draws itself. `text` says that the command is read in text mode.
#[must_use]
pub fn lacks_command_glyph(name: &str, text: bool, font: FontContext) -> bool {
    command_glyph_gaps(name, text) & font.bit() != 0
}

/// The [`FontContext`]s in which [`lacks_command_glyph`] holds, one bit for
/// each in the order of the variants.
#[must_use]
pub fn command_glyph_gaps(name: &str, text: bool) -> u16 {
    generated::COMMAND_GAPS
        .binary_search_by(|entry| entry.0.cmp(name))
        .ok()
        .and_then(|index| generated::COMMAND_GAPS.get(index))
        .map_or(
            0,
            |&(_, math_gaps, text_gaps)| {
                if text { text_gaps } else { math_gaps }
            },
        )
}

/// The [`FontContext`]s, as bits, in which strict `"error"` refuses the typed
/// character `c`, among those it accepts in plain math or text.
#[must_use]
pub fn character_glyph_gaps(c: char, text: bool) -> u16 {
    let table = if text {
        generated::TEXT_CHARACTER_GAPS
    } else {
        generated::MATH_CHARACTER_GAPS
    };
    gaps_at(table, u32::from(c))
}

/// Whether strict `"error"` refuses the typed character there, as
/// [`character_glyph_gaps`] says.
#[must_use]
pub fn lacks_character_glyph(c: char, text: bool, font: FontContext) -> bool {
    character_glyph_gaps(c, text) & font.bit() != 0
}

/// Whether strict `"error"` refuses the combining mark on `base` there. `i`
/// and `j` lose their dot under it, which a font may lack too.
#[must_use]
pub fn lacks_mark_glyph(base: char, mark: char, text: bool, font: FontContext) -> bool {
    let (all, dotless) = if text {
        (generated::TEXT_MARK_GAPS, generated::TEXT_DOTLESS_MARK_GAPS)
    } else {
        (generated::MATH_MARK_GAPS, generated::MATH_DOTLESS_MARK_GAPS)
    };
    let mut gaps = gaps_at(all, u32::from(mark));
    if matches!(base, 'i' | 'j') {
        gaps |= gaps_at(dotless, u32::from(mark));
    }
    gaps & font.bit() != 0
}

/// Whether strict `"error"` refuses what `\char` names with `code`, which may
/// be a surrogate.
#[must_use]
pub fn lacks_char_code_glyph(code: u32, text: bool, font: FontContext) -> bool {
    gaps_at(char_code_gaps(text), code) & font.bit() != 0
}

/// The first code point from `from` up to `to` that `\char` can draw there
/// under strict `"error"`.
#[must_use]
pub fn first_char_code_glyph(from: u32, to: u32, text: bool, font: FontContext) -> Option<u32> {
    let table = char_code_gaps(text);
    let mut code = from;
    let mut index = table.partition_point(|&(_, last, _)| last < from);
    while code <= to {
        match table.get(index) {
            Some(&(first, last, mask)) if first <= code => {
                if mask & font.bit() == 0 {
                    return Some(code);
                }
                code = last + 1;
                index += 1;
            }
            _ => return Some(code),
        }
    }
    None
}

/// Whether strict `"error"` refuses a `\verb` that shows `c`.
#[must_use]
pub fn lacks_verb_glyph(c: char) -> bool {
    in_ranges(generated::VERB_GAPS, c)
}

fn char_code_gaps(text: bool) -> &'static [(u32, u32, u16)] {
    if text {
        generated::TEXT_CHAR_CODE_GAPS
    } else {
        generated::MATH_CHAR_CODE_GAPS
    }
}

fn gaps_at(table: &[(u32, u32, u16)], code: u32) -> u16 {
    let index = table.partition_point(|&(_, last, _)| last < code);
    table
        .get(index)
        .filter(|&&(first, ..)| first <= code)
        .map_or(0, |&(.., mask)| mask)
}

fn in_ranges(table: &[(u32, u32)], c: char) -> bool {
    let code = u32::from(c);
    let index = table.partition_point(|&(_, last)| last < code);
    table.get(index).is_some_and(|&(first, _)| first <= code)
}

fn contains(table: &[&str], value: &str) -> bool {
    table.binary_search_by(|entry| (*entry).cmp(value)).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    /// The Rust catalog and the TypeScript profile must target the same KaTeX.
    #[test]
    fn katex_version_matches_the_generated_catalog() {
        let catalog_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../packages/katex-language-profile/data/katex-catalog.json");
        let catalog = std::fs::read_to_string(&catalog_path)
            .unwrap_or_else(|error| panic!("read {}: {error}", catalog_path.display()));
        let expected = format!("\"katexVersion\": \"{KATEX_VERSION}\"");
        assert!(
            catalog.contains(&expected),
            "katex-catalog.json does not target KaTeX {KATEX_VERSION}"
        );
    }

    #[test]
    fn generated_tables_target_the_pinned_katex() {
        assert_eq!(generated::GENERATED_KATEX_VERSION, KATEX_VERSION);
    }

    fn assert_strictly_ascending<'a>(label: &str, names: impl IntoIterator<Item = &'a str>) {
        let names: Vec<&str> = names.into_iter().collect();
        assert!(!names.is_empty(), "{label} is empty");
        for pair in names.windows(2) {
            assert!(pair[0] < pair[1], "{label}: {:?} >= {:?}", pair[0], pair[1]);
        }
    }

    #[test]
    fn tables_are_sorted_without_duplicates() {
        assert_strictly_ascending("commands", commands().iter().map(|entry| entry.name));
        assert_strictly_ascending("environments", environments().iter().map(|e| e.name));
        assert_strictly_ascending(
            "character macros",
            character_macros().iter().map(|e| e.name),
        );
        for (label, table) in [
            ("delimiters", generated::DELIMITERS),
            ("math characters", generated::MATH_CHARACTERS),
            ("text characters", generated::TEXT_CHARACTERS),
            ("function characters", generated::FUNCTION_CHARACTERS),
        ] {
            assert_strictly_ascending(label, table.iter().copied());
        }
    }

    fn known(name: &str) -> &'static Command {
        command(name).unwrap_or_else(|| panic!("missing command {name}"))
    }

    fn known_environment(name: &str) -> &'static Environment {
        environment(name).unwrap_or_else(|| panic!("missing environment {name}"))
    }

    fn tier_of(name: &str) -> Option<Tier> {
        known(name).completion.map(|completion| completion.tier)
    }

    #[test]
    fn argument_shapes() {
        assert_eq!(known("\\frac").required_args().len(), 2);
        assert_eq!(known("\\frac").optional_arg_types(), []);
        assert_eq!(known("\\sqrt").optional_arg_types().len(), 1);
        assert_eq!(known("\\sqrt").required_args().len(), 1);
        assert_eq!(
            known("\\genfrac").args,
            [
                ArgType::Math,
                ArgType::Math,
                ArgType::Size,
                ArgType::Text,
                ArgType::Math,
                ArgType::Math,
            ]
        );
        assert_eq!(known("\\left").args, [ArgType::Primitive]);
        assert!(known("\\over").infix);
    }

    #[test]
    fn completion_and_policy() {
        assert!(known("\\href").blocked.is_some());
        assert!(known("\\href").completion.is_none());
        assert_eq!(tier_of("\\alpha"), Some(Tier::Core));
        assert_eq!(tier_of("\\dfrac"), Some(Tier::Extended));
        assert_eq!(
            known("\\R").macro_body,
            Some(MacroBody::Expansion("\\mathbb{R}"))
        );
        assert!(known("\\tag").display_only);
    }

    #[test]
    fn environment_facts() {
        assert_eq!(known_environment("align").placement, Placement::DisplayOnly);
        assert_eq!(known_environment("aligned").placement, Placement::Inline);
        assert!(!known_environment("subarray").columns);
        assert!(environment("nonexistent").is_none());
    }

    #[test]
    fn membership() {
        assert!(is_delimiter("\\langle"));
        assert!(!is_delimiter("x"));
        assert!(is_math_character("+"));
        assert!(!is_math_character("\\alpha"));
        assert!(is_text_character("--"));
        assert!(is_function_character("\u{2211}"));
    }

    fn known_character_macro(name: &str) -> &'static CharacterMacro {
        character_macro(name).unwrap_or_else(|| panic!("missing character macro {name}"))
    }

    #[test]
    fn character_macro_facts() {
        assert!(is_math_character("~"));
        assert!(is_text_character("~"));
        assert!(matches!(
            known_character_macro("~").body,
            MacroBody::Expansion(_)
        ));
        assert!(is_math_character("\u{2260}"));
        // The strict policy accepts the registered sign in text mode only.
        assert_eq!(
            known_character_macro("\u{AE}").modes,
            Modes {
                math: false,
                text: true
            }
        );
        assert!(!is_math_character("\u{AE}"));
        assert!(is_text_character("\u{AE}"));
        assert_eq!(character_macro("x"), None);
    }

    #[test]
    fn specially_parsed_commands() {
        let tmspace = known("\\tmspace");
        assert_eq!(
            tmspace.modes,
            Modes {
                math: true,
                text: true
            }
        );
        assert_eq!(
            tmspace.args,
            [ArgType::Original, ArgType::Size, ArgType::Size]
        );
        for name in ["\\newcommand", "\\renewcommand", "\\providecommand"] {
            assert_eq!(
                known(name).required_args(),
                [ArgType::Raw, ArgType::Raw],
                "{name}"
            );
            assert!(known(name).parser_note.is_some(), "{name}");
        }
        assert!(known("\\def").parser_note.is_some());
    }

    fn facts(name: &str) -> GrammarFacts {
        known(name).facts
    }

    #[test]
    fn argument_modes_and_bodies() {
        assert_eq!(known("\\rlap").args, [ArgType::Text]);
        assert_eq!(known("\\tag").args, [ArgType::Text]);
        assert_eq!(known("\\boxed").args, [ArgType::Math]);
        assert_eq!(known("\\hspace").args, [ArgType::Size]);
        assert_eq!(facts("\\substack").body, BodyKind::Rows);
        assert_eq!(facts("\\Set").body, BodyKind::Delimited);
        assert_eq!(facts("\\set").body, BodyKind::Plain);
        assert!(facts("\\operatorname").star);
        assert!(!facts("\\frac").star);
    }

    #[test]
    fn operands_and_limits() {
        assert!(facts("\\frac").operand.math);
        assert!(facts("\\alpha").operand.math);
        assert!(facts("\\int").operand.math);
        assert!(!facts("\\sum").operand.math);
        assert!(!facts("\\sqrt").operand.math);
        assert!(!facts("\\left").operand.math);
        assert!(facts("\\sum").limits);
        assert!(facts("\\lim").limits);
        assert!(!facts("\\alpha").limits);
        assert!(!facts("\\show").limits);
        assert!(known_character_macro("\u{2260}").operand.math);
    }

    #[test]
    fn declarations() {
        assert_eq!(facts("\\large").declaration, Some(Declaration::Sizing));
        assert_eq!(facts("\\color").declaration, Some(Declaration::Color));
        assert_eq!(facts("\\bf").declaration, Some(Declaration::Font));
        assert_eq!(
            facts("\\displaystyle").declaration,
            Some(Declaration::Style)
        );
        assert!(Declaration::Sizing.resets_infix());
        assert!(!Declaration::Color.resets_infix());
        assert_eq!(facts("\\mathbf").declaration, None);
    }

    #[test]
    fn expansion_costs() {
        assert!(facts("\\ne").expansion_cost > 1);
        assert_eq!(facts("\\frac").expansion_cost, 0);
        assert_eq!(facts("\\R").expansion_cost, 1);
        assert!(facts("\\Set").arg_token_cost > 0);
        assert_eq!(facts("\\Set").arg_copies, 1);
        assert_eq!(facts("\\frac").walked_cost, 0);
        assert!(known_character_macro("\u{2260}").expansion_cost > 1);
    }

    /// The most copies of a macro KaTeX 0.19.1 renders inside each walker.
    #[test]
    fn walked_arguments_never_allow_more_than_katex() {
        let katex = [
            ("\\set", "\\ne", 23),
            ("\\set", "\\R", 195),
            ("\\set", "\\iff", 44),
            ("\\set", "\\coloneqq", 25),
            ("\\Set", "\\ne", 23),
            ("\\Set", "\\R", 195),
            ("\\Set", "\\iff", 44),
            ("\\Set", "\\coloneqq", 25),
            ("\\Braket", "\\ne", 24),
            ("\\Braket", "\\R", 198),
            ("\\Braket", "\\iff", 45),
            ("\\Braket", "\\coloneqq", 26),
        ];
        for name in ["\\Bra", "\\cr", "\\def", "\\tag", "\\verb"] {
            assert!(facts(name).walked_cost > 1000, "{name}");
        }
        for (walker, name, most) in katex {
            let base = facts(walker).expansion_cost;
            let each = facts(name).walked_cost;
            let allowed = (1000 - base) / each;
            assert!(allowed <= most, "{walker} {name}: {allowed} > {most}");
            assert!(allowed >= most / 2, "{walker} {name}: {allowed} is too low");
        }
    }

    #[test]
    fn strict_policy() {
        assert!(!facts("\\htmlClass").renderable());
        assert!(!facts("\\'").modes.math);
        assert!(facts("\\'").modes.text);
        assert!(command("\\\\cdleft").is_none());
    }

    const DEFAULT: Strictness = Strictness::Default;
    const ERROR: Strictness = Strictness::Error;

    fn modes_of(name: &str, strictness: Strictness) -> (bool, bool) {
        let modes = known(name).facts_for(strictness).modes;
        (modes.math, modes.text)
    }

    #[test]
    fn katex_default_is_the_default_strictness() {
        assert_eq!(Strictness::default(), DEFAULT);
        assert_eq!(known("\\frac").default_facts, None);
    }

    #[test]
    fn unknown_symbols_render_by_default() {
        for c in ['\u{3B1}', '\u{85}', '\u{E01}', '\u{1F600}', '\u{10FFFF}'] {
            assert!(DEFAULT.is_text_char(c), "{c:?}");
            assert!(DEFAULT.is_math_char(c), "{c:?}");
        }
        assert!(!ERROR.is_text_char('\u{3B1}'));
        // A hole in KaTeX's wide characters, unsupported under both settings.
        assert!(!DEFAULT.is_math_char('\u{1D6A4}') && !DEFAULT.is_text_char('\u{1D6A4}'));
        assert!(DEFAULT.is_math_char('\u{1D6A3}') && DEFAULT.is_math_char('\u{1D6A5}'));
        // Still not input: comments, the private use area, line separators.
        for c in ['%', '\\', '{', '\u{E000}', '\u{2028}', '\u{300}'] {
            assert!(!DEFAULT.is_math_char(c), "{c:?}");
            assert!(!DEFAULT.is_text_char(c), "{c:?}");
        }
    }

    #[test]
    fn unicode_text_renders_in_math_by_default() {
        for c in ['\u{E9}', '\u{4E2D}'] {
            assert!(DEFAULT.is_math_char(c) && !ERROR.is_math_char(c), "{c}");
            assert!(DEFAULT.takes_math_marks(c) && DEFAULT.is_math_operand_char(c));
            assert!(ERROR.is_text_char(c), "{c}");
        }
        assert!(!DEFAULT.takes_math_marks('~') && !DEFAULT.is_math_operand_char('\''));
        assert!(DEFAULT.is_math_character("\u{AE}") && !ERROR.is_math_character("\u{AE}"));
        let registered = known_character_macro("\u{AE}");
        assert!(registered.for_strictness(DEFAULT).modes.math);
        assert!(!registered.for_strictness(ERROR).modes.math);
        assert_eq!(modes_of("\\textregistered", DEFAULT), (true, true));
        assert_eq!(modes_of("\\textregistered", ERROR), (false, true));
    }

    #[test]
    fn math_and_text_units_mix_by_default() {
        let units = |name, strictness| known(name).facts_for(strictness).size_units;
        for name in ["\\mkern", "\\mskip"] {
            assert_eq!(units(name, ERROR), SizeUnits::MuOnly, "{name}");
            assert_eq!(units(name, DEFAULT), SizeUnits::Any, "{name}");
            assert_eq!(modes_of(name, ERROR), (true, false), "{name}");
            assert_eq!(modes_of(name, DEFAULT), (true, true), "{name}");
        }
        for name in ["\\kern", "\\hskip", "\\hspace"] {
            assert_eq!(units(name, ERROR), SizeUnits::NoMu, "{name}");
            assert_eq!(units(name, DEFAULT), SizeUnits::Any, "{name}");
        }
        assert_eq!(units("\\above", ERROR), SizeUnits::Any);
    }

    #[test]
    fn tmspace_units_depend_on_the_mode() {
        let units = |strictness, index| {
            let facts = known("\\tmspace").facts_for(strictness);
            let units = facts.units_of_size(index);
            (units.math, units.text)
        };
        // Math passes the first size to \mskip, text the second to \kern.
        assert_eq!(units(ERROR, 0), (SizeUnits::MuOnly, SizeUnits::Any));
        assert_eq!(units(ERROR, 1), (SizeUnits::Any, SizeUnits::NoMu));
        for index in [0, 1] {
            assert_eq!(units(DEFAULT, index), (SizeUnits::Any, SizeUnits::Any));
        }
        // Commands with one size answer the same way in both modes.
        let mkern = known("\\mkern").facts_for(ERROR).units_of_size(0);
        assert_eq!(
            (mkern.math, mkern.text),
            (SizeUnits::MuOnly, SizeUnits::MuOnly)
        );
    }

    #[test]
    fn text_accents_work_in_math_by_default() {
        for name in ["\\'", "\\`", "\\\"", "\\~", "\\textcircled", "\\H"] {
            assert_eq!(modes_of(name, ERROR), (false, true), "{name}");
            assert_eq!(modes_of(name, DEFAULT), (true, true), "{name}");
        }
    }

    #[test]
    fn sout_works_in_math_by_default() {
        assert_eq!(modes_of("\\sout", ERROR), (false, true));
        assert_eq!(modes_of("\\sout", DEFAULT), (true, true));
    }

    #[test]
    fn array_rows_are_unlimited_by_default() {
        for name in ["array", "darray"] {
            let environment = known_environment(name);
            assert_eq!(environment.max_columns_for(ERROR), MaxColumns::Preamble);
            assert_eq!(environment.max_columns_for(DEFAULT), MaxColumns::Unlimited);
        }
        for name in ["equation", "split", "subarray", "alignedat"] {
            let environment = known_environment(name);
            assert_eq!(
                environment.max_columns_for(DEFAULT),
                environment.max_columns
            );
        }
    }

    #[test]
    fn html_extensions_render_by_default() {
        for name in ["\\htmlClass", "\\htmlData", "\\htmlId", "\\htmlStyle"] {
            assert!(!known(name).facts_for(ERROR).renderable(), "{name}");
            assert_eq!(modes_of(name, DEFAULT), (true, true), "{name}");
            assert!(known(name).completion.is_none(), "{name}");
        }
    }

    #[test]
    fn environment_grammar() {
        let columns = |name| known_environment(name).max_columns;
        assert_eq!(columns("alignat"), MaxColumns::TwiceArgument);
        assert_eq!(columns("alignedat"), MaxColumns::TwiceArgument);
        assert_eq!(columns("array"), MaxColumns::Preamble);
        assert_eq!(columns("split"), MaxColumns::Fixed(2));
        assert_eq!(columns("equation"), MaxColumns::Fixed(1));
        assert_eq!(columns("subarray"), MaxColumns::Fixed(1));
        assert_eq!(columns("matrix"), MaxColumns::Unlimited);
        assert!(!known_environment("equation").has_cr);
        assert!(known_environment("aligned").has_cr);
        assert!(known_environment("gather").collects_tags);
        assert!(!known_environment("aligned").collects_tags);
        assert!(!known_environment("equation").collects_tags);
    }

    #[test]
    fn characters() {
        assert!(is_math_char('x') && is_math_char('\u{3B1}'));
        assert!(!is_math_char('\u{E9}') && is_text_char('\u{E9}'));
        assert!(!is_text_char('\u{3B1}'));
        assert!(is_text_char('\u{4E2D}') && !is_math_char('\u{4E2D}'));
        assert!(!is_math_char(' ') && !is_math_char('{') && !is_text_char('\\'));
        assert!(is_math_mark('\u{301}') && !is_math_mark('x'));
        assert!(takes_math_marks('x') && takes_text_marks('x'));
        assert!(!takes_math_marks('~') && !takes_math_marks('\''));
        assert!(!takes_text_marks('~') && takes_text_marks('\''));
        assert!(is_math_operand_char('+'));
        assert!(!is_math_operand_char('\'') && !is_math_operand_char('\u{2211}'));
        for table in [
            generated::MATH_CODE_POINTS,
            generated::TEXT_CODE_POINTS,
            generated::MATH_MARKS,
            generated::TEXT_MARKS,
            generated::MATH_UNMARKABLE,
            generated::TEXT_UNMARKABLE,
        ] {
            assert!(table.windows(2).all(|pair| pair[0].1 + 1 < pair[1].0));
        }
    }

    #[test]
    fn macro_delimiters() {
        for name in [
            "\\darr", "\\Darr", "\\uarr", "\\Uarr", "\\dArr", "\\uArr", "\\lang", "\\rang",
        ] {
            assert!(is_delimiter(name), "{name}");
        }
        assert!(!is_delimiter("\\llbracket"));
    }

    #[test]
    fn glyph_gaps() {
        let italic = FontContext::Italic;
        assert!(lacks_command_glyph("\\S", true, italic));
        assert_ne!(command_glyph_gaps("\\S", true) & italic.bit(), 0);
        assert!(!lacks_command_glyph("\\S", true, FontContext::Regular));
        assert!(lacks_character_glyph('<', true, italic));
        assert!(!lacks_character_glyph('a', true, italic));
        assert_eq!(character_glyph_gaps('a', true), 0);
        // Only the dotless letter lacks the accent.
        assert!(lacks_mark_glyph('i', '\u{301}', false, italic));
        assert!(!lacks_mark_glyph('n', '\u{301}', false, italic));
        assert!(lacks_char_code_glyph(0, false, FontContext::Regular));
        assert_eq!(
            first_char_code_glyph(0, 0x7F, false, FontContext::Regular),
            Some(32)
        );
        assert_eq!(
            first_char_code_glyph(0, 8, false, FontContext::Regular),
            None
        );
        assert!(lacks_verb_glyph('\u{1}'));
        assert!(!lacks_verb_glyph('a'));
    }

    #[test]
    fn prefix_lookup() {
        let matches = commands_with_prefix("\\df");
        assert!(matches.iter().any(|entry| entry.name == "\\dfrac"));
        assert!(matches.iter().all(|entry| entry.name.starts_with("\\df")));
        assert_eq!(commands_with_prefix("\\zzzz"), []);
        assert_eq!(commands_with_prefix("").len(), commands().len());
        assert!(command("\\nonexistent").is_none());
    }
}
