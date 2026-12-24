//! The classes of token that may follow (design section 7).
//!
//! A structural terminal (`{`, `^`, `&`, `\right`, an infix command, ...)
//! always has the same class. Any other terminal is classed by what reads it:
//! a list, a script, an argument or a literal. A class is in the set if one of
//! the terminals probed for it is permitted.

use katex_catalog::commands;

use super::args::{self, Slot};
use super::check::push_literal;
use super::literal::Step;
use super::types::{
    Allowed, Call, ClassSet, DefStage, End, Frame, Key, Literal, Meaning, Phase, StateFlags,
    TokenClass,
};
use super::{GrammarState, Mode, defs, script};
use crate::{CmdId, Terminal};

/// Characters that are probed besides printable ASCII: letters, symbols and
/// Unicode scripts.
const UNICODE: [char; 8] = ['é', 'α', '中', 'ℝ', '∑', '→', '²', '₁'];

/// What reads a terminal that is not structural.
#[derive(Clone, Copy)]
pub(super) enum Role {
    List,
    /// An argument or operand of one kind.
    Slot(TokenClass),
    /// A literal automaton, which may hand the terminal back to the list.
    Literal(Literal),
}

impl GrammarState {
    /// The classes of token that may follow, for the completion engine.
    /// [`permits`](Self::permits) is exact about single terminals.
    #[must_use]
    pub fn allowed_next(&self) -> Allowed {
        let mut classes = ClassSet::default();
        if self.is_complete() {
            classes.insert(TokenClass::EndOfInput);
        }
        let mut probe = |terminal: Terminal<'_>| {
            if let Some(class) = self.class(terminal) {
                // Most terminals of a class found are not checked.
                if !classes.contains(class) && self.permits(terminal) {
                    classes.insert(class);
                }
            }
        };
        for terminal in [
            Terminal::BeginGroup,
            Terminal::EndGroup,
            Terminal::Sup,
            Terminal::Sub,
            Terminal::Amp,
            Terminal::Hash,
            Terminal::Space,
            Terminal::ControlSpace,
            Terminal::Verb { terminated: true },
            Terminal::Name("\\begingroup"),
            Terminal::Name("\\endgroup"),
        ] {
            probe(terminal);
        }
        for c in ('!'..='~').chain(UNICODE) {
            probe(Terminal::Char { c, marks: "" });
        }
        for id in (0..commands().len()).filter_map(CmdId::from_index) {
            probe(Terminal::Command(id));
        }
        let local = self.defs.as_deref().map_or(&[][..], Vec::as_slice);
        let bindings = || self.grammar.macros.iter().chain(local);
        for binding in bindings() {
            match &binding.key {
                Key::Name(name) => probe(Terminal::Name(name)),
                &Key::Char(c) => probe(Terminal::Char { c, marks: "" }),
            }
        }
        // A name that nothing has, which a definition may bind.
        let mut fresh = String::from("\\zz");
        while bindings().any(|b| matches!(&b.key, Key::Name(n) if **n == *fresh)) {
            fresh.push('z');
        }
        probe(Terminal::Name(&fresh));
        // What the parameter texts of the calls in progress ask for.
        for splice in self.splices() {
            let table = if splice.definition.host {
                &self.grammar.macros[..]
            } else {
                local
            };
            let meaning = table.get(usize::from(splice.definition.index));
            let Some(Meaning::Macro(definition)) = meaning.map(|b| &b.meaning) else {
                continue;
            };
            let delimiters = definition.delimiters.iter().flatten();
            for token in definition.prefix.iter().chain(delimiters) {
                if let Some(terminal) = token.terminal() {
                    probe(terminal);
                }
            }
        }
        Allowed {
            classes,
            mode: self.mode(),
        }
    }

    /// The class a terminal would have here, permitted or not.
    fn class(&self, terminal: Terminal<'_>) -> Option<TokenClass> {
        if let Some(class) = self.structural(terminal) {
            return Some(class);
        }
        if matches!(
            terminal,
            Terminal::Comment { .. } | Terminal::LoneBackslash | Terminal::Invalid
        ) {
            return None;
        }
        let c = match terminal {
            Terminal::Char { c, marks: "" } => Some(c),
            _ => None,
        };
        if c == Some('*') && matches!(self.stack.last(), Some(Frame::Call(c)) if c.star_pending) {
            return Some(TokenClass::Symbol);
        }
        // `[` opens an option that a command or `\\` still takes.
        if c == Some('[') && self.opens_option() {
            return Some(TokenClass::OpenOption);
        }
        match self.role() {
            Role::Slot(TokenClass::Digit) if c == Some(']') => Some(TokenClass::CloseOption),
            Role::Slot(class) => Some(class),
            Role::Literal(mut literal) => {
                if matches!(push_literal(&mut literal, terminal), Ok(Step::Release)) {
                    return Some(self.listed(terminal));
                }
                Some(match (literal, c) {
                    (Literal::Size(_) | Literal::Preamble { .. }, Some(']')) => {
                        TokenClass::CloseOption
                    }
                    (Literal::Preamble { .. }, Some('[')) => TokenClass::OpenOption,
                    _ => literal_class(literal),
                })
            }
            Role::List => Some(self.listed(terminal)),
        }
    }

    /// The class of a terminal that means the same wherever it stands.
    fn structural(&self, terminal: Terminal<'_>) -> Option<TokenClass> {
        Some(match terminal {
            Terminal::BeginGroup | Terminal::Name("\\begingroup") => TokenClass::OpenBrace,
            Terminal::EndGroup | Terminal::Name("\\endgroup") => TokenClass::CloseBrace,
            Terminal::Sup => TokenClass::Sup,
            Terminal::Sub => TokenClass::Sub,
            Terminal::Amp => TokenClass::Ampersand,
            Terminal::Space => TokenClass::Space,
            Terminal::Command(id) => {
                let command = id.command();
                match command.name {
                    "\\bgroup" => TokenClass::OpenBrace,
                    "\\egroup" => TokenClass::CloseBrace,
                    "\\\\" | "\\cr" | "\\newline" => TokenClass::RowSeparator,
                    "\\hline" | "\\hdashline" => TokenClass::Hline,
                    "\\tag" => TokenClass::Tag,
                    "\\begin" => TokenClass::Begin,
                    "\\end" => TokenClass::End,
                    "\\right" => TokenClass::Right,
                    "\\middle" => TokenClass::Middle,
                    "\\limits" | "\\nolimits" => TokenClass::Limits,
                    "\\(" => TokenClass::MathOpen,
                    "\\)" => TokenClass::MathClose,
                    _ if command.infix => TokenClass::Infix,
                    _ => {
                        command.facts_for(self.grammar.strictness).declaration?;
                        TokenClass::Declaration
                    }
                }
            }
            _ => return None,
        })
    }

    /// The class of a content terminal in a list.
    fn listed(&self, terminal: Terminal<'_>) -> TokenClass {
        let math = self.mode() == Mode::Math;
        match terminal {
            Terminal::Char { c: '\'', .. } if math => TokenClass::Prime,
            Terminal::Char { c: '$', .. } if math => TokenClass::MathClose,
            Terminal::Char { c: '$', .. } => TokenClass::MathOpen,
            Terminal::Char { c: ']', .. }
                if matches!(self.stack.last(), Some(Frame::Expr(e))
                    if matches!(e.end, End::Bracket(_))) =>
            {
                TokenClass::CloseOption
            }
            Terminal::Char { c, .. } if math && script::unicode(c).is_some() => {
                TokenClass::UnicodeScript
            }
            Terminal::Command(id) => {
                let command = id.command();
                if math && command.name == "\\rq" {
                    TokenClass::Prime
                } else if args::count(command) == 0 && defs::kind(command.name).is_none() {
                    TokenClass::Symbol
                } else {
                    TokenClass::Function
                }
            }
            Terminal::Name(_) => TokenClass::Function,
            _ => TokenClass::Symbol,
        }
    }

    /// Whether a `[` here would be the start of an option.
    fn opens_option(&self) -> bool {
        if self.flags.has(StateFlags::AFTER_CR) {
            return true;
        }
        match self.stack.last() {
            Some(&Frame::Call(call)) => {
                args::slot(call, self.mode()).is_some_and(|(_, optional)| optional)
            }
            Some(Frame::Def(def)) => def.stage == DefStage::Count,
            _ => false,
        }
    }

    pub(super) fn role(&self) -> Role {
        match self.splices().last().map(|splice| splice.phase) {
            Some(Phase::Prefix) => return Role::Slot(TokenClass::Verbatim),
            Some(Phase::Start) => return Role::Slot(TokenClass::BareArgument),
            _ => {}
        }
        match self.stack.last() {
            Some(Frame::Script(_)) => Role::Slot(TokenClass::Operand),
            Some(&Frame::Literal(literal)) => Role::Literal(literal),
            Some(&Frame::Call(call)) => self.argument_role(call),
            Some(Frame::Def(def)) => Role::Slot(match def.stage {
                DefStage::Command | DefStage::Name | DefStage::NewName | DefStage::BracedName => {
                    TokenClass::DefName
                }
                DefStage::Digit | DefStage::DigitEnd => TokenClass::Digit,
                _ => TokenClass::Verbatim,
            }),
            _ => Role::List,
        }
    }

    /// What the next argument of a call takes, past the optional ones.
    fn argument_role(&self, mut call: Call) -> Role {
        while let Some((slot, optional)) = args::slot(call, self.mode()) {
            if optional {
                call.next_arg = call.next_arg.saturating_add(1);
                call.skipped = true;
                continue;
            }
            return Role::Slot(match slot {
                Slot::Scanned(_) | Slot::Style => TokenClass::BareArgument,
                Slot::Operand => TokenClass::Operand,
                Slot::Delimiter => TokenClass::Delimiter,
                Slot::Color => TokenClass::ColorChar,
                Slot::Size(_) => TokenClass::SizeChar,
                Slot::Number => TokenClass::Digit,
                Slot::Url | Slot::Raw | Slot::HtmlData | Slot::IncludeOptions => {
                    TokenClass::Verbatim
                }
            });
        }
        Role::List
    }
}

pub(super) fn literal_class(literal: Literal) -> TokenClass {
    match literal {
        Literal::Color(_) => TokenClass::ColorChar,
        Literal::Size(_) => TokenClass::SizeChar,
        Literal::Number(_) => TokenClass::Digit,
        Literal::Begin(_) | Literal::End(_) => TokenClass::EnvNameChar,
        Literal::Verbatim(_)
        | Literal::HtmlData(_)
        | Literal::Include(_)
        | Literal::Preamble { .. } => TokenClass::Verbatim,
    }
}
