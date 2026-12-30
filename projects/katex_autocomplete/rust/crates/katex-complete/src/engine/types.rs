//! The public types of the engine (design section 4).

use std::borrow::Cow;
use std::fmt::Write as _;
use std::sync::Arc;

use crate::grammar::{Definitions, Grammar, GrammarState, Macro, Strictness};
use crate::{MathMode, PositionEncoding, Span};

/// How many candidates a new [`CompletionRequest`] asks for.
const MAX_CANDIDATES: usize = 5;

/// What an [`Engine`](crate::Engine) is fixed to.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct EngineConfig {
    /// The default is `KaTeX`'s own.
    pub strictness: Strictness,
    /// The macros the host defines for every request.
    pub macros: Vec<Macro>,
    /// Whether a formula may define macros. The default is as `KaTeX` does.
    pub definitions: Definitions,
}

impl EngineConfig {
    /// Sets [`strictness`](Self::strictness).
    #[must_use]
    pub fn with_strictness(mut self, strictness: Strictness) -> Self {
        self.strictness = strictness;
        self
    }

    /// Sets [`macros`](Self::macros).
    #[must_use]
    pub fn with_macros(mut self, macros: Vec<Macro>) -> Self {
        self.macros = macros;
        self
    }

    /// Sets [`definitions`](Self::definitions).
    #[must_use]
    pub fn with_definitions(mut self, definitions: Definitions) -> Self {
        self.definitions = definitions;
        self
    }
}

/// Why completion was asked for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "camelCase")
)]
#[non_exhaustive]
pub enum TriggerKind {
    /// The user is typing.
    #[default]
    Automatic,
    /// The user asked for it, for example with Ctrl+Space.
    Invoked,
}

/// A request to [`Engine::complete`](crate::Engine::complete).
///
/// [`new`](Self::new) counts in UTF-8 bytes. A JavaScript or LSP host counts
/// in UTF-16 code units and says so, and a selection is a range instead of a
/// cursor:
///
/// ```
/// use katex_complete::{
///     CandidateKind, CompletionRequest, Engine, EngineConfig, PositionEncoding, Span,
///     TriggerKind,
/// };
///
/// let engine = Engine::new(EngineConfig::default())?;
///
/// // The letter before the `+` is 4 bytes and 2 UTF-16 units.
/// let source = "\u{1d465}+\\al";
/// let typed = CompletionRequest::new(source, 0)
///     .with_encoding(PositionEncoding::Utf16)
///     .with_selection(Span { start: 6, end: 6 });
/// let response = engine.complete(&typed)?;
/// assert_eq!(response.replace, Span { start: 3, end: 6 });
///
/// // Asked for on a selection, it can wrap the selected text.
/// let selected = CompletionRequest::new("a+b", 0)
///     .with_selection(Span { start: 0, end: 3 })
///     .with_trigger(TriggerKind::Invoked);
/// let response = engine.complete(&selected)?;
/// assert!(response.candidates.iter().any(|candidate| {
///     candidate.kind == CandidateKind::Wrap && candidate.edit.new_text == "(a+b)"
/// }));
/// # Ok::<(), katex_complete::MacroError>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "camelCase")
)]
#[non_exhaustive]
pub struct CompletionRequest<'a> {
    /// The formula.
    pub source: Cow<'a, str>,
    /// The selection, in [`encoding`](Self::encoding) units. Empty is the
    /// cursor.
    pub selection: Span,
    /// How positions are counted, in the request and in the response.
    #[cfg_attr(feature = "serde", serde(default))]
    pub encoding: PositionEncoding,
    /// Inline or display math.
    #[cfg_attr(feature = "serde", serde(default))]
    pub mode: MathMode,
    /// Why completion was asked for.
    #[cfg_attr(feature = "serde", serde(default))]
    pub trigger: TriggerKind,
    /// The most candidates to return; 0 returns none. The default is 5.
    #[cfg_attr(feature = "serde", serde(default = "max_candidates"))]
    pub max_candidates: usize,
    /// Macros added to the config's; the same name wins.
    #[cfg_attr(feature = "serde", serde(default))]
    pub macros: Cow<'a, [Macro]>,
}

#[cfg(feature = "serde")]
fn max_candidates() -> usize {
    MAX_CANDIDATES
}

impl<'a> CompletionRequest<'a> {
    /// A request at a cursor in inline math, in UTF-8 bytes, made by typing.
    #[must_use]
    pub fn new(source: impl Into<Cow<'a, str>>, cursor: usize) -> Self {
        let cursor = u32::try_from(cursor).unwrap_or(u32::MAX);
        Self {
            source: source.into(),
            selection: Span {
                start: cursor,
                end: cursor,
            },
            encoding: PositionEncoding::default(),
            mode: MathMode::default(),
            trigger: TriggerKind::default(),
            max_candidates: MAX_CANDIDATES,
            macros: Cow::default(),
        }
    }

    /// Sets [`selection`](Self::selection).
    #[must_use]
    pub fn with_selection(mut self, selection: Span) -> Self {
        self.selection = selection;
        self
    }

    /// Sets [`encoding`](Self::encoding).
    #[must_use]
    pub fn with_encoding(mut self, encoding: PositionEncoding) -> Self {
        self.encoding = encoding;
        self
    }

    /// Sets [`mode`](Self::mode).
    #[must_use]
    pub fn with_mode(mut self, mode: MathMode) -> Self {
        self.mode = mode;
        self
    }

    /// Sets [`trigger`](Self::trigger).
    #[must_use]
    pub fn with_trigger(mut self, trigger: TriggerKind) -> Self {
        self.trigger = trigger;
        self
    }

    /// Sets [`max_candidates`](Self::max_candidates).
    #[must_use]
    pub fn with_max_candidates(mut self, max_candidates: usize) -> Self {
        self.max_candidates = max_candidates;
        self
    }

    /// Sets [`macros`](Self::macros).
    #[must_use]
    pub fn with_macros(mut self, macros: impl Into<Cow<'a, [Macro]>>) -> Self {
        self.macros = macros.into();
        self
    }
}

/// A request to [`Engine::analyze`](crate::Engine::analyze).
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "camelCase")
)]
#[non_exhaustive]
pub struct AnalyzeRequest<'a> {
    /// The formula.
    pub source: Cow<'a, str>,
    /// The cursor, in [`encoding`](Self::encoding) units.
    pub cursor: usize,
    /// How positions are counted, in the request and in the result.
    #[cfg_attr(feature = "serde", serde(default))]
    pub encoding: PositionEncoding,
    /// Inline or display math.
    #[cfg_attr(feature = "serde", serde(default))]
    pub mode: MathMode,
    /// Macros added to the config's; the same name wins.
    #[cfg_attr(feature = "serde", serde(default))]
    pub macros: Cow<'a, [Macro]>,
}

impl<'a> AnalyzeRequest<'a> {
    /// A request at a cursor in inline math, in UTF-8 bytes.
    #[must_use]
    pub fn new(source: impl Into<Cow<'a, str>>, cursor: usize) -> Self {
        Self {
            source: source.into(),
            cursor,
            encoding: PositionEncoding::default(),
            mode: MathMode::default(),
            macros: Cow::default(),
        }
    }

    /// Sets [`encoding`](Self::encoding).
    #[must_use]
    pub fn with_encoding(mut self, encoding: PositionEncoding) -> Self {
        self.encoding = encoding;
        self
    }

    /// Sets [`mode`](Self::mode).
    #[must_use]
    pub fn with_mode(mut self, mode: MathMode) -> Self {
        self.mode = mode;
        self
    }

    /// Sets [`macros`](Self::macros).
    #[must_use]
    pub fn with_macros(mut self, macros: impl Into<Cow<'a, [Macro]>>) -> Self {
        self.macros = macros.into();
        self
    }
}

/// A request to [`Engine::check`](crate::Engine::check).
///
/// ```
/// use katex_complete::{CheckRequest, Engine, EngineConfig, ErrorKind, MathMode};
///
/// let engine = Engine::new(EngineConfig::default())?;
/// let result = engine.check(&CheckRequest::new(r"\frac{1}"))?;
/// assert_eq!(result.diagnostics[0].kind, ErrorKind::MissingArgument);
///
/// // `align` is allowed in display math only.
/// let align = CheckRequest::new(r"\begin{align} a &= b \end{align}");
/// assert!(!engine.check(&align)?.is_valid());
/// assert!(engine.check(&align.with_mode(MathMode::Display))?.is_valid());
/// # Ok::<(), katex_complete::MacroError>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "camelCase")
)]
#[non_exhaustive]
pub struct CheckRequest<'a> {
    /// The formula.
    pub source: Cow<'a, str>,
    /// How positions are counted in the result.
    #[cfg_attr(feature = "serde", serde(default))]
    pub encoding: PositionEncoding,
    /// Inline or display math.
    #[cfg_attr(feature = "serde", serde(default))]
    pub mode: MathMode,
    /// Macros added to the config's; the same name wins.
    #[cfg_attr(feature = "serde", serde(default))]
    pub macros: Cow<'a, [Macro]>,
}

impl<'a> CheckRequest<'a> {
    /// A request for inline math, with spans in UTF-8 bytes.
    #[must_use]
    pub fn new(source: impl Into<Cow<'a, str>>) -> Self {
        Self {
            source: source.into(),
            encoding: PositionEncoding::default(),
            mode: MathMode::default(),
            macros: Cow::default(),
        }
    }

    /// Sets [`encoding`](Self::encoding).
    #[must_use]
    pub fn with_encoding(mut self, encoding: PositionEncoding) -> Self {
        self.encoding = encoding;
        self
    }

    /// Sets [`mode`](Self::mode).
    #[must_use]
    pub fn with_mode(mut self, mode: MathMode) -> Self {
        self.mode = mode;
        self
    }

    /// Sets [`macros`](Self::macros).
    #[must_use]
    pub fn with_macros(mut self, macros: impl Into<Cow<'a, [Macro]>>) -> Self {
        self.macros = macros.into();
        self
    }
}

/// What [`Engine::complete`](crate::Engine::complete) found. Its positions are
/// in the request's encoding.
///
/// To accept a candidate, replace [`edit.range`](TextEdit::range) with
/// [`edit.new_text`](TextEdit::new_text). The ranges of
/// [`String::replace_range`] are UTF-8 bytes, so ask in the default encoding
/// or convert with [`PositionEncoding::to_byte`].
///
/// ```
/// use katex_complete::{CompletionRequest, Engine, EngineConfig};
///
/// let engine = Engine::new(EngineConfig::default())?;
/// let mut source = String::from(r"f(x) = \fr");
/// let response = engine.complete(&CompletionRequest::new(source.as_str(), source.len()))?;
/// assert!(response.preselect);
///
/// let first = &response.candidates[0];
/// let range = first.edit.range;
/// source.replace_range(range.start as usize..range.end as usize, &first.edit.new_text);
/// assert_eq!(source, r"f(x) = \frac{}{}");
///
/// // The caret goes to the first tab stop, counted inside the new text.
/// let caret = (range.start + first.tab_stops[0].range.start) as usize;
/// assert_eq!(&source[..caret], r"f(x) = \frac{");
///
/// // What closes the innermost open construct is apart from the list.
/// let source = "(1-p)^{n-k";
/// let response = engine.complete(&CompletionRequest::new(source, source.len()))?;
/// assert_eq!(response.close.map(|close| close.edit.new_text).as_deref(), Some("}"));
/// # Ok::<(), katex_complete::MacroError>(())
/// ```
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "camelCase")
)]
#[non_exhaustive]
pub struct CompletionResponse {
    /// Best first.
    pub candidates: Vec<Candidate>,
    /// Closes the innermost open construct.
    pub close: Option<Candidate>,
    /// The range that built-in candidates replace.
    pub replace: Span,
    /// Whether Enter may accept the first candidate. False when its source is
    /// [`CandidateSource::Memory`].
    pub preselect: bool,
    /// Whether more candidates matched than were returned.
    pub is_incomplete: bool,
}

/// One completion that the grammar accepts.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "camelCase")
)]
#[non_exhaustive]
pub struct Candidate {
    /// What a list shows.
    pub label: String,
    /// What the replaced text matches against.
    pub filter_text: String,
    /// What it is.
    pub kind: CandidateKind,
    /// Where it comes from.
    pub source: CandidateSource,
    /// The change it makes. Plain text, without placeholders.
    pub edit: TextEdit,
    /// The places to fill in, in the order to visit them. The final caret, at
    /// the end of the new text, has no entry.
    pub tab_stops: Vec<TabStop>,
    /// From 0 to 1; higher is better.
    pub score: f32,
    /// A short description.
    pub detail: String,
    /// The provider's own payload, passed through.
    pub data: Option<String>,
}

impl Candidate {
    /// The new text and tab stops as an LSP snippet, with `\`, `$` and `}`
    /// escaped. `encoding` is the request's, which the tab stops are counted
    /// in.
    ///
    /// A stop is left out if it overlaps an earlier one, if its range ends
    /// before it starts, or if one of its ends is past the text or inside a
    /// character.
    #[must_use]
    pub fn lsp_snippet(&self, encoding: PositionEncoding) -> String {
        let text = self.edit.new_text.as_str();
        let mut stops: Vec<(usize, usize, u8)> = self
            .tab_stops
            .iter()
            .filter_map(|stop| {
                // `to_byte` clamps and rounds down; such an offset is refused.
                let byte = |offset: u32| {
                    let offset = offset as usize;
                    let byte = encoding.to_byte(text, offset);
                    (encoding.from_byte(text, byte) == offset).then_some(byte)
                };
                let start = byte(stop.range.start)?;
                let end = byte(stop.range.end)?;
                (start <= end).then_some((start, end, stop.index))
            })
            .collect();
        stops.sort_unstable();
        let mut snippet = String::with_capacity(text.len());
        let mut at = 0;
        for (start, end, index) in stops {
            if start < at {
                continue;
            }
            escape(&mut snippet, &text[at..start]);
            if start == end {
                // Braces keep a following digit out of the number.
                if text[end..].starts_with(|c: char| c.is_ascii_digit()) {
                    let _ = write!(snippet, "${{{index}}}");
                } else {
                    let _ = write!(snippet, "${index}");
                }
            } else {
                snippet.push_str("${");
                snippet.push_str(&index.to_string());
                snippet.push(':');
                escape(&mut snippet, &text[start..end]);
                snippet.push('}');
            }
            at = end;
        }
        escape(&mut snippet, &text[at..]);
        snippet
    }
}

/// Appends `text` as literal snippet text.
fn escape(snippet: &mut String, text: &str) {
    for c in text.chars() {
        if matches!(c, '\\' | '$' | '}') {
            snippet.push('\\');
        }
        snippet.push(c);
    }
}

/// A replacement of a range of the source.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "camelCase")
)]
#[non_exhaustive]
pub struct TextEdit {
    /// What is replaced, in the request's encoding.
    pub range: Span,
    /// What replaces it.
    pub new_text: String,
}

/// A place in a new text to fill in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "camelCase")
)]
#[non_exhaustive]
pub struct TabStop {
    /// The order of the visit, from 1.
    pub index: u8,
    /// The range inside the new text; empty, or a filler to type over. A
    /// [`Candidate`] counts it in the request's encoding and a [`Proposal`]
    /// in bytes.
    pub range: Span,
}

impl TabStop {
    /// A stop, for a [`Proposal`]'s [`tab_stops`](Proposal::tab_stops).
    ///
    /// ```
    /// use katex_complete::{Span, TabStop};
    ///
    /// let stop = TabStop::new(1, Span { start: 6, end: 6 });
    /// assert_eq!((stop.index, stop.range.start), (1, 6));
    /// ```
    #[must_use]
    pub fn new(index: u8, range: Span) -> Self {
        Self { index, range }
    }
}

/// What a [`Candidate`] is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "camelCase")
)]
#[non_exhaustive]
pub enum CandidateKind {
    /// A command with nothing to fill in, such as `\alpha`.
    Command,
    /// A text with places to fill in, such as a fraction with its two
    /// arguments.
    Snippet,
    /// The name of an environment after `\begin` or `\end`, with what
    /// follows it.
    Environment,
    /// A delimiter such as `\langle`, where one belongs.
    Delimiter,
    /// What closes an open construct, such as a brace or `\right)`.
    Closer,
    /// Braces for a `^` or `_` that waits for its operand.
    Script,
    /// The selected text, in parentheses.
    Wrap,
    /// A macro of the host or one defined in the formula.
    Macro,
    /// A longer piece of a formula, as a provider proposes.
    Formula,
}

/// Where a [`Candidate`] comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "camelCase")
)]
#[non_exhaustive]
pub enum CandidateSource {
    /// `KaTeX`'s own commands, delimiters and environments.
    Catalog,
    /// A macro from [`EngineConfig::macros`] or from the request.
    HostMacro,
    /// Built from what is open or selected at the cursor.
    Structure,
    /// A formula that was written before. It is never preselected, and it
    /// must start with the typed text.
    Memory,
    /// A language model. Its text must start with the typed text and may
    /// not use the commands of the default
    /// [`DenySet`](crate::grammar::DenySet).
    Model,
    /// Any other source, such as a macro defined in the formula itself.
    Other,
}

/// A source of proposals. The engine validates, scores and converts what it
/// proposes.
///
/// It is not called where completion does not apply, as in a comment or a URL.
///
/// ```
/// use katex_complete::{
///     CandidateProvider, CandidateSource, CompletionContext, CompletionRequest, ContextKind,
///     Engine, EngineConfig, Proposal,
/// };
///
/// /// Offers one constant while a command is typed.
/// struct Constants;
///
/// impl CandidateProvider for Constants {
///     fn propose(&self, context: &CompletionContext<'_>, out: &mut Vec<Proposal>) {
///         let ContextKind::Command { prefix } = context.kind else {
///             return;
///         };
///         let constant = r"\varepsilon_0";
///         if constant.starts_with(prefix) {
///             let proposal = Proposal::new(context.replace, constant, CandidateSource::Other);
///             out.push(proposal.with_confidence(1.0));
///         }
///     }
/// }
///
/// let engine = Engine::new(EngineConfig::default())?.with_provider(Box::new(Constants));
/// let response = engine.complete(&CompletionRequest::new(r"\vare", 5))?;
/// assert!(response.candidates.iter().any(|candidate| {
///     candidate.source == CandidateSource::Other && candidate.edit.new_text == r"\varepsilon_0"
/// }));
/// # Ok::<(), katex_complete::MacroError>(())
/// ```
pub trait CandidateProvider: Send + Sync {
    /// Appends proposals for `context` to `out`.
    fn propose(&self, context: &CompletionContext<'_>, out: &mut Vec<Proposal>);
}

/// What a [`CandidateProvider`] is given. All offsets are bytes.
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub struct CompletionContext<'a> {
    /// The formula.
    pub source: &'a str,
    /// The selection; empty is the cursor.
    pub selection: Span,
    /// The cursor.
    pub cursor: usize,
    /// The range that built-in candidates replace.
    pub replace: Span,
    /// Inline or display math.
    pub mode: MathMode,
    /// Why completion was asked for.
    pub trigger: TriggerKind,
    /// The most candidates the request asks for.
    pub max_candidates: usize,
    /// What stands at the cursor.
    pub kind: ContextKind<'a>,
    /// Has read `source[..replace.start]`, with error recovery.
    pub state: &'a GrammarState,
    /// The grammar of the request.
    pub grammar: &'a Arc<Grammar>,
}

/// An owned copy of a [`CompletionContext`], for a provider that runs on
/// another thread. It is `Send + Sync + 'static`.
#[derive(Clone, Debug)]
pub struct RequestContext {
    source: String,
    selection: Span,
    cursor: usize,
    replace: Span,
    mode: MathMode,
    trigger: TriggerKind,
    max_candidates: usize,
    kind: OwnedKind,
    state: GrammarState,
    grammar: Arc<Grammar>,
}

impl RequestContext {
    /// An owned copy of `context`.
    pub(super) fn new(context: &CompletionContext<'_>) -> Self {
        Self {
            source: context.source.to_owned(),
            selection: context.selection,
            cursor: context.cursor,
            replace: context.replace,
            mode: context.mode,
            trigger: context.trigger,
            max_candidates: context.max_candidates,
            kind: OwnedKind::new(context.kind),
            state: context.state.clone(),
            grammar: Arc::clone(context.grammar),
        }
    }

    /// The context, borrowed.
    #[must_use]
    pub fn view(&self) -> CompletionContext<'_> {
        CompletionContext {
            source: &self.source,
            selection: self.selection,
            cursor: self.cursor,
            replace: self.replace,
            mode: self.mode,
            trigger: self.trigger,
            max_candidates: self.max_candidates,
            kind: self.kind.view(),
            state: &self.state,
            grammar: &self.grammar,
        }
    }
}

/// An owned [`ContextKind`].
#[derive(Clone, Debug)]
enum OwnedKind {
    Command { prefix: String },
    EnvironmentName { prefix: String, end: bool },
    Delimiter { prefix: String },
    Script { operator: char },
    Selection { text: String },
    Other,
}

impl OwnedKind {
    fn new(kind: ContextKind<'_>) -> Self {
        match kind {
            ContextKind::Command { prefix } => Self::Command {
                prefix: prefix.to_owned(),
            },
            ContextKind::EnvironmentName { prefix, end } => Self::EnvironmentName {
                prefix: prefix.to_owned(),
                end,
            },
            ContextKind::Delimiter { prefix } => Self::Delimiter {
                prefix: prefix.to_owned(),
            },
            ContextKind::Script { operator } => Self::Script { operator },
            ContextKind::Selection { text } => Self::Selection {
                text: text.to_owned(),
            },
            ContextKind::Other => Self::Other,
        }
    }

    fn view(&self) -> ContextKind<'_> {
        match self {
            Self::Command { prefix } => ContextKind::Command { prefix },
            Self::EnvironmentName { prefix, end } => {
                ContextKind::EnvironmentName { prefix, end: *end }
            }
            Self::Delimiter { prefix } => ContextKind::Delimiter { prefix },
            Self::Script { operator } => ContextKind::Script {
                operator: *operator,
            },
            Self::Selection { text } => ContextKind::Selection { text },
            Self::Other => ContextKind::Other,
        }
    }
}

/// What stands at the cursor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ContextKind<'a> {
    /// A command being typed.
    Command {
        /// The typed part, with the `\`.
        prefix: &'a str,
    },
    /// The name in `\begin{` or `\end{`.
    EnvironmentName {
        /// The typed part.
        prefix: &'a str,
        /// Whether it follows `\end`.
        end: bool,
    },
    /// A place where a delimiter belongs.
    Delimiter {
        /// The typed part.
        prefix: &'a str,
    },
    /// A `^` or `_` that waits for its operand.
    Script {
        /// `^` or `_`.
        operator: char,
    },
    /// A selection that is not a command.
    Selection {
        /// The selected text.
        text: &'a str,
    },
    /// Anything else.
    Other,
}

/// A completion that a provider proposes. All offsets are bytes.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Proposal {
    /// The range of the source it replaces.
    pub replace: Span,
    /// What replaces it.
    pub new_text: String,
    /// The places to fill in, as byte offsets into `new_text`.
    pub tab_stops: Vec<TabStop>,
    /// The default is [`CandidateKind::Command`].
    pub kind: CandidateKind,
    /// Where it comes from.
    pub source: CandidateSource,
    /// The provider's own, from 0 to 1. The default is 0.
    pub confidence: f32,
    /// What a list shows, if not the default.
    pub label: Option<String>,
    /// A short description.
    pub detail: Option<String>,
    /// A payload that the candidate passes through.
    pub data: Option<String>,
}

impl Proposal {
    /// A proposal to replace `replace` with `new_text`.
    #[must_use]
    pub fn new(replace: Span, new_text: impl Into<String>, source: CandidateSource) -> Self {
        Self {
            replace,
            new_text: new_text.into(),
            tab_stops: Vec::new(),
            kind: CandidateKind::Command,
            source,
            confidence: 0.0,
            label: None,
            detail: None,
            data: None,
        }
    }

    /// Sets [`tab_stops`](Self::tab_stops).
    #[must_use]
    pub fn with_tab_stops(mut self, tab_stops: Vec<TabStop>) -> Self {
        self.tab_stops = tab_stops;
        self
    }

    /// Sets [`kind`](Self::kind).
    #[must_use]
    pub fn with_kind(mut self, kind: CandidateKind) -> Self {
        self.kind = kind;
        self
    }

    /// Sets [`confidence`](Self::confidence).
    #[must_use]
    pub fn with_confidence(mut self, confidence: f32) -> Self {
        self.confidence = confidence;
        self
    }

    /// Sets [`label`](Self::label).
    #[must_use]
    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Sets [`detail`](Self::detail).
    #[must_use]
    pub fn with_detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// Sets [`data`](Self::data).
    #[must_use]
    pub fn with_data(mut self, data: impl Into<String>) -> Self {
        self.data = Some(data.into());
        self
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Candidate, CandidateKind, CandidateSource, ContextKind, OwnedKind, TabStop, TextEdit,
    };
    use crate::{PositionEncoding, Span};

    fn candidate(new_text: &str, stops: &[(u8, u32, u32)]) -> Candidate {
        Candidate {
            label: "label".to_owned(),
            filter_text: "filter".to_owned(),
            kind: CandidateKind::Snippet,
            source: CandidateSource::HostMacro,
            edit: TextEdit {
                range: Span { start: 0, end: 3 },
                new_text: new_text.to_owned(),
            },
            tab_stops: stops
                .iter()
                .map(|&(index, start, end)| TabStop {
                    index,
                    range: Span { start, end },
                })
                .collect(),
            score: 0.5,
            detail: String::new(),
            data: None,
        }
    }

    #[test]
    fn lsp_snippets_escape_and_number_their_stops() {
        let utf8 = PositionEncoding::Utf8;
        let plain = candidate("\\{$x}", &[]);
        assert_eq!(plain.lsp_snippet(utf8), "\\\\{\\$x\\}");
        let frac = candidate("\\dfrac{}{}", &[(1, 7, 7), (2, 9, 9)]);
        assert_eq!(frac.lsp_snippet(utf8), "\\\\dfrac{$1\\}{$2\\}");
        let filler = candidate("\\hspace{1em}", &[(1, 8, 11)]);
        assert_eq!(filler.lsp_snippet(utf8), "\\\\hspace{${1:1em}\\}");
        // The visit order need not be the text order.
        let swapped = candidate("ab", &[(1, 2, 2), (2, 0, 1)]);
        assert_eq!(swapped.lsp_snippet(utf8), "${2:a}b$1");
    }

    #[test]
    fn lsp_snippets_brace_an_empty_stop_before_a_digit() {
        // `$12` would be stop 12.
        let digit = candidate("x2", &[(1, 1, 1)]);
        assert_eq!(digit.lsp_snippet(PositionEncoding::Utf8), "x${1}2");
    }

    #[test]
    fn lsp_snippets_leave_out_bad_stops() {
        let utf8 = PositionEncoding::Utf8;
        let overlapping = candidate("abcd", &[(1, 0, 3), (2, 1, 2)]);
        assert_eq!(overlapping.lsp_snippet(utf8), "${1:abc}d");
        let outside = candidate("ab", &[(1, 99, 99), (2, 1, 99)]);
        assert_eq!(outside.lsp_snippet(utf8), "ab");
        let reversed = candidate("ab", &[(1, 2, 1)]);
        assert_eq!(reversed.lsp_snippet(utf8), "ab");
        // Between the two surrogates of U+1D465.
        let inside = candidate("\u{1d465}", &[(1, 1, 1)]);
        assert_eq!(inside.lsp_snippet(PositionEncoding::Utf16), "\u{1d465}");
    }

    #[test]
    fn lsp_snippets_count_in_the_given_encoding() {
        let astral = candidate("\u{1d465}{}", &[(1, 3, 3)]);
        assert_eq!(
            astral.lsp_snippet(PositionEncoding::Utf16),
            "\u{1d465}{$1\\}"
        );
    }

    #[test]
    fn owned_kinds_borrow_back() {
        let owned = OwnedKind::EnvironmentName {
            prefix: "al".to_owned(),
            end: true,
        };
        let borrowed = ContextKind::EnvironmentName {
            prefix: "al",
            end: true,
        };
        assert_eq!(owned.view(), borrowed);
        assert_eq!(OwnedKind::Other.view(), ContextKind::Other);
    }

    #[cfg(feature = "serde")]
    #[test]
    fn serde_round_trips_with_camel_case_names() {
        use super::{CompletionRequest, CompletionResponse, TriggerKind};
        use crate::{CheckRequest, Engine, EngineConfig, Macro, MathMode, Strictness};

        fn json<T: serde::Serialize>(value: &T) -> String {
            serde_json::to_string(value).unwrap_or_else(|e| panic!("{e}"))
        }
        fn read<T: serde::de::DeserializeOwned>(text: &str) -> T {
            serde_json::from_str(text).unwrap_or_else(|e| panic!("{e}: {text}"))
        }

        let response = CompletionResponse {
            candidates: vec![candidate("\\sqrt{}", &[(1, 6, 6)])],
            close: None,
            replace: Span { start: 0, end: 3 },
            preselect: true,
            is_incomplete: true,
        };
        let text = json(&response);
        for name in ["isIncomplete", "filterText", "tabStops", "newText"] {
            assert!(text.contains(name), "{name}: {text}");
        }
        assert!(text.contains("\"kind\":\"snippet\",\"source\":\"hostMacro\""));
        assert_eq!(read::<CompletionResponse>(&text), response);

        let request: CompletionRequest<'_> =
            read(r#"{"source":"x","selection":{"start":1,"end":1}}"#);
        assert_eq!(request.max_candidates, 5);
        let request = request
            .with_encoding(PositionEncoding::Utf16)
            .with_mode(MathMode::Display)
            .with_trigger(TriggerKind::Invoked)
            .with_macros(vec![Macro::new("\\a", "x")]);
        let text = json(&request);
        for name in [
            r#""utf16""#,
            r#""display""#,
            r#""invoked""#,
            "maxCandidates",
        ] {
            assert!(text.contains(name), "{name}: {text}");
        }
        assert_eq!(json(&read::<CompletionRequest<'_>>(&text)), text);

        // A host may leave `parameters` out; a given one is kept.
        let request: CompletionRequest<'_> = read(concat!(
            r##"{"source":"x","selection":{"start":1,"end":1},"macros":["##,
            r##"{"name":"\\pair","expansion":"(#1, #2)"},"##,
            r##"{"name":"\\RR","expansion":"\\mathbb{R}","parameters":3}]}"##,
        ));
        assert_eq!(request.macros[0], Macro::new("\\pair", "(#1, #2)"));
        assert_eq!(request.macros[1].parameters, 3);

        assert_eq!(json(&Strictness::Error), r#""error""#);
        let engine = Engine::new(EngineConfig::default()).unwrap_or_else(|e| panic!("{e}"));
        let checked = engine.check(&CheckRequest::new("{"));
        let checked = checked.unwrap_or_else(|e| panic!("{e}"));
        let text = json(&checked);
        assert!(text.contains(r#""kind":"unclosed""#), "{text}");
        let again: crate::CheckResult = read(&text);
        assert_eq!(again.diagnostics, checked.diagnostics);
        let analysis = engine.analyze(&super::AnalyzeRequest::new("\\left(", 6));
        let analysis = analysis.unwrap_or_else(|e| panic!("{e}"));
        let closers = analysis.closers();
        assert_eq!(read::<crate::grammar::Closers>(&json(&closers)), closers);
        for open in analysis.state.open_constructs() {
            assert_eq!(read::<crate::grammar::OpenConstruct>(&json(&open)), open);
        }
    }
}
