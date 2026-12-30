//! Closers, script braces and the selection wrap (design sections 6.3 and 6.5).
//!
//! Where a request stands decides which of the three there is, so at most one
//! is listed. Each is validated before it is returned, and their edits are in
//! bytes.

use super::context::Site;
use super::rank;
use super::types::{
    Candidate, CandidateKind, CandidateSource, ContextKind, TabStop, TextEdit, TriggerKind,
};
use super::validate::{Shape, Validator};
use crate::grammar::{GrammarState, OpenConstruct};
use crate::{Span, Terminal, Token, TokenKind, next_token};

/// The most bytes of a selection that is wrapped. The wrap reads it token by
/// token and then twice more to validate it, which for a few thousand bytes
/// is past the time a whole request may take (design section 10).
const MAX_WRAP: usize = 1024;

/// What this module offers at a site.
#[derive(Debug, Default)]
pub(super) struct Structure {
    /// The candidate that goes into the list, to be merged by score: the `{}`
    /// of a script, the `(sel)` wrap, or the closer where section 6.5 lists
    /// it. It counts against `max_candidates`.
    pub(super) listed: Option<Candidate>,
    /// The `close` field of the response: the closer of the innermost open
    /// construct, listed or not.
    pub(super) close: Option<Candidate>,
}

/// The structural candidates at `site`, which [`locate`](super::context::locate)
/// found; `check` is the validator of its range. Edit ranges and tab stops are
/// in bytes.
pub(super) fn candidates(
    site: &Site<'_>,
    check: &Validator<'_>,
    trigger: TriggerKind,
) -> Structure {
    match site.kind {
        ContextKind::Script { operator } => Structure {
            listed: script(site, check, operator),
            close: None,
        },
        ContextKind::Selection { text } => Structure {
            listed: wrap(site, check, text),
            close: None,
        },
        ContextKind::Command { prefix } | ContextKind::Delimiter { prefix } => {
            closing(site, check, prefix, trigger)
        }
        ContextKind::Other => closing(site, check, "", trigger),
        // A closer of `\begin{` is never shown in a name position.
        ContextKind::EnvironmentName { .. } => Structure::default(),
    }
}

/// `{}` for a `^` or `_` that waits. The operator is left as it is.
fn script(site: &Site<'_>, check: &Validator<'_>, operator: char) -> Option<Candidate> {
    if !check.accepts("{}") {
        return None;
    }
    let detail = if operator == '^' {
        "superscript"
    } else {
        "subscript"
    };
    Some(Candidate {
        tab_stops: vec![stop(1, 1)],
        ..candidate(
            CandidateKind::Script,
            site.replace,
            "{}".to_owned(),
            rank::SCRIPT_BRACES,
            detail,
        )
    })
}

/// `(sel)`, for a selection that opens and closes nothing.
fn wrap(site: &Site<'_>, check: &Validator<'_>, text: &str) -> Option<Candidate> {
    let new_text = format!("({text})");
    // The selection is the shape to give way to: after `(\sum)` a `\limits`
    // is refused, which the validator's baseline, without the sum, refuses too.
    let fits = text.len() <= MAX_WRAP
        && stands_alone(&site.state, check.source(), site.replace, text)
        && check.choose_shape(&new_text, text) == Some(Shape::Larger);
    fits.then(|| Candidate {
        label: "(sel)".to_owned(),
        // The replaced text, so that a client's filter keeps the item.
        filter_text: text.to_owned(),
        ..candidate(
            CandidateKind::Wrap,
            site.replace,
            new_text,
            rank::SELECTION_WRAP,
            "parentheses",
        )
    })
}

/// Whether the selection is whole tokens, the `(` before it would be an atom
/// of a list, and reading it leaves the same constructs open as before, none of
/// them ended on the way.
fn stands_alone(state: &GrammarState, source: &str, replace: Span, text: &str) -> bool {
    let before = &source[..replace.start as usize];
    let after = &source[replace.end as usize..];
    // A selection of nothing but space, or one that starts with a script,
    // which would then be that of the `(`.
    if first_token(text).is_none_or(|t| matches!(t.text, "^" | "_" | "'"))
        // A `\` or a control word that the selection cuts in two.
        || odd_backslashes(before)
        || (text.starts_with(is_letter) && ends_in_control_word(before))
        || (after.starts_with(is_letter) && ends_in_control_word(text))
    {
        return false;
    }
    let open = open_arguments(state);
    // Where a command or a script waits, the `(` would be all that it takes,
    // as in `\sqrt([3]){x}`.
    let mut read = state.clone();
    if first_token("(").is_none_or(|t| read.feed(t.terminal()).is_err())
        || open_arguments(&read) != open
    {
        return false;
    }
    let mut read = state.clone();
    let mut at = 0;
    while let Some(token) = next_token(text, at, read.lex_mode()) {
        at = token.span.end as usize;
        if read.feed(token.terminal()).is_err()
            || may_close(&token) && read.open_constructs().count() < open.len()
        {
            return false;
        }
    }
    // The count alone does not see an argument list, as in `a}{b` between two
    // arguments.
    open_arguments(&read) == open
}

/// Whether `token` may end a construct that was open before it, where none
/// waits for an argument: a space or an ordinary character cannot. Counting the
/// constructs takes as long as they are deep, too long for every token.
fn may_close(token: &Token<'_>) -> bool {
    match token.kind {
        TokenKind::Space | TokenKind::Comment { .. } => false,
        TokenKind::Char => matches!(token.text, "]" | "$"),
        _ => true,
    }
}

/// The open constructs without their places in an environment, which a
/// selection may move.
fn open_arguments(state: &GrammarState) -> Vec<(Option<String>, Option<u8>)> {
    state
        .open_constructs()
        .map(|open| (open.command, open.argument))
        .collect()
}

/// The first token of `text` that is neither a space nor a comment.
fn first_token(text: &str) -> Option<Token<'_>> {
    let mut at = 0;
    loop {
        let token = next_token(text, at, false)?;
        if !matches!(token.kind, TokenKind::Space | TokenKind::Comment { .. }) {
            return Some(token);
        }
        at = token.span.end as usize;
    }
}

/// The closer of the innermost open construct, where `prefix` is the word
/// being typed, or empty.
fn closing(
    site: &Site<'_>,
    check: &Validator<'_>,
    prefix: &str,
    trigger: TriggerKind,
) -> Structure {
    let Some(close) = closer(site, check, prefix) else {
        return Structure::default();
    };
    let listed = if prefix.is_empty() {
        trigger == TriggerKind::Invoked
    } else {
        // The `\` and two letters. After less, Enter would close the construct
        // while another command is being typed.
        prefix.len() >= 3
    };
    Structure {
        listed: listed.then(|| close.clone()),
        close: Some(close),
    }
}

/// The first step of the state's closers, if it may be offered and `prefix`
/// starts it, with the braced arguments that are still needed.
fn closer(site: &Site<'_>, check: &Validator<'_>, prefix: &str) -> Option<Candidate> {
    // The state is that past a refused command, which may own what is open.
    if site.owned {
        return None;
    }
    let source = check.source();
    let step = site.state.first_closer()?;
    let offered = ["}", "]", "\\right", "\\end", "\\)", "$"]
        .iter()
        .any(|start| step.starts_with(start));
    // The whole word under the cursor is replaced, so all of it must be the
    // start of the closer's command: not so in `\ri‸ghtarrow`.
    let word = &source[site.replace.start as usize..site.replace.end as usize];
    if !offered || !(prefix.is_empty() || command_of(&step).starts_with(word)) {
        return None;
    }
    let after = &source[site.replace.end as usize..];
    // The `\` makes one token with what follows, as in `\\`, `\}` or `\end`,
    // and the closer would take it out of that.
    if word == "\\" && !after.is_empty() && !after.starts_with([' ', '\r', '\n', '\t']) {
        return None;
    }
    if !word.is_empty() && has_argument(&site.state, &step, word, after) {
        return None;
    }
    // To `KaTeX` a second `]` is an ordinary character, so the validator
    // would not refuse it.
    if step == "]" && has_closing_bracket(after) {
        return None;
    }
    // A `{` that follows is taken to be the next argument.
    let needed = if step == "}" && !after.trim_start().starts_with('{') {
        missing_arguments(&site.state)
    } else {
        0
    };
    // With the arguments first, then without.
    for arguments in (needed > 0).then_some(needed).into_iter().chain([0]) {
        let mut text = step.clone();
        let mut stops = Vec::new();
        for index in 1..=arguments {
            stops.push(stop(index, text.len() + 1));
            text.push_str("{}");
        }
        let label = text.clone();
        if ends_in_control_word(&text) && after.starts_with(is_letter) {
            text.push(' ');
        }
        if !check.accepts(&text) {
            continue;
        }
        let score = if prefix.is_empty() {
            rank::CLOSER_INVOKED
        } else {
            rank::CLOSER_TYPED
        };
        return Some(Candidate {
            filter_text: label.clone(),
            label,
            tab_stops: stops,
            ..candidate(CandidateKind::Closer, site.replace, text, score, "close")
        });
    }
    None
}

/// Whether `after` already has what the closer's command takes, which the
/// whole closer would write a second time, as in `\right]]`. `word` is what
/// the closer replaces.
fn has_argument(state: &GrammarState, step: &str, word: &str, after: &str) -> bool {
    let Some(next) = first_token(after) else {
        return false;
    };
    if step.starts_with("\\end{") {
        return next.text == "{";
    }
    let Some(mate) = step.strip_prefix("\\right") else {
        return false;
    };
    // The mate is there, as when an editor has paired it. After the whole of
    // `\right`, any delimiter is its own.
    if next.text == mate.trim_start() {
        return true;
    }
    let mut read = state.clone();
    word == "\\right"
        && first_token(word).is_some_and(|t| read.feed(t.terminal()).is_ok())
        && read.permits(next.terminal())
}

/// Whether the group at the start of `after` has a `]` of its own.
fn has_closing_bracket(after: &str) -> bool {
    let mut depth = 0_usize;
    let mut at = 0;
    while let Some(token) = next_token(after, at, false) {
        at = token.span.end as usize;
        match token.kind {
            TokenKind::BeginGroup => depth += 1,
            TokenKind::EndGroup if depth == 0 => break,
            TokenKind::EndGroup => depth -= 1,
            _ if depth == 0 && token.text == "]" => return true,
            _ => {}
        }
    }
    false
}

/// The control sequence that a closer starts with, or nothing for `}`, `]` and
/// `$`.
fn command_of(closer: &str) -> &str {
    let Some(name) = closer.strip_prefix('\\') else {
        return "";
    };
    let letters = name.len() - name.trim_start_matches(is_letter).len();
    // `\)` has a symbol for its name.
    closer.get(..1 + letters.max(1)).unwrap_or(closer)
}

/// How many braced arguments the command still needs once a `}` ends the one
/// being typed. Zero where the `}` ends a group that is no argument.
fn missing_arguments(state: &GrammarState) -> u8 {
    let innermost = |state: &GrammarState| state.open_constructs().next();
    let Some(inner) = innermost(state) else {
        return 0;
    };
    // The braces of a `\mathchoice` argument are a group of their own, and the
    // command is what is left open around it.
    let group = inner.command.is_none() && inner.argument.is_none();
    let mut read = state.clone();
    if !(group || inner.argument.is_some()) || read.feed(Terminal::EndGroup).is_err() {
        return 0;
    }
    let outer = if group { innermost(&read) } else { Some(inner) };
    let Some(OpenConstruct {
        command: Some(command),
        argument: Some(_),
        ..
    }) = outer
    else {
        return 0;
    };
    let mut count = 0;
    // A list that the command stands in is closed by a `}` first, so where a
    // `{` comes next it is for the command. No command takes more than nine.
    while count < 9
        && innermost(&read).is_some_and(|open| open.command.as_deref() == Some(&*command))
        && read.first_closer().is_some_and(|s| s == "{")
        && read.feed(Terminal::BeginGroup).is_ok()
        && read.feed(Terminal::EndGroup).is_ok()
    {
        count += 1;
    }
    count
}

/// A candidate labelled with its new text, with no tab stops.
fn candidate(
    kind: CandidateKind,
    range: Span,
    new_text: String,
    score: f32,
    detail: &str,
) -> Candidate {
    Candidate {
        label: new_text.clone(),
        // Nothing is replaced, or the caller says what is.
        filter_text: String::new(),
        kind,
        source: CandidateSource::Structure,
        edit: TextEdit { range, new_text },
        tab_stops: Vec::new(),
        score,
        detail: detail.to_owned(),
        data: None,
    }
}

/// An empty tab stop at byte `at` of the new text.
fn stop(index: u8, at: usize) -> TabStop {
    let at = u32::try_from(at).unwrap_or(u32::MAX);
    TabStop::new(index, Span { start: at, end: at })
}

/// A character of a control word.
fn is_letter(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '@'
}

/// Whether `text` ends in a `\` that takes what follows it.
fn odd_backslashes(text: &str) -> bool {
    (text.len() - text.trim_end_matches('\\').len()) % 2 == 1
}

/// Whether a letter written after `text` would become part of its last word.
fn ends_in_control_word(text: &str) -> bool {
    let stem = text.trim_end_matches(is_letter);
    stem.len() < text.len() && odd_backslashes(stem)
}

#[cfg(test)]
mod tests {
    use super::{Structure, candidates};
    use crate::engine::context::locate;
    use crate::engine::types::{Candidate, CandidateKind, CandidateSource, TriggerKind};
    use crate::engine::validate::Validator;
    use crate::grammar::{Grammar, Macro, Strictness};
    use crate::{MathMode, PositionEncoding, Span};

    /// Marks the cursor, or the two ends of a selection.
    const CURSOR: char = '\u{2038}';

    fn offered(marked: &str, trigger: TriggerKind, macros: &[Macro]) -> (String, Structure) {
        let start = marked.find(CURSOR).unwrap_or_else(|| panic!("{marked}"));
        let last = marked.rfind(CURSOR).unwrap_or(start);
        let end = if last == start {
            start
        } else {
            last - CURSOR.len_utf8()
        };
        let source = marked.replace(CURSOR, "");
        let at = |byte| u32::try_from(byte).unwrap_or_else(|e| panic!("{e}"));
        let selection = Span {
            start: at(start),
            end: at(end),
        };
        let grammar = Grammar::new(MathMode::Display, Strictness::Default, macros)
            .unwrap_or_else(|e| panic!("{e}"));
        let site = locate(
            &source,
            selection,
            PositionEncoding::Utf8,
            &grammar,
            [macros, &[]],
        );
        let found = site.map_or_else(Structure::default, |site| {
            let check = Validator::new(&site.state, &source, site.replace);
            candidates(&site, &check.unwrap_or_else(|| panic!("{marked}")), trigger)
        });
        (source, found)
    }

    /// The replaced text in brackets and then the new text, each tab stop as
    /// `‸`.
    fn show(source: &str, candidate: &Candidate) -> String {
        let range = candidate.edit.range;
        let replaced = &source[range.start as usize..range.end as usize];
        let mut text = candidate.edit.new_text.clone();
        for stop in candidate.tab_stops.iter().rev() {
            text.insert(stop.range.start as usize, CURSOR);
        }
        format!("[{replaced}]{text}")
    }

    /// The listed candidate and the close slot, as typed.
    #[track_caller]
    fn assert_offered(marked: &str, listed: Option<&str>, close: Option<&str>) {
        let (source, found) = offered(marked, TriggerKind::Automatic, &[]);
        let shown = |c: Option<Candidate>| c.map(|c| show(&source, &c));
        assert_eq!(shown(found.listed).as_deref(), listed, "{marked}");
        assert_eq!(shown(found.close).as_deref(), close, "{marked}");
    }

    #[track_caller]
    fn assert_close(cases: &[(&str, Option<&str>)]) {
        for &(marked, close) in cases {
            assert_offered(marked, None, close);
        }
    }

    #[test]
    fn a_waiting_script_gets_braces() {
        for marked in [
            "a_\u{2038}",
            "x^\u{2038}",
            "\\sum^\u{2038}",
            "{x_ \u{2038}}",
        ] {
            assert_offered(marked, Some("[]{\u{2038}}"), None);
        }
        let (_, found) = offered("a_\u{2038}", TriggerKind::Automatic, &[]);
        let listed = found.listed.unwrap_or_else(|| panic!("no braces"));
        assert_eq!(listed.edit.range, Span { start: 2, end: 2 });
        assert_eq!(listed.edit.new_text, "{}");
        assert_eq!(listed.label, "{}");
        assert_eq!(listed.kind, CandidateKind::Script);
        assert_eq!(listed.source, CandidateSource::Structure);
        assert!((listed.score - 0.95).abs() < 1e-6);
        // It would change what `^` applies to.
        assert_offered("x^\u{2038}2", None, None);
        assert_offered("x\u{2038}", None, None);
    }

    #[test]
    fn a_selection_is_wrapped() {
        for (marked, listed) in [
            ("\u{2038}x+y\u{2038}", "[x+y](x+y)"),
            (
                "a + \u{2038}\\frac{b}{c}\u{2038} d",
                "[\\frac{b}{c}](\\frac{b}{c})",
            ),
            ("{\u{2038}x^2\u{2038}}", "[x^2](x^2)"),
            ("\\frac{\u{2038}a\u{2038}}{b}", "[a](a)"),
            (
                "\u{2038}\\left. a \\right|\u{2038}",
                "[\\left. a \\right|](\\left. a \\right|)",
            ),
        ] {
            assert_offered(marked, Some(listed), None);
        }
        let (_, found) = offered("\u{2038}x+y\u{2038}", TriggerKind::Automatic, &[]);
        let listed = found.listed.unwrap_or_else(|| panic!("no wrap"));
        assert_eq!(listed.label, "(sel)");
        assert_eq!(listed.filter_text, "x+y");
        assert_eq!(listed.kind, CandidateKind::Wrap);
        assert!((listed.score - 0.68).abs() < 1e-6);
    }

    #[test]
    fn a_selection_that_opens_or_closes_something_is_not_wrapped() {
        for marked in [
            // Opens, or closes.
            "\u{2038}{a\u{2038}}",
            "{\u{2038}a}\u{2038}",
            "\u{2038}\\left( a\u{2038} \\right)",
            "\u{2038}\\frac{a}\u{2038}{b}",
            // As much as it closes.
            "{a\u{2038}}{\u{2038}b}",
            "\\frac{a\u{2038}}{\u{2038}b}",
            "\\sqrt[\u{2038}a]\u{2038}{b}",
            "\\left\u{2038}(\u{2038} x \\right)",
            // Takes what was waiting.
            "x^\u{2038}2\u{2038}",
            "\\frac\u{2038}a\u{2038}b",
            // Cuts a token.
            "\\al\u{2038}pha\u{2038} + 1",
            "\\\u{2038}{a\u{2038}",
            "\u{2038}a\\\u{2038}\\ b",
            "\u{2038}\\al\u{2038}pha",
            // The result would not render.
            "\\sum\u{2038}\\limits\u{2038}",
            "\u{2038}\\sum_{i}\u{2038}\\limits^{n}",
            // The comment would take the `)`.
            "\u{2038}a %b\u{2038}",
            // Cuts a command whose first part is one too.
            "\u{2038}\\in\u{2038}t",
            "\\in\u{2038}t x\u{2038}",
            "\u{2038}x \\in\u{2038}t",
            // The `\` before it would make `\(` with the parenthesis.
            "\\text{\\\u{2038},\u{2038}",
            // The `(` would be the argument that is waited for.
            "\\sqrt\u{2038}[3]\u{2038}{x}",
            "\\xrightarrow\u{2038}[a]\u{2038}{b}",
            "x^\u{2038}{a}\u{2038}",
            // Nothing to put in parentheses, or a script that would move.
            "\\frac\u{2038} \u{2038}{a}{b}",
            "x\u{2038} \u{2038}y",
            "x\u{2038}^2\u{2038}",
            "x\u{2038} _2\u{2038}",
            "x\u{2038}'\u{2038}",
        ] {
            let (_, found) = offered(marked, TriggerKind::Invoked, &[]);
            let wrapped = found.listed.filter(|c| c.kind == CandidateKind::Wrap);
            assert_eq!(wrapped, None, "{marked}");
        }
    }

    #[test]
    fn a_very_long_selection_is_not_wrapped() {
        for (length, wrapped) in [(1024, true), (1025, false)] {
            let marked = format!("\u{2038}{}\u{2038}", "x".repeat(length));
            let (_, found) = offered(&marked, TriggerKind::Automatic, &[]);
            assert_eq!(found.listed.is_some(), wrapped, "{length}");
        }
    }

    #[test]
    fn the_closer_is_the_first_step_of_the_closers() {
        assert_close(&[
            ("{a\u{2038}", Some("[]}")),
            ("x^{a\u{2038}", Some("[]}")),
            ("\\sqrt[3\u{2038}", Some("[]]")),
            ("\\left( x \u{2038}", Some("[]\\right)")),
            ("\\left\\{ x \u{2038}", Some("[]\\right\\}")),
            ("\\begin{aligned} a \u{2038}", Some("[]\\end{aligned}")),
            ("\\begin{matrix} {a\u{2038}", Some("[]}")),
            ("\\begingroup a \u{2038}", Some("[]\\endgroup")),
            ("\\text{$x\u{2038}", Some("[]$")),
            ("\\text{\\(x\u{2038}", Some("[]\\)")),
            // Nothing is open, or what comes is not a closer.
            ("x\u{2038}", None),
            ("\\frac{a}\u{2038}", None),
            ("\\sqrt\u{2038} x", None),
            ("\\left \u{2038}", None),
        ]);
    }

    #[test]
    fn a_brace_brings_the_arguments_that_are_still_needed() {
        assert_close(&[
            ("\\frac{a\u{2038}", Some("[]}{\u{2038}}")),
            ("\\frac{a}{b\u{2038}", Some("[]}")),
            ("\\sqrt{a\u{2038}", Some("[]}")),
            ("\\sqrt[3]{a\u{2038}", Some("[]}")),
            ("\\textcolor{red}{a\u{2038}", Some("[]}")),
            ("\\overset{a\u{2038}", Some("[]}{\u{2038}}")),
            ("\\sqrt{\\frac{a\u{2038}", Some("[]}{\u{2038}}")),
            ("\\frac{\\frac{a}{b\u{2038}", Some("[]}")),
            ("\\frac{\\sqrt{a\u{2038}", Some("[]}")),
            // A group inside an argument is closed alone.
            ("\\frac{{a\u{2038}", Some("[]}")),
            // More than one is needed.
            (
                "\\mathchoice{a\u{2038}",
                Some("[]}{\u{2038}}{\u{2038}}{\u{2038}}"),
            ),
            ("\\mathchoice{a}{b\u{2038}", Some("[]}{\u{2038}}{\u{2038}}")),
            ("\\mathchoice{a}{b}{c}{d\u{2038}", Some("[]}")),
            ("\\mathchoice{{a\u{2038}", Some("[]}")),
            // The next argument is already there.
            ("\\frac{a\u{2038} {b}", Some("[]}")),
        ]);
        let pair = [Macro::new("\\pair", "(#1, #2)")];
        let (source, found) = offered("\\pair{a\u{2038}", TriggerKind::Automatic, &pair);
        let close = found.close.map(|c| (show(&source, &c), c.label));
        let expected = ("[]}{\u{2038}}".to_owned(), "}{}".to_owned());
        assert_eq!(close, Some(expected));
        let three = [Macro::new("\\three", "#1#2#3")];
        let (source, found) = offered("\\three{a\u{2038}", TriggerKind::Automatic, &three);
        let close = found.close.map(|c| show(&source, &c));
        assert_eq!(close.as_deref(), Some("[]}{\u{2038}}{\u{2038}}"));
    }

    #[test]
    fn a_closer_that_follows_is_not_written_again() {
        assert_close(&[
            ("{a\u{2038}}", None),
            ("\\frac{a\u{2038}}", None),
            ("\\frac{a\u{2038}}{b}", None),
            ("\\sqrt[3\u{2038}]{x}", None),
            ("\\sqrt[\u{2038}3]{x}", None),
            // The `]` in braces is not the one that ends the index.
            ("\\sqrt[3\u{2038} {]}", Some("[]]")),
            ("\\left( x \u{2038} \\right)", None),
            ("\\begin{aligned} a \u{2038} \\end{aligned}", None),
            ("\\begin{aligned} a \\en\u{2038} \\end{aligned}", None),
            ("\\text{$x\u{2038}$}", None),
            // That one is for the outer `\left`.
            ("\\left( \\left( x \u{2038} \\right)", Some("[]\\right)")),
        ]);
    }

    #[test]
    fn a_closer_word_with_its_argument_is_not_completed() {
        for marked in [
            "\\left[ a \\right\u{2038}]",
            "\\left( x \\right\u{2038})",
            "\\left( x \\right\u{2038} )",
            "\\left( x \\right\u{2038}]",
            "\\left\\{ x \\right\u{2038}\\}",
            "\\left\\langle x \\right\u{2038}\\rangle",
            "\\left( x \\ri\u{2038}ght)",
            "\\left( x \\ri\u{2038})",
            "\\left( x \\r\u{2038} )",
            "\\left( x \\\u{2038} )",
            "\\begin{aligned} a \\end\u{2038}{aligned}",
            "\\begin{aligned} a \\en\u{2038}d{aligned}",
            "\\begin{aligned} a \\\u{2038}end{aligned}",
            "\\\u{2038}end{aligned}",
            "\\left( \\\u{2038}right)",
        ] {
            let (_, found) = offered(marked, TriggerKind::Invoked, &[]);
            assert!(found.listed.is_none() && found.close.is_none(), "{marked}");
        }
        // Not the mate, and the word is not yet all of `\right`.
        assert_close(&[("\\left( x \\r\u{2038}]", Some("[\\r]\\right)"))]);
        let cursor = "\\left( x \\right\u{2038} + y";
        assert_offered(cursor, Some("[\\right]\\right)"), Some("[\\right]\\right)"));
    }

    #[test]
    fn a_lone_backslash_is_not_taken_from_its_symbol() {
        assert_close(&[
            ("\\left\\{ a \\, b \\; \\\u{2038}} \\right.", None),
            ("\\text{\\(a \\\u{2038})}", None),
            ("\\left( a \\\u{2038}, b", None),
            ("\\left( a \\\u{2038}\n", Some("[\\]\\right)")),
        ]);
    }

    #[test]
    fn a_closer_word_is_listed_from_two_letters() {
        for (marked, listed) in [
            ("\\left( x \\ri\u{2038}", "[\\ri]\\right)"),
            ("\\left( x \\right\u{2038}", "[\\right]\\right)"),
            ("\\left( x \\ri\u{2038}ght", "[\\right]\\right)"),
            ("\\begin{aligned} a \\en\u{2038}", "[\\en]\\end{aligned}"),
            ("\\begin{aligned} a \\end\u{2038}", "[\\end]\\end{aligned}"),
            ("\\begingroup a \\end\u{2038}", "[\\end]\\endgroup"),
        ] {
            assert_offered(marked, Some(listed), Some(listed));
        }
        // After a lone `\` or one letter it is in the close slot only.
        assert_close(&[
            (
                "\\begin{aligned} a \\e\u{2038}",
                Some("[\\e]\\end{aligned}"),
            ),
            ("\\begin{aligned} a \\\u{2038}", Some("[\\]\\end{aligned}")),
            ("\\left( \\r\u{2038}", Some("[\\r]\\right)")),
            ("\\text{\\(x \\\u{2038}", Some("[\\]\\)")),
            // The cursor is inside a `\\`, or in a longer word.
            ("\\begin{aligned} a \\\u{2038}\\ b", None),
            ("\\left( \\ri\u{2038}ghtarrow", None),
            ("\\left( \\\u{2038}begin", None),
            // Not the closer's command.
            ("\\left( \\mi\u{2038}", None),
            ("{a \\al\u{2038}", None),
            ("\\ri\u{2038}", None),
        ]);
        let (_, found) = offered("\\left( \\ri\u{2038}", TriggerKind::Automatic, &[]);
        let listed = found.listed.unwrap_or_else(|| panic!("no closer"));
        assert_eq!(listed.label, "\\right)");
        assert_eq!(listed.kind, CandidateKind::Closer);
        assert!((listed.score - 0.99).abs() < 1e-6);
    }

    #[test]
    fn asking_lists_the_closer_where_no_word_is_typed() {
        let (source, found) = offered("\\frac{a\u{2038}", TriggerKind::Invoked, &[]);
        assert_eq!(found.listed, found.close);
        let listed = found.listed.unwrap_or_else(|| panic!("no closer"));
        assert_eq!(show(&source, &listed), "[]}{\u{2038}}");
        assert!((listed.score - 0.93).abs() < 1e-6);
        // A lone `\` is a word.
        let (_, found) = offered("\\left( \\\u{2038}", TriggerKind::Invoked, &[]);
        assert!(found.listed.is_none() && found.close.is_some());
    }

    #[test]
    fn a_refused_command_may_own_what_is_open() {
        assert_close(&[
            ("\\expandafter{\u{2038}", None),
            ("\\noexpand{x\u{2038}", None),
            ("\\tmspace{\u{2038}", None),
            ("{\\tmspace{+}\u{2038}", None),
            ("\\text{\\tmspace{x\u{2038}", None),
            ("\\[ {x\u{2038}", None),
            ("\\] \\left( x \u{2038}", None),
            ("\\noexpand \\begin{aligned} a \u{2038}", None),
            ("x^\\TextOrMath{\u{2038}", None),
            ("{\\noexpand\u{2038}", None),
            // It may have taken what ended the list.
            ("{\\left( \\tmspace \\right) x\u{2038}", None),
            ("\\text{$\\tmspace{+}{1mu}$\u{2038}", None),
            // The braces around it have closed, the command owns nothing,
            // or it comes after the cursor.
            ("{\\noexpand x} {a\u{2038}", Some("[]}")),
            ("x \\right) {a\u{2038}", Some("[]}")),
            ("\\text{\\alpha {a\u{2038}", Some("[]}")),
            ("{a\u{2038} \\noexpand", Some("[]}")),
        ]);
    }

    #[test]
    fn a_name_that_katex_defines_may_own_what_is_open() {
        assert_close(&[
            ("\\@firstoftwo{\u{2038}", None),
            ("{\\html@mathml{x\u{2038}", None),
            ("\\left( \\@ifstar{x\u{2038}", None),
        ]);
    }

    #[test]
    fn a_closer_is_offered_after_tmspace() {
        assert_close(&[
            ("\\left( \\tmspace+{1mu}{1em} x\u{2038}", Some("[]\\right)")),
            ("{\\tmspace{+}{1mu}{1mu} a\u{2038}", Some("[]}")),
        ]);
    }

    #[test]
    fn an_unknown_name_may_own_what_is_open() {
        assert_close(&[
            // It may be a macro of the host that the grammar was not told of.
            ("\\left(\\foo\\ \u{2038}", None),
            ("{\\alpah {a\u{2038}", None),
            ("{\\alpah} {a\u{2038}", Some("[]}")),
            ("\\left( \\alpah + \u{2038}", None),
            // The word under the cursor is not part of the state.
            ("\\left( \\alpah\u{2038}", None),
        ]);
    }

    #[test]
    fn a_refused_definition_leaves_the_braces_uncounted() {
        assert_close(&[
            ("{\\renewcommand{\\Re}{\u{2038}", None),
            ("x^{\\renewcommand{\\Re}{a\u{2038}", None),
            ("{\\renewcommand{\\Theta}[2]{\u{2038}", None),
            ("\\mathop{\\renewcommand{\\TextOrMath}{\u{2038}", None),
            ("{\\def 1} {a\u{2038}", None),
        ]);
    }

    #[test]
    fn a_lost_brace_leaves_the_braces_uncounted() {
        assert_close(&[
            ("x^{\\text{\\dots {ab}\u{2038}", None),
            ("x^{\\text{\\dots \\TextOrMath\u{4e2d}{ab}\u{2038}", None),
            ("\\text{\\dots \\TextOrMath{x}{\u{2038}", None),
        ]);
    }

    #[test]
    fn a_refusal_in_a_macro_call_leaves_the_braces_uncounted() {
        assert_close(&[
            (
                "\\sqrt{x_{\\TextOrMath{}{\\TextOrMath a}{b}}}\u{2038}",
                None,
            ),
            (
                "\\pmod{x_{\\TextOrMath{}{\\TextOrMath\\S}{y}}}\u{2038}",
                None,
            ),
            ("{\\def\\a#1{#1}\\a{\\alpah}} {y\u{2038}", None),
        ]);
    }

    #[test]
    fn a_command_refused_out_of_place_may_own_what_is_open() {
        assert_close(&[
            // A definition command, one that reads on by itself, and a macro
            // of the formula.
            ("{x^\\def\\q{y} a\u{2038}", None),
            ("{x^\\char 65 a\u{2038}", None),
            ("{\\def\\m#1{#1} x^\\m2 {a\u{2038}", None),
        ]);
        let host = [Macro::new("\\twice", "#1#1")];
        let (_, found) = offered("{x^\\twice {a\u{2038}", TriggerKind::Automatic, &host);
        assert_eq!(found.close, None);
    }

    #[test]
    fn a_let_name_may_close_what_it_did_not_open() {
        // The `}` after `\b` closes what `\b` opened, not the braces around it.
        assert_close(&[
            ("{{\\let\\b\\bgroup \\b x}\u{2038}", None),
            ("\\left({\\let\\b\\bgroup \\b x}\u{2038}", None),
            ("{\\let\\d=$ \\text{\\d x}\u{2038}", None),
            ("{{\\let\\b\\egroup \\b x}\u{2038}", None),
        ]);
    }

    #[test]
    fn text_or_math_takes_both_its_arguments() {
        assert_close(&[
            ("\\TextOrMath{\u{2038}", Some("[]}{\u{2038}}")),
            ("\\TextOrMath{x\u{2038}", Some("[]}{\u{2038}}")),
            ("\\TextOrMath{x}{x\u{2038}", Some("[]}")),
            ("\\text{\\TextOrMath{x\u{2038}", Some("[]}{\u{2038}}")),
            ("\\TextOrMath{\\frac{\u{2038}", Some("[]}")),
        ]);
    }

    #[test]
    fn a_name_position_has_no_closer() {
        for marked in [
            "\\begin{\u{2038}",
            "\\begin{al\u{2038}",
            "\\begin{aligned} a \\end{\u{2038}",
            "{\\begin{arr\u{2038}",
        ] {
            let (_, found) = offered(marked, TriggerKind::Invoked, &[]);
            assert!(found.listed.is_none() && found.close.is_none(), "{marked}");
        }
    }

    #[test]
    fn a_closer_word_does_not_run_into_a_letter() {
        assert_close(&[
            ("\\left\\langle x \u{2038}y", Some("[]\\right\\rangle ")),
            ("\\begingroup \u{2038}y", Some("[]\\endgroup ")),
        ]);
    }
}
