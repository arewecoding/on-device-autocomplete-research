//! Environment names and templates (design section 6.4, and the environment
//! rows of 6.1).

use std::cell::OnceCell;

use katex_catalog::{Environment, Tier, environment, environments};

use super::context::Site;
use super::popular::ENV_ORDER;
use super::rank;
use super::types::{Candidate, CandidateKind, CandidateSource, ContextKind, TabStop, TextEdit};
use super::validate::{Shape, Validator};
use crate::grammar::GrammarState;
use crate::{MathMode, Span, Token, TokenKind, next_token};

/// What a new text is written for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Writing {
    /// The name in `\begin{`, with the rest of the environment.
    Name,
    /// The whole environment, for a command such as `\beg` or `\pma`.
    Template,
    /// The name in `\end{`.
    End,
}

/// An environment that fits what is typed, and is not validated yet.
struct Prospect {
    environment: &'static Environment,
    score: f32,
    writing: Writing,
}

/// The environment candidates at `site`, best first, and whether prospects
/// were left untried because `limit` candidates had passed.
///
/// `check` is the validator of the site's range and `mode` that of the request:
/// a template breaks its lines in display mode. Edits and tab stops are in
/// **bytes**, and every edit replaces `site.replace`.
///
/// The contexts that give candidates are an environment's name after `\begin{`
/// or `\end{`, and a command word that is `\beg`, `\begi` or `\begin`, or two
/// or more letters of an environment's name. Every candidate is validated.
pub(super) fn candidates(
    site: &Site<'_>,
    check: &Validator<'_>,
    mode: MathMode,
    limit: usize,
) -> (Vec<Candidate>, bool) {
    let rest = &check.source()[site.replace.end as usize..];
    let mut prospects = fitting(site, rest);
    prospects
        .sort_by(|a, b| rank::order((a.score, a.environment.name), (b.score, b.environment.name)));

    let mut found = Vec::new();
    let mut left = prospects.into_iter();
    let compare = wants_comparison(rest, &site.state);
    while found.len() < limit {
        let Some(prospect) = left.next() else {
            break;
        };
        found.extend(candidate(site, check, mode, compare, &prospect));
    }
    (found, left.next().is_some())
}

/// The prospects that are worth validating before `rest`, in no order.
fn fitting(site: &Site<'_>, rest: &str) -> Vec<Prospect> {
    let begins = matches!(site.kind, ContextKind::Command { prefix } if begins(prefix));
    // A name that already follows would be written a second time.
    if begins && after_space(rest).starts_with('{') {
        return Vec::new();
    }
    let mut prospects = prospects(site);
    if matches!(site.kind, ContextKind::EnvironmentName { end: true, .. }) || prospects.is_empty() {
        return prospects;
    }
    // Before an `\end{name}` that waits for its `\begin`, only `name` is
    // tried: each refusal of another reads to the end of the source.
    if let Some(name) = unmatched_end(rest, &site.state) {
        prospects.retain(|p| p.environment.name == name);
        // `\beg` lists only the core environments; `name` may be another.
        if begins && prospects.is_empty() {
            prospects.extend(environment(name).map(|environment| Prospect {
                environment,
                score: rank::begin_template(0),
                writing: Writing::Template,
            }));
        }
    }
    prospects
}

/// Whether `word` is `\begin`, or enough of it to list the templates.
fn begins(word: &str) -> bool {
    word.len() >= "\\beg".len() && "\\begin".starts_with(word)
}

/// `text` from its first token that is not a space or a comment.
fn after_space(text: &str) -> &str {
    tokens(text)
        .find(|t| !matches!(t.kind, TokenKind::Space | TokenKind::Comment { .. }))
        .map_or("", |t| &text[t.span.start as usize..])
}

/// What fits the typed word, in no order.
fn prospects(site: &Site<'_>) -> Vec<Prospect> {
    let all = environments().iter();
    let named = |writing, prefix, environment: &'static Environment| {
        rank::environment(environment, prefix).map(|score| Prospect {
            environment,
            score,
            writing,
        })
    };
    match site.kind {
        ContextKind::EnvironmentName { prefix, end: false } => all
            .filter_map(|e| named(Writing::Name, prefix, e))
            .collect(),
        // The grammar takes only the open name.
        ContextKind::EnvironmentName { prefix, end: true } => open_environments(&site.state)
            .next()
            .and_then(|name| environment(&name))
            .and_then(|e| named(Writing::End, prefix, e))
            .into_iter()
            .collect(),
        ContextKind::Command { prefix } => templates(prefix),
        _ => Vec::new(),
    }
}

/// The templates for a command word, which has its `\`.
fn templates(word: &str) -> Vec<Prospect> {
    let template = |environment, score| Prospect {
        environment,
        score,
        writing: Writing::Template,
    };
    if begins(word) {
        return ENV_ORDER
            .iter()
            .filter_map(|name| environment(name))
            .filter(|e| e.completion.is_some_and(|c| c.tier == Tier::Core))
            .enumerate()
            .map(|(i, e)| template(e, rank::begin_template(i)))
            .collect();
    }
    match word.strip_prefix('\\') {
        Some(typed) if typed.len() >= 2 => environments()
            .iter()
            .filter(|e| e.name.starts_with(typed))
            .map(|e| template(e, rank::environment_shortcut(e)))
            .collect(),
        _ => Vec::new(),
    }
}

/// The candidate for `prospect`, if one of its shapes is valid.
fn candidate(
    site: &Site<'_>,
    check: &Validator<'_>,
    mode: MathMode,
    compare: bool,
    prospect: &Prospect,
) -> Option<Candidate> {
    let name = prospect.environment.name;
    let (new_text, tab_stops) = if prospect.writing == Writing::End {
        let text = format!("{name}}}");
        check.accepts(&text).then_some((text, Vec::new()))?
    } else {
        begin(site, check, mode, compare, prospect)?
    };
    let filter_text = match (prospect.writing, site.kind) {
        (Writing::Template, ContextKind::Command { prefix }) if begins(prefix) => {
            format!("\\begin{{{name}}}")
        }
        (Writing::Template, _) => format!("\\{name}"),
        _ => name.to_owned(),
    };
    Some(Candidate {
        label: name.to_owned(),
        filter_text,
        kind: CandidateKind::Environment,
        source: CandidateSource::Catalog,
        edit: TextEdit {
            range: site.replace,
            new_text,
        },
        tab_stops,
        score: prospect.score,
        detail: prospect.environment.category.to_owned(),
        data: None,
    })
}

/// The new text and tab stops that open an environment: the whole of it, or
/// only its `\begin` where the text after the range has the `\end`.
fn begin(
    site: &Site<'_>,
    check: &Validator<'_>,
    mode: MathMode,
    compare: bool,
    prospect: &Prospect,
) -> Option<(String, Vec<TabStop>)> {
    let name = prospect.environment.name;
    let arguments = arguments(prospect.environment);
    let head = if prospect.writing == Writing::Template {
        "\\begin{"
    } else {
        ""
    };
    let bare = format!("{head}{name}}}");
    let (state, replace) = (&site.state, site.replace);
    let rest = &check.source()[replace.end as usize..];
    // An argument that is already there is not written again. `KaTeX` skips
    // space before it.
    let argument = after_space(rest);
    if !arguments.is_empty()
        && argument.starts_with('{')
        && reads(state, &[bare.as_str(), leading_group(argument)].concat())
        && check.accepts(&bare)
    {
        return Some((bare, Vec::new()));
    }
    let smaller = bare + arguments;
    let (before, after) = match mode {
        MathMode::Inline => (" ", " "),
        MathMode::Display => ("\n  ", "\n"),
    };
    let larger = format!("{smaller}{before}{after}\\end{{{name}}}");
    let shape = if compare {
        check.choose_shape(&larger, &smaller)
    } else if check.accepts(&larger) {
        Some(Shape::Larger)
    } else {
        check.accepts(&smaller).then_some(Shape::Smaller)
    };
    let stop = |at: usize| {
        let at = u32::try_from(at).unwrap_or(u32::MAX);
        vec![TabStop::new(1, Span { start: at, end: at })]
    };
    let caret = smaller.len() + before.len();
    match shape {
        Some(Shape::Smaller) => Some((smaller, Vec::new())),
        Some(Shape::Larger) => Some((larger, stop(caret))),
        // A `^` or `_` takes the whole environment in braces (section 6.1).
        None if prospect.writing == Writing::Template && state.pending_script().is_some() => {
            let braced = format!("{{{larger}}}");
            check.accepts(&braced).then(|| (braced, stop(caret + 1)))
        }
        None => None,
    }
}

/// The arguments that a template writes after `\begin{name}`: those of the
/// catalog's snippet. `KaTeX` requires one for `alignat` and `alignat*` too,
/// which have no completion.
fn arguments(environment: &Environment) -> &'static str {
    let Some(snippet) = environment.completion.and_then(|c| c.snippet) else {
        return if environment.name.starts_with("alignat") {
            "{1}"
        } else {
            ""
        };
    };
    snippet
        .split_once('}')
        .and_then(|(_, tail)| tail.split_once(" ${"))
        .map_or("", |(arguments, _)| arguments)
}

/// Whether `state` accepts every token of `text`.
fn reads(state: &GrammarState, text: &str) -> bool {
    let mut state = state.clone();
    let mut at = 0;
    while let Some(token) = next_token(text, at, state.lex_mode()) {
        if state.feed(token.terminal()).is_err() {
            return false;
        }
        at = token.span.end as usize;
    }
    true
}

fn tokens(text: &str) -> impl Iterator<Item = Token<'_>> {
    std::iter::successors(next_token(text, 0, false), |token| {
        next_token(text, token.span.end as usize, false)
    })
}

/// The braced group that `text` starts with, or all of it if that is open.
fn leading_group(text: &str) -> &str {
    let mut depth = 0_usize;
    for token in tokens(text) {
        match token.kind {
            TokenKind::BeginGroup => depth += 1,
            TokenKind::EndGroup => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return &text[..token.span.end as usize];
                }
            }
            _ => {}
        }
    }
    text
}

/// Whether the text after the range has, outside its own environments,
/// something that an open new environment may take and the text around it may
/// not: an `\end` that no environment of `state` is closed by, a cell or row
/// separator where no such environment is left to take it, or an infix. A row
/// break that is read outside every environment does not count, since the
/// larger shape reads it as far as the smaller one does. Without that the
/// smaller shape reads no further than the larger one, and the two need not be
/// compared, which reads the rest several times.
fn wants_comparison(rest: &str, state: &GrammarState) -> bool {
    let mut open = open_environments(state).peekable();
    // What is open inside the innermost environment keeps its separators and
    // its `\end` from it until it is closed.
    let mut behind = if open.peek().is_some() {
        state
            .open_constructs()
            .take_while(|c| c.row.is_none())
            .count()
    } else {
        0
    };
    let mut depth = 0_usize;
    // Asked of the state at most once: a long source may have a row break
    // every few characters.
    let row_break = OnceCell::new();
    let mut tokens = tokens(rest);
    while let Some(token) = tokens.next() {
        match token.text {
            "{" | "\\left" | "\\begingroup" => behind += 1,
            "}" | "\\right" | "\\endgroup" => behind = behind.saturating_sub(1),
            "\\begin" => depth += 1,
            "\\end" if depth > 0 => depth -= 1,
            "\\end" => {
                if open.next().as_deref() != end_name(rest, &mut tokens) || behind > 0 {
                    return true;
                }
            }
            "&" | "\\cr" | "\\hline" | "\\hdashline"
                if depth == 0 && (behind > 0 || open.peek().is_none()) =>
            {
                return true;
            }
            "\\\\" | "\\newline"
                if depth == 0
                    && (behind > 0 || open.peek().is_none())
                    && !*row_break.get_or_init(|| takes_row_break(state)) =>
            {
                return true;
            }
            "\\over" | "\\choose" | "\\atop" | "\\above" | "\\brace" | "\\brack" if depth == 0 => {
                return true;
            }
            _ => {}
        }
    }
    false
}

/// Whether a row break is read after a whole environment at the range. `state`
/// stands before its `\begin`, or in the braces of that.
fn takes_row_break(state: &GrammarState) -> bool {
    [
        "\\begin{matrix}\\end{matrix}\\\\",
        "matrix}\\end{matrix}\\\\",
    ]
    .iter()
    .any(|text| reads(state, text))
}

/// The name in the braces that `tokens`, those of `text`, go on with.
fn end_name<'a>(text: &'a str, tokens: &mut impl Iterator<Item = Token<'a>>) -> Option<&'a str> {
    let open = tokens.find(|t| !matches!(t.kind, TokenKind::Space | TokenKind::Comment { .. }))?;
    if open.kind != TokenKind::BeginGroup {
        return None;
    }
    let close = tokens.find(|t| t.kind == TokenKind::EndGroup)?;
    Some(&text[open.span.end as usize..close.span.start as usize])
}

/// The environments that `state` is in, innermost first.
fn open_environments(state: &GrammarState) -> impl Iterator<Item = String> {
    state
        .open_constructs()
        .filter(|construct| construct.row.is_some())
        .filter_map(|construct| construct.command)
}

/// The name of the first `\end` of `rest` whose `\begin` is not in it, if it
/// is an environment and not one that `state` is in: a new environment at the
/// range may be what it waits for.
fn unmatched_end<'a>(rest: &'a str, state: &GrammarState) -> Option<&'a str> {
    let mut depth = 0_usize;
    let mut tokens = tokens(rest);
    while let Some(token) = tokens.next() {
        match token.text {
            "\\begin" => depth += 1,
            "\\end" if depth > 0 => depth -= 1,
            "\\end" => {
                let name = end_name(rest, &mut tokens)?;
                // An outer one counts: the inner ones are still to be closed.
                let claimed = open_environments(state).any(|open| open == name);
                return (!claimed && environment(name).is_some()).then_some(name);
            }
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use katex_catalog::environments;

    use super::{arguments, candidates, fitting, leading_group, wants_comparison};
    use crate::engine::context::locate;
    use crate::engine::types::Candidate;
    use crate::engine::validate::Validator;
    use crate::grammar::{Grammar, Strictness};
    use crate::{MathMode, PositionEncoding, Span};

    const CURSOR: char = '\u{2038}';
    const MODES: [MathMode; 2] = [MathMode::Inline, MathMode::Display];

    /// The source without the cursor mark, the candidates and `more`.
    fn run(marked: &str, mode: MathMode, max: usize) -> (String, Vec<Candidate>, bool) {
        let cursor = marked.find(CURSOR).unwrap_or_else(|| panic!("{marked}"));
        let source = marked.replace(CURSOR, "");
        let at = u32::try_from(cursor).unwrap_or(u32::MAX);
        let grammar =
            Grammar::new(mode, Strictness::Default, &[]).unwrap_or_else(|e| panic!("{e}"));
        let selection = Span { start: at, end: at };
        let utf8 = PositionEncoding::Utf8;
        let site = locate(&source, selection, utf8, &grammar, [&[], &[]]);
        let (found, untried) = site.map_or((Vec::new(), false), |site| {
            let check = Validator::new(&site.state, &source, site.replace);
            let check = check.unwrap_or_else(|| panic!("{marked}"));
            candidates(&site, &check, mode, max)
        });
        (source, found, untried)
    }

    /// The new texts of the first `limit` candidates.
    fn texts(marked: &str, mode: MathMode, limit: usize) -> Vec<String> {
        let (_, found, _) = run(marked, mode, limit);
        found.into_iter().map(|c| c.edit.new_text).collect()
    }

    fn labels(marked: &str, mode: MathMode, limit: usize) -> Vec<String> {
        let (_, found, _) = run(marked, mode, limit);
        found.into_iter().map(|c| c.label).collect()
    }

    /// The source with the candidate's edit applied.
    fn applied(source: &str, candidate: &Candidate) -> String {
        let range = candidate.edit.range;
        let (start, end) = (range.start as usize, range.end as usize);
        [&source[..start], &candidate.edit.new_text, &source[end..]].concat()
    }

    #[test]
    fn names_after_begin_by_mode() {
        for mode in MODES {
            assert_eq!(
                labels("\\begin{\u{2038}", mode, 3),
                ["aligned", "pmatrix", "cases"]
            );
            assert_eq!(
                labels("\\begin{p\u{2038}", mode, 5),
                ["pmatrix", "pmatrix*"]
            );
        }
        assert_eq!(
            labels("\\begin{al\u{2038}", MathMode::Display, 3),
            ["aligned", "align", "align*"]
        );
        assert_eq!(
            labels("\\begin{al\u{2038}", MathMode::Inline, 3),
            ["aligned", "alignedat"]
        );
        assert_eq!(labels("\\begin{eq\u{2038}", MathMode::Inline, 3), [""; 0]);
    }

    #[test]
    fn every_environment_is_offered_and_is_valid() {
        for mode in MODES {
            let grammar =
                Grammar::new(mode, Strictness::Default, &[]).unwrap_or_else(|e| panic!("{e}"));
            let (source, found, more) = run("\\begin{\u{2038}", mode, usize::MAX);
            let display_only = [
                "CD",
                "align",
                "align*",
                "alignat",
                "alignat*",
                "equation",
                "equation*",
                "gather",
                "gather*",
                "split",
            ];
            let expected = environments()
                .iter()
                .filter(|e| mode == MathMode::Display || !display_only.contains(&e.name))
                .count();
            assert_eq!(found.len(), expected, "{mode:?}");
            assert!(!more);
            for candidate in found {
                let text = applied(&source, &candidate);
                assert!(
                    grammar.check(&text, PositionEncoding::Utf8).is_valid(),
                    "{text}"
                );
                assert_eq!(candidate.tab_stops.len(), 1, "{text}");
            }
        }
    }

    #[test]
    fn templates_break_lines_in_display_mode() {
        for (mode, text, caret) in [
            (MathMode::Inline, "array}{c}  \\end{array}", 10),
            (MathMode::Display, "array}{c}\n  \n\\end{array}", 12),
        ] {
            let (_, found, _) = run("\\begin{arr\u{2038}", mode, 1);
            assert_eq!(found[0].edit.new_text, text);
            assert_eq!(
                found[0].tab_stops[0].range,
                Span {
                    start: caret,
                    end: caret
                }
            );
            assert_eq!(found[0].edit.range, Span { start: 7, end: 10 });
        }
    }

    #[test]
    fn required_arguments() {
        let with: Vec<(&str, &str)> = environments()
            .iter()
            .map(|e| (e.name, arguments(e)))
            .filter(|(_, a)| !a.is_empty())
            .collect();
        assert_eq!(
            with,
            [
                ("alignat", "{1}"),
                ("alignat*", "{1}"),
                ("alignedat", "{1}"),
                ("array", "{c}"),
                ("darray", "{c}"),
                ("subarray", "{c}"),
            ]
        );
    }

    #[test]
    fn an_argument_that_is_there_is_not_written_again() {
        let display = MathMode::Display;
        assert_eq!(texts("\\begin{arr\u{2038}}{cc}", display, 1), ["array}"]);
        assert_eq!(texts("\\arr\u{2038}{cc}", display, 1), ["\\begin{array}"]);
        // `{x}` is no preamble, so it is not taken for one.
        assert_eq!(
            texts("\\begin{arr\u{2038}}{x}", MathMode::Inline, 1),
            ["array}{c}  \\end{array}"]
        );
        assert_eq!(leading_group("{a{b}} c"), "{a{b}}");
        assert_eq!(leading_group("{a"), "{a");
    }

    #[test]
    fn the_range_takes_the_rest_of_the_name_and_its_brace() {
        let (source, found, _) = run("\\begin{al\u{2038}igned}", MathMode::Inline, 1);
        assert_eq!(
            applied(&source, &found[0]),
            "\\begin{aligned}  \\end{aligned}"
        );
    }

    #[test]
    fn only_the_open_name_after_end() {
        for mode in MODES {
            for marked in [
                "\\begin{aligned} a \\end{\u{2038}",
                "\\begin{aligned} a \\end{al\u{2038}",
                "\\begin{aligned} a \\end{\u{2038}}",
            ] {
                assert_eq!(texts(marked, mode, 5), ["aligned}"], "{marked}");
            }
            assert_eq!(texts("\\end{\u{2038}", mode, 5), [""; 0]);
            assert_eq!(
                texts("\\begin{matrix*} \\end{\u{2038}", mode, 5),
                ["matrix*}"]
            );
        }
    }

    #[test]
    fn an_end_that_follows_takes_the_smaller_shape() {
        for mode in MODES {
            for (marked, expected) in [
                ("\\begin{al\u{2038} x \\end{aligned}", "aligned}"),
                ("\\begin{\u{2038}} x \\end{aligned}", "aligned}"),
                ("\\beg\u{2038} x \\end{aligned}", "\\begin{aligned}"),
                ("\\pma\u{2038} a & b \\end{pmatrix}", "\\begin{pmatrix}"),
                ("\\begin{arr\u{2038} x \\end{array}", "array}{c}"),
            ] {
                assert_eq!(texts(marked, mode, 40), [expected], "{marked}");
            }
        }
        // No `\end`, but a cell separator that only an open environment takes.
        assert_eq!(
            texts("\\begin{pm\u{2038} a & b", MathMode::Inline, 1),
            ["pmatrix}"]
        );
    }

    #[test]
    fn an_end_of_an_outer_environment_is_left_to_it() {
        let whole = "\\begin{aligned}  \\end{aligned}";
        assert_eq!(
            texts(
                "\\begin{aligned} \\beg\u{2038} x \\end{aligned}",
                MathMode::Inline,
                1
            ),
            [whole]
        );
        assert_eq!(
            labels(
                "\\begin{aligned} \\begin{\u{2038} x \\end{aligned}",
                MathMode::Inline,
                3
            ),
            ["aligned", "pmatrix", "cases"]
        );
        // One that follows an environment of its own is matched.
        assert_eq!(
            texts(
                "\\beg\u{2038} \\begin{matrix} a & b \\end{matrix}",
                MathMode::Inline,
                1
            ),
            [whole]
        );
    }

    #[test]
    fn begin_templates_and_shortcuts() {
        for mode in MODES {
            for marked in ["\\beg\u{2038}", "\\begi\u{2038}", "\\begin\u{2038}"] {
                assert_eq!(
                    labels(marked, mode, 9),
                    ["aligned", "pmatrix", "cases", "bmatrix", "matrix"],
                    "{marked}"
                );
            }
            assert_eq!(labels("\\pma\u{2038}", mode, 5), ["pmatrix", "pmatrix*"]);
            assert_eq!(labels("\\be\u{2038}", mode, 5), [""; 0]);
            assert_eq!(labels("\\p\u{2038}", mode, 5), [""; 0]);
            assert_eq!(labels("\\text{\\pma\u{2038}", mode, 5), [""; 0]);
            assert_eq!(
                texts("x^\\beg\u{2038}", mode, 1)[0].get(..16),
                Some("{\\begin{aligned}")
            );
        }
        let (_, found, _) = run("\\pma\u{2038}", MathMode::Inline, 1);
        assert_eq!(found[0].filter_text, "\\pmatrix");
        assert_eq!(found[0].edit.new_text, "\\begin{pmatrix}  \\end{pmatrix}");
        let (_, found, _) = run("\\beg\u{2038}", MathMode::Inline, 1);
        assert_eq!(found[0].filter_text, "\\begin{aligned}");
    }

    #[test]
    fn the_limit_says_whether_more_were_left() {
        let (_, found, more) = run("\\begin{\u{2038}", MathMode::Inline, 2);
        assert_eq!((found.len(), more), (2, true));
        let (_, found, more) = run("\\begin{pm\u{2038}", MathMode::Inline, 2);
        assert_eq!((found.len(), more), (2, false));
    }

    #[test]
    fn a_comparison_is_made_only_where_it_can_matter() {
        let state = |before: &str| {
            let grammar = Grammar::new(MathMode::Inline, Strictness::Default, &[])
                .unwrap_or_else(|e| panic!("{e}"));
            let at = u32::try_from(before.len()).unwrap_or(u32::MAX);
            let selection = Span { start: at, end: at };
            let utf8 = PositionEncoding::Utf8;
            let site = locate(before, selection, utf8, &grammar, [&[], &[]]);
            site.unwrap_or_else(|| panic!("{before}")).state
        };
        let outside = state("x ");
        let inside = state("\\begin{matrix} ");
        for rest in ["", " x + y", "\\begin{matrix} a & b \\\\ \\end{matrix}"] {
            assert!(!wants_comparison(rest, &outside), "{rest}");
        }
        for rest in ["a \\\\ b", "a \\newline b"] {
            assert!(!wants_comparison(rest, &outside), "{rest}");
            assert!(!wants_comparison(rest, &state("\\begin{")), "{rest}");
        }
        // Behind a group the environment takes no separator.
        assert!(wants_comparison("& b", &state("\\begin{matrix} {")));
        for before in ["\\begin{matrix} {", "\\begin{matrix} \\left( "] {
            assert!(
                wants_comparison("\\end{matrix}", &state(before)),
                "{before}"
            );
        }
        for (before, rest) in [
            ("\\begin{matrix} {", "} & b \\end{matrix}"),
            ("\\begin{matrix} \\frac{", "}{b} \\end{matrix}"),
        ] {
            assert!(!wants_comparison(rest, &state(before)), "{before}{rest}");
        }
        assert!(wants_comparison("& b", &state("\\begin{matrix} {\\begin{")));
        assert!(!wants_comparison("& b", &state("\\begin{matrix} \\begin{")));
        for rest in ["& b", "\\cr", "x \\end{aligned}", "\\over y"] {
            assert!(wants_comparison(rest, &outside), "{rest}");
        }
        for rest in ["& b \\\\ c \\end{matrix}", "\\end {matrix} x"] {
            assert!(!wants_comparison(rest, &inside), "{rest}");
        }
        for rest in ["x \\end{aligned}", "\\end{matrix} y \\end{matrix}"] {
            assert!(wants_comparison(rest, &inside), "{rest}");
        }
    }

    #[test]
    fn an_unclosed_inner_environment_leaves_the_outer_end() {
        for mode in MODES {
            let outer = "\\begin{aligned} \\begin{matrix} ";
            assert_eq!(
                texts(
                    &format!("{outer}\\begin{{pm\u{2038} \\end{{aligned}}"),
                    mode,
                    1
                ),
                ["pmatrix}  \\end{pmatrix}".replace("  ", gap(mode))]
            );
            assert_eq!(
                labels(
                    &format!("{outer}\\begin{{\u{2038} \\end{{aligned}}"),
                    mode,
                    3
                ),
                ["aligned", "pmatrix", "cases"]
            );
            assert_eq!(
                labels(&format!("{outer}\\beg\u{2038} \\end{{aligned}}"), mode, 3),
                ["aligned", "pmatrix", "cases"]
            );
        }
    }

    fn gap(mode: MathMode) -> &'static str {
        match mode {
            MathMode::Inline => "  ",
            MathMode::Display => "\n  \n",
        }
    }

    #[test]
    fn an_argument_behind_space_is_not_written_again() {
        for mode in MODES {
            for space in [" ", "\n", " % c\n "] {
                for (marked, expected) in [
                    ("\\begin{arr\u{2038}}@{cc} a & b \\end{array}", "array}"),
                    ("\\arr\u{2038}@{cc}", "\\begin{array}"),
                    (
                        "\\begin{alignedat\u{2038}}@{2} a \\end{alignedat}",
                        "alignedat}",
                    ),
                ] {
                    let marked = marked.replace('@', space);
                    assert_eq!(texts(&marked, mode, 1), [expected], "{marked}");
                }
            }
        }
    }

    #[test]
    fn no_template_before_a_name_that_is_there() {
        for mode in MODES {
            for marked in [
                "\\begin\u{2038}{aligned} x \\end{aligned}",
                "\\begin\u{2038}{matrix}",
                "\\begin\u{2038} {matrix}",
                "\\beg\u{2038}{matrix}",
            ] {
                assert_eq!(texts(marked, mode, 9), [""; 0], "{marked}");
            }
        }
    }

    #[test]
    fn beg_before_an_end_offers_its_environment() {
        let display = MathMode::Display;
        for (name, text) in [
            ("gathered", "\\begin{gathered}"),
            ("array", "\\begin{array}{c}"),
            ("align", "\\begin{align}"),
        ] {
            let marked = format!("\\beg\u{2038} x \\end{{{name}}}");
            assert_eq!(texts(&marked, display, 9), [text], "{marked}");
        }
        assert_eq!(
            texts("\\beg\u{2038} x \\end{align}", MathMode::Inline, 9),
            [""; 0]
        );
    }

    #[test]
    fn only_the_name_of_a_waiting_end_is_tried() {
        for (before, rest) in [
            ("\\begin{", " x \\end{gathered}"),
            ("\\beg", " x \\end{gathered}"),
        ] {
            let grammar = Grammar::new(MathMode::Display, Strictness::Default, &[])
                .unwrap_or_else(|e| panic!("{e}"));
            let source = [before, rest].concat();
            let at = u32::try_from(before.len()).unwrap_or(u32::MAX);
            let selection = Span { start: at, end: at };
            let utf8 = PositionEncoding::Utf8;
            let site = locate(&source, selection, utf8, &grammar, [&[], &[]]);
            let site = site.unwrap_or_else(|| panic!("{source}"));
            let names: Vec<&str> = fitting(&site, rest)
                .iter()
                .map(|p| p.environment.name)
                .collect();
            assert_eq!(names, ["gathered"], "{source}");
        }
    }

    #[test]
    fn a_shortcut_takes_two_letters() {
        for mode in MODES {
            assert_eq!(labels("\\pm\u{2038}", mode, 5), ["pmatrix", "pmatrix*"]);
        }
    }
}
