//! The predictions format, the matching rules and the scorer
//! (`docs/rust-release-design.md`, sections 4.4, 4.5 and 4.6).
//!
//! No message here quotes a row: the rows may be private.

use std::collections::hash_map::Entry;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::{BufRead, Write};
use std::path::Path;

use katex_complete::{AnalyzeRequest, Engine, MathMode, Token};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::case::{Class, Formula, Gold, Input, assign_units, hex, read_formulas, sha256, tokens};
use crate::run::{engine, guard, mode};

/// The most candidates of a row that are scored.
const SCORED: usize = 5;

/// One candidate of a prediction: an edit of the prefix, in bytes. The stops
/// are relative to the text.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Candidate {
    /// Where the replaced range starts in the prefix.
    pub start: usize,
    /// Where it ends.
    pub end: usize,
    /// The new text.
    pub text: String,
    /// The tab stops.
    #[serde(default)]
    pub stops: Vec<[usize; 2]>,
    /// Who made it; not scored.
    #[serde(default)]
    pub source: String,
    /// Used by `--extra` only: the confidence of the proposal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confidence: Option<f32>,
}

/// One line of a predictions file.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Prediction {
    /// The id of the input.
    pub id: String,
    /// Best first.
    pub candidates: Vec<Candidate>,
    /// Closes the innermost open construct.
    #[serde(default)]
    pub close: Option<Candidate>,
    /// Whether Enter may accept the first candidate.
    #[serde(default)]
    pub preselect: bool,
    /// Stamped by `run`: [`ENGINE`] or [`ENGINE_EXTRA`]. Empty for a row of
    /// another program.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub producer: String,
}

/// The producer names that `compare` reads (R10).
pub const ENGINE: &str = "engine";
/// The product track.
pub const ENGINE_EXTRA: &str = "engine+extra";
/// Anything else: the raw track.
pub const FILE: &str = "file";

/// The rows of a predictions file by id.
#[derive(Debug, Default)]
pub struct Predictions {
    /// `None` for a row with an id that does not parse.
    pub rows: HashMap<String, Option<Prediction>>,
    /// Rows without a readable id, and second rows of an id.
    pub stray: usize,
}

impl Predictions {
    /// Takes one line of a predictions file.
    pub fn add(&mut self, line: &str) {
        if line.trim().is_empty() {
            return;
        }
        let value: Value = serde_json::from_str(line).unwrap_or_default();
        let Some(id) = value.get("id").and_then(Value::as_str).map(str::to_owned) else {
            self.stray += 1;
            return;
        };
        if let Entry::Vacant(row) = self.rows.entry(id) {
            row.insert(serde_json::from_value(value).ok());
        } else {
            self.stray += 1;
        }
    }

    /// Reads a predictions file.
    pub fn read(reader: impl BufRead) -> Result<Self, String> {
        let mut predictions = Self::default();
        for (index, line) in reader.lines().enumerate() {
            let line = line.map_err(|_| format!("line {}: cannot be read as UTF-8", index + 1))?;
            predictions.add(&line);
        }
        Ok(predictions)
    }
}

/// Whether the edit is one of the prefix and the stops are places in its text.
pub fn fits(prefix: &str, candidate: &Candidate) -> bool {
    let text = &candidate.text;
    let mut stops = candidate.stops.clone();
    stops.sort_unstable();
    let apart = stops.windows(2).all(|pair| pair[0][1] <= pair[1][0]);
    prefix.get(candidate.start..candidate.end).is_some()
        && apart
        && stops.iter().all(|&[a, b]| text.get(a..b).is_some())
}

/// What is scored of a row: duplicates dropped, the first five kept. `None`
/// if the row is malformed.
pub fn scored<'a>(
    prefix: &str,
    prediction: &'a Prediction,
) -> Option<(Vec<&'a Candidate>, Option<&'a Candidate>)> {
    let mut seen = HashSet::new();
    let list: Vec<&Candidate> = prediction
        .candidates
        .iter()
        .filter(|c| seen.insert((c.start, c.end, c.text.as_str())))
        .take(SCORED)
        .collect();
    let close = prediction.close.as_ref();
    list.iter()
        .copied()
        .chain(close)
        .all(|c| fits(prefix, c))
        .then_some((list, close))
}

/// The whole text of the edited prefix.
fn edited(prefix: &str, candidate: &Candidate) -> String {
    [
        &prefix[..candidate.start],
        &candidate.text,
        &prefix[candidate.end..],
    ]
    .concat()
}

/// The literal segments of the edited prefix, split at the tab stops.
fn segments(prefix: &str, candidate: &Candidate) -> Vec<String> {
    let text = &candidate.text;
    let mut stops = candidate.stops.clone();
    stops.sort_unstable();
    let mut segments = vec![prefix[..candidate.start].to_owned()];
    let mut at = 0;
    for [start, end] in stops {
        if let Some(last) = segments.last_mut() {
            last.push_str(&text[at..start]);
        }
        segments.push(String::new());
        at = end;
    }
    if let Some(last) = segments.last_mut() {
        last.push_str(&text[at..]);
        last.push_str(&prefix[candidate.end..]);
    }
    segments
}

/// Whether the gold tokens from `at` are those of `literal`; the index after
/// them.
fn literal_at(gold: &[Token<'_>], at: usize, literal: &[Token<'_>]) -> Option<usize> {
    let run = gold.get(at..at + literal.len())?;
    let same = run.iter().zip(literal).all(|(a, b)| a.text == b.text);
    same.then_some(at + literal.len())
}

/// How a token changes the nesting.
fn nesting(token: &str) -> isize {
    match token {
        "{" | "\\bgroup" | "\\begingroup" | "\\left" | "\\begin" => 1,
        "}" | "\\egroup" | "\\endgroup" | "\\right" | "\\end" => -1,
        _ => 0,
    }
}

/// Where a literal matches after the shortest balanced run of gold tokens
/// from `at`: where it starts and ends.
fn after_slot(gold: &[Token<'_>], at: usize, literal: &[Token<'_>]) -> Option<(usize, usize)> {
    let mut depth = 0;
    for start in at..=gold.len() {
        if depth == 0 {
            if let Some(end) = literal_at(gold, start, literal) {
                return Some((start, end));
            }
        }
        depth += nesting(gold.get(start)?.text);
        if depth < 0 {
            return None;
        }
    }
    None
}

/// The gold byte ranges that the literal segments of a candidate match, `None`
/// for a segment without a token. The first segment holds the prefix.
pub type Matched = Vec<Option<(usize, usize)>>;

fn range(gold: &[Token<'_>], start: usize, end: usize) -> Option<(usize, usize)> {
    (end > start).then(|| {
        (
            gold[start].span.start as usize,
            gold[end - 1].span.end as usize,
        )
    })
}

/// Matches the segments against gold, which they must follow from its start.
/// The first one, which stands before the first tab stop, must get at least to
/// the byte `reach`: a slot never takes the place of the target.
fn matching(gold: &[Token<'_>], segments: &[String], reach: usize) -> Option<Matched> {
    let first = tokens(segments.first()?);
    let mut at = literal_at(gold, 0, &first)?;
    let mut matched = vec![range(gold, 0, at)];
    for segment in &segments[1..] {
        let (start, end) = after_slot(gold, at, &tokens(segment))?;
        matched.push(range(gold, start, end));
        at = end;
    }
    let reached = matched[0].map_or(0, |(_, end)| end);
    (reached >= reach).then_some(matched)
}

/// A structure hit: a token hit whose whole candidate, slots filled, agrees
/// with gold.
pub fn structure_hit(
    gold: &[Token<'_>],
    prefix: &str,
    candidate: &Candidate,
    reach: usize,
) -> Option<Matched> {
    matching(gold, &segments(prefix, candidate), reach)
}

/// A token hit: the result up to the first tab stop agrees with gold.
pub fn token_hit(gold: &[Token<'_>], prefix: &str, candidate: &Candidate, reach: usize) -> bool {
    let mut segments = segments(prefix, candidate);
    segments.truncate(1);
    matching(gold, &segments, reach).is_some()
}

fn visible(text: &str) -> usize {
    text.chars().filter(|c| !c.is_whitespace()).count()
}

/// The characters of a candidate's literal text that count as typed for the
/// user: those of its tokens outside the tab stops, without whitespace and
/// comments, which the matching ignores. The text is read after the prefix, so
/// that it stays a comment where the prefix opens one.
fn literal_chars(prefix: &str, candidate: &Candidate) -> usize {
    let start = candidate.start;
    let text = [&prefix[..start], &candidate.text].concat();
    let slot = |at: usize| {
        let mut stops = candidate.stops.iter();
        stops.any(|&[a, b]| (start + a..start + b).contains(&at))
    };
    tokens(&text)
        .iter()
        .flat_map(|token| {
            let from = token.span.start as usize;
            token.text.char_indices().map(move |(i, c)| (from + i, c))
        })
        .filter(|&(at, c)| at >= start && !c.is_whitespace() && !slot(at))
        .count()
}

/// The keys a structure hit at `rank` (from 1) saves.
pub fn saved_chars(prefix: &str, candidate: &Candidate, rank: usize) -> i64 {
    let literal = literal_chars(prefix, candidate);
    let typed = visible(&prefix[candidate.start..candidate.end]);
    i64::try_from(literal).unwrap_or(0) - i64::try_from(typed + rank).unwrap_or(0)
}

fn closes_first(text: &str) -> bool {
    tokens(text)
        .first()
        .is_some_and(|token| matches!(token.text, "}" | "\\right" | "\\end"))
}

/// The pooled group of a class (section 6, R10).
pub fn group(class: Class) -> &'static str {
    match class {
        Class::P0 | Class::P1 | Class::P2 | Class::P3 => "PFX",
        Class::Env0 | Class::Env1 | Class::Env2 | Class::End | Class::Delim | Class::Script => {
            "STRUCT"
        }
        Class::Close => "CLOSE",
        Class::NoClose => "NOCLOSE",
        Class::Cmd => "CMD",
        Class::Char => "CHAR",
    }
}

/// The result of one case.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[allow(clippy::struct_excessive_bools)] // A row of the report.
pub struct CaseResult {
    pub id: String,
    pub formula: String,
    pub unit: String,
    pub split: String,
    pub origin: String,
    pub class: String,
    pub group: String,
    pub trigger: String,
    pub depth: usize,
    pub in_script: bool,
    pub target: String,
    pub malformed: bool,
    pub offered: bool,
    pub hit1: bool,
    pub hit5: bool,
    /// The rank of the first token hit, 0 without one.
    pub rank: usize,
    pub structure1: bool,
    pub useful1: bool,
    pub false_close1: bool,
    pub close_hit: bool,
    pub preselect: bool,
    pub preselect_wrong: bool,
    /// The keys saved by the first candidate that is a structure hit.
    pub saved: Option<i64>,
}

/// An edited prefix for KaTeX to judge, or one the grammar cannot complete.
#[derive(Debug, Serialize, Deserialize)]
pub struct Validity {
    pub id: String,
    /// From 1; 0 is `close`.
    pub rank: usize,
    pub text: String,
    pub display: bool,
}

/// Completes the edited prefix with the grammar's closers. `Err` holds the
/// edited prefix that they cannot complete.
pub fn completed(engine: &Engine, text: String, mode: MathMode) -> Result<String, String> {
    let request = AnalyzeRequest::new(text.as_str(), text.len()).with_mode(mode);
    let Ok(analysis) = engine.analyze(&request) else {
        return Err(text);
    };
    let closers = analysis.closers();
    if !closers.complete {
        return Err(text);
    }
    let end = closers
        .replace_partial
        .map_or(text.len(), |span| span.start as usize);
    Ok(format!("{}{}", &text[..end], closers.suffix))
}

/// Scores one case against its formula.
pub fn score_case(
    formula: &Formula,
    input: &Input,
    gold: &Gold,
    prediction: Option<&Option<Prediction>>,
) -> CaseResult {
    let mut result = CaseResult {
        id: gold.id.clone(),
        formula: gold.formula.clone(),
        unit: formula.unit.clone(),
        split: formula.split.clone(),
        origin: formula.origin.clone(),
        class: gold.class.name().to_owned(),
        group: group(gold.class).to_owned(),
        trigger: input.trigger.clone(),
        depth: gold.depth,
        in_script: gold.in_script,
        target: gold.target.clone(),
        ..CaseResult::default()
    };
    // No row is no candidate; a row that does not parse is malformed.
    let Some(row) = prediction else {
        return result;
    };
    let prefix = &input.prefix;
    let Some((list, close)) = row.as_ref().and_then(|row| scored(prefix, row)) else {
        result.malformed = true;
        return result;
    };
    let tokens = tokens(&formula.source);
    let reach = gold.gold_from + gold.target.len();
    result.offered = !list.is_empty();
    for (place, candidate) in list.iter().enumerate() {
        let rank = place + 1;
        let hit = token_hit(&tokens, prefix, candidate, reach);
        let structure = structure_hit(&tokens, prefix, candidate, reach).is_some();
        if hit && result.rank == 0 {
            result.rank = rank;
        }
        if structure && result.saved.is_none() {
            result.saved = Some(saved_chars(prefix, candidate, rank));
        }
        if rank == 1 {
            result.structure1 = structure;
            result.useful1 = structure && saved_chars(prefix, candidate, 1) > 0;
            result.false_close1 = gold.class == Class::NoClose && closes_first(&candidate.text);
        }
    }
    result.hit1 = result.rank == 1;
    result.hit5 = result.rank > 0;
    result.close_hit = close.is_some_and(|c| token_hit(&tokens, prefix, c, reach));
    result.preselect = row.as_ref().is_some_and(|row| row.preselect);
    result.preselect_wrong = result.preselect && result.offered && !result.hit1;
    result
}

/// The validity work list of a case, and the edited prefixes that cannot be
/// completed.
fn validity(
    engine: &Engine,
    input: &Input,
    prediction: Option<&Option<Prediction>>,
    out: &mut (Vec<Validity>, Vec<Validity>),
) {
    let Some(Some(row)) = prediction else { return };
    let Some((list, close)) = scored(&input.prefix, row) else {
        return;
    };
    let ranked = list.into_iter().enumerate().map(|(i, c)| (i + 1, c));
    for (rank, candidate) in ranked.chain(close.map(|c| (0, c))) {
        let text = edited(&input.prefix, candidate);
        let item = |text| Validity {
            id: input.id.clone(),
            rank,
            text,
            display: input.display,
        };
        match completed(engine, text, mode(input.display)) {
            Ok(text) => out.0.push(item(text)),
            Err(text) => out.1.push(item(text)),
        }
    }
}

/// `part / whole`, rounded to 4 places.
pub fn rate(part: f64, whole: usize) -> Value {
    if whole == 0 {
        return Value::Null;
    }
    #[allow(clippy::cast_precision_loss)] // Counts of a test set.
    let value = part / whole as f64;
    json!((value * 10_000.0).round() / 10_000.0)
}

/// The metrics of a set of cases (section 4.5).
pub fn metrics(cases: &[&CaseResult]) -> Value {
    let n = cases.len();
    let count = |test: fn(&CaseResult) -> bool| cases.iter().filter(|c| test(c)).count();
    let share = |part: usize, whole: usize| {
        #[allow(clippy::cast_precision_loss)]
        rate(part as f64, whole)
    };
    let mrr: f64 = cases
        .iter()
        .filter(|c| c.rank > 0)
        .map(|c| 1.0 / f64::from(u8::try_from(c.rank).unwrap_or(u8::MAX)))
        .sum();
    let offered = count(|c| c.offered);
    let no_close = count(|c| c.class == "NOCLOSE");
    let closing = count(|c| c.class == "CLOSE");
    json!({
        "n": n,
        "hit@1": share(count(|c| c.hit1), n),
        "hit@5": share(count(|c| c.hit5), n),
        "mrr@5": rate(mrr, n),
        "structure@1": share(count(|c| c.structure1), n),
        "useful@1": share(count(|c| c.useful1), n),
        "falseClose@1": share(count(|c| c.false_close1), no_close),
        "malformed": count(|c| c.malformed),
        "offered": share(offered, n),
        "abstention": share(n - offered, n),
        "wrongOnly": share(count(|c| c.offered && !c.hit5), n),
        "closerRecall@close": share(count(|c| c.class == "CLOSE" && c.close_hit), closing),
        "closerRecall@1": share(count(|c| c.class == "CLOSE" && c.hit1), closing),
        "preselectWrong": share(count(|c| c.preselect_wrong), n),
        "savedChars": cases.iter().filter_map(|c| c.saved).filter(|&s| s > 0).sum::<i64>(),
    })
}

/// The strata of the headline (section 4.1): the others are reported apart.
pub const HEADLINE: [&str; 2] = ["scipy", "sklearn"];

/// The metrics of the cases under each value of `key`.
fn by(cases: &[&CaseResult], key: fn(&CaseResult) -> String) -> Value {
    let mut groups: BTreeMap<String, Vec<&CaseResult>> = BTreeMap::new();
    for case in cases {
        groups.entry(key(case)).or_default().push(case);
    }
    let rows: Map<String, Value> = groups
        .into_iter()
        .map(|(key, cases)| (key, metrics(&cases)))
        .collect();
    rows.into()
}

/// The metrics per split (and over both), by class, group, origin, trigger and
/// the two tags, and those of the headline strata, if the set has any.
fn tables(cases: &[CaseResult]) -> Value {
    type Key = fn(&CaseResult) -> String;
    let dimensions: [(&str, Key); 6] = [
        ("class", |c| c.class.clone()),
        ("group", |c| c.group.clone()),
        ("origin", |c| c.origin.clone()),
        ("trigger", |c| c.trigger.clone()),
        ("depth", |c| c.depth.to_string()),
        ("inScript", |c| c.in_script.to_string()),
    ];
    let mut splits = Map::new();
    for split in ["all", "dev", "test"] {
        let of_split: Vec<&CaseResult> = cases
            .iter()
            .filter(|c| split == "all" || c.split == split)
            .collect();
        let mut table = Map::new();
        table.insert("all".to_owned(), metrics(&of_split));
        for (name, key) in dimensions {
            table.insert(name.to_owned(), by(&of_split, key));
        }
        let headline: Vec<&CaseResult> = of_split
            .iter()
            .copied()
            .filter(|c| HEADLINE.contains(&c.origin.as_str()))
            .collect();
        if !headline.is_empty() {
            let rows = json!({
                "all": metrics(&headline),
                "class": by(&headline, |c| c.class.clone()),
                "group": by(&headline, |c| c.group.clone()),
            });
            table.insert("headline".to_owned(), rows);
        }
        splits.insert(split.to_owned(), table.into());
    }
    splits.into()
}

/// What is scored.
pub struct Set {
    pub formulas: Vec<Formula>,
    pub cases: Vec<(Input, Gold)>,
}

/// Scores the predictions of a set: the output of `score`. `invalid` is left
/// `null` for the validity check to fill in.
pub fn score(set: &mut Set, predictions: &Predictions) -> Result<Value, String> {
    assign_units(&mut set.formulas);
    let formulas: HashMap<&str, &Formula> =
        set.formulas.iter().map(|f| (f.id.as_str(), f)).collect();
    let engine = engine()?;
    let mut cases = Vec::new();
    let mut lists = (Vec::new(), Vec::new());
    for (index, (input, gold)) in set.cases.iter().enumerate() {
        let row = index + 1;
        let formula = formulas
            .get(gold.formula.as_str())
            .filter(|f| {
                input.id == gold.id
                    && f.source.get(..gold.cursor) == Some(input.prefix.as_str())
                    && f.source
                        .get(gold.gold_from..gold.gold_from + gold.target.len())
                        == Some(gold.target.as_str())
            })
            .ok_or_else(|| format!("case {row}: inputs, gold and formulas do not agree"))?;
        let prediction = predictions.rows.get(&input.id);
        cases.push(guard(row, || {
            validity(&engine, input, prediction, &mut lists);
            score_case(formula, input, gold, prediction)
        })?);
    }
    let malformed = predictions.stray + cases.iter().filter(|c| c.malformed).count();
    let missing = cases
        .iter()
        .filter(|c| !predictions.rows.contains_key(&c.id))
        .count();
    // One producer only if every case has a row that names it.
    let mut producers = set.cases.iter().map(|(input, _)| {
        let row = predictions.rows.get(&input.id).and_then(Option::as_ref);
        row.map_or("", |row| row.producer.as_str())
    });
    let first = producers.next().unwrap_or_default();
    let producer = if (first == ENGINE || first == ENGINE_EXTRA) && producers.all(|p| p == first) {
        first
    } else {
        FILE
    };
    Ok(json!({
        "schemaVersion": 1,
        "producer": producer,
        "malformed": malformed,
        "missing": missing,
        "invalid": Value::Null,
        "metrics": tables(&cases),
        "cases": cases,
        "validity": lists.0,
        "unclosable": lists.1,
    }))
}

/// Reads a file of a set, checks it against the manifest beside it, if there
/// is one, and records its hash in `hashes`.
pub fn read_checked(path: &Path, hashes: &mut Map<String, Value>) -> Result<String, String> {
    let shown = path.display();
    let text = std::fs::read_to_string(path).map_err(|e| format!("cannot read {shown}: {e}"))?;
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default();
    let digest = hex(sha256(text.as_bytes()));
    check_manifest(path, name, &digest)?;
    hashes.insert(name.to_owned(), digest.into());
    Ok(text)
}

/// Refuses a digest that differs from the one `manifest.json`, in the folder
/// of `beside`, holds under `files` for `name`.
pub fn check_manifest(beside: &Path, name: &str, digest: &str) -> Result<(), String> {
    let manifest = beside.with_file_name("manifest.json");
    if !manifest.exists() {
        return Ok(());
    }
    let shown = manifest.display();
    let text =
        std::fs::read_to_string(&manifest).map_err(|e| format!("cannot read {shown}: {e}"))?;
    let value: Value =
        serde_json::from_str(&text).map_err(|_| format!("{shown}: not a manifest"))?;
    match value["files"][name].as_str() {
        Some(expected) if expected != digest => {
            Err(format!("{name} does not match the hash in {shown}"))
        }
        _ => Ok(()),
    }
}

fn rows<T: for<'a> Deserialize<'a>>(text: &str, name: &str) -> Result<Vec<T>, String> {
    text.lines()
        .enumerate()
        .filter(|(_, line)| !line.trim().is_empty())
        .map(|(index, line)| {
            serde_json::from_str(line).map_err(|_| format!("{name} line {}: bad row", index + 1))
        })
        .collect()
}

/// `formulas.jsonl`, `inputs.jsonl`, `gold.jsonl` of a folder.
fn read_set(folder: &Path, hashes: &mut Map<String, Value>) -> Result<Set, String> {
    let mut read = |name: &str| read_checked(&folder.join(name), hashes);
    let formulas = read_formulas(read("formulas.jsonl")?.as_bytes())?;
    let inputs: Vec<Input> = rows(&read("inputs.jsonl")?, "inputs.jsonl")?;
    let gold: Vec<Gold> = rows(&read("gold.jsonl")?, "gold.jsonl")?;
    if inputs.len() != gold.len() {
        return Err("inputs.jsonl and gold.jsonl differ in length".to_owned());
    }
    Ok(Set {
        formulas,
        cases: inputs.into_iter().zip(gold).collect(),
    })
}

/// The set and the predictions in one stream: the formula rows, the lines of
/// `cut --stdin` and prediction rows. Formulas come first, so that an unnamed
/// one gets the number that `cut` gave it.
fn read_stream(input: impl BufRead) -> Result<(Set, Predictions), String> {
    #[derive(Deserialize)]
    struct Line {
        input: Input,
        gold: Gold,
    }
    let mut formulas = String::new();
    let mut cases = Vec::new();
    let mut predictions = Predictions::default();
    for (index, line) in input.lines().enumerate() {
        let row = index + 1;
        let line = line.map_err(|_| format!("line {row}: cannot be read as UTF-8"))?;
        let value: Value = serde_json::from_str(&line).unwrap_or_default();
        if value.get("source").is_some() && value.get("candidates").is_none() {
            formulas.push_str(&line);
        } else if value.get("gold").is_some() {
            let case: Line =
                serde_json::from_value(value).map_err(|_| format!("line {row}: not a case row"))?;
            cases.push((case.input, case.gold));
        } else {
            predictions.add(&line);
        }
        formulas.push('\n');
    }
    let formulas = read_formulas(formulas.as_bytes())?;
    Ok((Set { formulas, cases }, predictions))
}

#[derive(Default)]
struct Options<'a> {
    stdin: bool,
    set: Option<&'a str>,
    predictions: Option<&'a str>,
    sim: Option<&'a str>,
    out: Option<&'a str>,
}

const USAGE: &str = "usage: katex-eval score --set FOLDER --predictions FILE [--sim FILE] \
                     --out FILE\n       katex-eval score --stdin";

/// `katex-eval score`.
pub fn command(
    args: &[String],
    input: impl BufRead,
    output: &mut impl Write,
) -> Result<(), String> {
    let mut options = Options::default();
    let mut args = args.iter().map(String::as_str);
    while let Some(argument) = args.next() {
        match argument {
            "--stdin" => options.stdin = true,
            "--set" => options.set = args.next(),
            "--predictions" => options.predictions = args.next(),
            "--sim" => options.sim = args.next(),
            "--out" => options.out = args.next(),
            _ => return Err(USAGE.to_owned()),
        }
    }
    let written = |_| "cannot write".to_owned();
    if options.stdin {
        if options
            .set
            .or(options.predictions)
            .or(options.sim)
            .or(options.out)
            .is_some()
        {
            return Err(USAGE.to_owned());
        }
        let (mut set, predictions) = read_stream(input)?;
        let result = score(&mut set, &predictions)?;
        return writeln!(output, "{result}").map_err(written);
    }
    let (Some(set), Some(predictions), Some(out)) = (options.set, options.predictions, options.out)
    else {
        return Err(USAGE.to_owned());
    };
    let mut hashes = Map::new();
    let mut set = read_set(Path::new(set), &mut hashes)?;
    let file =
        std::fs::File::open(predictions).map_err(|e| format!("cannot open {predictions}: {e}"))?;
    let predictions = Predictions::read(std::io::BufReader::new(file))?;
    let mut result = score(&mut set, &predictions)?;
    result["set"] = hashes.into();
    if let Some(sim) = options.sim {
        let text = std::fs::read_to_string(sim).map_err(|e| format!("cannot read {sim}: {e}"))?;
        result["sim"] =
            serde_json::from_str(&text).map_err(|_| format!("{sim}: not a simulation result"))?;
    }
    std::fs::write(out, format!("{result}\n")).map_err(|e| format!("cannot write {out}: {e}"))?;
    let summary = &result["metrics"]["all"]["all"];
    writeln!(
        output,
        "cases {}\nhit@1 {}\nuseful@1 {}\nmalformed {}\nto validate {}\nunclosable {}",
        summary["n"],
        summary["hit@1"],
        summary["useful@1"],
        result["malformed"],
        result["validity"].as_array().map_or(0, Vec::len),
        result["unclosable"].as_array().map_or(0, Vec::len),
    )
    .map_err(written)
}

#[cfg(test)]
pub mod tests {
    use super::{
        Candidate, CaseResult, Prediction, saved_chars, score_case, structure_hit, token_hit,
    };
    use crate::case::{Class, Formula, Gold, Input, tokens};
    use crate::run::{Producer, engine};

    /// A case cut by hand: `typed` is what stands before the cursor in
    /// `source`, and `target` the gold text that comes from `gold_from`.
    pub fn case(
        source: &str,
        typed: &str,
        target: &str,
        class: Class,
        display: bool,
    ) -> (Formula, Input, Gold) {
        assert!(source.starts_with(typed), "{source}");
        let gold_from = source.find(target).expect("the target");
        let formula = Formula {
            id: "f".to_owned(),
            source: source.to_owned(),
            display,
            ..Formula::default()
        };
        let input = Input {
            id: "c".to_owned(),
            prefix: typed.to_owned(),
            display,
            trigger: "automatic".to_owned(),
        };
        let gold = Gold {
            id: "c".to_owned(),
            formula: "f".to_owned(),
            class,
            cursor: typed.len(),
            target: target.to_owned(),
            gold_from,
            depth: 0,
            in_script: false,
        };
        (formula, input, gold)
    }

    /// The case answered by the engine.
    fn answered(
        source: &str,
        typed: &str,
        target: &str,
        class: Class,
        display: bool,
    ) -> (CaseResult, Prediction) {
        let (formula, input, gold) = case(source, typed, target, class, display);
        let engine = engine().unwrap();
        let producer = Producer::Engine(&engine, None);
        let row = producer.predict(&input);
        let result = score_case(&formula, &input, &gold, Some(&Some(row.clone())));
        (result, row)
    }

    fn texts(row: &Prediction) -> Vec<&str> {
        row.candidates.iter().map(|c| c.text.as_str()).collect()
    }

    fn close(row: &Prediction) -> Option<&str> {
        row.close.as_ref().map(|c| c.text.as_str())
    }

    #[test]
    fn row_1_a_command_prefix_hits_and_saves_five() {
        let source = "f(x) = \\frac{1}{x}";
        let (r, row) = answered(source, "f(x) = \\fr", "\\frac", Class::P2, false);
        assert_eq!(texts(&row)[..3], ["\\frac{}{}", "\\frak{}", "\\frown"]);
        assert!(r.preselect && r.hit1 && r.structure1 && r.useful1 && !r.preselect_wrong);
        assert_eq!((r.rank, r.saved), (1, Some(5)));
    }

    #[test]
    fn row_2_sqrt_is_first_and_saves_three() {
        let source = "f(x) = \\frac{1}{\\pi \\sqrt{x (1-x)}}";
        let typed = "f(x) = \\frac{1}{\\pi \\sq";
        let (r, row) = answered(source, typed, "\\sqrt", Class::P2, false);
        assert_eq!(row.candidates.len(), 5);
        assert_eq!(texts(&row)[0], "\\sqrt{}");
        assert!(r.hit1 && r.useful1);
        assert_eq!(r.saved, Some(3));
    }

    #[test]
    fn row_3_a_brace_closer_is_reported_and_is_not_noise() {
        let source = "p(k) = \\binom{n}{k} p^k (1-p)^{n-k}";
        let typed = &source[..source.len() - 1];
        let (formula, input, mut gold) = case(source, typed, "}", Class::Close, false);
        gold.gold_from = typed.len();
        let engine = engine().unwrap();
        let row = Producer::Engine(&engine, None).predict(&input);
        let r = score_case(&formula, &input, &gold, Some(&Some(row.clone())));
        assert_eq!((texts(&row), close(&row)), (vec![], Some("}")));
        assert!(r.close_hit && !r.useful1 && !r.offered && !r.hit5);
    }

    #[test]
    fn row_4_a_right_closer_hits_in_the_close_slot_only() {
        let source = "\\left( \\frac{a}{b} \\right)";
        let typed = "\\left( \\frac{a}{b} ";
        let (r, row) = answered(source, typed, "\\right)", Class::Close, false);
        assert_eq!((texts(&row), close(&row)), (vec![], Some("\\right)")));
        assert!(r.close_hit && !r.useful1);
    }

    #[test]
    fn row_5_script_braces_hit_or_are_noise() {
        let (r, row) = answered("x^{2}", "x^", "{", Class::Script, false);
        assert_eq!(texts(&row), ["{}"]);
        assert!(r.hit1 && !r.preselect);
        let (r, _) = answered("x^2", "x^", "2", Class::Script, false);
        assert!(r.offered && !r.hit5);
    }

    #[test]
    fn row_6_an_environment_name_hits() {
        let source = "\\begin{aligned} a &= b \\end{aligned}";
        let (r, row) = answered(source, "\\begin{al", "aligned}", Class::Env2, true);
        assert!(texts(&row)[0].starts_with("aligned}"), "{row:?}");
        assert!(r.hit1);
    }

    #[test]
    fn row_7_nothing_typed_gives_nothing() {
        let (r, row) = answered(
            "f(x) = \\frac{1}{x}",
            "f(x) = ",
            "\\frac",
            Class::Cmd,
            false,
        );
        assert_eq!((texts(&row), close(&row)), (vec![], None));
        assert!(!r.offered && !r.hit5 && !r.malformed);
    }

    #[test]
    fn row_8_a_lone_backslash_misses_with_noise() {
        let (r, row) = answered("\\pi", "\\", "\\pi", Class::P0, false);
        assert_eq!(row.candidates.len(), 5);
        assert!(!row.preselect && r.offered && !r.hit5);
    }

    fn edit(prefix: &str, start: usize, text: &str) -> Candidate {
        Candidate {
            start,
            end: prefix.len(),
            text: text.to_owned(),
            ..Candidate::default()
        }
    }

    #[test]
    fn a_hit_followed_by_junk_is_a_miss() {
        let gold = tokens("a + \\pi + b");
        let prefix = "a + \\p";
        let reach = "a + \\pi".len();
        assert!(token_hit(&gold, prefix, &edit(prefix, 4, "\\pi"), reach));
        assert!(token_hit(&gold, prefix, &edit(prefix, 4, "\\pi +"), reach));
        assert!(!token_hit(&gold, prefix, &edit(prefix, 4, "\\pi x"), reach));
        // Short of the end of the target is a miss too.
        assert!(!token_hit(&gold, "a ", &edit("a ", 2, "+"), reach));
    }

    #[test]
    fn a_structure_hit_needs_both_arguments_braced() {
        let prefix = "\\fr";
        let mut frac = edit(prefix, 0, "\\frac{}{}");
        frac.stops = vec![[6, 6], [8, 8]];
        let hit = |source: &str| structure_hit(&tokens(source), prefix, &frac, 5).is_some();
        assert!(hit("\\frac{1}{x} + 1"));
        assert!(hit("\\frac{\\frac{1}{2}}{x_{i}}"));
        assert!(!hit("\\frac12"));
        assert!(!hit("\\frac{1} x"));
        // A placeholder is a slot too.
        frac.text = "\\frac{p}{q}".to_owned();
        frac.stops = vec![[6, 7], [9, 10]];
        assert!(structure_hit(&tokens("\\frac{1}{x}"), prefix, &frac, 5).is_some());
    }

    #[test]
    fn a_one_character_hit_is_not_useful() {
        let (formula, input, gold) = case("a + b", "a + ", "b", Class::Char, false);
        let row = Prediction {
            candidates: vec![edit(&input.prefix, 4, "b")],
            ..Prediction::default()
        };
        let r = score_case(&formula, &input, &gold, Some(&Some(row)));
        assert!(r.hit1 && r.structure1 && !r.useful1);
        assert_eq!(r.saved, Some(0));
    }

    #[test]
    fn a_comment_saves_nothing() {
        let saved =
            |prefix: &str, text: &str| saved_chars(prefix, &edit(prefix, prefix.len(), text), 1);
        assert_eq!(saved("a", "}"), 0);
        assert_eq!(saved("a", "}%zzzzzzzzzzzz\n"), 0);
        assert_eq!(saved("a", "} % zz\n+"), 1);
        // The prefix opens the comment.
        assert_eq!(saved("a %", "zzzzzzzz"), -1);
        // A stop inside a comment takes nothing off.
        let mut hidden = edit("a", 1, "}%zz");
        hidden.stops = vec![[2, 4]];
        assert_eq!(saved_chars("a", &hidden, 1), 0);
    }

    #[test]
    fn a_slot_cannot_take_the_place_of_the_target() {
        let prefix = "a + ";
        let mut braces = edit(prefix, prefix.len(), "{}");
        braces.stops = vec![[1, 1]];
        let gold = tokens("a + {\\pi}");
        let reach = "a + {\\pi".len();
        assert!(structure_hit(&gold, prefix, &braces, reach).is_none());
        assert!(structure_hit(&gold, prefix, &braces, "a + {".len()).is_some());
    }

    #[test]
    fn duplicates_are_dropped_and_a_sixth_candidate_is_ignored() {
        let (formula, input, gold) = case("a + b", "a + ", "b", Class::Char, false);
        let score = |texts: &[&str]| {
            let row = Prediction {
                candidates: texts.iter().map(|t| edit(&input.prefix, 4, t)).collect(),
                ..Prediction::default()
            };
            score_case(&formula, &input, &gold, Some(&Some(row)))
        };
        assert_eq!(score(&["x", "x", "b"]).rank, 2);
        assert_eq!(score(&["1", "2", "3", "4", "4", "b"]).rank, 5);
        let sixth = score(&["1", "2", "3", "4", "5", "b"]);
        assert!(sixth.offered && !sixth.hit5);
    }

    #[test]
    fn malformed_rows_count_and_score_as_empty() {
        let (formula, input, gold) = case("a + é", "a + ", "é", Class::Char, false);
        let mut predictions = super::Predictions::default();
        for line in [
            "{\"id\":\"c\",\"candidates\":7}",
            "not json",
            "{\"id\":\"c\",\"candidates\":[]}",
        ] {
            predictions.add(line);
        }
        // The unreadable line and the second row of `c`.
        assert_eq!(predictions.stray, 2);
        let r = score_case(&formula, &input, &gold, predictions.rows.get("c"));
        assert!(r.malformed && !r.offered);
        for (start, end, stops) in [
            (9, 9, vec![]),
            (4, 3, vec![]),
            (4, 4, vec![[0, 5]]),
            (4, 4, vec![[1, 1]]),
        ] {
            let bad = Candidate {
                start,
                end,
                text: "éé".to_owned(),
                stops,
                ..Candidate::default()
            };
            let row = Prediction {
                candidates: vec![edit(&input.prefix, 4, "é"), bad],
                ..Prediction::default()
            };
            let r = score_case(&formula, &input, &gold, Some(&Some(row)));
            assert!(r.malformed && !r.offered && !r.hit5, "{start} {end}");
        }
    }
}
