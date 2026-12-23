//! Costs against `KaTeX`'s `maxExpand` inside `\set`, `\Set` and `\Braket`,
//! which expand their argument token by token before it is parsed, so every
//! token costs, a macro its walked cost, once for each walker around it.

use katex_catalog::{Command, character_macro};

use super::state::{MAX_EXPAND, Tx};
use super::types::{Call, Ctx, End, Frame, Reject, StateFlags};
use super::{ErrorKind, Mode, args};
use crate::Terminal;

/// What the text that completes one frame may cost inside one walker.
const RESERVE: usize = 16;

/// Whether the command expands its argument itself.
pub(super) fn walks(tx: &Tx<'_>, command: &Command) -> bool {
    command.facts_for(tx.strictness()).arg_token_cost > 0
}

/// Whether the call is of `\set`, `\Set` or `\Braket`.
pub(super) fn is_walker(tx: &Tx<'_>, call: Call) -> bool {
    args::callee(call).is_some_and(|id| walks(tx, id.command()))
}

/// The number of walkers around the top, and the frames from the outermost
/// argument of one upwards.
fn walkers(tx: &Tx<'_>) -> (usize, usize) {
    let (mut count, mut outermost) = (0, 0);
    for below in 0..tx.depth() {
        let argument = matches!(tx.peek(below), Some(Frame::Expr(e)) if e.end == End::Argument);
        if argument && matches!(tx.peek(below + 1), Some(Frame::Call(c)) if is_walker(tx, c)) {
            count += 1;
            outermost = below + 1;
        }
    }
    (count, outermost)
}

/// Whether `KaTeX` expands the terminal.
pub(super) fn expands(tx: &Tx<'_>, terminal: Terminal<'_>) -> bool {
    match terminal {
        Terminal::Command(id) => id.command().facts_for(tx.strictness()).expansion_cost > 0,
        Terminal::Char { c, .. } => character_macro(c.encode_utf8(&mut [0; 4])).is_some(),
        _ => false,
    }
}

/// Pays for a token that a walker reads, and refuses what it would rewrite or
/// cannot expand.
pub(super) fn charge(tx: &mut Tx<'_>, terminal: Terminal<'_>) -> Result<(), Reject> {
    let strictness = tx.strictness();
    let (mut walked, mut expansion, mut bar) = (1, 0, 0);
    match terminal {
        Terminal::Command(id) => {
            let facts = id.command().facts_for(strictness);
            (walked, expansion) = (facts.walked_cost, facts.expansion_cost);
            bar = u16::from(id.command().name == "\\|");
        }
        Terminal::Char { c, marks } => {
            let mut utf8 = [0; 4];
            if let Some(entry) = character_macro(c.encode_utf8(&mut utf8)) {
                let entry = entry.for_strictness(strictness);
                (walked, expansion) = (entry.walked_cost, entry.expansion_cost);
            }
            bar = u16::from(c == '|' && marks.is_empty());
        }
        // Neither `\\verb` nor `\\begingroup` can be expanded.
        Terminal::Verb { .. } | Terminal::Name(_) => {
            return Err(ErrorKind::NotAllowedAsArgument);
        }
        _ => {}
    }
    let (count, outermost) = walkers(tx);
    // Text is expanded with the definitions of math. A walker that is called in
    // text expands its whole argument there, so math in it gets the definitions
    // of text: `\text{\set{$©$}}` puts `\textcircled` into math.
    let called_in_text = count > 0
        && (outermost + 1..tx.depth())
            .find_map(|below| match tx.peek(below) {
                Some(Frame::Expr(around)) => Some(around.mode),
                _ => None,
            })
            .is_some_and(|mode| mode == Mode::Text);
    if (tx.mode() == Mode::Text || called_in_text) && (expansion > 0 || walked > 1) {
        return Err(ErrorKind::NotAllowedAsArgument);
    }
    // `|` and `\|` become `\middle` in a list, and break any other place.
    if bar > 0 && (tx.mode() == Mode::Text || !matches!(tx.top(), Frame::Expr(_))) {
        return Err(ErrorKind::NotAllowedAsArgument);
    }
    let cost = usize::from(walked.max(1) + 20 * bar) * count.max(1);
    tx.expansions = tx
        .expansions
        .saturating_add(u16::try_from(cost).unwrap_or(u16::MAX));
    if tx.expansions > MAX_EXPAND {
        return Err(ErrorKind::ExpansionLimit);
    }
    Ok(())
}

/// What `\hspace*` costs a walker beyond `\hspace` and its `*`: it also draws
/// a `\rule`, whose arguments are walked.
const STARRED_SPACE: usize = 11;

/// Pays for the `*` that a call takes. The catalog measured the commands
/// without it.
pub(super) fn starred(tx: &mut Tx<'_>, call: Call) -> Result<(), Reject> {
    let name = args::callee(call).map(|id| id.command().name);
    // `\tag*` costs what `\tag` costs.
    if name == Some("\\tag") {
        return Ok(());
    }
    if !tx.walked {
        return tx.expand(1);
    }
    if name == Some("\\hspace") {
        let cost = STARRED_SPACE * walkers(tx).0.max(1);
        tx.expansions = tx
            .expansions
            .saturating_add(u16::try_from(cost).unwrap_or(u16::MAX));
        if tx.expansions > MAX_EXPAND {
            return Err(ErrorKind::ExpansionLimit);
        }
    }
    Ok(())
}

/// Keeps enough of the budget inside a walker to close what is open.
pub(super) fn reserve(tx: &Tx<'_>) -> Result<(), Reject> {
    if !tx.ctx().has(Ctx::WALKED) || tx.flags.has(StateFlags::COMPLETING) {
        return Ok(());
    }
    let (count, frames) = walkers(tx);
    if usize::from(tx.expansions) + RESERVE * count * frames > usize::from(MAX_EXPAND) {
        return Err(ErrorKind::ExpansionLimit);
    }
    Ok(())
}

/// A walker may only be called if its argument can still be closed.
pub(super) fn room_for_walker(tx: &Tx<'_>) -> Result<(), Reject> {
    let count = walkers(tx).0 + 1;
    if usize::from(tx.expansions) + 2 * RESERVE * count > usize::from(MAX_EXPAND)
        && !tx.flags.has(StateFlags::COMPLETING)
    {
        return Err(ErrorKind::ExpansionLimit);
    }
    Ok(())
}
