//! Runs `rust/fixtures/grammar/*.jsonl` through the grammar state. `KaTeX`
//! agrees with every line (`rust/oracle/check-fixtures.mjs`).

use std::fmt::Write as _;
use std::hint::black_box;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use katex_complete::grammar::{Grammar, Strictness, feed_source};
use katex_complete::{MathMode, Terminal, next_token};

#[path = "support/json.rs"]
mod json;
use json::{field, json_string};

/// Fixtures that need a construct the core machine does not read, with the
/// reason or the task that adds it. Valid ones are refused for now; invalid ones
/// must never be accepted, and are checked like any other. An entry that no
/// fixture needs any more fails the test.
const OUT_OF_SCOPE: &[(&str, &str)] = &[
    (
        "\\raisebox1em xy",
        "design 13: KaTeX loses a token to its lookahead",
    ),
    (
        "\\tmspace{+}{1em}{1em}",
        "design 13: \\tmspace splices its sizes unbraced",
    ),
    (
        "\\text{\\tmspace{+}{1mu}{1mu}}",
        "design 13: \\tmspace splices its sizes unbraced",
    ),
    (
        "\\text{\\tmspace{+}{1em}{1mu}}",
        "design 13: \\tmspace splices its sizes unbraced",
    ),
    (
        "\\tmspace{+}{1mu}{1em}",
        "design 13: \\tmspace splices its sizes unbraced",
    ),
    (
        "\\text{\\tmspace{+}{1mu}{1em}}",
        "design 13: \\tmspace splices its sizes unbraced",
    ),
    (
        "\\tmspace{+}{1mu}{1mu}",
        "design 13: \\tmspace splices its sizes unbraced",
    ),
    (
        "\\begin{CD}a\\over b\\end{CD}",
        "design 13: infix at the top of a CD cell",
    ),
    (
        "\\pmod\\frac12",
        "design 13: depends on the lookahead of the expansion",
    ),
    (
        "\\genfrac{}{a!}{0pt}{}{a}{b}",
        "design 13: `!` or `?` beside other content in a \\genfrac delimiter",
    ),
    (
        "\\mathchoice\\dotsb{}{}{}",
        "design 13: dots that look ahead, unbraced in \\mathchoice",
    ),
    (
        "\\begin{alignedat}{513}a\\end{alignedat}",
        "design 13: the alignat number is capped",
    ),
    (
        "\\begin{CD}A@_a>b>B\\end{CD}",
        "design 13: a script or prime before a CD arrow character",
    ),
    (
        "\\begin{CD}A@'a>b>B\\end{CD}",
        "design 13: a script or prime before a CD arrow character",
    ),
    (
        "\\begin{CD}A@²a>b>B\\end{CD}",
        "design 13: a script or prime before a CD arrow character",
    ),
    (
        "\\textbf{\\texttt{$\\tag{1}$}}",
        "design 13: \\tag keeps the font around it",
    ),
    (
        "\\textbf{$\\tag{\\text{ℝ}}$}",
        "design 13: \\tag keeps the font around it",
    ),
    (
        "\\texttt{$\\tag{\\textbf{a}}$}",
        "design 13: \\tag keeps the font around it",
    ),
    (
        "\\renewcommand\\mapsfrom{x}\\mapsfrom",
        "design 13: a name that KaTeX's own macros use is reserved",
    ),
    (
        "\\renewcommand{\\mathreflectbox}[1]{#1}\\mathreflectbox{x}",
        "design 13: a name that KaTeX's own macros use is reserved",
    ),
    (
        "\\renewcommand{↤}{x}↤",
        "over-strict: only an ASCII character or a command can be redefined",
    ),
    ("\\@char{65}", "over-strict: \\@char is not in the catalog"),
    ("\\@char{97}x", "over-strict: \\@char is not in the catalog"),
    (
        "\\big{\\def x{y} (}",
        "over-strict: a definition inside a braced \\big delimiter",
    ),
    (
        "\\big{\\def\\x{y} (}",
        "over-strict: a definition inside a braced \\big delimiter",
    ),
    (
        "\\big{\\futurelet\\s(}",
        "over-strict: a definition inside a braced \\big delimiter",
    ),
];

struct Fixture {
    source: String,
    display: bool,
    valid: bool,
    strict: Option<Strictness>,
}

fn fixtures() -> Vec<Fixture> {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/grammar");
    let mut paths: Vec<_> = std::fs::read_dir(&directory)
        .unwrap_or_else(|e| panic!("{}: {e}", directory.display()))
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| path.extension().is_some_and(|e| e == "jsonl"))
        .collect();
    paths.sort();
    let mut all = Vec::new();
    for path in paths {
        let text =
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        for line in text.lines().filter(|line| !line.trim().is_empty()) {
            let parse = || {
                Some(Fixture {
                    source: json_string(field(line, "source")?)?,
                    display: field(line, "display")?.starts_with("true"),
                    valid: field(line, "valid")?.starts_with("true"),
                    strict: match field(line, "strict") {
                        None => None,
                        Some(value) => Some(match json_string(value)?.as_str() {
                            "error" => Strictness::Error,
                            _ => Strictness::Default,
                        }),
                    },
                })
            };
            all.push(parse().unwrap_or_else(|| panic!("bad fixture {line}")));
        }
    }
    assert!(!all.is_empty());
    all
}

fn grammar(display: bool, strictness: Strictness) -> Arc<Grammar> {
    let mode = if display {
        MathMode::Display
    } else {
        MathMode::Inline
    };
    Grammar::new(mode, strictness, &[]).unwrap_or_else(|e| panic!("{e:?}"))
}

#[test]
fn fixtures_agree_with_the_core_machine() {
    let mut failures = String::new();
    let (mut passed, mut skipped) = (0, 0);
    let mut needed = [false; OUT_OF_SCOPE.len()];
    for fixture in fixtures() {
        let out_of_scope = OUT_OF_SCOPE.iter().position(|&(s, _)| s == fixture.source);
        let settings = match fixture.strict {
            Some(one) => vec![one],
            None => vec![Strictness::Error, Strictness::Default],
        };
        for strictness in settings {
            let mut state = grammar(fixture.display, strictness).start();
            let result = feed_source(&mut state, &fixture.source);
            let accepted = result.is_ok() && state.is_complete();
            if let Some(entry) = out_of_scope.filter(|_| fixture.valid && !accepted) {
                needed[entry] = true;
                skipped += 1;
            } else if accepted == fixture.valid {
                passed += 1;
            } else {
                let _ = writeln!(
                    failures,
                    "{strictness:?} display={} valid={} {:?}: {result:?}",
                    fixture.display, fixture.valid, fixture.source
                );
            }
        }
    }
    println!("in scope passed: {passed}; out of scope skipped: {skipped}");
    for (&(source, _), needed) in OUT_OF_SCOPE.iter().zip(needed) {
        if !needed {
            let _ = writeln!(failures, "stale OUT_OF_SCOPE entry {source:?}");
        }
    }
    assert!(failures.is_empty(), "{failures}");
}

/// Report only: how much of the corpus is read, and the time per token.
/// `cargo test --release --test core_fixtures -- --ignored --nocapture`
#[test]
#[ignore = "a measurement, not a check"]
#[allow(clippy::cast_precision_loss)] // Token counts are far below 2^52.
fn corpus_coverage_and_speed() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/corpus.jsonl");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let grammars = [
        grammar(false, Strictness::Default),
        grammar(true, Strictness::Default),
    ];
    let corpus: Vec<(String, bool)> = text
        .lines()
        .filter_map(|line| {
            let source = json_string(field(line, "source")?)?;
            Some((source, field(line, "display")?.starts_with("true")))
        })
        .collect();

    let mut accepted = Vec::new();
    for (source, display) in &corpus {
        let mut state = grammars[usize::from(*display)].start();
        if feed_source(&mut state, source).is_ok() && state.is_complete() {
            accepted.push((source, *display));
        }
    }
    println!("corpus: {} of {} accepted", accepted.len(), corpus.len());

    // The terminals each formula feeds, lexed ahead of the clock.
    let inputs: Vec<(Vec<Terminal<'_>>, bool)> = corpus
        .iter()
        .map(|(source, display)| {
            let mut state = grammars[usize::from(*display)].start();
            let mut terminals = Vec::new();
            let mut at = 0;
            while let Some(token) = next_token(source, at, state.lex_mode()) {
                if state.feed(token.terminal()).is_err() {
                    break;
                }
                terminals.push(token.terminal());
                at = token.span.end as usize;
            }
            (terminals, *display)
        })
        .collect();
    let mut tokens = 0usize;
    let start = Instant::now();
    for _ in 0..200 {
        for (terminals, display) in &inputs {
            let mut state = grammars[usize::from(*display)].start();
            for &terminal in terminals {
                black_box(state.feed(black_box(terminal))).ok();
                tokens += 1;
            }
            black_box(&state);
        }
    }
    let elapsed = start.elapsed();
    println!(
        "{tokens} tokens fed: {:.1} ns per token, state start included",
        elapsed.as_secs_f64() * 1e9 / tokens as f64
    );
}
