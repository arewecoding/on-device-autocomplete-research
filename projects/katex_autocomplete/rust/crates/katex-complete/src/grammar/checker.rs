//! `check`: whole-formula checking (`docs/rust-checker-design.md`, section 2).
//!
//! Every token goes through the same [`Recovery`] as `analyze` uses, and
//! whatever is still open at the end of the input gets a diagnostic of its own.
//! The grammar state keeps no positions, so [`Openers`] keeps where each open
//! construct began beside it.

use std::mem::discriminant;
use std::sync::Arc;

use super::analyze::convert_diagnostics;
use super::check::{end_literal, literal_accepting, push_literal};
use super::literal::Step;
use super::recover::Recovery;
use super::state::Tx;
use super::types::{
    Def, DefStage, Diagnostic, End, Frame, Literal, MAX_SPLICES, Meaning, Phase, Splice,
    StateFlags, Tok,
};
use super::{
    Definitions, ErrorKind, Grammar, GrammarOptions, GrammarState, Macro, MacroError, Strictness,
    apply::apply,
};
use crate::{MathMode, PositionEncoding, Span, Terminal, next_token};

/// Settings for one [`check`] call.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct CheckOptions<'a> {
    /// Inline or display math.
    pub mode: MathMode,
    /// The default is `KaTeX`'s `strict: "warn"`.
    pub strictness: Strictness,
    /// The host's macros.
    pub macros: &'a [Macro],
    /// The encoding of the returned spans.
    pub encoding: PositionEncoding,
    /// Whether the formula may define macros.
    pub definitions: Definitions,
}

impl<'a> CheckOptions<'a> {
    /// Sets whether the source is inline or display math.
    #[must_use]
    pub fn with_mode(mut self, mode: MathMode) -> Self {
        self.mode = mode;
        self
    }

    /// Sets how strict the grammar is.
    #[must_use]
    pub fn with_strictness(mut self, strictness: Strictness) -> Self {
        self.strictness = strictness;
        self
    }

    /// Sets the host's macros.
    #[must_use]
    pub fn with_macros(mut self, macros: &'a [Macro]) -> Self {
        self.macros = macros;
        self
    }

    /// Sets the encoding of the returned spans.
    #[must_use]
    pub fn with_encoding(mut self, encoding: PositionEncoding) -> Self {
        self.encoding = encoding;
        self
    }

    /// Sets whether a formula may define macros.
    #[must_use]
    pub fn with_definitions(mut self, definitions: Definitions) -> Self {
        self.definitions = definitions;
        self
    }
}

/// What [`check`] found.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "camelCase")
)]
pub struct CheckResult {
    /// Errors in the input, in the order they are met, then one for each
    /// construct that is still open at the end, innermost first. `\tag` in
    /// inline math comes after these, as `KaTeX` raises it last. A `{` where a
    /// delimiter belongs is listed when its group closes, or before what was
    /// found in the group if that is only commands of the catalog or redefined
    /// characters that this library does not follow. Its other refusals in the
    /// group, such as a command inside a braced size or the expansion budget,
    /// stay first.
    /// Empty means that `KaTeX` is expected to render the source. Only the
    /// first is meant to match `KaTeX`, which stops at its first error.
    pub diagnostics: Vec<Diagnostic>,
}

impl CheckResult {
    /// Whether there is nothing wrong with the source.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.diagnostics.is_empty()
    }
}

/// Compiles the macros, then checks a whole formula. For one-off calls; see
/// [`Grammar::check`].
///
/// ```
/// use katex_complete::grammar::ErrorKind;
/// use katex_complete::{CheckOptions, check};
///
/// let result = check("\\frac{a}{b", &CheckOptions::default()).unwrap();
/// assert_eq!(result.diagnostics[0].kind, ErrorKind::Unclosed);
/// assert_eq!(result.diagnostics[0].opener.map(|o| o.start), Some(8));
/// ```
///
/// # Errors
///
/// The first macro that cannot be compiled.
pub fn check(source: &str, options: &CheckOptions<'_>) -> Result<CheckResult, MacroError> {
    let grammar = Grammar::with_options(
        options.mode,
        &GrammarOptions {
            strictness: options.strictness,
            definitions: options.definitions,
            macros: options.macros,
        },
    )?;
    Ok(grammar.check(source, options.encoding))
}

impl Grammar {
    /// The same check as [`check`] with an already compiled grammar.
    #[must_use]
    pub fn check(self: &Arc<Self>, source: &str, encoding: PositionEncoding) -> CheckResult {
        let mut recovery = Recovery::whole(self.start());
        let mut openers = Openers::new(&recovery.state);
        let mut comment = None;
        // Where the first token of `\futurelet` began.
        let mut first = 0;
        let mut at = 0;
        while let Some(token) = next_token(source, at, recovery.state.lex_mode()) {
            at = token.span.end as usize;
            let terminal = token.terminal();
            // What is passed over ends no literal.
            if !recovery.skipping() {
                openers.release(&recovery.state, terminal, token.span.start);
            }
            let reported = recovery.diagnostics.len();
            let stage = def_stage(&recovery.state);
            let replay = replayed(&recovery.state);
            recovery.feed(terminal, token.span);
            // The first token is read only now, after the second one.
            let replay = replay
                .filter(|_| recovery.diagnostics.len() == reported)
                .filter(|_| def_stage(&recovery.state) != Some(DefStage::Second))
                .map(|(depth, calls)| Replay {
                    start: first,
                    depth,
                    calls,
                });
            openers.update(
                &recovery.state,
                token.span.start,
                significant(terminal),
                replay,
            );
            if let Some((index, start)) = recovery.reopened.take() {
                openers.reopen(index, start);
            }
            if stage == Some(DefStage::First)
                && def_stage(&recovery.state) == Some(DefStage::Second)
            {
                first = token.span.start;
            }
            if terminal == (Terminal::Comment { terminated: false }) {
                comment = Some(token.span);
            }
        }
        recovery.end();
        let unfinished = recovery.unfinished();
        let mut diagnostics = recovery.diagnostics;
        if let Some(index) = unfinished {
            diagnostics.remove(index);
        }
        let tail = Tail {
            source,
            len: u32::try_from(source.len()).unwrap_or(u32::MAX),
            verb: recovery.verb,
            comment,
        };
        tail.report(recovery.state, openers, &mut diagnostics);
        if let Some(tag) = recovery.tag {
            diagnostics.push(Diagnostic {
                opener: Some(tag),
                ..tail.at_end(ErrorKind::MissingArgument, None)
            });
        }
        diagnostics.append(&mut recovery.late);
        convert_diagnostics(source, encoding, &mut diagnostics);
        CheckResult { diagnostics }
    }
}

/// Whether a token can be the first one of a literal argument. `\begin` and
/// `\end` push the literal that reads the name, but are not part of it.
fn significant(terminal: Terminal<'_>) -> bool {
    match terminal {
        Terminal::Space | Terminal::Comment { .. } => false,
        Terminal::Command(id) => !matches!(id.command().name, "\\begin" | "\\end"),
        _ => true,
    }
}

/// The stage of the definition on top.
fn def_stage(state: &GrammarState) -> Option<DefStage> {
    match state.stack.last() {
        Some(Frame::Def(def)) => Some(def.stage),
        _ => None,
    }
}

/// How many frames and calls there are once the token that `\futurelet` puts
/// back first has been read, if the next token makes it do so.
fn replayed(state: &GrammarState) -> Option<(usize, usize)> {
    if def_stage(state) != Some(DefStage::Second) {
        return None;
    }
    let first = state.pending.as_ref()?.first.as_ref()?.terminal()?;
    let mut after = state.clone();
    after.stack.pop();
    after.feed(first).ok()?;
    Some((after.stack.len(), usize::from(after.splice_len)))
}

/// What the first token of `\futurelet` opens when it is read again.
#[derive(Clone, Copy)]
struct Replay {
    /// Where that token began.
    start: u32,
    /// The depth of the stack and the number of calls after it.
    depth: usize,
    calls: usize,
}

/// The state after the literal on top has ended where it is.
fn ended(state: &GrammarState, literal: Literal) -> GrammarState {
    let mut tx = Tx::new(state);
    end_literal(&mut tx, literal);
    let action = tx.finish();
    let mut after = state.clone();
    apply(&mut after, &action, Terminal::Space);
    after
}

/// Whether `new`, at the same depth as `old`, is the same construct.
fn same_construct(old: Frame, new: Frame) -> bool {
    match (old, new) {
        // A cell advance keeps the environment.
        (Frame::Expr(a), Frame::Expr(b)) => match (a.end, b.end) {
            (End::Cell(a), End::Cell(b)) => a.env == b.env,
            (a, b) => discriminant(&a) == discriminant(&b),
        },
        (Frame::Call(a), Frame::Call(b)) => a.callee == b.callee,
        (Frame::Script(a), Frame::Script(b)) => a == b,
        (Frame::Def(_), Frame::Def(_)) => true,
        (Frame::Literal(a), Frame::Literal(b)) => {
            discriminant(&a) == discriminant(&b)
                || matches!((a, b), (Literal::Begin(_), Literal::Preamble { .. }))
        }
        // `\left`'s call becomes its list.
        (Frame::Call(_), Frame::Expr(e)) => matches!(e.end, End::LeftRight { .. }),
        // The name of `\begin`, or its argument, becomes the first cell.
        (Frame::Literal(Literal::Begin(_) | Literal::Preamble { .. }), Frame::Expr(e)) => {
            matches!(e.end, End::Cell(_))
        }
        _ => false,
    }
}

/// Where a call of a macro began.
#[derive(Clone, Copy, Default)]
struct Call {
    splice: Splice,
    command: u32,
    /// The `{` of the argument that is being read.
    brace: Option<u32>,
}

/// Byte offsets of the tokens that opened what the state has open.
struct Openers {
    /// The stack as it was last seen, and an offset for each of its frames.
    stack: Vec<Frame>,
    offsets: Vec<u32>,
    calls: [Call; MAX_SPLICES],
    call_count: usize,
    /// Where the literal on top began: its brace, if it has one.
    literal: Option<u32>,
}

impl Openers {
    fn new(state: &GrammarState) -> Self {
        Self {
            stack: state.stack.clone(),
            offsets: vec![0; state.stack.len()],
            calls: [Call::default(); MAX_SPLICES],
            call_count: 0,
            literal: None,
        }
    }

    /// The braces at `index` are those of a `\big` command that were given
    /// up, so they began before the token that did so.
    fn reopen(&mut self, index: usize, start: u32) {
        let braces = matches!(self.stack.get(index), Some(Frame::Expr(e))
            if e.end == (End::Group { bgroup: false }));
        if let Some(offset) = self.offsets.get_mut(index).filter(|_| braces) {
            *offset = start;
        }
    }

    /// A literal that ends before `terminal` ends first, so that what the token
    /// then opens is not taken for the construct that the literal was in.
    fn release(&mut self, state: &GrammarState, terminal: Terminal<'_>, start: u32) {
        let Some(&Frame::Literal(literal)) = state.stack.last() else {
            return;
        };
        let mut after = literal;
        if push_literal(&mut after, terminal) == Ok(Step::Release) && state.permits(terminal) {
            self.update(&ended(state, literal), start, false, None);
        }
    }

    /// Follows the state after the token at `start`.
    fn update(
        &mut self,
        state: &GrammarState,
        start: u32,
        significant: bool,
        replay: Option<Replay>,
    ) {
        let mut kept = 0;
        while let (Some(&old), Some(&new)) = (self.stack.get(kept), state.stack.get(kept)) {
            if !same_construct(old, new) {
                break;
            }
            kept += 1;
        }
        self.offsets.truncate(kept);
        self.offsets.resize(state.stack.len(), start);
        if let Some(replay) = replay {
            for offset in self.offsets.iter_mut().take(replay.depth).skip(kept) {
                *offset = replay.start;
            }
        }

        let top = state.stack.len().saturating_sub(1);
        if let Some(&new @ Frame::Literal(literal)) = state.stack.last() {
            let old = self.stack.get(top).copied();
            // Another literal in the same place is what followed the token that
            // ended the old one, as the argument of `array` follows its name.
            let replaced = self.stack.len() == state.stack.len()
                && matches!(old, Some(Frame::Literal(a)) if discriminant(&a) != discriminant(&literal));
            let same = self.stack.len() == state.stack.len()
                && kept > top
                && matches!(old, Some(Frame::Literal(a)) if discriminant(&a) == discriminant(&literal));
            if !same {
                self.literal = None;
            }
            if self.literal.is_none() && significant && !replaced && (!same || old != Some(new)) {
                self.literal = Some(start);
            }
        } else {
            self.literal = None;
        }
        // What the rest of a macro body opens, once the last argument has been
        // read, is opened by the use of the macro. None of its text is in the
        // source, so a literal it leaves open has not begun there.
        if let Some(call) = self.finished(state) {
            for offset in self.offsets.iter_mut().skip(kept) {
                *offset = call.command;
            }
            self.literal = None;
        }
        self.stack.clear();
        self.stack.extend_from_slice(&state.stack);

        let splices = state.splices();
        for (index, (call, &splice)) in self.calls.iter_mut().zip(splices).enumerate() {
            let known = index < self.call_count && call.splice.definition == splice.definition;
            if !known {
                call.command = match replay {
                    Some(replay) if index < replay.calls => replay.start,
                    _ => start,
                };
                call.brace = None;
            }
            if splice.phase != Phase::Braced {
                call.brace = None;
            } else if !known
                || call.splice.phase != Phase::Braced
                || call.splice.param != splice.param
            {
                call.brace = Some(start);
            }
            call.splice = splice;
        }
        self.call_count = splices.len();
    }

    /// The outermost call that this token ended, unless what is new after it
    /// comes from the token itself.
    fn finished(&self, state: &GrammarState) -> Option<Call> {
        let ended = self.calls.get(..self.call_count)?;
        let &call = ended.get(state.splices().len())?;
        // A token that is the whole last argument, with no body after it.
        let splice = call.splice;
        let alone = splice.phase == Phase::Start
            && matches!(
                state.binding(splice.definition).map(|b| &b.meaning),
                Some(Meaning::Macro(m)) if m.body.last() == Some(&Tok::Param(splice.param + 1))
            );
        (!alone).then_some(call)
    }
}

/// What the diagnostics at the end of the input need.
struct Tail<'a> {
    source: &'a str,
    len: u32,
    /// The `\verb` that has no end.
    verb: Option<Span>,
    /// The comment that has no end.
    comment: Option<Span>,
}

impl Tail<'_> {
    /// The span of the token at `start`.
    fn token(&self, start: u32) -> Span {
        next_token(self.source, start as usize, false).map_or(
            Span {
                start,
                end: self.len,
            },
            |token| token.span,
        )
    }

    /// An end diagnostic: the span `len..len` and where the construct began.
    fn at_end(&self, kind: ErrorKind, opener: Option<u32>) -> Diagnostic {
        Diagnostic {
            span: Span {
                start: self.len,
                end: self.len,
            },
            kind,
            opener: opener.map(|start| self.token(start)),
        }
    }

    /// One diagnostic for each construct that is still open, innermost first.
    fn report(
        &self,
        mut state: GrammarState,
        mut openers: Openers,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        let plain = |span, kind| Diagnostic {
            span,
            kind,
            opener: None,
        };
        if let (Some(_), Some(span)) = (state.open_verb, self.verb) {
            diagnostics.push(plain(span, ErrorKind::UnterminatedVerb));
        }
        if state.flags.has(StateFlags::OPEN_COMMENT)
            && state.grammar.strictness == Strictness::Error
        {
            if let Some(span) = self.comment {
                diagnostics.push(plain(span, ErrorKind::UnterminatedComment));
            }
        }
        if state.is_complete() {
            return;
        }
        // A literal that is complete as it is ends with the input.
        if let Some(&Frame::Literal(literal)) = state.stack.last() {
            if literal_accepting(&literal) {
                state = ended(&state, literal);
                openers.update(&state, self.len, false, None);
            }
        }
        // The order of `open_constructs`: a call of a macro stands between the
        // list its argument is read in and what the argument has opened.
        let mut calls = openers
            .calls
            .get(..openers.call_count)
            .unwrap_or_default()
            .iter()
            .rev()
            .peekable();
        for index in (0..state.stack.len()).rev() {
            while let Some(call) = calls.next_if(|call| {
                let read = matches!(call.splice.phase, Phase::Braced | Phase::Delimited);
                !read || usize::from(call.splice.floor) > index
            }) {
                diagnostics.push(self.call(call));
            }
            diagnostics.extend(self.frame(&state, &openers, index));
        }
        diagnostics.extend(calls.map(|call| self.call(call)));
        if diagnostics.is_empty() {
            debug_assert!(false, "incomplete without a cause: {:?}", state.stack);
            diagnostics.push(self.at_end(ErrorKind::Unclosed, None));
        }
    }

    fn call(&self, call: &Call) -> Diagnostic {
        match call.brace {
            Some(brace) => self.at_end(ErrorKind::Unclosed, Some(brace)),
            None => self.at_end(ErrorKind::MissingArgument, Some(call.command)),
        }
    }

    /// The diagnostic of the frame at `index`, if it is a construct of its own.
    fn frame(&self, state: &GrammarState, openers: &Openers, index: usize) -> Option<Diagnostic> {
        let frame = *state.stack.get(index)?;
        let offset = *openers.offsets.get(index)?;
        // A command or script whose operand is open is part of it.
        let top = index + 1 == state.stack.len()
            && !state.splices().iter().any(|s| usize::from(s.base) > index);
        match frame {
            Frame::Expr(e) => {
                (e.end != End::Eof).then(|| self.at_end(ErrorKind::Unclosed, Some(offset)))
            }
            Frame::Call(_) => top.then(|| self.at_end(ErrorKind::MissingArgument, Some(offset))),
            Frame::Script(_) => top.then(|| Diagnostic {
                span: self.token(offset),
                kind: ErrorKind::MissingArgument,
                opener: None,
            }),
            Frame::Def(Def { stage, .. }) => {
                // These take the end of the input.
                let takes_end = matches!(
                    stage,
                    DefStage::LetTarget
                        | DefStage::LetValue
                        | DefStage::LetSpace
                        | DefStage::First
                        | DefStage::Token
                );
                (!takes_end).then(|| self.at_end(ErrorKind::MissingArgument, Some(offset)))
            }
            Frame::Literal(literal) => {
                // The command that the literal is an argument of.
                let command = match index.checked_sub(1).and_then(|i| state.stack.get(i)) {
                    Some(Frame::Call(_)) => openers.offsets.get(index - 1).copied(),
                    _ => Some(offset),
                };
                Some(self.literal(literal, openers.literal, command))
            }
        }
    }

    /// An unfinished literal that began at `start`, if anything of it is there.
    fn literal(&self, literal: Literal, start: Option<u32>, command: Option<u32>) -> Diagnostic {
        let short = self.at_end(ErrorKind::MissingArgument, command);
        let Some(start) = start else {
            return short;
        };
        let braced = self
            .source
            .get(start as usize..)
            .is_some_and(|rest| rest.starts_with(['{', '[']));
        if braced {
            return self.at_end(ErrorKind::Unclosed, Some(start));
        }
        let kind = match literal {
            Literal::Size(_) | Literal::Tmspace(_) => ErrorKind::InvalidSize,
            Literal::Number(_) => ErrorKind::InvalidNumber,
            Literal::Color(_) => ErrorKind::InvalidColor,
            _ => return short,
        };
        Diagnostic {
            span: Span {
                start,
                end: self.len,
            },
            kind,
            opener: None,
        }
    }
}
