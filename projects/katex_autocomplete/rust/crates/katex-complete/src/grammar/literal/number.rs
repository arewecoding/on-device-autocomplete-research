//! The number of `\char`: decimal, `'` octal, `"` hex, or a backtick and one
//! token. It has no braced form. `\@char`, which `\char` expands to, takes
//! decimal digits in braces instead; `KaTeX` also renders other forms of it,
//! such as `{65.}`, which are refused.

use katex_catalog::{FontContext, first_char_code_glyph, lacks_char_code_glyph};

use super::{Automaton, BLACKBOARD, Step, is_ams_character, is_blackboard, is_comment, plain_char};
use crate::Terminal;
use crate::grammar::{ErrorKind, Strictness};

/// `\@char` refuses every code point above this one.
const LIMIT: u32 = 0x10_FFFF;

/// The code points that `KaTeX` cannot render under either setting, found by
/// rendering every one: a lone high surrogate of the mathematical alphabets
/// and italic dotless i.
fn renders(code: u32) -> bool {
    !matches!(code, 0xD835 | 0x1_D6A4)
}

/// How far a `\char` number has been read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Stage {
    /// Nothing read.
    Start,
    /// After `'` or `"`.
    Prefix(u8),
    /// After a backtick.
    Backtick,
    /// At least one digit.
    Digits {
        /// 8, 10 or 16.
        base: u8,
        /// Not above [`LIMIT`].
        value: u32,
    },
    /// The token after a backtick, or the `}` of `\@char`, has been read.
    Done,
    /// Before the `{` of `\@char`.
    Open,
    /// Inside the braces of `\@char`, with the value of the digits so far.
    Braced(Option<u32>),
}

/// Where a `\char` stands, as far as it decides which code points can be drawn:
/// under strict `"error"` the fonts lack many of them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[allow(clippy::struct_excessive_bools)] // Four facts that do not exclude each other.
pub(crate) struct CharFont {
    pub(crate) strictness: Strictness,
    /// The font that glyphs are looked up in.
    pub(crate) context: FontContext,
    pub(crate) text: bool,
    /// Nothing past ASCII has a font here.
    pub(crate) ascii_only: bool,
    /// Bold or italic, where there is no AMS font.
    pub(crate) heavy: bool,
    /// Text in a named family, whose blackboard letters come from elsewhere.
    pub(crate) named_family: bool,
}

/// The number of one `\char`.
///
/// The automaton takes a brace after a backtick. In a scanned argument, such as
/// that of `\text`, `KaTeX` counts that brace as a group, so the caller has to
/// refuse it there.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct CharNumber {
    stage: Stage,
    font: CharFont,
}

impl CharNumber {
    /// Before the number of a `\char` read there.
    pub(crate) fn new(font: CharFont) -> Self {
        Self {
            stage: Stage::Start,
            font,
        }
    }

    /// Before the braced number of a `\@char` read there.
    pub(crate) fn braced(font: CharFont) -> Self {
        Self {
            stage: Stage::Open,
            font,
        }
    }

    /// The base of the digits.
    pub(crate) fn base(self) -> u32 {
        match self.stage {
            Stage::Prefix(base) | Stage::Digits { base, .. } => u32::from(base),
            Stage::Start | Stage::Backtick | Stage::Done | Stage::Open | Stage::Braced(_) => 10,
        }
    }

    /// Whether a backtick has been read, and the token after it has not.
    pub(crate) fn after_backtick_mark(self) -> bool {
        self.stage == Stage::Backtick
    }

    /// Whether `code` can be drawn under `strictness`.
    fn draws(self, strictness: Strictness, code: u32) -> bool {
        let font = self.font;
        // A surrogate is as much outside ASCII as what stands in for it.
        let c = char::from_u32(code).unwrap_or(char::REPLACEMENT_CHARACTER);
        let replaced = font.text && font.named_family && is_blackboard(c);
        renders(code)
            && (!font.ascii_only || c.is_ascii())
            && (replaced || !font.heavy || !is_ams_character(font.text, c))
            && (replaced
                || strictness == Strictness::Default
                || !lacks_char_code_glyph(code, font.text, font.context))
    }

    /// The first code point from `from` up to `to` that can be drawn.
    fn first_drawn(self, strictness: Strictness, from: u32, to: u32) -> Option<u32> {
        let to = if self.font.ascii_only {
            to.min(0x7F)
        } else {
            to
        };
        let mut code = from;
        while code <= to {
            if strictness == Strictness::Error {
                // Skips the long gaps at once.
                let found = first_char_code_glyph(code, to, self.font.text, self.font.context);
                // A named family draws these from other glyphs.
                let replaced = BLACKBOARD
                    .iter()
                    .map(|&c| u32::from(c))
                    .find(|&c| self.font.text && self.font.named_family && c >= code && c <= to);
                code = found.into_iter().chain(replaced).min()?;
            }
            if self.draws(strictness, code) {
                return Some(code);
            }
            code += 1;
        }
        None
    }

    /// The first code point that can be drawn and that the digits `value`
    /// spell or begin, with the number of digits still to be typed.
    fn reaches(self, strictness: Strictness, base: u8, value: u32) -> Option<(u32, u32)> {
        let base = u32::from(base);
        let (mut from, mut span, mut digits) = (value, 1_u32, 0);
        while from <= LIMIT {
            let to = from.saturating_add(span - 1).min(LIMIT);
            if let Some(code) = self.first_drawn(strictness, from, to) {
                return Some((code, digits));
            }
            // With leading zeros alone, the range starts at zero each time.
            if to == LIMIT {
                break;
            }
            from = from.saturating_mul(base);
            span = span.saturating_mul(base);
            digits += 1;
        }
        None
    }

    /// The stage after one more digit, or `None` if neither that number nor a
    /// longer one can be drawn.
    fn digit(self, base: u8, value: u32, c: char) -> Option<Stage> {
        let digit = c.to_digit(u32::from(base))?;
        let value = value.checked_mul(u32::from(base))?.checked_add(digit)?;
        let viable = value <= LIMIT && self.reaches(self.font.strictness, base, value).is_some();
        viable.then_some(Stage::Digits { base, value })
    }

    /// Whether the token after a backtick names a code point that can be
    /// drawn: `KaTeX` takes the first UTF-16 unit of the token, or the one
    /// after the backslash.
    fn after_backtick(self, terminal: Terminal<'_>) -> bool {
        let second = |name: &str| name.chars().nth(1);
        let c = match terminal {
            Terminal::Char { c, .. } => Some(c),
            Terminal::Command(id) => second(id.command().name),
            Terminal::Name(name) => second(name),
            Terminal::BeginGroup => Some('{'),
            Terminal::EndGroup => Some('}'),
            Terminal::Sup => Some('^'),
            Terminal::Sub => Some('_'),
            Terminal::Amp => Some('&'),
            Terminal::Hash => Some('#'),
            Terminal::Space | Terminal::ControlSpace => Some(' '),
            Terminal::Verb { .. } | Terminal::OpenVerb { .. } => Some('v'),
            Terminal::LoneBackslash | Terminal::Invalid | Terminal::Comment { .. } => None,
            // The `literals` example compiles this file from outside the crate,
            // where `Terminal` is non-exhaustive.
            #[allow(unreachable_patterns, clippy::match_same_arms)]
            _ => None,
        };
        c.is_some_and(|c| {
            let mut units = [0; 2];
            let unit = c.encode_utf16(&mut units).first().copied();
            unit.is_some_and(|unit| self.draws(self.font.strictness, u32::from(unit)))
        })
    }

    /// The fewest digits after which the number can end, none of them one of
    /// `banned`, the tokens that would end a macro's argument instead. There
    /// the body of the macro goes on with the digits `tail`, and with `open`
    /// nothing after them ends the number. `None` if no digits will do.
    pub(crate) fn completion(self, banned: &[char], tail: &[u32], open: bool) -> Option<String> {
        let (base, value) = match self.stage {
            Stage::Start => (10, 0),
            Stage::Prefix(base) => (base, 0),
            Stage::Digits { base, value } => (base, value),
            // No delimiter of a macro is looked for inside braces.
            Stage::Backtick | Stage::Done | Stage::Open | Stage::Braced(_) => {
                return Some(String::new());
            }
        };
        let search = Search {
            number: self,
            base: u32::from(base),
            banned,
            tail,
            open,
        };
        // Before the first digit the number cannot end.
        let least = u32::from(!matches!(self.stage, Stage::Digits { .. }));
        // As `rest_of_digits`: what both settings draw comes first.
        for strictness in [Strictness::Error, self.font.strictness] {
            // `LIMIT` has seven octal digits.
            for more in least..=7 {
                let mut digits = String::new();
                if search.extend(strictness, value, more, &mut digits) {
                    return Some(digits);
                }
            }
        }
        None
    }

    /// The digits that make `value` a number that can be drawn under both
    /// settings, if there are any; else under this one.
    fn rest_of_digits(self, base: u8, value: u32, out: &mut String) {
        // `A` is in every font.
        if value == 0 {
            out.push_str(match base {
                8 => "101",
                16 => "41",
                _ => "65",
            });
            return;
        }
        let found = self
            .reaches(Strictness::Error, base, value)
            .or_else(|| self.reaches(self.font.strictness, base, value));
        let Some((code, digits)) = found else {
            return;
        };
        let base = u32::from(base);
        let mut place = base.pow(digits);
        let rest = code - value * place;
        while place > 1 {
            place /= base;
            if let Some(digit) = char::from_digit(rest / place % base, base) {
                out.push(digit.to_ascii_uppercase());
            }
        }
    }
}

/// What [`CharNumber::completion`] looks for.
struct Search<'a> {
    number: CharNumber,
    base: u32,
    banned: &'a [char],
    tail: &'a [u32],
    open: bool,
}

impl Search<'_> {
    /// Whether the number can end after `value`.
    fn ends(&self, strictness: Strictness, value: u32) -> bool {
        if self.number.draws(strictness, value) {
            return true;
        }
        let spelled = self.tail.iter().try_fold(value, |value, &digit| {
            let next = value.checked_mul(self.base)?.checked_add(digit)?;
            (next <= LIMIT).then_some(next)
        });
        spelled.is_some_and(|value| {
            if self.open {
                // `base` is 8, 10 or 16.
                let base = u8::try_from(self.base).unwrap_or(10);
                self.number.reaches(strictness, base, value).is_some()
            } else {
                self.number.draws(strictness, value)
            }
        })
    }

    /// Writes `more` digits after `value` to `out`.
    fn extend(&self, strictness: Strictness, value: u32, more: u32, out: &mut String) -> bool {
        if more == 0 {
            return self.ends(strictness, value);
        }
        // `base` is 8, 10 or 16.
        let base = u8::try_from(self.base).unwrap_or(10);
        if self.number.reaches(strictness, base, value).is_none() {
            return false;
        }
        for digit in 0..self.base {
            let Some(lower) = char::from_digit(digit, self.base) else {
                continue;
            };
            // A delimiter is one token, so the other case of a letter is free.
            let spelled = [lower.to_ascii_uppercase(), lower]
                .into_iter()
                .find(|c| !self.banned.contains(c));
            let Some(c) = spelled else {
                continue;
            };
            let Some(next) = value
                .checked_mul(self.base)
                .and_then(|v| v.checked_add(digit))
                .filter(|&v| v <= LIMIT)
            else {
                break;
            };
            out.push(c);
            if self.extend(strictness, next, more - 1, out) {
                return true;
            }
            out.pop();
        }
        false
    }
}

impl Automaton for CharNumber {
    fn push(&mut self, terminal: Terminal<'_>) -> Result<Step, ErrorKind> {
        if self.stage == Stage::Done {
            return Ok(Step::Release);
        }
        if is_comment(terminal) {
            return Ok(Step::Taken);
        }
        let c = plain_char(terminal);
        let next = match self.stage {
            Stage::Start => match c {
                Some('\'') => Some(Stage::Prefix(8)),
                Some('"') => Some(Stage::Prefix(16)),
                Some('`') => Some(Stage::Backtick),
                _ => c.and_then(|c| self.digit(10, 0, c)),
            },
            Stage::Prefix(base) => c.and_then(|c| self.digit(base, 0, c)),
            Stage::Backtick => {
                if self.after_backtick(terminal) {
                    self.stage = Stage::Done;
                    return Ok(Step::Done);
                }
                None
            }
            Stage::Digits { base, value } => match c.filter(|c| c.is_digit(u32::from(base))) {
                Some(c) => self.digit(base, value, c),
                None if self.accepting() => return Ok(Step::Release),
                None => None,
            },
            Stage::Open => (terminal == Terminal::BeginGroup).then_some(Stage::Braced(None)),
            Stage::Braced(value) => {
                // Math ignores spaces; in text they are no part of a number.
                if terminal == Terminal::Space && !self.font.text {
                    return Ok(Step::Taken);
                }
                if terminal == Terminal::EndGroup {
                    if value.is_some_and(|v| self.draws(self.font.strictness, v)) {
                        self.stage = Stage::Done;
                        return Ok(Step::Done);
                    }
                    None
                } else {
                    match c.and_then(|c| self.digit(10, value.unwrap_or(0), c)) {
                        Some(Stage::Digits { value, .. }) => Some(Stage::Braced(Some(value))),
                        _ => None,
                    }
                }
            }
            Stage::Done => None,
        };
        self.stage = next.ok_or(ErrorKind::InvalidNumber)?;
        Ok(Step::Taken)
    }

    fn accepting(&self) -> bool {
        match self.stage {
            Stage::Digits { value, .. } => self.draws(self.font.strictness, value),
            Stage::Done => true,
            Stage::Start | Stage::Prefix(_) | Stage::Backtick | Stage::Open | Stage::Braced(_) => {
                false
            }
        }
    }

    fn closing(&self, out: &mut String) {
        match self.stage {
            Stage::Start => out.push_str("65"),
            Stage::Prefix(base) => self.rest_of_digits(base, 0, out),
            Stage::Backtick => out.push('a'),
            Stage::Digits { base, value } if !self.accepting() => {
                self.rest_of_digits(base, value, out);
            }
            Stage::Open => out.push_str("{65}"),
            Stage::Braced(value) => {
                match value {
                    None => out.push_str("65"),
                    Some(v) if !self.draws(self.font.strictness, v) => {
                        self.rest_of_digits(10, v, out);
                    }
                    Some(_) => {}
                }
                out.push('}');
            }
            Stage::Digits { .. } | Stage::Done => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use katex_catalog::FontContext;

    use super::{CharFont, CharNumber};
    use crate::grammar::Strictness;
    use crate::grammar::literal::Step;
    use crate::grammar::literal::tests::{closing, complete, rejects, run};

    fn number(strictness: Strictness, context: FontContext, text: bool) -> CharNumber {
        CharNumber::new(CharFont {
            strictness,
            context,
            text,
            heavy: matches!(context, FontContext::Bold | FontContext::Italic),
            ..CharFont::default()
        })
    }

    fn lax() -> CharNumber {
        number(Strictness::Default, FontContext::Regular, false)
    }

    fn strict() -> CharNumber {
        number(Strictness::Error, FontContext::Regular, false)
    }

    #[test]
    fn bases_and_backtick() {
        for source in [
            "65", "'101", "\"41", "\"e9", "`a", "`{", "`}", "`\\a", "` ", "`\\ ", "`&", "0",
            "\"10FFFF", "1114111", "\"D800", "\"D8350", "`%c\na",
        ] {
            assert!(complete(lax(), source), "{source}");
        }
        for source in [
            "{",
            "a",
            "'8",
            "\"g",
            "\" 41",
            "' 1",
            "\"110000",
            "1114112",
            "\"D835 ",
            "\"1D6A4",
            "`\u{1D400}",
            "\"123456",
        ] {
            assert!(rejects(lax(), source), "{source}");
        }
        for source in ["65x", "'18", "\"4G", "1 ", "`ab", "1$"] {
            let step = run(lax(), source).map(|r| r.1);
            assert_eq!(step, Ok(Step::Release), "{source}");
        }
    }

    #[test]
    fn strict_error_wants_a_glyph() {
        for source in ["65", "065", "\"41", "`a", "32"] {
            assert!(complete(strict(), source), "{source}");
        }
        for source in ["0", "12", "\"0", "'0", "\"10FFFF"] {
            assert!(!complete(strict(), source), "{source}");
        }
        assert!(rejects(strict(), "`\u{1F600}"));
        let italic = number(Strictness::Error, FontContext::Italic, true);
        assert!(rejects(italic, "`<"));
        assert!(!complete(italic, "60"));
        let bold = number(Strictness::Error, FontContext::Bold, true);
        assert!(complete(bold, "60"));
    }

    #[test]
    fn completions_without_a_delimiter_digit() {
        for (start, source, banned, tail, open, digits) in [
            (strict(), "", '6', &[][..], false, Some("32")),
            (strict(), "\"D", '0', &[], false, Some("7")),
            (strict(), "65", '0', &[], false, Some("")),
            // 231 has no glyph in math, and 230 would end the argument.
            (strict(), "23", '0', &[], false, None),
            (strict(), "23", '0', &[0], false, Some("")),
            (strict(), "23", '0', &[], true, Some("")),
            (strict(), "\"E0", '2', &[], false, None),
        ] {
            let (number, _) = run(start, source).unwrap();
            let found = number.completion(&[banned], tail, open);
            assert_eq!(found.as_deref(), digits, "{source} {banned} {tail:?}");
        }
    }

    #[test]
    fn braced() {
        let math = CharNumber::braced(CharFont::default());
        for source in ["{65}", "{065}", "{6 5}", "{1114111}"] {
            assert!(complete(math, source), "{source}");
        }
        for source in ["65", "{}", "{x}", "{65.}", "{-1}", "{1114112}", "{{"] {
            assert!(rejects(math, source), "{source}");
        }
        for (source, suffix) in [("", "{65}"), ("{", "65}"), ("{9", "}")] {
            assert_eq!(closing(math, source), suffix, "{source}");
        }
        let text = CharNumber::braced(CharFont {
            text: true,
            ..CharFont::default()
        });
        assert!(rejects(text, "{ 65}"));
    }

    #[test]
    fn closers() {
        for (source, suffix) in [
            ("", "65"),
            ("'", "101"),
            ("\"", "41"),
            ("`", "a"),
            ("12", ""),
        ] {
            assert_eq!(closing(lax(), source), suffix, "{source}");
        }
        for (start, source) in [
            (strict(), ""),
            (strict(), "0"),
            (strict(), "1"),
            (strict(), "12"),
            (lax(), "\"D835"),
            (number(Strictness::Error, FontContext::Italic, true), "\"2"),
            (number(Strictness::Error, FontContext::Bold, false), "4"),
        ] {
            let closed = format!("{source}{}", closing(start, source));
            assert!(complete(start, &closed), "{source} gives {closed}");
        }
    }
}
