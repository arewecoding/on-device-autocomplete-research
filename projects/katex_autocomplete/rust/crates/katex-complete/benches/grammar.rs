//! The speed of the grammar (design section 10).
//!
//! ```sh
//! cargo bench -p katex-complete
//! ```
//!
//! `feed/corpus` has the number of tokens as its throughput, so the time of
//! one token is the inverse of the elements per second that it reports.

// `criterion_group!` makes a public function without documentation.
#![allow(missing_docs)]

use std::hint::black_box;
use std::path::Path;
use std::sync::Arc;

use criterion::{Criterion, Throughput, criterion_group, criterion_main};
use katex_catalog::commands;
use katex_complete::grammar::{
    Grammar, GrammarState, Strictness, TokenMask, Vocabulary, analyze, feed_source,
};
use katex_complete::{MathMode, PositionEncoding, Terminal, next_token};

/// One line of the long formula.
const LINE: &str = "\\frac{a_{i}^2}{\\sqrt[3]{x+1}} + \\left( \\sum_{k=0}^{n} \\binom{n}{k} \
                    \\right) \\cdot \\text{for all $x$} \\\\\n";

fn long_formula() -> String {
    format!("\\begin{{gathered}}{}\\end{{gathered}}", LINE.repeat(100))
}

/// Constructs that each leave several frames open.
const DEEP: &str = "\\left( \\begin{matrix} {\\frac{\\sqrt[\\text{$";

fn grammar(display: bool) -> Arc<Grammar> {
    let mode = if display {
        MathMode::Display
    } else {
        MathMode::Inline
    };
    Grammar::new(mode, Strictness::default(), &[]).unwrap_or_else(|e| panic!("{e:?}"))
}

fn state(grammar: &Arc<Grammar>, source: &str) -> GrammarState {
    let mut state = grammar.start();
    feed_source(&mut state, source).unwrap_or_else(|e| panic!("{source:?}: {e:?}"));
    state
}

/// The corpus as sources and whether each is display math.
fn corpus() -> Vec<(String, bool)> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/corpus.jsonl");
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{e}"));
    text.lines().filter_map(record).collect()
}

/// A line of the corpus: `{"source":"...","display":false,...}`.
fn record(line: &str) -> Option<(String, bool)> {
    let mut chars = line.strip_prefix("{\"source\":\"")?.chars();
    let mut source = String::new();
    loop {
        match chars.next()? {
            '"' => break,
            '\\' => source.push(match chars.next()? {
                'n' => '\n',
                'r' => '\r',
                't' => '\t',
                'u' => {
                    let digits: String = chars.by_ref().take(4).collect();
                    char::from_u32(u32::from_str_radix(&digits, 16).ok()?)?
                }
                other => other,
            }),
            other => source.push(other),
        }
    }
    Some((source, chars.as_str().starts_with(",\"display\":true")))
}

/// The terminals of a source, up to the first one that is refused.
fn terminals<'s>(grammar: &Arc<Grammar>, source: &'s str) -> Vec<Terminal<'s>> {
    let mut state = grammar.start();
    let mut terminals = Vec::new();
    let mut at = 0;
    while let Some(token) = next_token(source, at, state.lex_mode()) {
        if state.feed(token.terminal()).is_err() {
            break;
        }
        terminals.push(token.terminal());
        at = token.span.end as usize;
    }
    terminals
}

fn feed(c: &mut Criterion) {
    let grammars = [grammar(false), grammar(true)];
    let corpus = corpus();
    let inputs: Vec<(&Arc<Grammar>, Vec<Terminal<'_>>)> = corpus
        .iter()
        .map(|(source, display)| {
            let grammar = &grammars[usize::from(*display)];
            (grammar, terminals(grammar, source))
        })
        .collect();
    let tokens: usize = inputs.iter().map(|(_, terminals)| terminals.len()).sum();
    assert!(tokens > 10_000, "{tokens}");

    let mut group = c.benchmark_group("feed");
    group.throughput(Throughput::Elements(tokens as u64));
    group.bench_function("corpus", |b| {
        b.iter(|| {
            for (grammar, terminals) in &inputs {
                let mut state = grammar.start();
                for &terminal in terminals {
                    let _ = black_box(state.feed(terminal));
                }
                black_box(&state);
            }
        });
    });
    group.finish();
}

fn source_text(c: &mut Criterion) {
    let grammar = grammar(true);
    let source = long_formula();
    // It is all accepted.
    black_box(state(&grammar, &source));

    let mut group = c.benchmark_group("long_formula");
    group.throughput(Throughput::Bytes(source.len() as u64));
    group.bench_function("feed_source", |b| {
        b.iter(|| state(&grammar, black_box(&source)));
    });
    group.bench_function("analyze_at_end", |b| {
        b.iter(|| {
            analyze(
                black_box(&source),
                source.len(),
                PositionEncoding::Utf8,
                &grammar,
            )
        });
    });
    group.finish();
}

fn queries(c: &mut Criterion) {
    let grammar = grammar(false);
    let shallow = state(&grammar, "\\frac{a");
    let deep = state(&grammar, &DEEP.repeat(12));
    for (name, state) in [("shallow", &shallow), ("deep", &deep)] {
        assert!(state.closers().complete, "{name}");
        c.bench_function(&format!("closers/{name}"), |b| {
            b.iter(|| black_box(state).closers());
        });
        c.bench_function(&format!("allowed_next/{name}"), |b| {
            b.iter(|| black_box(state).allowed_next());
        });
    }
}

/// Catalog names, printable ASCII and commands with their brace.
fn vocabulary_tokens() -> Vec<String> {
    let mut tokens: Vec<String> = commands().iter().map(|c| c.name.to_owned()).collect();
    // A lone `\` breaks the tokenizer contract.
    tokens.extend((' '..='~').filter(|&c| c != '\\').map(|c| c.to_string()));
    tokens.extend(
        commands()
            .iter()
            .filter(|c| !c.args.is_empty())
            .map(|c| format!("{}{{", c.name)),
    );
    tokens
}

fn mask(c: &mut Criterion) {
    let grammar = grammar(false);
    let tokens = vocabulary_tokens();
    let tokens: Vec<&str> = tokens.iter().map(String::as_str).collect();
    let vocabulary = Vocabulary::new(&grammar, &tokens).unwrap_or_else(|e| panic!("{e}"));
    println!("mask: a vocabulary of {} tokens", vocabulary.len());
    let mut out = TokenMask::default();
    for (name, source) in [
        ("start", ""),
        ("in_argument", "\\frac{a+"),
        ("environment_name", "\\begin{al"),
        ("definition", "\\def\\a#1{"),
    ] {
        let state = state(&grammar, source);
        c.bench_function(&format!("mask/{name}"), |b| {
            b.iter(|| vocabulary.mask(black_box(&state), &mut out));
        });
    }
}

criterion_group!(benches, feed, source_text, queries, mask);
criterion_main!(benches);
