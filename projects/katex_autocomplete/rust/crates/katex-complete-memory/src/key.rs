//! Token keys: what two spellings of a formula share (design 6.1), the
//! evidence of a token list and the ingest rules (6.2).

use std::borrow::Cow;
use std::sync::Arc;

use katex_complete::grammar::{Grammar, Mode, Strictness};
use katex_complete::{GrammarState, MathMode, TokenKind, next_token};

use crate::Ingest;

/// What follows every token in a key.
pub(crate) const SEPARATOR: char = '\u{1f}';

/// The least [`evidence`](Keyed::evidence) of a formula worth keeping.
const MIN_EVIDENCE: usize = 6;

/// Commands that define or change macros.
const DEFINITIONS: [&str; 11] = [
    "\\def",
    "\\gdef",
    "\\edef",
    "\\xdef",
    "\\let",
    "\\futurelet",
    "\\global",
    "\\long",
    "\\newcommand",
    "\\renewcommand",
    "\\providecommand",
];

/// One token of a key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct KeyToken {
    /// The byte where it starts in the source.
    pub(crate) start: u32,
    /// The byte after its text: a control word's trailing white space is not
    /// part of it. For a control space it is the end of the whole token, which
    /// takes in all the white space after the backslash, newlines too.
    pub(crate) end: u32,
    /// The length of the key up to and with this token and its separator, so
    /// that `&key[..key_end]` is the key of the tokens so far.
    pub(crate) key_end: u32,
    /// 2 for a control word, 0 for a space, `{` or `}`, else 1.
    pub(crate) evidence: u8,
}

/// A `}`, `]` or `)` of a key, as a fill edit sees it (design 6.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Closer {
    /// Which token of the key it is.
    pub(crate) at: u32,
    /// The least number of typed tokens at which it closes something typed:
    /// one past what it closes, if that is in the key.
    pub(crate) after: u32,
}

/// The closers of a key, in its order. Braces pair with braces; `(` and `[`
/// pair with `)` and `]`, either with either, as in `(0, 1]`, and only inside
/// one brace group. A `)` or `]` with no partner in its group closes what is
/// outside the group. `\left` to `\right` is a group too, and the delimiter
/// of `\right` closes its `\left`; those of `\left` and `\middle` are no
/// brackets.
pub(crate) fn closers(key: &str) -> Box<[Closer]> {
    let mut found = Vec::new();
    // The formula and each open group: one past its `{`, and one past each of
    // its open `(` and `[`.
    let mut outer = (0, Vec::new());
    let mut groups: Vec<(u32, Vec<u32>)> = Vec::new();
    // Set for the token after `\left` or `\middle`, which is left out, and
    // after `\right`, with the `after` of its `\left`.
    let mut delimiter: Option<Option<u32>> = None;
    for (at, token) in (0_u32..).zip(key.split_terminator(SEPARATOR)) {
        if token == " " {
            continue;
        }
        if let Some(right) = delimiter.take() {
            if let (Some(after), ")" | "]") = (right, token) {
                found.push(Closer { at, after });
            }
            continue;
        }
        let group = groups.last_mut().unwrap_or(&mut outer);
        let after = match token {
            "\\middle" => {
                delimiter = Some(None);
                continue;
            }
            "\\right" => {
                delimiter = Some(Some(groups.pop().map_or(0, |group| group.0)));
                continue;
            }
            "{" | "\\left" => {
                if token != "{" {
                    delimiter = Some(None);
                }
                groups.push((at.saturating_add(1), Vec::new()));
                continue;
            }
            "(" | "[" => {
                group.1.push(at.saturating_add(1));
                continue;
            }
            "}" => groups.pop().map_or(0, |group| group.0),
            ")" | "]" => group.1.pop().unwrap_or(group.0),
            _ => continue,
        };
        found.push(Closer { at, after });
    }
    found.into_boxed_slice()
}

/// The tokens of a source. It holds formula text, so it has no `Debug`.
pub(crate) struct Keyed {
    /// The token texts, each followed by [`SEPARATOR`].
    pub(crate) key: String,
    /// The tokens in the key: white space in math mode and comments are not.
    pub(crate) tokens: Vec<KeyToken>,
    /// Whether it holds a `%` comment.
    pub(crate) comment: bool,
    /// Whether it holds a definition command.
    pub(crate) definition: bool,
}

impl Keyed {
    /// The evidence of all its tokens.
    pub(crate) fn evidence(&self) -> usize {
        evidence(&self.tokens)
    }
}

/// The evidence of a token list.
pub(crate) fn evidence(tokens: &[KeyToken]) -> usize {
    tokens.iter().map(|token| usize::from(token.evidence)).sum()
}

/// The grammar that says how to lex for a key: whether `%` is literal, and
/// whether white space counts. It is the memory's own, so a key never depends
/// on a request.
pub(crate) struct KeyGrammar(Option<Arc<Grammar>>);

impl KeyGrammar {
    pub(crate) fn new() -> Self {
        // Display, not inline: it also reads the display-only environments, so
        // text inside `align` is still seen as text. Without macros this
        // cannot fail; if it did, every token would be read as math.
        Self(Grammar::new(MathMode::Display, Strictness::default(), &[]).ok())
    }

    /// Lexes `source` from its start.
    pub(crate) fn lex(&self, source: &str) -> Keyed {
        let mut state = self.0.as_ref().map(Grammar::start);
        let mut keyed = Keyed {
            key: String::new(),
            tokens: Vec::new(),
            comment: false,
            definition: false,
        };
        let mut at = 0;
        loop {
            let literal = state.as_ref().is_some_and(GrammarState::lex_mode);
            let Some(token) = next_token(source, at, literal) else {
                break;
            };
            at = token.span.end as usize;
            // In text and in a literal argument, such as a URL.
            let spaces_count = literal
                || state
                    .as_ref()
                    .is_some_and(|state| state.mode() == Mode::Text);
            if let Some(state) = &mut state {
                // A refused token leaves the state as it was. Validity is the
                // request's business (design M7).
                let _ = state.feed(token.terminal());
            }
            let (text, end, evidence) = match token.kind {
                TokenKind::Space if spaces_count => (" ", token.span.end, 0),
                TokenKind::Space if space_is_read(&keyed.key, source, at) => {
                    (" ", token.span.end, 0)
                }
                TokenKind::Space => continue,
                TokenKind::Comment { .. } => {
                    keyed.comment = true;
                    continue;
                }
                // `KaTeX` reads every spelling of it as `\ `.
                TokenKind::ControlSpace => ("\\ ", token.span.end, 1),
                kind => {
                    let evidence = match kind {
                        TokenKind::ControlWord => 2,
                        TokenKind::BeginGroup | TokenKind::EndGroup => 0,
                        _ => 1,
                    };
                    keyed.definition |=
                        kind == TokenKind::ControlWord && DEFINITIONS.contains(&token.text);
                    // A source under 4 GiB, as `next_token` gives no token
                    // past that.
                    let length = u32::try_from(token.text.len()).unwrap_or(u32::MAX);
                    (
                        token.text,
                        token.span.start.saturating_add(length),
                        evidence,
                    )
                }
            };
            keyed.key.push_str(text);
            keyed.key.push(SEPARATOR);
            keyed.tokens.push(KeyToken {
                start: token.span.start,
                end,
                key_end: u32::try_from(keyed.key.len()).unwrap_or(u32::MAX),
                evidence,
            });
        }
        keyed
    }

    /// The ingest rules on a trimmed formula. A formula that breaks one is
    /// counted in `report` and gives `None`.
    pub(crate) fn screen(
        &self,
        formula: &str,
        max_bytes: usize,
        report: &mut Ingest,
    ) -> Option<Keyed> {
        if formula.len() > max_bytes {
            report.too_long += 1;
            return None;
        }
        let keyed = self.lex(formula);
        // Evidence comes last: a short formula with a comment counts as one
        // with a comment.
        if keyed.comment {
            report.comment += 1;
        } else if formula.contains(SEPARATOR) {
            report.too_short += 1;
        } else if keyed.definition {
            report.definition += 1;
        } else if keyed.evidence() < MIN_EVIDENCE {
            report.too_short += 1;
        } else {
            return Some(keyed);
        }
        None
    }
}

/// Whether white space that ends at `at`, after the tokens of `key`, changes
/// what `KaTeX` reads: after `\\` before `[`, or beside a group in `[...]`.
fn space_is_read(key: &str, source: &str, at: usize) -> bool {
    let before = key.split_terminator(SEPARATOR).next_back();
    let after = next_token(source, at, false).map(|token| token.text);
    matches!(
        (before, after),
        (Some("["), Some("{")) | (Some("}"), Some("]")) | (Some("\\\\"), Some("["))
    )
}

/// `formula` without the white space around it, as `KaTeX` counts white space.
/// A final control space stays, written `\ `: a newline kept there would have
/// inline recall refuse the record.
pub(crate) fn trim(formula: &str) -> Cow<'_, str> {
    const SPACE: [char; 4] = [' ', '\t', '\r', '\n'];
    let formula = formula.trim_start_matches(SPACE);
    let trimmed = formula.trim_end_matches(SPACE);
    let backslashes = trimmed.len() - trimmed.trim_end_matches('\\').len();
    if backslashes % 2 == 0 {
        return Cow::Borrowed(trimmed);
    }
    // The last backslash and the white space after it are one token.
    match formula
        .get(trimmed.len()..)
        .and_then(|rest| rest.chars().next())
    {
        Some(' ') => Cow::Borrowed(formula.get(..=trimmed.len()).unwrap_or(trimmed)),
        Some(_) => Cow::Owned(format!("{trimmed} ")),
        None => Cow::Borrowed(trimmed),
    }
}

#[cfg(test)]
mod tests {
    use super::{KeyGrammar, Keyed, evidence, trim};
    use crate::Ingest;

    fn lex(source: &str) -> Keyed {
        KeyGrammar::new().lex(source)
    }

    /// The key with `|` for the separator.
    fn key(source: &str) -> String {
        lex(source).key.replace('\u{1f}', "|")
    }

    #[test]
    fn math_white_space_is_dropped() {
        assert_eq!(key("x^2+y"), "x|^|2|+|y|");
        assert_eq!(key(" x^2 \t+\n y "), key("x^2+y"));
        assert_eq!(key("a\r\n+\r\nb"), key("a+b"));
    }

    #[test]
    fn white_space_that_katex_reads_is_kept() {
        assert_ne!(key("a\\\\ [2pt]"), key("a\\\\[2pt]"));
        assert_ne!(key("\\sqrt[ {[a]}]{x}"), key("\\sqrt[{[a]}]{x}"));
        assert_ne!(key("\\sqrt[{[a]} ]{x}"), key("\\sqrt[{[a]}]{x}"));
        assert_eq!(key("a + b"), key("a+b"));
        assert_eq!(key("\\sqrt[ 3 ]{ x }"), key("\\sqrt[3]{x}"));
    }

    #[test]
    fn text_white_space_is_one_token() {
        assert_eq!(key("\\text{a b}"), "\\text|{|a| |b|}|");
        assert_eq!(key("\\text{a \r\n  b}"), key("\\text{a b}"));
        assert_ne!(key("\\text{a b}"), key("\\text{ab}"));
        // Math inside text, and the math after it.
        assert_eq!(key("\\text{$x y$} z w"), key("\\text{$xy$}zw"));
    }

    #[test]
    fn text_is_seen_inside_display_environments() {
        let spaced = "\\begin{align} x &= \\text{a b} \\end{align}";
        let joined = "\\begin{align} x &= \\text{ab} \\end{align}";
        assert_ne!(key(spaced), key(joined));
    }

    #[test]
    fn a_control_word_has_no_space_after_it() {
        assert_eq!(key("\\alpha   b"), "\\alpha|b|");
        assert_eq!(key("\\alpha\nb"), key("\\alpha b"));
        let keyed = lex("\\alpha  b");
        let spans: Vec<_> = keyed.tokens.iter().map(|t| (t.start, t.end)).collect();
        assert_eq!(spans, [(0, 6), (8, 9)]);
        // `key_end` cuts the key after a token.
        let first = keyed.tokens[0].key_end as usize;
        assert_eq!(&keyed.key[..first], "\\alpha\u{1f}");
    }

    #[test]
    fn control_space_has_one_form() {
        for source in ["a\\ b", "a\\\tb", "a\\\nb", "a\\  \n b"] {
            assert_eq!(key(source), "a|\\ |b|", "{source:?}");
        }
        assert_ne!(key("a\\ b"), key("ab"));
    }

    #[test]
    fn keys_keep_case_and_spelling() {
        assert_ne!(key("X+y"), key("x+y"));
        assert_ne!(key("x^2"), key("x^{2}"));
    }

    #[test]
    fn verb_is_one_token() {
        assert_eq!(key("\\verb|a  b| c"), "\\verb|a  b||c|");
    }

    #[test]
    fn percent_in_a_url_is_no_comment() {
        let keyed = lex("\\url{a%b} c");
        assert!(!keyed.comment);
        assert_eq!(keyed.key.replace('\u{1f}', "|"), "\\url|{|a|%|b|}|c|");
        // White space there is part of the address.
        assert_ne!(key("\\url{a b}"), key("\\url{ab}"));
    }

    #[test]
    fn comments_are_reported_and_left_out() {
        let keyed = lex("a % note\n b");
        assert!(keyed.comment);
        assert_eq!(keyed.key.replace('\u{1f}', "|"), "a|b|");
        assert!(!lex("50\\%").comment);
    }

    #[test]
    fn astral_characters_and_combining_marks() {
        let keyed = lex("\u{1d465}\u{302}+e\u{301}");
        assert_eq!(keyed.tokens.len(), 3);
        assert_eq!(
            keyed.key.replace('\u{1f}', "|"),
            "\u{1d465}\u{302}|+|e\u{301}|"
        );
        // No normalisation.
        assert_ne!(key("e\u{301}"), key("\u{e9}"));
    }

    #[test]
    fn evidence_counts() {
        for (source, expected) in [
            ("", 0),
            ("\\alpha", 2),
            ("x^2", 3),
            ("x^{2}", 3),
            ("E = mc^2", 6),
            ("\\,", 1),
            ("\\ ", 1),
            ("\\text{a b}", 4),
        ] {
            assert_eq!(lex(source).evidence(), expected, "{source:?}");
        }
        let keyed = lex("\\frac{a}");
        assert_eq!(evidence(&keyed.tokens[..1]), 2);
    }

    #[test]
    fn definitions_are_found() {
        for name in super::DEFINITIONS {
            assert!(lex(&format!("x {name} y")).definition, "{name}");
        }
        assert!(!lex("\\define\\lett \\\\def").definition);
    }

    #[test]
    fn trimming_keeps_a_final_control_space() {
        assert_eq!(trim("  \t a b \r\n"), "a b");
        assert_eq!(trim("a\\ "), "a\\ ");
        assert_eq!(trim("a\\   \n"), "a\\ ");
        // Written as a space, whatever it was.
        for formula in ["a\\\n", "a\\\r\n", "a\\\t ", "  a\\\r"] {
            assert_eq!(trim(formula), "a\\ ", "{formula:?}");
        }
        assert_eq!(trim("a\\\\ "), "a\\\\");
        assert_eq!(trim("a\\"), "a\\");
        assert_eq!(trim("   "), "");
        // Only what KaTeX reads as white space.
        assert_eq!(trim("a\u{a0}"), "a\u{a0}");
    }

    #[test]
    fn each_ingest_rule_has_its_count() {
        let grammar = KeyGrammar::new();
        let screen = |formula: &str| {
            let mut report = Ingest::default();
            let kept = grammar.screen(formula, 20, &mut report).is_some();
            (kept, report)
        };
        let one = |set: fn(&mut Ingest)| {
            let mut report = Ingest::default();
            set(&mut report);
            (false, report)
        };
        assert_eq!(screen("E = mc^2"), (true, Ingest::default()));
        assert_eq!(screen("a+b+c+d+e+f+g+h+i+jk"), (true, Ingest::default()));
        assert_eq!(screen("a+b+c+d+e+f+g+h+i+jkl"), one(|r| r.too_long = 1));
        assert_eq!(screen("x^2"), one(|r| r.too_short = 1));
        assert_eq!(screen("\\alpha"), one(|r| r.too_short = 1));
        assert_eq!(screen(""), one(|r| r.too_short = 1));
        assert_eq!(screen("a + b % note"), one(|r| r.comment = 1));
        assert_eq!(screen("a+b+c+d\u{1f}"), one(|r| r.too_short = 1));
        assert_eq!(screen("\\def\\a{x+y+z}"), one(|r| r.definition = 1));
    }
}
