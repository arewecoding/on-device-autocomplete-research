//! `check`: what one terminal does to the state (design sections 3 to 5).
//!
//! Every rule runs on a [`Tx`], a view of the stack that is turned into an
//! [`Action`] only if the terminal is accepted.

use katex_catalog::{Command, MacroBody, Strictness};

use super::literal::verbatim::Verbatim;
use super::literal::{Automaton, Step};
use super::state::Tx;
use super::types::{Action, Ctx, End, Frame, Literal, OpenVerb, Reject, StateFlags};
use super::{ErrorKind, GrammarState, args, budget, cd, defs, env, expr, macros, script};
use crate::Terminal;

/// Whether a terminal is finished with, or has to be read again because the
/// frame it met ended before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Flow {
    Done,
    Again,
}

/// Decides what `terminal` would do, without changing the state.
pub(super) fn check(state: &GrammarState, terminal: Terminal<'_>) -> Result<Action, Reject> {
    let mut tx = Tx::new(state);
    // What follows an unterminated comment is part of it.
    if tx.flags.has(StateFlags::OPEN_COMMENT) {
        return Err(ErrorKind::UnterminatedComment);
    }
    // And what follows an open `\verb` would be part of its body.
    if state.open_verb.is_some() {
        return Err(ErrorKind::UnterminatedVerb);
    }
    // The lexer folds whitespace after a control word or other whitespace into
    // it, so KaTeX never sees it: nothing changes.
    if terminal == Terminal::Space && tx.flags.has(StateFlags::AFTER_BLANK) {
        return Ok(tx.finish());
    }
    // `\ ` takes one newline only, so what follows may be folded or may be a
    // token of its own. That makes no difference in a list; a parameter text,
    // a macro's argument or a command's argument may tell, so it is refused.
    if terminal == Terminal::Space && tx.flags.has(StateFlags::AFTER_CONTROL_SPACE) {
        if tx.splice_len == 0 && matches!(tx.top(), Frame::Expr(_)) {
            return Ok(tx.finish());
        }
        return Err(ErrorKind::NotAllowedAsArgument);
    }
    tx.flags.0 &= !(StateFlags::AFTER_BLANK | StateFlags::AFTER_CONTROL_SPACE);
    if terminal == Terminal::ControlSpace {
        tx.flags.0 |= StateFlags::AFTER_CONTROL_SPACE;
    } else if absorbs_space(terminal) {
        tx.flags.0 |= StateFlags::AFTER_BLANK;
    }
    match terminal {
        Terminal::Comment { terminated } => {
            if !terminated {
                tx.flags.0 |= StateFlags::OPEN_COMMENT;
            }
            return Ok(tx.finish());
        }
        Terminal::LoneBackslash | Terminal::Invalid => return Err(ErrorKind::InvalidCharacter),
        Terminal::Verb {
            terminated: false, ..
        } => return Err(ErrorKind::UnterminatedVerb),
        // It stands where a closed one can, and waits for its delimiter.
        Terminal::OpenVerb {
            delimiter,
            drawable,
        } => {
            let closed = Terminal::Verb {
                terminated: true,
                drawable,
            };
            read(&mut tx, closed)?;
            macros::floors(&tx)?;
            let mut action = tx.finish();
            action.open_verb = Some(delimiter.map_or(OpenVerb::Bare, OpenVerb::Delimiter));
            return Ok(action);
        }
        _ => {}
    }
    read(&mut tx, terminal)?;
    macros::floors(&tx)?;
    number_can_end(&tx)?;
    Ok(tx.finish())
}

/// Refuses, under strict `"error"`, a `\char` number in a macro argument that
/// no digits can make one with a glyph: those that would are the delimiter.
/// Read here, after a whole terminal, as a body may spell several digits.
fn number_can_end(tx: &Tx<'_>) -> Result<(), Reject> {
    if tx.strictness() != Strictness::Error {
        return Ok(());
    }
    let Frame::Literal(Literal::Number(number)) = tx.top() else {
        return Ok(());
    };
    if number.accepting() {
        return Ok(());
    }
    let binding = |definition: macros::DefRef| {
        if definition.host {
            tx.host_binding(definition.index)
        } else {
            tx.defs.get(usize::from(definition.index))
        }
    };
    let Some(end) = macros::digit_delimiter(tx.splices(), binding, number.base()) else {
        return Ok(());
    };
    match number.completion(&[end.digit], &end.tail, end.open) {
        Some(_) => Ok(()),
        None => Err(ErrorKind::InvalidNumber),
    }
}

/// Whether the lexer takes all whitespace that follows the terminal as part of
/// it.
fn absorbs_space(terminal: Terminal<'_>) -> bool {
    let name = match terminal {
        Terminal::Space => return true,
        Terminal::Command(id) => id.command().name,
        Terminal::Name(name) => name,
        _ => return false,
    };
    name.strip_prefix('\\')
        .is_some_and(|word| word.starts_with(|c: char| c.is_ascii_alphabetic() || c == '@'))
}

/// Reads a terminal of the input or of a macro body: as part of the argument
/// of a macro call, as a use of a definition, or as itself.
pub(super) fn read(tx: &mut Tx<'_>, terminal: Terminal<'_>) -> Result<(), Reject> {
    if tx.splice_len > tx.level {
        return macros::argument(tx, terminal);
    }
    // A complete colour, size or number ends before what follows it is
    // expanded or walked.
    // Not a let chain: those need Rust 1.88, the workspace says 1.85.
    if let Frame::Literal(literal) = tx.top() {
        if is_value(literal) && literal_accepting(&literal) {
            let mut after = literal;
            if push_literal(&mut after, terminal) == Ok(Step::Release) {
                end_literal(tx, literal);
            }
        }
    }
    // Definitions read their tokens unexpanded.
    if !matches!(tx.top(), Frame::Def(_)) {
        let (defs, host, scope_end) = (tx.defs, tx.host(), tx.scope_end);
        if (!defs.is_empty() || !host.is_empty()) && !peeked(tx, terminal) {
            if let Some((reference, meaning)) = macros::find(defs, host, scope_end, terminal) {
                may_follow(tx, terminal)?;
                tx.flags.0 &= !(StateFlags::AFTER_CR | StateFlags::AFTER_CLOSE_BRACE);
                return macros::invoke(tx, reference, meaning);
            }
        }
    }
    if !matches!(tx.top(), Frame::Def(_)) && macros::names_builtin(terminal) {
        may_follow(tx, terminal)?;
        tx.flags.0 &= !(StateFlags::AFTER_CR | StateFlags::AFTER_CLOSE_BRACE);
        return macros::invoke_builtin(tx);
    }
    let after_cr = tx.flags.has(StateFlags::AFTER_CR);
    plain(tx, terminal, after_cr)
}

/// Whether `KaTeX` looks for this `*` or `[` without expanding it, so that it
/// stands for itself whatever it has been defined as.
fn peeked(tx: &Tx<'_>, terminal: Terminal<'_>) -> bool {
    let bracket = is_char(terminal, '[');
    if bracket && tx.flags.has(StateFlags::AFTER_CR) {
        return true;
    }
    match tx.top() {
        Frame::Call(call) if call.star_pending && is_char(terminal, '*') => true,
        Frame::Call(call) => bracket && args::slot(call, tx.mode()).is_some_and(|(_, o)| o),
        _ => false,
    }
}

/// Before a relation or a binary operator `\dots` becomes `\@cdots`, which
/// text does not have.
fn may_follow(tx: &Tx<'_>, terminal: Terminal<'_>) -> Result<(), Reject> {
    if tx.flags.has(StateFlags::AFTER_DOTS) && !may_follow_text_dots(terminal) {
        return Err(ErrorKind::WrongMode);
    }
    Ok(())
}

/// Whether a walker may leave braces in place of the command that no later
/// token of the input shows.
fn braces_left(command: &Command) -> bool {
    command.name == "\\char"
        || match command.macro_body {
            Some(MacroBody::Expansion(body)) => body.starts_with('{') || !command.args.is_empty(),
            Some(_) => !command.args.is_empty(),
            None => false,
        }
}

/// Reads a terminal that no definition changes. `after_cr`: it follows `\\`
/// directly.
pub(super) fn plain(tx: &mut Tx<'_>, terminal: Terminal<'_>, after_cr: bool) -> Result<(), Reject> {
    may_follow(tx, terminal)?;
    tx.flags.0 &= !(StateFlags::AFTER_CR | StateFlags::AFTER_DOTS);
    if after_cr && is_char(terminal, '[') && !matches!(tx.top(), Frame::Def(_)) {
        expr::open_row_size(tx)?;
    }
    // A walker leaves the expansion of a token, which may end with `}`.
    let expanded = tx.ctx().has(Ctx::WALKED)
        && (budget::expands(tx, terminal)
            || matches!(terminal, Terminal::Command(id) if id.command().macro_body.is_some()));
    // What a walker leaves of `\\angln`, `\\char0` or `\\bra x` is or ends in
    // braces, which decide whether those of the option are stripped.
    if tx.ctx().has(Ctx::WALKED)
        && tx.ctx().has(Ctx::IN_BRACKET)
        && matches!(terminal, Terminal::Command(id) if braces_left(id.command()))
    {
        return Err(ErrorKind::NotAllowedAsArgument);
    }
    let walked = tx.walked;
    if tx.ctx().has(Ctx::WALKED) {
        budget::charge(tx, terminal)?;
        tx.walked = true;
    }
    // Each round either consumes the terminal or ends a frame before it, so
    // the stack depth bounds the rounds.
    let mut rounds = tx.depth() * 2 + 8;
    while step(tx, terminal)? == Flow::Again {
        rounds -= 1;
        if rounds == 0 {
            debug_assert!(false, "a terminal is read without end");
            return Err(ErrorKind::TooDeep);
        }
    }
    tx.walked = walked;
    budget::reserve(tx)?;
    // Read by the step above, so set for the next terminal only now.
    tx.flags.0 &= !StateFlags::AFTER_CLOSE_BRACE;
    if terminal == Terminal::EndGroup || expanded {
        tx.flags.0 |= StateFlags::AFTER_CLOSE_BRACE;
    }
    Ok(())
}

/// The terminals that are known to leave `\dots` an ellipsis in text.
fn may_follow_text_dots(terminal: Terminal<'_>) -> bool {
    match terminal {
        Terminal::EndGroup | Terminal::Space => true,
        Terminal::Char { c, marks: "" } => c.is_ascii_alphanumeric() || c == '$',
        _ => false,
    }
}

fn step(tx: &mut Tx<'_>, terminal: Terminal<'_>) -> Result<Flow, Reject> {
    match tx.top() {
        // `cd` reads the arrow and passes the labels on to `expr`.
        Frame::Expr(expression) => cd::step(tx, expression, terminal),
        Frame::Call(call) => args::step(tx, call, terminal),
        Frame::Script(_) => script::operand(tx, terminal, true),
        Frame::Literal(literal) => read_literal(tx, literal, terminal),
        Frame::Def(def) => defs::step(tx, def, terminal).map(|()| Flow::Done),
    }
}

/// The command of `terminal` if `KaTeX` makes nothing of it in an environment
/// name. Definitions and `\message` leave nothing too and are not followed.
fn silent_command(terminal: Terminal<'_>) -> Option<&'static Command> {
    let Terminal::Command(id) = terminal else {
        return None;
    };
    let command = id.command();
    matches!(
        command.name,
        "\\relax" | "\\nonumber" | "\\notag" | "\\DOTSB" | "\\DOTSI" | "\\DOTSX"
    )
    .then_some(command)
}

/// Whether `terminal` is the unmarked character `c`.
pub(super) fn is_char(terminal: Terminal<'_>, c: char) -> bool {
    matches!(terminal, Terminal::Char { c: found, marks: "" } if found == c)
}

pub(super) fn push_literal(literal: &mut Literal, terminal: Terminal<'_>) -> Result<Step, Reject> {
    match literal {
        Literal::Color(a) => a.push(terminal),
        Literal::Size(a) => a.push(terminal),
        Literal::Tmspace(a) => a.push(terminal),
        Literal::Number(a) => a.push(terminal),
        Literal::Verbatim(a) => a.push(terminal),
        Literal::HtmlData(a) => a.push(terminal),
        Literal::Include(a) => a.push(terminal),
        Literal::Begin(a) | Literal::End(a) => a.push(terminal),
        Literal::Preamble { preamble, .. } => preamble.push(terminal),
    }
}

/// Whether the literal is a colour, size or number.
pub(super) fn is_value(literal: Literal) -> bool {
    matches!(
        literal,
        Literal::Color(_) | Literal::Size(_) | Literal::Number(_)
    )
}

/// Whether the literal is complete if the input ends here.
pub(super) fn literal_accepting(literal: &Literal) -> bool {
    match literal {
        Literal::Color(a) => a.accepting(),
        Literal::Size(a) => a.accepting(),
        Literal::Tmspace(a) => a.accepting(),
        Literal::Number(a) => a.accepting(),
        Literal::Verbatim(a) => a.accepting(),
        Literal::HtmlData(a) => a.accepting(),
        Literal::Include(a) => a.accepting(),
        Literal::Begin(a) | Literal::End(a) => a.accepting(),
        Literal::Preamble { preamble, .. } => preamble.accepting(),
    }
}

/// Removes a finished literal and tells the command that was waiting for it.
pub(super) fn end_literal(tx: &mut Tx<'_>, literal: Literal) {
    // These belong to an environment, not to a command.
    match literal {
        Literal::Begin(name) => return env::named(tx, name),
        Literal::Preamble { env, preamble } => return env::open(tx, env, preamble.columns()),
        Literal::End(_) => return env::close(tx),
        _ => {}
    }
    tx.pop();
    // The size after `\\` belongs to no command.
    if let Frame::Call(mut call) = tx.top() {
        if let Literal::Size(size) = literal {
            call.unbraced |= size.is_unbraced();
            tx.set_top(Frame::Call(call));
        }
        args::advance(tx, call, args::Carried::default());
    }
}

fn read_literal(
    tx: &mut Tx<'_>,
    mut literal: Literal,
    terminal: Terminal<'_>,
) -> Result<Flow, Reject> {
    // In a scanned argument `KaTeX` counts the brace after a backtick.
    if matches!(literal, Literal::Number(number) if number.after_backtick_mark())
        && matches!(terminal, Terminal::BeginGroup | Terminal::EndGroup)
        && tx.ctx().has(Ctx::SCANNED)
    {
        return Err(ErrorKind::InvalidNumber);
    }
    // A walker takes the braces off what a token expands to, so a URL without
    // its own would be the first token of that only, and the rest would be read
    // as math: `\set{\url©}`.
    if matches!(literal, Literal::Verbatim(Verbatim::Start))
        && tx.ctx().has(Ctx::WALKED)
        && budget::expands(tx, terminal)
    {
        return Err(ErrorKind::NotAllowedAsArgument);
    }
    // `KaTeX` parses the `{name}` of an environment, so a command that leaves
    // nothing there is no part of the name.
    if matches!(literal, Literal::Begin(name) | Literal::End(name) if name.in_braces()) {
        if let Some(command) = silent_command(terminal) {
            if macros::reads_redefined(tx, command) {
                return Err(ErrorKind::NotAllowedAsArgument);
            }
            tx.expand(command.facts_for(tx.strictness()).expansion_cost)?;
            return Ok(Flow::Done);
        }
    }
    let step = push_literal(&mut literal, terminal)?;
    // `matrix*` looks for its `[` before it has defined `\cr`.
    if matches!(literal, Literal::Preamble { .. })
        && matches!(terminal, Terminal::Command(id) if id.command().name == "\\cr")
        && !tx.ctx().has(Ctx::HAS_CR)
    {
        return Err(ErrorKind::UnknownCommand);
    }
    // `KaTeX` expands while it looks for that `[`, and these leave nothing, so
    // a `[` after them would still be the option.
    if matches!(literal, Literal::Preamble { preamble, .. } if preamble.awaits_option())
        && matches!(terminal, Terminal::Command(id) if matches!(
            id.command().name,
            "\\message"
                | "\\errmessage"
                | "\\show"
                | "\\newcommand"
                | "\\renewcommand"
                | "\\providecommand"
        ))
    {
        return Err(ErrorKind::NotAllowedAsArgument);
    }
    // The `[` of `matrix*` would need a `]`, which ends the enclosing option.
    if matches!(literal, Literal::Preamble { .. })
        && is_char(terminal, '[')
        && tx.ctx().has(Ctx::IN_BRACKET)
    {
        return Err(ErrorKind::UnreachableClose);
    }
    // A `]` in a literal ends the enclosing option first.
    if step != Step::Release && is_char(terminal, ']') && tx.ctx().has(Ctx::IN_BRACKET) {
        return Err(ErrorKind::UnreachableClose);
    }
    tx.set_top(Frame::Literal(literal));
    match step {
        Step::Taken => Ok(Flow::Done),
        Step::Done => {
            end_literal(tx, literal);
            Ok(Flow::Done)
        }
        Step::Release => {
            end_literal(tx, literal);
            Ok(Flow::Again)
        }
    }
}

/// Whether the input may end here.
pub(super) fn is_complete(state: &GrammarState) -> bool {
    if state.open_verb.is_some()
        || state.flags.has(StateFlags::OPEN_COMMENT)
            && state.grammar.strictness == Strictness::Error
    {
        return false;
    }
    ends_here(Tx::new(state))
}

/// Whether the stack of `tx` is complete.
pub(super) fn ends_here(mut tx: Tx<'_>) -> bool {
    if tx.splice_len > 0 {
        return false;
    }
    if let Frame::Def(def) = tx.top() {
        return defs::is_complete(tx, def);
    }
    if let Frame::Literal(literal) = tx.top() {
        if !literal_accepting(&literal) {
            return false;
        }
        end_literal(&mut tx, literal);
    }
    matches!(tx.top(), Frame::Expr(e) if e.end == End::Eof)
}
