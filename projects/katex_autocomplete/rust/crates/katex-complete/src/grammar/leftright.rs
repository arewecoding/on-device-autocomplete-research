//! `\left`, `\middle`, `\right` and the delimiters they and `\big` take.

use katex_catalog::{character_macro, is_delimiter};

use super::args::{self, Carried};
use super::check::Flow;
use super::expr;
use super::state::Tx;
use super::types::{AtomFlags, Call, Ctx, Delim, End, Expr, Frame, Reject};
use super::{ErrorKind, Mode};
use crate::{CmdId, Terminal};

/// `\left`, which opens its body once it has its delimiter.
pub(super) fn left(tx: &mut Tx<'_>, id: CmdId) -> Result<(), Reject> {
    expr::admit(tx, id.command())?;
    tx.push(Frame::Call(expr::new_call(id)))
}

/// `\right`, which ends the body on top.
pub(super) fn right(tx: &mut Tx<'_>, expression: Expr, id: CmdId) -> Result<(), Reject> {
    expr::admit(tx, id.command())?;
    if !matches!(expression.end, End::LeftRight { .. }) {
        return Err(ErrorKind::UnmatchedCloser);
    }
    tx.leftright_depth = tx.leftright_depth.saturating_sub(1);
    tx.set_top(Frame::Call(expr::new_call(id)));
    Ok(())
}

/// `\middle`, at any depth inside `\left ... \right`.
pub(super) fn middle(tx: &mut Tx<'_>, id: CmdId) -> Result<(), Reject> {
    expr::admit(tx, id.command())?;
    // A tag is read again where no `\left` is open.
    if tx.leftright_depth == 0 || tx.ctx().has(Ctx::IN_TAG) {
        return Err(ErrorKind::MiddleWithoutLeft);
    }
    tx.push(Frame::Call(expr::new_call(id)))
}

/// The delimiter that a terminal names, after paying for it.
fn read(tx: &mut Tx<'_>, terminal: Terminal<'_>) -> Result<Delim, Reject> {
    let invalid = ErrorKind::InvalidDelimiter;
    match terminal {
        Terminal::Char { c, marks: "" } => {
            if c == ']' && tx.ctx().has(Ctx::IN_BRACKET) {
                return Err(ErrorKind::UnreachableClose);
            }
            let mut utf8 = [0; 4];
            let text: &str = c.encode_utf8(&mut utf8);
            if !is_delimiter(text) {
                return Err(invalid);
            }
            if let Some(entry) = character_macro(text) {
                tx.expand(entry.for_strictness(tx.strictness()).expansion_cost)?;
            }
            Ok(Delim::Char(c))
        }
        Terminal::Command(id) => {
            let command = id.command();
            if !is_delimiter(command.name) {
                return Err(invalid);
            }
            tx.expand(command.facts_for(tx.strictness()).expansion_cost)?;
            Ok(Delim::Command(id))
        }
        _ => Err(invalid),
    }
}

/// The delimiter of the command on top.
pub(super) fn delimiter(
    tx: &mut Tx<'_>,
    call: Call,
    terminal: Terminal<'_>,
) -> Result<Flow, Reject> {
    // In text a space is a symbol, and no delimiter.
    if terminal == Terminal::Space {
        return Err(ErrorKind::InvalidDelimiter);
    }
    let open = read(tx, terminal)?;
    let name = args::callee(call).map(|id| id.command().name);
    if name == Some("\\left") {
        let outer = tx.expr();
        tx.set_top(Frame::Expr(Expr {
            end: End::LeftRight { open },
            mode: Mode::Math,
            atom: AtomFlags::default(),
            infix_seen: false,
            ctx: outer.ctx.without(Ctx::NO_INFIX | Ctx::NO_OVER),
        }));
        tx.leftright_depth = tx.leftright_depth.saturating_add(1);
    } else {
        args::advance(tx, call, Carried::default());
    }
    Ok(Flow::Done)
}
