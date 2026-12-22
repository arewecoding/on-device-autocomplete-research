//! The grammar state: what may follow the tokens read so far.
//!
//! `check` decides what a terminal does and `apply` writes it, so a refused
//! terminal leaves no trace and `permits` needs no copy of the state.
//! Environments, math shifts in text and tags (task T6), definitions and user
//! macros (T7), closers (T8) and `allowed_next` (T9) of
//! `docs/rust-grammar-design.md` are still missing; what needs them is refused.

mod apply;
mod args;
mod check;
mod drive;
mod expr;
mod infix;
mod leftright;
mod literal;
mod script;
mod state;
// Some frames are declared here for later tasks to build.
#[allow(dead_code)]
mod types;

use std::sync::Arc;

use apply::apply;
use check::check;
pub use drive::{Rejection, feed_source};
pub use types::{
    Allowed, ClassSet, CloserPiece, Closers, Diagnostic, ErrorKind, Grammar, GrammarState, Macro,
    MacroError, Mode, OpenConstruct, Strictness, TokenClass,
};
use types::{End, Frame, Literal};

use crate::MathMode;
use crate::token::Terminal;

impl Grammar {
    /// Compiles the grammar for one math mode, one of `KaTeX`'s `strict`
    /// settings ([`Strictness::default`] is `KaTeX`'s own) and a set of host
    /// macros.
    ///
    /// # Errors
    ///
    /// Stub until T7: never fails, and the macros are stored without being
    /// used, so their names are refused.
    pub fn new(
        mode: MathMode,
        strictness: Strictness,
        macros: &[Macro],
    ) -> Result<Arc<Self>, MacroError> {
        Ok(Arc::new(Self {
            mode,
            strictness,
            macros: macros.to_vec(),
        }))
    }

    /// The state before any input.
    #[must_use]
    pub fn start(self: &Arc<Self>) -> GrammarState {
        GrammarState::new(Arc::clone(self))
    }
}

impl GrammarState {
    /// Reads one terminal. A rejected terminal leaves the state unchanged.
    ///
    /// # Errors
    ///
    /// Why the terminal cannot follow.
    pub fn feed(&mut self, terminal: Terminal<'_>) -> Result<(), ErrorKind> {
        let action = check(self, terminal)?;
        apply(self, action);
        Ok(())
    }

    /// Whether [`feed`](Self::feed) would accept `terminal`.
    #[must_use]
    pub fn permits(&self, terminal: Terminal<'_>) -> bool {
        check(self, terminal).is_ok()
    }

    /// Whether the input is complete as it is.
    #[must_use]
    pub fn is_complete(&self) -> bool {
        check::is_complete(self)
    }

    /// Whether `%` is a literal character in the next token; pass it to
    /// [`next_token`](crate::next_token).
    #[must_use]
    pub fn lex_mode(&self) -> bool {
        // Only a URL, outside every scanned argument.
        let url = match self.stack.as_slice() {
            [.., Frame::Call(call), Frame::Literal(Literal::Verbatim(_))]
            | [.., Frame::Call(call)] => {
                matches!(
                    args::slot(*call, self.mode()),
                    Some((args::Slot::Url, false))
                )
            }
            _ => false,
        };
        url && self
            .stack
            .iter()
            .rev()
            .find_map(|frame| match frame {
                Frame::Expr(e) => Some(!e.ctx.has(types::Ctx::SCANNED)),
                _ => None,
            })
            .unwrap_or(false)
    }

    /// The mode the next token is read in.
    #[must_use]
    pub fn mode(&self) -> Mode {
        let mode = self
            .stack
            .iter()
            .rev()
            .find_map(|frame| match frame {
                Frame::Expr(e) => Some(e.mode),
                _ => None,
            })
            .unwrap_or_default();
        match self.stack.last() {
            Some(&Frame::Call(call)) => match args::slot(call, mode) {
                Some((args::Slot::Scanned(inner), _)) => inner,
                _ => mode,
            },
            _ => mode,
        }
    }

    /// The unfinished constructs, innermost first. An argument counts as part
    /// of its command.
    pub fn open_constructs(&self) -> impl Iterator<Item = OpenConstruct> {
        self.stack.iter().rev().filter_map(|frame| {
            let (command, argument) = match *frame {
                Frame::Call(call) => (
                    args::callee(call).map(|id| id.command().name),
                    Some(call.next_arg),
                ),
                Frame::Script(types::ScriptKind::Sup) => (Some("^"), None),
                Frame::Script(types::ScriptKind::Sub) => (Some("_"), None),
                Frame::Expr(e) => match e.end {
                    End::Group { .. } => (None, None),
                    End::SemiSimple => (Some("\\begingroup"), None),
                    End::LeftRight { .. } => (Some("\\left"), None),
                    _ => return None,
                },
                Frame::Literal(_) | Frame::Def(_) => return None,
            };
            Some(OpenConstruct {
                command: command.map(str::to_owned),
                argument,
                row: None,
                column: None,
            })
        })
    }
}

// Stubs do not read the state yet.
#[allow(clippy::unused_self)]
impl GrammarState {
    /// The classes of token that may follow, for the engine.
    ///
    /// Stub until T9: none.
    #[must_use]
    pub fn allowed_next(&self) -> Allowed {
        Allowed {
            classes: ClassSet::default(),
            mode: self.mode(),
        }
    }

    /// Text that completes the input.
    ///
    /// Stub until T8: empty and marked incomplete.
    #[must_use]
    pub fn closers(&self) -> Closers {
        Closers::default()
    }
}

#[cfg(test)]
mod tests {
    use super::{ClassSet, Grammar, Mode, Strictness, TokenClass};
    use crate::{MathMode, Terminal};

    #[test]
    fn a_refused_terminal_changes_nothing() {
        let grammar = Grammar::new(MathMode::Inline, Strictness::Default, &[])
            .unwrap_or_else(|e| panic!("{e:?}"));
        let start = grammar.start();
        let mut state = start.clone();
        assert!(!state.permits(Terminal::EndGroup));
        assert!(state.feed(Terminal::EndGroup).is_err());
        assert_eq!(state, start);
        assert!(state.is_complete());
        assert_eq!(state.mode(), Mode::Math);
    }

    #[test]
    fn class_sets() {
        let mut set = ClassSet::default();
        assert!(set.is_empty());
        set.insert(TokenClass::OpenBrace);
        set.insert(TokenClass::EndOfInput);
        assert!(set.contains(TokenClass::OpenBrace));
        assert!(set.contains(TokenClass::EndOfInput));
        assert!(!set.contains(TokenClass::Sup));
    }
}
