//! The number of `\char`: decimal, `'` octal, `"` hex, or a backtick and one
//! token. It has no braced form.

use super::{Automaton, Step, is_comment, plain_char};
use crate::Terminal;
use crate::grammar::ErrorKind;

/// `\@char` refuses this code point and all above it.
const LIMIT: u32 = 0x10_FFFF;

/// Code points below [`LIMIT`] that `KaTeX` cannot render, found by rendering
/// every one: a lone high surrogate of the mathematical alphabets and italic
/// dotless i.
fn renders(code: u32) -> bool {
    !matches!(code, 0xD835 | 0x1_D6A4)
}

/// How far a `\char` number has been read.
///
/// The automaton takes a brace after a backtick. In a scanned argument, such as
/// that of `\text`, `KaTeX` counts that brace as a group, so the caller has to
/// refuse it there.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) enum CharNumber {
    /// Nothing read.
    #[default]
    Start,
    /// After `'` or `"`.
    Prefix(u8),
    /// After a backtick.
    Backtick,
    /// At least one digit.
    Digits {
        /// 8, 10 or 16.
        base: u8,
        /// Below [`LIMIT`].
        value: u32,
    },
    /// The token after a backtick has been read.
    Done,
}

impl CharNumber {
    /// The state after one more digit, or `None` if that number is too big or
    /// is one that cannot render and cannot grow.
    fn digit(base: u8, value: u32, c: char) -> Option<Self> {
        let digit = c.to_digit(u32::from(base))?;
        let value = value.checked_mul(u32::from(base))?.checked_add(digit)?;
        let viable = value < LIMIT && (renders(value) || value * u32::from(base) < LIMIT);
        viable.then_some(Self::Digits { base, value })
    }

    fn after_backtick(terminal: Terminal<'_>) -> bool {
        match terminal {
            // `KaTeX` takes the first UTF-16 unit, which for the mathematical
            // alphabets is the surrogate that does not render.
            Terminal::Char { c, .. } => !('\u{1D400}'..='\u{1D7FF}').contains(&c),
            Terminal::LoneBackslash | Terminal::Invalid | Terminal::Comment { .. } => false,
            _ => true,
        }
    }
}

impl Automaton for CharNumber {
    fn push(&mut self, terminal: Terminal<'_>) -> Result<Step, ErrorKind> {
        if *self == Self::Done {
            return Ok(Step::Release);
        }
        if is_comment(terminal) {
            return Ok(Step::Taken);
        }
        let c = plain_char(terminal);
        let next = match *self {
            Self::Start => match c {
                Some('\'') => Some(Self::Prefix(8)),
                Some('"') => Some(Self::Prefix(16)),
                Some('`') => Some(Self::Backtick),
                _ => c.and_then(|c| Self::digit(10, 0, c)),
            },
            Self::Prefix(base) => c.and_then(|c| Self::digit(base, 0, c)),
            Self::Backtick => {
                if Self::after_backtick(terminal) {
                    *self = Self::Done;
                    return Ok(Step::Done);
                }
                None
            }
            Self::Digits { base, value } => match c.filter(|c| c.is_digit(u32::from(base))) {
                Some(c) => Self::digit(base, value, c),
                None if renders(value) => return Ok(Step::Release),
                None => None,
            },
            Self::Done => None,
        };
        *self = next.ok_or(ErrorKind::InvalidNumber)?;
        Ok(Step::Taken)
    }

    fn accepting(&self) -> bool {
        match *self {
            Self::Digits { value, .. } => renders(value),
            Self::Done => true,
            Self::Start | Self::Prefix(_) | Self::Backtick => false,
        }
    }

    fn closing(&self, out: &mut String) {
        match *self {
            Self::Start | Self::Prefix(_) => out.push('0'),
            Self::Backtick => out.push('a'),
            Self::Digits { value, .. } if !renders(value) => out.push('0'),
            Self::Digits { .. } | Self::Done => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::CharNumber;
    use crate::grammar::literal::Step;
    use crate::grammar::literal::tests::{closing, complete, rejects, run};

    #[test]
    fn bases_and_backtick() {
        for source in [
            "65", "'101", "\"41", "\"e9", "`a", "`{", "`}", "`\\a", "` ", "`\\ ", "`&", "0",
            "\"10FFFE", "\"D800", "\"D8350", "`%c\na",
        ] {
            assert!(complete(CharNumber::Start, source), "{source}");
        }
        for source in [
            "{",
            "a",
            "'8",
            "\"g",
            "\" 41",
            "' 1",
            "\"10FFFF",
            "\"D835 ",
            "\"1D6A4",
            "1114111",
            "`\u{1D400}",
            "\"123456",
        ] {
            assert!(rejects(CharNumber::Start, source), "{source}");
        }
        for source in ["65x", "'18", "\"4G", "1 ", "`ab", "1$"] {
            let step = run(CharNumber::Start, source).map(|r| r.1);
            assert_eq!(step, Ok(Step::Release), "{source}");
        }
    }

    #[test]
    fn closers() {
        for (source, suffix) in [
            ("", "0"),
            ("'", "0"),
            ("\"", "0"),
            ("`", "a"),
            ("12", ""),
            ("\"D835", "0"),
        ] {
            assert_eq!(closing(CharNumber::Start, source), suffix, "{source}");
        }
    }
}
