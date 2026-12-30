//! Arguments that are not parsed as math: colors, sizes, `\char` numbers,
//! URLs, environment names, preambles and `\verb` (design section 4).
//!
//! Each literal is a small `Copy` automaton. It reads terminals, says whether
//! what it read is complete, and writes the text that completes it.
//!
//! `examples/literals.rs` compiles this directory into itself to check it
//! against `KaTeX`, so these modules use only public items of the crate.

// The core machine (task T5) is the first user inside the library.
#![allow(dead_code)]

pub(crate) mod color;
pub(crate) mod envname;
pub(crate) mod number;
pub(crate) mod preamble;
pub(crate) mod size;
pub(crate) mod tmspace;
pub(crate) mod verbatim;

use std::fmt::Debug;
use std::hash::Hash;

use crate::Terminal;
use crate::grammar::ErrorKind;

/// What a literal did with a terminal that it did not reject.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    /// The terminal is part of the literal, which goes on.
    Taken,
    /// The terminal ends the literal and is part of it.
    Done,
    /// The literal ended before the terminal, which the caller reads again.
    Release,
}

/// A literal argument. The state is the value itself.
pub(crate) trait Automaton: Copy + Eq + Hash + Debug {
    /// Reads one terminal. A rejected terminal leaves the state unchanged.
    ///
    /// # Errors
    ///
    /// Why the terminal can neither extend nor follow the literal.
    fn push(&mut self, terminal: Terminal<'_>) -> Result<Step, ErrorKind>;

    /// Whether the literal is complete if nothing more is added to it.
    fn accepting(&self) -> bool;

    /// Appends the shortest text that makes the literal complete, with the
    /// braces or brackets around it.
    fn closing(&self, out: &mut String);
}

/// The letterlike blackboard capitals, in order.
pub(super) const BLACKBOARD: [char; 7] = [
    '\u{2102}', '\u{210D}', '\u{2115}', '\u{2119}', '\u{211A}', '\u{211D}', '\u{2124}',
];

/// The letterlike blackboard capitals, such as `ℂ` and `ℝ`.
pub(super) fn is_blackboard(c: char) -> bool {
    BLACKBOARD.contains(&c)
}

/// Characters drawn from the AMS font, which has no bold or italic. `text`
/// says that they are read in text mode.
pub(super) fn is_ams_character(text: bool, c: char) -> bool {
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
        | '\u{2713}' => !text,
        _ => false,
    }
}

/// The character of a terminal that is one unmarked character.
fn plain_char(terminal: Terminal<'_>) -> Option<char> {
    match terminal {
        Terminal::Char { c, marks: "" } => Some(c),
        _ => None,
    }
}

/// Whether a comment can be passed over: the lexer drops it before `KaTeX`'s
/// parser sees anything. An open comment is closed by the caller.
fn is_comment(terminal: Terminal<'_>) -> bool {
    matches!(terminal, Terminal::Comment { .. })
}

#[cfg(test)]
mod tests {
    use super::{Automaton, Step};
    use crate::grammar::ErrorKind;
    use crate::next_token;

    /// Feeds the source to the automaton until it ends or releases a token.
    pub(super) fn run<A: Automaton>(mut state: A, source: &str) -> Result<(A, Step), ErrorKind> {
        let mut at = 0;
        let mut step = Step::Taken;
        while let Some(token) = next_token(source, at, false) {
            step = state.push(token.terminal())?;
            if step == Step::Release {
                break;
            }
            at = token.span.end as usize;
        }
        Ok((state, step))
    }

    /// The state after a source that the automaton takes.
    pub(super) fn state<A: Automaton>(start: A, source: &str) -> A {
        match run(start, source) {
            Ok((state, step)) => {
                assert_ne!(step, Step::Release, "{source:?} is not all literal");
                state
            }
            Err(error) => panic!("{source:?} rejected: {error:?}"),
        }
    }

    pub(super) fn closing<A: Automaton>(start: A, source: &str) -> String {
        let mut out = String::new();
        state(start, source).closing(&mut out);
        out
    }

    pub(super) fn rejects<A: Automaton>(start: A, source: &str) -> bool {
        run(start, source).is_err()
    }

    /// Whether the source is a whole literal.
    pub(super) fn complete<A: Automaton>(start: A, source: &str) -> bool {
        matches!(run(start, source), Ok((state, step)) if step != Step::Release && state.accepting())
    }
}
