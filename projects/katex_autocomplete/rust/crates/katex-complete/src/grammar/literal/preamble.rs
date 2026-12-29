//! The column or count argument of an environment.

use super::{Automaton, Step, is_comment, plain_char};
use crate::Terminal;
use crate::grammar::ErrorKind;

/// The largest number `alignat` takes here. `KaTeX` builds that many columns,
/// and runs out of memory on a large enough number.
const MAX_ALIGNAT: u16 = 512;

/// Which environment the preamble belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Kind {
    /// `array` and `darray`: `l c r | :` and spaces.
    Array,
    /// `subarray`: at most one `l` or `c`.
    Subarray,
    /// The optional `[l|c|r]` of `matrix*`.
    Matrix,
    /// `alignat` and `alignedat`: digits, a number of at least 1.
    Alignat,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Phase {
    Start,
    /// Inside the braces, or the brackets of `matrix*`.
    Open,
    /// `matrix*` after its letter.
    Letter,
    Done,
}

/// A preamble.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Preamble {
    kind: Kind,
    phase: Phase,
    /// The entries of `array`, saturating, or the number of `alignat`.
    count: u16,
}

impl Preamble {
    pub(crate) fn new(kind: Kind) -> Self {
        Self {
            kind,
            phase: Phase::Start,
            count: 0,
        }
    }

    /// The most cells a row can have; zero for no limit.
    pub(crate) fn columns(self) -> u16 {
        match self.kind {
            Kind::Array => self.count,
            Kind::Alignat => self.count.saturating_mul(2),
            Kind::Subarray => 1,
            Kind::Matrix => 0,
        }
    }

    /// Whether the argument is the column count of `alignat` and `alignedat`.
    pub(crate) fn is_count(self) -> bool {
        self.kind == Kind::Alignat
    }

    /// Whether the number of `alignat` is still zero, which `KaTeX` refuses.
    fn lacks_count(self) -> bool {
        self.is_count() && self.count == 0
    }

    /// The count after one more character between the braces.
    fn entry(self, c: char) -> Option<u16> {
        let one = self.count.saturating_add(1);
        match self.kind {
            Kind::Array => matches!(c, 'l' | 'c' | 'r' | '|' | ':').then_some(one),
            Kind::Subarray => (matches!(c, 'l' | 'c') && self.count == 0).then_some(one),
            Kind::Alignat => {
                let digit = u16::try_from(c.to_digit(10)?).ok()?;
                let number = self.count.saturating_mul(10).saturating_add(digit);
                (number <= MAX_ALIGNAT).then_some(number)
            }
            Kind::Matrix => None,
        }
    }

    fn start(self, terminal: Terminal<'_>) -> Result<(Self, Step), ErrorKind> {
        let c = plain_char(terminal);
        let open = Self {
            phase: Phase::Open,
            ..self
        };
        if terminal == Terminal::Space {
            return Ok((self, Step::Taken));
        }
        if self.kind == Kind::Matrix {
            return Ok(if c == Some('[') {
                (open, Step::Taken)
            } else {
                (self, Step::Release)
            });
        }
        if terminal == Terminal::BeginGroup {
            return Ok((open, Step::Taken));
        }
        // A bare token.
        let count = c
            .and_then(|c| self.entry(c))
            .ok_or(ErrorKind::InvalidCharacter)?;
        let done = Self {
            phase: Phase::Done,
            count,
            ..self
        };
        if done.lacks_count() {
            return Err(ErrorKind::InvalidCharacter);
        }
        Ok((done, Step::Done))
    }
}

impl Preamble {
    /// Whether the `[` of a `matrix*` may still follow.
    pub(crate) fn awaits_option(self) -> bool {
        self.kind == Kind::Matrix && self.phase == Phase::Start
    }
}

impl Automaton for Preamble {
    fn push(&mut self, terminal: Terminal<'_>) -> Result<Step, ErrorKind> {
        if self.phase == Phase::Done {
            return Ok(Step::Release);
        }
        if is_comment(terminal) {
            return Ok(Step::Taken);
        }
        let matrix = self.kind == Kind::Matrix;
        let c = plain_char(terminal);
        let close = if matrix {
            c == Some(']')
        } else {
            terminal == Terminal::EndGroup
        };
        let (next, step) = match self.phase {
            Phase::Start => self.start(terminal)?,
            Phase::Open | Phase::Letter if terminal == Terminal::Space => (*self, Step::Taken),
            Phase::Open if matrix && matches!(c, Some('l' | 'c' | 'r')) => {
                let next = Self {
                    phase: Phase::Letter,
                    ..*self
                };
                (next, Step::Taken)
            }
            Phase::Open if !matrix && !close => {
                let count = c
                    .and_then(|c| self.entry(c))
                    .ok_or(ErrorKind::InvalidCharacter)?;
                (Self { count, ..*self }, Step::Taken)
            }
            Phase::Open | Phase::Letter
                if close && (self.phase == Phase::Letter) == matrix && !self.lacks_count() =>
            {
                let done = Self {
                    phase: Phase::Done,
                    ..*self
                };
                (done, Step::Done)
            }
            _ => return Err(ErrorKind::InvalidCharacter),
        };
        *self = next;
        Ok(step)
    }

    fn accepting(&self) -> bool {
        match self.phase {
            Phase::Start => self.kind == Kind::Matrix,
            Phase::Done => true,
            Phase::Open | Phase::Letter => false,
        }
    }

    fn closing(&self, out: &mut String) {
        let matrix = self.kind == Kind::Matrix;
        out.push_str(match self.phase {
            Phase::Start if self.is_count() => "{1}",
            Phase::Start if !matrix => "{}",
            Phase::Open if matrix => "c]",
            Phase::Open if self.lacks_count() => "1}",
            Phase::Open => "}",
            Phase::Letter => "]",
            Phase::Start | Phase::Done => "",
        });
    }
}

#[cfg(test)]
mod tests {
    use super::{Kind, Preamble};
    use crate::grammar::literal::Step;
    use crate::grammar::literal::tests::{closing, complete, rejects, run, state};

    #[test]
    fn rows_of_the_table() {
        let array = Preamble::new(Kind::Array);
        for source in ["{}", "{c c|:}", "{lcr}", "c", "|", " {l}"] {
            assert!(complete(array, source), "{source}");
        }
        for source in ["{x", "{{", "{\\vert", "x", "}"] {
            assert!(rejects(array, source), "{source}");
        }
        assert_eq!(state(array, "{c|c}").columns(), 3);
        assert_eq!(state(array, "{}").columns(), 0);

        let subarray = Preamble::new(Kind::Subarray);
        for source in ["{}", "{ l }", "{c}", "c"] {
            assert!(complete(subarray, source), "{source}");
        }
        for source in ["{r", "{cc", "{lc", "{|", "r"] {
            assert!(rejects(subarray, source), "{source}");
        }

        let matrix = Preamble::new(Kind::Matrix);
        for source in ["", "[r]", " [ l ]"] {
            assert!(complete(matrix, source), "{source}");
        }
        for source in ["[]", "[|", "[cc", "[x"] {
            assert!(rejects(matrix, source), "{source}");
        }
        for source in ["{r}", "a"] {
            assert_eq!(run(matrix, source).map(|r| r.1), Ok(Step::Release));
        }

        let alignat = Preamble::new(Kind::Alignat);
        for source in ["{2}", "{ 1 2 }", "{01}", "2"] {
            assert!(complete(alignat, source), "{source}");
        }
        for source in ["{x", "x", "{-", "{{", "{1.", "{}", "{0}", "{00}", "0"] {
            assert!(rejects(alignat, source), "{source}");
        }
        assert_eq!(state(alignat, "{ 1 2 }").columns(), 24);
        assert_eq!(state(alignat, "2").columns(), 4);
    }

    #[test]
    fn closers() {
        for (kind, source, suffix) in [
            (Kind::Array, "", "{}"),
            (Kind::Array, "{c", "}"),
            (Kind::Subarray, "{", "}"),
            (Kind::Alignat, "", "{1}"),
            (Kind::Alignat, "{", "1}"),
            (Kind::Alignat, "{0", "1}"),
            (Kind::Alignat, "{2", "}"),
            (Kind::Matrix, "", ""),
            (Kind::Matrix, "[", "c]"),
            (Kind::Matrix, "[r", "]"),
        ] {
            assert_eq!(closing(Preamble::new(kind), source), suffix, "{source}");
        }
    }
}
