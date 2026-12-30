//! The properties of the memory design, section 12.3, through the real engine.
//!
//! | Property | Test |
//! | -------- | ---- |
//! | P1, P2, P3 | `generated_formulas_keep_p1_to_p3`, `corpus_formulas_keep_p1_to_p3` |
//! | P1 (`check`) | `p1_a_record_that_fails_check_is_not_offered` |
//! | P4 | `p4_an_empty_memory_changes_nothing` |
//! | P5 | `p5_a_removed_origin_leaves_no_trace` |
//! | P6 | `p6_the_order_of_insertion_changes_nothing` |
//! | P7 (with `serde`) | `p7_a_restored_memory_answers_the_same` |
//!
//! All formulas are the committed corpus or invented. So that a debug build
//! stays quick, the tests sample formulas, rows and, for P6 and P7, cursors;
//! the ignored ones take every formula and row at every character boundary:
//!
//! ```sh
//! cargo test --release -p katex-complete-memory --test properties -- --ignored
//! ```
//!
//! `KATEX_FUZZ_SEED` changes what is generated and sampled.

use std::collections::HashSet;
use std::path::PathBuf;

use katex_complete::grammar::{Grammar, Mode};
use katex_complete::{
    CandidateSource, CompletionRequest, CompletionResponse, Engine, EngineConfig, Macro, MathMode,
    PositionEncoding, Span, Strictness, TokenKind, TriggerKind, next_token,
};
use katex_complete_memory::{FormulaId, Memory, MemoryConfig, SharedMemory};
use serde_json::Value;

const UTF8: PositionEncoding = PositionEncoding::Utf8;
const TRIGGERS: [TriggerKind; 2] = [TriggerKind::Automatic, TriggerKind::Invoked];

/// `SplitMix64`, which needs no dependency.
struct Random(u64);

impl Random {
    fn new(salt: u64) -> Self {
        let given = std::env::var("KATEX_FUZZ_SEED").ok();
        let seed = given.and_then(|s| s.parse().ok()).unwrap_or(0x004b_6154);
        Self(salt.wrapping_mul(0x1000_0001) ^ seed)
    }

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut value = self.0;
        value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        value ^ (value >> 31)
    }

    fn below(&mut self, bound: usize) -> usize {
        usize::try_from(self.next() % bound as u64).unwrap_or(0)
    }

    fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len())]
    }

    fn shuffle<T>(&mut self, items: &mut [T]) {
        for i in (1..items.len()).rev() {
            items.swap(i, self.below(i + 1));
        }
    }
}

/// A formula and whether it needs display math.
#[derive(Clone)]
struct Formula {
    text: String,
    mode: MathMode,
}

fn fixture(name: &str) -> Vec<Value> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(name);
    let file = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{name}: {e}"));
    file.lines()
        .map(|line| serde_json::from_str(line).unwrap_or_else(|e| panic!("{e}")))
        .collect()
}

/// The committed corpus, each source once in each of its modes.
fn corpus() -> Vec<Formula> {
    let rows: Vec<Formula> = fixture("corpus.jsonl")
        .iter()
        .filter_map(|row| {
            Some(Formula {
                text: row["source"].as_str()?.trim().to_owned(),
                mode: if row["display"].as_bool()? {
                    MathMode::Display
                } else {
                    MathMode::Inline
                },
            })
        })
        .collect();
    assert!(rows.len() > 2_000, "{} rows", rows.len());
    rows
}

/// What opens a family of formulas with a shared prefix, what closes it, and
/// whether it needs display math.
const FAMILIES: [(&str, &str, bool); 13] = [
    ("\\frac{\\partial L}{\\partial ", "} = 0", false),
    ("\\int_0^{", "} x \\, dx", false),
    ("\\sum_{i=1}^{n} ", " = S_n", false),
    ("\\sigma(x) = ", " + e^{-x}", false),
    ("\\text{if } x > ", " \\text{ and not}", false),
    ("\\mathbb{E}_{x \\sim p}[", "]", false),
    ("\\RR^n \\times ", " \\to \\RR", false),
    ("\\left( \\frac{a}{b} + ", " \\right)^2", false),
    ("\\url{a%b} + ", " + \\text{a b}", false),
    (
        "\\begin{aligned} p &= ",
        " \\\\ r &= s \\end{aligned}",
        false,
    ),
    ("\\begin{pmatrix} 1 & ", " \\\\ 0 & 1 \\end{pmatrix}", false),
    ("\\begin{align} y &= ", " \\end{align}", true),
    ("a^2 + \\sqrt[3]{", "} + \\{b\\}", false),
];

const MIDDLES: [&str; 14] = [
    "w_i",
    "b",
    "\\alpha + \\beta",
    "x^{2}",
    "x^2",
    "\\hat{y}_j",
    "n+1",
    "\\frac{1}{n}",
    "\\text{max value}",
    "\\RR^m",
    "a\\ b",
    "\\mathrm{d}t",
    "\\sqrt{\\pi}",
    "\u{1d465} \u{4e2d}",
];

/// `formula` with a space after some tokens, or with none, where both read the
/// same.
fn respaced(random: &mut Random, formula: &str) -> String {
    if formula.contains("\\text") || formula.contains("\\url") || random.below(2) == 0 {
        formula.replace(" + ", "+").replace(" = ", "=")
    } else {
        formula.replace('{', "{ ").replace('+', " +  ")
    }
}

/// Families with shared prefixes, spacing variants, catalog rows of the corpus
/// inside them and formulas near the length limit.
fn generated(random: &mut Random) -> Vec<Formula> {
    let catalog: Vec<String> = fixture("corpus.jsonl")
        .iter()
        .filter(|row| row["origin"] == "catalog" && row["display"] == false)
        .filter_map(|row| row["source"].as_str().map(str::to_owned))
        .filter(|source| source.len() <= 60)
        .collect();
    assert!(catalog.len() > 100, "{} catalog rows", catalog.len());
    let mut formulas = Vec::new();
    for (open, close, display) in FAMILIES {
        let mode = if display {
            MathMode::Display
        } else {
            MathMode::Inline
        };
        let mut add = |text: String| {
            formulas.push(Formula {
                text: text.trim().to_owned(),
                mode,
            });
        };
        for _ in 0..5 {
            let middle = *random.pick(&MIDDLES);
            add(format!("{open}{middle}{close}"));
        }
        let first = format!("{open}{}{close}", random.pick(&MIDDLES));
        add(respaced(random, &first));
        add(first);
        for _ in 0..2 {
            add(format!("{open}{}{close}", random.pick(&catalog)));
        }
    }
    for i in 0..3 {
        let mut text = format!("\\frac{{a_{i}}}{{b}}");
        let target = 1_960 + 13 * i;
        while text.len() < target {
            text.push_str(" + x_{1}");
        }
        formulas.push(Formula {
            text,
            mode: MathMode::Inline,
        });
    }
    formulas
}

/// The closers that `head` still lacks.
fn closers(head: &str) -> String {
    let mut open = Vec::new();
    let mut escaped = false;
    for c in head.chars() {
        if !escaped {
            match c {
                '{' => open.push('}'),
                '(' => open.push(')'),
                '[' => open.push(']'),
                '}' | ')' | ']' if open.last() == Some(&c) => {
                    open.pop();
                }
                _ => {}
            }
        }
        escaped = c == '\\' && !escaped;
    }
    open.iter().rev().collect()
}

/// The character boundaries of `text`; if there are more than `most`, the two
/// ends and some places between.
fn boundaries(random: &mut Random, text: &str, most: usize) -> Vec<usize> {
    let all: Vec<usize> = (0..=text.len())
        .filter(|&at| text.is_char_boundary(at))
        .collect();
    if all.len() <= most {
        return all;
    }
    let mut some = vec![0, text.len()];
    some.extend((2..most.min(12)).map(|_| *random.pick(&all)));
    some
}

/// The most boundaries of one formula where every one is meant: more are only
/// in the formulas near the length limit.
const EVERY: usize = 150;

/// The sources typed for `formula` cut at `at`: the suffix dropped, kept and
/// replaced by fill tokens, and the auto-paired closers. The last one leaves a
/// gap before a shorter suffix: with all of it kept there is nothing to add,
/// unless another record is longer.
fn typed(formula: &str, at: usize) -> Vec<String> {
    let (head, suffix) = formula.split_at(at);
    let mut tails = vec![String::new(), suffix.to_owned(), closers(head)];
    let mut gap = suffix.len().div_ceil(2);
    while !suffix.is_char_boundary(gap) {
        gap += 1;
    }
    tails.push(suffix[gap..].to_owned());
    tails.extend([")", "]", "}", "}{}"].map(str::to_owned));
    tails.sort_unstable();
    tails.dedup();
    tails.iter().map(|tail| format!("{head}{tail}")).collect()
}

fn engine() -> Engine {
    let macros = vec![Macro::new("\\RR", "\\mathbb{R}")];
    Engine::new(EngineConfig::default().with_macros(macros)).unwrap_or_else(|e| panic!("{e}"))
}

fn complete(
    engine: &Engine,
    source: &str,
    cursor: usize,
    mode: MathMode,
    trigger: TriggerKind,
) -> CompletionResponse {
    let request = CompletionRequest::new(source, cursor)
        .with_encoding(UTF8)
        .with_mode(mode)
        .with_trigger(trigger);
    engine.complete(&request).unwrap_or_else(|e| panic!("{e}"))
}

/// The key of design 6.1, written again here from the public lexer, so that
/// the crate's own is not its judge.
fn key(grammar: &std::sync::Arc<Grammar>, source: &str) -> Vec<String> {
    let mut state = grammar.start();
    let mut key = Vec::new();
    let mut at = 0;
    while let Some(token) = next_token(source, at, state.lex_mode()) {
        at = token.span.end as usize;
        let spaces_count = state.lex_mode() || state.mode() == Mode::Text;
        let _ = state.feed(token.terminal());
        match token.kind {
            TokenKind::Space if spaces_count => key.push(" ".to_owned()),
            TokenKind::Space | TokenKind::Comment { .. } => {}
            TokenKind::ControlSpace => key.push("\\ ".to_owned()),
            _ => key.push(token.text.to_owned()),
        }
    }
    key
}

/// What a memory should hold: the texts in the order of their serials.
#[derive(Default)]
struct Model {
    texts: Vec<String>,
}

impl Model {
    /// `set_origin`, which the model follows: each new text that the memory
    /// keeps gets the next serial.
    fn set_origin(&mut self, memory: &SharedMemory, origin: &str, formulas: &[&str]) {
        for &text in formulas {
            let mut probe = Memory::new(MemoryConfig::default());
            if !self.texts.iter().any(|t| t == text) && probe.set_origin("probe", [text]).added == 1
            {
                self.texts.push(text.to_owned());
            }
        }
        memory.write(|m| m.set_origin(origin, formulas.iter().copied()));
        assert_eq!(memory.read(Memory::len), self.texts.len());
    }

    fn text(&self, data: &str) -> &str {
        let serial = data.split_once('.').map(|(_, serial)| serial.parse());
        match serial {
            Some(Ok(serial)) => self.texts.get::<usize>(serial),
            _ => None,
        }
        .map_or_else(|| panic!("an id of no record"), String::as_str)
    }

    /// `response` with each id replaced by the text of the record it names.
    /// A built-in candidate has one too if the engine merged a memory proposal
    /// with the same edit into it.
    fn named(&self, mut response: CompletionResponse) -> CompletionResponse {
        for candidate in &mut response.candidates {
            if let Some(data) = &candidate.data {
                if FormulaId::from_data(data).is_some() {
                    candidate.data = Some(self.text(data).to_owned());
                }
            }
        }
        response
    }
}

/// How often each kind of edit was seen, so that no property holds for lack of
/// candidates.
#[derive(Debug, Default)]
struct Seen {
    end: usize,
    fill: usize,
    suffix: usize,
}

/// A memory, its engine and what P1 to P3 compare with.
struct World {
    memory: SharedMemory,
    model: Model,
    engine: Engine,
    keys: HashSet<Vec<String>>,
    lexer: std::sync::Arc<Grammar>,
}

impl World {
    /// One origin for each formula; every third one has a second.
    fn new(formulas: &[Formula]) -> Self {
        let memory = SharedMemory::new(Memory::new(MemoryConfig::default()));
        let mut model = Model::default();
        for (i, formula) in formulas.iter().enumerate() {
            model.set_origin(&memory, &format!("a/{i}"), &[&formula.text]);
            if i % 3 == 0 {
                model.set_origin(&memory, &format!("b/{i}"), &[&formula.text]);
            }
        }
        let lexer = Grammar::new(MathMode::Display, Strictness::default(), &[])
            .unwrap_or_else(|e| panic!("{e}"));
        let keys = model.texts.iter().map(|t| key(&lexer, t)).collect();
        let engine = engine().with_provider(Box::new(memory.provider()));
        Self {
            memory,
            model,
            engine,
            keys,
            lexer,
        }
    }

    /// P1, P2 and P3 on the response to `source`.
    fn check(
        &self,
        source: &str,
        cursor: usize,
        mode: MathMode,
        trigger: TriggerKind,
        seen: &mut Seen,
    ) {
        let response = complete(&self.engine, source, cursor, mode, trigger);
        let first = response.candidates.first();
        assert!(
            !(response.preselect && first.is_some_and(|c| c.source == CandidateSource::Memory)),
            "P3: {source:?} at {cursor}"
        );
        let Span { start, end } = response.replace;
        for candidate in &response.candidates {
            if candidate.source != CandidateSource::Memory {
                continue;
            }
            let range = candidate.edit.range;
            let what = format!(
                "{source:?} at {cursor}: {:?} {range:?}",
                candidate.edit.new_text
            );
            let (from, to) = (range.start as usize, range.end as usize);
            // P2: the range is the word at the cursor, or reaches the end over
            // closers alone, and the text starts with what was typed in it.
            assert_eq!(range.start, start, "P2: {what}");
            assert!(from <= cursor && cursor <= to, "P2: {what}");
            if range.end == end {
                let rest = source[to..].trim();
                if rest.is_empty() {
                    seen.end += 1;
                } else {
                    seen.suffix += 1;
                }
            } else {
                assert_eq!(to, source.len(), "P2: {what}");
                let dropped = &source[end as usize..];
                assert!(
                    dropped.chars().all(|c| "}])^_{[ \t\r\n".contains(c)),
                    "P2: {what}"
                );
                // Each closer it drops, empty groups aside, is in the new text,
                // in order.
                let mut outside: String = dropped.split_whitespace().collect();
                for empty in ["^{}", "_{}", "{}", "[]"] {
                    outside = outside.replace(empty, "");
                }
                let mut new = candidate.edit.new_text.chars();
                assert!(
                    outside.chars().all(|c| new.any(|n| n == c)),
                    "P2 closers: {what}"
                );
                seen.fill += 1;
            }
            assert!(
                candidate.edit.new_text.starts_with(&source[from..cursor]),
                "P2: {what}"
            );
            // P1.
            let result = [&source[..from], &candidate.edit.new_text, &source[to..]].concat();
            let grammar = self.engine.grammar(mode);
            assert!(grammar.check(&result, UTF8).is_valid(), "P1 check: {what}");
            let result_key = key(&self.lexer, &result);
            assert!(self.keys.contains(&result_key), "P1 stored key: {what}");
            let named = self
                .model
                .text(candidate.data.as_deref().unwrap_or_default());
            assert_eq!(
                result_key,
                key(&self.lexer, named),
                "P1 named record: {what}"
            );
        }
    }

    /// Every boundary of `formula` with every tail, under both triggers.
    fn cuts(&self, random: &mut Random, formula: &Formula, seen: &mut Seen) {
        for at in boundaries(random, &formula.text, EVERY) {
            for source in typed(&formula.text, at) {
                for trigger in TRIGGERS {
                    self.check(&source, at, formula.mode, trigger, seen);
                }
            }
        }
    }
}

fn all_kinds(seen: &Seen) {
    eprintln!("memory candidates seen: {seen:?}");
    assert!(
        seen.end > 100 && seen.fill > 20 && seen.suffix > 20,
        "too few candidates to say anything: {seen:?}"
    );
}

/// A memory of the generated formulas, typed again for every `step`th of them.
fn generated_run(step: usize) {
    let mut random = Random::new(1);
    let formulas = generated(&mut random);
    let world = World::new(&formulas);
    assert!(world.memory.read(Memory::len) > 80);
    let mut seen = Seen::default();
    let first = random.below(step);
    for formula in formulas.iter().skip(first).step_by(step) {
        world.cuts(&mut random, formula, &mut seen);
    }
    all_kinds(&seen);
}

#[test]
fn generated_formulas_keep_p1_to_p3() {
    generated_run(4);
}

#[test]
#[ignore = "every generated formula; run in release"]
fn every_generated_formula_keeps_p1_to_p3() {
    generated_run(1);
}

/// A memory of the whole corpus, typed again for `rows` of it (all if `None`).
fn corpus_run(rows: Option<usize>) {
    let mut random = Random::new(2);
    let all = corpus();
    let world = World::new(&all);
    let held = world.memory.read(Memory::len);
    assert!(held > 150, "{held} records");
    eprintln!("{held} of {} corpus rows held", all.len());
    let chosen: Vec<&Formula> = match rows {
        Some(rows) => (0..rows).map(|_| random.pick(&all)).collect(),
        None => all.iter().collect(),
    };
    let mut seen = Seen::default();
    for formula in chosen {
        world.cuts(&mut random, formula, &mut seen);
    }
    all_kinds(&seen);
}

#[test]
fn corpus_formulas_keep_p1_to_p3() {
    corpus_run(Some(60));
}

#[test]
#[ignore = "every corpus row; run in release"]
fn every_corpus_formula_keeps_p1_to_p3() {
    corpus_run(None);
}

/// Every formula above is valid where it is typed again, so only this holds
/// the `check` of design 6.6: here the result has a record's key but is no
/// valid formula.
#[test]
fn p1_a_record_that_fails_check_is_not_offered() {
    let plain = || Engine::new(EngineConfig::default()).unwrap_or_else(|e| panic!("{e}"));
    let offered = |record: &str, typed: &str, engine: Engine| {
        let memory = SharedMemory::new(Memory::new(MemoryConfig::default()));
        let added = memory.write(|m| m.set_origin("1", [record]).added);
        assert_eq!(added, 1, "{record} was not kept");
        let engine = engine.with_provider(Box::new(memory.provider()));
        TRIGGERS.map(|trigger| {
            complete(&engine, typed, typed.len(), MathMode::Inline, trigger)
                .candidates
                .iter()
                .any(|c| c.source == CandidateSource::Memory)
        })
    };
    // The record itself is incomplete, has an error, or uses a macro that the
    // host does not have.
    for (record, typed) in [
        ("\\frac{a}{b} + \\frac{c}", "\\frac{a}{b} + "),
        ("x^2^3 + a + b + c", "x^2^3 + a + "),
        ("\\RR^n + a + b + c", "\\RR^n + a + "),
    ] {
        assert_eq!(offered(record, typed, plain()), [false; 2], "{record}");
    }
    // With the macro the last one is offered, so the silence means something.
    let found = offered("\\RR^n + a + b + c", "\\RR^n + a + ", engine());
    assert_eq!(found, [true; 2]);
}

/// The request of a case of `ranking.jsonl`.
fn ranking_request(case: &Value) -> CompletionRequest<'static> {
    let marked = case["input"].as_str().unwrap_or_else(|| panic!("no input"));
    let mut source = String::new();
    let mut marks = Vec::new();
    for c in marked.chars() {
        if c == '\u{2038}' {
            marks.push(u32::try_from(source.len()).unwrap_or(u32::MAX));
        } else {
            source.push(c);
        }
    }
    let selection = Span {
        start: marks[0],
        end: marks[marks.len() - 1],
    };
    let mode = if case["mode"] == "display" {
        MathMode::Display
    } else {
        MathMode::Inline
    };
    let trigger = if case["trigger"] == "invoked" {
        TriggerKind::Invoked
    } else {
        TriggerKind::Automatic
    };
    let macros: Vec<Macro> = case["macros"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|m| {
            Macro::new(
                m["name"].as_str().unwrap_or_default(),
                m["expansion"].as_str().unwrap_or_default(),
            )
        })
        .collect();
    CompletionRequest::new(source, 0)
        .with_selection(selection)
        .with_mode(mode)
        .with_trigger(trigger)
        .with_macros(macros)
}

#[test]
fn p4_an_empty_memory_changes_nothing() {
    let cases = fixture("complete/ranking.jsonl");
    assert!(cases.len() > 100, "{} cases", cases.len());
    let plain = Engine::new(EngineConfig::default()).unwrap_or_else(|e| panic!("{e}"));
    // Never filled, and emptied again.
    let fresh = SharedMemory::new(Memory::new(MemoryConfig::default()));
    let emptied = SharedMemory::new(Memory::new(MemoryConfig::default()));
    emptied.write(|m| {
        m.set_origin("1", ["\\alpha + \\beta + \\gamma", "E = mc^2"]);
        m.clear();
    });
    for memory in [fresh, emptied] {
        let with = Engine::new(EngineConfig::default())
            .unwrap_or_else(|e| panic!("{e}"))
            .with_provider(Box::new(memory.provider()));
        for case in &cases {
            let request = ranking_request(case);
            let expected = plain.complete(&request).unwrap_or_else(|e| panic!("{e}"));
            let found = with.complete(&request).unwrap_or_else(|e| panic!("{e}"));
            assert_eq!(found, expected, "{case}");
        }
    }
}

/// Whether any response while `formula` is typed shows `mark`, apart from the
/// typed text itself.
fn shows(engine: &Engine, formula: &str, mark: &str) -> bool {
    let mut shown = false;
    for at in (0..=formula.len()).filter(|&at| formula.is_char_boundary(at)) {
        // The mark must come from the memory, so what holds it is not typed.
        if formula[..at].contains(mark) {
            break;
        }
        for source in [
            formula[..at].to_owned(),
            format!("{}{}", &formula[..at], closers(&formula[..at])),
        ] {
            for trigger in TRIGGERS {
                let response = complete(engine, &source, at, MathMode::Inline, trigger);
                shown |= response
                    .candidates
                    .iter()
                    .chain(&response.close)
                    .any(|c| format!("{c:?}").contains(mark));
            }
        }
    }
    shown
}

#[test]
fn p5_a_removed_origin_leaves_no_trace() {
    const MARK: &str = "zqzq";
    let canary = "\\frac{\\partial L}{\\partial w} = \\beta_{zqzq} + \\gamma";
    let others = [
        "\\frac{\\partial L}{\\partial b} = \\sum_{j} y_j",
        "\\frac{\\partial L}{\\partial w_i} = x_{i}",
    ];
    for clear in [false, true] {
        let memory = SharedMemory::new(Memory::new(MemoryConfig::default()));
        memory.write(|m| {
            m.set_origin("kept", others);
            m.set_origin("gone", [canary, others[0]]);
        });
        let engine = engine().with_provider(Box::new(memory.provider()));
        assert!(shows(&engine, canary, MARK), "the canary was never offered");
        let removed = memory.write(|m| {
            if clear {
                m.clear();
                None
            } else {
                Some(m.remove_origin("gone"))
            }
        });
        if let Some(report) = removed {
            // The shared formula stays, so only the canary is counted.
            assert_eq!(report.removed, 1);
            assert_eq!(memory.read(Memory::len), 2);
        } else {
            assert!(memory.read(Memory::is_empty));
        }
        assert!(!shows(&engine, canary, MARK), "clear: {clear}");
        assert_eq!(memory.write(|m| m.remove_origin("gone")).removed, 0);
    }
    // An origin set again without the formula has removed it too.
    let memory = SharedMemory::new(Memory::new(MemoryConfig::default()));
    memory.write(|m| m.set_origin("gone", [canary, others[0]]));
    let engine = engine().with_provider(Box::new(memory.provider()));
    assert!(shows(&engine, canary, MARK), "the canary was never offered");
    memory.write(|m| m.set_origin("gone", [others[0]]));
    assert_eq!(memory.read(Memory::len), 1);
    assert!(!shows(&engine, canary, MARK), "replaced");
}

/// Twelve formulas that differ in origins (1 to 4) or accepts (0 to 2), given
/// in an order that `random` picks.
fn classed(random: &mut Random, formulas: &[&Formula]) -> (SharedMemory, Model) {
    let memory = SharedMemory::new(Memory::new(MemoryConfig::default()));
    let mut model = Model::default();
    let mut origins: Vec<usize> = (0..4).collect();
    random.shuffle(&mut origins);
    for origin in origins {
        // Formula `i` is held by the origins up to `i / 3`.
        let mut held: Vec<&str> = formulas
            .iter()
            .enumerate()
            .filter(|(i, _)| i / 3 >= origin)
            .map(|(_, f)| f.text.as_str())
            .collect();
        random.shuffle(&mut held);
        model.set_origin(&memory, &format!("o{origin}"), &held);
    }
    // The memory's epoch, from any proposal. Not from a response: the engine
    // refuses some records, and they may be the only ones proposed.
    let request = CompletionRequest::new("", 0)
        .with_mode(MathMode::Display)
        .with_trigger(TriggerKind::Invoked);
    let engine = engine();
    let context = engine
        .context(&request)
        .unwrap_or_else(|e| panic!("{e}"))
        .unwrap_or_else(|| panic!("no context"));
    let mut proposals = Vec::new();
    memory.read(|m| m.proposals(&context.view(), &mut proposals));
    let data = proposals
        .into_iter()
        .find_map(|p| p.data)
        .unwrap_or_else(|| panic!("no proposal to take the epoch from"));
    let epoch = data.split_once('.').map_or("", |(epoch, _)| epoch);
    let mut accepts: Vec<usize> = (0..formulas.len())
        .flat_map(|i| std::iter::repeat_n(i, i % 3))
        .collect();
    random.shuffle(&mut accepts);
    for i in accepts {
        let serial = model.texts.iter().position(|t| *t == formulas[i].text);
        let serial = serial.unwrap_or_else(|| panic!("formula {i} was not kept"));
        let id = FormulaId::from_data(&format!("{epoch}.{serial}"));
        let id = id.unwrap_or_else(|| panic!("no id"));
        assert!(memory.write(|m| m.accepted(id)));
    }
    (memory, model)
}

#[test]
fn p6_the_order_of_insertion_changes_nothing() {
    let mut random = Random::new(6);
    let all: Vec<Formula> = generated(&mut random)
        .into_iter()
        .filter(|f| f.mode == MathMode::Inline && f.text.len() < 100)
        .collect();
    let mut compared = 0;
    for _ in 0..5 {
        // Neighbours, so that the set shares prefixes and keys.
        let start = random.below(all.len() - 20);
        let mut chosen: Vec<&Formula> = Vec::new();
        for formula in &all[start..] {
            let kept = Memory::new(MemoryConfig::default())
                .set_origin("probe", [formula.text.as_str()])
                .added;
            if chosen.len() < 12 && kept == 1 && chosen.iter().all(|f| f.text != formula.text) {
                chosen.push(formula);
            }
        }
        if chosen.len() < 12 {
            continue;
        }
        random.shuffle(&mut chosen);
        let (first, first_model) = classed(&mut random, &chosen);
        let (second, second_model) = classed(&mut random, &chosen);
        let a = engine().with_provider(Box::new(first.provider()));
        let b = engine().with_provider(Box::new(second.provider()));
        for formula in &chosen {
            for at in boundaries(&mut random, &formula.text, 24) {
                for source in typed(&formula.text, at) {
                    for trigger in TRIGGERS {
                        let left = complete(&a, &source, at, formula.mode, trigger);
                        let right = complete(&b, &source, at, formula.mode, trigger);
                        let left = first_model.named(left);
                        compared += left
                            .candidates
                            .iter()
                            .filter(|c| c.source == CandidateSource::Memory)
                            .count();
                        assert_eq!(left, second_model.named(right), "{source:?} at {at}");
                    }
                }
            }
        }
    }
    assert!(compared > 200, "only {compared} memory candidates");
}

/// So that a run without `serde` shows what it left out.
#[cfg(not(feature = "serde"))]
#[test]
#[ignore = "needs the serde feature"]
fn p7_a_restored_memory_answers_the_same() {}

#[cfg(feature = "serde")]
#[test]
fn p7_a_restored_memory_answers_the_same() {
    let mut random = Random::new(7);
    let formulas = generated(&mut random);
    let world = World::new(&formulas);
    // Some accepts, taken from what is offered.
    for formula in formulas.iter().step_by(5) {
        let at = formula.text.len() / 2;
        let at = (0..=at)
            .rev()
            .find(|&i| formula.text.is_char_boundary(i))
            .unwrap_or(0);
        let response = complete(
            &world.engine,
            &formula.text[..at],
            at,
            formula.mode,
            TriggerKind::Invoked,
        );
        let id = response
            .candidates
            .iter()
            .filter_map(|c| c.data.as_deref())
            .find_map(FormulaId::from_data);
        if let Some(id) = id {
            assert!(world.memory.write(|m| m.accepted(id)));
        }
    }
    let saved = world.memory.read(Memory::snapshot);
    let bytes = serde_json::to_string(&saved).unwrap_or_else(|e| panic!("{e}"));
    let loaded = serde_json::from_str(&bytes).unwrap_or_else(|e| panic!("{e}"));
    let (restored, report) =
        Memory::restore(loaded, MemoryConfig::default()).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(report.added, world.model.texts.len());
    let again = serde_json::to_string(&restored.snapshot()).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(again, bytes);

    // A restored memory numbers its records in the order of their texts.
    let mut sorted = Model {
        texts: world.model.texts.clone(),
    };
    sorted.texts.sort_unstable();
    let restored = SharedMemory::new(restored);
    let other = engine().with_provider(Box::new(restored.provider()));
    let mut compared = 0;
    for formula in formulas.iter().step_by(4) {
        for at in boundaries(&mut random, &formula.text, 16) {
            for source in typed(&formula.text, at) {
                for trigger in TRIGGERS {
                    let left = complete(&world.engine, &source, at, formula.mode, trigger);
                    let right = complete(&other, &source, at, formula.mode, trigger);
                    let left = world.model.named(left);
                    compared += left
                        .candidates
                        .iter()
                        .filter(|c| c.source == CandidateSource::Memory)
                        .count();
                    assert_eq!(left, sorted.named(right), "{source:?} at {at}");
                }
            }
        }
    }
    assert!(compared > 500, "only {compared} memory candidates");
}
