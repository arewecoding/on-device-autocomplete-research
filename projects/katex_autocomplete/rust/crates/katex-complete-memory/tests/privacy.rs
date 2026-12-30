//! No formula text and no origin key in the `Debug` or `Display` output of a
//! public type of the crate (memory design 8 and 12.5). Every formula and
//! origin here holds a canary. The engine's candidate types hold formula text
//! by design and are left out.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc;
use std::thread;

use katex_complete::{CompletionRequest, Engine, EngineConfig, TriggerKind};
use katex_complete_memory::{FormulaId, Ingest, Memory, MemoryConfig, SharedMemory};

const CANARY: &str = "zqcanary";
const KEPT: &str = "a + b = \\text{zqcanary}";
const ORIGIN: &str = "zqcanary-origin";

/// Fails if `output` holds the canary, whole, in part or as a token key.
fn clean(output: &str) {
    let lower = output.to_lowercase();
    assert!(!lower.contains("canar"), "canary in output");
    assert!(!lower.contains("zq"), "part of the canary in output");
    assert!(!lower.contains("u{1f}"), "a token key in output");
}

fn small() -> MemoryConfig {
    let mut config = MemoryConfig::default();
    config.max_formulas = 2;
    config
}

/// Every refusal of ingest, and a full memory.
fn refused(memory: &mut Memory) -> Vec<Ingest> {
    let long = format!("\\text{{{CANARY}}}{}", "+x".repeat(1_100));
    let formulas = [
        KEPT,
        long.as_str(),
        "\\zqcanary",
        "\\text{zqcanary} + 1 % zqcanary",
        "\\def\\zqcanary{1} \\zqcanary + x",
        "\\text{zqcanary}\u{1f}+ a + b",
        "c + d = \\text{zqcanary}",
        "e + f = \\text{zqcanary}",
    ];
    let first = memory.set_origin(ORIGIN, formulas);
    assert!(first.added > 0 && first.too_long > 0 && first.too_short > 0);
    assert!(first.comment > 0 && first.definition > 0 && first.over_capacity > 0);
    let long_origin = CANARY.repeat(40);
    let second = memory.set_origin(&long_origin, [KEPT]);
    assert_eq!(second.too_long, 1);
    vec![first, second]
}

#[test]
fn ingest_and_the_memory_show_counts_only() {
    let mut memory = Memory::new(small());
    for report in refused(&mut memory) {
        clean(&format!("{report:?} {report:#?}"));
    }
    clean(&format!("{memory:?} {memory:#?}"));
    clean(&format!("{:?}", small()));
    for report in [
        memory.retain_origins(|_| true),
        memory.remove_origin(ORIGIN),
    ] {
        clean(&format!("{report:?}"));
    }
    clean(&format!("{memory:?}"));
    clean(&format!("{:?}", FormulaId::from_data(KEPT)));
    clean(&format!("{:?}", FormulaId::from_data(ORIGIN)));
}

#[test]
fn the_shared_memory_the_provider_and_the_proposals() {
    let mut memory = Memory::new(small());
    refused(&mut memory);
    let shared = SharedMemory::new(memory);
    let provider = shared.provider();
    let engine = Engine::new(EngineConfig::default())
        .unwrap_or_else(|e| panic!("{e}"))
        .with_provider(Box::new(shared.provider()));
    let request = CompletionRequest::new("a + b = ", 8).with_trigger(TriggerKind::Invoked);
    let response = engine.complete(&request).unwrap_or_else(|e| panic!("{e}"));
    let candidate = response
        .candidates
        .iter()
        .find(|c| c.label.contains(CANARY))
        .unwrap_or_else(|| panic!("the canary formula was not proposed"));
    let id = candidate.data.as_deref().and_then(FormulaId::from_data);
    let id = id.unwrap_or_else(|| panic!("no id"));
    assert!(shared.write(|m| m.accepted(id)));
    clean(&format!("{id:?} {engine:?}"));
    clean(&format!("{shared:?} {provider:?}"));
    clean(&format!("{shared:#?} {provider:#?}"));

    // While a write holds the lock, and a keystroke gets nothing.
    let (locked, is_locked) = mpsc::channel();
    let (release, released) = mpsc::channel::<()>();
    thread::scope(|scope| {
        let held = &shared;
        scope.spawn(move || {
            held.write(|_| {
                let _ = locked.send(());
                let _ = released.recv();
            });
        });
        assert!(is_locked.recv().is_ok());
        clean(&format!("{shared:?} {provider:?}"));
        let during = engine.complete(&request).unwrap_or_else(|e| panic!("{e}"));
        assert!(!during.candidates.iter().any(|c| c.label.contains(CANARY)));
        assert!(release.send(()).is_ok());
    });

    // After a write that panicked.
    let failed = catch_unwind(AssertUnwindSafe(|| {
        shared.write(|_| panic!("a write that fails, on purpose"));
    }));
    assert!(failed.is_err());
    clean(&format!("{shared:?} {provider:?}"));
    assert!(shared.read(Memory::is_empty));
}

/// So that a run without `serde` shows what it left out.
#[cfg(not(feature = "serde"))]
#[test]
#[ignore = "needs the serde feature"]
fn snapshots_and_restore_errors_hold_no_text() {}

#[cfg(feature = "serde")]
#[test]
fn snapshots_and_restore_errors_hold_no_text() {
    use katex_complete_memory::{Snapshot, SnapshotHeader};
    use serde_json::json;

    let mut memory = Memory::new(small());
    refused(&mut memory);
    let snapshot = memory.snapshot();
    clean(&format!("{snapshot:?} {snapshot:#?}"));

    let record = |tex: &str, origins: Vec<String>| json!({"tex": tex, "origins": origins, "accepted": 1, "tick": 1});
    let origin = || vec![ORIGIN.to_owned()];
    let records = json!([
        record(KEPT, origin()),
        record(&format!("{CANARY}{}", "+x".repeat(1_100)), origin()),
        record("\\zqcanary", origin()),
        record("\\text{zqcanary} % zqcanary", origin()),
        record("\\gdef\\zqcanary{1} + x + y", origin()),
        record("c + d = \\text{zqcanary}", origin()),
        record("e + f = \\text{zqcanary}", origin()),
        record("g + h = \\text{zqcanary}", vec![]),
        record("i + j = \\text{zqcanary}", vec![CANARY.repeat(40)]),
    ]);
    let mut kinds = 0;
    for (format, version) in [
        (CANARY, 1),
        ("katex-complete-memory", 0),
        ("katex-complete-memory", 2),
        (CANARY, 2),
        ("katex-complete-memory", 1),
    ] {
        let file = json!({
            "format": format,
            "version": version,
            "clock": 9,
            "records": records,
        });
        let header: SnapshotHeader =
            serde_json::from_value(file.clone()).unwrap_or_else(|e| panic!("{e}"));
        clean(&format!("{header:?} {header:#?}"));
        let checked = header.check();
        let parsed: Snapshot = serde_json::from_value(file).unwrap_or_else(|e| panic!("{e}"));
        clean(&format!("{parsed:?}"));
        match Memory::restore(parsed, small()) {
            Ok((restored, report)) => {
                assert!(checked.is_ok());
                assert!(report.added > 0 && report.over_capacity > 0);
                assert!(report.too_long > 0 && report.too_short > 0);
                assert!(report.comment > 0 && report.definition > 0 && report.removed > 0);
                clean(&format!("{restored:?} {report:?}"));
            }
            Err(error) => {
                assert_eq!(checked, Err(error));
                clean(&format!("{error} {error:?}"));
                let boxed: Box<dyn std::error::Error> = Box::new(error);
                assert!(boxed.source().is_none());
                kinds += 1;
            }
        }
    }
    assert_eq!(kinds, 4);
}
