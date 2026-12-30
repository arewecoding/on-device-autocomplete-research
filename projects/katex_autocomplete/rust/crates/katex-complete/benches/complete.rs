//! The time of one `complete` call (`docs/rust-engine-design.md`, section 12).
//!
//! ```sh
//! cargo bench -p katex-complete --bench complete
//! ```
//!
//! Criterion reports each case by name. With `KATEX_BEST_OF=15` the bench
//! instead prints the best of that many calls of each case, as the budget
//! table of section 12 is measured. `KATEX_CASE` then keeps only the cases
//! whose names contain it, or one of its comma-separated parts.
//! `KATEX_ROUNDS` goes over those cases that many times, so that cases are
//! measured in turns: a machine whose clock changes speed then shows it in
//! all of them alike.
//!
//! The budget is 1 ms at 200 characters and 5 ms at 4,000.

// `criterion_group!` makes a public function without documentation.
#![allow(missing_docs)]

use std::hint::black_box;
use std::time::{Duration, Instant};

use criterion::{Criterion, criterion_group};
use katex_complete::{
    CandidateProvider, CandidateSource, CompletionContext, CompletionRequest, Engine, EngineConfig,
    MathMode, Proposal, Span,
};

/// Marks the cursor, or the two ends of a selection.
const CURSOR: char = '\u{2038}';

/// The text that most cases repeat.
const UNIT: &str = "\\frac{a+b}{\\sqrt{x_1}} + ";

/// The source lengths of the budget.
const SIZES: [usize; 2] = [200, 4000];

/// What the provider of the proposal cases proposes: distinct texts for the
/// word at the cursor.
const PROPOSED: [&str; 20] = [
    "\\alpha",
    "\\beta",
    "\\gamma",
    "\\delta",
    "\\epsilon",
    "\\zeta",
    "\\eta",
    "\\theta",
    "\\iota",
    "\\kappa",
    "\\lambda",
    "\\mu",
    "\\nu",
    "\\xi",
    "\\pi",
    "\\rho",
    "\\sigma",
    "\\tau",
    "\\frac{}{}",
    "\\sqrt{}",
];

struct Twenty;

impl CandidateProvider for Twenty {
    fn propose(&self, context: &CompletionContext<'_>, out: &mut Vec<Proposal>) {
        for text in PROPOSED {
            let proposal = Proposal::new(context.replace, text, CandidateSource::Other);
            out.push(proposal.with_confidence(0.5));
        }
    }
}

struct Case {
    name: String,
    source: String,
    selection: Span,
    mode: MathMode,
    limit: usize,
    provider: bool,
}

impl Case {
    /// `@` or [`CURSOR`] marks the cursor, or the two ends of a selection.
    fn new(name: &str, size: usize, marked: &str) -> Self {
        let marked = marked.replace('@', "\u{2038}");
        let start = marked.find(CURSOR).unwrap_or_else(|| panic!("{name}"));
        let last = marked.rfind(CURSOR).unwrap_or(start);
        let end = if last == start {
            start
        } else {
            last - CURSOR.len_utf8()
        };
        let offset = |n| u32::try_from(n).unwrap_or_else(|e| panic!("{e}"));
        Self {
            name: format!("{name}/{size}"),
            source: marked.replace(CURSOR, ""),
            selection: Span {
                start: offset(start),
                end: offset(end),
            },
            mode: MathMode::Inline,
            limit: 5,
            provider: false,
        }
    }

    fn display(mut self) -> Self {
        self.mode = MathMode::Display;
        self
    }

    fn limit(mut self, limit: usize) -> Self {
        self.limit = limit;
        self
    }

    fn provided(mut self) -> Self {
        self.provider = true;
        self
    }

    fn engine(&self) -> Engine {
        let engine = Engine::new(EngineConfig::default()).unwrap_or_else(|e| panic!("{e}"));
        if self.provider {
            engine.with_provider(Box::new(Twenty))
        } else {
            engine
        }
    }

    fn request(&self) -> CompletionRequest<'_> {
        CompletionRequest::new(self.source.as_str(), 0)
            .with_selection(self.selection)
            .with_mode(self.mode)
            .with_max_candidates(self.limit)
    }
}

/// `unit` repeated to about `size` bytes.
fn filled(unit: &str, size: usize) -> String {
    unit.repeat(((size + unit.len() / 2) / unit.len()).max(1))
}

/// Every input that section 12 lists, at both sizes.
fn cases() -> Vec<Case> {
    let mut list = Vec::new();
    for size in SIZES {
        add_words(&mut list, size);
        add_contexts(&mut list, size);
        add_slow(&mut list, size);
    }
    // 1,024 bytes selected in 2,000 braces.
    let open = "{".repeat(2000);
    let selected = "x".repeat(1024);
    let closed = "}".repeat(2000);
    let marked = |tail: &str| format!("{open}@{selected}@{tail}");
    list.push(Case::new("selection_closed", 4000, &marked(&closed)));
    list.push(Case::new("selection_open", 4000, &marked("")));
    list
}

/// A word at the end, in the middle and at the start of plain text.
fn add_words(list: &mut Vec<Case>, size: usize) {
    let text = filled(UNIT, size);
    let half = filled(UNIT, size / 2);
    let words = filled("word ", size);
    let mut add = |name: &str, marked: String| list.push(Case::new(name, size, &marked));
    add("lone_end", format!("{text}\\@"));
    add("lone_middle", format!("{half}\\@ {half}"));
    add("lone_start", format!("\\@ {text}"));
    add("al_end", format!("{text}\\al@"));
    add("al_start", format!("\\al@ {text}"));
    add("begin_end", format!("{text}\\begin{{@"));
    add("begin_start", format!("\\begin{{@ {text}"));
    add("text_s_end", format!("\\text{{{words}\\s@}}"));
    add("text_s_start", format!("\\text{{\\s@ {words}}}"));
    add("beg_start", format!("\\beg@ {text}"));
    add("beg_middle", format!("{half}\\beg@ {half}"));
    add("left_start", format!("\\left @ {text}"));
    add("left_middle", format!("{half}\\left @ {half}"));
}

/// Words with something after them that their candidates must get past.
fn add_contexts(list: &mut Vec<Case>, size: usize) {
    let text = filled(UNIT, size);
    let half = filled(UNIT, size / 2);
    let rows = filled("x \\\\ ", size);
    let mut add = |name: &str, marked: String| list.push(Case::new(name, size, &marked));
    add(
        "left_pair",
        format!("\\left( \\left@ {text}\\right) \\right)"),
    );
    add(
        "left_pair_comment",
        format!("\\left( \\left@ {half}% c\n{half}\\right) \\right)"),
    );
    add("pma_amp", format!("\\pma@ {text}&"));
    add("beg_stray_brace", format!("\\beg@ {text}}}"));
    add(
        "beg_real_end",
        format!("\\begin{{aligned}} \\beg@ {text}\\end{{aligned}}"),
    );
    add("beg_stray_amp", format!("\\beg@ {text}&"));
    add("al_mid_word", format!("\\al@pha + {text}"));
    add("fr_rows", format!("\\fr@ac{{a}}{{b}} {rows}"));
}

/// The cases that have been over budget, and the providers'.
fn add_slow(list: &mut Vec<Case>, size: usize) {
    let text = filled(UNIT, size);
    let words = filled("word ", size);
    let case = |name: &str, marked: String| Case::new(name, size, &marked);
    let cd = format!("\\begin{{CD}}\\begin{{@ {text}\\over y \\end{{CD}}");
    list.push(case("cd_begin_over", cd).display());
    list.push(case(
        "left_begin",
        format!("\\left(\\begin{{@ {text}& y\\right)"),
    ));
    list.push(case(
        "left_left_d",
        format!("\\left( \\left\\d@ {text}\\right) \\right)"),
    ));
    let depth = (size + 13) / 26;
    let nested = format!(
        "{}\\left @{}",
        "\\begin{matrix}".repeat(depth),
        "\\end{matrix}".repeat(depth)
    );
    list.push(case("nested_matrices", nested));
    let over = format!("\\begin{{@ {text}\\over y");
    list.push(case("begin_over_50", over).limit(50));
    list.push(case(
        "text_limits",
        format!("\\text{{{words}\\@ \\limits}}"),
    ));
    let matrix = format!("\\begin{{matrix}}\\m@ {{x}} & {text}\\end{{matrix}}");
    list.push(case("matrix_row_50", matrix).limit(50));
    list.push(case("providers_end", format!("{text}\\al@")).provided());
    list.push(case("providers_start", format!("\\al@ {text}")).provided());
}

fn complete(criterion: &mut Criterion) {
    let mut group = criterion.benchmark_group("complete");
    group.sample_size(20);
    group.measurement_time(Duration::from_secs(1));
    group.warm_up_time(Duration::from_millis(300));
    for case in cases() {
        let engine = case.engine();
        let request = case.request();
        group.bench_function(case.name.as_str(), |bencher| {
            bencher.iter(|| engine.complete(black_box(&request)));
        });
    }
    group.finish();
}

/// Prints the best of `runs` calls of each case.
fn best_of(runs: usize) {
    let only = std::env::var("KATEX_CASE").unwrap_or_default();
    let rounds = std::env::var("KATEX_ROUNDS")
        .ok()
        .and_then(|rounds| rounds.parse().ok())
        .unwrap_or(1);
    let cases: Vec<Case> = cases()
        .into_iter()
        .filter(|case| only.split(',').any(|part| case.name.contains(part)))
        .collect();
    for case in std::iter::repeat_n(&cases, rounds).flatten() {
        let engine = case.engine();
        let request = case.request();
        let mut best = Duration::MAX;
        let mut found = 0;
        for _ in 0..runs {
            let start = Instant::now();
            let response = engine.complete(black_box(&request));
            best = best.min(start.elapsed());
            found = black_box(response).map_or(0, |r| r.candidates.len());
        }
        println!(
            "{:<28} {:>8.3} ms  {:>5} bytes  {found:>2} candidates",
            case.name,
            best.as_secs_f64() * 1e3,
            case.source.len(),
        );
    }
}

criterion_group!(benches, complete);

fn main() {
    let runs = std::env::var("KATEX_BEST_OF").ok();
    if let Some(runs) = runs.and_then(|runs| runs.parse().ok()) {
        best_of(runs);
    } else {
        benches();
        Criterion::default().configure_from_args().final_summary();
    }
}
