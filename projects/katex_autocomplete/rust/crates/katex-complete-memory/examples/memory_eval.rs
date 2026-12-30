//! The counts of the owner's memory evaluation (design 12.8), for
//! `rust/oracle/memory-notes.mjs`.
//!
//! It reads one JSON object per line, `{"file", "source", "display"}`, the
//! lines of one file together. It hides each formula from a memory of all of
//! them, types its start and asks the engine to complete it.
//!
//! It prints integers under fixed names only, as `count <name> <n>` and `cell
//! <variant> <mode> <trigger> <k> <n>...` lines. The formulas are private:
//! nothing of them may be printed, and a panic names only its row.
//!
//! For the self-test, `KATEX_NOTES_TEST_PANIC=<line>` panics when the formula
//! of that input line is hidden, with the formula as the message.

use std::collections::{HashMap, HashSet};
use std::io::{self, Read, Write};
use std::panic::{self, AssertUnwindSafe};
use std::process::ExitCode;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use katex_complete::{
    CandidateSource, CheckRequest, CompletionRequest, Engine, EngineConfig, MathMode, TriggerKind,
};
use katex_complete_memory::{Ingest, Memory, MemoryConfig, SharedMemory};
use serde_json::Value;

// The crate's own keys and ingest rules, which it does not export. Compiled in,
// so that a hit and a merge mean here what they mean in the memory.
#[allow(dead_code)]
#[path = "../src/key.rs"]
mod key;

use key::{KeyGrammar, SEPARATOR, trim};

/// The lengths typed, in bytes.
const TYPED: [usize; 5] = [2, 4, 8, 12, 20];
const VARIANTS: [&str; 2] = ["formula-out", "file-out"];
const MODES: [(&str, MathMode); 2] = [("inline", MathMode::Inline), ("display", MathMode::Display)];
const TRIGGERS: [(&str, TriggerKind); 2] = [
    ("automatic", TriggerKind::Automatic),
    ("invoked", TriggerKind::Invoked),
];

/// The input line being worked on, for a panic.
static ROW: AtomicUsize = AtomicUsize::new(0);

/// One formula where it was found.
struct Occurrence {
    source: String,
    display: bool,
    /// Its input line.
    row: usize,
}

/// The formulas of one file, which is one origin.
struct File {
    origin: String,
    /// Its first input line.
    row: usize,
    formulas: Vec<Occurrence>,
}

impl File {
    fn texts(&self) -> impl Iterator<Item = &str> {
        self.formulas.iter().map(|o| o.source.as_str())
    }
}

/// The counts of one variant, mode, trigger and length.
#[derive(Clone, Copy, Default)]
struct Cell {
    eligible: usize,
    candidate: usize,
    first: usize,
    three: usize,
    wrong: usize,
    saved_first: usize,
    saved_three: usize,
}

/// What must be zero.
#[derive(Clone, Copy, Default)]
struct Unsafe {
    check: usize,
    key: usize,
    preselect: usize,
}

/// What one completion gave.
#[derive(Default)]
struct Outcome {
    /// The candidates of memory.
    offered: usize,
    /// The place of the first that gives the hidden formula, and the
    /// characters it saves.
    hit: Option<(usize, usize)>,
    violations: Unsafe,
    failed: bool,
    micros: u64,
}

struct Evaluation {
    engine: Engine,
    keys: KeyGrammar,
    /// The key of every formula the memory can hold.
    known: HashSet<String>,
    /// By variant, mode, trigger and length.
    cells: [[[[Cell; 5]; 2]; 2]; 2],
    violations: Unsafe,
    panics: usize,
    errors: usize,
    micros: Vec<u64>,
    /// The input line at which to panic, for the self-test.
    test_panic: Option<usize>,
}

impl Evaluation {
    /// One completion at the end of `typed`, a start of the formula whose key
    /// is `target`.
    fn complete(&self, typed: &str, mode: MathMode, trigger: TriggerKind, target: &str) -> Outcome {
        let mut outcome = Outcome::default();
        let request = CompletionRequest::new(typed, typed.len())
            .with_mode(mode)
            .with_trigger(trigger);
        let start = Instant::now();
        let response = self.engine.complete(&request);
        outcome.micros = micros(start);
        let Ok(response) = response else {
            outcome.failed = true;
            return outcome;
        };
        let from_memory = |source| source == CandidateSource::Memory;
        if response.preselect
            && response
                .candidates
                .first()
                .is_some_and(|c| from_memory(c.source))
        {
            outcome.violations.preselect += 1;
        }
        for candidate in response.candidates.iter().filter(|c| from_memory(c.source)) {
            let place = outcome.offered;
            outcome.offered += 1;
            let start = candidate.edit.range.start as usize;
            let end = candidate.edit.range.end as usize;
            let (Some(head), Some(tail), Some(replaced)) =
                (typed.get(..start), typed.get(end..), typed.get(start..))
            else {
                outcome.violations.check += 1;
                continue;
            };
            let result = [head, &candidate.edit.new_text, tail].concat();
            let check = CheckRequest::new(result.as_str()).with_mode(mode);
            if !self.engine.check(&check).is_ok_and(|c| c.is_valid()) {
                outcome.violations.check += 1;
            }
            let key = self.keys.lex(&result).key;
            if !self.known.contains(&key) {
                outcome.violations.key += 1;
            }
            if outcome.hit.is_none() && key == target {
                let saved = candidate
                    .edit
                    .new_text
                    .chars()
                    .count()
                    .saturating_sub(replaced.chars().count());
                outcome.hit = Some((place, saved));
            }
        }
        outcome
    }

    /// Types the starts of a hidden formula. `count` is how many occurrences
    /// stand for it.
    fn hidden(&mut self, variant: usize, formula: &str, display: bool, count: usize) {
        let target = self.keys.lex(formula).key;
        let mode = usize::from(display);
        for (t, &(_, trigger)) in TRIGGERS.iter().enumerate() {
            for (k, &length) in TYPED.iter().enumerate() {
                let mut length = length.min(formula.len());
                while !formula.is_char_boundary(length) {
                    length -= 1;
                }
                if length == 0 || length >= formula.len() {
                    continue;
                }
                let Some(typed) = formula.get(..length) else {
                    continue;
                };
                let outcome = panic::catch_unwind(AssertUnwindSafe(|| {
                    self.complete(typed, MODES[mode].1, trigger, &target)
                }));
                let cell = &mut self.cells[variant][mode][t][k];
                cell.eligible += count;
                let Ok(outcome) = outcome else {
                    self.panics += 1;
                    continue;
                };
                self.micros.push(outcome.micros);
                self.errors += usize::from(outcome.failed);
                self.violations.check += outcome.violations.check;
                self.violations.key += outcome.violations.key;
                self.violations.preselect += outcome.violations.preselect;
                if outcome.offered == 0 {
                    continue;
                }
                cell.candidate += count;
                match outcome.hit {
                    Some((place, saved)) => {
                        if place == 0 {
                            cell.first += count;
                            cell.saved_first += saved * count;
                        }
                        if place < 3 {
                            cell.three += count;
                            cell.saved_three += saved * count;
                        }
                    }
                    None => cell.wrong += count,
                }
            }
        }
    }
}

fn micros(start: Instant) -> u64 {
    u64::try_from(start.elapsed().as_micros()).unwrap_or(u64::MAX)
}

/// The key with the braces around a single token left out.
fn without_single_braces(key: &str) -> String {
    let mut tokens: Vec<&str> = Vec::new();
    for token in key.split_terminator(SEPARATOR) {
        tokens.push(token);
        if let [.., "{", inner, "}"] = tokens[..] {
            if !matches!(inner, "{" | "}" | " ") {
                tokens.truncate(tokens.len() - 3);
                tokens.push(inner);
            }
        }
    }
    tokens.join("\u{1f}")
}

/// The files of the input, or the line that cannot be read.
fn read(input: &str) -> Result<(Vec<File>, usize), usize> {
    let mut files: Vec<File> = Vec::new();
    let mut empty = 0;
    for (i, line) in input.lines().enumerate() {
        let row = i + 1;
        let value: Value = serde_json::from_str(line).map_err(|_| row)?;
        let (Some(file), Some(source), Some(display)) = (
            value["file"].as_u64(),
            value["source"].as_str(),
            value["display"].as_bool(),
        ) else {
            return Err(row);
        };
        let source = trim(source).into_owned();
        if source.is_empty() {
            empty += 1;
            continue;
        }
        let origin = file.to_string();
        if files.last().is_none_or(|f| f.origin != origin) {
            files.push(File {
                origin,
                row,
                formulas: Vec::new(),
            });
        }
        if let Some(file) = files.last_mut() {
            file.formulas.push(Occurrence {
                source,
                display,
                row,
            });
        }
    }
    Ok((files, empty))
}

/// What the formulas are, before anything is hidden.
struct Census {
    occurrences: usize,
    spellings: usize,
    keys: usize,
    keys_without_braces: usize,
    /// Occurrences whose key is found once.
    seen_once: usize,
    /// The most occurrences that each variant can find: those the memory can
    /// hold whose key is also elsewhere.
    ceiling_formula_out: usize,
    ceiling_file_out: usize,
    /// The keys the memory can hold.
    known: HashSet<String>,
}

fn census(files: &[File], keys: &KeyGrammar, max_bytes: usize) -> Census {
    // By spelling: its key, and whether the memory keeps it.
    let mut spellings: HashMap<&str, (String, bool)> = HashMap::new();
    for source in files.iter().flat_map(File::texts) {
        spellings.entry(source).or_insert_with(|| {
            let kept = keys.screen(source, max_bytes, &mut Ingest::default());
            (keys.lex(source).key, kept.is_some())
        });
    }
    // By key: its occurrences, one of its files and whether it has another.
    let mut by_key: HashMap<&str, (usize, &str, bool)> = HashMap::new();
    for file in files {
        for source in file.texts() {
            let entry =
                by_key
                    .entry(spellings[source].0.as_str())
                    .or_insert((0, &file.origin, false));
            entry.0 += 1;
            entry.2 |= entry.1 != file.origin;
        }
    }
    let mut census = Census {
        occurrences: 0,
        spellings: spellings.len(),
        keys: by_key.len(),
        keys_without_braces: by_key
            .keys()
            .map(|key| without_single_braces(key))
            .collect::<HashSet<_>>()
            .len(),
        seen_once: 0,
        ceiling_formula_out: 0,
        ceiling_file_out: 0,
        known: spellings
            .values()
            .filter(|(_, kept)| *kept)
            .map(|(key, _)| key.clone())
            .collect(),
    };
    for source in files.iter().flat_map(File::texts) {
        let (key, _) = &spellings[source];
        let (count, _, elsewhere) = by_key[key.as_str()];
        let held = census.known.contains(key);
        census.occurrences += 1;
        census.seen_once += usize::from(count == 1);
        census.ceiling_formula_out += usize::from(held && count > 1);
        census.ceiling_file_out += usize::from(held && elsewhere);
    }
    census
}

/// Hides one occurrence at a time: other copies stay.
fn formula_out(evaluation: &mut Evaluation, memory: &SharedMemory, files: &[File]) {
    for file in files {
        ROW.store(file.row, Ordering::Relaxed);
        // The note being written in counts as just seen, hidden formula or
        // not.
        memory.write(|m| m.set_origin(&file.origin, file.texts()));
        let mut copies: HashMap<&str, usize> = HashMap::new();
        for source in file.texts() {
            *copies.entry(source).or_default() += 1;
        }
        // Equal occurrences give equal results.
        let mut done = HashSet::new();
        for formula in &file.formulas {
            if !done.insert((formula.source.as_str(), formula.display)) {
                continue;
            }
            ROW.store(formula.row, Ordering::Relaxed);
            // Outside `catch_unwind`, so that the run ends as on a real panic.
            assert!(
                evaluation.test_panic != Some(formula.row),
                "{}",
                formula.source
            );
            let count = file
                .formulas
                .iter()
                .filter(|o| o.source == formula.source && o.display == formula.display)
                .count();
            let only = copies[formula.source.as_str()] == 1;
            if only {
                let rest = file.texts().filter(|source| *source != formula.source);
                memory.write(|m| m.set_origin(&file.origin, rest));
            }
            evaluation.hidden(0, &formula.source, formula.display, count);
            if only {
                memory.write(|m| m.set_origin(&file.origin, file.texts()));
            }
        }
    }
}

/// Hides a whole file at a time.
fn file_out(evaluation: &mut Evaluation, memory: &SharedMemory, files: &[File]) {
    for file in files {
        ROW.store(file.row, Ordering::Relaxed);
        memory.write(|m| m.remove_origin(&file.origin));
        let mut counts: HashMap<(&str, bool), usize> = HashMap::new();
        for o in &file.formulas {
            *counts.entry((&o.source, o.display)).or_default() += 1;
        }
        for formula in &file.formulas {
            // Taken out, so that it is evaluated once.
            if let Some(count) = counts.remove(&(formula.source.as_str(), formula.display)) {
                ROW.store(formula.row, Ordering::Relaxed);
                evaluation.hidden(1, &formula.source, formula.display, count);
            }
        }
        memory.write(|m| m.set_origin(&file.origin, file.texts()));
    }
}

/// Every file into the memory. The counts are added, too long, too short,
/// comment, definition and over capacity.
fn ingest(memory: &mut Memory, files: &[File]) -> [usize; 6] {
    let mut sums = [0; 6];
    for file in files {
        ROW.store(file.row, Ordering::Relaxed);
        let report = memory.set_origin(&file.origin, file.texts());
        let counts = [
            report.added,
            report.too_long,
            report.too_short,
            report.comment,
            report.definition,
            report.over_capacity,
        ];
        for (sum, count) in sums.iter_mut().zip(counts) {
            *sum += count;
        }
    }
    sums
}

fn write_counts(
    out: &mut impl Write,
    counts: &[(&str, usize)],
    times: &[(&str, u64)],
) -> io::Result<()> {
    for (name, count) in counts {
        writeln!(out, "count {name} {count}")?;
    }
    for (name, time) in times {
        writeln!(out, "count {name} {time}")?;
    }
    Ok(())
}

fn write_cells(out: &mut impl Write, cells: &[[[[Cell; 5]; 2]; 2]; 2]) -> io::Result<()> {
    for (variant, modes) in VARIANTS.iter().zip(cells) {
        for ((mode, _), triggers) in MODES.iter().zip(modes) {
            for ((trigger, _), lengths) in TRIGGERS.iter().zip(triggers) {
                for (k, c) in TYPED.iter().zip(lengths) {
                    writeln!(
                        out,
                        "cell {variant} {mode} {trigger} {k} {} {} {} {} {} {} {}",
                        c.eligible,
                        c.candidate,
                        c.first,
                        c.three,
                        c.wrong,
                        c.saved_first,
                        c.saved_three
                    )?;
                }
            }
        }
    }
    Ok(())
}

fn run(input: &str, out: &mut impl Write) -> io::Result<ExitCode> {
    let Ok((files, empty)) = read(input) else {
        return Ok(ExitCode::from(2));
    };
    let Ok(engine) = Engine::new(EngineConfig::default()) else {
        return Ok(ExitCode::from(2));
    };
    let config = MemoryConfig::default();
    let keys = KeyGrammar::new();
    let census = census(&files, &keys, config.max_formula_bytes);

    let mut memory = Memory::new(config);
    let start = Instant::now();
    let ingest = ingest(&mut memory, &files);
    let ingest_micros = micros(start);
    let stored = memory.len();
    let memory = SharedMemory::new(memory);

    let mut evaluation = Evaluation {
        engine: engine.with_provider(Box::new(memory.provider())),
        keys,
        known: census.known,
        cells: Default::default(),
        violations: Unsafe::default(),
        panics: 0,
        errors: 0,
        micros: Vec::new(),
        test_panic: std::env::var("KATEX_NOTES_TEST_PANIC")
            .ok()
            .and_then(|line| line.parse().ok()),
    };
    formula_out(&mut evaluation, &memory, &files);
    file_out(&mut evaluation, &memory, &files);

    evaluation.micros.sort_unstable();
    let times = &evaluation.micros;
    let percentile = |p: usize| {
        times
            .get((times.len() * p / 100).min(times.len().saturating_sub(1)))
            .copied()
            .unwrap_or(0)
    };
    let [
        added,
        too_long,
        too_short,
        comment,
        definition,
        over_capacity,
    ] = ingest;
    let counts = [
        ("occurrences", census.occurrences),
        ("empty", empty),
        ("spellings", census.spellings),
        ("keys", census.keys),
        ("keys_without_braces", census.keys_without_braces),
        ("seen_once", census.seen_once),
        ("ceiling_formula_out", census.ceiling_formula_out),
        ("ceiling_file_out", census.ceiling_file_out),
        ("stored", stored),
        ("ingest_added", added),
        ("ingest_too_long", too_long),
        ("ingest_too_short", too_short),
        ("ingest_comment", comment),
        ("ingest_definition", definition),
        ("ingest_over_capacity", over_capacity),
        ("completions", times.len()),
        ("errors", evaluation.errors),
        ("unsafe_check", evaluation.violations.check),
        ("unsafe_key", evaluation.violations.key),
        ("unsafe_preselect", evaluation.violations.preselect),
        ("panics", evaluation.panics),
    ];
    let times = [
        ("ingest_us", ingest_micros),
        ("p50_us", percentile(50)),
        ("p90_us", percentile(90)),
        ("p99_us", percentile(99)),
        ("max_us", times.last().copied().unwrap_or(0)),
    ];
    write_counts(out, &counts, &times)?;
    write_cells(out, &evaluation.cells)?;
    Ok(ExitCode::SUCCESS)
}

fn main() -> ExitCode {
    // A panic message can quote a formula.
    panic::set_hook(Box::new(|_| {
        let _ = writeln!(io::stderr(), "panic at row {}", ROW.load(Ordering::Relaxed));
    }));
    let mut input = String::new();
    if io::stdin().read_to_string(&mut input).is_err() {
        return ExitCode::from(2);
    }
    run(&input, &mut io::stdout().lock()).unwrap_or(ExitCode::from(2))
}
