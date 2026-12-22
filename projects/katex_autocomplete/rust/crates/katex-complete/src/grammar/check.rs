//! `check`: what one terminal does to the state (design sections 3 to 5).
//!
//! Every rule runs on a [`Tx`], a view of the stack that is turned into an
//! [`Action`] only if the terminal is accepted.

use katex_catalog::Strictness;

use super::literal::number::CharNumber;
use super::literal::{Automaton, Step};
use super::state::Tx;
use super::types::{Action, End, Frame, Literal, Reject, StateFlags};
use super::{ErrorKind, GrammarState, args, expr, script};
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
    match terminal {
        Terminal::Comment { terminated } => {
            if !terminated {
                tx.flags.0 |= StateFlags::OPEN_COMMENT;
            }
            return Ok(tx.finish());
        }
        Terminal::LoneBackslash | Terminal::Invalid => return Err(ErrorKind::InvalidCharacter),
        Terminal::Verb { terminated: false } => return Err(ErrorKind::UnterminatedVerb),
        _ => {}
    }

    let after_cr = tx.flags.has(StateFlags::AFTER_CR);
    tx.flags.0 &= !StateFlags::AFTER_CR;
    if after_cr && is_char(terminal, '[') {
        expr::open_row_size(&mut tx)?;
    }
    // Each round either consumes the terminal or ends a frame before it, so
    // the stack depth bounds the rounds.
    let mut rounds = tx.depth() * 2 + 8;
    while step(&mut tx, terminal)? == Flow::Again {
        rounds -= 1;
        if rounds == 0 {
            debug_assert!(false, "a terminal is read without end");
            return Err(ErrorKind::TooDeep);
        }
    }
    // Read by the step above, so set for the next terminal only now.
    tx.flags.0 &= !StateFlags::AFTER_CLOSE_BRACE;
    if terminal == Terminal::EndGroup {
        tx.flags.0 |= StateFlags::AFTER_CLOSE_BRACE;
    }
    Ok(tx.finish())
}

fn step(tx: &mut Tx<'_>, terminal: Terminal<'_>) -> Result<Flow, Reject> {
    match tx.top() {
        Frame::Expr(expression) => expr::step(tx, expression, terminal),
        Frame::Call(call) => args::step(tx, call, terminal),
        Frame::Script(_) => script::operand(tx, terminal, true),
        Frame::Literal(literal) => read_literal(tx, literal, terminal),
        // T7 reads definitions here.
        Frame::Def(_) => Err(ErrorKind::UnknownCommand),
    }
}

/// Whether `terminal` is the unmarked character `c`.
pub(super) fn is_char(terminal: Terminal<'_>, c: char) -> bool {
    matches!(terminal, Terminal::Char { c: found, marks: "" } if found == c)
}

fn push_literal(literal: &mut Literal, terminal: Terminal<'_>) -> Result<Step, Reject> {
    match literal {
        Literal::Color(a) => a.push(terminal),
        Literal::Size(a) => a.push(terminal),
        Literal::Number(a) => a.push(terminal),
        Literal::Verbatim(a) => a.push(terminal),
        Literal::HtmlData(a) => a.push(terminal),
        Literal::Include(a) => a.push(terminal),
    }
}

/// Whether the literal is complete if the input ends here.
pub(super) fn literal_accepting(literal: &Literal) -> bool {
    match literal {
        Literal::Color(a) => a.accepting(),
        Literal::Size(a) => a.accepting(),
        Literal::Number(a) => a.accepting(),
        Literal::Verbatim(a) => a.accepting(),
        Literal::HtmlData(a) => a.accepting(),
        Literal::Include(a) => a.accepting(),
    }
}

/// Removes a finished literal and tells the command that was waiting for it.
pub(super) fn end_literal(tx: &mut Tx<'_>, literal: Literal) {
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
    if literal == Literal::Number(CharNumber::Backtick)
        && matches!(terminal, Terminal::BeginGroup | Terminal::EndGroup)
        && tx.ctx().has(super::types::Ctx::SCANNED)
    {
        return Err(ErrorKind::InvalidNumber);
    }
    let before = literal;
    let step = push_literal(&mut literal, terminal)?;
    // In bold or italic text some code points have no font.
    if let (Literal::Number(before), Literal::Number(after)) = (before, literal) {
        let code = char_code(before, after, terminal);
        if code.is_some_and(|c| !expr::draws_character(tx.ctx(), tx.mode(), c)) {
            return Err(ErrorKind::InvalidNumber);
        }
    }
    // A `]` in a literal ends the enclosing option first.
    if step != Step::Release
        && is_char(terminal, ']')
        && tx.ctx().has(super::types::Ctx::IN_BRACKET)
    {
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

/// The character that `\char` would draw if its number ended after `terminal`.
fn char_code(before: CharNumber, after: CharNumber, terminal: Terminal<'_>) -> Option<char> {
    match (before, after) {
        (CharNumber::Backtick, _) => match terminal {
            Terminal::Char { c, .. } => Some(c),
            // `` `\x `` is the code of `x`.
            Terminal::Command(id) => sole_char(id.command().name),
            Terminal::Name(name) => sole_char(name),
            _ => None,
        },
        (_, CharNumber::Digits { value, .. }) => char::from_u32(value),
        _ => None,
    }
}

/// The `x` of a control symbol `\x`.
fn sole_char(name: &str) -> Option<char> {
    let mut rest = name.strip_prefix('\\')?.chars();
    rest.next().filter(|_| rest.next().is_none())
}

/// Whether the input may end here.
pub(super) fn is_complete(state: &GrammarState) -> bool {
    if state.flags.has(StateFlags::OPEN_COMMENT) && state.grammar.strictness == Strictness::Error {
        return false;
    }
    let mut tx = Tx::new(state);
    if let Frame::Literal(literal) = tx.top() {
        if !literal_accepting(&literal) {
            return false;
        }
        end_literal(&mut tx, literal);
    }
    matches!(tx.top(), Frame::Expr(e) if e.end == End::Eof)
}
