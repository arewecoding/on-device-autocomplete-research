//! `\over`, `\above` and the other infix commands: one in each expression.

use super::args::{self, Carried};
use super::state::Tx;
use super::types::{Ctx, Expr, Frame, Reject};
use super::{ErrorKind, expr};
use crate::CmdId;

/// An infix command in list position. `\above` reads its size next.
pub(super) fn open(tx: &mut Tx<'_>, mut expression: Expr, id: CmdId) -> Result<(), Reject> {
    let command = id.command();
    expr::admit(tx, command)?;
    if expression.infix_seen || expression.ctx.has(Ctx::NO_INFIX | Ctx::NO_OVER) {
        return Err(ErrorKind::DoubleInfix);
    }
    expression.infix_seen = true;
    // What follows is inside a fraction: no symbol of an operator name.
    expression.ctx = expression.ctx.without(Ctx::OPERATOR);
    if args::count(command) == 0 {
        expr::deliver(tx, expression, Some(id), Carried::default());
        Ok(())
    } else {
        tx.set_top(Frame::Expr(expression));
        tx.push(Frame::Call(expr::new_call(id)))
    }
}
