//! Scores and order (design section 9), and preselection (9.1).
//!
//! A score is from 0 to 1. The functions that take a typed word return `None`
//! for a name that the word does not fit.

use std::cmp::Ordering;

use katex_catalog::{Command, Environment, Tier};

use super::popular::{environment_popularity, popularity};
use super::types::ContextKind;
use crate::grammar::Mode;

/// A closer of whose command two or more letters are typed.
pub(super) const CLOSER_TYPED: f32 = 0.99;
/// A command, macro or environment name that is typed in full.
const EXACT: f32 = 0.98;
/// The braces after a `^` or `_`.
pub(super) const SCRIPT_BRACES: f32 = 0.95;
/// A closer listed on request, with no word typed.
pub(super) const CLOSER_INVOKED: f32 = 0.93;
/// A host or formula macro that the word is a prefix of.
const MACRO_PREFIX: f32 = 0.90;
/// `(sel)`.
pub(super) const SELECTION_WRAP: f32 = 0.68;

/// The band of a core or popular name.
const COMMON: f32 = 0.70;
/// The band of any other name.
const OTHER: f32 = 0.50;
/// The band of a name that fits only without case.
const OTHER_CASE: f32 = 0.30;

/// How a typed word fits a name.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Fit {
    Full,
    Prefix,
    OtherCase,
}

fn fit(name: &str, typed: &str) -> Option<Fit> {
    if let Some(rest) = name.strip_prefix(typed) {
        return Some(if rest.is_empty() {
            Fit::Full
        } else {
            Fit::Prefix
        });
    }
    let head = name.get(..typed.len())?;
    head.eq_ignore_ascii_case(typed).then_some(Fit::OtherCase)
}

/// `false` only for a name that the word `typed` does not fit, which is most
/// of them and quick to tell.
pub(super) fn may_fit(name: &str, typed: &str) -> bool {
    fit(name, typed).is_some()
}

/// `0.001 * min(len - typed, 40)`.
fn length_term(name: &str, typed: &str) -> f32 {
    let untyped = name.len().saturating_sub(typed.len()).min(40);
    0.001 * f32::from(u8::try_from(untyped).unwrap_or(40))
}

/// A row of the table of section 9 that is marked "band".
fn banded(band: f32, pop: f32, name: &str, typed: &str) -> f32 {
    (band + 0.15 * pop - length_term(name, typed)).clamp(0.0, 1.0)
}

/// The score of a catalog command for the word `typed`, which has its `\`.
/// `mode` is that of the state before the word
/// ([`GrammarState::mode`](crate::GrammarState::mode)).
///
/// This ranks only: whether the command has a completion, and whether the
/// grammar takes it, is for the caller to ask.
pub(super) fn command(command: &Command, typed: &str, mode: Mode) -> Option<f32> {
    let name = command.name;
    let fit = fit(name, typed)?;
    if fit == Fit::OtherCase {
        return Some(banded(OTHER_CASE, popularity(name), name, typed));
    }
    let native = match mode {
        Mode::Math => command.facts.modes.math,
        Mode::Text => command.facts.modes.text,
    };
    let pop = popularity(name);
    if !native {
        return Some((0.40 + 0.05 * pop - length_term(name, typed)).clamp(0.0, 1.0));
    }
    if fit == Fit::Full {
        return Some(EXACT);
    }
    let core = command.completion.is_some_and(|c| c.tier == Tier::Core);
    let band = if core || pop > 0.0 { COMMON } else { OTHER };
    Some(banded(band, pop, name, typed))
}

/// The score of a host or formula macro. Both strings have the `\`.
pub(super) fn macro_name(name: &str, typed: &str) -> Option<f32> {
    Some(match fit(name, typed)? {
        Fit::Full => EXACT,
        Fit::Prefix => MACRO_PREFIX,
        Fit::OtherCase => banded(OTHER_CASE, popularity(name), name, typed),
    })
}

/// The score of an environment in `\begin{` or `\end{`, where `typed` is the
/// typed part of the name. Case must match.
pub(super) fn environment(environment: &Environment, typed: &str) -> Option<f32> {
    let name = environment.name;
    if !name.starts_with(typed) {
        return None;
    }
    if name == typed {
        return Some(EXACT);
    }
    let pop = environment_popularity(name);
    let band = if is_core(environment) || pop > 0.0 {
        COMMON
    } else {
        OTHER
    };
    Some(banded(band, pop, name, typed))
}

fn is_core(environment: &Environment) -> bool {
    environment.completion.is_some_and(|c| c.tier == Tier::Core)
}

/// The score of the template of an environment offered for its name typed as a
/// command, such as `\pma`.
pub(super) fn environment_shortcut(environment: &Environment) -> f32 {
    let base = if is_core(environment) { 0.20 } else { 0.15 };
    let length = u8::try_from(environment.name.len()).unwrap_or(u8::MAX);
    (base - 0.001 * f32::from(length)).clamp(0.0, 1.0)
}

/// `base - step * index`, at least 0.
fn stepped(base: f32, step: f32, index: usize) -> f32 {
    let index = f32::from(u16::try_from(index).unwrap_or(u16::MAX));
    (base - step * index).clamp(0.0, 1.0)
}

/// The score of the `index`th `\beg` template: that of the `index`th core
/// environment of [`ENV_ORDER`](super::popular::ENV_ORDER).
pub(super) fn begin_template(index: usize) -> f32 {
    stepped(0.60, 0.005, index)
}

/// The score of the delimiter at `index` in the order of section 6.2, counted
/// over all delimiters, before any filtering.
pub(super) fn delimiter(index: usize) -> f32 {
    stepped(0.95, 0.005, index)
}

/// The score of the `index`th `\left` pair, where `left` is the score of
/// `\left` itself.
pub(super) fn left_pair(left: f32, index: usize) -> f32 {
    stepped(left, 0.0005, index)
}

/// The score of a provider's proposal. A confidence that is NaN counts as 0,
/// and one outside 0 to 1 is clamped.
pub(super) fn proposal(confidence: f32) -> f32 {
    let confidence = if confidence.is_nan() {
        0.0
    } else {
        confidence.clamp(0.0, 1.0)
    };
    (0.55 + 0.40 * confidence).min(0.93)
}

/// The order of two candidates, each as its score and label: the higher score,
/// then the shorter label, then byte order. `Less` comes first.
pub(super) fn order(a: (f32, &str), b: (f32, &str)) -> Ordering {
    b.0.total_cmp(&a.0)
        .then_with(|| a.1.len().cmp(&b.1.len()))
        .then_with(|| a.1.cmp(b.1))
}

/// Whether Enter may accept the first candidate (section 9.1).
///
/// `first` is the new text of the best candidate, if there is one, and
/// `replaced` the source text of its range.
pub(super) fn preselect(kind: ContextKind<'_>, replaced: &str, first: Option<&str>) -> bool {
    let has_letter = |typed: &str| typed.chars().any(char::is_alphabetic);
    let typed = match kind {
        ContextKind::Command { prefix } | ContextKind::Delimiter { prefix } => has_letter(prefix),
        ContextKind::EnvironmentName { prefix, end } => end || has_letter(prefix),
        _ => false,
    };
    typed
        && first.is_some_and(|new_text| {
            new_text != replaced && !new_text.strip_prefix(replaced).is_some_and(only_scripts)
        })
}

/// Whether `text` is one or more empty scripts, `_{}` or `^{}`.
fn only_scripts(mut text: &str) -> bool {
    if text.is_empty() {
        return false;
    }
    while let Some(rest) = text
        .strip_prefix("_{}")
        .or_else(|| text.strip_prefix("^{}"))
    {
        text = rest;
    }
    text.is_empty()
}

#[cfg(test)]
mod tests {
    use std::cmp::Ordering;

    use katex_catalog::{Environment, Placement, commands, environments};

    use super::super::popular::{DELIMITER_ORDER, ENV_ORDER};
    use super::super::types::ContextKind;
    use super::{
        CLOSER_INVOKED, CLOSER_TYPED, EXACT, MACRO_PREFIX, SCRIPT_BRACES, SELECTION_WRAP,
        begin_template, command, delimiter, environment, environment_shortcut, left_pair,
        macro_name, order, preselect, proposal,
    };
    use crate::MathMode;
    use crate::grammar::{Grammar, Mode, Strictness, feed_source};

    fn near(score: f32, expected: f32) -> bool {
        (score - expected).abs() < 1e-6
    }

    fn scored(name: &str, typed: &str, mode: Mode) -> Option<f32> {
        command(
            katex_catalog::command(name).unwrap_or_else(|| panic!("{name}")),
            typed,
            mode,
        )
    }

    fn math(name: &str, typed: &str) -> f32 {
        scored(name, typed, Mode::Math).unwrap_or_else(|| panic!("{name} {typed}"))
    }

    fn pop(index: u8) -> f32 {
        let n = u16::try_from(super::super::popular::POPULAR.len()).unwrap_or(0);
        f32::from(n - u16::from(index)) / f32::from(n)
    }

    #[test]
    fn a_banded_score_adds_popularity_and_takes_length() {
        // `\frac` is first in `POPULAR`.
        assert!(near(math("\\frac", "\\fr"), 0.70 + 0.15 - 0.002));
        // Core, not popular.
        assert!(near(math("\\subseteq", "\\subs"), 0.70 - 0.004));
        // Popular, not core.
        assert!(near(math("\\cdots", "\\cd"), 0.70 + 0.15 * pop(42) - 0.003));
        // Neither.
        assert!(near(math("\\alef", "\\al"), 0.50 - 0.002));
        assert!(near(math("\\intop", "\\into"), 0.50 - 0.001));
    }

    #[test]
    fn the_length_term_stops_at_forty() {
        let long = format!("\\a{}", "b".repeat(100));
        assert!(near(super::banded(0.5, 0.0, &long, "\\a"), 0.46));
        assert!(near(super::banded(0.99, 1.0, "\\a", "\\a"), 1.0));
    }

    #[test]
    fn a_word_typed_in_full_is_exact_and_case_counts() {
        assert!(near(math("\\le", "\\le"), 0.98));
        assert!(near(math("\\Sigma", "\\s"), 0.30 - 0.004));
        // The same letters in another case are not exact.
        assert!(near(math("\\Sigma", "\\sigma"), 0.30));
        assert_eq!(scored("\\alpha", "\\b", Mode::Math), None);
        assert_eq!(scored("\\le", "\\leq", Mode::Math), None);
    }

    #[test]
    fn a_command_outside_its_mode_is_demoted() {
        // A text cedilla: not exact, not common.
        assert!(near(math("\\c", "\\c"), 0.40));
        assert!(near(math("\\c", "\\"), 0.40 - 0.001));
        let text = scored("\\alpha", "\\al", Mode::Text).unwrap_or(0.0);
        assert!(near(text, 0.40 + 0.05 * pop(6) - 0.003));
        assert!(near(scored("\\c", "\\c", Mode::Text).unwrap_or(0.0), 0.98));
    }

    #[test]
    fn macros_environments_and_fixed_rows() {
        assert_eq!(macro_name("\\RR", "\\RR"), Some(0.98));
        assert_eq!(macro_name("\\RR", "\\R"), Some(0.90));
        assert!(macro_name("\\RR", "\\r").is_some_and(|s| near(s, 0.299)));
        assert_eq!(macro_name("\\RR", "\\x"), None);

        let env = |name| katex_catalog::environment(name).unwrap_or_else(|| panic!("{name}"));
        assert_eq!(environment(env("aligned"), "aligned"), Some(0.98));
        let score = |name, typed| environment(env(name), typed).unwrap_or(0.0);
        assert!(near(score("aligned", "al"), 0.70 + 0.15 - 0.005));
        // In `ENV_ORDER`, without completion.
        assert!(near(score("align", "al"), 0.70 + 0.15 * 0.5 - 0.003));
        // Core, and extended outside the list.
        assert!(near(score("alignat", "al"), 0.50 - 0.005));
        assert!(near(score("Bmatrix", ""), 0.50 - 0.007));
        assert_eq!(environment(env("Bmatrix"), "bm"), None);

        assert!(near(environment_shortcut(env("pmatrix")), 0.193));
        assert!(near(environment_shortcut(env("pmatrix*")), 0.142));
        assert!(near(begin_template(2), 0.59));
        assert!(near(delimiter(0), 0.95));
        assert!(near(delimiter(8), 0.91));
        assert!(near(left_pair(0.98, 3), 0.9785));
        assert!(near(proposal(0.5), 0.75));
        assert!(near(proposal(1.0), 0.93));
        assert!(near(proposal(f32::NAN), 0.55));
        assert!(near(proposal(-4.0), 0.55));

        // The rows that are the score itself, from the top.
        let rows = [
            CLOSER_TYPED,
            EXACT,
            SCRIPT_BRACES,
            CLOSER_INVOKED,
            MACRO_PREFIX,
            SELECTION_WRAP,
        ];
        assert!(rows.is_sorted_by(|a, b| a > b));
    }

    #[test]
    fn ties_go_to_the_shorter_label_then_byte_order() {
        assert_eq!(order((0.7, "\\zz"), (0.5, "\\a")), Ordering::Less);
        assert_eq!(order((0.5, "\\zz"), (0.5, "\\aaa")), Ordering::Less);
        assert_eq!(order((0.5, "\\aa"), (0.5, "\\AA")), Ordering::Greater);
        assert_eq!(order((0.5, "\\aa"), (0.5, "\\aa")), Ordering::Equal);
    }

    fn grammar(mode: MathMode) -> std::sync::Arc<Grammar> {
        Grammar::new(mode, Strictness::default(), &[]).unwrap_or_else(|e| panic!("{e}"))
    }

    fn top(mut list: Vec<(f32, String)>) -> Vec<String> {
        list.sort_by(|a, b| order((a.0, &a.1), (b.0, &b.1)));
        list.into_iter().take(3).map(|(_, label)| label).collect()
    }

    /// The candidates for the command word `typed` after `before`: the catalog
    /// commands whose bare name the grammar takes there, `\left` as its pairs,
    /// and from two letters on the environment templates. Shapes are not tried.
    fn words(before: &str, typed: &str) -> Vec<(f32, String)> {
        let mut state = grammar(MathMode::Inline).start();
        assert!(feed_source(&mut state, before).is_ok(), "{before}");
        let mut list = Vec::new();
        for entry in commands().iter().filter(|c| c.completion.is_some()) {
            let Some(score) = command(entry, typed, state.mode()) else {
                continue;
            };
            if feed_source(&mut state.clone(), entry.name).is_err() {
                continue;
            }
            if entry.name == "\\left" {
                let pairs = ["()", "[]", "\\{\\}", "||"];
                let listed = if typed == entry.name { pairs.len() } else { 1 };
                for (i, pair) in pairs.iter().take(listed).enumerate() {
                    list.push((left_pair(score, i), format!("\\left{pair}")));
                }
            } else {
                list.push((score, entry.name.to_owned()));
            }
        }
        let name = &typed[1..];
        if name.len() >= 2 && state.mode() == Mode::Math {
            for env in offered(MathMode::Inline).filter(|e| e.name.starts_with(name)) {
                list.push((environment_shortcut(env), env.name.to_owned()));
            }
        }
        list
    }

    fn offered(mode: MathMode) -> impl Iterator<Item = &'static Environment> {
        environments().iter().filter(move |e| match e.placement {
            Placement::Inline => true,
            Placement::DisplayOnly => mode == MathMode::Display,
            Placement::Unrenderable => false,
        })
    }

    #[test]
    fn the_command_rows_of_section_9_2() {
        let rows: &[(&str, &str, &[&str])] = &[
            ("", "\\al", &["\\alpha", "\\alef", "\\aleph"]),
            ("", "\\s", &["\\sqrt", "\\sum", "\\sin"]),
            ("", "\\sq", &["\\sqrt", "\\sqcap", "\\sqcup"]),
            ("", "\\fr", &["\\frac", "\\frak", "\\frown"]),
            ("", "\\df", &["\\dfrac"]),
            ("", "\\e", &["\\exp", "\\epsilon", "\\exists"]),
            ("", "\\le", &["\\le", "\\left()", "\\leq"]),
            ("x \\in ", "\\R", &["\\R", "\\Rightarrow", "\\Re"]),
            ("", "\\be", &["\\beta", "\\beth", "\\because"]),
            ("", "\\in", &["\\in", "\\int", "\\infty"]),
            ("", "\\su", &["\\sum", "\\subset", "\\subseteq"]),
            ("", "\\int", &["\\int", "\\intop", "\\intercal"]),
            ("", "\\c", &["\\cdot", "\\cos", "\\cdots"]),
            ("", "\\cd", &["\\cdot", "\\cdots", "\\cdotp"]),
            ("", "\\m", &["\\mathbf", "\\mathbb", "\\mathcal"]),
            ("", "\\p", &["\\partial", "\\pi", "\\phi"]),
            ("", "\\l", &["\\left()", "\\lim", "\\leq"]),
            ("", "\\left", &["\\left()", "\\left[]", "\\left\\{\\}"]),
            ("", "\\th", &["\\th", "\\theta", "\\thetasym"]),
            ("", "\\ne", &["\\ne", "\\neq", "\\neg"]),
            ("", "\\la", &["\\lambda", "\\langle", "\\land"]),
            ("", "\\pm", &["\\pm", "\\pmb", "\\pmod"]),
            ("", "\\pma", &["pmatrix", "pmatrix*"]),
            (
                "{ \\begin{matrix} a & ",
                "\\al",
                &["\\alpha", "\\alef", "\\aleph"],
            ),
            ("\\text{", "\\a", &["\\aa", "\\ae", "\\AA"]),
            ("\\left( ", "\\mi", &["\\mid", "\\min", "\\middle"]),
            (
                "",
                "\\ri",
                &["\\rightarrow", "\\risingdotseq", "\\rightarrowtail"],
            ),
            (
                "\\begin{aligned} a ",
                "\\e",
                &["\\exp", "\\epsilon", "\\exists"],
            ),
            ("\\left( ", "\\r", &["\\right", "\\rangle", "\\rightarrow"]),
        ];
        for &(before, typed, expected) in rows {
            assert_eq!(top(words(before, typed)), expected, "{before}{typed}");
        }
    }

    #[test]
    fn a_host_macro_and_a_closer_take_their_places() {
        let mut list = words("x \\in ", "\\R");
        list.extend(macro_name("\\RR", "\\R").map(|s| (s, "\\RR".to_owned())));
        assert_eq!(top(list), ["\\R", "\\RR", "\\Rightarrow"]);
        let mut list = words("\\left( x ", "\\ri");
        list.push((CLOSER_TYPED, "\\right)".to_owned()));
        assert_eq!(top(list), ["\\right)", "\\right", "\\rightarrow"]);
    }

    #[test]
    fn the_environment_and_delimiter_rows_of_section_9_2() {
        let names = |typed: &str, mode| {
            let scores =
                offered(mode).filter_map(|e| environment(e, typed).map(|s| (s, e.name.to_owned())));
            top(scores.collect())
        };
        assert_eq!(names("", MathMode::Inline), ["aligned", "pmatrix", "cases"]);
        assert_eq!(names("p", MathMode::Inline), ["pmatrix", "pmatrix*"]);
        assert_eq!(
            names("al", MathMode::Display),
            ["aligned", "align", "align*"]
        );

        // `\beg`: the core environments of `ENV_ORDER`.
        let core = ENV_ORDER
            .iter()
            .filter_map(|name| katex_catalog::environment(name))
            .filter(|e| super::is_core(e));
        let templates: Vec<_> = core
            .enumerate()
            .map(|(i, e)| (begin_template(i), e.name.to_owned()))
            .collect();
        assert_eq!(templates.len(), 5);
        assert_eq!(top(templates), ["aligned", "pmatrix", "cases"]);

        let delimiters = DELIMITER_ORDER.iter().enumerate();
        let delimiters = delimiters.map(|(i, &d)| (delimiter(i), d.to_owned()));
        assert_eq!(top(delimiters.collect()), ["(", "[", "\\{"]);
    }

    #[test]
    fn preselect_needs_a_typed_letter_and_a_change() {
        let command = |prefix| ContextKind::Command { prefix };
        assert!(preselect(command("\\al"), "\\al", Some("\\alpha")));
        assert!(!preselect(command("\\al"), "\\al", None));
        assert!(!preselect(command("\\"), "\\", Some("\\frac{}{}")));
        assert!(!preselect(command("\\alpha"), "\\alpha", Some("\\alpha")));
        let delimiter = |prefix| ContextKind::Delimiter { prefix };
        assert!(preselect(delimiter("\\la"), "\\la", Some("\\langle")));
        assert!(!preselect(delimiter(""), "", Some("(")));
        let name = |prefix, end| ContextKind::EnvironmentName { prefix, end };
        assert!(preselect(name("al", false), "al", Some("aligned}")));
        assert!(!preselect(name("", false), "", Some("aligned}")));
        assert!(preselect(name("", true), "", Some("aligned}")));
        assert!(!preselect(
            name("aligned", true),
            "aligned}",
            Some("aligned}")
        ));
        for kind in [
            ContextKind::Script { operator: '^' },
            ContextKind::Selection { text: "ab" },
            ContextKind::Other,
        ] {
            assert!(!preselect(kind, "", Some("{}")), "{kind:?}");
        }
    }

    #[test]
    fn preselect_leaves_enter_alone_where_only_scripts_would_be_added() {
        for (typed, new_text, expected) in [
            ("\\int", "\\int_{}^{}", false),
            ("\\sum", "\\sum_{}^{}", false),
            ("\\lim", "\\lim_{}", false),
            ("\\su", "\\sum_{}^{}", true),
            ("\\sqrt", "\\sqrt{}", true),
            ("\\sum", "{\\sum_{}^{}}", true),
        ] {
            let kind = ContextKind::Command { prefix: typed };
            assert_eq!(
                preselect(kind, typed, Some(new_text)),
                expected,
                "{new_text}"
            );
        }
    }
}
