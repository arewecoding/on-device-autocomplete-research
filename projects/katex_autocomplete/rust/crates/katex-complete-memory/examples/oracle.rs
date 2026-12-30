//! The producer of the memory oracle (design section 12.4).
//!
//! It remembers every formula of its input, one origin per line, then types
//! each of them again: cut at every token boundary, with the text after the
//! cut dropped, kept, and replaced by its fill tokens, in both math modes and
//! under both strictness settings, automatic and invoked. Each cut is also
//! typed with the white space between math tokens removed and with a space
//! added between them. `Invoked` cuts inside control words are made too, for
//! the partial word. One request with a memory candidate is one JSON line for
//! `rust/oracle/completion-check.mjs --producer memory`, in the format of the
//! `completions` example of `katex-complete`.
//!
//! ```sh
//! cargo run --release --example oracle -- [--sample N] [corpus.jsonl | -]
//! ```
//!
//! `--sample N` types every Nth distinct formula; the memory still holds all of
//! them. `-` reads standard input, where the script gives the formulas that
//! `KaTeX` renders. A line holds `source` and, if it is not the line's number,
//! `id`. Unlike a line of `completions`, a line lists memory candidates only,
//! and each names the record it came from: `record` (its id) and
//! `recordSource`.

use std::collections::{BTreeSet, HashSet};
use std::io::{self, Read, Write};
use std::sync::Arc;

use katex_complete::grammar::{Grammar, Mode};
use katex_complete::{
    AnalyzeRequest, Candidate, CandidateSource, CompletionRequest, Engine, EngineConfig, MathMode,
    Strictness, TokenKind, TriggerKind, next_token,
};
use katex_complete_memory::{Memory, MemoryConfig, SharedMemory};
use serde_json::{Map, Value, json};

const CORPUS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/corpus.jsonl");

/// One line of the input.
struct Formula {
    id: usize,
    source: String,
}

/// The engines, and the formulas of the memory's records.
struct Oracle {
    engines: [(&'static str, Engine); 2],
    /// By the serial of the record's id: the memory numbers its records from 0
    /// in the order it takes them. [`Oracle::record`] checks that.
    records: Vec<Formula>,
    /// The records that some request was offered.
    offered: HashSet<usize>,
    lines: usize,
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
    let input = if corpus == "-" {
        let mut input = String::new();
        io::stdin().read_to_string(&mut input)?;
        input
    } else {
        std::fs::read_to_string(corpus)?
    };
    let formulas = read(&input)?;

    let memory = SharedMemory::new(Memory::new(MemoryConfig::default()));
    let records = remember(&memory, &formulas);
    let engine = |strictness| {
        Engine::new(EngineConfig::default().with_strictness(strictness))
            .map(|engine| engine.with_provider(Box::new(memory.provider())))
            .map_err(|e| invalid(e.to_string()))
    };
    let mut oracle = Oracle {
        engines: [
            ("error", engine(Strictness::Error)?),
            ("default", engine(Strictness::Default)?),
        ],
        records,
        offered: HashSet::new(),
        lines: 0,
    };

    // For the lexing that the spacing variants need: the display grammar also
    // reads the display-only environments.
    let grammar = Arc::new(
        Grammar::new(MathMode::Display, Strictness::default(), &[])
            .map_err(|e| invalid(e.to_string()))?,
    );
    let mut out = io::BufWriter::new(io::stdout().lock());
    let mut typed = BTreeSet::new();
    let distinct: Vec<&Formula> = formulas
        .iter()
        .filter(|formula| typed.insert(formula.source.as_str()))
        .collect();
    let mut sources = 0;
    for formula in distinct.iter().step_by(sample) {
        sources += 1;
        // What was typed already: the variants share most of their cuts.
        let mut done = HashSet::new();
        for variant in variants(&grammar, &formula.source) {
            oracle.type_formula(&mut out, &mut done, formula.id, &variant)?;
        }
    }
    out.flush()?;
    eprintln!(
        "{} records from {} lines; typed {sources} of {} formulas; {} requests with a memory \
         candidate; {} records offered",
        oracle.records.len(),
        formulas.len(),
        distinct.len(),
        oracle.lines,
        oracle.offered.len(),
    );
    Ok(())
}

/// The formulas of the input, in order.
fn read(input: &str) -> io::Result<Vec<Formula>> {
    let mut formulas = Vec::new();
    for (index, line) in input.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let record: Value = serde_json::from_str(line)?;
        let source = record["source"]
            .as_str()
            .ok_or_else(|| invalid(format!("input line {} has no source", index + 1)))?;
        let id = record["id"]
            .as_u64()
            .and_then(|id| usize::try_from(id).ok())
            .unwrap_or(index + 1);
        formulas.push(Formula {
            id,
            source: source.to_owned(),
        });
    }
    Ok(formulas)
}

/// Gives the memory one origin per formula, and returns the formulas that
/// became records.
fn remember(memory: &SharedMemory, formulas: &[Formula]) -> Vec<Formula> {
    let mut records = Vec::new();
    for formula in formulas {
        let origin = formula.id.to_string();
        let report = memory.write(|m| m.set_origin(&origin, [formula.source.as_str()]));
        if report.added == 1 {
            records.push(Formula {
                id: formula.id,
                source: formula.source.clone(),
            });
        }
    }
    records
}

/// The formula as it stands, with the white space between math tokens
/// removed, and with a space between all of them. White space that is read, as
/// in text, in a URL and in an environment's name, stays as it is.
fn variants(grammar: &Arc<Grammar>, source: &str) -> Vec<String> {
    let mut compact = String::new();
    let mut spaced = String::new();
    let mut state = grammar.start();
    let mut at = 0;
    // Whether the last token of `compact` is a control word, which a letter
    // must not follow directly.
    let mut word = false;
    // Whether an environment name is being read, after `\begin` or `\end`.
    let mut name = false;
    while let Some(token) = next_token(source, at, state.lex_mode()) {
        let start = token.span.start as usize;
        let whole = &source[start..token.span.end as usize];
        at = token.span.end as usize;
        let read = state.lex_mode() || state.mode() == Mode::Text || (name && token.text != "{");
        name = matches!(token.text, "\\begin" | "\\end") || (name && token.text != "}");
        // A refused token leaves the state as it was.
        let _ = state.feed(token.terminal());
        if token.kind == TokenKind::Space && !read {
            continue;
        }
        // A control word without the white space after it, which is never
        // read.
        let text = if token.kind == TokenKind::ControlWord {
            token.text
        } else {
            whole
        };
        if word && text.starts_with(|c: char| c.is_ascii_alphabetic() || c == '@') {
            compact.push(' ');
        }
        compact.push_str(text);
        word = token.kind == TokenKind::ControlWord;
        if read {
            spaced.push_str(whole);
        } else {
            if !spaced.is_empty() {
                spaced.push(' ');
            }
            spaced.push_str(text);
        }
    }
    let mut all = vec![source.to_owned()];
    for variant in [compact, spaced] {
        if !all.contains(&variant) {
            all.push(variant);
        }
    }
    all
}

/// Every token boundary and every position after the backslash of a control
/// word, in order, each with whether it is a boundary.
fn cuts(source: &str) -> Vec<(usize, bool)> {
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
        .map(|at| (at, boundaries.contains(&at)))
        .collect()
}

/// What an editor that pairs brackets and fills groups would have left of
/// `suffix`: the closers without an opener in it, and its groups emptied.
fn fill_tokens(suffix: &str) -> String {
    let mut fill = String::new();
    let (mut braces, mut brackets, mut parens) = (0_usize, 0_usize, 0_usize);
    // The `^` or `_` before the group that is open, and the last token.
    let (mut script, mut last) = ("", "");
    let mut at = 0;
    while let Some(token) = next_token(suffix, at, false) {
        at = token.span.end as usize;
        if token.kind == TokenKind::Space {
            continue;
        }
        match token.text {
            "{" => {
                if braces == 0 {
                    script = if matches!(last, "^" | "_") { last } else { "" };
                }
                braces += 1;
            }
            "}" if braces > 0 => {
                braces -= 1;
                if braces == 0 {
                    fill.push_str(script);
                    fill.push_str("{}");
                }
            }
            "}" => fill.push('}'),
            "[" if braces == 0 => brackets += 1,
            "(" if braces == 0 => parens += 1,
            "]" if braces == 0 && brackets > 0 => brackets -= 1,
            ")" if braces == 0 && parens > 0 => parens -= 1,
            "]" if braces == 0 => fill.push(']'),
            ")" if braces == 0 => fill.push(')'),
            _ => {}
        }
        last = token.text;
    }
    fill
}

impl Oracle {
    /// Writes the requests at every cut of `formula`.
    fn type_formula(
        &mut self,
        out: &mut impl Write,
        done: &mut HashSet<(String, usize)>,
        id: usize,
        formula: &str,
    ) -> io::Result<()> {
        for (cut, boundary) in cuts(formula) {
            let prefix = &formula[..cut];
            let mut choices = vec![(false, prefix.to_owned())];
            // At the end there is nothing to keep.
            if cut < formula.len() {
                choices.push((true, formula.to_owned()));
                let fill = fill_tokens(&formula[cut..]);
                if !fill.is_empty() {
                    choices.push((true, format!("{prefix}{fill}")));
                }
            }
            for (kept, source) in choices {
                if !done.insert((source.clone(), cut)) {
                    continue;
                }
                for engine in 0..self.engines.len() {
                    for mode in [MathMode::Inline, MathMode::Display] {
                        let mut record = Map::new();
                        record.insert("id".into(), id.into());
                        record.insert("cursor".into(), cut.into());
                        record.insert("display".into(), (mode == MathMode::Display).into());
                        record.insert("strict".into(), self.engines[engine].0.into());
                        record.insert("kept".into(), kept.into());
                        record.insert("source".into(), source.as_str().into());
                        record.insert("formula".into(), formula.into());
                        // Inside a word, only an invoked request reaches memory.
                        let triggers: &[TriggerKind] = if boundary {
                            &[TriggerKind::Automatic, TriggerKind::Invoked]
                        } else {
                            &[TriggerKind::Invoked]
                        };
                        for &trigger in triggers {
                            let request = CompletionRequest::new(source.as_str(), cut)
                                .with_mode(mode)
                                .with_trigger(trigger)
                                // Memory candidates below the catalog's too.
                                .with_max_candidates(99);
                            self.ask(out, engine, mode, &request, kept, &mut record)?;
                        }
                    }
                }
            }
        }
        Ok(())
    }

    /// Writes the line of one request, if memory offers something.
    fn ask(
        &mut self,
        out: &mut impl Write,
        engine: usize,
        mode: MathMode,
        request: &CompletionRequest<'_>,
        kept: bool,
        record: &mut Map<String, Value>,
    ) -> io::Result<()> {
        let source: &str = &request.source;
        let engine = &self.engines[engine].1;
        let response = engine
            .complete(request)
            .map_err(|e| invalid(e.to_string()))?;
        let mut items = Vec::new();
        let memory = response
            .candidates
            .iter()
            .enumerate()
            .filter(|(_, candidate)| candidate.source == CandidateSource::Memory);
        for (rank, candidate) in memory {
            let (serial, formula) = self.record(candidate)?;
            let mut item = item(engine, mode, source, candidate)?;
            item.insert("slot".into(), rank.to_string().into());
            item.insert("record".into(), formula.id.into());
            item.insert("recordSource".into(), formula.source.as_str().into());
            self.offered.insert(serial);
            items.push(Value::Object(item));
        }
        if items.is_empty() {
            return Ok(());
        }
        if kept && !record.contains_key("reads") {
            let closing = closers(engine, mode, source)?;
            record.insert("reads".into(), closing.reads.into());
            record.insert("from".into(), closing.from.into());
            record.insert("suffix".into(), closing.suffix.into());
        }
        let invoked = request.trigger == TriggerKind::Invoked;
        record.insert("invoked".into(), invoked.into());
        record.insert("items".into(), items.into());
        serde_json::to_writer(&mut *out, record)?;
        writeln!(out)?;
        self.lines += 1;
        Ok(())
    }

    /// The record a memory candidate came from, and its serial.
    fn record(&self, candidate: &Candidate) -> io::Result<(usize, &Formula)> {
        let found = candidate
            .data
            .as_deref()
            .and_then(|data| data.strip_prefix("mem:")?.split_once('.'))
            .and_then(|(_, serial)| serial.parse::<usize>().ok())
            .and_then(|serial| Some((serial, self.records.get(serial)?)));
        // The inserted text is the record's own, and so is the label.
        let line = |text: &str| text.replace("\r\n", " ").replace(['\r', '\n'], " ");
        found
            .filter(|(_, formula)| {
                formula.source.contains(&candidate.edit.new_text)
                    && line(&formula.source).contains(&candidate.label)
            })
            .ok_or_else(|| invalid("a memory candidate names no known record".to_owned()))
    }
}

/// One candidate: its edit, the edited source and that source's closers, as
/// the `completions` example writes it.
fn item(
    engine: &Engine,
    mode: MathMode,
    source: &str,
    candidate: &Candidate,
) -> io::Result<Map<String, Value>> {
    let text = &candidate.edit.new_text;
    let range = candidate.edit.range;
    let (start, end) = (range.start as usize, range.end as usize);
    let edited = [&source[..start], text, &source[end..]].concat();
    let closing = closers(engine, mode, &edited)?;
    let prefix_reads = closers(engine, mode, &source[..start])?.reads;
    let Value::Object(item) = json!({
        "start": start,
        "end": end,
        "text": text,
        "edited": edited,
        "from": closing.from,
        "suffix": closing.suffix,
        "replaced": closing.replaced,
        "prefixReads": prefix_reads,
    }) else {
        return Err(invalid("an item is not an object".to_owned()));
    };
    Ok(item)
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
