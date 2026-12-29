//! Scripts, primes, limit switches and the operand they take.

use katex_catalog::character_macro;

use super::args::{self, Carried};
use super::check::Flow;
use super::expr;
use super::state::Tx;
use super::types::{AtomFlags, Call, Ctx, End, Expr, Frame, Reject, ScriptKind, StateFlags};
use super::{ErrorKind, Mode};
use crate::{CmdId, Terminal};

fn double(kind: ScriptKind) -> ErrorKind {
    match kind {
        ScriptKind::Sup => ErrorKind::DoubleSuperscript,
        ScriptKind::Sub => ErrorKind::DoubleSubscript,
    }
}

/// The checks that `^`, `_` and `'` share.
fn scriptable(expression: Expr, kind: ScriptKind) -> Result<(), Reject> {
    if expression.mode != Mode::Math {
        return Err(ErrorKind::WrongMode);
    }
    if expression.atom.has(AtomFlags::INFIX_JUST) {
        return Err(double(kind));
    }
    // A scripted part of a `CD` arrow is no part of it.
    if expression.atom.has(AtomFlags::SEALED) {
        return Err(ErrorKind::NotAllowedAsArgument);
    }
    Ok(())
}

/// `^` or `_` in list position. The script is marked at once; its operand
/// only ends the frame.
pub(super) fn open(tx: &mut Tx<'_>, mut expression: Expr, kind: ScriptKind) -> Result<(), Reject> {
    scriptable(expression, kind)?;
    let used = match kind {
        // A run of primes may be followed by a superscript.
        ScriptKind::Sup => {
            expression.atom.has(AtomFlags::SUP) && !expression.atom.has(AtomFlags::PRIME)
        }
        ScriptKind::Sub => expression.atom.has(AtomFlags::SUB),
    };
    if used {
        return Err(double(kind));
    }
    let flag = match kind {
        ScriptKind::Sup => AtomFlags::SUP,
        ScriptKind::Sub => AtomFlags::SUB,
    };
    expression.atom.0 = (expression.atom.0 & !AtomFlags::PRIME) | flag | AtomFlags::ATOM;
    tx.set_top(Frame::Expr(expression));
    tx.push(Frame::Script(kind))
}

/// `'` in math.
pub(super) fn prime(tx: &mut Tx<'_>, mut expression: Expr) -> Result<(), Reject> {
    scriptable(expression, ScriptKind::Sup)?;
    if expression.atom.has(AtomFlags::SUP) && !expression.atom.has(AtomFlags::PRIME) {
        return Err(ErrorKind::DoubleSuperscript);
    }
    expression.atom.0 |= AtomFlags::SUP | AtomFlags::PRIME | AtomFlags::ATOM;
    tx.set_top(Frame::Expr(expression));
    Ok(())
}

/// Whether `c` is one of the Unicode scripts `KaTeX` reads as `^` or `_`.
pub(super) fn unicode(c: char) -> Option<ScriptKind> {
    match c {
        '\u{2080}'..='\u{208E}'
        | '\u{2090}'..='\u{2093}'
        | '\u{2095}'..='\u{209C}'
        | '\u{1D62}'..='\u{1D6A}'
        | '\u{2C7C}' => Some(ScriptKind::Sub),
        '\u{B2}'
        | '\u{B3}'
        | '\u{B9}'
        | '\u{2B0}'
        | '\u{2B2}'
        | '\u{2B3}'
        | '\u{2B7}'
        | '\u{2B8}'
        | '\u{2E1}'..='\u{2E3}'
        | '\u{1D2C}'
        | '\u{1D2E}'
        | '\u{1D30}'
        | '\u{1D31}'
        | '\u{1D33}'..='\u{1D3A}'
        | '\u{1D3C}'
        | '\u{1D3E}'..='\u{1D43}'
        | '\u{1D47}'..='\u{1D49}'
        | '\u{1D4D}'
        | '\u{1D4F}'
        | '\u{1D50}'
        | '\u{1D52}'
        | '\u{1D56}'..='\u{1D58}'
        | '\u{1D5B}'
        | '\u{1D5D}'..='\u{1D61}'
        | '\u{1D9C}'
        | '\u{1DA0}'
        | '\u{1DBB}'
        | '\u{1DBF}'
        | '\u{2070}'
        | '\u{2071}'
        | '\u{2074}'..='\u{207F}'
        | '\u{2C7D}' => Some(ScriptKind::Sup),
        _ => None,
    }
}

/// A Unicode script after an atom. `KaTeX` sets the script without looking for
/// an earlier one.
pub(super) fn attach_unicode(
    tx: &mut Tx<'_>,
    mut expression: Expr,
    kind: ScriptKind,
) -> Result<(), Reject> {
    scriptable(expression, kind)?;
    let flag = match kind {
        ScriptKind::Sup => AtomFlags::SUP,
        ScriptKind::Sub => AtomFlags::SUB,
    };
    expression.atom.0 = (expression.atom.0 & !AtomFlags::PRIME) | flag;
    tx.set_top(Frame::Expr(expression));
    Ok(())
}

/// `\limits` and `\nolimits`.
pub(super) fn limits(tx: &mut Tx<'_>, mut expression: Expr) -> Result<(), Reject> {
    if expression.mode != Mode::Math || !expression.atom.has(AtomFlags::OP) {
        return Err(ErrorKind::LimitsWithoutOperator);
    }
    expression.atom.0 &= !AtomFlags::PRIME;
    tx.set_top(Frame::Expr(expression));
    Ok(())
}

/// The command that was the operand of the script on top has its arguments.
pub(super) fn after_call(tx: &mut Tx<'_>, carried: Carried) {
    tx.pop();
    if carried.atom & AtomFlags::TAIL == 0 {
        return;
    }
    // The last atom is not the one the script is on.
    if let Frame::Expr(mut expression) = tx.top() {
        expression.atom = AtomFlags(carried.atom & !AtomFlags::TAIL);
        tx.set_top(Frame::Expr(expression));
    }
}

/// The operand is complete.
fn deliver(tx: &mut Tx<'_>, carried: Carried) {
    match tx.top() {
        Frame::Script(_) => after_call(tx, carried),
        Frame::Call(call) => args::advance(tx, call, carried),
        _ => debug_assert!(false, "only scripts and commands take operands"),
    }
}

/// Whether a script at the end of the argument of `call` takes the token that
/// follows the argument.
pub(super) fn takes_argument_script(call: Call) -> bool {
    args::callee(call).is_some_and(|id| id.command().facts.argument_script)
}

/// Whether the script on top ends such an argument here.
fn ends_argument(tx: &Tx<'_>) -> bool {
    matches!(tx.peek(1), Some(Frame::Expr(e)) if e.end == End::Argument)
        && matches!(tx.peek(2), Some(Frame::Call(call)) if takes_argument_script(call))
}

/// Drops the script on top, whose operand comes after the argument.
pub(super) fn end_argument_script(tx: &mut Tx<'_>) {
    tx.pop();
    tx.flags.0 &= !StateFlags::SCRIPT_RELAXED;
    if let Frame::Expr(mut argument) = tx.top() {
        argument.atom.0 |= AtomFlags::TAIL;
        tx.set_top(Frame::Expr(argument));
    }
}

/// What a script (`script`) or a primitive takes: a group, a symbol, or a
/// command that may stand unbraced.
pub(super) fn operand(
    tx: &mut Tx<'_>,
    terminal: Terminal<'_>,
    script: bool,
) -> Result<Flow, Reject> {
    let refused = ErrorKind::NotAllowedAsArgument;
    let mode = tx.mode();
    if script {
        // `KaTeX` skips spaces before the operand, but not after a `\relax`;
        // one is left there if a comment stands between.
        if terminal == Terminal::Space && tx.flags.has(StateFlags::SCRIPT_RELAXED) {
            return Err(refused);
        }
        if terminal != Terminal::Space {
            tx.flags.0 &= !StateFlags::SCRIPT_RELAXED;
        }
    }
    match terminal {
        // A primitive in math does not skip a space: `\big %\n (` fails.
        Terminal::Space if script => {}
        Terminal::Space if mode == Mode::Text => deliver(tx, Carried::default()),
        Terminal::EndGroup if script && ends_argument(tx) => {
            end_argument_script(tx);
            return Ok(Flow::Again);
        }
        Terminal::BeginGroup => expr::open_group(tx, End::Group { bgroup: false }, true)?,
        Terminal::Char { c, marks } => {
            if c == ']' && marks.is_empty() && tx.ctx().has(Ctx::IN_BRACKET) {
                return Err(ErrorKind::UnreachableClose);
            }
            character(tx, c, marks)?;
            deliver(tx, Carried::default());
        }
        Terminal::Command(id) => command(tx, id, script)?,
        Terminal::ControlSpace => command(tx, expr::control_space()?, script)?,
        Terminal::Verb { drawable, .. } => {
            expr::verb(tx, drawable)?;
            deliver(tx, Carried::default());
        }
        Terminal::Name("\\begingroup") => expr::open_group(tx, End::SemiSimple, true)?,
        Terminal::Name(_) => return Err(ErrorKind::UnknownCommand),
        _ => return Err(refused),
    }
    Ok(Flow::Done)
}

fn character(tx: &mut Tx<'_>, c: char, marks: &str) -> Result<(), Reject> {
    let refused = ErrorKind::NotAllowedAsArgument;
    if c == '$' {
        return Err(refused);
    }
    if c == '@' && super::cd::joins_arrows(tx) {
        return Err(ErrorKind::InvalidCharacter);
    }
    let strictness = tx.strictness();
    let math = tx.mode() == Mode::Math;
    let ctx = expr::operand_ctx(tx);
    if !expr::draws_character(strictness, ctx, tx.mode(), c)
        || !expr::draws_marks(strictness, ctx, tx.mode(), c, marks)
    {
        return Err(ErrorKind::InvalidCharacter);
    }
    let mut utf8 = [0; 4];
    if let Some(entry) = character_macro(c.encode_utf8(&mut utf8)) {
        let entry = entry.for_strictness(strictness);
        let operand = if math {
            entry.operand.math
        } else {
            entry.operand.text
        };
        if !operand || (!marks.is_empty() && !expr::is_symbol(tx, c, marks)) {
            return Err(refused);
        }
        // The body of the macro would read the new meaning.
        if super::macros::characters_redefined(tx) {
            return Err(ErrorKind::NotAllowedAsArgument);
        }
        return tx.expand(entry.expansion_cost);
    }
    let operand = if math {
        strictness.is_math_operand_char(c)
    } else {
        strictness.is_text_operand_char(c)
    };
    if operand && expr::is_symbol(tx, c, marks) {
        Ok(())
    } else {
        Err(refused)
    }
}

/// The dots that look at what follows them.
fn is_dots(name: &str) -> bool {
    matches!(
        name,
        "\\cdots" | "\\dotsb" | "\\dotsc" | "\\dotsm" | "\\dotso"
    )
}

/// Whether the operand is an argument of `\mathchoice`.
fn in_choice(tx: &Tx<'_>) -> bool {
    matches!(tx.top(), Frame::Call(call) if args::callee(call)
        .is_some_and(|id| id.command().name == "\\mathchoice"))
}

/// Whether the operand is the last argument of the command that takes it, and
/// that command does not take `\limits`, which would then follow the rest of
/// the expansion.
fn takes_last(tx: &Tx<'_>) -> bool {
    matches!(tx.top(), Frame::Call(call) if args::callee(call)
        .is_some_and(|id| usize::from(call.next_arg) + 1 == args::count(id.command())
            && !id.command().facts_for(tx.strictness()).limits))
}

fn command(tx: &mut Tx<'_>, id: CmdId, script: bool) -> Result<(), Reject> {
    let command = id.command();
    let refused = ErrorKind::NotAllowedAsArgument;
    match command.name {
        // `KaTeX` passes over it in a script, and nowhere else.
        "\\relax" if script => {
            tx.flags.0 |= StateFlags::SCRIPT_RELAXED;
            return Ok(());
        }
        "\\bgroup" => {
            expr::admit(tx, command)?;
            return expr::open_group(tx, End::Group { bgroup: true }, true);
        }
        _ => {}
    }
    let facts = command.facts_for(tx.strictness());
    let math = tx.mode() == Mode::Math;
    // What follows the atom would be the next argument of a primitive.
    let head = math && facts.operand_head && (script || takes_last(tx));
    let operand = head
        || if math {
            facts.operand.math
        } else {
            facts.operand.text
        };
    // `\dots` looks ahead: before an integral it starts with a space, which
    // cannot be an operand.
    // The other dots add `\,` before some characters, which `\mathchoice`
    // would take as its next argument.
    let looks_ahead = command.name == "\\dots" || !script && is_dots(command.name) && in_choice(tx);
    if !operand || looks_ahead || command.infix || facts.declaration.is_some() {
        return Err(refused);
    }
    expr::admit(tx, command)?;
    if args::count(command) == 0 {
        // `args::advance` does this for a command with arguments.
        let atom = if head {
            expr::head_tail(command.name, 0) | AtomFlags::TAIL
        } else {
            0
        };
        deliver(tx, Carried { atom });
        Ok(())
    } else {
        tx.push(Frame::Call(expr::new_call(id)))
    }
}
