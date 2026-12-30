//! `\left`, `\middle`, `\right` and the delimiters they and `\big` take.

use katex_catalog::{character_macro, is_delimiter};

use super::args::{self, Carried};
use super::check::Flow;
use super::expr;
use super::state::Tx;
use super::types::{
    AtomFlags, Call, Ctx, Delim, DelimiterGroup, End, Expr, Frame, GroupOpener, Reject,
};
use super::{ErrorKind, Mode, defs};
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

/// The delimiter that a terminal names, after paying for it. `braced`: braces
/// keep a `]` from ending the option around it.
fn read(tx: &mut Tx<'_>, terminal: Terminal<'_>, braced: bool) -> Result<Delim, Reject> {
    let invalid = ErrorKind::InvalidDelimiter;
    match terminal {
        Terminal::Char { c, marks: "" } => {
            if c == ']' && !braced && tx.ctx().has(Ctx::IN_BRACKET) {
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
    if args::callee(call).is_some_and(|id| id.command().katex_type == Some("delimsizing")) {
        if let Some(group) = call.group {
            return grouped(tx, call, group, terminal);
        }
        if let Some(opener) = opener(terminal) {
            let group = Some(DelimiterGroup {
                opener,
                read: false,
            });
            tx.set_top(Frame::Call(Call { group, ..call }));
            return Ok(Flow::Done);
        }
    }
    // In text a space is a symbol, and no delimiter.
    if terminal == Terminal::Space {
        return Err(ErrorKind::InvalidDelimiter);
    }
    let open = read(tx, terminal, false)?;
    let name = args::callee(call).map(|id| id.command().name);
    if name == Some("\\left") {
        let outer = tx.expr();
        tx.set_top(Frame::Expr(Expr {
            end: End::LeftRight { open },
            mode: Mode::Math,
            atom: AtomFlags::default(),
            infix_seen: false,
            ctx: outer
                .ctx
                .without(Ctx::OPERATOR | Ctx::NO_INFIX | Ctx::NO_OVER),
        }));
        tx.leftright_depth = tx.leftright_depth.saturating_add(1);
    } else {
        args::advance(tx, call, Carried::default());
    }
    Ok(Flow::Done)
}

/// The group that a terminal opens.
fn opener(terminal: Terminal<'_>) -> Option<GroupOpener> {
    match terminal {
        Terminal::BeginGroup => Some(GroupOpener::Brace),
        Terminal::Command(id) if id.command().name == "\\bgroup" => Some(GroupOpener::BGroup),
        Terminal::Name("\\begingroup") => Some(GroupOpener::BeginGroup),
        _ => None,
    }
}

/// Inside the group around the delimiter of a `\big` command: one delimiter,
/// with spaces, `\relax` and definitions, which leave nothing in the group.
fn grouped(
    tx: &mut Tx<'_>,
    mut call: Call,
    mut group: DelimiterGroup,
    terminal: Terminal<'_>,
) -> Result<Flow, Reject> {
    let closer = match terminal {
        Terminal::EndGroup => Some(GroupOpener::Brace),
        Terminal::Command(id) if id.command().name == "\\egroup" => Some(GroupOpener::BGroup),
        Terminal::Name("\\endgroup") => Some(GroupOpener::BeginGroup),
        Terminal::Space => return Ok(Flow::Done),
        Terminal::Command(id) if id.command().name == "\\relax" => return Ok(Flow::Done),
        Terminal::Command(id) if defs::kind(id.command().name).is_some() => {
            defs::start_in_delimiter(tx, id)?;
            return Ok(Flow::Done);
        }
        _ => None,
    };
    let Some(closer) = closer else {
        if group.read {
            return Err(ErrorKind::InvalidDelimiter);
        }
        read(tx, terminal, group.opener == GroupOpener::Brace)?;
        group.read = true;
        call.group = Some(group);
        tx.set_top(Frame::Call(call));
        return Ok(Flow::Done);
    };
    // `\egroup` stands for `}`, but an argument is collected by its braces
    // alone, so there the two may not be mixed.
    let mixed = closer != group.opener;
    let matches = closer == group.opener
        || (closer != GroupOpener::BeginGroup && group.opener != GroupOpener::BeginGroup);
    if !matches || (mixed && tx.ctx().has(Ctx::SCANNED)) {
        return Err(ErrorKind::UnmatchedCloser);
    }
    if !group.read {
        return Err(ErrorKind::InvalidDelimiter);
    }
    call.group = None;
    args::advance(tx, call, Carried::default());
    Ok(Flow::Done)
}
