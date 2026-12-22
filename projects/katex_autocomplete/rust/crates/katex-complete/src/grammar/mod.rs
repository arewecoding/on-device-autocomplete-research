//! The grammar state: what may follow the tokens read so far.
//!
//! The types are in place and the behaviour is not: until tasks T5 and T8 of
//! `docs/rust-grammar-design.md` land, the state rejects every terminal and
//! reports that it cannot be completed.

// The skeleton declares the frames that later tasks build and read.
#[allow(dead_code)]
mod types;

use std::sync::Arc;

use types::{Action, Reject};
pub use types::{
    Allowed, ClassSet, CloserPiece, Closers, Diagnostic, ErrorKind, Grammar, GrammarState, Macro,
    MacroError, Mode, OpenConstruct, TokenClass,
};

use crate::MathMode;
use crate::token::Terminal;

impl Grammar {
    /// Compiles the grammar for one math mode and a set of host macros.
    ///
    /// # Errors
    ///
    /// Stub until T5/T8 (host macros: T7): never fails, and the macros are
    /// stored without being checked.
    pub fn new(mode: MathMode, macros: &[Macro]) -> Result<Arc<Self>, MacroError> {
        Ok(Arc::new(Self {
            mode,
            macros: macros.to_vec(),
        }))
    }

    /// The state before any input.
    #[must_use]
    pub fn start(self: &Arc<Self>) -> GrammarState {
        GrammarState::new(Arc::clone(self))
    }
}

/// Decides what `terminal` would do, without changing the state.
///
/// Stub until T5/T8: rejects everything.
#[allow(clippy::unnecessary_wraps)] // T5 returns `Ok`.
fn check(_state: &GrammarState, _terminal: Terminal<'_>) -> Result<Action, Reject> {
    Err(ErrorKind::UnknownCommand)
}

/// Performs an action that [`check`] returned for this state.
///
/// Stub until T5/T8: there are no actions yet.
fn apply(_state: &mut GrammarState, _action: Action) {}

impl GrammarState {
    /// Reads one terminal. A rejected terminal leaves the state unchanged.
    ///
    /// Stub until T5/T8: rejects everything.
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
    ///
    /// Stub until T5/T8: always `false`.
    #[must_use]
    pub fn permits(&self, terminal: Terminal<'_>) -> bool {
        check(self, terminal).is_ok()
    }
}

// Stubs do not read the state yet.
#[allow(clippy::unused_self)]
impl GrammarState {
    /// The classes of token that may follow, for the engine.
    ///
    /// Stub until T5/T8 (T9): none.
    #[must_use]
    pub fn allowed_next(&self) -> Allowed {
        Allowed {
            classes: ClassSet::default(),
            mode: self.mode(),
        }
    }

    /// Text that completes the input.
    ///
    /// Stub until T5/T8: empty and marked incomplete.
    #[must_use]
    pub fn closers(&self) -> Closers {
        Closers::default()
    }

    /// Whether the input is complete as it is.
    ///
    /// Stub until T5/T8: always `false`.
    #[must_use]
    pub fn is_complete(&self) -> bool {
        false
    }

    /// Whether `%` is a literal character in the next token; pass it to
    /// [`next_token`](crate::next_token).
    ///
    /// Stub until T5/T8: always `false`.
    #[must_use]
    pub fn lex_mode(&self) -> bool {
        false
    }

    /// The mode the next token is read in.
    ///
    /// Stub until T5/T8: always [`Mode::Math`].
    #[must_use]
    pub fn mode(&self) -> Mode {
        Mode::Math
    }

    /// The unfinished constructs, innermost first.
    ///
    /// Stub until T5/T8: none.
    pub fn open_constructs(&self) -> impl Iterator<Item = OpenConstruct> {
        std::iter::empty()
    }
}

#[cfg(test)]
mod tests {
    use super::{ClassSet, Grammar, Mode, TokenClass};
    use crate::{MathMode, Terminal};

    #[test]
    fn the_stub_accepts_nothing() {
        let grammar = Grammar::new(MathMode::Inline, &[]).unwrap_or_else(|e| panic!("{e:?}"));
        let start = grammar.start();
        let mut state = start.clone();
        assert!(!state.permits(Terminal::Space));
        assert!(state.feed(Terminal::Space).is_err());
        assert_eq!(state, start);
        assert!(!state.is_complete());
        assert!(!state.closers().complete);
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
