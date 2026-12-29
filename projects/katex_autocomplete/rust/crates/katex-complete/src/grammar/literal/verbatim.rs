//! Arguments that are collected as text: URLs, raw strings, the options of
//! `\includegraphics` and the body of `\verb`.

use super::size::{Anchored, Scan, Units};
use super::{Automaton, Step, is_comment, plain_char};
use crate::Terminal;
use crate::grammar::ErrorKind;
use katex_catalog::{Source, character_macro};

/// Whether a terminal can be part of a URL or raw string. `KaTeX` expands
/// macros while it collects the string, so macros and names it does not know,
/// which may be macros of the host, are refused.
fn collectable(terminal: Terminal<'_>) -> bool {
    match terminal {
        Terminal::Command(id) => {
            let command = id.command();
            command.source != Source::Macro && command.macro_body.is_none()
        }
        Terminal::Name(_)
        | Terminal::Verb { .. }
        | Terminal::OpenVerb { .. }
        | Terminal::LoneBackslash
        | Terminal::Invalid => false,
        _ => true,
    }
}

/// A `url` or `raw` argument: braces that balance, or one token. The argument
/// of `\htmlData` has a rule of its own: see [`HtmlData`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) enum Verbatim {
    /// Nothing but spaces read.
    #[default]
    Start,
    /// Inside this many braces.
    Braced(u16),
    /// Complete.
    Done,
}

impl Verbatim {
    /// Whether the braces that hold the string are open.
    pub(crate) fn in_braces(self) -> bool {
        matches!(self, Self::Braced(_))
    }
}

impl Automaton for Verbatim {
    fn push(&mut self, terminal: Terminal<'_>) -> Result<Step, ErrorKind> {
        if *self == Self::Done {
            return Ok(Step::Release);
        }
        if is_comment(terminal) {
            return Ok(Step::Taken);
        }
        let refused = ErrorKind::NotAllowedAsArgument;
        let (next, step) = match (*self, terminal) {
            (Self::Start, Terminal::Space) => (Self::Start, Step::Taken),
            (Self::Start, Terminal::BeginGroup) => (Self::Braced(1), Step::Taken),
            (Self::Start, Terminal::EndGroup) => return Err(ErrorKind::MissingArgument),
            (Self::Braced(depth), Terminal::BeginGroup) => {
                let depth = depth.checked_add(1).ok_or(ErrorKind::TooDeep)?;
                (Self::Braced(depth), Step::Taken)
            }
            (Self::Braced(0 | 1), Terminal::EndGroup) => (Self::Done, Step::Done),
            (Self::Braced(depth), Terminal::EndGroup) => (Self::Braced(depth - 1), Step::Taken),
            _ if !collectable(terminal) => return Err(refused),
            (Self::Start, _) => (Self::Done, Step::Done),
            (state, _) => (state, Step::Taken),
        };
        *self = next;
        Ok(step)
    }

    fn accepting(&self) -> bool {
        *self == Self::Done
    }

    fn closing(&self, out: &mut String) {
        match *self {
            Self::Start => out.push_str("{}"),
            Self::Braced(depth) => (0..depth).for_each(|_| out.push('}')),
            Self::Done => {}
        }
    }
}

/// The first argument of `\htmlData`: a raw string in which `KaTeX` wants an
/// `=` in every comma separated part, braces or not. The three characters
/// `{,}` are a comma that separates nothing. Character macros are refused,
/// since what they expand to is what gets split.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) enum HtmlData {
    /// Nothing but spaces read.
    #[default]
    Start,
    /// Inside this many braces. `equals` says whether the part being read has
    /// an `=`.
    Braced {
        depth: u16,
        equals: bool,
        escape: Escape,
    },
    /// Complete.
    Done,
}

/// How much of a `{,}` has been read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) enum Escape {
    #[default]
    None,
    /// `{`, or a command that ends in it.
    Brace,
    /// `{,`: a `}` makes the comma a plain one, anything else leaves it a
    /// separator.
    Comma,
}

impl HtmlData {
    /// Whether the braces that hold the string are open.
    pub(crate) fn in_braces(self) -> bool {
        matches!(self, Self::Braced { .. })
    }
}

/// Reads what a terminal adds to the string of `\htmlData`, and says whether
/// the last part now has an `=`. `None` if it ends a part that has none, or
/// cannot be collected.
fn key_values(terminal: Terminal<'_>, equals: bool) -> Option<bool> {
    let step = |equals: bool, c: char| match c {
        '=' => Some(true),
        ',' => equals.then_some(false),
        _ => Some(equals),
    };
    if !collectable(terminal) {
        return None;
    }
    match terminal {
        Terminal::Char { c, .. } => {
            let is_macro = character_macro(c.encode_utf8(&mut [0; 4])).is_some();
            if is_macro { None } else { step(equals, c) }
        }
        Terminal::Command(id) => id.command().name.chars().try_fold(equals, step),
        _ => Some(equals),
    }
}

impl Automaton for HtmlData {
    fn push(&mut self, terminal: Terminal<'_>) -> Result<Step, ErrorKind> {
        if *self == Self::Done {
            return Ok(Step::Release);
        }
        if is_comment(terminal) {
            return Ok(Step::Taken);
        }
        let refused = ErrorKind::NotAllowedAsArgument;
        let (next, step) = match (*self, terminal) {
            (Self::Start, Terminal::Space) => (Self::Start, Step::Taken),
            (Self::Start, Terminal::BeginGroup) => {
                let (depth, equals, escape) = (1, false, Escape::None);
                let braced = Self::Braced {
                    depth,
                    equals,
                    escape,
                };
                (braced, Step::Taken)
            }
            (Self::Start, Terminal::EndGroup) => return Err(ErrorKind::MissingArgument),
            (
                Self::Braced {
                    mut depth,
                    mut equals,
                    mut escape,
                },
                _,
            ) => {
                // A `{,` that no `}` follows: the comma ends a part.
                if escape == Escape::Comma && terminal != Terminal::EndGroup {
                    if !equals {
                        return Err(refused);
                    }
                    equals = false;
                }
                match terminal {
                    Terminal::BeginGroup => {
                        depth = depth.checked_add(1).ok_or(ErrorKind::TooDeep)?;
                        escape = Escape::Brace;
                    }
                    // The last brace ends the string and is no part of it.
                    Terminal::EndGroup if depth <= 1 => {
                        if !equals {
                            return Err(refused);
                        }
                        *self = Self::Done;
                        return Ok(Step::Done);
                    }
                    Terminal::EndGroup => {
                        depth -= 1;
                        escape = Escape::None;
                    }
                    // Only a `}` inside the string can follow in it.
                    Terminal::Char { c: ',', marks: "" }
                        if escape == Escape::Brace && depth > 1 =>
                    {
                        escape = Escape::Comma;
                    }
                    _ => {
                        equals = key_values(terminal, equals).ok_or(refused)?;
                        escape = match terminal {
                            Terminal::Command(id) if id.command().name.ends_with('{') => {
                                Escape::Brace
                            }
                            _ => Escape::None,
                        };
                    }
                }
                let braced = Self::Braced {
                    depth,
                    equals,
                    escape,
                };
                (braced, Step::Taken)
            }
            // One token is the whole string.
            _ => {
                if key_values(terminal, false) != Some(true) {
                    return Err(refused);
                }
                (Self::Done, Step::Done)
            }
        };
        *self = next;
        Ok(step)
    }

    fn accepting(&self) -> bool {
        *self == Self::Done
    }

    fn closing(&self, out: &mut String) {
        match *self {
            Self::Start => out.push_str("{=}"),
            Self::Braced {
                mut depth,
                equals,
                escape,
            } => {
                // The first `}` completes the `{,}`.
                if escape == Escape::Comma {
                    out.push('}');
                    depth -= 1;
                }
                if !equals {
                    out.push('=');
                }
                (0..depth).for_each(|_| out.push('}'));
            }
            Self::Done => {}
        }
    }
}

/// The keys of `\includegraphics`. All but the first take a size.
const KEYS: [&str; 4] = ["alt", "width", "height", "totalheight"];

/// The value of a size key: a bare number, or a number and unit anywhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct SizeValue {
    /// `None` once the value cannot be a bare number.
    number: Option<Anchored>,
    scan: Scan,
}

impl SizeValue {
    fn accepting(self) -> bool {
        self.scan == Scan::Matched || self.number.is_some_and(Anchored::is_number)
    }

    fn step(self, c: char) -> Option<Self> {
        Some(Self {
            number: self.number.and_then(|number| number.step(c, Units::Any)),
            scan: self.scan.step(c, Units::Any)?,
        })
    }

    fn close(self, out: &mut String) {
        if self.accepting() {
            return;
        }
        // With nothing that needs a unit, a bare number is the shortest.
        if matches!(
            self.number,
            Some(Anchored::Start | Anchored::Sign | Anchored::Dot)
        ) {
            out.push('1');
        } else {
            self.scan.close(Units::Any, out);
        }
    }
}

/// One `key=value` entry of the options.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Entry {
    /// Before any `=`. `keys` has a bit for each of [`KEYS`] that the `len`
    /// characters read can still spell; it is zero for text that is no key,
    /// which `KaTeX` ignores as long as no `=` follows.
    Key {
        keys: u8,
        len: u8,
        spaced: bool,
    },
    Alt,
    Size(SizeValue),
}

impl Entry {
    const NEW: Self = Self::Key {
        keys: 0b1111,
        len: 0,
        spaced: false,
    };
    const JUNK: Self = Self::Key {
        keys: 0,
        len: 1,
        spaced: false,
    };

    fn accepting(self) -> bool {
        match self {
            Self::Key { .. } | Self::Alt => true,
            Self::Size(value) => value.accepting(),
        }
    }

    /// Reads one character of the string; `=` only after a key.
    fn step(self, c: char) -> Option<Self> {
        match self {
            Self::Key { keys, len, spaced } => Self::key(keys, len, spaced, c),
            // With a second `=` the entry is ignored, whatever it holds.
            Self::Alt => Some(self),
            // A brace would stop a bare number from being one.
            Self::Size(_) if matches!(c, '=' | '{' | '}') => None,
            Self::Size(value) => value.step(c).map(Self::Size),
        }
    }

    fn key(keys: u8, len: u8, spaced: bool, c: char) -> Option<Self> {
        let at = usize::from(len);
        let matching = |test: &dyn Fn(&str) -> bool| {
            KEYS.iter()
                .enumerate()
                .filter(|(i, key)| keys & (1 << i) != 0 && test(key))
                .fold(0u8, |mask, (i, _)| mask | (1 << i))
        };
        Some(match c {
            '=' => {
                let key = matching(&|key| key.len() == at);
                match key {
                    0 => return None,
                    1 => Self::Alt,
                    _ => Self::Size(SizeValue {
                        number: Some(Anchored::Start),
                        scan: Scan::Idle,
                    }),
                }
            }
            // `KaTeX` trims the key.
            ' ' => Self::Key {
                keys,
                len,
                spaced: len > 0,
            },
            _ => {
                let keys = if spaced {
                    0
                } else {
                    matching(&|key| {
                        u8::try_from(c).is_ok_and(|b| key.as_bytes().get(at) == Some(&b))
                    })
                };
                if keys == 0 {
                    Self::JUNK
                } else {
                    Self::Key {
                        keys,
                        len: len.saturating_add(1),
                        spaced: false,
                    }
                }
            }
        })
    }
}

/// The optional `[...]` of `\includegraphics`: comma separated `key=value`
/// entries in a raw string.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct IncludeOptions(Options);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
enum Options {
    #[default]
    Start,
    Open {
        depth: u16,
        entry: Entry,
    },
    Done,
}

impl IncludeOptions {
    /// Whether the `[` that holds the options is open.
    pub(crate) fn in_brackets(self) -> bool {
        matches!(self.0, Options::Open { .. })
    }
}

impl Automaton for IncludeOptions {
    fn push(&mut self, terminal: Terminal<'_>) -> Result<Step, ErrorKind> {
        if self.0 == Options::Done {
            return Ok(Step::Release);
        }
        if is_comment(terminal) {
            return Ok(Step::Taken);
        }
        let refused = ErrorKind::NotAllowedAsArgument;
        let c = plain_char(terminal);
        let (depth, entry) = match self.0 {
            Options::Start if terminal == Terminal::Space => return Ok(Step::Taken),
            Options::Start if c == Some('[') => (0, Entry::NEW),
            Options::Start | Options::Done => return Ok(Step::Release),
            Options::Open { depth, entry } => {
                // `KaTeX` splits the raw string, so the marks of a character
                // follow it in the string: a marked `,` or `=` separates, but
                // a marked `]` is another token and closes nothing.
                if depth == 0 && c == Some(']') {
                    if !entry.accepting() {
                        return Err(refused);
                    }
                    self.0 = Options::Done;
                    return Ok(Step::Done);
                }
                let (depth, c, marked) = match terminal {
                    Terminal::BeginGroup => {
                        (depth.checked_add(1).ok_or(ErrorKind::TooDeep)?, '{', false)
                    }
                    Terminal::EndGroup => (depth.checked_sub(1).ok_or(refused)?, '}', false),
                    Terminal::Space => (depth, ' ', false),
                    Terminal::Char { c, marks }
                        if character_macro(c.encode_utf8(&mut [0; 4])).is_none() =>
                    {
                        (depth, c, !marks.is_empty())
                    }
                    _ => return Err(refused),
                };
                let mut entry = if depth == 0 && c == ',' {
                    if !entry.accepting() {
                        return Err(refused);
                    }
                    Entry::NEW
                } else {
                    entry.step(c).ok_or(refused)?
                };
                // No mark is part of a key or a number.
                if marked {
                    entry = entry.step('\u{300}').ok_or(refused)?;
                }
                (depth, entry)
            }
        };
        self.0 = Options::Open { depth, entry };
        Ok(Step::Taken)
    }

    fn accepting(&self) -> bool {
        matches!(self.0, Options::Start | Options::Done)
    }

    fn closing(&self, out: &mut String) {
        if let Options::Open { depth, entry } = self.0 {
            if let Entry::Size(value) = entry {
                value.close(out);
            }
            (0..depth).for_each(|_| out.push('}'));
            out.push(']');
        }
    }
}

/// The part of a `\verb` after its name. It reads characters, because the
/// lexer makes the whole construct one token.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) enum Verb {
    /// After `\verb`.
    #[default]
    Start,
    /// After `\verb*`.
    Star,
    /// In the body, which this delimiter ends.
    Body(char),
    /// Closed.
    Done,
}

impl Verb {
    /// Reads one character.
    ///
    /// # Errors
    ///
    /// The character cannot stand there: a line end in the body, a letter as
    /// the delimiter of an unstarred `\verb`, or a delimiter outside the Basic
    /// Multilingual Plane.
    pub(crate) fn push(&mut self, c: char) -> Result<Step, ErrorKind> {
        let delimiter = c.len_utf16() == 1;
        let (next, step) = match *self {
            Self::Start if c == '*' => (Self::Star, Step::Taken),
            Self::Start if delimiter && !c.is_ascii_alphabetic() => (Self::Body(c), Step::Taken),
            Self::Star if delimiter => (Self::Body(c), Step::Taken),
            Self::Body(end) if c == end => (Self::Done, Step::Done),
            Self::Body(_) if !matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}') => {
                (*self, Step::Taken)
            }
            Self::Done => return Ok(Step::Release),
            _ => return Err(ErrorKind::UnterminatedVerb),
        };
        *self = next;
        Ok(step)
    }

    pub(crate) fn accepting(self) -> bool {
        self == Self::Done
    }

    pub(crate) fn closing(self, out: &mut String) {
        match self {
            Self::Start | Self::Star => out.push_str("||"),
            Self::Body(end) => out.push(end),
            Self::Done => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{HtmlData, IncludeOptions, Verb, Verbatim};
    use crate::grammar::literal::Step;
    use crate::grammar::literal::tests::{closing, complete, rejects, run};

    #[test]
    fn urls_and_raw_strings() {
        for source in [
            "{}",
            "{a{b}c}",
            "a",
            " a",
            "^",
            "&",
            "#",
            "{\\{}",
            "{\\ }",
            "{$~中é}",
            "{\\alpha}",
            "\\alpha",
        ] {
            assert!(complete(Verbatim::Start, source), "{source}");
        }
        for source in ["}", "{\\foo", "{\\ne", "{\\char"] {
            assert!(rejects(Verbatim::Start, source), "{source}");
        }
        for (source, suffix) in [("", "{}"), ("{", "}"), ("{a{b{", "}}}"), ("a", "")] {
            assert_eq!(closing(Verbatim::Start, source), suffix, "{source}");
        }
    }

    #[test]
    fn html_data() {
        for source in [
            "{a=1}",
            "{=}",
            "{a=1,b=}",
            "{a={b}}",
            "{\\=}",
            "{a=\\alpha}",
            "{a=1{,}2}",
            "{a={,}b}",
            "{a{,}=}",
            "{{,}=1}",
            "{a={{,}}}",
            "{a={\\{,}}",
            "=",
            " {a=%c
}",
        ] {
            assert!(complete(HtmlData::Start, source), "{source}");
        }
        for source in [
            "{}", "{a}", "a", "{a=1,}", "{a,", "{,}", "{a{,}}", "{a{,b", "{a{ ,}=}", "{a=\\{,}",
            "{~", "{\\ne", "}",
        ] {
            assert!(rejects(HtmlData::Start, source), "{source}");
        }
        for (source, suffix) in [
            ("", "{=}"),
            ("{", "=}"),
            ("{a", "=}"),
            ("{a=1,", "=}"),
            ("{a{", "=}}"),
            ("{a=", "}"),
            ("{a{,", "}=}"),
            ("{a={,", "}}"),
            ("=", ""),
        ] {
            assert_eq!(closing(HtmlData::Start, source), suffix, "{source}");
        }
    }

    #[test]
    fn graphics_options() {
        let options = IncludeOptions::default();
        for source in [
            "[]",
            "[width]",
            "[a]",
            "[width=1em]",
            "[ width = 2 , height=3.5pt]",
            "[totalheight=.5,alt=a b]",
            "[width=x1emx]",
            "[alt={a,]}]",
            "[alt=a=b=]",
            "[width=1.2.em]",
            "[height=.5.em]",
        ] {
            assert!(complete(options, source), "{source}");
        }
        for source in [
            "[a=",
            "[=",
            "[wid=",
            "[width=]",
            "[width=1zz",
            "[width=1.2.zz",
            "[width=em]",
            "[width=\\alpha",
        ] {
            assert!(rejects(options, source), "{source}");
        }
        assert_eq!(run(options, "{a}").map(|r| r.1), Ok(Step::Release));
        for (source, suffix) in [
            ("", ""),
            ("[", "]"),
            ("[width=", "1]"),
            ("[width=-", "1]"),
            ("[width=1", "]"),
            ("[width=1e", "m]"),
            ("[width=a", "1em]"),
            ("[alt={", "}]"),
        ] {
            assert_eq!(closing(options, source), suffix, "{source}");
        }
    }

    #[test]
    fn verb() {
        let read = |text: &str| {
            let mut verb = Verb::Start;
            text.chars().try_for_each(|c| verb.push(c).map(|_| ()))?;
            let mut suffix = String::new();
            verb.closing(&mut suffix);
            Ok::<_, crate::grammar::ErrorKind>((verb.accepting(), suffix))
        };
        for (text, accepting, suffix) in [
            ("", false, "||"),
            ("*", false, "||"),
            ("|a", false, "|"),
            (" y", false, " "),
            ("*a", false, "a"),
            ("**a*", true, ""),
            ("{a{", true, ""),
            ("\na\n", true, ""),
        ] {
            assert_eq!(read(text), Ok((accepting, suffix.to_owned())), "{text:?}");
        }
        for text in ["a", "|a\n", "\u{1F600}"] {
            assert!(read(text).is_err(), "{text:?}");
        }
    }
}
