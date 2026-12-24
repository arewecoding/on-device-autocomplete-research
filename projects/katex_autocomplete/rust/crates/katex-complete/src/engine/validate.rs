//! The validator that every candidate passes (design section 8).
//!
//! A candidate is a replacement of a range of the source by a new text. It is
//! judged by a [`GrammarState`] that has read the source up to where the
//! replaced range of the context starts:
//!
//! 1. the state reads the new text;
//! 2. it then reads what follows the range no worse than a state that reads it
//!    with the range deleted;
//! 3. a shape that writes its own closer or scripts gives way to its smaller
//!    shape where that one reads more of what follows.
//!
//! Ordering and the lazy cut at `max_candidates` are the caller's.

// `Engine::complete` is what calls this, and it does not yet.
#![cfg_attr(not(test), allow(dead_code))]

use std::sync::LazyLock;

use super::types::{CompletionContext, Proposal};
use crate::grammar::{DenySet, GrammarState};
use crate::{CandidateSource, Span, Terminal, TokenKind, next_token};

/// The most tokens read of what follows the replaced range, for a new text that
/// opens and closes nothing. See [`window`].
const WINDOW: usize = 64;

/// What a model may not propose.
static MODEL_DENY: LazyLock<DenySet> = LazyLock::new(DenySet::default);

/// Which of two shapes of a candidate to offer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Shape {
    Larger,
    Smaller,
}

/// Whether `new_text` may replace `replace` (steps 1 and 2). `state` has read
/// `source[..replace.start]`. A range that is not one of `source` is refused.
pub(crate) fn accepts(state: &GrammarState, source: &str, replace: Span, new_text: &str) -> bool {
    Site::new(state, source, replace.start, replace).is_some_and(|site| {
        site.read(new_text, |_| true)
            .is_some_and(|applied| site.keeps_the_rest(&applied, window(new_text)))
    })
}

/// Which of a shape and its smaller shape to offer (step 3), if either. The
/// other arguments are those of [`accepts`].
pub(crate) fn choose_shape(
    state: &GrammarState,
    source: &str,
    replace: Span,
    larger: &str,
    smaller: &str,
) -> Option<Shape> {
    let site = Site::new(state, source, replace.start, replace)?;
    let small = site.read(smaller, |_| true);
    let large = site.read(larger, |_| true);
    // One length for both, or their reaches could not be compared.
    let window = window(larger).max(window(smaller));
    let Some(large) = large.filter(|large| site.keeps_the_rest(large, window)) else {
        // The next shape in turn.
        return small
            .filter(|small| site.keeps_the_rest(small, window))
            .map(|_| Shape::Smaller);
    };
    let Some(small) = small else {
        return Some(Shape::Larger);
    };
    let reach = site.reach(&small, window);
    if reach <= site.reach(&large, window) {
        return Some(Shape::Larger);
    }
    let through = site.outer_closer_end(window).unwrap_or(0);
    (site.keeps_the_rest(&small, window) && reach >= through).then_some(Shape::Smaller)
}

/// Whether a provider's proposal may be offered (section 8.1). The checks that
/// need ranking are not made.
pub(crate) fn accepts_proposal(context: &CompletionContext<'_>, proposal: &Proposal) -> bool {
    let source = context.source;
    let start = proposal.replace.start as usize;
    let end = proposal.replace.end as usize;
    let text = proposal.new_text.as_str();
    if !(start <= context.cursor && context.cursor <= end) {
        return false;
    }
    // This refuses a range that starts before the context's, or splits a
    // character.
    let Some(site) = Site::new(
        context.state,
        source,
        context.replace.start,
        proposal.replace,
    ) else {
        return false;
    };
    let Some(typed) = source.get(start..context.cursor) else {
        return false;
    };
    let stops_inside = proposal.tab_stops.iter().all(|stop| {
        text.get(stop.range.start as usize..stop.range.end as usize)
            .is_some()
    });
    let guessed = matches!(
        proposal.source,
        CandidateSource::Memory | CandidateSource::Model
    );
    if !stops_inside || guessed && !text.starts_with(typed) {
        return false;
    }
    let model = proposal.source == CandidateSource::Model;
    site.read(text, |terminal| {
        let blocked = matches!(terminal, Terminal::Command(id) if id.command().blocked.is_some());
        !(blocked || model && denied(terminal))
    })
    .is_some_and(|applied| site.keeps_the_rest(&applied, window(text)))
}

/// How many tokens of what follows to read for `new_text`.
///
/// A closer that the text already has, or one that an opener takes from an
/// enclosing construct, is refused only where it stands, however far that is.
/// So a new text that opens or closes something is read against all of it.
fn window(new_text: &str) -> usize {
    let mut groups = 0_usize;
    let mut at = 0;
    while let Some(token) = next_token(new_text, at, false) {
        at = token.span.end as usize;
        match token.text {
            "{" => groups += 1,
            "}" if groups > 0 => groups -= 1,
            "}" | "[" | "]" | "$" | "\\(" | "\\)" | "\\[" | "\\]" | "\\left" | "\\right"
            | "\\begin" | "\\end" | "\\begingroup" | "\\endgroup" | "\\bgroup" | "\\egroup" => {
                return usize::MAX;
            }
            _ => {}
        }
    }
    if groups == 0 { WINDOW } else { usize::MAX }
}

/// Whether [`MODEL_DENY`] names the command that `terminal` is.
fn denied(terminal: Terminal<'_>) -> bool {
    let name = match terminal {
        Terminal::Command(id) => id.command().name,
        Terminal::Name(name) => name,
        Terminal::ControlSpace => "\\ ",
        Terminal::Verb { .. } | Terminal::OpenVerb { .. } => "\\verb",
        _ => return false,
    };
    MODEL_DENY.contains(name)
}

/// A range to replace, and what has been read before it.
struct Site<'a> {
    /// Has read `source[..at]`.
    state: &'a GrammarState,
    source: &'a str,
    at: usize,
    start: usize,
    end: usize,
}

impl<'a> Site<'a> {
    fn new(state: &'a GrammarState, source: &'a str, at: u32, replace: Span) -> Option<Self> {
        let (at, start, end) = (at as usize, replace.start as usize, replace.end as usize);
        source.get(at..start)?;
        source.get(start..end)?;
        source.get(end..)?;
        Some(Self {
            state,
            source,
            at,
            start,
            end,
        })
    }

    /// Step 1. `None` if a token is refused, by the grammar or by `allow`, or
    /// if the source around the new text would not be lexed as it was read: a
    /// control word that runs into a letter, or a comment that takes what
    /// follows.
    ///
    /// The source between `at` and the range is lexed together with the new
    /// text, so that a word that one begins and the other ends is one word.
    fn read(&self, new_text: &str, allow: impl Fn(Terminal<'_>) -> bool) -> Option<GrammarState> {
        let kept = &self.source[self.at..self.start];
        let rest = &self.source[self.end..];
        // What follows, as far as its first character that is not a space.
        let peek = rest
            .char_indices()
            .find(|&(_, c)| !is_space(c))
            .map_or(rest.len(), |(i, c)| i + c.len_utf8());
        let joined = [kept, new_text, &rest[..peek]].concat();
        let length = kept.len() + new_text.len();
        if ends_in_control_word(&self.source[..self.at])
            && joined.starts_with(|c: char| c.is_ascii_alphabetic() || c == '@')
        {
            return None;
        }
        let mut state = self.state.clone();
        let mut at = 0;
        while at < length {
            let token = next_token(&joined, at, state.lex_mode())?;
            let text_end = at + token.text.len();
            if text_end > length && !joined[length..text_end].chars().all(is_space) {
                return None;
            }
            let terminal = token.terminal();
            // What the user typed is not the candidate's to answer for.
            if text_end > kept.len() && !allow(terminal) {
                return None;
            }
            state.feed(terminal).ok()?;
            at = token.span.end as usize;
        }
        Some(state)
    }

    /// The state with the range deleted.
    fn baseline(&self) -> GrammarState {
        let kept = &self.source[self.at..self.start];
        let mut state = self.state.clone();
        let mut at = 0;
        while let Some(token) = next_token(kept, at, state.lex_mode()) {
            // A word that is still being typed may be refused; it is left out.
            let _ = state.feed(token.terminal());
            at = token.span.end as usize;
        }
        state
    }

    /// Step 2: the candidate refuses nothing of what follows before the
    /// baseline does.
    fn keeps_the_rest(&self, applied: &GrammarState, window: usize) -> bool {
        let rest = &self.source[self.end..];
        let mut state = applied.clone();
        let mut baseline = self.baseline();
        let mut at = 0;
        for _ in 0..window {
            if state == baseline {
                break;
            }
            let Some(token) = next_token(rest, at, state.lex_mode()) else {
                break;
            };
            at = token.span.end as usize;
            let terminal = token.terminal();
            let accepted = state.feed(terminal).is_ok();
            if baseline.feed(terminal).is_err() {
                break;
            }
            if !accepted {
                return false;
            }
        }
        true
    }

    /// How many tokens of what follows the candidate reads before it refuses
    /// one.
    fn reach(&self, applied: &GrammarState, window: usize) -> usize {
        let rest = &self.source[self.end..];
        let mut state = applied.clone();
        let mut at = 0;
        let mut count = 0;
        while count < window {
            let Some(token) = next_token(rest, at, state.lex_mode()) else {
                break;
            };
            at = token.span.end as usize;
            if state.feed(token.terminal()).is_err() {
                break;
            }
            count += 1;
        }
        count
    }

    /// The number of tokens of what follows up to the end of the first
    /// `\right` and its delimiter, or `\end{name}`, whose opener is not in
    /// that text. `None` if none starts in the window.
    fn outer_closer_end(&self, window: usize) -> Option<usize> {
        let rest = &self.source[self.end..];
        let mut tokens = std::iter::successors(next_token(rest, 0, false), |token| {
            next_token(rest, token.span.end as usize, false)
        })
        .enumerate();
        let (mut lefts, mut begins) = (0_usize, 0_usize);
        while let Some((index, token)) = tokens.next() {
            if index >= window {
                break;
            }
            match token.text {
                "\\left" => lefts += 1,
                "\\begin" => begins += 1,
                "\\right" if lefts > 0 => lefts -= 1,
                "\\end" if begins > 0 => begins -= 1,
                "\\right" => {
                    let delimiter = tokens.find(|(_, t)| {
                        !matches!(t.kind, TokenKind::Space | TokenKind::Comment { .. })
                    });
                    // Without one it cannot be read through.
                    return Some(delimiter.map_or(window, |(i, _)| i + 1));
                }
                "\\end" => {
                    let brace = tokens.find(|(_, t)| t.kind == TokenKind::EndGroup);
                    return Some(brace.map_or(window, |(i, _)| i + 1));
                }
                _ => {}
            }
        }
        None
    }
}

/// The space that `KaTeX`'s lexer knows.
fn is_space(c: char) -> bool {
    matches!(c, ' ' | '\r' | '\n' | '\t')
}

/// Whether a letter written after `text` would become part of its last word.
fn ends_in_control_word(text: &str) -> bool {
    let name = |c: char| c.is_ascii_alphabetic() || c == '@';
    let before = text.trim_end_matches(name);
    let backslashes = before.len() - before.trim_end_matches('\\').len();
    before.len() < text.len() && backslashes % 2 == 1
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::{Shape, accepts, accepts_proposal, choose_shape};
    use crate::grammar::view::Reader;
    use crate::grammar::{Grammar, GrammarState, Strictness};
    use crate::{
        CandidateSource, CompletionContext, ContextKind, MathMode, Proposal, Span, TabStop,
        TriggerKind, next_token,
    };

    fn grammar() -> Arc<Grammar> {
        Grammar::new(MathMode::Display, Strictness::Default, &[])
            .unwrap_or_else(|e| panic!("{e:?}"))
    }

    fn state_after(source: &str) -> GrammarState {
        let mut reader = Reader::new(&grammar());
        let mut at = 0;
        while let Some(token) = next_token(source, at, reader.state().lex_mode()) {
            reader.feed(&token);
            at = token.span.end as usize;
        }
        reader.state().clone()
    }

    fn span(start: usize, end: usize) -> Span {
        let offset = |n| u32::try_from(n).unwrap_or_else(|e| panic!("{e}"));
        Span {
            start: offset(start),
            end: offset(end),
        }
    }

    /// Splits `«…»`, the replaced range, out of a marked source, and reads the
    /// source up to it.
    fn site(marked: &str) -> (GrammarState, String, Span) {
        let (before, tail) = marked.split_once('«').unwrap_or_else(|| panic!("{marked}"));
        let (replaced, after) = tail.split_once('»').unwrap_or_else(|| panic!("{marked}"));
        let source = [before, replaced, after].concat();
        let range = span(before.len(), before.len() + replaced.len());
        (state_after(before), source, range)
    }

    fn ok(marked: &str, new_text: &str) -> bool {
        let (state, source, range) = site(marked);
        accepts(&state, &source, range, new_text)
    }

    #[track_caller]
    fn assert_shape(expected: Option<Shape>, marked: &str, larger: &str, smaller: &str) {
        let (state, source, range) = site(marked);
        assert_eq!(
            choose_shape(&state, &source, range, larger, smaller),
            expected,
            "{marked}"
        );
    }

    // The KaTeX outcomes below are of 0.17.0's `renderToString` with
    // `throwOnError`, in display mode.

    #[test]
    fn a_double_subscript_is_refused() {
        // `\sum_{}^{}_{i}`: "Double subscript". `\sum_{i}`: renders.
        assert!(!ok("«\\su»_{i}", "\\sum_{}^{}"));
        assert!(ok("«\\su»_{i}", "\\sum"));
        assert_shape(Some(Shape::Smaller), "«\\su»_{i}", "\\sum_{}^{}", "\\sum");
        // `\sum_{}^{}^2`: "Double superscript". `\sum^2`: renders.
        assert_shape(Some(Shape::Smaller), "«\\su»^2", "\\sum_{}^{}", "\\sum");
        // `\sum_{}^{} x`: renders.
        assert_shape(Some(Shape::Larger), "«\\su» x", "\\sum_{}^{}", "\\sum");
    }

    #[test]
    fn an_auto_paired_brace_is_not_doubled() {
        // `{a}}`: "Expected 'EOF', got '}'". `{a}`: renders.
        assert!(!ok("{a«»}", "}"));
        assert!(ok("{a«»", "}"));
        // `\frac{a}{}}`: the same error. `\frac{ab}{}`: renders.
        assert!(!ok("\\frac{a«»}{}", "}{}"));
        assert!(ok("\\frac{a«»}{}", "b"));
        // A command does not take the brace: `{\alpha}` renders.
        assert!(ok("{«\\al»}", "\\alpha"));
    }

    #[test]
    fn a_broken_suffix_does_not_suppress() {
        // `\alpha x }`: "Expected 'EOF', got '}'", as `x }` alone gives.
        assert!(ok("«\\al» x }", "\\alpha"));
        // `\alpha \foo`: "Undefined control sequence: \foo".
        assert!(ok("«\\al» \\foo", "\\alpha"));
        // Up to its broken part, what follows still counts: `{ x }` renders,
        // `{} x }}` does not.
        assert!(!ok("{«» x }}", "}"));
        // The new text itself must be read. `\foo }`: undefined.
        assert!(!ok("«\\fo» }", "\\foo"));
    }

    #[test]
    fn words_are_not_glued() {
        // `\alphax`: "Undefined control sequence". `\alpha x`: renders.
        assert!(!ok("«\\al»x", "\\alpha"));
        assert!(ok("«\\al»x", "\\alpha "));
        assert!(ok("«\\al» x", "\\alpha"));
        // `\alpha2`: renders.
        assert!(ok("«\\al»2", "\\alpha"));
        // `\alphax` again, from the other side.
        assert!(!ok("\\alpha«»", "x"));
        // `{x% }`: "Expected '}', got 'EOF'": the comment takes the brace.
        assert!(!ok("{x«» }", "%"));
        // It ends before what follows: `{x%\n}` renders.
        assert!(ok("{x«»\n}", "%"));
    }

    #[test]
    fn ranges_that_are_not_of_the_source() {
        let state = state_after("");
        assert!(!accepts(&state, "é", span(1, 2), "x"));
        assert!(!accepts(&state, "x", span(1, 0), "x"));
        assert!(!accepts(&state, "x", span(0, 2), "x"));
    }

    #[test]
    fn left_pair_before_a_right() {
        // `\left(\right) x \right)`: "Expected 'EOF', got '\right'".
        // `\left( x \right)`: renders.
        for marked in ["«\\left» x \\right)", "«\\lef» x \\right)"] {
            assert_shape(Some(Shape::Smaller), marked, "\\left(\\right)", "\\left(");
        }
        // The delimiter alone, after a typed `\left`; the results are the
        // same two.
        assert_shape(
            Some(Shape::Smaller),
            "\\left«» x \\right)",
            "(\\right)",
            "(",
        );
        // No `\right` follows: `\left(\right) x` renders (`\left( x` does
        // not).
        assert_shape(
            Some(Shape::Larger),
            "«\\lef» x",
            "\\left(\\right)",
            "\\left(",
        );
        // Nor does a whole pair count: `\left(\right) \left[ x \right]`
        // renders.
        assert_shape(
            Some(Shape::Larger),
            "«\\lef» \\left[ x \\right]",
            "\\left(\\right)",
            "\\left(",
        );
    }

    #[test]
    fn environment_name_before_its_end() {
        let larger = "aligned}  \\end{aligned}";
        // `\begin{aligned}  \end{aligned} x \end{aligned}`: "Expected 'EOF',
        // got '\end'". `\begin{aligned} x \end{aligned}`: renders.
        assert_shape(
            Some(Shape::Smaller),
            "\\begin{«al» x \\end{aligned}",
            larger,
            "aligned}",
        );
        // The auto-paired `}` is replaced; the results are the same two.
        assert_shape(
            Some(Shape::Smaller),
            "\\begin{«}» x \\end{aligned}",
            larger,
            "aligned}",
        );
        // With no `\end`, `\begin{aligned}  \end{aligned} x` renders.
        assert_shape(Some(Shape::Larger), "\\begin{«al» x", larger, "aligned}");
    }

    #[test]
    fn environment_template_before_its_end() {
        // `\begin{aligned}\end{aligned} x \end{aligned}`: "Expected 'EOF',
        // got '\end'". `\begin{aligned} x \end{aligned}`: renders.
        assert_shape(
            Some(Shape::Smaller),
            "«\\beg» x \\end{aligned}",
            "\\begin{aligned}\\end{aligned}",
            "\\begin{aligned}",
        );
        // `\begin{pmatrix}\end{pmatrix} a & b \end{pmatrix}`: "Expected
        // 'EOF', got '&'". `\begin{pmatrix} a & b \end{pmatrix}`: renders.
        assert_shape(
            Some(Shape::Smaller),
            "«\\pma» a & b \\end{pmatrix}",
            "\\begin{pmatrix}\\end{pmatrix}",
            "\\begin{pmatrix}",
        );
        // Another environment's `\end`: neither `\begin{pmatrix} a & b
        // \end{bmatrix}` ("Mismatch") nor the pair before it renders.
        assert_shape(
            None,
            "«\\pma» a & b \\end{bmatrix}",
            "\\begin{pmatrix}\\end{pmatrix}",
            "\\begin{pmatrix}",
        );
    }

    #[test]
    fn scripts_before_limits() {
        // `\sum_{}^{}\limits_{i}`: "Double subscript". `\sum\limits_{i}`:
        // renders.
        assert_shape(
            Some(Shape::Smaller),
            "«\\su»\\limits_{i}",
            "\\sum_{}^{}",
            "\\sum",
        );
    }

    #[test]
    fn the_outer_environment_keeps_the_pair() {
        // `\begin{aligned} \begin{pmatrix}\end{pmatrix} x \end{aligned}`, and
        // the same with `aligned` inside, render; without the inner `\end`
        // neither does.
        for name in ["aligned", "pmatrix"] {
            assert_shape(
                Some(Shape::Larger),
                "\\begin{aligned} «\\beg» x \\end{aligned}",
                &format!("\\begin{{{name}}}\\end{{{name}}}"),
                &format!("\\begin{{{name}}}"),
            );
        }
    }

    #[test]
    fn the_outer_left_keeps_the_pair() {
        // `\left( \left(\right) x \right)`: renders.
        // `\left( \left( x \right)`: "Expected '\right', got 'EOF'".
        assert_shape(
            Some(Shape::Larger),
            "\\left( «\\lef» x \\right)",
            "\\left(\\right)",
            "\\left(",
        );
    }

    #[test]
    fn a_refused_larger_shape_falls_back() {
        // `x^\sqrt{}`: "no arguments as superscript". `x^{\sqrt{}}`: renders.
        assert_shape(Some(Shape::Smaller), "x^«\\sq»", "\\sqrt{}", "{\\sqrt{}}");
        // `x^\sqrt`: the same error.
        assert_shape(None, "x^«\\sq»", "\\sqrt{}", "\\sqrt");
    }

    #[test]
    fn a_far_closer_is_still_seen() {
        // Some 80 tokens. `{a + … + a}}`: "Expected 'EOF', got '}'", and the
        // like for `\right` and `\end`; without the second closer each
        // renders.
        let body = ["a"; 20].join(" + ");
        for (open, closer) in [
            ("{", "}"),
            ("\\left( ", "\\right)"),
            ("\\begin{aligned} ", "\\end{aligned}"),
        ] {
            assert!(
                !ok(&format!("{open}«» {body} {closer}"), closer),
                "{closer}"
            );
            assert!(ok(&format!("{open}«» {body}"), closer), "{closer}");
        }
        // `{\left( a + … + a}`: "Expected '\right', got '}'".
        assert!(!ok(&format!("{{«» {body}}}"), "\\left("));
    }

    #[test]
    fn a_far_outer_closer_still_takes_the_smaller_shape() {
        // The results are those of the short bodies above: the larger shape
        // does not render, the smaller does.
        let body = ["a"; 20].join(" + ");
        assert_shape(
            Some(Shape::Smaller),
            &format!("«\\lef» {body} \\right)"),
            "\\left(\\right)",
            "\\left(",
        );
        for typed in ["al", "}"] {
            assert_shape(
                Some(Shape::Smaller),
                &format!("\\begin{{«{typed}» {body} \\end{{aligned}}"),
                "aligned}  \\end{aligned}",
                "aligned}",
            );
        }
    }

    #[test]
    fn the_smaller_shape_reads_through_the_whole_outer_closer() {
        // Each stops at the last token of the closer. `\left( x \right y`:
        // "Invalid delimiter: 'y'". `\begin{pmatrix} a & b \end{pm}`:
        // "Mismatch: \begin{pmatrix} matched by \end{pm}".
        assert_shape(None, "«\\lef» x \\right y", "\\left(\\right)", "\\left(");
        assert_shape(
            None,
            "«\\pma» a & b \\end{pm}",
            "\\begin{pmatrix}\\end{pmatrix}",
            "\\begin{pmatrix}",
        );
    }

    #[test]
    fn an_inner_pair_is_not_the_outer_closer() {
        // As above, after a whole pair in what follows: the same errors.
        assert_shape(
            None,
            "«\\lef» \\left[ x \\right] \\right y",
            "\\left(\\right)",
            "\\left(",
        );
        assert_shape(
            None,
            "«\\pma» \\begin{matrix} c \\end{matrix} & b \\end{pm}",
            "\\begin{pmatrix}\\end{pmatrix}",
            "\\begin{pmatrix}",
        );
    }

    /// Runs `accepts_proposal` for `‸` as the cursor, with the context's
    /// replaced range `word` bytes long and ending there.
    fn proposed(marked: &str, word: usize, proposal: &Proposal) -> bool {
        let (before, after) = marked.split_once('‸').unwrap_or_else(|| panic!("{marked}"));
        let source = [before, after].concat();
        let cursor = before.len();
        let grammar = grammar();
        let state = state_after(&source[..cursor - word]);
        let context = CompletionContext {
            source: &source,
            selection: span(cursor, cursor),
            cursor,
            replace: span(cursor - word, cursor),
            mode: MathMode::Display,
            trigger: TriggerKind::Automatic,
            max_candidates: 5,
            kind: ContextKind::Other,
            state: &state,
            grammar: &grammar,
        };
        accepts_proposal(&context, proposal)
    }

    fn proposal(start: usize, end: usize, new_text: &str, source: CandidateSource) -> Proposal {
        Proposal::new(span(start, end), new_text, source)
    }

    #[test]
    fn a_proposal_covers_the_cursor() {
        // `x \alpha`: renders.
        let at = |start, end| proposal(start, end, "\\alpha", CandidateSource::Other);
        assert!(proposed("x \\al‸", 3, &at(2, 5)));
        // Starts before the context's range, ends before the cursor, ends
        // past the source.
        assert!(!proposed("x \\al‸", 3, &at(0, 5)));
        assert!(!proposed("x \\al‸", 3, &at(2, 4)));
        assert!(!proposed("x \\al‸", 3, &at(2, 6)));
        // Inside a character.
        let split = proposal(0, 1, "x", CandidateSource::Other);
        assert!(!proposed("‸é", 0, &split));
    }

    #[test]
    fn a_proposal_may_start_inside_the_typed_word() {
        // `\alpha`: renders.
        let rest = proposal(3, 3, "pha", CandidateSource::Model);
        assert!(proposed("\\al‸", 3, &rest));
        // `\intercal\limits_0`: "Limit controls must follow a math
        // operator". `\int\limits_0`, what was typed, renders, so
        // `\intercal` is what breaks it.
        let rest = proposal(4, 4, "ercal", CandidateSource::Model);
        assert!(!proposed("\\int‸\\limits_0", 4, &rest));
    }

    #[test]
    fn a_proposals_tab_stops_are_inside_its_text() {
        // `\hat{é}`: renders (`strict: 'ignore'`).
        let stops = |start, end| {
            proposal(0, 3, "\\hat{é}", CandidateSource::Other)
                .with_tab_stops(vec![TabStop::new(1, span(start, end))])
        };
        assert!(proposed("\\ha‸", 3, &stops(5, 7)));
        assert!(proposed("\\ha‸", 3, &stops(8, 8)));
        assert!(!proposed("\\ha‸", 3, &stops(5, 9)));
        assert!(!proposed("\\ha‸", 3, &stops(6, 7)));
        assert!(!proposed("\\ha‸", 3, &stops(7, 5)));
    }

    #[test]
    fn a_guess_must_extend_what_was_typed() {
        // `\alpha`, `\beta` and `x \beta` render.
        for source in [CandidateSource::Memory, CandidateSource::Model] {
            assert!(proposed("\\al‸", 3, &proposal(0, 3, "\\alpha", source)));
            assert!(!proposed("\\al‸", 3, &proposal(0, 3, "\\beta", source)));
            // Nothing typed is replaced.
            assert!(proposed("x ‸", 0, &proposal(2, 2, "\\beta", source)));
        }
        let other = proposal(0, 3, "\\beta", CandidateSource::Other);
        assert!(proposed("\\al‸", 3, &other));
    }

    #[test]
    fn a_proposal_has_no_blocked_or_denied_command() {
        let at = |text: &str, source| proposal(0, 0, text, source);
        // `\def\a{x}` renders, so only a model is refused it.
        assert!(proposed(
            "‸",
            0,
            &at("\\def\\a{x}", CandidateSource::Memory)
        ));
        assert!(!proposed(
            "‸",
            0,
            &at("\\def\\a{x}", CandidateSource::Model)
        ));
        assert!(!proposed("‸", 0, &at("\\url{a}", CandidateSource::Model)));
        assert!(!proposed("‸", 0, &at("\\verb|a|", CandidateSource::Model)));
        let blocked = katex_catalog::commands()
            .iter()
            .filter(|c| c.blocked.is_some());
        for command in blocked {
            let other = at(command.name, CandidateSource::Other);
            assert!(!proposed("‸", 0, &other), "{}", command.name);
        }
        // What the user typed is not held against it.
        let append = proposal(8, 8, "x", CandidateSource::Model);
        assert!(proposed("\\def\\a{y‸", 8, &append));
    }

    #[test]
    fn a_proposal_passes_steps_one_and_two() {
        // `\sum_{}_{i}`: "Double subscript".
        let double = proposal(0, 3, "\\sum_{}", CandidateSource::Model);
        assert!(!proposed("\\su‸_{i}", 3, &double));
        // `{a}}`: "Expected 'EOF', got '}'".
        let brace = proposal(2, 2, "}", CandidateSource::Model);
        assert!(!proposed("{a‸}", 0, &brace));
        // Step 3 is not for proposals: `\left(\right) x \right)` does not
        // render, and neither does the source without the pair.
        let pair = proposal(0, 4, "\\left(\\right)", CandidateSource::Other);
        assert!(proposed("\\lef‸ x \\right)", 4, &pair));
    }
}
