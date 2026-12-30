//! Definitions made in the formula (design sections 2 and 3): `\def` and its
//! kin, `\newcommand`, `\let`, `\futurelet`, and `\message`, `\errmessage` and
//! `\show`, which read an argument and leave nothing.
//!
//! These read unexpanded tokens. A [`Frame::Def`] says how far one has been
//! read; the tokens kept for it are in [`Pending`], which `apply` fills.

use std::sync::Arc;

use katex_catalog::{Command, Source};

use super::state::{MAX_EXPAND, Tx};
use super::types::{
    Binding, Ctx, Def, DefKind, DefStage, Definition, End, Expr, Frame, GrammarState, Key, Meaning,
    Pending, Record, Reject, StateFlags, Tok,
};
use super::{Definitions, ErrorKind, cd, check, env, expr, macros};
use crate::{CmdId, Terminal};

/// The commands that this module reads.
pub(super) fn kind(name: &str) -> Option<(DefKind, bool)> {
    Some(match name {
        "\\def" => (DefKind::Def, false),
        "\\gdef" => (DefKind::Def, true),
        "\\edef" => (DefKind::Edef, false),
        "\\xdef" => (DefKind::Edef, true),
        "\\let" => (DefKind::Let, false),
        "\\futurelet" => (DefKind::Futurelet, false),
        "\\global" => (DefKind::Prefix, true),
        "\\long" => (DefKind::Prefix, false),
        "\\newcommand" => (DefKind::New, false),
        "\\renewcommand" => (DefKind::Renew, false),
        "\\providecommand" => (DefKind::Provide, false),
        "\\message" | "\\errmessage" => (DefKind::Message, false),
        "\\show" => (DefKind::Show, false),
        _ => return None,
    })
}

/// The command a definition frame is named after.
pub(super) fn command(kind: DefKind) -> &'static str {
    match kind {
        DefKind::Prefix => "\\global",
        DefKind::Def => "\\def",
        DefKind::Edef => "\\edef",
        DefKind::Let => "\\let",
        DefKind::Futurelet => "\\futurelet",
        DefKind::New => "\\newcommand",
        DefKind::Renew => "\\renewcommand",
        DefKind::Provide => "\\providecommand",
        DefKind::Message => "\\message",
        DefKind::Show => "\\show",
    }
}

/// The stack index of the list whose end also ends a definition made here.
fn scope(tx: &Tx<'_>) -> Result<u16, Reject> {
    let refused = ErrorKind::NotAllowedAsArgument;
    for below in 0..tx.depth() {
        let Some(Frame::Expr(e)) = tx.peek(below) else {
            continue;
        };
        match e.end {
            // These make no group.
            End::LeftRight { .. } | End::Dollar | End::Paren => continue,
            End::Bracket(_) | End::CdLabel { .. } => return Err(refused),
            // A function parses its argument in a group; a macro splices it.
            End::Argument => {
                let function = matches!(tx.peek(below + 1), Some(Frame::Call(c))
                    if super::args::callee(c)
                        .is_some_and(|id| id.command().source == Source::Function));
                if !function {
                    return Err(refused);
                }
            }
            End::Eof | End::Group { .. } | End::SemiSimple | End::Cell(_) => {}
        }
        return u16::try_from(tx.depth() - below - 1).map_err(|_| ErrorKind::TooDeep);
    }
    Err(refused)
}

/// The name of one of these commands in list position.
pub(super) fn start(tx: &mut Tx<'_>, mut expression: Expr, id: CmdId) -> Result<(), Reject> {
    let command = id.command();
    let (kind, global) = kind(command.name).ok_or(ErrorKind::UnknownCommand)?;
    // `\message`, `\errmessage` and `\show` define nothing.
    if tx.definitions() == Definitions::Refuse && !matches!(kind, DefKind::Message | DefKind::Show)
    {
        return Err(ErrorKind::DefinitionRefused);
    }
    if refused_in(tx, expression) {
        return Err(ErrorKind::NotAllowedAsArgument);
    }
    let scope = scope(tx)?;
    expr::admit(tx, command)?;
    // A macro that expands to nothing leaves the atom before it; the other
    // commands leave a node without one behind.
    let macro_like = matches!(
        kind,
        DefKind::New | DefKind::Renew | DefKind::Provide | DefKind::Message | DefKind::Show
    );
    if !macro_like {
        expression.atom = super::types::AtomFlags::default();
        tx.set_top(Frame::Expr(expression));
    }
    push(tx, kind, global, scope)
}

/// The name of one of these commands inside the braces around the delimiter of
/// a `\big` command. `KaTeX` parses them as a group that leaves only the
/// delimiter, so a local definition lasts as long as the call on top does.
/// `\futurelet` is not read there: the tokens it puts back cannot always be
/// completed, and error recovery expects it to be refused.
pub(super) fn start_in_delimiter(tx: &mut Tx<'_>, id: CmdId) -> Result<(), Reject> {
    let command = id.command();
    let (kind, global) = kind(command.name).ok_or(ErrorKind::InvalidDelimiter)?;
    if kind == DefKind::Futurelet {
        return Err(ErrorKind::InvalidDelimiter);
    }
    if tx.definitions() == Definitions::Refuse && !matches!(kind, DefKind::Message | DefKind::Show)
    {
        return Err(ErrorKind::DefinitionRefused);
    }
    if refused_in(tx, tx.expr()) {
        return Err(ErrorKind::NotAllowedAsArgument);
    }
    let scope = u16::try_from(tx.depth() - 1).map_err(|_| ErrorKind::TooDeep)?;
    expr::admit(tx, command)?;
    push(tx, kind, global, scope)
}

/// Whether no definition may stand in or around `expression`.
fn refused_in(tx: &Tx<'_>, expression: Expr) -> bool {
    // A body must not define: nothing is recorded while splicing.
    tx.nesting > 0
        || tx.splice_len > 0
        // `KaTeX` ends an option at the first `]` outside braces, which the
        // tokens of a definition could be.
        || expression.ctx.has(Ctx::WALKED | Ctx::IN_TAG | Ctx::STYLE | Ctx::IN_BRACKET)
        || cd::is_top(expression.end)
        || matches!(expression.end, End::Bracket(_) | End::CdLabel { .. })
        || tx.flags.has(StateFlags::TAGGED)
}

fn push(tx: &mut Tx<'_>, kind: DefKind, global: bool, scope: u16) -> Result<(), Reject> {
    let stage = match kind {
        DefKind::Prefix => DefStage::Command,
        DefKind::Message => DefStage::Argument,
        DefKind::Show => DefStage::Token,
        DefKind::New | DefKind::Renew | DefKind::Provide => DefStage::NewName,
        _ => DefStage::Name,
    };
    tx.push(Frame::Def(Def {
        kind,
        stage,
        global,
        skip: false,
        params: 0,
        braces: 0,
        stretch: false,
        scope,
    }))
}

/// A `}` that `\let` or `\show` takes as its token where it is the brace that
/// ends a scanned argument. `KaTeX` then reads all that follows as part of the
/// argument, up to the end of the input. It is accepted where nothing but that
/// end has to follow the argument: the command is in the outermost list and
/// takes no further argument.
fn unclosed(tx: &mut Tx<'_>) -> Result<(), Reject> {
    let refused = ErrorKind::MissingArgument;
    let (Some(Frame::Expr(contents)), Some(Frame::Call(call)), Some(Frame::Expr(around))) =
        (tx.peek(0), tx.peek(1), tx.peek(2))
    else {
        return Err(refused);
    };
    let last = super::args::callee(call).is_some_and(|id| {
        id.command().source == Source::Function
            && usize::from(call.next_arg) + 1 == super::args::count(id.command())
    });
    if tx.depth() != 3
        || contents.end != End::Argument
        || around.end != End::Eof
        || !last
        // A local definition of the argument would not survive the frames.
        || tx.defs.iter().any(|b| b.depth > 0)
    {
        return Err(refused);
    }
    tx.pop();
    tx.pop();
    tx.set_top(Frame::Expr(Expr {
        end: End::Eof,
        ..contents
    }));
    Ok(())
}

/// Whether `KaTeX` counts braces around this definition before it reads it, so
/// that an unpaired one would end the argument.
fn scanned(tx: &Tx<'_>) -> bool {
    tx.ctx().has(Ctx::SCANNED)
}

/// What a name means to `KaTeX` before this definition.
fn exists(tx: &Tx<'_>, terminal: Terminal<'_>) -> Option<bool> {
    if macros::find(tx.defs, tx.host(), tx.scope_end, terminal).is_some() {
        return Some(true);
    }
    match terminal {
        Terminal::Command(_) | Terminal::ControlSpace => Some(true),
        Terminal::Name(name) => (!name.contains('@')).then_some(false),
        // Past ASCII the catalog lists every character that `KaTeX` has a
        // meaning for. A lone combining mark was not probed.
        Terminal::Char { c, marks: "" } if !c.is_ascii() => {
            (!('\u{300}'..='\u{36F}').contains(&c)).then(|| katex_catalog::is_defined_character(c))
        }
        // The ASCII characters that are surely symbols.
        Terminal::Char { c, marks: "" } => {
            (c.is_ascii_alphanumeric() || "[(+-=<>/|,;:!?*".contains(c)).then_some(true)
        }
        _ => None,
    }
}

/// Whether the terminal can be given a meaning without breaking what closes
/// the input.
fn definable(tx: &Tx<'_>, terminal: Terminal<'_>) -> bool {
    match terminal {
        Terminal::Char { c, marks: "" } => {
            (c.is_ascii_graphic() || !c.is_ascii())
                && !c.is_ascii_digit()
                && !".]\\{}$&#^_%".contains(c)
                // A macro whose argument this is may read the character after
                // it, as `\substack` reads the name of its `subarray`.
                && !(0..tx.depth()).any(|below| {
                    matches!(tx.peek(below), Some(Frame::Call(call)) if super::args::callee(call)
                        .is_some_and(|id| id.command().source == Source::Macro))
                })
                // `\end` reads the name of the environment with it.
                && !(0..tx.depth()).any(|below| {
                    matches!(tx.peek(below), Some(Frame::Expr(e)) if matches!(e.end,
                        End::Cell(cell) if env::environment(cell.env)
                            .is_some_and(|e| e.name.contains(c))))
                })
        }
        _ => macros::key_name(terminal).is_some_and(|name| !macros::reserved(name)),
    }
}

/// The name that is being defined.
fn name(tx: &mut Tx<'_>, def: &mut Def, terminal: Terminal<'_>) -> Result<(), Reject> {
    let refused = ErrorKind::NotAllowedAsArgument;
    let found = match def.kind {
        DefKind::New | DefKind::Renew | DefKind::Provide => Some(exists(tx, terminal)),
        _ => None,
    };
    match (def.kind, found) {
        (DefKind::New, Some(Some(true))) => return Err(ErrorKind::AlreadyDefined),
        (DefKind::Renew, Some(Some(false))) => return Err(ErrorKind::NotDefined),
        (_, Some(None)) => return Err(refused),
        // Nothing changes, so the name can be any that exists.
        (DefKind::Provide, Some(Some(true))) => {
            def.skip = true;
            tx.record = Record::Nothing;
            return Ok(());
        }
        _ => {}
    }
    // Environments read this one, as a number.
    let stretch = terminal == Terminal::Name("\\arraystretch")
        && matches!(
            def.kind,
            DefKind::Def | DefKind::New | DefKind::Renew | DefKind::Provide
        );
    def.stretch = stretch;
    if !stretch && !definable(tx, terminal) {
        return Err(refused);
    }
    tx.record = Record::Name;
    Ok(())
}

/// The definition is complete: the frame ends.
fn end(tx: &mut Tx<'_>, def: Def, record: Record) {
    tx.pop();
    tx.record = if def.skip { Record::Nothing } else { record };
}

fn define(def: Def) -> Record {
    Record::Define {
        scope: def.scope,
        global: def.global,
        params: def.params,
        token: false,
    }
}

/// Reads one terminal of a definition. Spaces and tokens that `KaTeX` would
/// not take here are refused unless the rule says otherwise.
pub(super) fn step(tx: &mut Tx<'_>, mut def: Def, terminal: Terminal<'_>) -> Result<(), Reject> {
    let read = match def.stage {
        DefStage::Command | DefStage::Name => command_or_name,
        DefStage::Parameters | DefStage::Parameter | DefStage::Body => parameters_and_body,
        DefStage::NewName
        | DefStage::BracedName
        | DefStage::NameEnd
        | DefStage::Count
        | DefStage::Digit
        | DefStage::DigitEnd
        | DefStage::NewBody
        | DefStage::BracedBody => new_command,
        DefStage::LetTarget
        | DefStage::LetValue
        | DefStage::LetSpace
        | DefStage::First
        | DefStage::Second => copies,
        DefStage::Argument | DefStage::Swallow | DefStage::Token => discarded,
    };
    if read(tx, &mut def, terminal)? {
        tx.set_top(Frame::Def(def));
    }
    Ok(())
}

/// A prefix or the name.
fn command_or_name(tx: &mut Tx<'_>, def: &mut Def, terminal: Terminal<'_>) -> Result<bool, Reject> {
    let invalid = ErrorKind::MissingArgument;
    let space = terminal == Terminal::Space;
    let brace = matches!(terminal, Terminal::BeginGroup | Terminal::EndGroup);
    match def.stage {
        DefStage::Command => {
            if space {
                return Ok(false);
            }
            let Terminal::Command(id) = terminal else {
                return Err(invalid);
            };
            let (next, global) = kind(id.command().name).ok_or(invalid)?;
            let prefixable = matches!(
                next,
                DefKind::Def | DefKind::Edef | DefKind::Let | DefKind::Futurelet | DefKind::Prefix
            );
            // Nor after a prefix inside the braces of a delimiter.
            let delimiter = next == DefKind::Futurelet
                && matches!(tx.peek(1), Some(Frame::Call(c)) if c.group.is_some());
            if delimiter {
                return Err(ErrorKind::InvalidDelimiter);
            }
            if !prefixable || macros::find(tx.defs, tx.host(), tx.scope_end, terminal).is_some() {
                return Err(invalid);
            }
            expr::admit(tx, id.command())?;
            def.kind = next;
            def.global |= global;
            if next != DefKind::Prefix {
                def.stage = DefStage::Name;
            }
        }
        DefStage::Name => {
            if space || brace {
                return Err(invalid);
            }
            name(tx, def, terminal)?;
            def.stage = match def.kind {
                DefKind::Let => DefStage::LetTarget,
                DefKind::Futurelet => DefStage::First,
                _ => DefStage::Parameters,
            };
        }
        _ => {}
    }
    Ok(true)
}

/// The parameter text and the body of `\def` and its kin.
fn parameters_and_body(
    tx: &mut Tx<'_>,
    def: &mut Def,
    terminal: Terminal<'_>,
) -> Result<bool, Reject> {
    let invalid = ErrorKind::MissingArgument;
    let plain = |c: char| check::is_char(terminal, c);
    match def.stage {
        DefStage::Parameters if def.stretch && terminal != Terminal::BeginGroup => {
            return Err(invalid);
        }
        DefStage::Parameters => match terminal {
            Terminal::BeginGroup => def.stage = DefStage::Body,
            Terminal::Hash => def.stage = DefStage::Parameter,
            _ => {
                if terminal == Terminal::EndGroup && scanned(tx) {
                    return Err(invalid);
                }
                if !Tok::storable(terminal) {
                    return Err(invalid);
                }
                tx.record = Record::Delimiter;
            }
        },
        DefStage::Parameter => {
            // `#{` puts the brace at both ends; such a macro is not used.
            if terminal == Terminal::BeginGroup {
                def.stage = DefStage::Body;
                tx.record = Record::Unusable;
            } else {
                let next = char::from(b'1' + def.params);
                if def.params >= 9 || !plain(next) {
                    return Err(invalid);
                }
                def.params += 1;
                def.stage = DefStage::Parameters;
                tx.record = Record::Parameter;
            }
        }
        DefStage::Body if def.stretch && !(terminal == Terminal::EndGroup && def.params > 1) => {
            // One dot, and at least one digit other than zero.
            match terminal {
                Terminal::Char { c: '.', marks: "" } if def.params % 2 == 0 => def.params += 1,
                Terminal::Char { c: '0', marks: "" } => {}
                Terminal::Char {
                    c: '1'..='9',
                    marks: "",
                } => def.params |= 2,
                _ => return Err(invalid),
            }
            tx.record = Record::Body;
        }
        DefStage::Body => {
            if terminal == Terminal::EndGroup && def.stretch {
                def.params = 0;
            }
            if terminal == Terminal::EndGroup && def.braces == 0 {
                end(tx, *def, define(*def));
                return Ok(false);
            }
            match terminal {
                Terminal::BeginGroup => def.braces = def.braces.checked_add(1).ok_or(invalid)?,
                Terminal::EndGroup => def.braces -= 1,
                _ => {}
            }
            if !Tok::storable(terminal) {
                return Err(invalid);
            }
            if def.kind == DefKind::Edef {
                expanded(tx, terminal)?;
                // Each `}` that closes a group of the body costs one too.
                if tx.expansions.saturating_add(def.braces) > MAX_EXPAND {
                    return Err(ErrorKind::ExpansionLimit);
                }
            }
            tx.record = Record::Body;
        }
        _ => {}
    }
    Ok(true)
}

/// The name, count and body of `\newcommand` and its kin.
fn new_command(tx: &mut Tx<'_>, def: &mut Def, terminal: Terminal<'_>) -> Result<bool, Reject> {
    let invalid = ErrorKind::MissingArgument;
    let plain = |c: char| check::is_char(terminal, c);
    let space = terminal == Terminal::Space;
    let brace = matches!(terminal, Terminal::BeginGroup | Terminal::EndGroup);
    match def.stage {
        DefStage::NewName => match terminal {
            Terminal::Space => {}
            Terminal::BeginGroup => def.stage = DefStage::BracedName,
            Terminal::EndGroup => return Err(invalid),
            _ => {
                name(tx, def, terminal)?;
                def.stage = DefStage::Count;
            }
        },
        // Exactly one token stands between the braces.
        DefStage::BracedName => {
            if space || brace {
                return Err(invalid);
            }
            name(tx, def, terminal)?;
            def.stage = DefStage::NameEnd;
        }
        DefStage::NameEnd => {
            if terminal != Terminal::EndGroup {
                return Err(invalid);
            }
            def.stage = DefStage::Count;
        }
        DefStage::Count if plain('[') && !def.stretch => def.stage = DefStage::Digit,
        DefStage::Count | DefStage::NewBody => match terminal {
            Terminal::Space => {}
            Terminal::BeginGroup => def.stage = DefStage::BracedBody,
            Terminal::EndGroup => return Err(invalid),
            _ if def.stretch => return Err(invalid),
            // A lone `[` would start the count.
            _ if plain('[') => return Err(invalid),
            _ => {
                if !Tok::storable(terminal) {
                    return Err(invalid);
                }
                let mut record = define(*def);
                if let Record::Define { token, .. } = &mut record {
                    *token = true;
                }
                end(tx, *def, record);
                return Ok(false);
            }
        },
        // `{[}` is read as `[`.
        DefStage::BracedBody if plain('[') => return Err(invalid),
        DefStage::BracedBody => {
            def.stage = DefStage::Body;
            return parameters_and_body(tx, def, terminal);
        }
        DefStage::Digit | DefStage::DigitEnd => match terminal {
            Terminal::Space => {
                if def.braces > 0 {
                    def.stage = DefStage::DigitEnd;
                }
            }
            Terminal::Char { c, marks: "" }
                if def.stage == DefStage::Digit && c.is_ascii_digit() =>
            {
                let digit = u8::try_from(u32::from(c) - u32::from('0')).unwrap_or(0);
                // `braces` counts the digits here.
                def.params = def
                    .params
                    .checked_mul(10)
                    .and_then(|n| n.checked_add(digit))
                    .filter(|&n| n <= 9)
                    .ok_or(invalid)?;
                def.braces = 1;
            }
            _ if plain(']') && def.braces > 0 => {
                def.braces = 0;
                def.stage = DefStage::NewBody;
            }
            _ => return Err(invalid),
        },
        _ => {}
    }
    Ok(true)
}

/// The tokens of `\let` and `\futurelet`.
fn copies(tx: &mut Tx<'_>, def: &mut Def, terminal: Terminal<'_>) -> Result<bool, Reject> {
    let invalid = ErrorKind::MissingArgument;
    let plain = |c: char| check::is_char(terminal, c);
    let space = terminal == Terminal::Space;
    let brace = matches!(terminal, Terminal::BeginGroup | Terminal::EndGroup);
    match def.stage {
        DefStage::LetTarget | DefStage::LetValue | DefStage::LetSpace => {
            if space && def.stage != DefStage::LetSpace {
                // Spaces before `=`, and one after it.
                if def.stage == DefStage::LetValue {
                    def.stage = DefStage::LetSpace;
                    tx.set_top(Frame::Def(*def));
                }
                return Ok(false);
            }
            if def.stage == DefStage::LetTarget && plain('=') {
                def.stage = DefStage::LetValue;
            } else if terminal == Terminal::BeginGroup && scanned(tx) {
                return Err(invalid);
            } else {
                let mut scope = def.scope;
                let ends_argument = terminal == Terminal::EndGroup && scanned(tx);
                let record = Record::Let {
                    scope,
                    global: def.global,
                };
                end(tx, *def, record);
                if ends_argument {
                    unclosed(tx)?;
                    // The argument is now the outermost list.
                    scope = 0;
                    tx.record = Record::Let {
                        scope,
                        global: def.global,
                    };
                }
                return Ok(false);
            }
        }
        DefStage::First => {
            if brace && scanned(tx) {
                return Err(invalid);
            }
            if !Tok::storable(terminal) {
                return Err(invalid);
            }
            // The name may not be read again, and a character must be followed
            // by plain characters (see below).
            let unreadable = tx.pending.is_some_and(|p| {
                p.key.is(terminal)
                    || reaches(tx, terminal, &p.key)
                    || matches!(p.key, Key::Char(_)) && !plain_character(terminal)
            });
            if unreadable {
                return Err(ErrorKind::NotAllowedAsArgument);
            }
            // It is read after the second token, so it must be readable, and
            // something must be able to follow it.
            let mut trial = *tx;
            trial.pop();
            reread(&mut trial, terminal)?;
            let relax = CmdId::from_name("\\relax").ok_or(invalid)?;
            reread(&mut trial, Terminal::Command(relax))?;
            def.stage = DefStage::Second;
            tx.record = Record::First;
        }
        DefStage::Second => {
            second(tx, *def, terminal)?;
            return Ok(false);
        }
        _ => {}
    }
    Ok(true)
}

/// The second token of `\futurelet`, after which both are read again.
fn second(tx: &mut Tx<'_>, def: Def, terminal: Terminal<'_>) -> Result<(), Reject> {
    let invalid = ErrorKind::MissingArgument;
    // In a scanned argument a `}` is put back after the first token.
    let ends_argument = terminal == Terminal::EndGroup && scanned(tx);
    if terminal == Terminal::BeginGroup && scanned(tx) {
        return Err(invalid);
    }
    let pending = tx.pending.ok_or(invalid)?;
    let first = pending
        .first
        .as_ref()
        .and_then(Tok::terminal)
        .ok_or(invalid)?;
    // The new meaning is not known until `apply`. A character with a
    // new meaning changes how literals and `KaTeX`'s own macros are
    // read, so only characters that open neither may follow it.
    let opens = matches!(pending.key, Key::Char(_))
        && !(plain_character(first) && plain_character(terminal));
    if opens
        || pending.key.is(first)
        || pending.key.is(terminal)
        || reaches(tx, terminal, &pending.key)
    {
        return Err(ErrorKind::NotAllowedAsArgument);
    }
    let record = Record::Let {
        scope: def.scope,
        global: def.global,
    };
    end(tx, def, record);
    reread(tx, first)?;
    if ends_argument && !matches!(tx.top(), Frame::Expr(e) if e.end == End::Argument) {
        return Err(invalid);
    }
    reread(tx, terminal)?;
    // The group of the definition has ended, and a local one with it.
    if !def.global && tx.depth() <= usize::from(def.scope) {
        tx.record = Record::Nothing;
    }
    Ok(())
}

/// A character that is no macro of `KaTeX`'s and no Unicode script, so that
/// reading it reads no other character.
fn plain_character(terminal: Terminal<'_>) -> bool {
    let Terminal::Char { c, .. } = terminal else {
        return false;
    };
    katex_catalog::character_macro(c.encode_utf8(&mut [0; 4])).is_none()
        && super::script::unicode(c).is_none()
}

/// The argument of `\message`, `\errmessage` and `\show`.
fn discarded(tx: &mut Tx<'_>, def: &mut Def, terminal: Terminal<'_>) -> Result<bool, Reject> {
    let invalid = ErrorKind::MissingArgument;
    match def.stage {
        DefStage::Argument => match terminal {
            Terminal::Space => {}
            Terminal::BeginGroup => def.stage = DefStage::Swallow,
            Terminal::EndGroup => return Err(invalid),
            _ => {
                tx.pop();
                return Ok(false);
            }
        },
        DefStage::Swallow => match terminal {
            Terminal::EndGroup if def.braces == 0 => {
                tx.pop();
                return Ok(false);
            }
            Terminal::EndGroup => def.braces -= 1,
            Terminal::BeginGroup => def.braces = def.braces.checked_add(1).ok_or(invalid)?,
            _ => {}
        },
        // It takes one token, a brace included.
        DefStage::Token => {
            if terminal == Terminal::BeginGroup && scanned(tx) {
                return Err(invalid);
            }
            let ends_argument = terminal == Terminal::EndGroup && scanned(tx);
            tx.pop();
            if ends_argument {
                unclosed(tx)?;
            }
            return Ok(false);
        }
        _ => {}
    }
    Ok(true)
}

/// The most body tokens that [`reaches`] looks at.
const MAX_SEARCHED: u16 = 1024;

/// Whether using `terminal` could read the name `key`. `KaTeX` reads the tokens
/// of `\futurelet` again with the name already bound, which `check` does not
/// know yet, so such a token is refused.
fn reaches(tx: &Tx<'_>, terminal: Terminal<'_>, key: &Key) -> bool {
    fn search(tx: &Tx<'_>, terminal: Terminal<'_>, key: &Key, left: &mut u16) -> bool {
        match macros::find(tx.defs, tx.host(), tx.scope_end, terminal) {
            None | Some((_, Meaning::Unusable)) => false,
            // The copied token is read as itself.
            Some((_, Meaning::Alias { target, .. })) => {
                target.terminal().is_some_and(|t| key.is(t))
            }
            Some((_, Meaning::Macro(definition))) => {
                definition.body.iter().filter_map(Tok::terminal).any(|t| {
                    // Too much to search counts as reaching it.
                    let Some(rest) = left.checked_sub(1) else {
                        return true;
                    };
                    *left = rest;
                    key.is(t) || search(tx, t, key, left)
                })
            }
        }
    }
    let mut left = MAX_SEARCHED;
    search(tx, terminal, key, &mut left)
}

/// Reads a token that `\futurelet` puts back.
fn reread(tx: &mut Tx<'_>, terminal: Terminal<'_>) -> Result<(), Reject> {
    check::read(tx, terminal)?;
    // It may not start a definition: nothing could record it in this step.
    if matches!(tx.top(), Frame::Def(_)) {
        return Err(ErrorKind::NotAllowedAsArgument);
    }
    Ok(())
}

/// A token of an `\edef` body, which `KaTeX` expands at once: only what does
/// not expand is kept, and each token costs an expansion.
fn expanded(tx: &mut Tx<'_>, terminal: Terminal<'_>) -> Result<(), Reject> {
    let refused = ErrorKind::NotAllowedAsArgument;
    if macros::find(tx.defs, tx.host(), tx.scope_end, terminal).is_some() {
        return Err(refused);
    }
    match terminal {
        Terminal::Command(id) if is_macro(tx, id.command()) => return Err(refused),
        // A `\\verb` token cannot be expanded either.
        Terminal::Name(_) | Terminal::Verb { .. } => return Err(refused),
        Terminal::Char { c, .. } => {
            let mut utf8 = [0; 4];
            if katex_catalog::character_macro(c.encode_utf8(&mut utf8)).is_some() {
                return Err(refused);
            }
        }
        _ => {}
    }
    tx.expand(1)
}

fn is_macro(tx: &Tx<'_>, command: &Command) -> bool {
    command.source == Source::Macro
        || command.facts_for(tx.strictness()).expansion_cost > 0
        || kind(command.name).is_some()
}

/// Whether the input may end inside this definition: `\let` and `\futurelet`
/// take the end of the input as a token.
pub(super) fn is_complete(mut tx: Tx<'_>, def: Def) -> bool {
    match def.stage {
        // `\show` takes the end of the input as its token.
        DefStage::LetTarget
        | DefStage::LetValue
        | DefStage::LetSpace
        | DefStage::First
        | DefStage::Token => {
            tx.pop();
            check::ends_here(tx)
        }
        DefStage::Second => {
            tx.pop();
            let first = tx.pending.and_then(|p| p.first.as_ref());
            let read = first
                .and_then(Tok::terminal)
                .is_some_and(|t| reread(&mut tx, t).is_ok());
            read && check::ends_here(tx)
        }
        _ => false,
    }
}

impl Key {
    pub(super) fn is(&self, terminal: Terminal<'_>) -> bool {
        match self {
            Self::Char(c) => check::is_char(terminal, *c),
            Self::Name(name) => macros::key_name(terminal) == Some(name),
        }
    }
}

/// The meaning `\let` gives a name: a copy of a macro, or the token itself.
fn meaning_of(state: &GrammarState, terminal: Terminal<'_>) -> Meaning {
    let defs = state.defs.as_deref().map_or(&[][..], Vec::as_slice);
    if let Some((_, meaning)) = macros::find(defs, &state.grammar.macros, u16::MAX, terminal) {
        return meaning.clone();
    }
    let usable = match terminal {
        Terminal::Char { c, marks } => !(marks.is_empty() && "$".contains(c)),
        Terminal::Command(id) => {
            !macros::reserved(id.command().name)
                && !id.command().infix
                && kind(id.command().name).is_none()
        }
        _ => false,
    };
    // `\relax` and the greek letters that are reserved are safe to copy.
    let copyable = matches!(terminal, Terminal::Command(id) if !id.command().infix
        && (id.command().name == "\\relax" || id.command().math_symbol_group.is_some()));
    match Tok::new(terminal) {
        Some(target) if usable || copyable => Meaning::Alias {
            is_macro: matches!(terminal, Terminal::Command(id)
                if id.command().source == Source::Macro),
            target,
        },
        _ => Meaning::Unusable,
    }
}

/// Writes what `check` decided about a definition.
pub(super) fn record(state: &mut GrammarState, record: Record, terminal: Terminal<'_>) {
    match record {
        Record::Nothing => {}
        Record::Name => {
            let key = match terminal {
                Terminal::Char { c, .. } => Key::Char(c),
                _ => Key::Name(macros::key_name(terminal).unwrap_or_default().into()),
            };
            state.pending = Some(Arc::new(Pending::new(key)));
        }
        Record::Define {
            scope,
            global,
            params,
            token,
        } => {
            let Some(pending) = state.pending.take() else {
                return;
            };
            let mut pending = Arc::unwrap_or_clone(pending);
            if token {
                pending.body.extend(Tok::new(terminal));
            }
            pending.delimiters.resize(usize::from(params), None);
            let definition = Definition::new(
                pending.prefix,
                pending.delimiters,
                pending.body,
                params,
                !pending.unusable,
            );
            let meaning = Meaning::Macro(Arc::new(definition));
            bind(state, pending.key, meaning, scope, global);
        }
        Record::Let { scope, global } => {
            let meaning = meaning_of(state, terminal);
            if let Some(pending) = state.pending.take() {
                bind(state, pending.key.clone(), meaning, scope, global);
            }
        }
        _ => {
            let Some(pending) = state.pending.as_mut().map(Arc::make_mut) else {
                return;
            };
            match record {
                Record::Delimiter => match (pending.delimiters.last_mut(), Tok::new(terminal)) {
                    (None, Some(token)) => pending.prefix.push(token),
                    // Only one token can end an argument.
                    (Some(last @ None), Some(token)) => *last = Some(token),
                    _ => pending.unusable = true,
                },
                Record::Parameter => pending.delimiters.push(None),
                Record::Unusable => pending.unusable = true,
                Record::Body => {
                    if pending.body.len() > macros::MAX_BODY {
                        pending.unusable = true;
                    } else {
                        pending.body.extend(Tok::new(terminal));
                    }
                }
                Record::First => pending.first = Tok::new(terminal),
                _ => {}
            }
        }
    }
}

/// Adds a binding. A global one replaces every other of its name, a local one
/// the one of its name that ends where it does, so that defining a name again
/// and again keeps one binding.
fn bind(state: &mut GrammarState, key: Key, meaning: Meaning, scope: u16, global: bool) {
    let depth = if global { 0 } else { scope };
    // A macro call reads its definition by its place.
    let in_call = state.splice_len > 0;
    let defs = Arc::make_mut(state.defs.get_or_insert_default());
    if global {
        defs.retain(|b| b.key != key);
    } else if !in_call {
        // Not a let chain: those need Rust 1.88, the workspace says 1.85.
        if let Some(old) = defs.iter().rposition(|b| b.depth == depth && b.key == key) {
            defs.remove(old);
        }
    }
    defs.push(Binding {
        key,
        meaning,
        depth,
    });
}
