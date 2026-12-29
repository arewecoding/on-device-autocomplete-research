//! The color argument of `\color`, `\textcolor`, `\colorbox` and `\fcolorbox`.
//!
//! `KaTeX` takes `#` with 3, 4, 6 or 8 hex digits, 6 hex digits, or letters,
//! with no spaces. Unbraced, it takes one token, so one letter.

use super::{Automaton, Step, is_comment, plain_char};
use crate::Terminal;
use crate::grammar::ErrorKind;

/// The characters read between the braces.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct Text {
    hash: bool,
    /// Characters after any `#`, saturating; only letters can exceed 8.
    len: u8,
    digit: bool,
    /// A letter that is not a hex digit.
    letter: bool,
}

impl Text {
    fn accepting(self) -> bool {
        if self.hash {
            matches!(self.len, 3 | 4 | 6 | 8)
        } else if self.digit {
            self.len == 6
        } else {
            self.len > 0
        }
    }

    fn push(self, c: char) -> Option<Self> {
        if c == '#' {
            let first = !self.hash && self.len == 0;
            return first.then_some(Self { hash: true, ..self });
        }
        if !c.is_ascii_alphanumeric() {
            return None;
        }
        let next = Self {
            hash: self.hash,
            len: self.len.saturating_add(1),
            digit: self.digit || c.is_ascii_digit(),
            letter: self.letter || !c.is_ascii_hexdigit(),
        };
        let viable = if next.hash {
            !next.letter && next.len <= 8
        } else {
            !next.digit || (!next.letter && next.len <= 6)
        };
        viable.then_some(next)
    }

    fn close(self, out: &mut String) {
        if !self.hash && self.len == 0 {
            out.push_str("red");
        } else if !self.accepting() {
            // A partial hex code: pad it to the next legal length.
            let target = match (self.hash, self.len) {
                (true, 0..=2) => 3,
                (true, 5) | (false, _) => 6,
                (true, _) => 8,
            };
            for _ in self.len..target {
                out.push('0');
            }
        }
    }
}

/// A color argument.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) enum Color {
    /// Nothing but spaces read.
    #[default]
    Start,
    /// Inside the braces.
    Braced(Text),
    /// Complete.
    Done,
}

impl Automaton for Color {
    fn push(&mut self, terminal: Terminal<'_>) -> Result<Step, ErrorKind> {
        if *self == Self::Done {
            return Ok(Step::Release);
        }
        if is_comment(terminal) {
            return Ok(Step::Taken);
        }
        let (next, step) = match (*self, terminal) {
            (Self::Start, Terminal::Space) => (Self::Start, Step::Taken),
            (Self::Start, Terminal::BeginGroup) => (Self::Braced(Text::default()), Step::Taken),
            (Self::Start, _) if plain_char(terminal).is_some_and(|c| c.is_ascii_alphabetic()) => {
                (Self::Done, Step::Done)
            }
            (Self::Braced(text), Terminal::EndGroup) if text.accepting() => {
                (Self::Done, Step::Done)
            }
            (Self::Braced(text), _) => {
                let c = match terminal {
                    Terminal::Hash => Some('#'),
                    _ => plain_char(terminal),
                };
                let text = c
                    .and_then(|c| text.push(c))
                    .ok_or(ErrorKind::InvalidColor)?;
                (Self::Braced(text), Step::Taken)
            }
            _ => return Err(ErrorKind::InvalidColor),
        };
        *self = next;
        Ok(step)
    }

    fn accepting(&self) -> bool {
        *self == Self::Done
    }

    fn closing(&self, out: &mut String) {
        match *self {
            Self::Start => out.push_str("{red}"),
            Self::Braced(text) => {
                text.close(out);
                out.push('}');
            }
            Self::Done => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Color;
    use crate::grammar::literal::tests::{closing, complete, rejects};

    #[test]
    fn the_accepted_forms() {
        for source in [
            "{red}",
            "{Red}",
            "{abcdefg}",
            "{#f00}",
            "{#f00a}",
            "{#ff0000}",
            "{#ff000080}",
            "{123456}",
            "{abc123}",
            "r",
            " r",
            "{re%c\nd}",
        ] {
            assert!(complete(Color::Start, source), "{source}");
        }
        for source in [
            "{ red}",
            "{red }",
            "{{red}}",
            "{}",
            "{12345}",
            "{#abcde}",
            "{#ff00000000}",
            "{#g",
            "{1234567",
            "{12g",
            "{g1",
            "{é",
            "1",
            "#",
            "\\alpha",
        ] {
            assert!(rejects(Color::Start, source), "{source}");
        }
    }

    #[test]
    fn closers() {
        for (source, suffix) in [
            ("", "{red}"),
            ("{", "red}"),
            ("{re", "}"),
            ("{#", "000}"),
            ("{#f", "00}"),
            ("{#ff", "0}"),
            ("{#fff", "}"),
            ("{#fffff", "0}"),
            ("{#fffffff", "0}"),
            ("{1", "00000}"),
            ("{abc12", "0}"),
            ("{red}", ""),
        ] {
            assert_eq!(closing(Color::Start, source), suffix, "{source}");
        }
    }
}
