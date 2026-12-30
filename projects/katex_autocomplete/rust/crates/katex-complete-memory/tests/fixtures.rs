//! The expected results of the memory design, section 11, through the real
//! engine, in UTF-8 and in UTF-16.
//!
//! `rust/fixtures/complete/memory.jsonl` holds one JSON object per line. A line
//! with `records` and no `row` names a set of records; every other line is a
//! case. All formulas are invented.
//!
//! | Field        | Meaning |
//! | ------------ | ------- |
//! | `row`        | The row of the table, or a name for an added case. |
//! | `set`        | The named set that the memory starts with. |
//! | `records`    | Instead of `set`: `{"name", "tex", "origins", "accepted"}`, `origins` being how many hold it, as `name/1`, `name/2`... |
//! | `add`        | Records given after the set, so newer. |
//! | `then`       | What happens next: `remove_origin`, `set_origin` with `formulas`, `clear`, or `restore` (a fresh memory). |
//! | `source`     | The source. One `‸` is the cursor; two are the ends of a selection. |
//! | `mode`       | `inline` (default) or `display`. |
//! | `trigger`    | `automatic` (default) or `invoked`. |
//! | `macros`     | The engine's macros, `{"name", "expansion"}`. |
//! | `candidates` | Every candidate of memory, in order: `replace` in bytes, `text`, `score`. |
//! | `first`      | The built-in candidates, which stand before them: `text`, `score`. |
//! | `empty`      | The engine's list is empty. |
//! | `stored`     | How many records the memory holds. |
//! | `ingest`     | The counts of what the records were skipped for. |
//! | `note`       | For the reader. |
//!
//! A row with candidates of memory also expects `preselect` to be false and no
//! built-in candidate but those of `first`.

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use katex_complete::{
    CandidateKind, CandidateSource, CompletionRequest, CompletionResponse, Engine, EngineConfig,
    Macro, MathMode, PositionEncoding, Proposal, Span, TriggerKind,
};
use katex_complete_memory::{FormulaId, Ingest, Memory, MemoryConfig, SharedMemory};
use serde_json::Value;

const CURSOR: char = '\u{2038}';

const FIELDS: &[&str] = &[
    "row",
    "set",
    "records",
    "add",
    "then",
    "source",
    "mode",
    "trigger",
    "macros",
    "candidates",
    "first",
    "empty",
    "stored",
    "ingest",
    "note",
];

fn text<'a>(value: &'a Value, field: &str) -> &'a str {
    value[field]
        .as_str()
        .unwrap_or_else(|| panic!("no string {field}"))
}

fn list<'a>(value: &'a Value, field: &str) -> &'a [Value] {
    value[field].as_array().map_or(&[], Vec::as_slice)
}

fn number(value: &Value) -> usize {
    let n = value.as_u64().unwrap_or_else(|| panic!("no number"));
    usize::try_from(n).unwrap_or_else(|e| panic!("{e}"))
}

/// The sets of records by name, and the cases.
fn fixtures() -> (HashMap<String, Vec<Value>>, Vec<Value>) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/complete/memory.jsonl");
    let file = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut sets = HashMap::new();
    let mut cases = Vec::new();
    for line in file.lines() {
        let value: Value = serde_json::from_str(line).unwrap_or_else(|e| panic!("{e}: {line}"));
        if value.get("row").is_none() {
            sets.insert(
                text(&value, "set").to_owned(),
                list(&value, "records").to_vec(),
            );
            continue;
        }
        for field in value
            .as_object()
            .into_iter()
            .flat_map(serde_json::Map::keys)
        {
            assert!(FIELDS.contains(&field.as_str()), "{field}: {line}");
        }
        cases.push(value);
    }
    (sets, cases)
}

/// What memory alone proposes for an empty formula, asked for.
fn best(engine: &Engine, memory: &Memory) -> Vec<Proposal> {
    let request = CompletionRequest::new("", 0)
        .with_trigger(TriggerKind::Invoked)
        .with_mode(MathMode::Display);
    let context = engine
        .context(&request)
        .unwrap_or_else(|e| panic!("{e}"))
        .unwrap_or_else(|| panic!("no context"));
    let mut out = Vec::new();
    memory.proposals(&context.view(), &mut out);
    out
}

fn id_of(proposal: &Proposal) -> FormulaId {
    proposal
        .data
        .as_deref()
        .and_then(FormulaId::from_data)
        .unwrap_or_else(|| panic!("no id"))
}

/// Gives the records in order, each to its origins, and takes those with an
/// accept count while they are still among the best three.
fn fill(engine: &Engine, memory: &mut Memory, records: &[Value], report: &mut Vec<Ingest>) {
    for record in records {
        let tex = text(record, "tex");
        for origin in 1..=number(&record["origins"]) {
            let origin = format!("{}/{origin}", text(record, "name"));
            report.push(memory.set_origin(&origin, [tex]));
        }
        for _ in 0..number(&record["accepted"]) {
            let id = best(engine, memory)
                .iter()
                .find(|p| p.label.as_deref() == Some(tex))
                .map_or_else(|| panic!("not among the best: {tex}"), id_of);
            assert!(memory.accepted(id));
        }
    }
}

/// A memory that stands for `memory` in a new process.
#[cfg(feature = "serde")]
fn restored(_engine: &Engine, memory: &Memory, _records: &[Value]) -> Memory {
    Memory::restore(memory.snapshot(), MemoryConfig::default())
        .unwrap_or_else(|e| panic!("{e}"))
        .0
}

#[cfg(not(feature = "serde"))]
fn restored(engine: &Engine, _memory: &Memory, records: &[Value]) -> Memory {
    let mut fresh = Memory::new(MemoryConfig::default());
    fill(engine, &mut fresh, records, &mut Vec::new());
    fresh
}

fn engine(case: &Value, memory: &SharedMemory) -> Engine {
    let macros = list(case, "macros")
        .iter()
        .map(|m| Macro::new(text(m, "name"), text(m, "expansion")))
        .collect();
    Engine::new(EngineConfig::default().with_macros(macros))
        .unwrap_or_else(|e| panic!("{e}"))
        .with_provider(Box::new(memory.provider()))
}

/// The memory and the engine of a case.
fn set_up(sets: &HashMap<String, Vec<Value>>, case: &Value) -> (SharedMemory, Engine) {
    let row = text(case, "row");
    let memory = SharedMemory::new(Memory::new(MemoryConfig::default()));
    let engine = engine(case, &memory);
    let mut records = match case["set"].as_str() {
        Some(name) => sets[name].clone(),
        None => list(case, "records").to_vec(),
    };
    records.extend_from_slice(list(case, "add"));
    let mut reports = Vec::new();
    memory.write(|m| fill(&engine, m, &records, &mut reports));
    if let Some(stored) = case.get("stored") {
        assert_eq!(memory.read(Memory::len), number(stored), "row {row}");
    }
    if let Some(expected) = case["ingest"].as_object() {
        for (reason, count) in expected {
            let found: usize = reports
                .iter()
                .map(|r| match reason.as_str() {
                    "comment" => r.comment,
                    "definition" => r.definition,
                    other => panic!("unknown count {other}"),
                })
                .sum();
            assert_eq!(found, number(count), "row {row}: {reason}");
        }
    }
    for step in list(case, "then") {
        if let Some(origin) = step["remove_origin"].as_str() {
            memory.write(|m| m.remove_origin(origin));
        } else if let Some(origin) = step["set_origin"].as_str() {
            let formulas: Vec<&str> = list(step, "formulas")
                .iter()
                .filter_map(Value::as_str)
                .collect();
            memory.write(|m| m.set_origin(origin, formulas));
        } else if step["clear"] == true {
            memory.write(Memory::clear);
        } else if step["restore"] == true {
            let old = memory.read(|m| id_of(&best(&engine, m)[0]));
            let fresh = memory.read(|m| restored(&engine, m, &records));
            memory.replace(fresh);
            assert!(!memory.write(|m| m.accepted(old)), "row {row}: the old id");
        } else {
            panic!("row {row}: unknown step");
        }
    }
    (memory, engine)
}

fn offset(source: &str, byte: usize, encoding: PositionEncoding) -> u32 {
    u32::try_from(encoding.from_byte(source, byte)).unwrap_or_else(|e| panic!("{e}"))
}

fn respond(engine: &Engine, case: &Value, encoding: PositionEncoding) -> CompletionResponse {
    let marked = text(case, "source");
    let marks: Vec<usize> = marked
        .match_indices(CURSOR)
        .enumerate()
        .map(|(i, (at, _))| at - i * CURSOR.len_utf8())
        .collect();
    let source = marked.replace(CURSOR, "");
    let at = |i: usize| offset(&source, marks[i], encoding);
    let selection = Span {
        start: at(0),
        end: at(marks.len() - 1),
    };
    let mode = match case["mode"].as_str() {
        None | Some("inline") => MathMode::Inline,
        Some("display") => MathMode::Display,
        Some(other) => panic!("unknown mode {other}"),
    };
    let trigger = match case["trigger"].as_str() {
        None | Some("automatic") => TriggerKind::Automatic,
        Some("invoked") => TriggerKind::Invoked,
        Some(other) => panic!("unknown trigger {other}"),
    };
    let request = CompletionRequest::new(source.as_str(), 0)
        .with_selection(selection)
        .with_encoding(encoding)
        .with_mode(mode)
        .with_trigger(trigger);
    engine.complete(&request).unwrap_or_else(|e| panic!("{e}"))
}

fn near(score: f32, expected: &Value) -> bool {
    let expected = expected.as_f64().unwrap_or_else(|| panic!("no score"));
    (f64::from(score) - expected).abs() < 1e-4
}

/// What differs from the case, if anything does.
fn check(case: &Value, response: &CompletionResponse, encoding: PositionEncoding) -> Vec<String> {
    let source = text(case, "source").replace(CURSOR, "");
    let mut wrong = Vec::new();
    let (memory, built_in): (Vec<_>, Vec<_>) = response
        .candidates
        .iter()
        .partition(|c| c.source == CandidateSource::Memory);
    let expected = list(case, "candidates");
    let same = memory.len() == expected.len()
        && memory.iter().zip(expected).all(|(c, e)| {
            let range = Span {
                start: offset(&source, number(&e["replace"][0]), encoding),
                end: offset(&source, number(&e["replace"][1]), encoding),
            };
            c.edit.range == range
                && c.edit.new_text == text(e, "text")
                && near(c.score, &e["score"])
        });
    if !same {
        let found: Vec<_> = memory
            .iter()
            .map(|c| (c.edit.range, &c.edit.new_text, c.score))
            .collect();
        wrong.push(format!("memory: {found:?}"));
    }
    for candidate in &memory {
        let whole = candidate.data.as_deref().and_then(FormulaId::from_data);
        if whole.is_none()
            || candidate.kind != CandidateKind::Formula
            || candidate.detail != "from your notes"
            || candidate.label.contains('\n')
        {
            wrong.push("data, kind, detail or label".to_owned());
        }
    }
    let first = list(case, "first");
    if !first.is_empty() || !expected.is_empty() {
        let same = built_in.len() == first.len()
            && built_in
                .iter()
                .zip(first)
                .all(|(c, e)| c.edit.new_text == text(e, "text") && near(c.score, &e["score"]))
            && response
                .candidates
                .iter()
                .take(first.len())
                .all(|c| c.source != CandidateSource::Memory);
        if !same {
            let found: Vec<_> = built_in
                .iter()
                .map(|c| (&c.edit.new_text, c.score))
                .collect();
            wrong.push(format!("built-in: {found:?}"));
        }
    }
    if !expected.is_empty() && response.preselect {
        wrong.push("preselect".to_owned());
    }
    if case["empty"] == true && !response.candidates.is_empty() {
        wrong.push("not empty".to_owned());
    }
    wrong
}

#[test]
fn every_row_of_the_design() {
    let (sets, cases) = fixtures();
    for row in 1..=52 {
        let row = row.to_string();
        assert!(cases.iter().any(|c| text(c, "row") == row), "no row {row}");
    }
    let mut failures = Vec::new();
    for case in &cases {
        let (_memory, engine) = set_up(&sets, case);
        for encoding in [PositionEncoding::Utf8, PositionEncoding::Utf16] {
            let response = respond(&engine, case, encoding);
            for wrong in check(case, &response, encoding) {
                failures.push(format!("row {} {encoding:?}: {wrong}", text(case, "row")));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
