//! A seeded random walk that checks what needs no `KaTeX`: every prefix of an
//! accepted source is accepted and has closers, and the source with the
//! closers is complete. `npm run walk:check` renders the same kind of walk in
//! `KaTeX`.

#[path = "support/walker.rs"]
mod walker;

use std::sync::Arc;

use katex_complete::grammar::{Analysis, Grammar, Strictness, analyze, feed_source};
use katex_complete::{MathMode, PositionEncoding};
use walker::Walker;

fn check(grammar: &Arc<Grammar>, prefix: &str, analysis: &Analysis) {
    assert!(
        analysis.diagnostics.is_empty(),
        "{prefix:?}: {:?}",
        analysis.diagnostics
    );
    let closers = analysis.closers();
    assert!(closers.complete, "no closers for {prefix:?}");
    let steps: String = closers.steps.iter().map(|step| &*step.text).collect();
    assert_eq!(steps, closers.suffix, "{prefix:?}");

    let mut kept = prefix;
    if let Some(span) = analysis.partial {
        let (start, end) = (span.start as usize, span.end as usize);
        assert_eq!(end, prefix.len(), "{prefix:?}");
        assert!(prefix[start..].starts_with('\\'), "{prefix:?}");
        if let Some(replaced) = closers.replace_partial {
            assert_eq!(replaced, span, "{prefix:?}");
            assert!(
                closers.suffix.starts_with(&prefix[start..]),
                "{prefix:?} is not the start of {:?}",
                closers.suffix
            );
            kept = &prefix[..start];
        }
    } else {
        assert_eq!(closers.replace_partial, None, "{prefix:?}");
    }

    let completed = [kept, &closers.suffix].concat();
    let mut state = grammar.start();
    let fed = feed_source(&mut state, &completed);
    assert!(fed.is_ok(), "{prefix:?} -> {completed:?}: {fed:?}");
    assert!(state.is_complete(), "{prefix:?} -> {completed:?}");
    let again = analyze(&completed, completed.len(), PositionEncoding::Utf8, grammar);
    assert!(again.diagnostics.is_empty(), "{completed:?}");
    assert!(again.closers().complete, "{completed:?}");
}

#[test]
fn every_prefix_of_a_walk_can_be_completed() {
    let steps = if cfg!(debug_assertions) { 3000 } else { 10_000 };
    let mut hosted_steps = 0;
    let mut partial_words = 0;
    for (seed, mode, strictness) in [
        (1, MathMode::Inline, Strictness::Default),
        (2, MathMode::Display, Strictness::Default),
        (3, MathMode::Inline, Strictness::Error),
        (4, MathMode::Display, Strictness::Error),
    ] {
        let mut walker = Walker::new(seed, mode, strictness, 300);
        for _ in 0..steps {
            let visit = walker.visit();
            let grammar = walker.grammar(visit.hosted);
            check(grammar, &visit.source, &visit.analysis);
            let cut = analyze(&visit.source, visit.cut, PositionEncoding::Utf8, grammar);
            check(grammar, &visit.source[..visit.cut], &cut);
            hosted_steps += usize::from(visit.hosted);
            partial_words += usize::from(cut.partial.is_some());
        }
    }
    // The walk reaches what it is meant to.
    assert!(hosted_steps > steps / 10, "{hosted_steps}");
    assert!(partial_words > steps / 10, "{partial_words}");
}
