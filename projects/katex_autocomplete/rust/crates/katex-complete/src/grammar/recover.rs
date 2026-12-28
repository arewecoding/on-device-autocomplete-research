//! Error tolerance (design section 6): a terminal that `check` refuses is
//! recorded, and reading goes on after it.
//!
//! One mistake should give one diagnostic, on what was typed wrong
//! (`docs/rust-checker-design.md`, sections 3.2 and 6). The grammar state
//! keeps no positions, so [`Recovery`] remembers where the constructs that a
//! diagnostic can point back to began.

use std::mem::discriminant;

use katex_catalog::MacroBody;

use super::args::{self, Carried};
use super::check::{end_literal, is_value, literal_accepting, push_literal};
use super::literal::Step;
use super::state::Tx;
use super::types::{Ctx, DefStage, Diagnostic, End, Frame, Literal, Meaning, StateFlags};
use super::{ErrorKind, GrammarState, apply::apply, defs, env, expr, macros};
use crate::{Span, Terminal};

/// Reads terminals and collects what is wrong with them.
pub(super) struct Recovery {
    pub(super) state: GrammarState,
    /// With spans in bytes.
    pub(super) diagnostics: Vec<Diagnostic>,
    /// The `\verb` that was last left open.
    pub(super) verb: Option<Span>,
    /// What is being passed over.
    skip: Option<Skip>,
    /// The `^` or `_` whose operand is on top.
    script: Option<Span>,
    /// The literal on top, once something of it has been read.
    literal: Option<Argument>,
    /// Where the last `\begin` or `\end` began.
    command: Option<u32>,
    /// The depth of the stack at each wrong `\begin` that waits for its
    /// `\end`.
    wrong: Vec<usize>,
    /// Whether the input is a whole formula. Then what `KaTeX` says only
    /// after it has read on is held back.
    whole: bool,
    /// The `{`s that stand where a delimiter belongs. `KaTeX` parses the
    /// group before it refuses it.
    delimiters: Vec<Group>,
    /// How many diagnostics are for what only this grammar refuses.
    limits: usize,
    /// The depth of the innermost braces when a closer that they hold back was
    /// reported. No other is while they are open.
    held: Option<usize>,
    /// The depth of the style argument of `\genfrac` in which something was
    /// reported. Nothing else in it is.
    style: Option<usize>,
    /// The `\tag` of an inline formula whose argument has not come.
    pub(super) tag: Option<Span>,
    /// Whether that `\tag` has had its `*`.
    starred: bool,
    /// Errors that `KaTeX` raises after parsing: `\tag` in inline math.
    pub(super) late: Vec<Diagnostic>,
    /// The depth of the stack up to the innermost braces around a refused
    /// command that may take input, until a `}` closes them. The least, if
    /// there are several, and [`UNCOUNTED`] where there are none or once the
    /// braces cannot be told apart.
    pub(super) owner: Option<usize>,
}

/// The [`owner`](Recovery::owner) that no `}` lifts, the depth of the formula
/// itself. It stands where no braces are around the refusal, and also where a
/// later `}` may seem to close what it does not: after a `{` that was lost, and
/// after a refusal inside a macro call or a definition, which have braces that
/// no frame stands for, or of a name that [stands for a token](unread_name).
const UNCOUNTED: usize = 1;

/// A `{` that stands where a delimiter belongs.
#[derive(Clone, Copy)]
struct Group {
    /// The depth of the stack with its group.
    depth: usize,
    span: Span,
    /// How many diagnostics there were, and limits among them.
    diagnostics: usize,
    limits: usize,
}

/// How an argument is delimited.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Delimiter {
    Brace,
    Bracket,
}

/// Where the literal on top began and how far it has been read.
#[derive(Clone, Copy)]
struct Argument {
    start: u32,
    /// The end of its last token.
    end: u32,
    /// `None` if it has no braces or brackets.
    delimiter: Option<Delimiter>,
    /// The braces open inside it.
    depth: u32,
    /// Whether its last token is a letter.
    letter: bool,
}

/// What to do when what is passed over ends.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Finish {
    /// The literal on top counts as read.
    Literal,
    /// The command on top has had the argument.
    Argument,
    /// Nothing: it was the name after the `\end` of a wrong environment.
    Nothing,
}

#[derive(Clone, Copy)]
enum Skip {
    /// The rest of an argument, to the brace or bracket that closes it.
    Group {
        delimiter: Delimiter,
        depth: u32,
        finish: Finish,
        /// The diagnostic whose span grows to the closer.
        anchored: Option<usize>,
        /// Whether the span stops before the closer.
        inner: bool,
    },
    /// The braces of a name that have not begun yet.
    Name,
    /// A closer without a match right after a `^` or `_` that was refused as
    /// an argument: what it closes is part of the same mistake.
    Stray,
    /// The second letter of a wrong unit, which belongs to the size.
    Unit(usize),
}

/// Whether the frame is braces, which a `}` closes.
fn braces(frame: &Frame) -> bool {
    matches!(frame, Frame::Expr(e)
        if matches!(e.end, End::Argument | End::Group { bgroup: false }))
}

/// Whether a macro call or a definition is being read.
fn inside_call(state: &GrammarState) -> bool {
    state.splice_len > 0 || matches!(state.stack.last(), Some(Frame::Def(_)))
}

/// Whether `terminal` has a meaning from `\let` or a definition that cannot be
/// read. It may stand for `\bgroup` or `$`, and then a later `}` closes what it
/// opened and not the braces around it.
fn unread_name(state: &GrammarState, terminal: Terminal<'_>) -> bool {
    let defs = state.defs.as_deref().map_or(&[][..], Vec::as_slice);
    macros::find(defs, &state.grammar.macros, u16::MAX, terminal).is_some_and(
        |(_, meaning)| !matches!(meaning, Meaning::Macro(definition) if definition.usable),
    )
}

/// Whether the refused `terminal` may be a command that reads what follows it:
/// one that takes arguments or looks at the next token, a macro of the host, of
/// the formula or of `KaTeX`, or anything refused where a macro call or a definition is
/// being read. What closes something is not one.
fn may_take_input(state: &GrammarState, terminal: Terminal<'_>) -> bool {
    if inside_call(state) {
        return true;
    }
    let defs = state.defs.as_deref().map_or(&[][..], Vec::as_slice);
    if macros::find(defs, &state.grammar.macros, u16::MAX, terminal).is_some() {
        return true;
    }
    let id = match terminal {
        Terminal::Command(id) => id,
        // The catalog lacks it, so only the grammar's own lists tell. What is
        // in neither is a typo.
        Terminal::Name(name) => return expr::unsupported(name) || macros::reserved(name),
        _ => return false,
    };
    let command = id.command();
    !matches!(
        command.name,
        "\\right" | "\\middle" | "\\end" | "\\egroup" | "\\)"
    ) && (!expr::supported(command)
        || !command.args.is_empty()
        || defs::kind(command.name).is_some()
        || matches!(command.macro_body, Some(MacroBody::Computed)))
}

impl Recovery {
    pub(super) fn new(state: GrammarState) -> Self {
        Self {
            state,
            diagnostics: Vec::new(),
            verb: None,
            skip: None,
            script: None,
            literal: None,
            command: None,
            wrong: Vec::new(),
            whole: false,
            delimiters: Vec::new(),
            limits: 0,
            held: None,
            style: None,
            tag: None,
            starred: false,
            late: Vec::new(),
            owner: None,
        }
    }

    /// For an input that is a whole formula and not a prefix of one.
    pub(super) fn whole(state: GrammarState) -> Self {
        Self {
            whole: true,
            ..Self::new(state)
        }
    }

    /// Whether the rest of a wrong argument is being passed over.
    pub(super) fn skipping(&self) -> bool {
        self.skip.is_some()
    }

    /// The diagnostic inside a literal whose end has not come. `KaTeX` reads
    /// the whole argument before it looks at it, so at the end of the input
    /// the error is that the literal is open.
    pub(super) fn unfinished(&self) -> Option<usize> {
        match self.skip {
            Some(Skip::Group {
                finish: Finish::Literal,
                ..
            }) => self.diagnostics.len().checked_sub(1),
            _ => None,
        }
    }

    pub(super) fn report(&mut self, span: Span, kind: ErrorKind) {
        self.diagnostics.push(Diagnostic {
            span,
            kind,
            opener: None,
        });
    }

    /// Reads one terminal of the input.
    pub(super) fn feed(&mut self, terminal: Terminal<'_>, span: Span) {
        if self.skip.is_some() && self.pass_over(terminal, span) {
            return;
        }
        if self.ends_wrong_environment(terminal) || self.is_tag(terminal) {
            return;
        }
        let open = self.state.stack.len();
        // A literal that ends before this terminal is not the next one.
        if let Some(&Frame::Literal(mut literal)) = self.state.stack.last() {
            if push_literal(&mut literal, terminal) == Ok(Step::Release) {
                self.literal = None;
            }
        }
        // The first token of `\futurelet` is read before this one. Another
        // group may be as deep afterwards, so this is not seen below.
        if let Some(depth) = self.closed_by_replay() {
            self.refuse_delimiters(depth);
        }
        let groups = (terminal == Terminal::BeginGroup).then(|| self.groups());
        if let Err(kind) = self.accept(terminal, span) {
            self.refused(terminal, span, kind);
            // Nothing was opened for it, and nothing counts it.
            if self.skip.is_none() && groups.is_some_and(|before| self.groups() <= before) {
                self.owner = Some(UNCOUNTED);
            }
        }
        let depth = self.state.stack.len();
        self.wrong.retain(|&at| at <= depth);
        self.held = self.held.filter(|&at| at <= depth);
        self.style = self.style.filter(|&at| at <= depth);
        self.refuse_delimiters(depth + 1);
        // Its arguments cannot reach past a `}` that closes braces around it.
        // Anything else that ends a list, a `$` or a `\right` say, it may have
        // taken as an argument.
        if terminal == Terminal::EndGroup {
            self.owner = self.owner.filter(|&at| at <= depth || at > open);
        }
    }

    /// How many braces are open.
    fn groups(&self) -> usize {
        self.state.stack.iter().filter(|&f| braces(f)).count()
    }

    /// Refuses the `{`s whose groups are at `depth` or deeper.
    fn refuse_delimiters(&mut self, depth: usize) {
        while let Some(&group) = self.delimiters.last() {
            if group.depth < depth {
                break;
            }
            self.delimiters.pop();
            self.refuse_delimiter(group);
        }
    }

    /// The depth of the group that the first token of `\futurelet` closes when
    /// it is read again, which is when the second one is read or the input ends.
    fn closed_by_replay(&self) -> Option<usize> {
        if self.delimiters.is_empty() {
            return None;
        }
        let Some(Frame::Def(def)) = self.state.stack.last() else {
            return None;
        };
        let first = self.state.pending.as_ref()?.first.as_ref()?.terminal()?;
        let closes = first == Terminal::EndGroup || command_name(first) == "\\egroup";
        (def.stage == DefStage::Second && closes).then(|| self.state.stack.len() - 1)
    }

    /// At the end of the input: a `{` whose group is closed only now.
    pub(super) fn end(&mut self) {
        if let Some(depth) = self.closed_by_replay() {
            self.refuse_delimiters(depth);
        }
    }

    /// Reports a `{` whose group has closed. It goes before what was found in
    /// the group if that is only this grammar's limits, which `KaTeX` passes.
    fn refuse_delimiter(&mut self, group: Group) {
        let inside = self.diagnostics.len() - group.diagnostics;
        let first = inside == self.limits - group.limits && self.skip.is_none();
        self.report(group.span, ErrorKind::InvalidDelimiter);
        if first {
            self.diagnostics[group.diagnostics..].rotate_right(1);
        }
    }

    /// Whether a refusal says only that this grammar does not follow something.
    fn is_limit(&self, terminal: Terminal<'_>, kind: ErrorKind) -> bool {
        match kind {
            // A command of the catalog.
            ErrorKind::UnknownCommand => matches!(terminal, Terminal::Command(_)),
            ErrorKind::NotAllowedAsArgument => macros::characters_redefined(&Tx::new(&self.state)),
            _ => false,
        }
    }

    /// Whether something was already reported in the style argument on top.
    /// The style is one digit, so all that is refused there is one mistake.
    fn repeats_in_style(&mut self) -> bool {
        let style =
            matches!(self.state.stack.last(), Some(Frame::Expr(e)) if e.ctx.has(Ctx::STYLE));
        let depth = self.state.stack.len();
        let repeats = style && self.style == Some(depth);
        if style {
            self.style = Some(depth);
        }
        repeats
    }

    /// Counts a `{` that was refused in an argument that `KaTeX` reads whole.
    fn count_brace(&mut self, terminal: Terminal<'_>, kind: ErrorKind) {
        if terminal == Terminal::BeginGroup
            && kind == ErrorKind::InvalidCharacter
            && self.state.stack.iter().any(scanned)
        {
            self.edit(|tx| {
                let group = End::Group { bgroup: false };
                // Too deep to open is as good as ignored.
                let _ = expr::open_group(tx, group, false);
            });
        }
    }

    /// Whether `terminal` is the argument of a refused `\tag`. A group is read
    /// as usual, so that what is wrong in it, or leaves it open, is found.
    fn is_tag(&mut self, terminal: Terminal<'_>) -> bool {
        if self.tag.is_none() {
            return false;
        }
        match terminal {
            Terminal::Space | Terminal::Comment { .. } => false,
            Terminal::Char { c: '*', marks: "" } if !self.starred => {
                self.starred = true;
                true
            }
            Terminal::BeginGroup | Terminal::EndGroup => {
                self.tag = None;
                false
            }
            _ => {
                self.tag = None;
                true
            }
        }
    }

    /// Feeds the state, which the first time or after recovery has to be
    /// remembered alike.
    fn accept(&mut self, terminal: Terminal<'_>, span: Span) -> Result<(), ErrorKind> {
        let before = self.literal_on_top();
        self.state.feed(terminal)?;
        self.note(terminal, span, before);
        Ok(())
    }

    fn literal_on_top(&self) -> Option<Literal> {
        match self.state.stack.last() {
            Some(&Frame::Literal(literal)) => Some(literal),
            _ => None,
        }
    }

    /// Remembers where things began, after an accepted terminal. `before` is
    /// the literal that was on top.
    fn note(&mut self, terminal: Terminal<'_>, span: Span, before: Option<Literal>) {
        if matches!(terminal, Terminal::OpenVerb { .. }) && self.state.open_verb.is_some() {
            self.verb = Some(span);
        }
        match self.state.stack.last() {
            Some(Frame::Script(_)) => {
                if matches!(terminal, Terminal::Sup | Terminal::Sub) {
                    self.script = Some(span);
                }
            }
            _ => self.script = None,
        }
        let name = command_name(terminal);
        let environment = matches!(name, "\\begin" | "\\end");
        if environment {
            self.command = Some(span.start);
        }
        let Some(literal) = self.literal_on_top() else {
            self.literal = None;
            return;
        };
        // Another kind of literal in the same place is what followed the
        // token that ended the old one.
        if before.is_some_and(|old| discriminant(&old) != discriminant(&literal)) {
            self.literal = None;
            return;
        }
        if environment || matches!(terminal, Terminal::Space | Terminal::Comment { .. }) {
            return;
        }
        let letter = matches!(terminal, Terminal::Char { c, .. } if c.is_ascii_lowercase());
        if let Some(argument) = &mut self.literal {
            argument.end = span.end;
            argument.letter = letter;
            match terminal {
                Terminal::BeginGroup => argument.depth += 1,
                Terminal::EndGroup => argument.depth = argument.depth.saturating_sub(1),
                _ => {}
            }
        } else {
            let delimiter = match terminal {
                Terminal::BeginGroup => Some(Delimiter::Brace),
                Terminal::Char { c: '[', marks: "" } => Some(Delimiter::Bracket),
                _ => None,
            };
            self.literal = Some(Argument {
                start: span.start,
                end: span.end,
                delimiter,
                depth: 0,
                letter,
            });
        }
    }

    /// Keeps [`owner`](Self::owner) for a refused terminal.
    fn note_owner(&mut self, terminal: Terminal<'_>) {
        if !may_take_input(&self.state, terminal) {
            return;
        }
        let depth = if inside_call(&self.state) || unread_name(&self.state, terminal) {
            UNCOUNTED
        } else {
            let innermost = self.state.stack.iter().rposition(braces);
            innermost.map_or(UNCOUNTED, |at| at + 1)
        };
        self.owner = Some(self.owner.map_or(depth, |owner| owner.min(depth)));
    }

    /// Records a refused terminal and gets the state past it.
    fn refused(&mut self, terminal: Terminal<'_>, span: Span, kind: ErrorKind) {
        // What follows a `\verb` that stayed open is read as usual.
        if self.state.open_verb.take().is_some() {
            self.report(self.verb.unwrap_or(span), ErrorKind::UnterminatedVerb);
            self.feed(terminal, span);
            return;
        }
        self.note_owner(terminal);
        // The arguments of a macro are not taken apart.
        if self.state.splice_len > 0 {
            self.report(span, kind);
            return;
        }
        // The rows and columns of a wrong environment are not errors.
        if self.wrong.last() == Some(&self.state.stack.len())
            && (terminal == Terminal::Amp
                || matches!(command_name(terminal), "\\hline" | "\\hdashline"))
        {
            return;
        }
        if self.whole
            && kind == ErrorKind::DisplayOnly
            && command_name(terminal) == "\\tag"
            && matches!(self.state.stack.last(), Some(Frame::Expr(_)))
        {
            self.tag = Some(span);
            self.starred = false;
            self.late.push(Diagnostic {
                span,
                kind,
                opener: None,
            });
            return;
        }
        // A literal that is complete ends first: the error is in what follows.
        if let Some(&Frame::Literal(literal)) = self.state.stack.last() {
            let mut after = literal;
            if is_value(literal)
                && literal_accepting(&literal)
                && push_literal(&mut after, terminal) == Ok(Step::Release)
            {
                self.finish(Finish::Literal);
                self.feed(terminal, span);
                return;
            }
        }
        match self.state.stack.last() {
            Some(Frame::Script(_))
                if ends_script(terminal) || kind == ErrorKind::UnreachableClose =>
            {
                self.no_operand(terminal, span);
            }
            Some(&Frame::Literal(literal)) => self.bad_literal(literal, terminal, span, kind),
            Some(Frame::Call(_))
                if is_literal_kind(kind)
                    && closer(terminal).is_none()
                    && terminal != Terminal::Amp =>
            {
                self.bad_argument(terminal, span, kind);
            }
            top => {
                let expression = matches!(top, Some(Frame::Expr(_)) | None);
                let definition = matches!(top, Some(Frame::Def(_)));
                let operator = matches!(top, Some(Frame::Call(_)))
                    && matches!(terminal, Terminal::Sup | Terminal::Sub);
                let script = matches!(top, Some(Frame::Script(_)));
                let matching = closer(terminal);
                if self.repeats_in_style() {
                    self.count_brace(terminal, kind);
                    return;
                }
                // A closer that ends something further down.
                if let Some(matching) = matching.filter(|_| !script) {
                    if expression || self.is_open(matching) {
                        self.close(terminal, span, kind, matching);
                        return;
                    }
                }
                let group = self.whole
                    && kind == ErrorKind::InvalidDelimiter
                    && terminal == Terminal::BeginGroup;
                if !group {
                    self.limits += usize::from(self.is_limit(terminal, kind));
                    self.report(span, kind);
                }
                if expression {
                    self.count_brace(terminal, kind);
                    return;
                }
                // The construct is given up. What it refused may still be fine
                // without it, and is not reported twice. A definition only
                // keeps a group, so that its `}` has a match.
                self.drop_frame();
                if operator {
                    // Read again, it would want an operand of its own.
                    self.drop_operands();
                    self.skip = Some(Skip::Stray);
                } else if matching.is_some_and(|m| !self.is_open(m)) {
                    // Nothing is left that would take an operand either.
                    self.drop_operands();
                } else if !definition || terminal == Terminal::BeginGroup {
                    self.read_again(terminal, span, kind, group);
                }
            }
        }
    }

    /// Reads a refused terminal once more, without the construct that refused
    /// it. `group` says that it is a `{` whose report waits for its `}`.
    fn read_again(&mut self, terminal: Terminal<'_>, span: Span, kind: ErrorKind, group: bool) {
        let accepted = self.accept(terminal, span).is_ok();
        if group && accepted {
            self.delimiters.push(Group {
                depth: self.state.stack.len(),
                span,
                diagnostics: self.diagnostics.len(),
                limits: self.limits,
            });
        } else if group {
            self.report(span, kind);
        }
    }

    /// Whether a list that `matching` closes is open.
    fn is_open(&self, matching: fn(End) -> bool) -> bool {
        self.state
            .stack
            .iter()
            .any(|frame| matches!(frame, Frame::Expr(e) if matching(e.end)))
    }

    /// `^` or `_` with nothing it can take: one diagnostic, on the operator.
    fn no_operand(&mut self, terminal: Terminal<'_>, span: Span) {
        let operator = self.script.take().unwrap_or(span);
        self.report(operator, ErrorKind::MissingArgument);
        self.drop_frame();
        match terminal {
            // It still ends the group. What that leaves open is not reported:
            // the operator is the one error.
            _ if closer(terminal).is_some_and(|m| self.is_open(m)) => {
                let reported = self.diagnostics.len();
                self.feed(terminal, span);
                self.diagnostics.truncate(reported);
            }
            // The `&` of a row, and the `]` of the option around the script.
            Terminal::Amp | Terminal::Char { c: ']', marks: "" } => {
                let _ = self.accept(terminal, span);
            }
            // A second operator would want an operand of its own.
            _ => {}
        }
    }

    /// A terminal that the literal on top cannot take.
    fn bad_literal(
        &mut self,
        literal: Literal,
        terminal: Terminal<'_>,
        span: Span,
        kind: ErrorKind,
    ) {
        let argument = self.literal;
        // Where the diagnostic begins, if it covers more than the token.
        // `KaTeX` parses a name before it looks it up, so it points at what
        // cannot be in one.
        let text = match terminal {
            Terminal::Char { c, .. } => c != '$',
            Terminal::Space => true,
            // It only ends a name that has a `{`.
            Terminal::EndGroup => argument.is_some(),
            _ => false,
        };
        let (start, kind) = match literal {
            Literal::End(_) => (
                self.command.filter(|_| text),
                ErrorKind::EnvironmentMismatch,
            ),
            Literal::Begin(_) if kind == ErrorKind::DisplayOnly => (self.command, kind),
            Literal::Begin(_) => (argument.map(|a| a.start).filter(|_| text), kind),
            Literal::Color(_) | Literal::Size(_) | Literal::Number(_) => {
                (argument.map(|a| a.start), kind)
            }
            _ => (None, kind),
        };
        let delimiter = argument.and_then(|a| a.delimiter);
        // `\hspace` is a macro, so `KaTeX` points inside its braces.
        let inner = delimiter.is_some() && start.is_some() && self.is_hspace();
        let start = start.map(|start| start + u32::from(inner));
        // A closer after an unbraced argument is not part of it.
        let part = delimiter.is_some() || matches!(terminal, Terminal::Char { .. });
        let end = match argument {
            Some(argument) if !part || inner && terminal == Terminal::EndGroup => argument.end,
            _ => span.end,
        };
        // With nothing inside the braces, the closing one is pointed at.
        let end = if start.is_some_and(|start| end <= start) {
            span.end
        } else {
            end
        };
        let anchored = start.is_some();
        self.report(
            Span {
                start: start.unwrap_or(span.start),
                end: if anchored { end } else { span.end },
            },
            kind,
        );
        let index = self.diagnostics.len() - 1;
        if let (Some(delimiter), Some(argument)) = (delimiter, argument) {
            self.skip = Some(Skip::Group {
                delimiter,
                depth: argument.depth,
                finish: Finish::Literal,
                anchored: anchored.then_some(index),
                inner,
            });
            self.pass_over(terminal, span);
            return;
        }
        let depth = self.state.stack.len();
        self.finish(Finish::Literal);
        // What is left of a wrong value would be read as the command's next
        // argument, so the command is given up.
        if is_value(literal)
            && self.state.stack.len() + 1 == depth
            && matches!(self.state.stack.last(), Some(Frame::Call(_)))
        {
            self.drop_frame();
        }
        match terminal {
            // The diagnostic is enough for a closer with no match.
            _ if closer(terminal).is_some_and(|m| !self.is_open(m)) => {}
            Terminal::Char { c, .. } => {
                let second = argument.is_some_and(|a| a.letter);
                if matches!(literal, Literal::Size(_)) && c.is_ascii_lowercase() && !second {
                    self.skip = Some(Skip::Unit(index));
                }
            }
            _ => self.feed(terminal, span),
        }
    }

    /// Whether the literal on top is the size of `\hspace`.
    fn is_hspace(&self) -> bool {
        let below = self.state.stack.len().checked_sub(2);
        matches!(below.and_then(|i| self.state.stack.get(i)), Some(&Frame::Call(call))
            if args::callee(call).is_some_and(|id| id.command().name == "\\hspace"))
    }

    /// A terminal that cannot begin the colour, size or number that the
    /// command on top needs.
    fn bad_argument(&mut self, terminal: Terminal<'_>, span: Span, kind: ErrorKind) {
        self.report(span, kind);
        if terminal == Terminal::BeginGroup {
            self.skip = Some(Skip::Group {
                delimiter: Delimiter::Brace,
                depth: 0,
                finish: Finish::Argument,
                anchored: Some(self.diagnostics.len() - 1),
                inner: false,
            });
        } else {
            self.finish(Finish::Argument);
        }
    }

    /// Whether `terminal` belongs to what is being passed over.
    fn pass_over(&mut self, terminal: Terminal<'_>, span: Span) -> bool {
        match self.skip.take() {
            None => return false,
            Some(Skip::Stray) => {
                if matches!(terminal, Terminal::Space | Terminal::Comment { .. }) {
                    self.skip = Some(Skip::Stray);
                    return false;
                }
                return closer(terminal).is_some_and(|m| !self.is_open(m));
            }
            Some(Skip::Unit(index)) => {
                let letter = matches!(terminal, Terminal::Char { c, .. } if c.is_ascii_lowercase());
                if letter {
                    self.extend(index, span);
                }
                return letter;
            }
            Some(Skip::Name) => match terminal {
                Terminal::Space | Terminal::Comment { .. } => self.skip = Some(Skip::Name),
                Terminal::BeginGroup => {
                    self.skip = Some(Skip::Group {
                        delimiter: Delimiter::Brace,
                        depth: 0,
                        finish: Finish::Nothing,
                        anchored: None,
                        inner: false,
                    });
                }
                _ => {}
            },
            Some(Skip::Group {
                delimiter,
                mut depth,
                finish,
                anchored,
                inner,
            }) => {
                let closes = depth == 0
                    && match delimiter {
                        Delimiter::Brace => terminal == Terminal::EndGroup,
                        Delimiter::Bracket => {
                            matches!(terminal, Terminal::Char { c: ']', marks: "" })
                        }
                    };
                if let Some(index) = anchored.filter(|_| !(inner && closes)) {
                    self.extend(index, span);
                }
                if closes {
                    self.finish(finish);
                    return true;
                }
                match terminal {
                    Terminal::BeginGroup => depth += 1,
                    Terminal::EndGroup => depth = depth.saturating_sub(1),
                    _ => {}
                }
                self.skip = Some(Skip::Group {
                    delimiter,
                    depth,
                    finish,
                    anchored,
                    inner,
                });
            }
        }
        true
    }

    fn extend(&mut self, index: usize, span: Span) {
        if let Some(diagnostic) = self.diagnostics.get_mut(index) {
            diagnostic.span.end = span.end;
        }
    }

    /// Goes on as if what was wrong had been read.
    fn finish(&mut self, finish: Finish) {
        self.literal = None;
        match (finish, self.state.stack.last()) {
            (Finish::Literal, Some(&Frame::Literal(literal))) => match literal {
                Literal::Begin(_) => {
                    self.drop_frame();
                    self.wrong.push(self.state.stack.len());
                }
                Literal::End(_) => self.edit(env::close),
                _ => self.edit(|tx| end_literal(tx, literal)),
            },
            (Finish::Argument, Some(&Frame::Call(call))) => {
                self.edit(|tx| args::advance(tx, call, Carried::default()));
            }
            _ => {}
        }
    }

    /// Changes the state as reading a terminal would.
    fn edit(&mut self, change: impl FnOnce(&mut Tx<'_>)) {
        let mut tx = Tx::new(&self.state);
        change(&mut tx);
        let action = tx.finish();
        apply(&mut self.state, &action, Terminal::Space);
    }

    /// Whether `terminal` is the `\end` of an environment whose `\begin` was
    /// wrong. Its name is passed over.
    fn ends_wrong_environment(&mut self, terminal: Terminal<'_>) -> bool {
        let Some(&depth) = self.wrong.last() else {
            return false;
        };
        // An environment opened since then takes the `\end` itself. Anything
        // else that is still open was part of the wrong one.
        let ends = command_name(terminal) == "\\end"
            && self.state.splice_len == 0
            && self.state.stack.get(depth..).is_some_and(|above| {
                !above
                    .iter()
                    .any(|frame| matches!(frame, Frame::Expr(e) if matches!(e.end, End::Cell(_))))
            });
        if ends {
            while self.state.stack.len() > depth {
                self.drop_frame();
            }
            self.wrong.pop();
            self.skip = Some(Skip::Name);
        }
        ends
    }

    /// A refused closer ends what it matches, or is passed over.
    fn close(
        &mut self,
        terminal: Terminal<'_>,
        span: Span,
        kind: ErrorKind,
        matching: fn(End) -> bool,
    ) {
        let found = self
            .state
            .stack
            .iter()
            .rposition(|frame| matches!(frame, Frame::Expr(e) if matching(e.end)));
        // `KaTeX` reads a whole argument by its braces before it parses it, so
        // no other closer ends a brace or bracket of one, or inside one.
        let braced = |frame: &Frame| {
            scanned(frame)
                || matches!(frame, Frame::Expr(e) if matches!(e.end, End::Group { bgroup: false }))
        };
        let held = terminal != Terminal::EndGroup
            && self.state.stack.iter().any(scanned)
            && found.is_some_and(|index| self.state.stack.iter().skip(index + 1).any(braced));
        match found {
            _ if held => {
                if self.held.is_none() {
                    self.held = self.state.stack.iter().rposition(braced).map(|i| i + 1);
                    self.report(span, kind);
                }
            }
            Some(index) if index + 1 < self.state.stack.len() => {
                // The frame on top refused the closer, and says why.
                let mut refused = is_literal_kind(kind).then_some(kind);
                while self.state.stack.len() > index + 1 {
                    let abandoned = match self.state.stack.last() {
                        Some(Frame::Expr(_)) => ErrorKind::UnmatchedCloser,
                        _ => refused.unwrap_or(ErrorKind::MissingArgument),
                    };
                    refused = None;
                    self.report(span, abandoned);
                    self.drop_frame();
                }
                if let Err(again) = self.accept(terminal, span) {
                    self.report(span, again);
                }
            }
            _ => self.report(span, kind),
        }
    }

    /// Removes the commands and scripts on top that wait for an operand.
    fn drop_operands(&mut self) {
        while matches!(
            self.state.stack.last(),
            Some(Frame::Call(_) | Frame::Script(_))
        ) {
            self.drop_frame();
        }
    }

    /// Removes the frame on top, with what it counts.
    fn drop_frame(&mut self) {
        let state = &mut self.state;
        if state.stack.len() <= 1 {
            return;
        }
        let dropped = state.stack.pop();
        let left = match dropped {
            Some(Frame::Def(_)) => {
                state.pending = None;
                false
            }
            Some(Frame::Expr(e)) => match e.end {
                End::LeftRight { .. } => true,
                // The body of `\Bra` and its kin is inside `\left ... \right`.
                End::Argument => matches!(state.stack.last(), Some(&Frame::Call(call))
                if args::callee(call).is_some_and(|id| {
                    id.command().facts.body == katex_catalog::BodyKind::Delimited
                })),
                _ => false,
            },
            _ => false,
        };
        if left {
            state.leftright_depth = state.leftright_depth.saturating_sub(1);
        }
        state.flags.0 &= !(StateFlags::AFTER_CR | StateFlags::AFTER_DOTS);
        let depth = state.stack.len();
        if let Some(defs) = &mut state.defs {
            if defs.iter().any(|b| usize::from(b.depth) >= depth) {
                std::sync::Arc::make_mut(defs).retain(|b| usize::from(b.depth) < depth);
            }
        }
        state.defs = state.defs.take().filter(|d| !d.is_empty());
    }
}

/// Whether the frame is an argument that `KaTeX` reads whole.
fn scanned(frame: &Frame) -> bool {
    matches!(frame, Frame::Expr(e) if matches!(e.end, End::Argument | End::Bracket(_)))
}

/// The name of a command, or nothing.
fn command_name(terminal: Terminal<'_>) -> &'static str {
    match terminal {
        Terminal::Command(id) => id.command().name,
        _ => "",
    }
}

/// Whether `KaTeX` blames a pending `^` or `_` when its operand would begin
/// with this: what it cannot read as the start of anything. A function such as
/// `\sin` or `\right` is blamed itself.
fn ends_script(terminal: Terminal<'_>) -> bool {
    matches!(
        terminal,
        Terminal::Amp
            | Terminal::Sup
            | Terminal::Sub
            | Terminal::Hash
            | Terminal::EndGroup
            // Refused after a `\relax`.
            | Terminal::Space
            | Terminal::Char { c: '\'', marks: "" }
    ) || matches!(
        command_name(terminal),
        "\\egroup" | "\\limits" | "\\nolimits" | "\\rq"
    )
}

/// The kinds that say what is wrong with a literal argument.
fn is_literal_kind(kind: ErrorKind) -> bool {
    matches!(
        kind,
        ErrorKind::InvalidColor | ErrorKind::InvalidSize | ErrorKind::InvalidNumber
    )
}

/// What a closing terminal can end.
fn closer(terminal: Terminal<'_>) -> Option<fn(End) -> bool> {
    let name = match terminal {
        Terminal::EndGroup => {
            return Some(|end| matches!(end, End::Group { .. } | End::Argument));
        }
        Terminal::Char { c: '$', marks: "" } => return Some(|end| end == End::Dollar),
        Terminal::Command(id) => id.command().name,
        Terminal::Name(name) => name,
        _ => return None,
    };
    Some(match name {
        "\\egroup" => |end| matches!(end, End::Group { .. }),
        "\\end" => |end| matches!(end, End::Cell(_)),
        "\\right" => |end| matches!(end, End::LeftRight { .. }),
        "\\)" => |end| end == End::Paren,
        "\\endgroup" => |end| end == End::SemiSimple,
        _ => return None,
    })
}
