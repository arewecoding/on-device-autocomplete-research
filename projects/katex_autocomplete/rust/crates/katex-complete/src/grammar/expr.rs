//! A terminal read in list position: atoms, groups and the commands that
//! start something.

use katex_catalog::{BodyKind, Command, Declaration, character_macro};

use super::args::{self, Carried};
use super::check::Flow;
use super::literal::size::{Form, Size, Units};
use super::state::Tx;
use super::types::{
    AtomFlags, Brace, Call, CmdRef, Ctx, End, Expr, Frame, Literal, Reject, StateFlags,
};
use super::{ErrorKind, Mode, infix, leftright, script};
use crate::{CmdId, MathMode, Terminal};

/// `KaTeX` expands macros into commands the grammar does not read yet, or does
/// more with these than parse their arguments. Environments and tags are T6,
/// definitions, the braket walkers and token tricks T7.
const UNSUPPORTED: [&str; 29] = [
    "\\(",
    "\\)",
    "\\[",
    "\\]",
    "\\Braket",
    "\\Set",
    "\\TextOrMath",
    "\\begin",
    "\\cr",
    "\\def",
    "\\edef",
    "\\end",
    "\\errmessage",
    "\\expandafter",
    "\\futurelet",
    "\\gdef",
    "\\global",
    "\\hdashline",
    "\\hline",
    "\\let",
    "\\long",
    "\\message",
    "\\newcommand",
    "\\noexpand",
    "\\providecommand",
    "\\renewcommand",
    "\\set",
    "\\show",
    "\\tag",
];

/// Macros that end in `\relax` or expand to nothing, so no atom is left that a
/// Unicode script could attach to.
fn leaves_no_atom(name: &str) -> bool {
    matches!(
        name,
        "\\relax"
            | "\\newline"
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
    )
}

/// Whether the grammar knows enough about the command to accept it.
pub(super) fn supported(command: &Command) -> bool {
    !UNSUPPORTED.contains(&command.name) && !matches!(command.name, "\\tmspace" | "\\xdef")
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
    if !draws_command(tx.ctx(), tx.mode(), command.name) {
        return Err(ErrorKind::InvalidCharacter);
    }
    if command.display_only && tx.math_mode() != MathMode::Display {
        return Err(ErrorKind::DisplayOnly);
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
            if declaration == Declaration::Sizing {
                expression.infix_seen = false;
            }
        } else {
            match command.name {
                name if leaves_no_atom(name) => atom = 0,
                "\\\\" => tx.flags.0 |= StateFlags::AFTER_CR,
                // The argument is spliced in, with the atom it ends with.
                "\\mod" => atom = carried.atom,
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
    tx.push(Frame::Literal(Literal::Size(Size::new(
        Form::Bracket,
        Units::Any,
    ))))
}

/// Pushes the expression of a `{`, `\bgroup` or `\begingroup`.
pub(super) fn open_group(tx: &mut Tx<'_>, end: End, argument: bool) -> Result<(), Reject> {
    let outer = tx.expr();
    let mut ctx = outer.ctx.without(Ctx::STYLE);
    // Braces hide a `]` from the option around them; `\bgroup` does not.
    if end == (End::Group { bgroup: false }) {
        ctx = ctx.without(Ctx::IN_BRACKET).without(Ctx::NO_INFIX);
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
            let carried = Carried {
                atom: expression.atom.0 & !AtomFlags::INFIX_JUST,
            };
            match tx.top() {
                Frame::Call(call) => args::close_argument(tx, call, carried),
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
    match terminal {
        Terminal::Space => {
            if !draws_character(expression.ctx, expression.mode, ' ') {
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
        Terminal::Verb { .. } => deliver(tx, expression, None, Carried::default()),
        // `KaTeX`'s parser reads these two itself, so no table has them.
        Terminal::Name("\\begingroup") => open_group(tx, End::SemiSimple, false)?,
        Terminal::Name("\\endgroup") => {
            if expression.end != End::SemiSimple {
                return Err(ErrorKind::UnmatchedCloser);
            }
            close_group(tx);
        }
        // User and host macros are T7.
        Terminal::Name(_) => return Err(ErrorKind::UnknownCommand),
        // `&` ends a cell (T6); `#` is only read by definitions (T7).
        Terminal::Amp => return Err(ErrorKind::AmpersandOutsideAlignment),
        _ => return Err(ErrorKind::InvalidCharacter),
    }
    Ok(Flow::Done)
}

fn is_style(terminal: Terminal<'_>) -> bool {
    match terminal {
        Terminal::Char { c, marks: "" } => c.is_ascii_alphanumeric(),
        Terminal::EndGroup => true,
        _ => false,
    }
}

fn close_bracket(tx: &mut Tx<'_>, brace: Brace) -> Result<Flow, Reject> {
    if brace == Brace::More && tx.flags.has(StateFlags::AFTER_CLOSE_BRACE) {
        return Err(ErrorKind::UnmatchedCloser);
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
        // Math shifts are T6.
        if c == '$' {
            return Err(ErrorKind::InvalidCharacter);
        }
        if math && c == '\'' {
            return script::prime(tx, expression);
        }
        // With nothing to attach to, a Unicode script is an ordinary symbol.
        if math && expression.atom.has(AtomFlags::ATOM | AtomFlags::INFIX_JUST) {
            if let Some(kind) = script::unicode(c) {
                return script::attach_unicode(tx, expression, kind);
            }
        }
    }
    let mut utf8 = [0; 4];
    let text: &str = c.encode_utf8(&mut utf8);
    if !draws_character(expression.ctx, expression.mode, c) {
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
        tx.expand(entry.expansion_cost)?;
        limits = entry.limits;
    } else if !is_symbol(tx, c, marks) {
        return Err(ErrorKind::InvalidCharacter);
    }
    if marks.is_empty() && math {
        limits |= katex_catalog::is_function_character(text);
    }
    let mut atom = AtomFlags::ATOM;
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
    match command.name {
        "\\bgroup" => {
            admit(tx, command)?;
            open_group(tx, End::Group { bgroup: true }, false)?;
        }
        "\\egroup" => {
            admit(tx, command)?;
            return end_brace(tx, expression, false);
        }
        // Spliced into the expression around `\mod`, it could take a size there.
        "\\\\" if expression.ctx.has(Ctx::NO_INFIX) => {
            return Err(ErrorKind::NotAllowedAsArgument);
        }
        "\\left" => leftright::left(tx, id)?,
        "\\right" => leftright::right(tx, expression, id)?,
        "\\middle" => leftright::middle(tx, id)?,
        "\\limits" | "\\nolimits" => script::limits(tx, expression)?,
        // It is defined as `'`, a prime in math.
        "\\rq" if expression.mode == Mode::Math => {
            admit(tx, command)?;
            script::prime(tx, expression)?;
        }
        _ if command.infix => infix::open(tx, expression, id)?,
        _ => {
            admit(tx, command)?;
            if command.name == "\\\\" && separates_rows(tx, expression) {
                // A new cell: nothing for a script to attach to.
                let mut cell = expression;
                cell.atom = AtomFlags::default();
                cell.infix_seen = false;
                tx.set_top(Frame::Expr(cell));
                tx.flags.0 |= StateFlags::AFTER_CR;
            } else if args::count(command) == 0 {
                deliver(tx, expression, Some(id), Carried::default());
            } else {
                tx.push(Frame::Call(new_call(id)))?;
            }
        }
    }
    Ok(Flow::Done)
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
        // `\tag` also takes a star, and is not supported.
        star_pending: matches!(command.name, "\\operatorname" | "\\hspace"),
        skipped: false,
        unbraced: false,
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

/// Whether the character, or a space in text, can be drawn here.
pub(super) fn draws_character(ctx: Ctx, mode: Mode, c: char) -> bool {
    // Text in a named family takes its blackboard letters from another font.
    let replaced = mode == Mode::Text && ctx.has(Ctx::FAMILY) && is_blackboard(c);
    !(no_text_font(ctx, mode) || ctx.heavy() && is_ams_character(mode, c) && !replaced)
}

/// Whether the command can be drawn here. Its arguments are checked as they
/// are read.
pub(super) fn draws_command(ctx: Ctx, mode: Mode, name: &str) -> bool {
    if no_text_font(ctx, mode) && !draws_no_glyph(name) {
        return false;
    }
    // In bold or italic math, `\char` can name any AMS glyph.
    !(ctx.heavy() && (is_ams_command(mode, name) || mode == Mode::Math && name == "\\char"))
}

/// The commands that are known to work where text has no font. Others are
/// refused, whether they draw a glyph of their own or not.
fn draws_no_glyph(name: &str) -> bool {
    matches!(
        name,
        "\\text"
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
    )
}

/// The letterlike blackboard capitals, such as `ℂ` and `ℝ`.
fn is_blackboard(c: char) -> bool {
    matches!(
        c,
        '\u{2102}' | '\u{210D}' | '\u{2115}' | '\u{2119}' | '\u{211A}' | '\u{211D}' | '\u{2124}'
    )
}

/// Characters drawn from the AMS font, which has no bold or italic.
fn is_ams_character(mode: Mode, c: char) -> bool {
    match c {
        '\u{A5}' | '\u{2102}' | '\u{210D}' | '\u{2115}' | '\u{2119}' | '\u{211A}' | '\u{211D}'
        | '\u{2124}' => true,
        '\u{F0}'
        | '\u{3DD}'
        | '\u{2132}'
        | '\u{2136}'..='\u{2138}'
        | '\u{2141}'
        | '\u{2201}'
        | '\u{2221}'
        | '\u{2222}'
        | '\u{2713}' => mode == Mode::Math,
        _ => false,
    }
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
