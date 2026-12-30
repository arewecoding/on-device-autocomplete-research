//! The three arguments of `\tmspace`, which splices two of them, unbraced,
//! into one size.
//!
//! It expands to `\TextOrMath{\kern#1#3}{\mskip#1#2}\relax`, so math reads
//! the size from the text of `#1` and `#2`, text from that of `#1` and `#3`,
//! and the remaining argument is dropped. Each argument is one character or
//! characters in braces; commands and nested braces are refused. A dropped
//! argument takes what a size is written with.

use super::size::{Anchored, Units};
use super::{Automaton, Step, is_comment, plain_char};
use crate::Terminal;
use crate::grammar::ErrorKind;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Tmspace {
    units: Units,
    /// The argument that ends the size: 1 in math, 2 in text.
    last: u8,
    /// The argument being read or awaited, from 0.
    arg: u8,
    /// Whether it opened with a brace.
    braced: bool,
    size: Anchored,
}

impl Tmspace {
    /// `units` are those of the size that this mode reads.
    pub(crate) fn new(text: bool, units: Units) -> Self {
        Self {
            units,
            last: if text { 2 } else { 1 },
            arg: 0,
            braced: false,
            size: Anchored::Start,
        }
    }

    /// The argument being read or awaited, from 0.
    pub(crate) fn argument(self) -> u8 {
        self.arg
    }

    /// How many arguments are not read to the end.
    pub(crate) fn arguments_left(self) -> u8 {
        3 - self.arg
    }

    /// Whether the argument being read has opened a brace.
    pub(crate) fn braced(self) -> bool {
        self.braced
    }

    /// Whether the argument is part of the size.
    fn sized(self, arg: u8) -> bool {
        arg == 0 || arg == self.last
    }

    fn character(&mut self, terminal: Terminal<'_>) -> Result<(), ErrorKind> {
        let c = match terminal {
            Terminal::Space => Some(' '),
            _ => plain_char(terminal),
        };
        let c = c.ok_or(ErrorKind::InvalidSize)?;
        if self.sized(self.arg) {
            self.size = self
                .size
                .step(c, self.units)
                .ok_or(ErrorKind::InvalidSize)?;
        } else if !(c.is_ascii_alphanumeric() || matches!(c, '.' | '+' | '-' | ' ')) {
            return Err(ErrorKind::InvalidSize);
        }
        Ok(())
    }

    fn end_argument(&mut self) -> Result<Step, ErrorKind> {
        // `\relax` or the end of the expansion follows the size.
        if self.arg == self.last && self.size != Anchored::Done {
            return Err(ErrorKind::InvalidSize);
        }
        self.arg += 1;
        self.braced = false;
        Ok(if self.arg == 3 {
            Step::Done
        } else {
            Step::Taken
        })
    }
}

impl Automaton for Tmspace {
    fn push(&mut self, terminal: Terminal<'_>) -> Result<Step, ErrorKind> {
        if self.arg == 3 {
            return Ok(Step::Release);
        }
        if is_comment(terminal) {
            return Ok(Step::Taken);
        }
        let mut next = *self;
        let step = match terminal {
            Terminal::BeginGroup if !next.braced => {
                next.braced = true;
                Step::Taken
            }
            Terminal::EndGroup if next.braced => next.end_argument()?,
            Terminal::EndGroup => return Err(ErrorKind::MissingArgument),
            // Spaces before an argument are skipped.
            Terminal::Space if !next.braced => Step::Taken,
            _ => {
                next.character(terminal)?;
                if next.braced {
                    Step::Taken
                } else {
                    next.end_argument()?
                }
            }
        };
        *self = next;
        Ok(step)
    }

    fn accepting(&self) -> bool {
        self.arg == 3
    }

    fn closing(&self, out: &mut String) {
        for arg in self.arg..3 {
            if arg != self.arg || !self.braced {
                out.push('{');
            }
            if arg == self.last {
                self.size.close(self.units, out);
            }
            out.push('}');
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grammar::literal::tests::{closing, complete, rejects};

    #[test]
    fn math_and_text_read_different_arguments() {
        let math = Tmspace::new(false, Units::MuOnly);
        let text = Tmspace::new(true, Units::NoMu);
        assert!(complete(math, "{+}{1mu}{.1667em}"));
        assert!(complete(math, "+{3mu}{}"));
        assert!(complete(math, "{+1}{mu}{}"));
        assert!(complete(text, "{+}{3mu}{.1667em}"));
        assert!(rejects(math, "{+}{1em"));
        assert!(rejects(text, "{+}{}{1mu"));
        for source in ["{+}{}", "{+}{1mu x", "{{+", "{+}{1m}"] {
            assert!(rejects(math, source), "{source}");
        }
    }

    #[test]
    fn closers_supply_the_size() {
        let math = Tmspace::new(false, Units::MuOnly);
        assert_eq!(closing(math, ""), "{}{0mu}{}");
        assert_eq!(closing(math, "{+"), "}{1mu}{}");
        assert_eq!(closing(math, "+{2"), "mu}{}");
        assert_eq!(closing(Tmspace::new(true, Units::NoMu), "{}{}"), "{0em}");
    }
}
