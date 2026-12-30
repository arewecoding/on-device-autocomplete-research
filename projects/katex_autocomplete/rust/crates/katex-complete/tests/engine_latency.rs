//! The time of each keystroke while every formula of the corpus is typed
//! (`docs/rust-engine-design.md`, section 12).
//!
//! ```sh
//! cargo test --release -p katex-complete --test engine_latency -- --ignored --nocapture
//! ```
//!
//! The 99th percentile must stay under the budget: 1 ms for a source of up to
//! 200 characters, 5 ms for one of up to 4,000. A keystroke is timed three
//! times and the best taken, so that what else the machine does is not
//! counted.
//!
//! With `KATEX_LATENCY_REPORT_ONLY=1`, as CI sets it, a miss of the budget is
//! printed as a GitHub Actions warning and the test passes. Everything else
//! that can fail still fails.
//!
//! The corpus has no long formula, so long sources are made of its formulas,
//! one after the other, and typed at every [`SAMPLE`]th character.

use std::hint::black_box;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use katex_complete::grammar::{GrammarState, feed_source};
use katex_complete::{CompletionRequest, Engine, EngineConfig, MathMode};

#[path = "support/json.rs"]
mod json;

/// The calls that one keystroke is timed by.
const RUNS: usize = 3;

/// The lengths, in characters, of the sources made of formulas of the corpus.
const LONG: [usize; 3] = [1000, 2000, 4000];

/// How many sources of each of those lengths are made for each mode.
const SOURCES: usize = 4;

/// Every how manyth character of a long source is timed.
const SAMPLE: usize = 41;

/// The longest source of each budget, in characters, and the budget.
const BUDGETS: [(usize, Duration); 2] = [
    (200, Duration::from_millis(1)),
    (4000, Duration::from_millis(5)),
];

/// The formulas of the corpus, each with whether it is display math.
fn corpus() -> Vec<(String, MathMode)> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/corpus.jsonl");
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{e}"));
    let rows: Vec<_> = text
        .lines()
        .filter_map(|line| {
            let source = json::field(line, "source").and_then(json::json_string)?;
            let display = json::field(line, "display").is_some_and(|d| d.starts_with("true"));
            let mode = if display {
                MathMode::Display
            } else {
                MathMode::Inline
            };
            Some((source, mode))
        })
        .collect();
    assert!(rows.len() > 2_300, "{} rows", rows.len());
    rows
}

/// Sources of up to each length of [`LONG`], made of formulas of the corpus
/// that leave nothing open. One that the source so far cannot take, such as a
/// second `\tag`, is left out, so that the source reads and what is typed at
/// its end is offered something.
fn long(engine: &Engine, rows: &[(String, MathMode)]) -> Vec<(String, MathMode)> {
    let mut sources = Vec::new();
    for mode in [MathMode::Inline, MathMode::Display] {
        let grammar = engine.grammar(mode);
        let closed = |state: &GrammarState| {
            let closers = state.closers();
            closers.complete && closers.suffix.is_empty()
        };
        let mut formulas = rows
            .iter()
            .filter(|(source, its)| *its == mode && !source.contains('%'))
            .map(|(source, _)| source.as_str())
            // A mode has too few formulas for all of its sources.
            .cycle();
        for most in LONG {
            for _ in 0..SOURCES {
                let mut joined = String::new();
                let mut state = grammar.start();
                let mut length = 0;
                for formula in formulas.by_ref() {
                    let more = formula.chars().count() + 1;
                    if length + more > most {
                        break;
                    }
                    let mut next = state.clone();
                    let spaced = [formula, " "].concat();
                    if feed_source(&mut next, &spaced).is_ok() && closed(&next) {
                        joined.push_str(&spaced);
                        length += more;
                        state = next;
                    }
                }
                assert!(length > most / 2, "{length} of {most} characters");
                sources.push((joined, mode));
            }
        }
    }
    sources
}

/// One timed keystroke.
struct Stroke {
    time: Duration,
    row: usize,
    cursor: usize,
}

#[test]
#[ignore = "a measurement; run with --release"]
fn typing_the_corpus_stays_within_the_budget() {
    let release = !cfg!(debug_assertions);
    assert!(release, "the budget is for a release build: add --release");
    let engine = Engine::new(EngineConfig::default()).unwrap_or_else(|e| panic!("{e}"));
    let rows = corpus();
    let mut strokes: [Vec<Stroke>; 2] = [Vec::new(), Vec::new()];
    let mut longer = 0;
    let corpus_rows = rows.len();
    let mut all = rows;
    all.extend(long(&engine, &all));
    let rows = all;
    for (row, (source, mode)) in rows.iter().enumerate() {
        let every = if row < corpus_rows { 1 } else { SAMPLE };
        let ends = source.char_indices().map(|(at, c)| at + c.len_utf8());
        for (typed, end) in ends.enumerate().skip(every - 1).step_by(every) {
            let Some(bucket) = BUDGETS.iter().position(|&(most, _)| typed < most) else {
                longer += 1;
                continue;
            };
            let request = CompletionRequest::new(&source[..end], end).with_mode(*mode);
            let mut time = Duration::MAX;
            for _ in 0..RUNS {
                let start = Instant::now();
                let response = engine.complete(black_box(&request));
                time = time.min(start.elapsed());
                assert!(
                    black_box(response).is_ok(),
                    "an engine error at byte {end} of {source:?}"
                );
            }
            strokes[bucket].push(Stroke {
                time,
                row,
                cursor: end,
            });
        }
    }

    let mut over = Vec::new();
    for ((most, budget), mut strokes) in BUDGETS.into_iter().zip(strokes) {
        if strokes.is_empty() {
            println!("up to {most} characters: no keystroke");
            continue;
        }
        strokes.sort_by_key(|stroke| stroke.time);
        let at = |percent: usize| strokes[(strokes.len() - 1) * percent / 100].time;
        let worst = &strokes[strokes.len() - 1];
        println!(
            "up to {most} characters: {} keystrokes, p50 {:?}, p99 {:?}, maximum {:?} at byte {} \
             of {:?}",
            strokes.len(),
            at(50),
            at(99),
            worst.time,
            worst.cursor,
            rows[worst.row].0.chars().take(120).collect::<String>(),
        );
        if at(99) >= budget {
            over.push((most, at(99)));
        }
    }
    println!("longer than 4000 characters: {longer} keystrokes, not timed");
    if std::env::var("KATEX_LATENCY_REPORT_ONLY").is_ok_and(|v| v == "1") {
        if !over.is_empty() {
            println!("::warning::engine_latency: p99 over the budget: {over:?}");
        }
    } else {
        assert!(over.is_empty(), "p99 over the budget: {over:?}");
    }
}
