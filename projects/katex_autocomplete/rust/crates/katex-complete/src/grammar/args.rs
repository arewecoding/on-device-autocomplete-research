//! The arguments of a command (design section 4).

use katex_catalog::{ArgType, BodyKind, Command};

use super::check::{Flow, is_char};
use super::literal::color::Color;
use super::literal::number::CharNumber;
use super::literal::size::{Form, Size, Units};
use super::literal::verbatim::{HtmlData, IncludeOptions, Verbatim};
use super::state::Tx;
use super::types::{AtomFlags, Brace, Call, CmdRef, Ctx, End, Expr, Frame, Literal, Reject};
use super::{ErrorKind, Mode, budget, expr, leftright, macros, script};
use crate::{CmdId, Terminal};

/// What an argument hands on to the atom its command becomes.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Carried {
    pub(super) atom: u8,
}

/// How one argument is read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Slot {
    /// Braces, or one token that is a whole expression.
    Scanned(Mode),
    /// What a `TeX` primitive or a script takes.
    Operand,
    Delimiter,
    Color,
    Size(Form),
    Url,
    Raw,
    HtmlData,
    IncludeOptions,
    Number,
    /// The math style of `\genfrac`.
    Style,
}

/// How many arguments the grammar reads for the command.
pub(super) fn count(command: &Command) -> usize {
    if command.name == "\\char" {
        1
    } else {
        command.args.len()
    }
}

/// The catalog entry a frame stands for. User macros are T7.
pub(super) fn callee(call: Call) -> Option<CmdId> {
    match call.callee {
        CmdRef::Catalog(id) => Some(id),
        CmdRef::User(_) => None,
    }
}

/// The argument the call reads next, and whether it is optional.
pub(super) fn slot(call: Call, mode: Mode) -> Option<(Slot, bool)> {
    let command = callee(call)?.command();
    let index = usize::from(call.next_arg);
    if matches!(command.name, "\\char" | "\\@char") {
        return Some((Slot::Number, false));
    }
    let kind = *command.args.get(index)?;
    let optional = index < usize::from(command.optional_args);
    let slot = match (command.name, index, kind) {
        ("\\genfrac", 3, _) => Slot::Style,
        ("\\genfrac" | "\\raisebox", _, ArgType::Size) => Slot::Size(Form::Braced),
        ("\\hspace", _, ArgType::Size) => Slot::Size(Form::Hspace),
        ("\\rule", _, ArgType::Size) if optional => Slot::Size(Form::Bracket),
        ("\\rule", _, ArgType::Size) if call.unbraced => Slot::Size(Form::Bare),
        ("\\htmlData", 0, _) => Slot::HtmlData,
        ("\\includegraphics", 0, _) => Slot::IncludeOptions,
        // Without its index `\sqrt` takes its body as a primitive does.
        ("\\sqrt", 1, _) if call.skipped => Slot::Operand,
        (_, _, ArgType::Math) => Slot::Scanned(Mode::Math),
        (_, _, ArgType::Text | ArgType::Hbox) => Slot::Scanned(Mode::Text),
        (_, _, ArgType::Original) => Slot::Scanned(mode),
        (_, _, ArgType::Primitive) if is_delimiter_command(command) => Slot::Delimiter,
        (_, _, ArgType::Primitive) => Slot::Operand,
        (_, _, ArgType::Color) => Slot::Color,
        (_, _, ArgType::Size) => Slot::Size(Form::Mandatory),
        (_, _, ArgType::Url) => Slot::Url,
        (_, _, ArgType::Raw) => Slot::Raw,
    };
    Some((slot, optional))
}

fn is_delimiter_command(command: &Command) -> bool {
    matches!(
        command.katex_type,
        Some("delimsizing" | "leftright" | "leftright-right" | "middle")
    )
}

/// Which of a command's size arguments is the one at `index`.
fn size_index(command: &Command, index: usize) -> usize {
    command
        .args
        .iter()
        .take(index)
        .filter(|&&kind| kind == ArgType::Size)
        .count()
}

/// The automaton of a literal slot.
pub(super) fn literal(tx: &Tx<'_>, call: Call, slot: Slot) -> Option<Literal> {
    Some(match slot {
        Slot::Color => Literal::Color(Color::default()),
        Slot::Size(form) => {
            let command = callee(call)?.command();
            let index = size_index(command, usize::from(call.next_arg));
            let units = command.facts_for(tx.strictness()).units_of_size(index);
            let units = match tx.mode() {
                Mode::Math => units.math,
                Mode::Text => units.text,
            };
            Literal::Size(Size::new(form, Units::from(units)))
        }
        Slot::Url | Slot::Raw => Literal::Verbatim(Verbatim::default()),
        Slot::HtmlData => Literal::HtmlData(HtmlData::default()),
        Slot::IncludeOptions => Literal::Include(IncludeOptions::default()),
        Slot::Number => {
            let font = expr::code_font(tx.strictness(), tx.ctx(), tx.mode());
            // `\char` expands to `\@char`, whose number stands in braces.
            Literal::Number(if callee(call)?.command().name == "\\@char" {
                CharNumber::braced(font)
            } else {
                CharNumber::new(font)
            })
        }
        _ => return None,
    })
}

/// One argument of the call on top is complete.
pub(super) fn advance(tx: &mut Tx<'_>, mut call: Call, mut carried: Carried) {
    let Some(id) = callee(call) else {
        debug_assert!(false, "user macros are not called yet");
        return;
    };
    call.next_arg = call.next_arg.saturating_add(1);
    if usize::from(call.next_arg) < count(id.command()) {
        tx.set_top(Frame::Call(call));
        return;
    }
    tx.pop();
    let top = tx.top();
    // A macro that was an operand: what follows its first atom ends the list.
    let command = id.command();
    if !matches!(top, Frame::Expr(_))
        && carried.atom & AtomFlags::TAIL == 0
        && tx.mode() == Mode::Math
        && command.facts_for(tx.strictness()).operand_head
    {
        carried.atom = expr::head_tail(command.name, carried.atom) | AtomFlags::TAIL;
    }
    match top {
        Frame::Expr(expression) => expr::deliver(tx, expression, Some(id), carried),
        // The command was the operand of a script or of a primitive.
        Frame::Script(_) => script::after_call(tx, carried),
        // So the last atom there is the last one of the primitive too.
        Frame::Call(outer) if carried.atom & AtomFlags::TAIL != 0 => {
            advance(tx, outer, carried);
        }
        Frame::Call(outer) => advance(tx, outer, Carried::default()),
        Frame::Literal(_) | Frame::Def(_) => debug_assert!(false, "no call is inside these"),
    }
}

/// The braces of an argument have closed.
pub(super) fn close_argument(tx: &mut Tx<'_>, call: Call, contents: Expr) {
    if is_delimited(call) {
        tx.leftright_depth = tx.leftright_depth.saturating_sub(1);
    }
    // What `\set` reads joins the list around it, an infix command too.
    let infix = contents.infix_seen && callee(call).is_some_and(|id| id.command().name == "\\set");
    let carried = Carried {
        atom: contents.atom.0 & !AtomFlags::INFIX_JUST,
    };
    advance(tx, call, carried);
    if let (true, Frame::Expr(mut around)) = (infix, tx.top()) {
        around.infix_seen = true;
        tx.set_top(Frame::Expr(around));
    }
}

/// Whether the arguments of the call stand inside `\left ... \right`.
fn is_delimited(call: Call) -> bool {
    callee(call).is_some_and(|id| {
        let facts = id.command().facts;
        facts.body == BodyKind::Delimited
    })
}

/// Whether `KaTeX` writes the argument of this macro straight into the list
/// around it, where it is still part of the body of an operator name.
pub(super) fn splices_argument(name: &str) -> bool {
    matches!(
        name,
        "\\mod" | "\\pod" | "\\pmod" | "\\set" | "\\TextOrMath"
    )
}

/// The expression of an argument of the call on top.
fn argument(tx: &Tx<'_>, call: Call, mode: Mode, end: End) -> Expr {
    let mut ctx = tx
        .ctx()
        .without(Ctx::STYLE | Ctx::DELIMITER)
        .with(Ctx::SCANNED);
    if !callee(call).is_some_and(|id| splices_argument(id.command().name)) {
        ctx = ctx.without(Ctx::OPERATOR);
    }
    // A walker expands a macro inside an option before the option is read,
    // which takes the braces off its arguments.
    let stripped = tx.ctx().has(Ctx::WALKED)
        && callee(call).is_some_and(|id| id.command().macro_body.is_some());
    ctx = if matches!(end, End::Bracket(_)) {
        ctx.with(Ctx::IN_BRACKET)
    } else if stripped {
        ctx.without(Ctx::NO_INFIX | Ctx::NO_OVER)
    } else {
        ctx.without(Ctx::IN_BRACKET)
            .without(Ctx::NO_INFIX | Ctx::NO_OVER)
    };
    let name = callee(call).map(|id| id.command().name);
    if let Some(name) = name {
        ctx = expr::font_inside(ctx, name);
    }
    // The body of an operator name looks every symbol up in the font around
    // it, AMS relations too, which bold and italic do not have.
    if matches!(name, Some("\\operatorname" | "\\operatornamewithlimits")) {
        ctx = ctx.with(Ctx::OPERATOR);
        if ctx.heavy() {
            ctx = ctx.with(Ctx::PLAIN);
        }
    }
    match name {
        // They expand their argument before it is parsed.
        // `\set` makes `\mid` of its first bar only, which takes scripts.
        Some("\\set") => ctx = ctx.with(Ctx::WALKED).without(Ctx::MIDDLE_BAR),
        Some("\\Set" | "\\Braket") => ctx = ctx.with(Ctx::WALKED | Ctx::MIDDLE_BAR),
        // It is a `subarray`, which defines `\cr`.
        Some("\\substack") => ctx = ctx.with(Ctx::HAS_CR),
        // The tag is read again after the environments around it have ended.
        Some("\\tag") => ctx = ctx.with(Ctx::IN_TAG).without(Ctx::HAS_CR),
        // The first two arguments are the delimiters.
        Some("\\genfrac") if call.next_arg < 2 => ctx = ctx.with(Ctx::DELIMITER),
        _ => {}
    }
    // Their argument is spliced into the expression around them.
    if matches!(name, Some("\\mod" | "\\pod" | "\\pmod")) {
        ctx = ctx.with(Ctx::NO_INFIX);
    }
    // The list around has one infix command at most, this argument included.
    // Where a macro argument is read in that list, it may not gain one.
    if name == Some("\\set")
        && (macros::reads_into(tx, tx.depth() - 1)
            || !matches!(tx.peek(1), Some(Frame::Expr(around))
                if !around.infix_seen && !around.ctx.has(Ctx::NO_INFIX | Ctx::NO_OVER)))
    {
        ctx = ctx.with(Ctx::NO_OVER);
    }
    // `\pod` and `\pmod` put it after `(` or a space, which takes scripts.
    let atom = if matches!(name, Some("\\pod" | "\\pmod")) {
        AtomFlags(AtomFlags::ATOM)
    } else {
        AtomFlags::default()
    };
    Expr {
        end,
        mode,
        atom,
        infix_seen: false,
        ctx,
    }
}

/// Handles a terminal when a command waits for an argument.
pub(super) fn step(
    tx: &mut Tx<'_>,
    mut call: Call,
    terminal: Terminal<'_>,
) -> Result<Flow, Reject> {
    if call.star_pending {
        if terminal == Terminal::Space {
            return Ok(Flow::Done);
        }
        call.star_pending = false;
        tx.set_top(Frame::Call(call));
        if !is_char(terminal, '*') {
            return Ok(Flow::Again);
        }
        budget::starred(tx, call)?;
        return Ok(Flow::Done);
    }
    let mode = tx.mode();
    let (slot, optional) = slot(call, mode).ok_or(ErrorKind::UnknownCommand)?;
    if optional {
        return option(tx, call, slot, terminal);
    }
    match slot {
        Slot::Scanned(mode) => scanned(tx, call, mode, terminal),
        Slot::Style => style(tx, call, terminal),
        Slot::Operand => script::operand(tx, terminal, false),
        Slot::Delimiter => leftright::delimiter(tx, call, terminal),
        // `\char` takes the very next token. The lexer folds the space after
        // the word into it, so a space that is left, as after a comment, is
        // one that `KaTeX` reads as a digit.
        // `\@char` takes an argument, and spaces before it are skipped.
        Slot::Number if terminal == Terminal::Space => {
            if callee(call).is_some_and(|id| id.command().name == "\\@char") {
                Ok(Flow::Done)
            } else {
                Err(ErrorKind::InvalidNumber)
            }
        }
        _ => {
            let literal = literal(tx, call, slot).ok_or(ErrorKind::UnknownCommand)?;
            tx.push_argument(Frame::Literal(literal))?;
            Ok(Flow::Again)
        }
    }
}

/// An optional argument: taken only if the next character is `[`.
fn option(
    tx: &mut Tx<'_>,
    mut call: Call,
    slot: Slot,
    terminal: Terminal<'_>,
) -> Result<Flow, Reject> {
    if terminal == Terminal::Space {
        return Ok(Flow::Done);
    }
    if !is_char(terminal, '[') {
        call.next_arg = call.next_arg.saturating_add(1);
        call.skipped = true;
        tx.set_top(Frame::Call(call));
        return Ok(Flow::Again);
    }
    // The first `]` would end the outer option.
    if tx.ctx().has(Ctx::IN_BRACKET) {
        return Err(ErrorKind::UnreachableClose);
    }
    if let Slot::Scanned(mode) = slot {
        let mut frame = argument(tx, call, mode, End::Bracket(Brace::Fresh));
        // `KaTeX` wants a symbol in each place up to the first one that is
        // neither `t` nor `b`.
        if callee(call).is_some_and(|id| id.command().name == "\\smash") {
            frame.ctx = frame.ctx.with(Ctx::STYLE);
        }
        tx.push_argument(Frame::Expr(frame))?;
        Ok(Flow::Done)
    } else {
        let literal = literal(tx, call, slot).ok_or(ErrorKind::UnknownCommand)?;
        tx.push_argument(Frame::Literal(literal))?;
        Ok(Flow::Again)
    }
}

/// Braces, or one token that is a whole expression by itself.
fn scanned(
    tx: &mut Tx<'_>,
    call: Call,
    mode: Mode,
    terminal: Terminal<'_>,
) -> Result<Flow, Reject> {
    let refused = ErrorKind::NotAllowedAsArgument;
    match terminal {
        Terminal::Space => return Ok(Flow::Done),
        Terminal::EndGroup => return Err(ErrorKind::MissingArgument),
        Terminal::BeginGroup => {
            let frame = argument(tx, call, mode, End::Argument);
            tx.push_argument(Frame::Expr(frame))?;
            if is_delimited(call) {
                tx.leftright_depth = tx.leftright_depth.saturating_add(1);
            }
            return Ok(Flow::Done);
        }
        // The token would end the option around the command.
        Terminal::Char { c: ']', marks: "" } if tx.ctx().has(Ctx::IN_BRACKET) => {
            return Err(ErrorKind::UnreachableClose);
        }
        Terminal::Name("\\endgroup") => return Err(refused),
        Terminal::Command(id) if id.command().name == "\\egroup" => {
            return Err(refused);
        }
        _ => {}
    }
    scanned_with(tx, call, mode, |tx| {
        if tx.ctx().has(Ctx::WALKED) {
            // Expanded already, a macro would give its first token only.
            // A walker takes its own argument before it expands it.
            let own = matches!(tx.peek(1), Some(Frame::Call(c)) if budget::is_walker(tx, c));
            if !own && budget::expands(tx, terminal) {
                return Err(ErrorKind::NotAllowedAsArgument);
            }
            budget::charge(tx, terminal)?;
        }
        expr::step(tx, tx.expr(), terminal).map(|_| ())
    })?;
    Ok(Flow::Done)
}

/// Reads an argument without braces: what `read` reads is the contents of
/// braces that close right after it.
pub(super) fn scanned_with<'a>(
    tx: &mut Tx<'a>,
    call: Call,
    mode: Mode,
    read: impl FnOnce(&mut Tx<'a>) -> Result<(), Reject>,
) -> Result<(), Reject> {
    let refused = ErrorKind::NotAllowedAsArgument;
    let frame = argument(tx, call, mode, End::Argument);
    tx.push_argument(Frame::Expr(frame))?;
    let depth = tx.depth();
    if is_delimited(call) {
        tx.leftright_depth = tx.leftright_depth.saturating_add(1);
    }
    let splices = tx.splice_len;
    read(tx)?;
    // `\pmod^`: the operand is what the macro puts after its argument.
    if matches!(tx.top(), Frame::Script(_)) && script::takes_argument_script(call) {
        script::end_argument_script(tx);
    }
    let Frame::Expr(contents) = tx.top() else {
        return Err(refused);
    };
    if tx.depth() != depth || contents.end != End::Argument || tx.splice_len != splices {
        return Err(refused);
    }
    // Nothing follows the token, so `\\` cannot take a size, and `\dots` has
    // nothing to look at.
    tx.flags.0 &= !(super::types::StateFlags::AFTER_CR | super::types::StateFlags::AFTER_DOTS);
    tx.pop();
    close_argument(tx, call, contents);
    Ok(())
}

/// The math style of `\genfrac`: nothing, or a word of the characters that
/// [`expr::is_style_char`] lists. `KaTeX` styles by the digit `0` to `3` only;
/// any other such character leaves the style alone.
fn style(tx: &mut Tx<'_>, call: Call, terminal: Terminal<'_>) -> Result<Flow, Reject> {
    match terminal {
        Terminal::Space => {}
        Terminal::BeginGroup => {
            let mut frame = argument(tx, call, Mode::Text, End::Argument);
            frame.ctx = frame.ctx.with(Ctx::STYLE);
            tx.push_argument(Frame::Expr(frame))?;
        }
        Terminal::Char { c, marks: "" } if expr::is_style_char(c) => {
            advance(tx, call, Carried::default());
        }
        _ => return Err(ErrorKind::NotAllowedAsArgument),
    }
    Ok(Flow::Done)
}
