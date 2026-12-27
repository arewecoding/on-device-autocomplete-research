//! The ranking fixtures and the ranking eval (design section 13.2).
//!
//! # Fixtures
//!
//! `rust/fixtures/complete/ranking.jsonl` holds one JSON object per line. A
//! field that is left out is not checked, except where a default is given.
//!
//! | Field       | Meaning |
//! | ----------- | ------- |
//! | `row`       | The row of the design that the case comes from. |
//! | `input`     | The source. One `‸` is the cursor; two are the ends of a selection. Required. |
//! | `mode`      | `inline` (default) or `display`. |
//! | `trigger`   | `automatic` (default) or `invoked`. |
//! | `macros`    | Request macros, `{"name", "expansion"}`. |
//! | `top`       | The labels of the first candidates, in order. |
//! | `exact`     | `true`: the candidates are those of `top` and no others. |
//! | `absent`    | Labels that no candidate has. |
//! | `insert`    | The new text of the first candidate. |
//! | `inserts`   | The new texts of the first candidates, in order. |
//! | `replaced`  | The source text that the first candidate replaces; with no candidate, that of the response's range. |
//! | `preselect` | The response's `preselect`. |
//! | `close`     | The new text of the `close` slot; `null` for an empty slot. |
//!
//! A case with `"top": [], "exact": true, "close": null` expects nothing at all.
//!
//! # Eval
//!
//! Every control word of the corpus rows that are not from the catalog is typed
//! again: the source before it, then `\` and its first 1, 2 or 3 letters. The
//! text after the cursor is left out, as when a formula is typed from left to
//! right. A word with fewer letters is not typed at that length. A candidate is
//! a hit if it writes the word at its place, with the environment's name for
//! `\begin` and `\end`. The `close` slot is not part of the list, so a closer
//! that only stands there counts as a miss. The list has the default limit of
//! five, so the reciprocal rank of a word below it is 0.
//!
//! A word typed in full can get an empty list. These count as misses too, and
//! the test prints how many there are, whatever the cause: the only candidate
//! would change nothing (`\log`), or nothing is offered for the word there
//! (`\def`, an undefined name).

use std::fs;
use std::path::Path;

use katex_complete::{
    CompletionRequest, CompletionResponse, Engine, EngineConfig, Macro, MathMode, Span, TokenKind,
    TriggerKind, next_token,
};
use serde_json::Value;

const CURSOR: char = '\u{2038}';

const FIELDS: &[&str] = &[
    "row",
    "input",
    "mode",
    "trigger",
    "macros",
    "top",
    "exact",
    "absent",
    "insert",
    "inserts",
    "replaced",
    "preselect",
    "close",
];

fn read(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(name);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn json(line: &str) -> Value {
    serde_json::from_str(line).unwrap_or_else(|e| panic!("{e}: {line}"))
}

fn text<'a>(value: &'a Value, field: &str) -> &'a str {
    value[field]
        .as_str()
        .unwrap_or_else(|| panic!("`{field}` is not a string: {value}"))
}

fn strings<'a>(value: &'a Value, field: &str) -> Option<Vec<&'a str>> {
    let list = value.get(field)?;
    let list = list
        .as_array()
        .unwrap_or_else(|| panic!("`{field}`: {value}"));
    Some(
        list.iter()
            .map(|item| {
                item.as_str()
                    .unwrap_or_else(|| panic!("`{field}`: {value}"))
            })
            .collect(),
    )
}

fn offset(byte: usize) -> u32 {
    u32::try_from(byte).unwrap_or_else(|e| panic!("{e}"))
}

fn mode_of(display: bool) -> MathMode {
    if display {
        MathMode::Display
    } else {
        MathMode::Inline
    }
}

fn request(case: &Value) -> CompletionRequest<'static> {
    let marked = text(case, "input");
    let mut source = String::new();
    let mut marks = Vec::new();
    for c in marked.chars() {
        if c == CURSOR {
            marks.push(source.len());
        } else {
            source.push(c);
        }
    }
    let (start, end) = match marks[..] {
        [at] => (at, at),
        [start, end] => (start, end),
        _ => panic!("one or two cursor marks: {marked}"),
    };
    let mode = match case.get("mode").map(|_| text(case, "mode")) {
        None | Some("inline") => MathMode::Inline,
        Some("display") => MathMode::Display,
        Some(other) => panic!("mode {other}"),
    };
    let trigger = match case.get("trigger").map(|_| text(case, "trigger")) {
        None | Some("automatic") => TriggerKind::Automatic,
        Some("invoked") => TriggerKind::Invoked,
        Some(other) => panic!("trigger {other}"),
    };
    let macros: Vec<Macro> = case
        .get("macros")
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .map(|m| Macro::new(text(m, "name"), text(m, "expansion")))
                .collect()
        })
        .unwrap_or_default();
    CompletionRequest::new(source, end)
        .with_selection(Span {
            start: offset(start),
            end: offset(end),
        })
        .with_mode(mode)
        .with_trigger(trigger)
        .with_macros(macros)
}

fn respond(engine: &Engine, request: &CompletionRequest<'_>) -> CompletionResponse {
    engine.complete(request).unwrap_or_else(|e| panic!("{e}"))
}

/// What differs between a case and its response.
fn differences(case: &Value, source: &str, response: &CompletionResponse) -> Vec<String> {
    let mut wrong = Vec::new();
    let labels: Vec<&str> = response
        .candidates
        .iter()
        .map(|c| c.label.as_str())
        .collect();
    let first = response.candidates.first();
    if let Some(top) = strings(case, "top") {
        let exact = case.get("exact") == Some(&Value::Bool(true));
        let holds = if exact {
            labels == top
        } else {
            labels.starts_with(&top)
        };
        if !holds {
            wrong.push(format!("labels {labels:?}"));
        }
    }
    for absent in strings(case, "absent").unwrap_or_default() {
        if labels.contains(&absent) {
            wrong.push(format!("{absent:?} is listed in {labels:?}"));
        }
    }
    if case.get("insert").is_some() {
        let got = first.map(|c| c.edit.new_text.as_str());
        if got != Some(text(case, "insert")) {
            wrong.push(format!("insert {got:?}"));
        }
    }
    if let Some(inserts) = strings(case, "inserts") {
        let got: Vec<&str> = response
            .candidates
            .iter()
            .map(|c| c.edit.new_text.as_str())
            .collect();
        if !got.starts_with(&inserts) {
            wrong.push(format!("inserts {got:?}"));
        }
    }
    if case.get("replaced").is_some() {
        let range = first.map_or(response.replace, |c| c.edit.range);
        let got = &source[range.start as usize..range.end as usize];
        if got != text(case, "replaced") {
            wrong.push(format!("replaced {got:?}"));
        }
    }
    if let Some(expected) = case.get("preselect") {
        if expected.as_bool() != Some(response.preselect) {
            wrong.push(format!("preselect {}", response.preselect));
        }
    }
    if let Some(expected) = case.get("close") {
        let got = response.close.as_ref().map(|c| c.edit.new_text.as_str());
        if got != expected.as_str() {
            wrong.push(format!("close {got:?}"));
        }
    }
    wrong
}

#[test]
fn every_ranking_fixture_holds() {
    let engine = Engine::new(EngineConfig::default()).unwrap_or_else(|e| panic!("{e}"));
    let fixtures = read("complete/ranking.jsonl");
    let mut failures = Vec::new();
    let mut cases = 0;
    for (number, line) in fixtures.lines().enumerate() {
        let case = json(line);
        for field in case.as_object().unwrap_or_else(|| panic!("{line}")).keys() {
            assert!(FIELDS.contains(&field.as_str()), "unknown field {field}");
        }
        let request = request(&case);
        let response = respond(&engine, &request);
        let wrong = differences(&case, &request.source, &response);
        if !wrong.is_empty() {
            failures.push(format!(
                "line {}: {line}\n    {}",
                number + 1,
                wrong.join("; ")
            ));
        }
        cases += 1;
    }
    assert!(cases > 0, "no cases");
    assert!(
        failures.is_empty(),
        "{} of {cases} cases fail:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// A command word of a corpus formula.
struct Word<'a> {
    source: &'a str,
    mode: MathMode,
    at: usize,
    name: &'a str,
}

impl Word<'_> {
    /// Whether `text`, put at `start`, writes this word at its place.
    fn written_by(&self, start: usize, text: &str) -> bool {
        // After `^` and `_` the word comes in braces.
        let text = text.strip_prefix('{').unwrap_or(text);
        let Some(rest) = text.strip_prefix(self.name) else {
            return false;
        };
        if start != self.at || rest.starts_with(|c: char| c.is_ascii_alphabetic()) {
            return false;
        }
        if !matches!(self.name, "\\begin" | "\\end") {
            return true;
        }
        let after = &self.source[self.at + self.name.len()..];
        after
            .find('}')
            .is_some_and(|end| rest.starts_with(&after[..=end]))
    }
}

#[derive(Clone, Copy, Default)]
struct Tally {
    typed: u32,
    first: u32,
    listed: u32,
    reciprocal: f64,
}

impl Tally {
    fn add(&mut self, rank: Option<usize>) {
        self.typed += 1;
        if let Some(rank) = rank {
            self.first += u32::from(rank == 0);
            self.listed += 1;
            let rank = u32::try_from(rank).unwrap_or(u32::MAX);
            self.reciprocal += 1.0 / (f64::from(rank) + 1.0);
        }
    }

    /// recall@1, recall@5 and MRR.
    fn figures(self) -> [f64; 3] {
        let typed = f64::from(self.typed);
        [
            f64::from(self.first) / typed,
            f64::from(self.listed) / typed,
            self.reciprocal / typed,
        ]
    }
}

/// The first measurement, rounded down to two decimals, as hundredths: for 1, 2
/// and 3 typed letters, recall@1, recall@5 and MRR. A gate may not fall.
const GATES: [[u32; 3]; 3] = [[33, 52, 40], [54, 75, 63], [64, 80, 71]];

#[test]
fn ranking_eval_does_not_fall() {
    let engine = Engine::new(EngineConfig::default()).unwrap_or_else(|e| panic!("{e}"));
    let corpus = read("corpus.jsonl");
    let rows: Vec<Value> = corpus
        .lines()
        .map(json)
        .filter(|row| text(row, "origin") != "catalog")
        .collect();
    let mut tallies = [Tally::default(); 3];
    let mut full_and_empty = [0_u32; 3];
    for row in &rows {
        let source = text(row, "source");
        let mode = mode_of(row["display"] == Value::Bool(true));
        let mut at = 0;
        while let Some(token) = next_token(source, at, false) {
            at = token.span.end as usize;
            if token.kind != TokenKind::ControlWord {
                continue;
            }
            let word = Word {
                source,
                mode,
                at: token.span.start as usize,
                name: token.text,
            };
            for ((letters, tally), unchanged) in (1..).zip(&mut tallies).zip(&mut full_and_empty) {
                if letters < word.name.len() {
                    let response = typed(&engine, &word, letters);
                    let full = letters + 1 == word.name.len();
                    *unchanged += u32::from(full && response.candidates.is_empty());
                    tally.add(rank_of(&word, &response));
                }
            }
        }
    }
    println!("{} corpus rows", rows.len());
    let mut fallen = Vec::new();
    println!("fully typed words with an empty list (any cause): {full_and_empty:?}");
    for ((letters, tally), gates) in (1..).zip(tallies).zip(GATES) {
        let figures = tally.figures();
        println!(
            "{letters} letters, {} words: recall@1 {:.4}, recall@5 {:.4}, MRR {:.4}",
            tally.typed, figures[0], figures[1], figures[2]
        );
        for ((name, figure), gate) in ["recall@1", "recall@5", "MRR"]
            .iter()
            .zip(figures)
            .zip(gates)
        {
            if figure < f64::from(gate) / 100.0 {
                fallen.push(format!(
                    "{letters} letters: {name} {figure:.4} < 0.{gate:02}"
                ));
            }
        }
    }
    assert!(fallen.is_empty(), "{}", fallen.join("\n"));
}

/// The response with `\` and `letters` letters of `word` typed.
fn typed(engine: &Engine, word: &Word<'_>, letters: usize) -> CompletionResponse {
    let cursor = word.at + 1 + letters;
    let request = CompletionRequest::new(&word.source[..cursor], cursor).with_mode(word.mode);
    respond(engine, &request)
}

/// Where the list has `word`.
fn rank_of(word: &Word<'_>, response: &CompletionResponse) -> Option<usize> {
    response.candidates.iter().position(|candidate| {
        word.written_by(
            candidate.edit.range.start as usize,
            &candidate.edit.new_text,
        )
    })
}
