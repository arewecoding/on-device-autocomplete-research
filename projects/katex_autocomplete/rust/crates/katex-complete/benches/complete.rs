//! The time of one completion (design section 12).
//!
//! A placeholder until the engine completes: it times the call as it is.

// `criterion_group!` makes a public function without documentation.
#![allow(missing_docs)]

use std::hint::black_box;

use criterion::{Criterion, criterion_group, criterion_main};
use katex_complete::{CompletionRequest, Engine, EngineConfig};

fn complete(c: &mut Criterion) {
    let engine = Engine::new(EngineConfig::default()).unwrap_or_else(|e| panic!("{e}"));
    let source = "\\frac{a+b}{\\sqrt{x_1}} + \\al";
    let request = CompletionRequest::new(source, source.len());
    c.bench_function("complete/short", |b| {
        b.iter(|| engine.complete(black_box(&request)));
    });
}

criterion_group!(benches, complete);
criterion_main!(benches);
