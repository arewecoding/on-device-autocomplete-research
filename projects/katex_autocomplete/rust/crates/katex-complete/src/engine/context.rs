//! The state at the replaced range and trigger detection (design section 5).

use std::sync::Arc;

use katex_catalog::{commands_with_prefix, environments};

use super::types::ContextKind;
use crate::grammar::view::{Position, Reader};
use crate::grammar::{Grammar, GrammarState, Macro};
use crate::{PositionEncoding, Span, Token, TokenKind, next_token};

/// Where a request stands. All offsets are bytes.
#[derive(Debug)]
pub(super) struct Site<'a> {
    /// The selection with its ends in order; empty is the cursor.
    pub(super) selection: Span,
    /// The cursor, or the end of the selection.
    pub(super) cursor: usize,
    /// The range that built-in candidates replace.
    pub(super) replace: Span,
    /// What stands there.
    pub(super) kind: ContextKind<'a>,
    /// Has read `source[..replace.start]`, with error recovery.
    pub(super) state: GrammarState,
    /// Whether nothing of `source[..replace.start]` was refused.
    pub(super) clean: bool,
    /// Whether a command refused there may still take what follows.
    pub(super) owned: bool,
}

/// Finds what stands at `selection`, which is in `encoding` units, or `None`
/// where the gate of section 5.2 is shut: then there are no built-in
/// candidates and no providers.
///
/// `macros` are the host's lists (the config's and the request's). Only their
/// names are read, to tell whether a word under the cursor goes on.
///
/// The trigger kind is not asked for: it changes what is listed, not where.
pub(super) fn locate<'a>(
    source: &'a str,
    selection: Span,
    encoding: PositionEncoding,
    grammar: &Arc<Grammar>,
    macros: [&[Macro]; 2],
) -> Option<Site<'a>> {
    let byte = |offset: u32| encoding.to_byte(source, offset as usize);
    let (a, b) = (byte(selection.start), byte(selection.end));
    let (start, cursor) = (a.min(b), a.max(b));
    let selection = span(start, cursor);
    let mut read = Read::start(grammar);
    // The cursor of a selection is its end, which the state at its start does
    // not see. The two prefixes are lexed alike up to their last token before
    // `start`, so that part is read once.
    if start < cursor {
        read.advance(&source[..cursor], start);
        let mut through = read.clone();
        through.advance(&source[..cursor], usize::MAX);
        if through.reader.in_comment_or_verb() {
            return None;
        }
    }
    read.advance(&source[..start], usize::MAX);
    let site = |replace, kind, reader: &Reader| Site {
        selection,
        cursor,
        replace,
        kind,
        state: reader.state().clone(),
        clean: reader.is_clean(),
        owned: reader.owns_what_follows(),
    };

    if start < cursor {
        // Row 1: a selected command word, or the letters after a `\`.
        let text = &source[start..cursor];
        let lone = read.word.filter(|w| w.kind == TokenKind::LoneBackslash);
        let command = match (text.strip_prefix('\\'), lone) {
            (Some(name), None) if is_name(name) => Some(start),
            (None, Some(lone)) if is_name(text) => Some(lone.span.start as usize),
            _ => None,
        };
        // A word before the range is not being typed: it is read.
        if let Some(word) = read.word {
            if command.is_none_or(|from| (word.span.start as usize) < from) {
                read.reader.feed(&word);
            }
        }
        if let Some(from) = command {
            let kind = ContextKind::Command {
                prefix: &source[from..cursor],
            };
            return open(&read.reader, true).then(|| site(span(from, cursor), kind, &read.reader));
        }
        // Row 2: any other selection.
        return open(&read.reader, false)
            .then(|| site(selection, ContextKind::Selection { text }, &read.reader));
    }

    // Row 3: the name of an environment.
    if let Some((from, end, refused)) = read.environment.name() {
        // The word itself may not stand there, as in text or after a `^`.
        if refused {
            return None;
        }
        let reader = Read::new(grammar, &source[..from]).reader;
        let kind = ContextKind::EnvironmentName {
            prefix: &source[from..cursor],
            end,
        };
        let replace = span(from, environment_end(source, from, cursor));
        return open(&reader, false).then(|| site(replace, kind, &reader));
    }

    // Rows 4 and 4a: a word that is being typed.
    if let Some(word) = read.word {
        let from = word.span.start as usize;
        let prefix = &source[from..cursor];
        let kind = if read.reader.state().position() == Position::Delimiter {
            ContextKind::Delimiter { prefix }
        } else {
            ContextKind::Command { prefix }
        };
        let end = word_end(source, from, cursor, read.reader.state(), macros);
        return open(&read.reader, true).then(|| site(span(from, end), kind, &read.reader));
    }

    // Rows 5 to 7: nothing is replaced.
    let state = read.reader.state();
    let kind = if state.position() == Position::Delimiter {
        ContextKind::Delimiter { prefix: "" }
    } else {
        match state.pending_script() {
            Some(operator) if script_may_go(&source[cursor..]) => ContextKind::Script { operator },
            _ => ContextKind::Other,
        }
    };
    open(&read.reader, false).then(|| site(selection, kind, &read.reader))
}

/// The gate. `replaces_word` says whether a word or name is being replaced:
/// if not, a digit typed next would still belong to an unfinished number.
fn open(reader: &Reader, replaces_word: bool) -> bool {
    let state = reader.state();
    !reader.in_comment_or_verb()
        && !matches!(
            state.position(),
            Position::Verbatim
                | Position::Color
                | Position::Size
                | Position::Number
                | Position::DefName
        )
        && (replaces_word || !state.in_number())
}

/// What reading a prefix of the source gives.
#[derive(Clone)]
struct Read<'a> {
    /// Has read the prefix, without [`word`](Self::word).
    reader: Reader,
    /// A control word or lone `\` that ends the prefix.
    word: Option<Token<'a>>,
    /// How much of `\begin{name` the prefix ends with.
    environment: Environment,
    /// Where the next token starts.
    at: usize,
}

impl<'a> Read<'a> {
    fn new(grammar: &Arc<Grammar>, prefix: &'a str) -> Self {
        let mut read = Self::start(grammar);
        read.advance(prefix, usize::MAX);
        read
    }

    /// Nothing read yet.
    fn start(grammar: &Arc<Grammar>) -> Self {
        Self {
            reader: Reader::new(grammar),
            word: None,
            environment: Environment::None,
            at: 0,
        }
    }

    /// Reads the tokens of `prefix` not read yet that end before `limit`.
    ///
    /// Such a token is the same in every prefix that reaches `limit`: the
    /// lexer looks no further than the character after it. So reading can go
    /// on in a prefix that differs from `limit` on.
    fn advance(&mut self, prefix: &'a str, limit: usize) {
        while let Some(token) = next_token(prefix, self.at, self.reader.state().lex_mode()) {
            let end = token.span.end as usize;
            if end >= limit {
                break;
            }
            self.at = end;
            self.environment = self.environment.after(&token, self.reader.state());
            let unfinished = match token.kind {
                TokenKind::LoneBackslash => true,
                // A space after the word would be part of its span.
                TokenKind::ControlWord => {
                    end == prefix.len() && token.text.len() == end - token.span.start as usize
                }
                _ => false,
            };
            if unfinished {
                self.word = Some(token);
                break;
            }
            self.reader.feed(&token);
        }
    }
}

/// How much of `\begin{name` or `\end{name` the last tokens are.
#[derive(Clone, Copy)]
enum Environment {
    None,
    /// `\begin` or `\end`.
    Command {
        end: bool,
        /// Whether the grammar refuses the word where it stands.
        refused: bool,
    },
    /// Its `{`, and letters or `*` from `from` on.
    Name {
        from: usize,
        end: bool,
        refused: bool,
    },
}

impl Environment {
    /// How much there is after `token`, which `state` is about to read.
    fn after(self, token: &Token<'_>, state: &GrammarState) -> Self {
        match (self, token.kind) {
            (_, TokenKind::ControlWord) if matches!(token.text, "\\begin" | "\\end") => {
                Self::Command {
                    end: token.text == "\\end",
                    refused: !state.permits(token.terminal()),
                }
            }
            (Self::Command { .. }, TokenKind::Space | TokenKind::Comment { terminated: true }) => {
                self
            }
            (Self::Command { end, refused }, TokenKind::BeginGroup) => Self::Name {
                from: token.span.end as usize,
                end,
                refused,
            },
            (Self::Name { .. }, TokenKind::Char) if is_environment_name(token.text) => self,
            _ => Self::None,
        }
    }

    /// Where the name begins, whether it is that of an `\end`, and whether
    /// its word was refused.
    fn name(self) -> Option<(usize, bool, bool)> {
        match self {
            Self::Name { from, end, refused } => Some((from, end, refused)),
            _ => None,
        }
    }
}

/// Whether `text` is the name of a control word, without its `\`.
fn is_name(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(is_name_byte)
}

fn is_name_byte(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || byte == b'@'
}

fn is_environment_byte(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || byte == b'*'
}

fn is_environment_name(text: &str) -> bool {
    text.bytes().all(is_environment_byte)
}

/// The end of the run of bytes matching `keep` that starts at `from`.
fn run_end(source: &str, from: usize, keep: fn(u8) -> bool) -> usize {
    let run = source.as_bytes()[from..].iter().take_while(|&&b| keep(b));
    from + run.count()
}

/// The end of the range that a word typed from `from` to `cursor` is replaced
/// in: past the letters after the cursor, if with them it is still a command
/// or the start of one (mid-word rule).
fn word_end(
    source: &str,
    from: usize,
    cursor: usize,
    state: &GrammarState,
    macros: [&[Macro]; 2],
) -> usize {
    let end = run_end(source, cursor, is_name_byte);
    if end == cursor {
        return cursor;
    }
    let word = &source[from..end];
    let goes_on = !commands_with_prefix(word).is_empty()
        // `KaTeX`'s parser reads these two itself, so no table has them.
        || ["\\begingroup", "\\endgroup"].iter().any(|n| n.starts_with(word))
        || macros.into_iter().flatten().any(|m| m.name.starts_with(word))
        || state.defined_names().iter().any(|d| d.name.starts_with(word));
    if goes_on { end } else { cursor }
}

/// The end of the range that an environment name typed from `from` to
/// `cursor` is replaced in: the letters after the cursor if with them it still
/// starts an environment's name, and then a `}` that follows.
fn environment_end(source: &str, from: usize, cursor: usize) -> usize {
    let mut end = run_end(source, cursor, is_environment_byte);
    let word = &source[from..end];
    if !environments().iter().any(|e| e.name.starts_with(word)) {
        end = cursor;
    }
    end + usize::from(source[end..].starts_with('}'))
}

/// Whether `{}` for a waiting `^` or `_` may stand before `after`: elsewhere
/// it would take the script from what it now applies to.
fn script_may_go(after: &str) -> bool {
    let after = after.trim_start_matches([' ', '\r', '\n', '\t']);
    next_token(after, 0, false).is_none_or(|token| match token.kind {
        TokenKind::EndGroup | TokenKind::Amp => true,
        TokenKind::ControlSymbol => token.text == "\\\\",
        TokenKind::ControlWord => matches!(token.text, "\\right" | "\\end" | "\\endgroup"),
        _ => false,
    })
}

fn span(start: usize, end: usize) -> Span {
    let offset = |byte| u32::try_from(byte).unwrap_or(u32::MAX);
    Span {
        start: offset(start),
        end: offset(end),
    }
}

#[cfg(test)]
mod tests {
    use super::{Read, Site, locate};
    use crate::engine::types::ContextKind;
    use crate::grammar::{Grammar, Macro, Strictness};
    use crate::{MathMode, PositionEncoding, Span};

    /// Marks the cursor, or the two ends of a selection.
    const CURSOR: char = '\u{2038}';

    fn grammar(macros: &[Macro]) -> std::sync::Arc<Grammar> {
        Grammar::new(MathMode::Display, Strictness::Default, macros)
            .unwrap_or_else(|e| panic!("{e}"))
    }

    /// The source without its marks, and the selection in bytes.
    fn unmark(marked: &str) -> (String, usize, usize) {
        let start = marked.find(CURSOR).unwrap_or_else(|| panic!("{marked}"));
        let end = marked.rfind(CURSOR).map_or(start, |end| {
            if end == start {
                start
            } else {
                end - CURSOR.len_utf8()
            }
        });
        (marked.replace(CURSOR, ""), start, end)
    }

    /// What `locate` says, as text: the kind, then the source with the
    /// replaced range in brackets.
    fn describe(source: &str, site: Option<Site<'_>>) -> String {
        let Some(site) = site else {
            return "shut".to_owned();
        };
        let kind = match site.kind {
            ContextKind::Command { prefix } => format!("command {prefix}"),
            ContextKind::EnvironmentName { prefix, end } => {
                format!("{} {prefix}", if end { "end" } else { "begin" })
            }
            ContextKind::Delimiter { prefix } => format!("delimiter {prefix}"),
            ContextKind::Script { operator } => format!("script {operator}"),
            ContextKind::Selection { text } => format!("selection {text}"),
            ContextKind::Other => "other".to_owned(),
        };
        let (from, to) = (site.replace.start as usize, site.replace.end as usize);
        format!(
            "{}: {}[{}]{}",
            kind.trim_end(),
            &source[..from],
            &source[from..to],
            &source[to..]
        )
    }

    fn found(marked: &str, encoding: PositionEncoding, macros: &[Macro]) -> String {
        let (source, start, end) = unmark(marked);
        let at = |byte| u32::try_from(encoding.from_byte(&source, byte)).unwrap_or(u32::MAX);
        let selection = Span {
            start: at(start),
            end: at(end),
        };
        let grammar = grammar(macros);
        let site = locate(&source, selection, encoding, &grammar, [macros, &[]]);
        if let Some(site) = &site {
            assert_eq!(site.selection.start as usize, start, "{marked}");
            assert_eq!(site.cursor, end, "{marked}");
            // The state is that of the text before the replaced range.
            let before = &source[..site.replace.start as usize];
            let mut read = Read::new(&grammar, before);
            if let Some(word) = read.word {
                read.reader.feed(&word);
            }
            assert_eq!(&site.state, read.reader.state(), "{marked}");
        }
        describe(&source, site)
    }

    #[track_caller]
    fn assert_found(cases: &[(&str, &str)]) {
        for &(marked, expected) in cases {
            for encoding in [PositionEncoding::Utf8, PositionEncoding::Utf16] {
                assert_eq!(found(marked, encoding, &[]), expected, "{marked}");
            }
        }
    }

    #[test]
    fn row_1_a_selected_command_word() {
        assert_found(&[
            ("x + \u{2038}\\al\u{2038} y", "command \\al: x + [\\al] y"),
            ("\\\u{2038}alpha\u{2038}", "command \\alpha: [\\alpha]"),
            ("\\\\\\\u{2038}sq\u{2038}", "command \\sq: \\\\[\\sq]"),
            (
                "\\left\u{2038}\\lan\u{2038}",
                "command \\lan: \\left[\\lan]",
            ),
            // After a row break these are no command.
            ("\\\\\u{2038}sq\u{2038}", "selection sq: \\\\[sq]"),
            ("\\\u{2038}\\sq\u{2038}", "selection \\sq: \\[\\sq]"),
            ("\\al\u{2038}pha\u{2038}", "selection pha: \\al[pha]"),
            // Not the letters of a name.
            ("\\\u{2038}{\u{2038}", "selection {: \\[{]"),
            // `@` is a letter in a name.
            ("\\\u{2038}a@b\u{2038}", "command \\a@b: [\\a@b]"),
        ]);
    }

    #[test]
    fn row_2_any_other_selection() {
        assert_found(&[
            ("a \u{2038}x+y\u{2038} b", "selection x+y: a [x+y] b"),
            ("\\alpha\u{2038}{x}\u{2038}", "selection {x}: \\alpha[{x}]"),
            ("\u{2038}\\al + 1\u{2038}", "selection \\al + 1: [\\al + 1]"),
            ("\\frac\u{2038}12\u{2038}", "selection 12: \\frac[12]"),
        ]);
        // A reversed selection is the same.
        let grammar = grammar(&[]);
        let reversed = Span { start: 3, end: 1 };
        let site = locate(
            "(x+y)",
            reversed,
            PositionEncoding::Utf8,
            &grammar,
            [&[], &[]],
        );
        assert_eq!(describe("(x+y)", site), "selection x+: ([x+]y)");
    }

    #[test]
    fn row_3_an_environment_name() {
        assert_found(&[
            ("\\begin{\u{2038}", "begin: \\begin{[]"),
            ("\\begin{al\u{2038}", "begin al: \\begin{[al]"),
            ("\\begin {align*\u{2038}", "begin align*: \\begin {[align*]"),
            (
                "\\begin{aligned} a \\end{\u{2038}",
                "end: \\begin{aligned} a \\end{[]",
            ),
            // The name goes on after the cursor, and takes its brace.
            ("\\begin{al\u{2038}igned}", "begin al: \\begin{[aligned}]"),
            ("\\begin{\u{2038}} x", "begin: \\begin{[}] x"),
            ("\\begin{al\u{2038}} x", "begin al: \\begin{[al}] x"),
            ("\\begin{al\u{2038}x} y", "begin al: \\begin{[al]x} y"),
            (
                "\\begin{al\u{2038} x \\end{aligned}",
                "begin al: \\begin{[al] x \\end{aligned}",
            ),
            // A comment, and space after it, may stand before the brace.
            ("\\begin%c\n{al\u{2038}", "begin al: \\begin%c\n{[al]"),
            ("\\begin%c\n {al\u{2038}", "begin al: \\begin%c\n {[al]"),
            // Not a name.
            ("\\begin{a1\u{2038}", "other: \\begin{a1[]"),
            ("\\\\begin{al\u{2038}", "other: \\\\begin{al[]"),
        ]);
    }

    #[test]
    fn row_4_a_command_being_typed() {
        assert_found(&[
            ("\\al\u{2038}", "command \\al: [\\al]"),
            ("\u{1d465} + \\\u{2038}", "command \\: \u{1d465} + [\\]"),
            ("\\left\u{2038}", "command \\left: [\\left]"),
            ("x^\\sq\u{2038}", "command \\sq: x^[\\sq]"),
            ("\\\\\\sq\u{2038}", "command \\sq: \\\\[\\sq]"),
            ("\\text{\\a\u{2038}} b", "command \\a: \\text{[\\a]} b"),
            ("\\begin\\al\u{2038}", "command \\al: \\begin[\\al]"),
            // A row break, and a word that has ended.
            ("\\\\sq\u{2038}", "other: \\\\sq[]"),
            ("\\frac \u{2038}", "other: \\frac []"),
        ]);
    }

    #[test]
    fn row_4a_a_command_where_a_delimiter_belongs() {
        assert_found(&[
            ("\\left\\lan\u{2038}", "delimiter \\lan: \\left[\\lan]"),
            (
                "\\left( x \\middle \\\u{2038}",
                "delimiter \\: \\left( x \\middle [\\]",
            ),
            ("\\big\\l\u{2038}ang x", "delimiter \\l: \\big[\\lang] x"),
        ]);
    }

    #[test]
    fn row_5_a_delimiter_with_nothing_typed() {
        assert_found(&[
            ("\\left \u{2038}", "delimiter: \\left []"),
            ("\\big \u{2038} x", "delimiter: \\big [] x"),
            (
                "\\left( x \\middle\u{2038}",
                "command \\middle: \\left( x [\\middle]",
            ),
        ]);
    }

    #[test]
    fn row_6_a_waiting_script() {
        assert_found(&[
            ("a_\u{2038}", "script _: a_[]"),
            ("x^\u{2038}  ", "script ^: x^[]  "),
            ("{x^\u{2038} }", "script ^: {x^[] }"),
            (
                "\\left( x^\u{2038}\\right)",
                "script ^: \\left( x^[]\\right)",
            ),
            (
                "\\begin{matrix} x^\u{2038} & 1 \\end{matrix}",
                "script ^: \\begin{matrix} x^[] & 1 \\end{matrix}",
            ),
            (
                "\\begin{matrix} x^\u{2038}\\\\ 1 \\end{matrix}",
                "script ^: \\begin{matrix} x^[]\\\\ 1 \\end{matrix}",
            ),
            (
                "\\begin{matrix} x^\u{2038}\\end{matrix}",
                "script ^: \\begin{matrix} x^[]\\end{matrix}",
            ),
            (
                "\\begingroup x^\u{2038}\\endgroup",
                "script ^: \\begingroup x^[]\\endgroup",
            ),
            // `{}` would take the script from what follows.
            ("x^\u{2038}2", "other: x^[]2"),
            ("x_\u{2038}\\alpha", "other: x_[]\\alpha"),
            ("x^\u{2038}\\rightarrow", "other: x^[]\\rightarrow"),
        ]);
    }

    #[test]
    fn row_7_anything_else() {
        assert_found(&[
            ("\u{2038}", "other: []"),
            ("sin\u{2038}", "other: sin[]"),
            ("\\frac{a\u{2038}", "other: \\frac{a[]"),
            ("x^{\u{2038}", "other: x^{[]"),
            // Inside a control symbol there is no word.
            ("a \\{\u{2038}", "other: a \\{[]"),
        ]);
    }

    #[test]
    fn the_mid_word_rule() {
        assert_found(&[
            ("\\al\u{2038}pha + 1", "command \\al: [\\alpha] + 1"),
            ("\\\u{2038}alpha", "command \\: [\\alpha]"),
            ("\\fr\u{2038}a{1}", "command \\fr: [\\fra]{1}"),
            ("\\beg\u{2038}ingroup", "command \\beg: [\\begingroup]"),
            // No command starts like that, so the letters stay.
            ("\\al\u{2038}x", "command \\al: [\\al]x"),
            ("\\frac\u{2038}ab", "command \\frac: [\\frac]ab"),
            // Names that the formula defines count.
            (
                "\\def\\qqzz{x} \\qq\u{2038}zz",
                "command \\qq: \\def\\qqzz{x} [\\qqzz]",
            ),
        ]);
        // And so do the host's.
        let host = [Macro::new("\\qqzz", "x")];
        let utf8 = PositionEncoding::Utf8;
        assert_eq!(
            found("\\qq\u{2038}zz", utf8, &host),
            "command \\qq: [\\qqzz]"
        );
        assert_eq!(found("\\qq\u{2038}zz", utf8, &[]), "command \\qq: [\\qq]zz");
    }

    #[test]
    fn gate_in_a_comment_or_verb() {
        assert_found(&[
            ("x % \\al\u{2038}", "shut"),
            ("% \\begin{al\u{2038}", "shut"),
            ("% \u{2038}ab\u{2038}", "shut"),
            ("\\verb|\\al\u{2038}|", "shut"),
            ("\\verb\u{2038}", "shut"),
            ("% a\n\\al\u{2038}", "command \\al: % a\n[\\al]"),
        ]);
    }

    #[test]
    fn gate_at_the_end_of_a_selection() {
        assert_found(&[
            ("x\u{2038} + y % z\u{2038}", "shut"),
            ("\u{2038}a % b\u{2038}", "shut"),
            ("\\alpha\u{2038} % c\u{2038}", "shut"),
            ("\u{2038}a \\verb|x\u{2038}|", "shut"),
            // The comment has ended, or not begun.
            ("\u{2038}a % b\n\u{2038}", "selection a % b: [a % b\n]"),
            ("\u{2038}a \u{2038}% b", "selection a: [a ]% b"),
        ]);
    }

    #[test]
    fn gate_in_verbatim_text() {
        assert_found(&[
            ("\\url{\\al\u{2038}", "shut"),
            ("\\url{a%\\al\u{2038}", "shut"),
            ("\\def\\a{\\begin{al\u{2038}", "shut"),
            ("\\href{\u{2038}x\u{2038}}{y}", "shut"),
        ]);
    }

    #[test]
    fn gate_in_a_colour() {
        assert_found(&[
            ("\\color{\\al\u{2038}", "shut"),
            ("\\textcolor{re\u{2038}", "shut"),
            ("\\color{\u{2038}red\u{2038}}", "shut"),
        ]);
    }

    #[test]
    fn gate_in_a_size() {
        assert_found(&[("\\kern1\u{2038}", "shut"), ("\\rule{\\al\u{2038}", "shut")]);
    }

    #[test]
    fn gate_in_a_number() {
        assert_found(&[
            ("\\char\u{2038}", "command \\char: [\\char]"),
            ("\\char \u{2038}", "shut"),
            ("\\char\\al\u{2038}", "shut"),
            // A digit would still belong to the number, a command not.
            ("\\char6\u{2038}", "shut"),
            ("\\char\"4\u{2038}1\u{2038}", "shut"),
            ("\\char65\\al\u{2038}", "command \\al: \\char65[\\al]"),
        ]);
    }

    #[test]
    fn gate_at_a_definitions_name() {
        assert_found(&[
            ("\\def\\al\u{2038}", "shut"),
            ("\\newcommand{\\al\u{2038}", "shut"),
            ("\\gdef \u{2038}", "shut"),
        ]);
    }

    /// A selection reads the common part of its two prefixes once. Each must
    /// still be read as if it were read alone.
    #[test]
    fn a_shared_read_is_that_of_each_prefix() {
        let sources = [
            "a % b\n\\alpha{x}% c",
            "\\verb|a b| \\verb*x\n\\verb|y",
            "\\url{a%b}\\begin {align*} x \\\\ \\end{align*}",
            "\\al pha\\ \n \\a@b e\u{301}\u{302}{}}^_",
            "\\def\\a#1{#1}\\a{x}\\left( \\frac{1}\\right) \\",
        ];
        let grammar = grammar(&[]);
        let all = |read: &Read<'_>| {
            format!(
                "{:?} {} {} {} {:?} {:?} {}",
                read.reader.state(),
                read.reader.in_comment_or_verb(),
                read.reader.is_clean(),
                read.reader.owns_what_follows(),
                read.word,
                read.environment.name(),
                read.at,
            )
        };
        for source in sources {
            let ends: Vec<usize> = (0..=source.len())
                .filter(|&at| source.is_char_boundary(at))
                .collect();
            for (i, &start) in ends.iter().enumerate() {
                for &cursor in &ends[i + 1..] {
                    let mut read = Read::start(&grammar);
                    read.advance(&source[..cursor], start);
                    let mut through = read.clone();
                    through.advance(&source[..cursor], usize::MAX);
                    read.advance(&source[..start], usize::MAX);
                    let alone = Read::new(&grammar, &source[..start]);
                    assert_eq!(all(&read), all(&alone), "{source:?} {start}");
                    let alone = Read::new(&grammar, &source[..cursor]);
                    assert_eq!(all(&through), all(&alone), "{source:?} {start} {cursor}");
                }
            }
        }
    }

    #[test]
    fn positions_are_converted_from_utf16() {
        // Two bytes and one unit, then four bytes and two units.
        let source = "\u{e9}\u{1d465} \\al";
        let grammar = grammar(&[]);
        let at = |start, end, encoding| {
            let selection = Span { start, end };
            let site = locate(source, selection, encoding, &grammar, [&[], &[]]);
            site.map(|s| (s.cursor, s.replace.start, s.replace.end))
        };
        let utf16 = PositionEncoding::Utf16;
        assert_eq!(at(7, 7, utf16), Some((10, 7, 10)));
        assert_eq!(at(99, 99, utf16), Some((10, 7, 10)));
        // Between the surrogates rounds down.
        assert_eq!(at(2, 2, utf16), Some((2, 2, 2)));
        assert_eq!(at(10, 10, PositionEncoding::Utf8), Some((10, 7, 10)));
        // A selection of the astral character.
        assert_eq!(at(3, 1, utf16), Some((6, 2, 6)));
    }
}
