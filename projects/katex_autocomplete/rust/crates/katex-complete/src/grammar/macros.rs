//! Host macros and definitions in use (design section 2).
//!
//! A use is spliced through the machine token by token, as `KaTeX` splices it
//! into its input. A macro with parameters is streamed the same way: the body
//! up to `#1` is read when its name is, what the user types as the argument is
//! read where `#1` stands, and the body goes on after it. That is exact as
//! long as each parameter stands at most once and in order, in a list; other
//! macros are accepted as definitions and refused when used.

use std::sync::Arc;

use super::state::Tx;
use super::types::{
    Binding, Definition, End, Expr, Frame, Key, Literal, Meaning, Phase, Reject, Splice, Tok,
};
use super::{
    ErrorKind, Grammar, GrammarState, Macro, MacroError, Mode, Strictness, args, budget, cd, check,
};
use crate::{CmdId, Terminal, TokenKind, next_token};

/// The longest body that can be used.
pub(super) const MAX_BODY: usize = 512;
/// How deep splices may nest; deeper recursion is refused.
const MAX_NESTING: u8 = 24;
/// The most body tokens one terminal may splice.
const MAX_SPLICED: u16 = 4096;

/// Whether a definition of the control sequence `name` is refused.
pub(super) fn reserved(name: &str) -> bool {
    name.contains('@') || RESERVED.binary_search(&name).is_ok()
}

/// The one macro of `KaTeX`'s that is read as a call rather than as a command
/// with typed arguments: `\TextOrMath{text}{math}` expands to one of its two
/// arguments, by the mode, and the other is taken as tokens and never read.
const TEXT_OR_MATH: &str = "\\TextOrMath";

/// Where the two definitions of [`TEXT_OR_MATH`] stand, as the index of a host
/// binding; no host has that many macros.
const IN_MATH: u16 = u16::MAX;
const IN_TEXT: u16 = u16::MAX - 1;

/// Whether the command is read as a macro call.
pub(super) fn is_builtin(name: &str) -> bool {
    name == TEXT_OR_MATH
}

/// The definitions of [`TEXT_OR_MATH`]: in math it is its second argument, in
/// text its first.
pub(super) fn builtins() -> [Binding; 2] {
    ['2', '1'].map(|used| {
        let body = vec![Tok::Hash, Tok::Char(used, "".into())];
        let definition = Definition::new(Vec::new(), vec![None; 2], body, 2, true);
        Binding {
            key: Key::Name(TEXT_OR_MATH.into()),
            meaning: Meaning::Macro(Arc::new(definition)),
            depth: 0,
        }
    })
}

impl Grammar {
    /// The binding at `index` of the host's macros, or a built-in one.
    pub(super) fn host_binding(&self, index: u16) -> Option<&Binding> {
        match index {
            IN_MATH => self.builtins.first(),
            IN_TEXT => self.builtins.get(1),
            _ => self.macros.get(usize::from(index)),
        }
    }
}

impl GrammarState {
    /// The binding that a [`DefRef`] names.
    pub(super) fn binding(&self, reference: DefRef) -> Option<&Binding> {
        if reference.host {
            self.grammar.host_binding(reference.index)
        } else {
            self.defs.as_ref()?.get(usize::from(reference.index))
        }
    }
}

/// The name a terminal would be defined under.
pub(super) fn key_name(terminal: Terminal<'_>) -> Option<&str> {
    match terminal {
        Terminal::Command(id) => Some(id.command().name),
        Terminal::Name(name) => Some(name),
        Terminal::ControlSpace => Some("\\ "),
        _ => None,
    }
}

impl Tok {
    /// Whether [`Tok::new`] gives a token; unlike it, this does not allocate.
    pub(super) fn storable(terminal: Terminal<'_>) -> bool {
        matches!(
            terminal,
            Terminal::Command(_)
                | Terminal::Name(_)
                | Terminal::Char { .. }
                | Terminal::BeginGroup
                | Terminal::EndGroup
                | Terminal::Sup
                | Terminal::Sub
                | Terminal::Amp
                | Terminal::Hash
                | Terminal::Space
                | Terminal::ControlSpace
                | Terminal::Verb {
                    terminated: true,
                    ..
                }
        )
    }

    /// The token that stands for a terminal, for those that can be stored.
    pub(super) fn new(terminal: Terminal<'_>) -> Option<Self> {
        Some(match terminal {
            Terminal::Command(id) => Self::Command(id),
            Terminal::Name(name) => Self::Name(name.into()),
            Terminal::Char { c, marks } => Self::Char(c, marks.into()),
            Terminal::BeginGroup => Self::BeginGroup,
            Terminal::EndGroup => Self::EndGroup,
            Terminal::Sup => Self::Sup,
            Terminal::Sub => Self::Sub,
            Terminal::Amp => Self::Amp,
            Terminal::Hash => Self::Hash,
            Terminal::Space => Self::Space,
            Terminal::ControlSpace => Self::ControlSpace,
            Terminal::Verb {
                terminated: true,
                drawable,
            } => Self::Verb(drawable),
            _ => return None,
        })
    }

    pub(super) fn terminal(&self) -> Option<Terminal<'_>> {
        Some(match self {
            Self::Command(id) => Terminal::Command(*id),
            Self::Name(name) => Terminal::Name(name),
            Self::Char(c, marks) => Terminal::Char { c: *c, marks },
            Self::BeginGroup => Terminal::BeginGroup,
            Self::EndGroup => Terminal::EndGroup,
            Self::Sup => Terminal::Sup,
            Self::Sub => Terminal::Sub,
            Self::Amp => Terminal::Amp,
            Self::Hash => Terminal::Hash,
            Self::Space => Terminal::Space,
            Self::ControlSpace => Terminal::ControlSpace,
            &Self::Verb(drawable) => Terminal::Verb {
                terminated: true,
                drawable,
            },
            Self::Param(_) => return None,
        })
    }

    fn is(&self, terminal: Terminal<'_>) -> bool {
        self.terminal() == Some(terminal)
    }
}

impl Definition {
    /// A definition with `params` parameters: `#n` in the raw body becomes a
    /// parameter and `##` one `#`, as `KaTeX` does for macros with parameters.
    pub(super) fn new(
        prefix: Vec<Tok>,
        delimiters: Vec<Option<Tok>>,
        raw: Vec<Tok>,
        params: u8,
        mut usable: bool,
    ) -> Self {
        let mut body = Vec::with_capacity(raw.len());
        let mut tokens = raw.into_iter();
        let mut last = 0;
        while let Some(token) = tokens.next() {
            if params == 0 || token != Tok::Hash {
                body.push(token);
                continue;
            }
            match tokens.next() {
                Some(Tok::Hash) => body.push(Tok::Hash),
                Some(Tok::Char(c, marks)) if marks.is_empty() => {
                    let n = c
                        .to_digit(10)
                        .and_then(|n| u8::try_from(n).ok())
                        .unwrap_or(0);
                    // Once each and in order, so that the use can be streamed.
                    usable &= n > last && n <= params;
                    last = n;
                    body.push(Tok::Param(n));
                }
                _ => usable = false,
            }
        }
        // A delimiter that the closers could not write around, or a `\verb`,
        // whose text a stored token does not keep.
        usable &= !delimiters.iter().flatten().chain(&prefix).any(|t| {
            matches!(t, Tok::BeginGroup | Tok::EndGroup | Tok::Verb(_))
                || matches!(t, Tok::Command(id) if id.command().name == "\\relax")
        });
        usable &= body.len() <= MAX_BODY;
        Self {
            prefix,
            delimiters,
            body,
            params,
            usable,
        }
    }

    /// Whether a use reads anything before or between the parts of the body.
    fn takes_input(&self) -> bool {
        self.params > 0 || !self.prefix.is_empty()
    }

    fn position(&self, param: u8) -> Option<usize> {
        self.body.iter().position(|t| *t == Tok::Param(param))
    }

    /// The body after parameter `after` (from the start for zero) up to the
    /// next one.
    fn segment(&self, after: u8) -> &[Tok] {
        let start = match after {
            0 => 0,
            n => self.position(n).map_or(self.body.len(), |at| at + 1),
        };
        let rest = self.body.get(start..).unwrap_or_default();
        let end = rest.iter().position(|t| matches!(t, Tok::Param(_)));
        rest.get(..end.unwrap_or(rest.len())).unwrap_or_default()
    }

    fn delimiter(&self, param: u8) -> Option<&Tok> {
        self.delimiters.get(usize::from(param))?.as_ref()
    }
}

/// Where a binding is kept.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(super) struct DefRef {
    pub(super) host: bool,
    pub(super) index: u16,
}

/// The binding of a name or character: the latest of those in the formula
/// whose scope is below `scope_end`, or else the host's.
pub(super) fn find<'a>(
    defs: &'a [Binding],
    host: &'a [Binding],
    scope_end: u16,
    terminal: Terminal<'_>,
) -> Option<(DefRef, &'a Meaning)> {
    let name = key_name(terminal);
    let is = |key: &Key| match (key, terminal) {
        (
            Key::Char(c),
            Terminal::Char {
                c: found,
                marks: "",
            },
        ) => *c == found,
        (Key::Name(n), _) => name == Some(n),
        _ => false,
    };
    let local = defs
        .iter()
        .enumerate()
        .rev()
        .find(|(_, b)| b.depth < scope_end && is(&b.key))
        .map(|found| (false, found));
    let (from_host, (index, binding)) = match local {
        Some(found) => found,
        None => (true, host.iter().enumerate().find(|(_, b)| is(&b.key))?),
    };
    let reference = DefRef {
        host: from_host,
        index: u16::try_from(index).ok()?,
    };
    Some((reference, &binding.meaning))
}

/// Whether a character has been given a meaning. `KaTeX`'s own macros and its
/// literal arguments then read it differently, so both are refused.
pub(super) fn characters_redefined(tx: &Tx<'_>) -> bool {
    tx.defs
        .iter()
        .any(|b| matches!(b.key, Key::Char(_)) && b.depth < tx.scope_end)
}

/// Whether the command may read a character as `KaTeX` would not have.
pub(super) fn reads_redefined(tx: &Tx<'_>, command: &katex_catalog::Command) -> bool {
    use katex_catalog::{ArgType, Source};
    // What closes something reads nothing that can be redefined.
    characters_redefined(tx)
        && !matches!(command.name, "\\bgroup" | "\\egroup" | "\\end" | "\\\\")
        && (command.source == Source::Macro
            || command.facts_for(tx.strictness()).expansion_cost > 0
            || matches!(command.name, "\\begin" | "\\char")
            || command.args.iter().any(|a| {
                matches!(
                    a,
                    ArgType::Color | ArgType::Size | ArgType::Url | ArgType::Raw
                )
            }))
}

/// Reads body tokens as if they were typed.
pub(super) fn splice(tx: &mut Tx<'_>, body: &[Tok]) -> Result<(), Reject> {
    let base = tx.depth();
    splice_part(tx, body, base)
}

/// Reads part of a body whose use began when the stack was `base` deep.
fn splice_part(tx: &mut Tx<'_>, body: &[Tok], base: usize) -> Result<(), Reject> {
    if tx.nesting >= MAX_NESTING {
        return Err(ErrorKind::ExpansionLimit);
    }
    let level = tx.level;
    let floor = tx.body_floor;
    tx.level = tx.splice_len;
    tx.body_floor = base;
    tx.nesting += 1;
    for token in body {
        tx.spliced += 1;
        if tx.spliced > MAX_SPLICED {
            return Err(ErrorKind::ExpansionLimit);
        }
        let terminal = token.terminal().ok_or(ErrorKind::InvalidCharacter)?;
        check::read(tx, terminal)?;
    }
    // A macro at the end of a body would take its argument from outside it.
    if tx.splice_len != tx.level {
        return Err(ErrorKind::NotAllowedAsArgument);
    }
    tx.nesting -= 1;
    tx.level = level;
    tx.body_floor = floor;
    Ok(())
}

/// The token that an alias stands for, which is read like one of a body.
fn aliased(tx: &mut Tx<'_>, terminal: Terminal<'_>) -> Result<(), Reject> {
    let floor = tx.body_floor;
    tx.body_floor = tx.depth();
    check::plain(tx, terminal, false)?;
    tx.body_floor = floor;
    Ok(())
}

/// A use of the binding `found`, in place of the terminal that names it.
pub(super) fn invoke<'a>(
    tx: &mut Tx<'a>,
    reference: DefRef,
    meaning: &'a Meaning,
) -> Result<(), Reject> {
    let refused = ErrorKind::NotAllowedAsArgument;
    let inner = tx.ctx().has(super::types::Ctx::WALKED)
        || matches!(tx.top(), Frame::Call(call) if budget::is_walker(tx, call))
        || matches!(tx.top(), Frame::Expr(e) if cd::is_top(e.end));
    if inner {
        return Err(refused);
    }
    // `KaTeX` looks for `*` and `[` without expanding, so a macro is neither.
    let mut wrapper = None;
    while let Frame::Call(mut call) = tx.top() {
        if call.star_pending {
            call.star_pending = false;
            tx.set_top(Frame::Call(call));
            continue;
        }
        match args::slot(call, tx.mode()) {
            Some((_, true)) => {
                call.next_arg = call.next_arg.saturating_add(1);
                call.skipped = true;
                tx.set_top(Frame::Call(call));
            }
            Some((args::Slot::Scanned(mode), false)) => {
                wrapper = Some((call, mode));
                break;
            }
            Some((args::Slot::Operand | args::Slot::Delimiter, false)) => break,
            _ => return Err(refused),
        }
    }
    if matches!(tx.top(), Frame::Literal(_) | Frame::Def(_)) {
        return Err(refused);
    }
    match meaning {
        Meaning::Unusable => Err(ErrorKind::UnknownCommand),
        Meaning::Alias { target, is_macro } => {
            // `\let` makes a macro of one token; a copy of a macro costs what
            // the macro does.
            if !is_macro {
                tx.expand(1)?;
            }
            let terminal = target.terminal().ok_or(ErrorKind::UnknownCommand)?;
            match wrapper {
                Some((call, mode)) => {
                    args::scanned_with(tx, call, mode, |tx| aliased(tx, terminal))
                }
                None => aliased(tx, terminal),
            }
        }
        Meaning::Macro(definition) if !definition.usable => Err(ErrorKind::UnknownCommand),
        Meaning::Macro(definition) if definition.takes_input() => {
            // It would look for its arguments behind the single token.
            if wrapper.is_some() {
                return Err(refused);
            }
            start(tx, reference, definition)
        }
        Meaning::Macro(definition) => {
            tx.expand(1)?;
            match wrapper {
                Some((call, mode)) => {
                    args::scanned_with(tx, call, mode, |tx| splice(tx, &definition.body))
                }
                None => splice(tx, &definition.body),
            }
        }
    }
}

/// Whether `terminal` is the name of a macro that [`invoke_builtin`] reads.
pub(super) fn names_builtin(terminal: Terminal<'_>) -> bool {
    key_name(terminal).is_some_and(is_builtin)
}

/// A use of [`TEXT_OR_MATH`], which expands in the mode that its name is read
/// in, before its arguments.
pub(super) fn invoke_builtin(tx: &mut Tx<'_>) -> Result<(), Reject> {
    let index = match tx.mode() {
        Mode::Math => IN_MATH,
        Mode::Text => IN_TEXT,
    };
    let Some(binding) = tx.host_binding(index) else {
        debug_assert!(false, "every grammar has the built-in macros");
        return Err(ErrorKind::UnknownCommand);
    };
    invoke(tx, DefRef { host: true, index }, &binding.meaning)
}

/// The top expression, which a parameter must stand in.
fn list(tx: &Tx<'_>) -> Result<Expr, Reject> {
    match tx.top() {
        Frame::Expr(e) if !cd::is_top(e.end) => Ok(e),
        _ => Err(ErrorKind::NotAllowedAsArgument),
    }
}

/// The name of a macro that reads input. It is accepted only if the body can
/// be read with `{}` for every argument.
fn start(tx: &mut Tx<'_>, reference: DefRef, definition: &Definition) -> Result<(), Reject> {
    let delimited = tx
        .splices()
        .iter()
        .any(|s| s.phase == Phase::Delimited || s.phase == Phase::Start && s.delimited);
    if delimited || tx.ctx().has(super::types::Ctx::IN_BRACKET) {
        return Err(ErrorKind::NotAllowedAsArgument);
    }
    tx.expand(1)?;
    let relax = CmdId::from_name("\\relax").map(Tok::Command);
    let base = tx.depth();
    let mut trial = *tx;
    splice_part(&mut trial, definition.segment(0), base)?;
    for param in 1..=definition.params {
        if definition.position(param).is_none() {
            continue;
        }
        list(&trial)?;
        if definition.delimiter(param - 1).is_some() {
            splice(&mut trial, relax.as_slice())?;
        }
        splice(&mut trial, &[Tok::BeginGroup, Tok::EndGroup])?;
        splice_part(&mut trial, definition.segment(param), base)?;
    }
    // What the rest of the body costs is paid now, so that no argument can use
    // it up.
    let reserve = trial.expansions - tx.expansions;
    // The trial's tokens count too, which bounds what nested trials can cost.
    tx.spliced = trial.spliced;
    tx.expansions += reserve;
    let call = Splice {
        definition: reference,
        base: u16::try_from(base).map_err(|_| ErrorKind::TooDeep)?,
        reserve,
        phase: Phase::Prefix,
        ..Splice::default()
    };
    tx.push_splice(call)?;
    if definition.prefix.is_empty() {
        begin(tx, definition)?;
    }
    Ok(())
}

/// Splices the part of the body after parameter `after` out of the reserve.
fn run(tx: &mut Tx<'_>, definition: &Definition, after: u8) -> Result<(), Reject> {
    let index = tx.splice_len - 1;
    let reserve = tx.splice(index).reserve;
    tx.expansions = tx.expansions.saturating_sub(reserve);
    let before = tx.expansions;
    let base = usize::from(tx.splice(index).base);
    splice_part(tx, definition.segment(after), base)?;
    let left = reserve.saturating_sub(tx.expansions - before);
    tx.expansions += left;
    let mut call = tx.splice(index);
    call.reserve = left;
    tx.set_splice(index, call);
    Ok(())
}

/// Turns to the next argument, or ends the call.
fn next(tx: &mut Tx<'_>, definition: &Definition, param: u8) {
    let index = tx.splice_len - 1;
    if param == definition.params {
        tx.splice_len = index;
        return;
    }
    let mut call = tx.splice(index);
    call.param = param;
    call.phase = Phase::Start;
    call.floor = 0;
    call.delimited = definition.delimiter(param).is_some();
    tx.set_splice(index, call);
}

/// The delimiters before the first parameter have been read.
fn begin(tx: &mut Tx<'_>, definition: &Definition) -> Result<(), Reject> {
    run(tx, definition, 0)?;
    next(tx, definition, 0);
    Ok(())
}

/// The argument of the innermost call is complete.
fn finish(tx: &mut Tx<'_>, definition: &Definition, param: u8) -> Result<(), Reject> {
    // A later argument is read in the same list, so this one must leave
    // nothing open there: the arguments after it could not close it.
    let floor = usize::from(tx.splice(tx.splice_len - 1).floor);
    let later = (param + 2..=definition.params).any(|p| definition.position(p).is_some());
    if later && floor > 0 && (tx.depth() != floor || !matches!(tx.top(), Frame::Expr(_))) {
        return Err(ErrorKind::NotAllowedAsArgument);
    }
    if definition.position(param + 1).is_some() {
        run(tx, definition, param + 1)?;
        // A later argument is read in a list. After `\sqrt` or `^` taken as
        // an argument there is none, and nothing could follow.
        if (param + 2..=definition.params).any(|n| definition.position(n).is_some()) {
            list(tx)?;
        }
    }
    next(tx, definition, param + 1);
    Ok(())
}

/// Reads a terminal that the user types as part of the call on top.
pub(super) fn argument(tx: &mut Tx<'_>, terminal: Terminal<'_>) -> Result<(), Reject> {
    let index = tx.splice_len - 1;
    let mut call = tx.splice(index);
    let binding = if call.definition.host {
        tx.host_binding(call.definition.index)
    } else {
        tx.defs.get(usize::from(call.definition.index))
    };
    let Some(Meaning::Macro(definition)) = binding.map(|b| &b.meaning) else {
        debug_assert!(false, "a call belongs to a macro");
        return Err(ErrorKind::UnknownCommand);
    };
    let definition: &Definition = definition;
    let used = definition.position(call.param + 1).is_some();
    let delimiter = definition.delimiter(call.param);
    match call.phase {
        Phase::Prefix => {
            let at = usize::from(call.matched);
            if !definition.prefix.get(at).is_some_and(|t| t.is(terminal)) {
                return Err(ErrorKind::MissingArgument);
            }
            call.matched += 1;
            tx.set_splice(index, call);
            if usize::from(call.matched) == definition.prefix.len() {
                begin(tx, definition)?;
            }
            return Ok(());
        }
        Phase::Start => {
            if let Some(delimiter) = delimiter {
                if delimiter.is(terminal) {
                    return finish(tx, definition, call.param);
                }
                if terminal == Terminal::EndGroup {
                    return Err(ErrorKind::UnmatchedCloser);
                }
                // The braces around a whole argument would be stripped.
                if terminal == Terminal::BeginGroup {
                    return Err(ErrorKind::NotAllowedAsArgument);
                }
                call.phase = Phase::Delimited;
            } else if terminal == Terminal::Space {
                return Ok(());
            } else if terminal == Terminal::EndGroup {
                return Err(ErrorKind::MissingArgument);
            } else {
                call.phase = Phase::Braced;
            }
            if used {
                let e = list(tx)?;
                call.floor = u16::try_from(tx.depth()).map_err(|_| ErrorKind::TooDeep)?;
                call.end = e.end;
                call.infix = e.infix_seen;
                let after = definition.segment(call.param + 1);
                call.cells = matches!(after.iter().find(|t| **t != Tok::Space),
                    Some(Tok::Command(id)) if id.command().name == "\\end");
            }
            tx.set_splice(index, call);
            // One token is the whole argument.
            if call.phase == Phase::Braced {
                if terminal != Terminal::BeginGroup {
                    if used {
                        read_part(tx, terminal)?;
                        if tx.splice_len != index + 1 {
                            return Err(ErrorKind::NotAllowedAsArgument);
                        }
                        floors(tx)?;
                    }
                    return finish(tx, definition, call.param);
                }
                return Ok(());
            }
        }
        Phase::Braced => {
            if terminal == Terminal::EndGroup && call.braces == 0 {
                return finish(tx, definition, call.param);
            }
        }
        Phase::Delimited => {
            if call.braces == 0 {
                if delimiter.is_some_and(|d| d.is(terminal)) {
                    return finish(tx, definition, call.param);
                }
                if terminal == Terminal::EndGroup {
                    return Err(ErrorKind::UnmatchedCloser);
                }
            }
        }
    }
    let delimiter = delimiter.filter(|_| call.phase == Phase::Delimited);
    read_inside(tx, call, terminal, used)?;
    // `call` is as it was before the terminal: count the braces after it.
    let now = tx.splice(index);
    // What the body opened around the argument is not closed inside it.
    if used
        && now.braces == 0
        && tx.depth() > usize::from(now.floor)
        && delimiter.is_some_and(|d| needs_delimiter(tx, d, terminal))
    {
        return Err(ErrorKind::NotAllowedAsArgument);
    }
    Ok(())
}

/// Reads a terminal of an argument that goes on after it.
fn read_inside(
    tx: &mut Tx<'_>,
    mut call: Splice,
    terminal: Terminal<'_>,
    used: bool,
) -> Result<(), Reject> {
    let index = tx.splice_len - 1;
    match terminal {
        Terminal::BeginGroup => call.braces = call.braces.saturating_add(1),
        Terminal::EndGroup => call.braces = call.braces.saturating_sub(1),
        _ => {}
    }
    tx.set_splice(index, call);
    if used {
        // Where `}` ends a `\bgroup`, it uses up a brace of the argument
        // that a group opened by `{` may still need: only another `}` of the
        // argument can close such a group.
        if terminal == Terminal::EndGroup
            && matches!(tx.top(), Frame::Expr(e) if e.end == End::Group { bgroup: true })
            && owed(tx, usize::from(call.floor)) > usize::from(call.braces)
        {
            return Err(ErrorKind::NotAllowedAsArgument);
        }
        read_part(tx, terminal)?;
    }
    Ok(())
}

/// How many groups from `floor` up only a `}` closes.
fn owed(tx: &Tx<'_>, floor: usize) -> usize {
    (0..tx.depth().saturating_sub(floor))
        .filter(|below| {
            matches!(tx.peek(*below), Some(Frame::Expr(e))
                if matches!(e.end, End::Argument | End::Group { bgroup: false }))
        })
        .count()
}

/// Whether a `}` that ends a `\bgroup` was refused only for braces that error
/// recovery opened again, at the depths `given_up`. The call has counted their
/// `{` but not the `}` that they now want.
pub(super) fn closes_given_up(state: &GrammarState, given_up: &[usize]) -> bool {
    let tx = Tx::new(state);
    let Some(index) = tx.splice_len.checked_sub(1) else {
        return false;
    };
    if !matches!(tx.top(), Frame::Expr(e) if e.end == (End::Group { bgroup: true })) {
        return false;
    }
    let call = tx.splice(index);
    let floor = usize::from(call.floor);
    let left = usize::from(call.braces.saturating_sub(1));
    let ours = given_up.iter().filter(|&&at| at > floor).count();
    let owed = owed(&tx, floor);
    owed > left && owed <= left + ours
}

/// Outside braces the delimiter ends a delimited argument, so nothing that
/// needs that token to be closed may be opened there.
fn needs_delimiter(tx: &Tx<'_>, delimiter: &Tok, terminal: Terminal<'_>) -> bool {
    let name = match delimiter {
        Tok::Command(id) => id.command().name,
        Tok::Name(name) => name,
        _ => "",
    };
    let character = matches!(delimiter, Tok::Char(..));
    // Every `[` may start an option.
    if matches!(delimiter, Tok::Char(']', _)) && check::is_char(terminal, '[') {
        return true;
    }
    match tx.top() {
        // A definition spells its parts out.
        Frame::Def(_) => true,
        // Units, which may need the letter or digit that the delimiter is.
        Frame::Literal(Literal::Size(_) | Literal::Tmspace(_)) => character,
        Frame::Literal(Literal::Begin(_)) => name == "\\end",
        Frame::Call(call) => {
            name == "\\right"
                && super::args::callee(call).is_some_and(|id| id.command().name == "\\left")
        }
        Frame::Expr(e) => match e.end {
            End::LeftRight { .. } => name == "\\right",
            End::Cell(_) => name == "\\end",
            End::SemiSimple => name == "\\endgroup",
            End::Group { bgroup: true } => name == "\\egroup",
            End::Paren => name == "\\)",
            // Arrows are spelled with characters.
            End::CdLabel { .. } => character,
            _ => false,
        },
        _ => false,
    }
}

/// Reads a terminal of an argument as ordinary input.
fn read_part(tx: &mut Tx<'_>, terminal: Terminal<'_>) -> Result<(), Reject> {
    let level = tx.level;
    tx.level = tx.splice_len;
    check::read(tx, terminal)?;
    tx.level = level;
    Ok(())
}

/// No argument may close or move what the body opened around it, or add an
/// infix command to that list: the rest of the body was checked against it.
pub(super) fn floors(tx: &Tx<'_>) -> Result<(), Reject> {
    for call in tx.splices() {
        // A call reads the definition by its place until the last argument,
        // so no group that holds it, or one before it, may end.
        let index = usize::from(call.definition.index);
        if !call.definition.host
            && tx
                .defs
                .iter()
                .take(index + 1)
                .any(|b| b.depth >= tx.scope_end)
        {
            return Err(ErrorKind::NotAllowedAsArgument);
        }
        if call.floor == 0 || matches!(call.phase, Phase::Prefix | Phase::Start) {
            continue;
        }
        let floor = usize::from(call.floor);
        let frame = tx
            .depth()
            .checked_sub(floor)
            .and_then(|below| tx.peek(below));
        let kept = match frame {
            // The `\end` that is being read would end this list.
            Some(Frame::Expr(_))
                if tx.depth() == floor + 1
                    && matches!(tx.top(), Frame::Literal(Literal::End(_))) =>
            {
                false
            }
            // A new cell starts without an infix command.
            Some(Frame::Expr(e)) => match (e.end, call.end) {
                (End::Cell(a), End::Cell(b)) if call.cells => a.env == b.env,
                _ => same_list(e.end, call.end) && e.infix_seen == call.infix,
            },
            _ => false,
        };
        if !kept {
            return Err(ErrorKind::NotAllowedAsArgument);
        }
    }
    Ok(())
}

/// What the delimiter of a macro argument asks of a `\char` number in it.
pub(super) struct DigitDelimiter {
    /// The delimiter, which would end the argument.
    pub(super) digit: char,
    /// The digits that the body has after the argument.
    pub(super) tail: Vec<u32>,
    /// Nothing in the body ends the number after them, and no parameter
    /// follows: more digits can follow the delimiter.
    pub(super) open: bool,
}

/// The [`DigitDelimiter`] of an argument that is being read outside braces,
/// for a number in base `base`.
pub(super) fn digit_delimiter<'a>(
    splices: &[Splice],
    binding: impl Fn(DefRef) -> Option<&'a Binding>,
    base: u32,
) -> Option<DigitDelimiter> {
    // Only the innermost call can be reading such an argument: `start`
    // refuses a macro use while one is.
    let call = splices.last()?;
    if call.phase != Phase::Delimited || call.braces > 0 {
        return None;
    }
    let Meaning::Macro(definition) = &binding(call.definition)?.meaning else {
        return None;
    };
    let digit = match definition.delimiter(call.param)? {
        Tok::Char(c, marks) if marks.is_empty() && c.is_ascii_hexdigit() => *c,
        _ => return None,
    };
    let at = definition.position(call.param + 1)?;
    let mut rest = definition.body.get(at + 1..).unwrap_or_default().iter();
    let mut tail = Vec::new();
    let open = loop {
        match rest.next() {
            None => break true,
            // A later argument is read in a list, where the library does not
            // carry the number on (`KaTeX` does: over-strict), so it has to
            // end inside this one.
            Some(Tok::Param(_)) => {
                tail.clear();
                break false;
            }
            Some(Tok::Char(c, marks)) if marks.is_empty() => match c.to_digit(base) {
                Some(value) => tail.push(value),
                None => break false,
            },
            Some(_) => break false,
        }
    };
    Some(DigitDelimiter { digit, tail, open })
}

/// Whether an argument of a macro call is being read in the list that is the
/// `depth`th frame of the stack.
pub(super) fn reads_into(tx: &Tx<'_>, depth: usize) -> bool {
    tx.splices().iter().any(|call| {
        usize::from(call.floor) == depth && !matches!(call.phase, Phase::Prefix | Phase::Start)
    })
}

fn same_list(a: End, b: End) -> bool {
    match (a, b) {
        (End::Cell(a), End::Cell(b)) => (a.env, a.col, a.row) == (b.env, b.col, b.row),
        _ => a == b,
    }
}

/// Compiles the host's macros.
pub(super) fn compile(
    macros: &[Macro],
    strictness: Strictness,
) -> Result<Vec<Binding>, MacroError> {
    let mut all: Vec<Binding> = Vec::with_capacity(macros.len());
    for host in macros {
        let name = host.name.as_str();
        let single = next_token(name, 0, false).is_some_and(|t| {
            matches!(t.kind, TokenKind::ControlWord | TokenKind::ControlSymbol)
                && t.text == name
                && t.span.end as usize == name.len()
        });
        if !single
            || all
                .iter()
                .any(|b| matches!(&b.key, Key::Name(n) if **n == *name))
        {
            return Err(MacroError::Name(host.name.clone()));
        }
        if reserved(name) {
            return Err(MacroError::Reserved(host.name.clone()));
        }
        let body = lex_body(&host.expansion, strictness)
            .ok_or_else(|| MacroError::Body(host.name.clone()))?;
        // `KaTeX` counts the parameters in the text of the body.
        let text = host.expansion.replace("##", "");
        let mut count = 0;
        while count < 10 && text.contains(&format!("#{}", count + 1)) {
            count += 1;
        }
        if count != host.parameters || count > 9 {
            return Err(MacroError::Parameters(host.name.clone()));
        }
        if !placeholders_are_valid(&body, count) {
            return Err(MacroError::Body(host.name.clone()));
        }
        let definition = Definition::new(
            Vec::new(),
            vec![None; usize::from(count)],
            body,
            count,
            true,
        );
        all.push(Binding {
            key: Key::Name(name.into()),
            meaning: Meaning::Macro(Arc::new(definition)),
            depth: 0,
        });
    }
    Ok(all)
}

/// The tokens of a host's body, whose braces must pair up.
fn lex_body(source: &str, strictness: Strictness) -> Option<Vec<Tok>> {
    let mut body = Vec::new();
    let mut at = 0;
    let mut braces = 0usize;
    while let Some(token) = next_token(source, at, false) {
        at = token.span.end as usize;
        match token.kind {
            TokenKind::Comment { terminated } => {
                if !terminated && strictness == Strictness::Error {
                    return None;
                }
                continue;
            }
            TokenKind::BeginGroup => braces += 1,
            TokenKind::EndGroup => braces = braces.checked_sub(1)?,
            _ => {}
        }
        body.push(Tok::new(token.terminal())?);
    }
    (braces == 0).then_some(body)
}

/// Whether every `#` of a macro with parameters names one or is doubled.
fn placeholders_are_valid(body: &[Tok], count: u8) -> bool {
    if count == 0 {
        return !body.contains(&Tok::Hash);
    }
    let mut tokens = body.iter();
    while let Some(token) = tokens.next() {
        if *token == Tok::Hash {
            let valid = match tokens.next() {
                Some(Tok::Hash) => true,
                Some(Tok::Char(c, marks)) => {
                    marks.is_empty()
                        && c.to_digit(10)
                            .is_some_and(|n| n >= 1 && n <= u32::from(count))
                }
                _ => false,
            };
            if !valid {
                return false;
            }
        }
    }
    true
}

// The names that cannot be redefined: `KaTeX`'s parser, its environments or
// its own macros use them, so a new meaning would change more than the name.
// The file ends in its own test module, so it stays the last item here.
include!("reserved.rs");
