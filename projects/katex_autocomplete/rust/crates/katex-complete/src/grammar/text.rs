//! Math inside text: `$...$` and `\(...\)` (design section 5).
//!
//! The math inherits the context of the text, its font included, and only the
//! partner of the opener closes it.

use super::args::Carried;
use super::state::Tx;
use super::types::{AtomFlags, Ctx, End, Expr, Frame, Reject};
use super::{ErrorKind, Mode, expr};

/// `$` or `\(` in text; `end` is [`End::Dollar`] or [`End::Paren`].
pub(super) fn open(tx: &mut Tx<'_>, end: End) -> Result<(), Reject> {
    let ctx = tx
        .ctx()
        .without(Ctx::STYLE | Ctx::IN_BRACKET | Ctx::NO_INFIX | Ctx::NO_OVER);
    tx.push(Frame::Expr(Expr {
        end,
        mode: Mode::Math,
        atom: AtomFlags::default(),
        infix_seen: false,
        ctx,
    }))
}

/// `$` or `\)` in math; `end` is what the list on top must be ended by.
pub(super) fn close(tx: &mut Tx<'_>, expression: Expr, end: End) -> Result<(), Reject> {
    if expression.end != end {
        return Err(ErrorKind::UnmatchedCloser);
    }
    tx.pop();
    match tx.top() {
        Frame::Expr(below) => expr::deliver(tx, below, None, Carried::default()),
        _ => debug_assert!(false, "math in text stands in a list"),
    }
    Ok(())
}
