//! Tokens, and the resolved terminals that the grammar consumes.

use katex_catalog::{Command, commands};

/// A range of text, from `start` up to `end`.
///
/// The lexer and the grammar count UTF-8 bytes. Where a request or a result of
/// the public API says so, the offsets are in the caller's
/// [`PositionEncoding`](crate::PositionEncoding) instead.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "camelCase")
)]
pub struct Span {
    /// First offset.
    pub start: u32,
    /// One past the last offset.
    pub end: u32,
}

/// The lexical class of a [`Token`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum TokenKind {
    /// `\` followed by ASCII letters or `@`. The span includes the whitespace
    /// that follows, as in KaTeX.
    ControlWord,
    /// `\` followed by one other scalar of the Basic Multilingual Plane.
    ControlSymbol,
    /// `\` followed by whitespace.
    ControlSpace,
    /// One scalar with any trailing combining marks (U+0300 to U+036F).
    Char,
    /// `{`
    BeginGroup,
    /// `}`
    EndGroup,
    /// `^`
    Sup,
    /// `_`
    Sub,
    /// `&`
    Amp,
    /// `#`
    Hash,
    /// A run of space, carriage return, line feed and tab.
    Space,
    /// `%` through the next line feed.
    Comment {
        /// Whether a line feed ends it.
        terminated: bool,
    },
    /// A whole `\verb|...|` or `\verb*|...|`.
    Verb {
        /// Whether the closing delimiter is there.
        terminated: bool,
    },
    /// A `\` at the end of the input.
    LoneBackslash,
    /// Input that KaTeX cannot lex: other control characters, U+2028, U+2029,
    /// U+E000 to U+F8FF, `\` before a scalar outside the Basic Multilingual
    /// Plane, or `\verb` with such a scalar as its delimiter.
    Invalid,
}

/// One token of the source.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Token<'s> {
    /// The lexical class.
    pub kind: TokenKind,
    /// Where it is in the source.
    pub span: Span,
    /// The source text of the token. For a control word this is the name alone,
    /// without the whitespace that the span includes.
    pub text: &'s str,
}

/// A command of the catalog, as an index into [`katex_catalog::commands`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CmdId(u16);

impl CmdId {
    /// Looks up a command by its full name, including the backslash.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        let index = commands()
            .binary_search_by(|entry| entry.name.cmp(name))
            .ok()?;
        Self::from_index(index)
    }

    /// The command at `index` in [`katex_catalog::commands`], if there is one.
    #[must_use]
    pub fn from_index(index: usize) -> Option<Self> {
        if index < commands().len() {
            u16::try_from(index).ok().map(Self)
        } else {
            None
        }
    }

    /// The index into [`katex_catalog::commands`].
    #[must_use]
    pub fn index(self) -> usize {
        usize::from(self.0)
    }

    /// The catalog entry.
    #[must_use]
    pub fn command(self) -> &'static Command {
        // Every constructor checks the index against this table.
        &commands()[self.index()]
    }
}

/// A token as the grammar sees it. A decoder builds these directly, so it
/// never needs to lex.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Terminal<'a> {
    /// A control sequence that the catalog knows.
    Command(CmdId),
    /// Any other control sequence: a user macro, a host macro or unknown.
    Name(&'a str),
    /// A literal character.
    Char {
        /// The base character.
        c: char,
        /// Its trailing combining marks, usually empty.
        marks: &'a str,
    },
    /// `{`
    BeginGroup,
    /// `}`
    EndGroup,
    /// `^`
    Sup,
    /// `_`
    Sub,
    /// `&`
    Amp,
    /// `#`
    Hash,
    /// Whitespace.
    Space,
    /// `\` followed by whitespace.
    ControlSpace,
    /// A `%` comment.
    Comment {
        /// Whether a line feed ends it.
        terminated: bool,
    },
    /// A whole `\verb`.
    Verb {
        /// Whether the closing delimiter is there.
        terminated: bool,
        /// Whether `KaTeX`'s typewriter font has every glyph of the body.
        /// [`Strictness::Error`](crate::grammar::Strictness) refuses a
        /// `\verb` that shows any other.
        drawable: bool,
    },
    /// A `\` at the end of the input.
    LoneBackslash,
    /// Input that KaTeX cannot lex.
    Invalid,
    /// A `\verb` that has no closing delimiter yet. The grammar accepts it
    /// where a `\verb` can stand, and then nothing but the delimiter can
    /// follow.
    OpenVerb {
        /// The delimiter, or `None` if `\verb` or `\verb*` has none yet.
        delimiter: Option<char>,
        /// As [`drawable`](Self::Verb::drawable), for what is typed of the
        /// body.
        drawable: bool,
    },
}

impl<'s> Token<'s> {
    /// Resolves the token to the terminal that the grammar consumes.
    #[must_use]
    pub fn terminal(&self) -> Terminal<'s> {
        match self.kind {
            TokenKind::ControlWord | TokenKind::ControlSymbol => {
                CmdId::from_name(self.text).map_or(Terminal::Name(self.text), Terminal::Command)
            }
            TokenKind::Char => {
                let mut chars = self.text.chars();
                chars.next().map_or(Terminal::Invalid, |c| Terminal::Char {
                    c,
                    marks: chars.as_str(),
                })
            }
            TokenKind::ControlSpace => Terminal::ControlSpace,
            TokenKind::BeginGroup => Terminal::BeginGroup,
            TokenKind::EndGroup => Terminal::EndGroup,
            TokenKind::Sup => Terminal::Sup,
            TokenKind::Sub => Terminal::Sub,
            TokenKind::Amp => Terminal::Amp,
            TokenKind::Hash => Terminal::Hash,
            TokenKind::Space => Terminal::Space,
            TokenKind::Comment { terminated } => Terminal::Comment { terminated },
            TokenKind::Verb { terminated } => {
                let body = self.text.strip_prefix("\\verb").unwrap_or_default();
                let mut chars = body.strip_prefix('*').unwrap_or(body).chars();
                let delimiter = chars.next();
                if terminated {
                    chars.next_back();
                }
                let drawable = !chars.any(katex_catalog::lacks_verb_glyph);
                if terminated {
                    Terminal::Verb {
                        terminated,
                        drawable,
                    }
                } else {
                    Terminal::OpenVerb {
                        delimiter,
                        drawable,
                    }
                }
            }
            TokenKind::LoneBackslash => Terminal::LoneBackslash,
            TokenKind::Invalid => Terminal::Invalid,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{CmdId, Terminal};
    use crate::next_token;

    fn resolve(src: &str) -> Terminal<'_> {
        next_token(src, 0, false)
            .map_or_else(|| panic!("no token in {src:?}"), |token| token.terminal())
    }

    #[test]
    fn catalog_names_resolve_to_commands() {
        for name in ["\\alpha", "\\frac", "\\\\", "\\,"] {
            let id = CmdId::from_name(name).unwrap_or_else(|| panic!("missing {name}"));
            assert_eq!(id.command().name, name);
            assert_eq!(CmdId::from_index(id.index()), Some(id));
            assert_eq!(resolve(name), Terminal::Command(id));
        }
        // The swallowed whitespace is not part of the name.
        assert_eq!(resolve("\\alpha \n"), resolve("\\alpha"));
    }

    #[test]
    fn other_names_stay_names() {
        assert_eq!(resolve("\\al"), Terminal::Name("\\al"));
        assert_eq!(resolve("\\RRR x"), Terminal::Name("\\RRR"));
        assert_eq!(CmdId::from_index(usize::MAX), None);
    }

    /// `Terminal` is non-exhaustive outside the crate, so
    /// `grammar/literal/number.rs` needs a wildcard arm that would hide a new
    /// variant. This match has none: after adding a variant here, add it to
    /// `after_backtick` there too.
    #[test]
    fn a_new_terminal_is_noticed() {
        match resolve("x") {
            Terminal::Command(_)
            | Terminal::Name(_)
            | Terminal::Char { .. }
            | Terminal::BeginGroup
            | Terminal::EndGroup
            | Terminal::Sup
            | Terminal::Sub
            | Terminal::Amp
            | Terminal::Hash
            | Terminal::Space
            | Terminal::ControlSpace
            | Terminal::Comment { .. }
            | Terminal::Verb { .. }
            | Terminal::LoneBackslash
            | Terminal::Invalid
            | Terminal::OpenVerb { .. } => {}
        }
    }

    #[test]
    fn characters_split_off_their_marks() {
        assert_eq!(
            resolve("e\u{301}\u{302}x"),
            Terminal::Char {
                c: 'e',
                marks: "\u{301}\u{302}"
            }
        );
        assert_eq!(resolve("["), Terminal::Char { c: '[', marks: "" });
    }
}
