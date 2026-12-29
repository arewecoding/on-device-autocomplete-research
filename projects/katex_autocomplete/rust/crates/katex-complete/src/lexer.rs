//! A tolerant, allocation-free reimplementation of KaTeX's `Lexer.ts`.
//!
//! Where KaTeX would throw, or would split a construct into pieces that only
//! its parser rejects, this lexer returns one token that says so.

use crate::token::{Span, Token, TokenKind};

/// Lexes the token that starts at byte `at` of `src`.
///
/// Returns `None` at or past the end of `src`. It never fails: input that
/// KaTeX cannot lex becomes [`TokenKind::Invalid`] or
/// [`TokenKind::LoneBackslash`]. An `at` inside a character is rounded up to
/// the next character boundary. Spans are `u32`, so a token that ends past
/// `u32::MAX` bytes is not returned.
///
/// `percent_is_literal` makes `%` an ordinary character instead of the start of
/// a comment, as KaTeX does inside a URL or raw argument. The grammar says
/// which is meant: see
/// [`lex_mode`](crate::grammar::GrammarState::lex_mode).
///
/// ```
/// use katex_complete::{TokenKind, next_token};
///
/// let token = next_token("\\frac {a}", 0, false).unwrap();
/// assert_eq!((token.kind, token.text), (TokenKind::ControlWord, "\\frac"));
/// assert_eq!(token.span.end, 6);
/// ```
#[must_use]
pub fn next_token(src: &str, at: usize, percent_is_literal: bool) -> Option<Token<'_>> {
    let mut at = at.min(src.len());
    while !src.is_char_boundary(at) {
        at += 1;
    }
    let first = src[at..].chars().next()?;
    let (kind, end, text_end) = match first {
        ' ' | '\r' | '\n' | '\t' => same(TokenKind::Space, skip(src, at, is_space)),
        '\\' => backslash(src, at),
        _ => character(src, at, first, percent_is_literal),
    };
    Some(Token {
        kind,
        span: Span {
            start: u32::try_from(at).ok()?,
            end: u32::try_from(end).ok()?,
        },
        text: &src[at..text_end],
    })
}

/// A token's kind, the end of its span and the end of its text.
type Lexed = (TokenKind, usize, usize);

/// A token whose text is its whole span.
fn same(kind: TokenKind, end: usize) -> Lexed {
    (kind, end, end)
}

/// The end of the run of bytes matching `keep` that starts at `from`. Only
/// ASCII bytes may match, so the result is a character boundary.
fn skip(src: &str, from: usize, keep: impl Fn(u8) -> bool) -> usize {
    let run = src.as_bytes()[from..].iter().take_while(|&&b| keep(b));
    from + run.count()
}

fn is_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\r' | b'\n' | b'\t')
}

/// Space that does not end a line.
fn is_blank(byte: u8) -> bool {
    matches!(byte, b' ' | b'\r' | b'\t')
}

fn is_letter_or_at(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || byte == b'@'
}

/// The end of the combining marks that start at `from`.
fn skip_marks(src: &str, from: usize) -> usize {
    let marks = src[from..]
        .chars()
        .take_while(|c| matches!(c, '\u{300}'..='\u{36f}'));
    from + marks.map(char::len_utf8).sum::<usize>()
}

/// A token that does not start with a space or a backslash.
fn character(src: &str, at: usize, first: char, percent_is_literal: bool) -> Lexed {
    let base_end = at + first.len_utf8();
    if matches!(
        first,
        '\0'..='\u{1f}' | '\u{2028}' | '\u{2029}' | '\u{e000}'..='\u{f8ff}'
    ) {
        return same(TokenKind::Invalid, base_end);
    }
    let end = skip_marks(src, base_end);
    // KaTeX compares whole token texts, so a marked `{` or `%` is just text.
    let kind = match &src[at..end] {
        "{" => TokenKind::BeginGroup,
        "}" => TokenKind::EndGroup,
        "^" => TokenKind::Sup,
        "_" => TokenKind::Sub,
        "&" => TokenKind::Amp,
        "#" => TokenKind::Hash,
        "%" if !percent_is_literal => return comment(src, end),
        _ => TokenKind::Char,
    };
    same(kind, end)
}

/// The rest of a comment whose `%` ends at `from`.
fn comment(src: &str, from: usize) -> Lexed {
    let newline = src.as_bytes()[from..].iter().position(|&b| b == b'\n');
    let terminated = newline.is_some();
    let end = newline.map_or(src.len(), |offset| from + offset + 1);
    same(TokenKind::Comment { terminated }, end)
}

/// A token that starts with the backslash at `at`.
fn backslash(src: &str, at: usize) -> Lexed {
    let start = at + 1;
    let Some(next) = src[start..].chars().next() else {
        return same(TokenKind::LoneBackslash, start);
    };
    match next {
        ' ' | '\r' | '\t' => {
            let mut end = skip(src, start, is_blank);
            if src.as_bytes().get(end) == Some(&b'\n') {
                end = skip(src, end + 1, is_blank);
            }
            same(TokenKind::ControlSpace, end)
        }
        '\n' => same(TokenKind::ControlSpace, skip(src, start + 1, is_blank)),
        'a'..='z' | 'A'..='Z' | '@' => {
            if let Some(lexed) = verb(src, start) {
                return lexed;
            }
            let name_end = skip(src, start, is_letter_or_at);
            (
                TokenKind::ControlWord,
                skip(src, name_end, is_space),
                name_end,
            )
        }
        '\u{10000}'.. => same(TokenKind::Invalid, start + next.len_utf8()),
        _ => same(TokenKind::ControlSymbol, start + next.len_utf8()),
    }
}

/// A `\verb` whose name starts at `start`, or `None` if the input there is an
/// ordinary control word such as `\verbatim`.
///
/// An unterminated `\verb` runs to the end of its line, as one token so that a
/// completion can close it. KaTeX lexes it as separate tokens (`\verb`, then
/// ordinary ones) and rejects it wherever the `\verb` is executed. It accepts
/// it where those tokens are only collected, as in `\url{\verb}` or
/// `\def\a{\verb|}x`; this lexer is over-strict there, because the token also
/// takes the closing brace.
fn verb(src: &str, start: usize) -> Option<Lexed> {
    let rest = src[start..].strip_prefix("verb")?;
    if rest.starts_with(|c: char| c.is_ascii_alphabetic()) {
        return None;
    }
    // A `*` is always taken as the star: it cannot delimit an unstarred verb.
    let rest = rest.strip_prefix('*').unwrap_or(rest);
    let body_start = src.len() - rest.len();
    let mut chars = rest.chars();
    let Some(delimiter) = chars.next() else {
        return Some(same(TokenKind::Verb { terminated: false }, src.len()));
    };
    let delimiter_end = body_start + delimiter.len_utf8();
    // KaTeX's delimiter is one UTF-16 code unit, so an astral one always fails.
    if delimiter > '\u{ffff}' {
        return Some(same(TokenKind::Invalid, delimiter_end));
    }
    let mut end = delimiter_end;
    for c in chars {
        // The delimiter is tested first: it may itself be a line terminator.
        if c == delimiter {
            let end = end + c.len_utf8();
            return Some(same(TokenKind::Verb { terminated: true }, end));
        }
        if matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}') {
            break;
        }
        end += c.len_utf8();
    }
    Some(same(TokenKind::Verb { terminated: false }, end))
}

#[cfg(test)]
mod tests {
    use super::next_token;
    use crate::token::TokenKind::{
        self, Amp, BeginGroup, Char, Comment, ControlSpace, ControlSymbol, ControlWord, EndGroup,
        Hash, Invalid, LoneBackslash, Space, Sub, Sup, Verb,
    };

    const COMMENT: TokenKind = Comment { terminated: true };
    const OPEN_COMMENT: TokenKind = Comment { terminated: false };
    const VERB: TokenKind = Verb { terminated: true };
    const OPEN_VERB: TokenKind = Verb { terminated: false };

    /// Every token as its kind and the source it spans.
    fn lex_with(src: &str, percent_is_literal: bool) -> Vec<(TokenKind, &str)> {
        let mut tokens = Vec::new();
        let mut at = 0;
        while let Some(token) = next_token(src, at, percent_is_literal) {
            let (start, end) = (token.span.start as usize, token.span.end as usize);
            assert_eq!(start, at);
            assert!(end > start);
            tokens.push((token.kind, &src[start..end]));
            at = end;
        }
        assert_eq!(at, src.len());
        tokens
    }

    fn lex(src: &str) -> Vec<(TokenKind, &str)> {
        lex_with(src, false)
    }

    fn texts(src: &str) -> Vec<&str> {
        std::iter::successors(next_token(src, 0, false), |token| {
            next_token(src, token.span.end as usize, false)
        })
        .map(|token| token.text)
        .collect()
    }

    #[test]
    fn end_of_input() {
        assert_eq!(next_token("", 0, false), None);
        assert_eq!(next_token("x", 1, false), None);
        assert_eq!(next_token("x", usize::MAX, false), None);
    }

    #[test]
    fn a_position_inside_a_character_rounds_up() {
        let token = next_token("\u{e9}x", 1, false);
        assert_eq!(token.map(|t| t.text), Some("x"));
    }

    #[test]
    fn control_words_swallow_trailing_space() {
        assert_eq!(
            lex("\\frac \r\n\t{"),
            [(ControlWord, "\\frac \r\n\t"), (BeginGroup, "{")]
        );
        assert_eq!(texts("\\frac \r\n\t{"), ["\\frac", "{"]);
        assert_eq!(texts("\\a@b1"), ["\\a@b", "1"]);
        assert_eq!(texts("\\@ x"), ["\\@", "x"]);
        // Only space, CR, LF and tab are whitespace.
        assert_eq!(texts("\\a\u{a0}"), ["\\a", "\u{a0}"]);
    }

    #[test]
    fn control_symbols() {
        for src in ["\\\\", "\\,", "\\{", "\\%", "\\*", "\\1", "\\\u{1}"] {
            assert_eq!(lex(src), [(ControlSymbol, src)]);
        }
        assert_eq!(lex("\\\u{4e2d}"), [(ControlSymbol, "\\\u{4e2d}")]);
        assert_eq!(lex("\\\\ "), [(ControlSymbol, "\\\\"), (Space, " ")]);
        // A control symbol takes no combining marks.
        assert_eq!(
            lex("\\'\u{301}"),
            [(ControlSymbol, "\\'"), (Char, "\u{301}")]
        );
    }

    #[test]
    fn backslash_before_an_astral_character_is_invalid() {
        assert_eq!(lex("\\\u{1f600}x"), [(Invalid, "\\\u{1f600}"), (Char, "x")]);
    }

    #[test]
    fn control_space() {
        for src in [
            "\\ ", "\\\t", "\\\r", "\\\n", "\\  \t ", "\\ \n ", "\\\n\r\t",
        ] {
            assert_eq!(lex(src), [(ControlSpace, src)]);
        }
        // At most one line feed.
        assert_eq!(lex("\\ \n\n"), [(ControlSpace, "\\ \n"), (Space, "\n")]);
        assert_eq!(lex("\\\n\n"), [(ControlSpace, "\\\n"), (Space, "\n")]);
    }

    #[test]
    fn characters_and_combining_marks() {
        assert_eq!(
            lex("a[]~$"),
            [
                (Char, "a"),
                (Char, "["),
                (Char, "]"),
                (Char, "~"),
                (Char, "$")
            ]
        );
        assert_eq!(
            lex("e\u{300}\u{36f}\u{370}"),
            [(Char, "e\u{300}\u{36f}"), (Char, "\u{370}")]
        );
        assert_eq!(lex("\u{1d465}\u{302}"), [(Char, "\u{1d465}\u{302}")]);
        assert_eq!(lex(" \u{301}"), [(Space, " "), (Char, "\u{301}")]);
        // DEL, C1 controls and the ends of the accepted ranges are characters.
        for src in ["\u{7f}", "\u{85}", "\u{d7ff}", "\u{f900}", "\u{ffff}"] {
            assert_eq!(lex(src), [(Char, src)]);
        }
    }

    #[test]
    fn special_characters() {
        assert_eq!(
            lex("{}^_&#"),
            [
                (BeginGroup, "{"),
                (EndGroup, "}"),
                (Sup, "^"),
                (Sub, "_"),
                (Amp, "&"),
                (Hash, "#"),
            ]
        );
        // With a mark they are not special, as in KaTeX.
        assert_eq!(lex("{\u{301}"), [(Char, "{\u{301}")]);
    }

    #[test]
    fn space_runs() {
        assert_eq!(lex(" \r\n\t x"), [(Space, " \r\n\t "), (Char, "x")]);
    }

    #[test]
    fn comments() {
        assert_eq!(lex("%a{\nb"), [(COMMENT, "%a{\n"), (Char, "b")]);
        assert_eq!(lex("%a\r"), [(OPEN_COMMENT, "%a\r")]);
        assert_eq!(lex("x%"), [(Char, "x"), (OPEN_COMMENT, "%")]);
        assert_eq!(lex("%\u{301}"), [(Char, "%\u{301}")]);
    }

    #[test]
    fn literal_percent() {
        assert_eq!(
            lex_with("a%b\n", true),
            [(Char, "a"), (Char, "%"), (Char, "b"), (Space, "\n")]
        );
    }

    #[test]
    fn verb_is_one_token() {
        for src in [
            "\\verb|a{%\\b|",
            "\\verb y ",
            "\\verb  ",
            "\\verb@ab@",
            "\\verb11",
            "\\verb\nab\n",
            "\\verb|\u{1f600}|",
            "\\verb\u{e9}x\u{e9}",
            "\\verb*ab a",
            "\\verb**a*",
            "\\verb*|a|",
            "\\verb*\nab\n",
        ] {
            assert_eq!(lex(src), [(VERB, src)]);
        }
        // The first matching delimiter ends it.
        assert_eq!(lex("\\verb|a|b|")[0], (VERB, "\\verb|a|"));
    }

    #[test]
    fn verb_followed_by_a_letter_is_a_control_word() {
        assert_eq!(texts("\\verbatim"), ["\\verbatim"]);
        assert_eq!(lex("\\verbx|"), [(ControlWord, "\\verbx"), (Char, "|")]);
        assert_eq!(lex("\\ver"), [(ControlWord, "\\ver")]);
    }

    #[test]
    fn unterminated_verb() {
        for src in [
            "\\verb",
            "\\verb*",
            "\\verb ",
            "\\verb|",
            "\\verb|a b",
            "\\verb*a",
            "\\verb@ab",
        ] {
            assert_eq!(lex(src), [(OPEN_VERB, src)]);
        }
        for end in ["\n", "\r", "\u{2028}", "\u{2029}"] {
            let src = format!("\\verb|a{end}|");
            assert_eq!(lex(&src)[0], (OPEN_VERB, "\\verb|a"));
        }
    }

    #[test]
    fn verb_with_an_astral_delimiter_is_invalid() {
        assert_eq!(lex("\\verb\u{1f600}a")[0], (Invalid, "\\verb\u{1f600}"));
        assert_eq!(lex("\\verb*\u{1f600}")[0], (Invalid, "\\verb*\u{1f600}"));
    }

    #[test]
    fn lone_backslash() {
        assert_eq!(lex("x\\"), [(Char, "x"), (LoneBackslash, "\\")]);
    }

    #[test]
    fn invalid_ranges() {
        for c in [
            '\0', '\u{1}', '\u{b}', '\u{c}', '\u{1f}', '\u{2028}', '\u{2029}', '\u{e000}',
            '\u{f8ff}',
        ] {
            let src = c.to_string();
            assert_eq!(lex(&src), [(Invalid, src.as_str())], "{c:?}");
        }
    }
}
