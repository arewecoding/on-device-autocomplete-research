//! The time of one `complete` call with a memory (design 6.8 and 12.7).
//!
//! ```sh
//! cargo bench -p katex-complete-memory --bench recall
//! ```
//!
//! Criterion reports each case by name, with means. The budget is on the 99th
//! percentile, so with `KATEX_P99=2000` the bench instead makes that many
//! calls of each case and prints p50, p99 and the slowest. `KATEX_CASE` then
//! keeps only the cases whose names contain it.
//!
//! The budget is 1 ms at 200 characters and 5 ms at 4,000.
//!
//! All records share what is typed in the `hit` cases, so the range scan reads
//! its most. A source of 4,000 characters can only match a record, which has
//! 2,000 bytes at most, through white space that keys leave out; `miss` is a
//! long formula that no record starts like. The `long` cases share a head
//! as long as the source. The `fill` cases have closers after the cursor, so
//! the closers of each record that could be tried are read: few of them are
//! after the typed head in `long_fill`, and nearly all in `short_fill` and
//! `no_fill` (`no_fill` asks for a closer that none has).
//!
//! # Measured
//!
//! p99 in ms, 2,000 calls, `Automatic` / `Invoked`, on one Windows 11 laptop
//! with rustc 1.101, 2026-12-30. The laptop was not idle, and runs differ by up
//! to twice and now and then more.
//!
//! | Case | p99 | Budget |
//! | ---- | --- | ------ |
//! | 100 to 50,000 records, `hit/short` | 0.2-1.1 / 0.5-1.7 | 1 |
//! | 100 to 50,000 records, `hit/200` | 0.2-1.0 / 0.6-1.4 | 1 |
//! | 100 to 50,000 records, `miss/200` | 0.2-0.4 / 0.2-0.4 | 1 |
//! | 100 to 50,000 records, `hit/4000` | 0.3-1.0 / 0.3-1.1 | 5 |
//! | 100 to 50,000 records, `miss/4000` | 4.8-9.1 / 4.7-5.7 | 5 |
//! | no memory, `miss/4000` | 2.5 / 2.4 | 5 |
//! | 100 to 50,000 records, `fill/short` | 0.2-2.8 / 0.5-2.6 | 1 |
//! | 5,000 and 50,000 records, `long/200` | 1.1-4.1 / 1.8-2.1 | 1 |
//! | 5,000 records, `long/1856` | 5.3-6.2 / 10.5-20.4 | 5 |
//! | 5,000 records, `long_fill/200` | 1.2-1.4 / 2.3-2.6 | 1 |
//! | 5,000 records, `long_fill/1856` | 7.8-8.1 / 12.8-13.8 | 5 |
//! | 5,000 records of 200 bytes, `short_fill` | 1.2 / 2.4-3.0 | 1 |
//! | 5,000 records of 1,856 bytes, `short_fill` | 5.5-5.9 / 12.2-12.5 | 1 |
//! | 5,000 records of 200 bytes, `no_fill` | 0.9-1.1 / 0.9-1.0 | 1 |
//! | 5,000 records of 1,856 bytes, `no_fill` | 5.1-5.4 / 5.1-5.7 | 1 |
//!
//! So the budget is missed when thousands of records share a typed start: most
//! for `Invoked` with a long one or with long records, and also at 4,000
//! characters that match nothing. Why `MAX_SCAN` stays at 4,096 is in section
//! 18 of the design.

// `criterion_group!` makes a public function without documentation.
#![allow(missing_docs)]

use std::hint::black_box;
use std::time::{Duration, Instant};

use criterion::{Criterion, criterion_group};
use katex_complete::{CompletionRequest, Engine, EngineConfig, TriggerKind};
use katex_complete_memory::{Memory, MemoryConfig, SharedMemory};

const SIZES: [usize; 4] = [100, 1_000, 10_000, 50_000];
const LENGTHS: [usize; 2] = [200, 4_000];
const TRIGGERS: [(&str, TriggerKind); 2] = [
    ("auto", TriggerKind::Automatic),
    ("invoked", TriggerKind::Invoked),
];

/// A record of about 100 bytes; they all start with `\frac{\partial L`.
fn short_record(i: usize) -> String {
    format!(
        "\\frac{{\\partial L_{{{i}}}}}{{\\partial w}} = \
         \\sum_{{j=1}}^{{n}} (y_j - \\hat{{y}}_j) x_{{ij}} + \\lambda w_{{{i}}}"
    )
}

/// A head of about `length` bytes that records share.
fn head(length: usize) -> String {
    let mut head = "\\frac{a}{b}".to_owned();
    while head.len() < length {
        head.push_str(" + x_{1}");
    }
    head
}

/// `records` formulas, 50 to an origin, and an engine that has them.
fn engine(records: usize, record: impl Fn(usize) -> String) -> Engine {
    let mut memory = Memory::new(MemoryConfig::default());
    let formulas: Vec<String> = (0..records).map(record).collect();
    for (origin, chunk) in formulas.chunks(50).enumerate() {
        memory.set_origin(&origin.to_string(), chunk.iter().map(String::as_str));
    }
    assert_eq!(memory.len(), records);
    Engine::new(EngineConfig::default())
        .unwrap_or_else(|e| panic!("{e}"))
        .with_provider(Box::new(SharedMemory::new(memory).provider()))
}

/// The sources typed against [`short_record`], by name.
fn sources() -> Vec<(String, String)> {
    let mut sources = vec![("hit/short".to_owned(), "\\frac{\\partial L".to_owned())];
    for length in LENGTHS {
        let spaces = " ".repeat(length - "\\frac{\\partial L".len());
        let hit = format!("\\frac{{{spaces}\\partial L");
        sources.push((format!("hit/{length}"), hit));
        let before = "a + ".repeat((length - "\\frac{\\partial L".len()) / 4);
        sources.push((
            format!("miss/{length}"),
            format!("{before}\\frac{{\\partial L"),
        ));
    }
    sources
}

struct Case {
    name: String,
    engine: std::rc::Rc<Engine>,
    source: String,
    /// The bytes of `source` before the cursor.
    cursor: usize,
    trigger: TriggerKind,
}

impl Case {
    fn request(&self) -> CompletionRequest<'_> {
        CompletionRequest::new(self.source.as_str(), self.cursor).with_trigger(self.trigger)
    }
}

/// Adds `name` with each trigger; the cursor is before `tail`.
fn add(list: &mut Vec<Case>, name: &str, engine: &std::rc::Rc<Engine>, head: &str, tail: &str) {
    for (trigger_name, trigger) in TRIGGERS {
        list.push(Case {
            name: format!("{name}/{trigger_name}"),
            engine: engine.clone(),
            source: format!("{head}{tail}"),
            cursor: head.len(),
            trigger,
        });
    }
}

fn cases(only: &str) -> Vec<Case> {
    let mut list = Vec::new();
    let plain =
        std::rc::Rc::new(Engine::new(EngineConfig::default()).unwrap_or_else(|e| panic!("{e}")));
    for (name, source) in sources() {
        add(&mut list, &format!("no_memory/{name}"), &plain, &source, "");
    }
    for size in SIZES {
        let shared = std::rc::Rc::new(engine(size, short_record));
        for (name, source) in sources() {
            add(&mut list, &format!("{size}/{name}"), &shared, &source, "");
        }
        add(
            &mut list,
            &format!("{size}/fill/short"),
            &shared,
            "\\frac{\\partial L",
            "}",
        );
    }
    // Records of up to 2,000 bytes, so fewer of them at the longest.
    for (length, size) in [(200, 5_000), (200, 50_000), (1_856, 5_000)] {
        let shared_head = head(length - 8);
        let shared = std::rc::Rc::new(engine(size, |i| format!("{shared_head} + y_{{{i}}}")));
        let name = format!("{size}/long/{length}");
        add(&mut list, &name, &shared, &shared_head, "");
    }
    // The closer that fill must find is the last token of every record.
    // A long typed head, then a short one: the walk for it is the whole record.
    for length in [200, 1_856] {
        let open = format!("({}", head(length - 9));
        let shared = std::rc::Rc::new(engine(5_000, |i| format!("{open} + y_{{{i}}})")));
        let name = format!("5000/long_fill/{length}");
        add(&mut list, &name, &shared, &open, ")");
        // Records that have it, and records that do not, for `))`.
        let name = format!("5000/short_fill/{length}");
        add(&mut list, &name, &shared, "(\\frac{a}{b}", ")");
        let name = format!("5000/no_fill/{length}");
        add(&mut list, &name, &shared, "(\\frac{a}{b}", "))");
    }
    list.retain(|case| case.name.contains(only));
    list
}

fn recall(criterion: &mut Criterion) {
    let mut group = criterion.benchmark_group("recall");
    group.sample_size(20);
    group.measurement_time(Duration::from_secs(1));
    group.warm_up_time(Duration::from_millis(300));
    for case in cases("") {
        let request = case.request();
        group.bench_function(case.name.as_str(), |bencher| {
            bencher.iter(|| case.engine.complete(black_box(&request)));
        });
    }
    group.finish();
}

/// Prints the percentiles of `runs` calls of each case.
fn percentiles(runs: usize) {
    let only = std::env::var("KATEX_CASE").unwrap_or_default();
    for case in cases(&only) {
        let request = case.request();
        let mut times = Vec::with_capacity(runs);
        let mut found = 0;
        // A few calls first, to warm up.
        for run in 0..runs + 20 {
            let start = Instant::now();
            let response = case.engine.complete(black_box(&request));
            let time = start.elapsed();
            found = black_box(response).map_or(0, |r| r.candidates.len());
            if run >= 20 {
                times.push(time);
            }
        }
        times.sort_unstable();
        let ms = |at: usize| times[at.min(times.len() - 1)].as_secs_f64() * 1e3;
        println!(
            "{:<34} p50 {:>7.3}  p99 {:>7.3}  max {:>7.3} ms  {:>5} bytes  {found} candidates",
            case.name,
            ms(runs / 2),
            ms(runs * 99 / 100),
            ms(runs),
            case.source.len(),
        );
    }
}

criterion_group!(benches, recall);

fn main() {
    let runs = std::env::var("KATEX_P99").ok();
    if let Some(runs) = runs.and_then(|runs| runs.parse().ok()).filter(|&n| n > 0) {
        percentiles(runs);
    } else {
        benches();
        Criterion::default().configure_from_args().final_summary();
    }
}
