//! The arrows of `CD` (design section 5).
//!
//! `KaTeX` parses a row of `CD` as one list and then looks for `@` among the
//! nodes at its top level. The arrow character, and for `<>AV` the two copies
//! that end the labels, must be bare nodes of that list. So nothing that wraps
//! or splices nodes is accepted at that level: no infix, no declaration, no
//! script on a part of an arrow, and none of the macros that hand on their
//! argument unbraced.

use katex_catalog::Command;

use super::check::Flow;
use super::state::Tx;
use super::types::{AtomFlags, Call, Ctx, End, Expr, Frame, Reject};
use super::{ErrorKind, Mode, args, env, expr};
use crate::Terminal;

/// Whether the list is read by `CD` itself: a cell or a label of an arrow.
pub(super) fn is_top(end: End) -> bool {
    match end {
        End::Cell(cell) => env::is_cd(cell.env),
        End::CdLabel { .. } => true,
        _ => false,
    }
}

/// Whether the command would hide or forge a part of an arrow here.
pub(super) fn forbids(end: End, command: &Command, declaration: bool) -> bool {
    if !is_top(end) {
        return false;
    }
    // `\mod` and its kin splice their argument; `\char` can make an `@`.
    command.infix
        || declaration
        || matches!(
            command.name,
            "\\mod" | "\\pod" | "\\pmod" | "\\char" | "\\@char"
        )
        // A row cannot end inside a label.
        || matches!(end, End::CdLabel { .. })
            && matches!(command.name, "\\\\" | "\\cr" | "\\newline")
}

/// Whether the list is an argument that joins a label of an arrow without its
/// braces, so that a declaration in it takes the arrow characters that follow.
pub(super) fn joins_label(tx: &Tx<'_>) -> bool {
    matches!(joined(tx, 0), Some(End::CdLabel { .. }))
}

/// Whether what is read now joins a list of `CD` without braces, where an `@`
/// would start an arrow that the state does not know of.
pub(super) fn joins_arrows(tx: &Tx<'_>) -> bool {
    // A bare argument has no list of its own.
    let bare = matches!(tx.peek(0), Some(Frame::Call(call)) if splices(call));
    joined(tx, usize::from(bare)).is_some_and(is_top)
}

/// Whether the command puts its argument into the list around it.
fn splices(call: Call) -> bool {
    args::callee(call)
        .is_some_and(|id| matches!(id.command().name, "\\set" | "\\mod" | "\\pod" | "\\pmod"))
}

/// The end of the list that takes over what is in the frame `below` the top,
/// if that frame is, or stands in, an argument that is spliced.
fn joined(tx: &Tx<'_>, mut below: usize) -> Option<End> {
    loop {
        match (tx.peek(below), tx.peek(below + 1)) {
            (Some(Frame::Expr(e)), Some(Frame::Call(call)))
                if e.end == End::Argument && splices(call) =>
            {
                below += 2;
            }
            (Some(Frame::Expr(e)), _) => return (below > 0).then_some(e.end),
            // An operand has no list of its own.
            (Some(Frame::Script(_) | Frame::Call(_)), _) => below += 1,
            _ => return None,
        }
    }
}

/// `@` in a cell: the arrow character comes next.
pub(super) fn arrow(tx: &mut Tx<'_>, expression: Expr) -> Result<(), Reject> {
    if matches!(expression.end, End::CdLabel { .. }) {
        return Err(ErrorKind::InvalidCharacter);
    }
    tx.push(Frame::Expr(Expr {
        end: End::CdLabel {
            arrow: 0,
            second: false,
        },
        mode: Mode::Math,
        atom: AtomFlags::default(),
        infix_seen: false,
        ctx: expression.ctx.without(Ctx::STYLE),
    }))
}

/// The arrow is complete; no script may follow its last character.
fn close(tx: &mut Tx<'_>) {
    tx.pop();
    match tx.top() {
        Frame::Expr(mut cell) => {
            cell.atom = AtomFlags(AtomFlags::SEALED);
            tx.set_top(Frame::Expr(cell));
        }
        _ => debug_assert!(false, "an arrow stands in a cell"),
    }
}

/// A terminal after `@`: the arrow character, or what a label holds.
pub(super) fn step(
    tx: &mut Tx<'_>,
    mut expression: Expr,
    terminal: Terminal<'_>,
) -> Result<Flow, Reject> {
    let End::CdLabel { arrow, second } = expression.end else {
        return expr::step(tx, expression, terminal);
    };
    let c = match terminal {
        Terminal::Char { c, marks: "" } => u8::try_from(c).ok(),
        _ => None,
    };
    let (arrow, second) = if arrow == 0 {
        match c {
            _ if terminal == Terminal::Space => return Ok(Flow::Done),
            // A walker reads a `|` as its bar, not as the arrow. `\set` and
            // `\Set` do so for the first one only; which one that is is not
            // tracked.
            Some(b'|') if expression.ctx.has(Ctx::WALKED) => {
                return Err(ErrorKind::NotAllowedAsArgument);
            }
            Some(b'=' | b'|' | b'.') => {
                close(tx);
                return Ok(Flow::Done);
            }
            Some(c @ (b'<' | b'>' | b'A' | b'V')) => (c, false),
            _ => return Err(ErrorKind::InvalidCharacter),
        }
    } else if c == Some(arrow) {
        if second {
            close(tx);
            return Ok(Flow::Done);
        }
        (arrow, true)
    } else {
        return expr::step(tx, expression, terminal);
    };
    // The next label starts after a character that takes no script.
    expression.end = End::CdLabel { arrow, second };
    expression.atom = AtomFlags(AtomFlags::SEALED);
    expression.infix_seen = false;
    tx.set_top(Frame::Expr(expression));
    Ok(Flow::Done)
}
