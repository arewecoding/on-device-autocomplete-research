//! A terminal read in list position: atoms, groups and the commands that
//! start something.

use katex_catalog::{
    BodyKind, Command, Declaration, FontContext, character_macro, lacks_character_glyph,
    lacks_command_glyph, lacks_mark_glyph,
};

use super::args::{self, Carried};
use super::check::Flow;
use super::literal::number::CharFont;
use super::literal::size::{Form, Size, Units};
use super::literal::tmspace::Tmspace;
use super::literal::{is_ams_character, is_blackboard};
use super::state::Tx;
use super::types::{
    AtomFlags, Brace, Call, CmdRef, Ctx, End, Expr, Frame, Literal, Reject, StateFlags, Strictness,
};
use super::{ErrorKind, Mode, budget, cd, defs, env, infix, leftright, macros, script, text};
use crate::{CmdId, MathMode, Terminal};

/// Commands that the grammar does not read: token tricks, and what `KaTeX`
/// expands into commands the grammar does not read.
const UNSUPPORTED: [&str; 4] = ["\\[", "\\]", "\\expandafter", "\\noexpand"];

/// Macros that end in `\relax` or expand to nothing, so no atom is left that a
/// Unicode script could attach to.
fn leaves_no_atom(name: &str) -> bool {
    matches!(
        name,
        "\\relax"
            | "\\newline"
            | "\\cr"
            | "\\tag"
            | "\\nonumber"
            | "\\notag"
            | "\\!"
            | "\\,"
            | "\\:"
            | "\\;"
            | "\\DOTSB"
            | "\\DOTSI"
            | "\\DOTSX"
            | "\\colon"
            | "\\dotsx"
            | "\\enskip"
            | "\\hspace"
            | "\\iff"
            | "\\impliedby"
            | "\\implies"
            | "\\medspace"
            | "\\negmedspace"
            | "\\negthickspace"
            | "\\negthinspace"
            | "\\qquad"
            | "\\quad"
            | "\\thickspace"
            | "\\thinspace"
            | "\\tmspace"
    )
}

/// The flags of the last atom of a macro that was an operand. The script or
/// primitive took only the first atom of the expansion, so the rest ends the
/// list as it would in list position. `argument` is what `\mod` splices in.
pub(super) fn head_tail(name: &str, argument: u8) -> u8 {
    match name {
        "\\mod" => argument,
        name if leaves_no_atom(name) => 0,
        _ => AtomFlags::ATOM,
    }
}

/// Whether the grammar knows enough about the command to accept it.
pub(super) fn supported(command: &Command) -> bool {
    !unsupported(command.name)
}

/// Whether the grammar does not read the command of this name.
pub(super) fn unsupported(name: &str) -> bool {
    UNSUPPORTED.contains(&name)
}

/// The command `\ ` that the lexer names [`Terminal::ControlSpace`].
pub(super) fn control_space() -> Result<CmdId, Reject> {
    CmdId::from_name("\\ ").ok_or(ErrorKind::UnknownCommand)
}

/// Checks that the command may be used in this mode and pays for it.
pub(super) fn admit(tx: &mut Tx<'_>, command: &Command) -> Result<(), Reject> {
    if !supported(command) {
        return Err(ErrorKind::UnknownCommand);
    }
    let facts = command.facts_for(tx.strictness());
    let allowed = match tx.mode() {
        Mode::Math => facts.modes.math,
        Mode::Text => facts.modes.text,
    };
    if !allowed {
        return Err(if facts.renderable() {
            ErrorKind::WrongMode
        } else {
            ErrorKind::BlockedByStrict
        });
    }
    if !draws_command(tx.strictness(), operand_ctx(tx), tx.mode(), command.name) {
        return Err(ErrorKind::InvalidCharacter);
    }
    if command.display_only && tx.math_mode() != MathMode::Display {
        return Err(ErrorKind::DisplayOnly);
    }
    if macros::reads_redefined(tx, command) {
        return Err(ErrorKind::NotAllowedAsArgument);
    }
    if budget::walks(tx, command) {
        budget::room_for_walker(tx)?;
    }
    tx.expand(facts.expansion_cost)
}

/// The flags of the atom that a complete command leaves, and what else it does
/// to the expression it is in.
pub(super) fn deliver(tx: &mut Tx<'_>, mut expression: Expr, id: Option<CmdId>, carried: Carried) {
    let mut atom = AtomFlags::ATOM;
    if let Some(id) = id {
        let command = id.command();
        let facts = command.facts_for(tx.strictness());
        if command.infix {
            atom = AtomFlags::INFIX_JUST;
        } else if let Some(declaration) = facts.declaration {
            // The rest of the expression is its body, which starts empty.
            atom = 0;
            // The body is no longer a symbol of an operator name.
            expression.ctx = expression.ctx.without(Ctx::OPERATOR);
            if declaration == Declaration::Sizing {
                expression.infix_seen = false;
            }
        } else {
            match command.name {
                name if leaves_no_atom(name) => atom = 0,
                // As for `|`: a walker makes `\middle\Vert` of it.
                "\\|" if expression.ctx.has(Ctx::MIDDLE_BAR) => atom = 0,
                "\\\\" => tx.flags.0 |= StateFlags::AFTER_CR,
                // The argument is spliced in, with the atom it ends with.
                "\\mod" => atom = carried.atom,
                // The last atom is not the command's own.
                _ if carried.atom & AtomFlags::TAIL != 0 => {
                    atom = carried.atom & !AtomFlags::TAIL;
                }
                _ => {}
            }
            if facts.limits {
                atom |= AtomFlags::OP;
            }
        }
    }
    expression.atom = AtomFlags(atom);
    tx.set_top(Frame::Expr(expression));
}

/// Opens the `[...]` after `\\`, which must follow it directly.
pub(super) fn open_row_size(tx: &mut Tx<'_>) -> Result<(), Reject> {
    if tx.ctx().has(Ctx::IN_BRACKET) {
        return Err(ErrorKind::UnreachableClose);
    }
    if macros::characters_redefined(tx) {
        return Err(ErrorKind::NotAllowedAsArgument);
    }
    tx.push(Frame::Literal(Literal::Size(Size::new(
        Form::Bracket,
        Units::Any,
    ))))
}

/// Pushes the expression of a `{`, `\bgroup` or `\begingroup`.
pub(super) fn open_group(tx: &mut Tx<'_>, end: End, argument: bool) -> Result<(), Reject> {
    let outer = tx.expr();
    let mut ctx = outer
        .ctx
        .without(Ctx::STYLE | Ctx::DELIMITER | Ctx::OPERATOR);
    // Braces hide a `]` from the option around them; `\bgroup` does not.
    if end == (End::Group { bgroup: false }) {
        ctx = ctx
            .without(Ctx::IN_BRACKET)
            .without(Ctx::NO_INFIX | Ctx::NO_OVER);
    }
    let frame = Frame::Expr(Expr {
        end,
        mode: outer.mode,
        atom: AtomFlags::default(),
        infix_seen: false,
        ctx,
    });
    if argument {
        tx.push_argument(frame)
    } else {
        tx.push(frame)
    }
}

/// Ends the group on top, which delivers one atom to what is below.
fn close_group(tx: &mut Tx<'_>) {
    tx.pop();
    match tx.top() {
        Frame::Expr(mut below) => {
            if below.end == End::Bracket(Brace::First) {
                below.end = End::Bracket(Brace::Closed);
            }
            deliver(tx, below, None, Carried::default());
        }
        Frame::Script(_) => tx.pop(),
        Frame::Call(call) => args::advance(tx, call, Carried::default()),
        Frame::Literal(_) | Frame::Def(_) => debug_assert!(false, "no group is inside these"),
    }
}

/// `}` (`brace`) or `\egroup`.
fn end_brace(tx: &mut Tx<'_>, expression: Expr, brace: bool) -> Result<Flow, Reject> {
    match expression.end {
        End::Group { bgroup } => {
            // In a scanned argument `KaTeX` counts the braces alone.
            if expression.ctx.has(Ctx::SCANNED) && bgroup == brace {
                return Err(ErrorKind::UnmatchedCloser);
            }
            close_group(tx);
        }
        End::Argument if brace => {
            tx.pop();
            match tx.top() {
                Frame::Call(call) => args::close_argument(tx, call, expression),
                _ => debug_assert!(false, "an argument belongs to a call"),
            }
        }
        _ => return Err(ErrorKind::UnmatchedCloser),
    }
    Ok(Flow::Done)
}

/// Handles a terminal when an expression is on top.
pub(super) fn step(
    tx: &mut Tx<'_>,
    mut expression: Expr,
    terminal: Terminal<'_>,
) -> Result<Flow, Reject> {
    if let End::Bracket(brace) = expression.end {
        if matches!(terminal, Terminal::Char { c: ']', marks: "" }) {
            return close_bracket(tx, brace);
        }
        let brace = match brace {
            Brace::Fresh if terminal == Terminal::BeginGroup => Brace::First,
            Brace::Fresh => Brace::Plain,
            Brace::Closed => Brace::More,
            other => other,
        };
        expression.end = End::Bracket(brace);
        tx.set_top(Frame::Expr(expression));
    }
    if expression.ctx.has(Ctx::STYLE) && !is_style(terminal) {
        return Err(ErrorKind::InvalidCharacter);
    }
    env::leave_row_start(tx, &mut expression, terminal);
    match terminal {
        Terminal::Space => {
            if !draws_character(tx.strictness(), expression.ctx, expression.mode, ' ') {
                return Err(ErrorKind::InvalidCharacter);
            }
            // It ends a run of primes; in text it is a symbol.
            if expression.mode == Mode::Math {
                expression.atom.0 &= !AtomFlags::PRIME;
                tx.set_top(Frame::Expr(expression));
            } else {
                deliver(tx, expression, None, Carried::default());
            }
        }
        Terminal::BeginGroup => open_group(tx, End::Group { bgroup: false }, false)?,
        Terminal::EndGroup => return end_brace(tx, expression, true),
        Terminal::Sup => script::open(tx, expression, super::types::ScriptKind::Sup)?,
        Terminal::Sub => script::open(tx, expression, super::types::ScriptKind::Sub)?,
        Terminal::Char { c, marks } => character(tx, expression, c, marks)?,
        Terminal::Command(id) => return command(tx, expression, id),
        Terminal::ControlSpace => return command(tx, expression, control_space()?),
        Terminal::Verb { drawable, .. } => {
            verb(tx, drawable)?;
            deliver(tx, expression, None, Carried::default());
        }
        // `KaTeX`'s parser reads these two itself, so no table has them.
        Terminal::Name("\\begingroup") => open_group(tx, End::SemiSimple, false)?,
        Terminal::Name("\\endgroup") => {
            if expression.end != End::SemiSimple {
                return Err(ErrorKind::UnmatchedCloser);
            }
            close_group(tx);
        }
        // A name that nothing defines.
        Terminal::Name(_) => return Err(ErrorKind::UnknownCommand),
        Terminal::Amp => env::ampersand(tx, expression)?,
        // `#` is only read by definitions.
        _ => return Err(ErrorKind::InvalidCharacter),
    }
    Ok(Flow::Done)
}

/// A character that may stand in the math style of `\genfrac`.
pub(super) fn is_style_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '\'' | '.' | '?' | '"')
}

fn is_style(terminal: Terminal<'_>) -> bool {
    match terminal {
        Terminal::Char { c, marks: "" } => is_style_char(c),
        Terminal::EndGroup => true,
        _ => false,
    }
}

fn close_bracket(tx: &mut Tx<'_>, brace: Brace) -> Result<Flow, Reject> {
    if brace == Brace::More && tx.flags.has(StateFlags::AFTER_CLOSE_BRACE) {
        return Err(ErrorKind::UnmatchedCloser);
    }
    // `KaTeX` looks for this `]` without expanding, so a body or an alias only
    // ends an option that it opened itself.
    if tx.depth() <= tx.body_floor {
        return Err(ErrorKind::UnreachableClose);
    }
    tx.pop();
    match tx.top() {
        Frame::Call(call) => args::advance(tx, call, Carried::default()),
        _ => debug_assert!(false, "an option belongs to a call"),
    }
    Ok(Flow::Done)
}

/// Whether `c` with its marks is a symbol in `mode`.
pub(super) fn is_symbol(tx: &Tx<'_>, c: char, marks: &str) -> bool {
    let strictness = tx.strictness();
    match tx.mode() {
        Mode::Math if marks.is_empty() => strictness.is_math_char(c),
        Mode::Math => {
            strictness.takes_math_marks(c) && marks.chars().all(|m| strictness.is_math_mark(m))
        }
        Mode::Text if marks.is_empty() => strictness.is_text_char(c),
        Mode::Text => {
            strictness.takes_text_marks(c) && marks.chars().all(|m| strictness.is_text_mark(m))
        }
    }
}

/// A character in list position.
fn character(tx: &mut Tx<'_>, mut expression: Expr, c: char, marks: &str) -> Result<(), Reject> {
    let math = expression.mode == Mode::Math;
    if marks.is_empty() {
        if c == ']' && expression.ctx.has(Ctx::IN_BRACKET) {
            return Err(ErrorKind::UnreachableClose);
        }
        if c == '$' {
            return if math {
                // With no `$` to end, `KaTeX` has no use for one in math.
                if (0..tx.depth()).all(
                    |below| !matches!(tx.peek(below), Some(Frame::Expr(e)) if e.end == End::Dollar),
                ) {
                    return Err(ErrorKind::WrongMode);
                }
                text::close(tx, expression, End::Dollar)
            } else {
                text::open(tx, End::Dollar)
            };
        }
        if c == '@' && cd::is_top(expression.end) {
            return cd::arrow(tx, expression);
        }
        if c == '@' && cd::joins_arrows(tx) {
            return Err(ErrorKind::InvalidCharacter);
        }
        if math && c == '\'' {
            // A prime is a script, not a symbol of an operator name.
            let ctx = expression.ctx.without(Ctx::OPERATOR);
            if !draws_character(tx.strictness(), ctx, expression.mode, c) {
                return Err(ErrorKind::InvalidCharacter);
            }
            return script::prime(tx, expression);
        }
        // With nothing to attach to, a Unicode script is an ordinary symbol.
        if math && expression.atom.has(AtomFlags::SEALED) && script::unicode(c).is_some() {
            return Err(ErrorKind::NotAllowedAsArgument);
        }
        if math && script::unicode(c).is_some() && macros::characters_redefined(tx) {
            return Err(ErrorKind::NotAllowedAsArgument);
        }
        if math && expression.atom.has(AtomFlags::ATOM | AtomFlags::INFIX_JUST) {
            if let Some(kind) = script::unicode(c) {
                return script::attach_unicode(tx, expression, kind);
            }
        }
    }
    if expression.ctx.has(Ctx::DELIMITER) && matches!(c, '!' | '?' | '┌' | '┐' | '└' | '┘')
    {
        return Err(ErrorKind::InvalidDelimiter);
    }
    let mut utf8 = [0; 4];
    let text: &str = c.encode_utf8(&mut utf8);
    let strictness = tx.strictness();
    if !draws_character(strictness, expression.ctx, expression.mode, c)
        || !draws_marks(strictness, expression.ctx, expression.mode, c, marks)
    {
        return Err(ErrorKind::InvalidCharacter);
    }
    let mut limits = false;
    if let Some(entry) = character_macro(text) {
        let entry = entry.for_strictness(tx.strictness());
        let allowed = if math {
            entry.modes.math
        } else {
            entry.modes.text
        };
        if !allowed || (!marks.is_empty() && !is_symbol(tx, c, marks)) {
            return Err(ErrorKind::InvalidCharacter);
        }
        if macros::characters_redefined(tx) {
            return Err(ErrorKind::NotAllowedAsArgument);
        }
        tx.expand(entry.expansion_cost)?;
        limits = entry.limits;
    } else if !is_symbol(tx, c, marks) {
        return Err(ErrorKind::InvalidCharacter);
    }
    if marks.is_empty() && math {
        limits |= katex_catalog::is_function_character(text);
    }
    let mut atom = AtomFlags::ATOM;
    // A walker makes `\middle` of a bar, with a space after it.
    if expression.ctx.has(Ctx::MIDDLE_BAR) && c == '|' {
        atom = 0;
    }
    if limits {
        atom |= AtomFlags::OP;
    }
    expression.atom = AtomFlags(atom);
    tx.set_top(Frame::Expr(expression));
    Ok(())
}

/// A command in list position.
fn command(tx: &mut Tx<'_>, expression: Expr, id: CmdId) -> Result<Flow, Reject> {
    let command = id.command();
    let declaration = command.facts_for(tx.strictness()).declaration.is_some();
    // `\char64` is an `@` too.
    let forges = matches!(command.name, "\\char" | "\\@char") && cd::joins_arrows(tx);
    // `\set` hands on its argument, and a label has no rows.
    let breaks = matches!(command.name, "\\\\" | "\\cr" | "\\newline") && cd::joins_label(tx);
    if forges
        || breaks
        || cd::forbids(expression.end, command, declaration)
        || declaration && cd::joins_label(tx)
    {
        return Err(ErrorKind::NotAllowedAsArgument);
    }
    match command.name {
        "\\bgroup" => {
            admit(tx, command)?;
            open_group(tx, End::Group { bgroup: true }, false)?;
        }
        "\\egroup" => {
            admit(tx, command)?;
            return end_brace(tx, expression, false);
        }
        "\\begin" => env::begin(tx, id)?,
        "\\end" => env::end(tx, expression, id)?,
        "\\hline" | "\\hdashline" => env::hline(tx, expression)?,
        "\\(" => {
            admit(tx, command)?;
            text::open(tx, End::Paren)?;
        }
        "\\)" => text::close(tx, expression, End::Paren)?,
        "\\tag" => tag(tx, id)?,
        "\\\\" | "\\newline" | "\\cr" => line_break(tx, expression, id)?,
        "\\left" => leftright::left(tx, id)?,
        "\\right" => leftright::right(tx, expression, id)?,
        "\\middle" => leftright::middle(tx, id)?,
        "\\limits" | "\\nolimits" => script::limits(tx, expression)?,
        "\\tmspace" => tmspace(tx, expression, id)?,
        // It is defined as `'`, a prime in math.
        "\\rq" if expression.mode == Mode::Math => {
            admit(tx, command)?;
            script::prime(tx, expression)?;
        }
        name if defs::kind(name).is_some() => defs::start(tx, expression, id)?,
        _ if command.infix => infix::open(tx, expression, id)?,
        _ => {
            admit(tx, command)?;
            if command.name == "\\dots" && expression.mode == Mode::Text {
                tx.flags.0 |= StateFlags::AFTER_DOTS;
            }
            if args::count(command) == 0 {
                deliver(tx, expression, Some(id), Carried::default());
            } else {
                tx.push(Frame::Call(new_call(id)))?;
            }
        }
    }
    Ok(Flow::Done)
}

/// `\\`, `\newline` and `\cr`, which end a row of a cell or break a line.
fn line_break(tx: &mut Tx<'_>, expression: Expr, id: CmdId) -> Result<(), Reject> {
    let command = id.command();
    // Spliced into the expression around `\mod`, it could take a size or end
    // a row there.
    if expression.ctx.has(Ctx::NO_INFIX) {
        return Err(ErrorKind::NotAllowedAsArgument);
    }
    // Only `\cr` needs an environment to define it.
    if command.name == "\\cr" && !expression.ctx.has(Ctx::HAS_CR) {
        return Err(ErrorKind::UnknownCommand);
    }
    // `\\cr` stands for `\\\\\\relax`, which text takes as well; the facts of
    // `\\newline`, the same two tokens, say so.
    match CmdId::from_name("\\newline") {
        Some(newline) if command.name == "\\cr" => admit(tx, newline.command())?,
        _ => admit(tx, command)?,
    }
    let size = command.name == "\\\\";
    match expression.end {
        // In `equation` they only break the line.
        End::Cell(cell) if env::environment(cell.env).is_some_and(|e| e.has_cr) => {
            env::row_break(tx, expression, cell, !size);
            if size && !env::is_cd(cell.env) {
                tx.flags.0 |= StateFlags::AFTER_CR;
            }
        }
        _ if separates_rows(tx, expression) => {
            // A new cell: nothing for a script to attach to.
            let mut cell = expression;
            cell.atom = AtomFlags::default();
            cell.infix_seen = false;
            tx.set_top(Frame::Expr(cell));
            if size {
                tx.flags.0 |= StateFlags::AFTER_CR;
            }
        }
        _ => deliver(tx, expression, Some(id), Carried::default()),
    }
    Ok(())
}

/// `\tmspace`, which is read where a list is: its atom comes first, and its
/// three arguments are one literal.
fn tmspace(tx: &mut Tx<'_>, expression: Expr, id: CmdId) -> Result<(), Reject> {
    // A walker would take the braces off the arguments.
    if expression.ctx.has(Ctx::WALKED) || cd::is_top(expression.end) {
        return Err(ErrorKind::NotAllowedAsArgument);
    }
    let command = id.command();
    admit(tx, command)?;
    let text = expression.mode == Mode::Text;
    let facts = command.facts_for(tx.strictness());
    // Math reads the first size, text the second.
    let units = facts.units_of_size(usize::from(text));
    let units = Units::from(if text { units.text } else { units.math });
    deliver(tx, expression, Some(id), Carried::default());
    tx.push(Frame::Literal(Literal::Tmspace(Tmspace::new(text, units))))
}

/// `\tag`, of which one may wait for the end of its row or of the formula.
fn tag(tx: &mut Tx<'_>, id: CmdId) -> Result<(), Reject> {
    admit(tx, id.command())?;
    // Inside its own argument the tag is pending too. The body of a macro call
    // was checked without one in its arguments.
    if !tx.defs.is_empty() {
        return Err(ErrorKind::NotAllowedAsArgument);
    }
    if tx.flags.has(StateFlags::TAG_SET) || tx.ctx().has(Ctx::IN_TAG) {
        return Err(ErrorKind::MultipleTag);
    }
    // The argument of a macro call is not tried with a tag in it.
    if tx.splice_len > 0 {
        return Err(ErrorKind::NotAllowedAsArgument);
    }
    // `KaTeX` expands the stored tag once more when it takes it.
    tx.expand(1)?;
    tx.flags.0 |= StateFlags::TAG_SET | StateFlags::TAGGED;
    tx.push(Frame::Call(new_call(id)))
}

/// Whether `\\` here ends a row of `\substack`.
fn separates_rows(tx: &Tx<'_>, expression: Expr) -> bool {
    expression.end == End::Argument
        && matches!(tx.parent(), Some(Frame::Call(call)) if args::callee(call)
            .is_some_and(|id| id.command().facts.body == BodyKind::Rows))
}

/// The frame of a command that has read no argument yet.
pub(super) fn new_call(id: CmdId) -> Call {
    let command = id.command();
    Call {
        callee: CmdRef::Catalog(id),
        next_arg: 0,
        star_pending: matches!(command.name, "\\operatorname" | "\\hspace" | "\\tag"),
        skipped: false,
        unbraced: false,
        group: None,
    }
}

// Which fonts exist. `KaTeX` fails to render a glyph whose family, weight and
// shape have no font file, so such a glyph is refused.

/// The font facts inside the argument of the command `name`.
pub(super) fn font_inside(ctx: Ctx, name: &str) -> Ctx {
    match name {
        "\\textbf" => ctx.with(Ctx::BOLD),
        "\\textmd" => ctx.without(Ctx::BOLD),
        "\\textit" => ctx.with(Ctx::ITALIC),
        // `\text` also goes back to the upright shape.
        "\\textup" | "\\text" => ctx.without(Ctx::ITALIC),
        "\\emph" => ctx.toggled(Ctx::ITALIC),
        // The three laps wrap their argument in `\textrm`.
        "\\textrm" | "\\textnormal" | "\\llap" | "\\rlap" | "\\clap" => {
            ctx.without(Ctx::FAMILY).with(Ctx::ROMAN)
        }
        "\\textsf" => ctx.without(Ctx::FAMILY).with(Ctx::SANS),
        "\\texttt" => ctx.without(Ctx::FAMILY).with(Ctx::MONO),
        _ => ctx,
    }
}

/// Text that no font can draw. The style of `\genfrac` is not drawn.
fn no_text_font(ctx: Ctx, mode: Mode) -> bool {
    mode == Mode::Text && ctx.lacks_font() && !ctx.has(Ctx::STYLE)
}

/// The context of the glyphs of what is read here. The operand of a script,
/// or of most commands, is not one of the symbols of an operator name.
pub(super) fn operand_ctx(tx: &Tx<'_>) -> Ctx {
    let operand = match tx.top() {
        Frame::Script(_) => true,
        Frame::Call(call) => !args::callee(call).is_some_and(|id| {
            let name = id.command().name;
            args::splices_argument(name)
                || matches!(name, "\\operatorname" | "\\operatornamewithlimits")
        }),
        _ => false,
    };
    if operand {
        tx.ctx().without(Ctx::OPERATOR)
    } else {
        tx.ctx()
    }
}

/// Refuses a `\verb` with a glyph that the typewriter font lacks.
pub(super) fn verb(tx: &Tx<'_>, drawable: bool) -> Result<(), Reject> {
    if drawable || tx.strictness() == Strictness::Default {
        Ok(())
    } else {
        Err(ErrorKind::InvalidCharacter)
    }
}

/// The font that decides which glyphs there are.
fn font_context(ctx: Ctx, mode: Mode) -> FontContext {
    let text = mode == Mode::Text;
    // The families have no font in the other weights and shapes, which
    // `Ctx::lacks_font` sees to.
    if text && ctx.has(Ctx::MONO) {
        return FontContext::Typewriter;
    }
    let sans = text && ctx.has(Ctx::SANS);
    match (ctx.has(Ctx::BOLD), ctx.has(Ctx::ITALIC)) {
        (false, false) if sans => FontContext::Sans,
        (false, false) => FontContext::Regular,
        (true, false) if sans => FontContext::SansBold,
        (true, false) => FontContext::Bold,
        (false, true) if sans => FontContext::SansItalic,
        (false, true) => FontContext::Italic,
        (true, true) => FontContext::BoldItalic,
    }
}

/// Whether `lacks` holds in one of the fonts that the glyph is looked up in
/// here. Only strict `"error"` minds, and the style of `\genfrac` is not
/// drawn.
fn lacks_glyph(
    strictness: Strictness,
    ctx: Ctx,
    mode: Mode,
    lacks: impl Fn(FontContext) -> bool,
) -> bool {
    strictness == Strictness::Error
        && !ctx.has(Ctx::STYLE)
        && (lacks(font_context(ctx, mode))
            || mode == Mode::Math && ctx.has(Ctx::OPERATOR) && lacks(FontContext::OperatorName))
}

/// Whether the combining marks of a character can be drawn here.
pub(super) fn draws_marks(
    strictness: Strictness,
    ctx: Ctx,
    mode: Mode,
    base: char,
    marks: &str,
) -> bool {
    let text = mode == Mode::Text;
    !marks.chars().any(|mark| {
        lacks_glyph(strictness, ctx, mode, |font| {
            lacks_mark_glyph(base, mark, text, font)
        })
    })
}

/// Whether the character, or a space in text, can be drawn here.
pub(super) fn draws_character(strictness: Strictness, ctx: Ctx, mode: Mode, c: char) -> bool {
    let text = mode == Mode::Text;
    has_font(ctx, mode, c)
        && !lacks_glyph(strictness, ctx, mode, |font| {
            lacks_character_glyph(c, text, font)
        })
}

/// What decides which code points a `\char` read here can name.
pub(super) fn code_font(strictness: Strictness, ctx: Ctx, mode: Mode) -> CharFont {
    CharFont {
        strictness,
        context: font_context(ctx, mode),
        text: mode == Mode::Text,
        // See `has_font`.
        ascii_only: ctx.has(Ctx::PLAIN) || mode == Mode::Math && ctx.lacks_font(),
        heavy: ctx.heavy(),
        named_family: ctx.has(Ctx::FAMILY),
    }
}

/// Whether there is a font to look the character up in.
fn has_font(ctx: Ctx, mode: Mode, c: char) -> bool {
    // Text in a named family takes its blackboard letters from another font.
    let replaced = mode == Mode::Text && ctx.has(Ctx::FAMILY) && is_blackboard(c);
    // Math inside such text draws what is not ASCII with the text font.
    let unfit = mode == Mode::Math && ctx.lacks_font() && !c.is_ascii();
    // See `Ctx::PLAIN`.
    let unknown = ctx.has(Ctx::PLAIN) && !c.is_ascii();
    !(no_text_font(ctx, mode)
        || unfit
        || unknown
        || ctx.heavy() && is_ams_character(mode == Mode::Text, c) && !replaced)
}

/// Whether the command can be drawn here. Its arguments are checked as they
/// are read.
pub(super) fn draws_command(strictness: Strictness, ctx: Ctx, mode: Mode, name: &str) -> bool {
    let text = mode == Mode::Text;
    if lacks_glyph(strictness, ctx, mode, |font| {
        lacks_command_glyph(name, text, font)
    }) {
        return false;
    }
    if no_text_font(ctx, mode) && !draws_no_glyph(name) {
        return false;
    }
    if mode == Mode::Math && ctx.lacks_font() && uses_text_font(name) {
        return false;
    }
    // Which commands draw an AMS glyph there is not known.
    if ctx.has(Ctx::PLAIN) && !draws_no_glyph(name) {
        return false;
    }
    // In bold or italic math, `\char` can name any AMS glyph.
    !(ctx.heavy() && (is_ams_command(mode, name) || mode == Mode::Math && name == "\\char"))
}

/// The math commands that draw with the font of the text around the math.
fn uses_text_font(name: &str) -> bool {
    matches!(
        name,
        "\\\""
            | "\\'"
            | "\\."
            | "\\="
            | "\\H"
            | "\\^"
            | "\\`"
            | "\\c"
            | "\\r"
            | "\\u"
            | "\\v"
            | "\\~"
            | "\\textcircled"
            | "\\textcopyright"
            | "\\textregistered"
            | "\\AA"
            | "\\aa"
            | "\\angln"
            | "\\dddot"
            | "\\ddddot"
            | "\\colorbox"
            | "\\fcolorbox"
            | "\\href"
            | "\\url"
            | "\\includegraphics"
            | "\\htmlClass"
            | "\\htmlData"
            | "\\htmlId"
            | "\\htmlStyle"
    ) || is_ams_command(Mode::Math, name)
}

/// The commands that are known to work where text has no font. Others are
/// refused, whether they draw a glyph of their own or not.
fn draws_no_glyph(name: &str) -> bool {
    matches!(
        name,
        "\\text"
            // `$` and `\(` draw nothing themselves.
            | "\\("
            | "\\textrm"
            | "\\textsf"
            | "\\texttt"
            | "\\textnormal"
            | "\\textbf"
            | "\\textmd"
            | "\\textit"
            | "\\textup"
            | "\\emph"
            | "\\bgroup"
            | "\\egroup"
            | "\\relax"
            | "\\hbox"
            | "\\fbox"
            | "\\boxed"
            | "\\underline"
            | "\\phantom"
            | "\\hphantom"
            | "\\vphantom"
            | "\\llap"
            | "\\rlap"
            | "\\clap"
            | "\\raisebox"
            | "\\rule"
            | "\\color"
            | "\\textcolor"
            | "\\colorbox"
            | "\\\\"
            | "\\newline"
            | "\\kern"
            | "\\mkern"
            | "\\hskip"
            | "\\mskip"
            | "\\hspace"
            | "\\,"
            | "\\:"
            | "\\;"
            | "\\!"
            | "\\>"
            | "\\enspace"
            | "\\enskip"
            | "\\quad"
            | "\\qquad"
            | "\\thinspace"
            | "\\medspace"
            | "\\thickspace"
            | "\\negthinspace"
            | "\\negmedspace"
            | "\\negthickspace"
            | "\\tmspace"
    )
}

/// Commands that draw an AMS glyph which changes with the weight and shape.
/// AMS relations and binary operators do not.
fn is_ams_command(mode: Mode, name: &str) -> bool {
    match name {
        "\\checkmark" | "\\circledR" | "\\maltese" | "\\yen" => true,
        "\\Box"
        | "\\Diamond"
        | "\\Finv"
        | "\\Game"
        | "\\backprime"
        | "\\beth"
        | "\\bigstar"
        | "\\blacklozenge"
        | "\\blacksquare"
        | "\\blacktriangle"
        | "\\blacktriangledown"
        | "\\circledS"
        | "\\complement"
        | "\\daleth"
        | "\\diagdown"
        | "\\diagup"
        | "\\digamma"
        | "\\eth"
        | "\\gimel"
        | "\\hslash"
        | "\\lozenge"
        | "\\measuredangle"
        | "\\mho"
        | "\\nexists"
        | "\\sphericalangle"
        | "\\square"
        | "\\triangledown"
        | "\\varkappa"
        | "\\varnothing" => mode == Mode::Math,
        _ => false,
    }
}
