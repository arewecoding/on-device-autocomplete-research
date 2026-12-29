//! Size arguments such as `1em`, in their unbraced, braced and bracketed forms.
//!
//! `KaTeX` reads an unbraced size token by token while the text matches
//! `^[-+]? *(?:$|\d+|\d+\.\d*|\.\d*) *[a-z]{0,2} *$`. A braced or bracketed
//! size is the first match of a number and two letters anywhere in the text,
//! which may contain braces.

use super::{Automaton, Step, is_comment, plain_char};
use crate::Terminal;
use crate::grammar::ErrorKind;
use katex_catalog::{SizeUnits, character_macro};

/// `KaTeX`'s units, in the order closers prefer them.
const UNITS: [[u8; 2]; 15] = [
    *b"em", *b"ex", *b"pt", *b"mm", *b"cm", *b"in", *b"bp", *b"pc", *b"dd", *b"cc", *b"nd", *b"nc",
    *b"sp", *b"px", *b"mu",
];

/// Which units a command takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Units {
    /// All of them.
    Any,
    /// `mu` alone, as `\mkern` and `\mskip` under strict.
    MuOnly,
    /// All but `mu`, as `\kern`, `\hskip` and `\hspace` under strict.
    NoMu,
}

/// The catalog says which units each size argument takes, by strictness and
/// mode: `facts_for(..).units_of_size(..)`.
impl From<SizeUnits> for Units {
    fn from(units: SizeUnits) -> Self {
        match units {
            SizeUnits::Any => Self::Any,
            SizeUnits::MuOnly => Self::MuOnly,
            SizeUnits::NoMu => Self::NoMu,
        }
    }
}

impl Units {
    fn allows(self, unit: [u8; 2]) -> bool {
        let mu = unit == *b"mu";
        UNITS.contains(&unit)
            && match self {
                Self::Any => true,
                Self::MuOnly => mu,
                Self::NoMu => !mu,
            }
    }

    /// The second letter of the preferred unit that starts with `first`.
    fn partner(self, first: u8) -> Option<u8> {
        UNITS
            .iter()
            .find(|unit| unit[0] == first && self.allows(**unit))
            .map(|unit| unit[1])
    }

    /// The preferred unit.
    fn any_unit(self) -> &'static str {
        if self == Self::MuOnly { "mu" } else { "em" }
    }

    fn write_partner(self, first: u8, out: &mut String) {
        if let Some(second) = self.partner(first) {
            out.push(char::from(second));
        }
    }
}

/// The unit letter that `c` is, if some allowed unit starts with it.
fn unit_start(c: char, units: Units) -> Option<u8> {
    u8::try_from(c)
        .ok()
        .filter(|&letter| units.partner(letter).is_some())
}

/// The unit letter `c`, if it completes a unit after `first`.
fn completes_unit(first: u8, c: char, units: Units) -> bool {
    u8::try_from(c).is_ok_and(|second| units.allows([first, second]))
}

/// A state of the anchored, unbraced form.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Anchored {
    Start,
    Sign,
    /// A `.` with no digit before it.
    Dot,
    Int,
    Fraction,
    NumberSpace,
    Unit(u8),
    Done,
}

impl Anchored {
    /// `None` if `c` does not extend the size to one that can be completed.
    pub(super) fn step(self, c: char, units: Units) -> Option<Self> {
        let digit = c.is_ascii_digit();
        Some(match (self, c) {
            // `KaTeX` drops spaces before a size.
            (Self::Start, ' ') => Self::Start,
            (Self::Start, '-' | '+') => Self::Sign,
            (Self::Start | Self::Sign, '.') => Self::Dot,
            (Self::Start | Self::Sign | Self::Int, _) if digit => Self::Int,
            (Self::Sign, ' ') => Self::Sign,
            (Self::Dot | Self::Fraction, _) if digit => Self::Fraction,
            (Self::Int, '.') => Self::Fraction,
            (Self::Int | Self::Fraction | Self::NumberSpace, ' ') => Self::NumberSpace,
            (Self::Int | Self::Fraction | Self::NumberSpace, _) => {
                Self::Unit(unit_start(c, units)?)
            }
            (Self::Unit(first), _) if completes_unit(first, c, units) => Self::Done,
            (Self::Done, ' ') => Self::Done,
            _ => return None,
        })
    }

    /// Whether the text so far is a number with no unit.
    pub(super) fn is_number(self) -> bool {
        matches!(self, Self::Int | Self::Fraction | Self::NumberSpace)
    }

    pub(super) fn close(self, units: Units, out: &mut String) {
        match self {
            Self::Start | Self::Sign | Self::Dot => {
                out.push(if self == Self::Start { '0' } else { '1' });
                out.push_str(units.any_unit());
            }
            Self::Int | Self::Fraction | Self::NumberSpace => out.push_str(units.any_unit()),
            Self::Unit(first) => units.write_partner(first, out),
            Self::Done => {}
        }
    }
}

/// The search for the first number and two letters of a braced size. The first
/// such match decides; what follows it is ignored by `KaTeX`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Scan {
    Idle,
    Dot,
    Int,
    /// Just after `N.`, which is a number of its own.
    Point,
    /// In the digits after a `.`, which may start the next number.
    Fraction,
    NumberSpace,
    Unit(u8),
    Matched,
}

impl Scan {
    /// `None` if the first match is now a unit that the command does not take.
    pub(super) fn step(self, c: char, units: Units) -> Option<Self> {
        let digit = c.is_ascii_digit();
        let lower = u8::try_from(c).ok().filter(u8::is_ascii_lowercase);
        // What `c` starts when the current candidate fails on it.
        let restart = match c {
            '.' => Self::Dot,
            _ if digit => Self::Int,
            _ => Self::Idle,
        };
        Some(match self {
            Self::Matched => Self::Matched,
            Self::Dot | Self::Point | Self::Fraction if digit => Self::Fraction,
            // After `1.2.` the first match can still be `2.`.
            Self::Int | Self::Fraction if c == '.' => Self::Point,
            Self::Int | Self::Point | Self::Fraction | Self::NumberSpace if c == ' ' => {
                Self::NumberSpace
            }
            Self::Int | Self::Point | Self::Fraction | Self::NumberSpace => {
                lower.map_or(restart, Self::Unit)
            }
            Self::Unit(first) => match lower {
                Some(second) if units.allows([first, second]) => Self::Matched,
                Some(_) => return None,
                None => restart,
            },
            Self::Idle | Self::Dot => restart,
        })
    }

    pub(super) fn close(self, units: Units, out: &mut String) {
        match self {
            Self::Idle | Self::Dot => {
                out.push('1');
                out.push_str(units.any_unit());
            }
            Self::Int | Self::Point | Self::Fraction | Self::NumberSpace => {
                out.push_str(units.any_unit());
            }
            // A letter that no unit starts with cannot be completed, only
            // left behind for a new number.
            Self::Unit(first) if units.partner(first).is_none() => {
                out.push_str(" 1");
                out.push_str(units.any_unit());
            }
            Self::Unit(first) => units.write_partner(first, out),
            Self::Matched => {}
        }
    }
}

/// Which spellings a size slot takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Form {
    /// A mandatory size, braced or unbraced.
    Mandatory,
    /// Braces required, as for `\raisebox` and `\genfrac`.
    Braced,
    /// Unbraced only, as for the slots of `\rule` after an unbraced one.
    Bare,
    /// An optional `[...]`, as after `\\` and `\rule`. After `\\` the `[`
    /// opens it only if nothing is between them; the caller decides that.
    Bracket,
    /// The argument of `\hspace`: braces around an unbraced size.
    Hspace,
}

/// The text between the braces or brackets.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Inner {
    Scan {
        scan: Scan,
        /// Nothing at all has been read. `KaTeX` reads empty braces as 0pt,
        /// but refuses empty brackets.
        blank: bool,
    },
    Anchored(Anchored),
}

impl Inner {
    fn accepting(self, form: Form, units: Units) -> bool {
        match self {
            Self::Scan { scan, blank } => {
                let zero = blank && form != Form::Bracket && units != Units::MuOnly;
                scan == Scan::Matched || zero
            }
            Self::Anchored(state) => state == Anchored::Done,
        }
    }

    fn step(self, c: char, units: Units) -> Option<Self> {
        match self {
            Self::Scan { scan, .. } => Some(Self::Scan {
                scan: scan.step(c, units)?,
                blank: false,
            }),
            Self::Anchored(state) => state.step(c, units).map(Self::Anchored),
        }
    }

    fn close(self, form: Form, units: Units, out: &mut String) {
        if self.accepting(form, units) {
            return;
        }
        match self {
            // Nothing typed, and empty will not do: `[]`, or `{}` in mu.
            Self::Scan {
                scan: Scan::Idle,
                blank: true,
            } => Anchored::Start.close(units, out),
            Self::Scan { scan, .. } => scan.close(units, out),
            Self::Anchored(state) => state.close(units, out),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum State {
    Start,
    Bare(Anchored),
    /// `depth` counts the braces open inside the argument.
    Open {
        depth: u16,
        inner: Inner,
    },
    /// `\hspace{{1em}`: only the outer brace is missing.
    Outer,
    Done,
}

/// A size argument.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Size {
    form: Form,
    units: Units,
    state: State,
}

impl Size {
    pub(crate) fn new(form: Form, units: Units) -> Self {
        Self {
            form,
            units,
            state: State::Start,
        }
    }

    /// Whether the size read so far has no braces, so that the later slots of
    /// `\rule` must not have them either.
    pub(crate) fn is_unbraced(self) -> bool {
        matches!(self.state, State::Bare(_))
    }

    fn start(self, terminal: Terminal<'_>) -> Result<(State, Step), ErrorKind> {
        let blank = Inner::Scan {
            scan: Scan::Idle,
            blank: true,
        };
        let open = |inner| (State::Open { depth: 0, inner }, Step::Taken);
        Ok(match (self.form, terminal) {
            (_, Terminal::Space) => (State::Start, Step::Taken),
            (Form::Bracket, _) if plain_char(terminal) == Some('[') => open(blank),
            (Form::Bracket, _) => (State::Start, Step::Release),
            (Form::Mandatory | Form::Braced, Terminal::BeginGroup) => open(blank),
            (Form::Hspace, Terminal::BeginGroup) => open(Inner::Anchored(Anchored::Start)),
            (Form::Mandatory | Form::Bare, _) => {
                let state = plain_char(terminal)
                    .and_then(|c| Anchored::Start.step(c, self.units))
                    .ok_or(ErrorKind::InvalidSize)?;
                (State::Bare(state), Step::Taken)
            }
            _ => return Err(ErrorKind::InvalidSize),
        })
    }

    fn bare(self, state: Anchored, terminal: Terminal<'_>) -> Result<(State, Step), ErrorKind> {
        let next = match terminal {
            Terminal::Space => state.step(' ', self.units),
            _ => plain_char(terminal).and_then(|c| state.step(c, self.units)),
        };
        match next {
            Some(next) => Ok((State::Bare(next), Step::Taken)),
            None if state == Anchored::Done => Ok((State::Bare(state), Step::Release)),
            None => Err(ErrorKind::InvalidSize),
        }
    }

    fn inside(
        self,
        depth: u16,
        inner: Inner,
        terminal: Terminal<'_>,
    ) -> Result<(State, Step), ErrorKind> {
        let units = self.units;
        let invalid = ErrorKind::InvalidSize;
        let close = if self.form == Form::Bracket {
            plain_char(terminal) == Some(']')
        } else {
            terminal == Terminal::EndGroup
        };
        if close && depth == 0 {
            return if inner.accepting(self.form, units) {
                Ok((State::Done, Step::Done))
            } else {
                Err(invalid)
            };
        }
        // The inner braces of `\hspace{{1em}}` make it a braced size.
        let nested = self.form == Form::Hspace && matches!(inner, Inner::Scan { .. });
        let (depth, inner) = match terminal {
            Terminal::BeginGroup => match inner {
                Inner::Anchored(Anchored::Start) => (
                    1,
                    Inner::Scan {
                        scan: Scan::Idle,
                        blank: true,
                    },
                ),
                Inner::Anchored(_) => return Err(invalid),
                Inner::Scan { .. } => {
                    let depth = depth.checked_add(1).ok_or(ErrorKind::TooDeep)?;
                    (depth, inner.step('{', units).ok_or(invalid)?)
                }
            },
            Terminal::EndGroup => {
                if nested && depth == 1 {
                    return if inner.accepting(self.form, units) {
                        Ok((State::Outer, Step::Taken))
                    } else {
                        Err(invalid)
                    };
                }
                let depth = depth.checked_sub(1).ok_or(invalid)?;
                (depth, inner.step('}', units).ok_or(invalid)?)
            }
            _ => {
                let (c, marked) = junk(terminal).ok_or(invalid)?;
                let mut next = inner.step(c, units).ok_or(invalid)?;
                if marked {
                    // The mark follows its letter in `KaTeX`'s string.
                    next = next.step('\u{300}', units).ok_or(invalid)?;
                }
                (depth, next)
            }
        };
        Ok((State::Open { depth, inner }, Step::Taken))
    }
}

/// The text a terminal adds to a size string, and whether marks follow it.
/// Commands and character macros would be expanded first, so they are refused.
fn junk(terminal: Terminal<'_>) -> Option<(char, bool)> {
    match terminal {
        Terminal::Char { c, marks } => character_macro(c.encode_utf8(&mut [0; 4]))
            .is_none()
            .then_some((c, !marks.is_empty())),
        Terminal::Space => Some((' ', false)),
        Terminal::Sup => Some(('^', false)),
        Terminal::Sub => Some(('_', false)),
        Terminal::Amp => Some(('&', false)),
        Terminal::Hash => Some(('#', false)),
        _ => None,
    }
}

impl Automaton for Size {
    fn push(&mut self, terminal: Terminal<'_>) -> Result<Step, ErrorKind> {
        if self.state == State::Done {
            return Ok(Step::Release);
        }
        if is_comment(terminal) {
            return Ok(Step::Taken);
        }
        let (state, step) = match self.state {
            State::Start => self.start(terminal)?,
            State::Bare(state) => self.bare(state, terminal)?,
            State::Open { depth, inner } => self.inside(depth, inner, terminal)?,
            State::Outer => match terminal {
                Terminal::Space => (State::Outer, Step::Taken),
                Terminal::EndGroup => (State::Done, Step::Done),
                _ => return Err(ErrorKind::InvalidSize),
            },
            State::Done => (State::Done, Step::Release),
        };
        self.state = state;
        Ok(step)
    }

    fn accepting(&self) -> bool {
        match self.state {
            State::Start => self.form == Form::Bracket,
            State::Bare(state) => state == Anchored::Done,
            State::Done => true,
            State::Open { .. } | State::Outer => false,
        }
    }

    fn closing(&self, out: &mut String) {
        let units = self.units;
        match self.state {
            State::Start => match self.form {
                Form::Bracket => {}
                Form::Bare => Anchored::Start.close(units, out),
                Form::Mandatory | Form::Braced | Form::Hspace => {
                    out.push('{');
                    if units == Units::MuOnly || self.form == Form::Hspace {
                        Anchored::Start.close(units, out);
                    }
                    out.push('}');
                }
            },
            State::Bare(state) => state.close(units, out),
            State::Open { depth, inner } => {
                inner.close(self.form, units, out);
                for _ in 0..depth {
                    out.push('}');
                }
                out.push(if self.form == Form::Bracket { ']' } else { '}' });
            }
            State::Outer => out.push('}'),
            State::Done => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Form, Scan, Size, Units};
    use crate::grammar::Strictness;
    use crate::grammar::literal::Step;
    use crate::grammar::literal::tests::{closing, complete, rejects, run, state};
    use katex_catalog::command;

    /// The units of one size argument of a command, in math mode.
    fn units(name: &str, strictness: Strictness, index: usize) -> Units {
        let command = command(name).unwrap_or_else(|| panic!("missing {name}"));
        let facts = command.facts_for(strictness);
        facts.units_of_size(index).math.into()
    }

    fn size(form: Form, command: &str) -> Size {
        Size::new(form, units(command, Strictness::Error, 0))
    }

    #[test]
    fn unbraced_sizes() {
        let kern = size(Form::Mandatory, "\\kern");
        for source in ["1em", "-1.5pt", "+ .5 ex ", "1 em", "  2.mm", "1e%c\nm"] {
            assert!(complete(kern, source), "{source}");
        }
        for source in [
            ".em", ". 1em", "-em", "em", "1zz", "1mu", "1e m", "1.2.", "{1em}{",
        ] {
            assert!(!complete(kern, source), "{source}");
        }
        for source in [".e", "1y", "1 e1", "\\alpha", "1\\alpha", "[", "}"] {
            assert!(rejects(kern, source), "{source}");
        }
        // The first token that does not extend the size is read again.
        for source in ["1emx", "1em\\alpha", "1em}", "1em 2"] {
            assert_eq!(
                run(kern, source).map(|r| r.1),
                Ok(Step::Release),
                "{source}"
            );
        }
    }

    #[test]
    fn braced_sizes_take_the_first_match() {
        let kern = size(Form::Mandatory, "\\kern");
        for source in [
            "{}",
            "{1em}",
            "{é1em中}",
            "{a.b1.2.3emzz{}&^_#}",
            "{1e1em}",
            "{.em1em}",
            "{{1em}}",
            "{ - 1 em x}",
        ] {
            assert!(complete(kern, source), "{source}");
        }
        for source in [
            "{ }",
            "{1}",
            "{em}",
            "{1zz 1em}",
            "{1mu}",
            "{~",
            "{\\alpha",
            "{1em}}x",
        ] {
            assert!(!complete(kern, source), "{source}");
        }
    }

    #[test]
    fn bracketed_sizes() {
        let newline = size(Form::Bracket, "\\\\");
        for source in ["[1em]", "[ -2pt ]", "[1mu]", "[{]}1em]", "x"] {
            assert!(!rejects(newline, source), "{source}");
        }
        for source in ["[]", "[{}]", "[ ]", "[}"] {
            assert!(rejects(newline, source), "{source}");
        }
        // An optional size that was not opened is complete.
        assert!(complete(newline, ""));
        assert_eq!(run(newline, "x").map(|r| r.1), Ok(Step::Release));
    }

    #[test]
    fn units_per_command() {
        for command in ["\\mkern", "\\mskip"] {
            assert!(complete(size(Form::Mandatory, command), "1mu"));
            assert!(rejects(size(Form::Mandatory, command), "1em"));
            assert!(rejects(size(Form::Mandatory, command), "{}"));
        }
        for command in ["\\kern", "\\hskip"] {
            assert!(complete(size(Form::Mandatory, command), "1em"));
            assert!(rejects(size(Form::Mandatory, command), "1mu"));
        }
        assert!(rejects(size(Form::Hspace, "\\hspace"), "{1mu"));
        for command in ["\\rule", "\\above"] {
            assert!(complete(size(Form::Mandatory, command), "1mu"));
            assert!(complete(size(Form::Mandatory, command), "{}"));
        }
        // Under KaTeX's default, strictness does not limit units.
        for (command, source) in [("\\kern", "1mu"), ("\\mkern", "1em"), ("\\mkern", "{}")] {
            let units = units(command, Strictness::Default, 0);
            assert!(
                complete(Size::new(Form::Mandatory, units), source),
                "{source}"
            );
        }
    }

    #[test]
    fn units_come_from_the_catalog_per_argument() {
        // `\tmspace+{1em}{1em}` fails under strict: the first size goes to
        // `\mskip`. The second is dropped in math mode.
        let slot = |strictness, index| {
            let units = units("\\tmspace", strictness, index);
            Size::new(Form::Braced, units)
        };
        assert!(rejects(slot(Strictness::Error, 0), "{1em"));
        assert!(complete(slot(Strictness::Error, 0), "{1mu}"));
        assert!(complete(slot(Strictness::Error, 1), "{1em}"));
        assert!(complete(slot(Strictness::Default, 0), "{1em}"));
    }

    #[test]
    fn numbers_ending_in_a_point() {
        let kern = size(Form::Mandatory, "\\kern");
        for source in ["{1.2.em}", "{.5.em}", "{1.2. em}", "{1..5em}"] {
            assert!(complete(kern, source), "{source}");
        }
        for source in ["{1.2.zz", "{2.3.zz", "{1.1.mu", "{#m.1.mu"] {
            assert!(rejects(kern, source), "{source}");
        }
        assert!(rejects(size(Form::Mandatory, "\\mkern"), "{1.2.em"));
        assert!(rejects(size(Form::Bracket, "\\rule"), "[1.2.zz"));
        assert_eq!(closing(kern, "{1.2."), "em}");
    }

    /// `KaTeX`'s `(\d+(\.\d*)?|\.\d+) *([a-z]{2})`, searched for by hand.
    fn first_unit(text: &[u8]) -> Option<[u8; 2]> {
        let digits = |mut at: usize| {
            while text.get(at).is_some_and(u8::is_ascii_digit) {
                at += 1;
            }
            at
        };
        (0..text.len()).find_map(|start| {
            let mut at = digits(start);
            if text.get(at) == Some(&b'.') {
                let end = digits(at + 1);
                if at == start && end == at + 1 {
                    return None;
                }
                at = end;
            } else if at == start {
                return None;
            }
            while text.get(at) == Some(&b' ') {
                at += 1;
            }
            match *text.get(at..at + 2)? {
                [a, b] if a.is_ascii_lowercase() && b.is_ascii_lowercase() => Some([a, b]),
                _ => None,
            }
        })
    }

    #[test]
    fn scan_agrees_with_the_first_match() {
        const ALPHABET: &[u8] = b"1. emz#";
        let mut frontier = vec![(Vec::new(), Scan::Idle)];
        for _ in 0..7 {
            let mut next = Vec::new();
            for (text, scan) in &frontier {
                for &byte in ALPHABET {
                    let mut text: Vec<u8> = text.clone();
                    text.push(byte);
                    let found = first_unit(&text);
                    let step = scan.step(char::from(byte), Units::NoMu);
                    let valid = found.is_none_or(|unit| Units::NoMu.allows(unit));
                    assert_eq!(step.is_some(), valid, "{text:?}");
                    if let Some(scan) = step {
                        assert_eq!(scan == Scan::Matched, found.is_some(), "{text:?}");
                        next.push((text, scan));
                    }
                }
            }
            frontier = next;
        }
    }

    #[test]
    fn forms() {
        assert!(rejects(size(Form::Braced, "\\raisebox"), "1em"));
        assert!(rejects(size(Form::Bare, "\\rule"), "{1em}"));
        let hspace = size(Form::Hspace, "\\hspace");
        for source in ["{1em}", "{ 1em }", "{{1em}}", "{ {1em} }", "{-1.em}"] {
            assert!(complete(hspace, source), "{source}");
        }
        for source in ["{}", "1em", "{1emx", "{abc", "{{1em}x"] {
            assert!(rejects(hspace, source), "{source}");
        }
        assert!(state(size(Form::Mandatory, "\\rule"), "1em").is_unbraced());
        assert!(!state(size(Form::Mandatory, "\\rule"), "{1em}").is_unbraced());
    }

    #[test]
    fn closers() {
        for (form, command, source, suffix) in [
            (Form::Mandatory, "\\kern", "", "{}"),
            (Form::Mandatory, "\\mkern", "", "{0mu}"),
            (Form::Hspace, "\\hspace", "", "{0em}"),
            (Form::Hspace, "\\hspace", "{", "0em}"),
            (Form::Hspace, "\\hspace", "{{", "}}"),
            (Form::Bracket, "\\\\", "", ""),
            (Form::Bracket, "\\\\", "[", "0em]"),
            (Form::Bare, "\\rule", "", "0em"),
            (Form::Mandatory, "\\kern", "-", "1em"),
            (Form::Mandatory, "\\kern", ".", "1em"),
            (Form::Mandatory, "\\kern", "1", "em"),
            (Form::Mandatory, "\\kern", "1e", "m"),
            (Form::Mandatory, "\\kern", "1p", "t"),
            (Form::Mandatory, "\\kern", "1m", "m"),
            (Form::Mandatory, "\\rule", "1i", "n"),
            (Form::Mandatory, "\\mkern", "1m", "u"),
            (Form::Mandatory, "\\kern", "{", "}"),
            (Form::Mandatory, "\\mkern", "{", "0mu}"),
            (Form::Mandatory, "\\kern", "{x", "1em}"),
            (Form::Mandatory, "\\kern", "{1z", " 1em}"),
            (Form::Mandatory, "\\kern", "{{", "1em}}"),
            (Form::Mandatory, "\\kern", "{1em", "}"),
        ] {
            assert_eq!(
                closing(size(form, command), source),
                suffix,
                "{command} {source}"
            );
        }
    }
}
