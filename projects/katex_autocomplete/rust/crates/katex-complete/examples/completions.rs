//! The producer of the completion oracle (design section 13.3).
//!
//! Every distinct formula of `rust/fixtures/corpus.jsonl` is cut at every
//! token boundary and at every position inside a control word, with the text
//! after the cut kept and dropped, in both math modes and under both
//! strictness settings. One request is one JSON line for
//! `rust/oracle/completion-check.mjs`. The cursor is at the cut. The trigger is
//! automatic, and at token boundaries also invoked.
//!
//! ```sh
//! cargo run --release --example completions -- [--sample N] [corpus.jsonl]
//! ```
//!
//! `--sample N` takes every Nth distinct formula. A line holds `id` (the
//! corpus line of the `formula`), `cursor`, `display`, `strict`, `kept`,
//! `invoked`, `source` and `items`: the candidates in order and then `close`.
//! An item has the edit (`start`, `end` and the plain `text`, in which tab
//! stops are not marked), whether the text before it can be completed
//! (`prefixReads`), the `edited` source and its closers: `suffix` goes at byte
//! `from`, and `replaced` says that it overwrites a word at the end. With
//! `kept` the line also says whether the grammar `reads` the source to its end
//! and gives the source's own closers as `from` and `suffix`.

use std::collections::BTreeSet;
use std::io::{self, Write};
use std::panic::{AssertUnwindSafe, catch_unwind};

use katex_complete::{
    AnalyzeRequest, Candidate, CompletionRequest, Engine, EngineConfig, MathMode, Strictness,
    TokenKind, TriggerKind, next_token,
};
use serde_json::{Map, Value, json};

const CORPUS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/corpus.jsonl");

/// One formula of the corpus.
struct Formula {
    /// The corpus line it first stands on.
    id: usize,
    source: String,
}

/// A request of the sweep, before a mode and a setting are chosen.
struct Cut {
    at: usize,
    /// Whether it is between two tokens, not inside a control word.
    boundary: bool,
}

fn main() -> io::Result<()> {
    let mut sample = 1;
    let mut corpus = CORPUS.to_owned();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--sample" {
            sample = args
                .next()
                .and_then(|n| n.parse().ok())
                .filter(|&n| n > 0)
                .ok_or_else(|| invalid("--sample needs a positive number".to_owned()))?;
        } else if arg.starts_with("--") {
            return Err(invalid(format!("unknown option {arg}")));
        } else {
            corpus = arg;
        }
    }
    let engine = |strictness| {
        Engine::new(EngineConfig::default().with_strictness(strictness))
            .map_err(|e| invalid(e.to_string()))
    };
    let engines = [
        ("error", engine(Strictness::Error)?),
        ("default", engine(Strictness::Default)?),
    ];

    let formulas = read(&std::fs::read_to_string(corpus)?)?;
    let mut out = io::BufWriter::new(io::stdout().lock());
    let (mut sources, mut lines) = (0, 0_usize);
    for formula in formulas.iter().step_by(sample) {
        sources += 1;
        for cut in cuts(&formula.source) {
            for (strict, engine) in &engines {
                for mode in [MathMode::Inline, MathMode::Display] {
                    lines += sweep(&mut out, engine, strict, mode, formula, &cut)?;
                }
            }
        }
    }
    out.flush()?;
    eprintln!("{sources} of {} formulas, {lines} requests", formulas.len());
    Ok(())
}

/// The distinct formulas, in corpus order.
fn read(corpus: &str) -> io::Result<Vec<Formula>> {
    let mut seen = BTreeSet::new();
    let mut formulas = Vec::new();
    for (index, line) in corpus.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let record: Value = serde_json::from_str(line)?;
        let source = record["source"]
            .as_str()
            .ok_or_else(|| invalid(format!("corpus line {} has no source", index + 1)))?;
        if seen.insert(source.to_owned()) {
            formulas.push(Formula {
                id: index + 1,
                source: source.to_owned(),
            });
        }
    }
    Ok(formulas)
}

/// Every token boundary and every position after the backslash of a control
/// word, in order.
fn cuts(source: &str) -> Vec<Cut> {
    let mut boundaries = BTreeSet::from([0, source.len()]);
    let mut inside = BTreeSet::new();
    let mut at = 0;
    while let Some(token) = next_token(source, at, false) {
        let start = token.span.start as usize;
        boundaries.insert(start);
        if token.kind == TokenKind::ControlWord {
            let end = start + token.text.len();
            boundaries.insert(end);
            inside.extend(start + 1..end);
        }
        at = token.span.end as usize;
    }
    let all: BTreeSet<usize> = boundaries.union(&inside).copied().collect();
    all.into_iter()
        .map(|at| Cut {
            at,
            boundary: boundaries.contains(&at),
        })
        .collect()
}

/// Writes the requests at one cut in one mode and setting, and says how many.
fn sweep(
    out: &mut impl Write,
    engine: &Engine,
    strict: &str,
    mode: MathMode,
    formula: &Formula,
    cut: &Cut,
) -> io::Result<usize> {
    let mut lines = 0;
    // At the end there is nothing to keep.
    let kept_choices: &[bool] = if cut.at == formula.source.len() {
        &[false]
    } else {
        &[false, true]
    };
    for &kept in kept_choices {
        let source = if kept {
            formula.source.as_str()
        } else {
            &formula.source[..cut.at]
        };
        let mut record = Map::new();
        record.insert("id".into(), formula.id.into());
        record.insert("cursor".into(), cut.at.into());
        record.insert("display".into(), (mode == MathMode::Display).into());
        record.insert("strict".into(), strict.into());
        record.insert("kept".into(), kept.into());
        record.insert("source".into(), source.into());
        record.insert("formula".into(), formula.source.as_str().into());
        if kept {
            let (from, suffix, reads) = closers(engine, mode, source)?.parts();
            record.insert("reads".into(), reads.into());
            record.insert("from".into(), from.into());
            record.insert("suffix".into(), suffix.into());
        }
        let triggers: &[TriggerKind] = if cut.boundary {
            &[TriggerKind::Automatic, TriggerKind::Invoked]
        } else {
            &[TriggerKind::Automatic]
        };
        for &trigger in triggers {
            let request = CompletionRequest::new(source, cut.at)
                .with_mode(mode)
                .with_trigger(trigger);
            let Ok(response) = catch_unwind(AssertUnwindSafe(|| engine.complete(&request))) else {
                return Err(invalid(format!(
                    "panic in complete: source {source:?}, cursor {}, {mode:?}, strict {strict}, \
                     {trigger:?}",
                    cut.at
                )));
            };
            let response = response.map_err(|e| invalid(e.to_string()))?;
            let slots = response.candidates.iter().enumerate();
            let items = slots
                .map(|(rank, candidate)| item(engine, mode, source, &rank.to_string(), candidate))
                .chain(
                    response
                        .close
                        .iter()
                        .map(|candidate| item(engine, mode, source, "close", candidate)),
                )
                .collect::<io::Result<Vec<_>>>()?;
            record.insert("invoked".into(), (trigger == TriggerKind::Invoked).into());
            record.insert("items".into(), items.into());
            serde_json::to_writer(&mut *out, &record)?;
            writeln!(out)?;
            lines += 1;
        }
    }
    Ok(lines)
}

/// One candidate: its edit, the edited source and that source's closers.
fn item(
    engine: &Engine,
    mode: MathMode,
    source: &str,
    slot: &str,
    candidate: &Candidate,
) -> io::Result<Value> {
    // The plain text a host without snippets inserts: tab stops are only
    // positions in it, and what fills one stays, because `\color{}` and
    // `\hspace{}` do not render.
    let text = &candidate.edit.new_text;
    let range = candidate.edit.range;
    let (start, end) = (range.start as usize, range.end as usize);
    let edited = [&source[..start], text, &source[end..]].concat();
    let closers = closers(engine, mode, &edited)?;
    let replaced = closers.replaced;
    let (from, suffix, _) = closers.parts();
    // Whether the text before the edit can be completed at all.
    let (_, _, prefix_reads) = self::closers(engine, mode, &source[..start])?.parts();
    Ok(json!({
        "slot": slot,
        "start": start,
        "end": end,
        "text": text,
        "edited": edited,
        "from": from,
        "suffix": suffix,
        "replaced": replaced,
        "prefixReads": prefix_reads,
    }))
}

/// The closers of a whole source.
struct Closing {
    /// Where the suffix goes.
    from: usize,
    suffix: String,
    /// Whether the suffix overwrites a word at the end.
    replaced: bool,
    /// Whether the grammar reads the source to its end.
    reads: bool,
}

impl Closing {
    fn parts(self) -> (usize, String, bool) {
        (self.from, self.suffix, self.reads)
    }
}

fn closers(engine: &Engine, mode: MathMode, source: &str) -> io::Result<Closing> {
    let request = AnalyzeRequest::new(source, source.len()).with_mode(mode);
    let analysis = engine
        .analyze(&request)
        .map_err(|e| invalid(e.to_string()))?;
    let closers = analysis.closers();
    let partial = closers.replace_partial;
    Ok(Closing {
        from: partial.map_or(source.len(), |span| span.start as usize),
        reads: analysis.diagnostics.is_empty() && closers.complete,
        replaced: partial.is_some(),
        suffix: closers.suffix,
    })
}

fn invalid(message: String) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}
