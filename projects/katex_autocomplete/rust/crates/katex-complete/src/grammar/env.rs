//! Environments: `\begin`, `\end`, rows, cells and `\hline` (design section 5).
//!
//! A cell is an expression of its own. `\begin` reads a name and, for some
//! environments, an argument; then the cell replaces that literal. `\end`
//! reads the name of the cell on top and both disappear.

use katex_catalog::{Environment, MaxColumns, environments};

use super::args::Carried;
use super::literal::envname::EnvName;
use super::literal::preamble::{Kind, Preamble};
use super::state::Tx;
use super::types::{AtomFlags, Cell, Ctx, End, EnvId, Expr, Frame, Literal, Reject, StateFlags};
use super::{ErrorKind, Mode, expr};
use crate::{CmdId, Terminal};

/// The catalog entry of an environment.
pub(super) fn environment(id: EnvId) -> Option<&'static Environment> {
    environments().get(usize::from(id.0))
}

/// Whether the environment is `CD`, whose rows `KaTeX` reads in its own way.
pub(super) fn is_cd(id: EnvId) -> bool {
    environment(id).is_some_and(|e| e.name == "CD")
}

/// `\begin`, which reads the name next.
pub(super) fn begin(tx: &mut Tx<'_>, id: CmdId) -> Result<(), Reject> {
    expr::admit(tx, id.command())?;
    let ctx = tx.ctx();
    // The tag is read a second time, outside the environment it was written
    // in, and an environment inside it would consume it again.
    if ctx.has(Ctx::IN_TAG) {
        return Err(ErrorKind::NotAllowedAsArgument);
    }
    // A pending tag is drawn by the environment that consumes it, in its font.
    if tx.flags.has(StateFlags::TAG_SET) && ctx.has(Ctx::BOLD | Ctx::ITALIC | Ctx::SANS | Ctx::MONO)
    {
        return Err(ErrorKind::InvalidCharacter);
    }
    tx.push(Frame::Literal(Literal::Begin(EnvName::begin(
        tx.math_mode(),
    ))))
}

/// The argument that an environment takes before its first cell.
fn preamble_kind(name: &str) -> Option<Kind> {
    match name {
        "array" | "darray" => Some(Kind::Array),
        "subarray" => Some(Kind::Subarray),
        "alignat" | "alignat*" | "alignedat" => Some(Kind::Alignat),
        _ if name.ends_with("matrix*") => Some(Kind::Matrix),
        _ => None,
    }
}

/// The name after `\begin` is complete.
pub(super) fn named(tx: &mut Tx<'_>, name: EnvName) {
    let Some(id) = name.environment().map(EnvId) else {
        debug_assert!(false, "the name is complete");
        return;
    };
    match environment(id).and_then(|e| preamble_kind(e.name)) {
        Some(kind) => tx.set_top(Frame::Literal(Literal::Preamble {
            env: id,
            preamble: Preamble::new(kind),
        })),
        None => open(tx, id, 0),
    }
}

/// Replaces the literal on top with the first cell of the environment.
/// `columns` is what its argument allows.
pub(super) fn open(tx: &mut Tx<'_>, id: EnvId, columns: u16) {
    let Some(environment) = environment(id) else {
        debug_assert!(false, "the environment exists");
        return;
    };
    let mut ctx = tx
        .ctx()
        .without(Ctx::STYLE | Ctx::OPERATOR)
        .without(Ctx::NO_INFIX | Ctx::NO_OVER);
    if environment.has_cr {
        ctx = ctx.with(Ctx::HAS_CR);
    }
    let max_cols = match environment.max_columns_for(tx.strictness()) {
        MaxColumns::Unlimited => 0,
        MaxColumns::Preamble | MaxColumns::TwiceArgument => columns,
        MaxColumns::Fixed(limit) => limit.into(),
    };
    tx.set_top(Frame::Expr(Expr {
        end: End::Cell(Cell {
            env: id,
            col: 0,
            max_cols,
            row: 0,
            // `CD` does not look for `\hline`.
            row_start: environment.name != "CD",
            relax_seen: false,
        }),
        mode: Mode::Math,
        atom: AtomFlags::default(),
        infix_seen: false,
        ctx,
    }));
}

/// `\end`, which reads the name of the cell on top next.
pub(super) fn end(tx: &mut Tx<'_>, expression: Expr, id: CmdId) -> Result<(), Reject> {
    expr::admit(tx, id.command())?;
    let End::Cell(cell) = expression.end else {
        return Err(ErrorKind::UnmatchedCloser);
    };
    let name = EnvName::end(cell.env.0, tx.math_mode());
    // Closing must work however deep the environment is.
    tx.push_argument(Frame::Literal(Literal::End(name)))
}

/// The name after `\end` is complete: the environment becomes an atom.
pub(super) fn close(tx: &mut Tx<'_>) {
    tx.pop();
    let Frame::Expr(Expr {
        end: End::Cell(cell),
        ..
    }) = tx.top()
    else {
        debug_assert!(false, "`\\end` is read on top of a cell");
        return;
    };
    // `equation` has no rows that carry tags, but its end takes a pending one.
    if environment(cell.env).is_some_and(|e| e.collects_tags || e.name.starts_with("equation")) {
        tx.flags.0 &= !StateFlags::TAG_SET;
    }
    tx.pop();
    match tx.top() {
        Frame::Expr(below) => expr::deliver(tx, below, None, Carried::default()),
        _ => debug_assert!(false, "an environment stands in a list"),
    }
}

/// Puts an empty cell on top.
fn next_cell(tx: &mut Tx<'_>, mut expression: Expr, cell: Cell) {
    expression.end = End::Cell(cell);
    expression.atom = AtomFlags::default();
    expression.infix_seen = false;
    // A cell is a group of its own.
    tx.end_scope();
    tx.set_top(Frame::Expr(expression));
}

/// `&`.
pub(super) fn ampersand(tx: &mut Tx<'_>, expression: Expr) -> Result<(), Reject> {
    let End::Cell(mut cell) = expression.end else {
        return Err(ErrorKind::AmpersandOutsideAlignment);
    };
    let next = cell.col.saturating_add(1);
    if cell.max_cols != 0 && next >= cell.max_cols {
        return Err(ErrorKind::TooManyColumns);
    }
    cell.col = next;
    cell.row_start = false;
    next_cell(tx, expression, cell);
    Ok(())
}

/// `\\`, `\newline` or `\cr` in a cell. The last two leave a `\relax` behind,
/// which is the one that may stand before `\hline`.
pub(super) fn row_break(tx: &mut Tx<'_>, expression: Expr, mut cell: Cell, relax: bool) {
    cell.col = 0;
    cell.row = cell.row.saturating_add(1);
    cell.row_start = !is_cd(cell.env);
    cell.relax_seen = relax;
    if environment(cell.env).is_some_and(|e| e.collects_tags) {
        tx.flags.0 &= !StateFlags::TAG_SET;
    }
    next_cell(tx, expression, cell);
}

/// Notes whether `terminal` ends the start of a row, where `\hline` can stand:
/// only spaces, one `\relax` and other lines may come before it.
pub(super) fn leave_row_start(tx: &mut Tx<'_>, expression: &mut Expr, terminal: Terminal<'_>) {
    let End::Cell(mut cell) = expression.end else {
        return;
    };
    if !cell.row_start || terminal == Terminal::Space {
        return;
    }
    let name = match terminal {
        Terminal::Command(id) => id.command().name,
        _ => "",
    };
    match name {
        "\\hline" | "\\hdashline" => return,
        "\\relax" if !cell.relax_seen => cell.relax_seen = true,
        _ => cell.row_start = false,
    }
    expression.end = End::Cell(cell);
    tx.set_top(Frame::Expr(*expression));
}

/// `\hline` or `\hdashline`.
pub(super) fn hline(tx: &mut Tx<'_>, mut expression: Expr) -> Result<(), Reject> {
    let End::Cell(mut cell) = expression.end else {
        return Err(ErrorKind::MisplacedHline);
    };
    if !cell.row_start {
        return Err(ErrorKind::MisplacedHline);
    }
    // A `\relax` after a line is the content of the first cell.
    cell.relax_seen = true;
    expression.end = End::Cell(cell);
    tx.set_top(Frame::Expr(expression));
    Ok(())
}
