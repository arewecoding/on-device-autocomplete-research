//! `\TextOrMath`: the first argument in text, the second in math, and the
//! other one is taken as tokens and never read. The verdicts are `KaTeX`
//! 0.19.1's.

use katex_complete::MathMode;
use katex_complete::grammar::{Grammar, Strictness, feed_source};

/// Whether the whole source is read and complete.
fn reads(source: &str) -> bool {
    let grammar =
        Grammar::new(MathMode::Inline, Strictness::Default, &[]).unwrap_or_else(|e| panic!("{e}"));
    let mut state = grammar.start();
    feed_source(&mut state, source).is_ok() && state.is_complete()
}

#[test]
fn the_argument_of_the_mode_is_read() {
    for source in [
        r"\TextOrMath{x}{x}",
        r"\TextOrMath ab",
        r"\text{\TextOrMath ab}",
        r"\TextOrMath{}{}",
        r"a\TextOrMath{x}{^2}",
        r"\TextOrMath{x}{y}^2",
        r"\sum\TextOrMath{}{\limits}_1",
        r"\TextOrMath{x}{\frac}{a}{b}",
        r"\TextOrMath{x}{\left(} y \right)",
        r"\TextOrMath{x}{\TextOrMath{y}{z}}",
        r"\text{\TextOrMath{a}{\alpha}}",
        r"\text{$\TextOrMath{\ae}{x}$}",
        r"\text{a}\TextOrMath{\ae}{x}",
        // The other argument is only counted.
        r"\TextOrMath{\frac}{x}",
        r"\TextOrMath{\undefinedz \begin{q}{}^^}{x}",
        r"\text{\TextOrMath{x}{\alpha \right}}",
    ] {
        assert!(reads(source), "{source}");
    }
}

#[test]
fn what_katex_refuses_is_refused() {
    for source in [
        r"\TextOrMath",
        r"\TextOrMath{x}",
        r"\TextOrMath{x}{",
        r"\TextOrMath}{x}",
        r"\text{\TextOrMath{\alpha}{x}}",
        r"\text{\TextOrMath{\hat}{x}a}",
        r"\frac\TextOrMath abc",
        r"\text\TextOrMath{a}{b}",
    ] {
        assert!(!reads(source), "{source}");
    }
}

#[test]
fn the_closers_fill_in_both_arguments() {
    let grammar =
        Grammar::new(MathMode::Inline, Strictness::Default, &[]).unwrap_or_else(|e| panic!("{e}"));
    for (source, suffix) in [
        (r"\TextOrMath{", "}{}"),
        (r"\TextOrMath{x", "}{}"),
        (r"\TextOrMath{x}{y", "}"),
        (r"\text{\TextOrMath{a", "}{}}"),
    ] {
        let mut state = grammar.start();
        assert!(feed_source(&mut state, source).is_ok(), "{source}");
        assert_eq!(state.closers().suffix, suffix, "{source}");
    }
}

/// `KaTeX` renders the first two; the grammar reads the macro only by its own
/// name, and must not take an alias for a command without arguments.
#[test]
fn an_alias_is_not_an_ordinary_command() {
    for source in [
        r"\let\t\TextOrMath \t ab",
        r"\def\q{\TextOrMath} \q ab",
        r"\let\t\TextOrMath \t",
    ] {
        assert!(!reads(source), "{source}");
    }
}
