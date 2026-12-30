//! The saved form of a memory (design 5 and 7). Needs the `serde` feature.

use std::fmt::Write as _;

use katex_complete_memory::{
    FormulaId, Ingest, Memory, MemoryConfig, RestoreError, Snapshot, SnapshotHeader,
};
use serde_json::{Value, json};

const FORMAT: &str = "katex-complete-memory";
const GOLDEN: &str = include_str!("golden/snapshot-v1.json");

fn memory() -> Memory {
    Memory::new(MemoryConfig::default())
}

/// The memory of the golden file, filled out of the order it is written in.
fn golden_memory() -> Memory {
    let mut memory = memory();
    memory.set_origin("file-2/block-1", ["E = mc^2"]);
    memory.set_origin("file-1/block-3", ["a^2 + b^2 = c^2", "E = mc^2"]);
    memory.set_origin("file-2/block-1", ["E = mc^2", "\\text{area} = \\pi r^2"]);
    // Records are saved by text, not by the order above.
    memory
}

fn to_json(memory: &Memory) -> String {
    serde_json::to_string_pretty(&memory.snapshot()).unwrap()
}

fn parse(json: &str) -> Snapshot {
    serde_json::from_str(json).unwrap()
}

fn restore(json: &str) -> (Memory, Ingest) {
    Memory::restore(parse(json), MemoryConfig::default()).unwrap()
}

/// The ids that `memory` answers to. It takes each one once, which changes
/// accept counts and ticks.
fn ids(memory: &mut Memory) -> Vec<FormulaId> {
    let mut found = Vec::new();
    // Epochs count the memories of this process; serials count records.
    for epoch in 0..256 {
        for serial in 0..8 {
            let id = FormulaId::from_data(&format!("mem:{epoch}.{serial}")).unwrap();
            if memory.accepted(id) {
                found.push(id);
            }
        }
    }
    found
}

#[test]
fn a_round_trip_keeps_everything() {
    let mut original = golden_memory();
    // Accept counts, and a clock past every tick that is kept.
    assert_eq!(ids(&mut original).len(), 3);
    original.set_origin("gone", ["u + v = w + z"]);
    original.remove_origin("gone");
    let saved = to_json(&original);
    let value: Value = serde_json::from_str(&saved).unwrap();
    let records = value["records"].as_array().unwrap();
    assert!(records.iter().all(|record| record["accepted"] == 1));
    assert!(
        records
            .iter()
            .all(|record| record["tick"].as_u64() < value["clock"].as_u64())
    );

    let (restored, report) = restore(&saved);
    let mut expected = Ingest::default();
    expected.added = 3;
    assert_eq!(report, expected);
    assert_eq!(restored.len(), 3);
    assert_eq!(to_json(&restored), saved);
}

#[test]
fn the_golden_file_is_written_and_read() {
    // A checkout on Windows may end the lines with CRLF; strings hold none.
    let golden = GOLDEN.replace("\r\n", "\n");
    assert_eq!(format!("{}\n", to_json(&golden_memory())), golden);
    let (restored, _) = restore(&golden);
    assert_eq!(format!("{}\n", to_json(&restored)), golden);
}

#[test]
fn another_format_is_not_a_memory() {
    for (format, version) in [("other", 1), ("", 1), ("other", 2), (FORMAT, 0)] {
        let file = json!({"format": format, "version": version, "clock": 0, "records": []});
        let header: SnapshotHeader = serde_json::from_value(file.clone()).unwrap();
        assert_eq!(header.check(), Err(RestoreError::NotAMemory), "{version}");
        let snapshot: Snapshot = serde_json::from_value(file).unwrap();
        let refused = Memory::restore(snapshot, MemoryConfig::default());
        assert_eq!(refused.unwrap_err(), RestoreError::NotAMemory, "{version}");
    }
}

#[test]
fn a_newer_version_is_refused_by_the_header() {
    // Its fields changed, so only the header can read it.
    let changed = json!({"format": FORMAT, "version": 2, "entries": {"a": 1}}).to_string();
    assert!(serde_json::from_str::<Snapshot>(&changed).is_err());
    let header: SnapshotHeader = serde_json::from_str(&changed).unwrap();
    let newer = RestoreError::UnsupportedVersion { found: 2 };
    assert_eq!(header.check(), Err(newer));

    // With the same fields, restore refuses it as well.
    let same = json!({"format": FORMAT, "version": 2, "clock": 0, "records": []});
    let snapshot: Snapshot = serde_json::from_value(same).unwrap();
    let refused = Memory::restore(snapshot, MemoryConfig::default());
    assert_eq!(refused.unwrap_err(), newer);

    let current: SnapshotHeader = serde_json::from_str(GOLDEN).unwrap();
    assert_eq!(current.check(), Ok(()));
}

#[test]
fn restore_applies_the_rules_and_limits_again() {
    let saved = |tex: &str, origins: &[&str], accepted: u32, tick: u64| json!({"tex": tex, "origins": origins, "accepted": accepted, "tick": tick});
    let long = "x+".repeat(20);
    // Edited by hand: a clock behind its ticks, and records that no memory
    // would have written.
    let file = json!({"format": FORMAT, "version": 1, "clock": 0, "records": [
        saved("E = mc^2", &["b", "a"], 1, 9),
        saved("  E = mc^2\n", &["c", "a"], 4, 3),
        saved("a^2 + b^2 = c^2", &[], 0, 1),
        saved("x^2", &["a"], 0, 1),
        saved("a + b % note", &["a"], 0, 1),
        saved("\\def\\a{b} c + d", &["a"], 0, 1),
        saved(&long, &["a"], 0, 1),
        saved("p + q = r + s", &["a long origin"], 0, 1),
        saved("u + v = w + z", &["a"], 0, 50),
    ]});
    let mut config = MemoryConfig::default();
    config.max_formulas = 1;
    config.max_formula_bytes = 30;
    config.max_origin_bytes = 8;
    let snapshot: Snapshot = serde_json::from_value(file).unwrap();
    let (restored, report) = Memory::restore(snapshot, config).unwrap();

    let mut expected = Ingest::default();
    expected.added = 1;
    expected.removed = 1;
    expected.too_long = 2;
    expected.too_short = 1;
    expected.comment = 1;
    expected.definition = 1;
    expected.over_capacity = 1;
    assert_eq!(report, expected);
    let kept: Value = serde_json::from_str(&to_json(&restored)).unwrap();
    assert_eq!(
        kept["records"],
        json!([saved("E = mc^2", &["a", "b", "c"], 4, 9)])
    );
    assert_eq!(kept["clock"], 9);
}

#[test]
fn a_skipped_formula_in_two_records_counts_once() {
    let saved = |tex: &str, origins: &[&str]| json!({"tex": tex, "origins": origins, "accepted": 0, "tick": 1});
    let file = json!({"format": FORMAT, "version": 1, "clock": 1, "records": [
        saved("E = mc^2", &["a"]),
        saved("x^2", &["a"]),
        saved(" x^2\n", &["b"]),
        saved("p + q = r + s", &["a"]),
        saved("p + q = r + s ", &["a long origin"]),
        saved("p + q = r + s", &["a long origin"]),
        saved("u + v = w + z", &["a"]),
        saved("u + v = w + z", &["b"]),
        saved("a + b = c + d", &[]),
        saved("a + b = c + d", &[]),
    ]});
    let mut config = MemoryConfig::default();
    config.max_formulas = 2;
    config.max_origin_bytes = 8;
    let snapshot: Snapshot = serde_json::from_value(file).unwrap();
    let (_, report) = Memory::restore(snapshot, config).unwrap();

    let mut expected = Ingest::default();
    expected.added = 2;
    expected.removed = 1;
    expected.too_long = 1;
    expected.too_short = 1;
    expected.over_capacity = 1;
    assert_eq!(report, expected);
}

#[test]
fn ticks_too_large_to_count_are_renumbered() {
    let saved =
        |tex: &str, tick: u64| json!({"tex": tex, "origins": ["a"], "accepted": 0, "tick": tick});
    for (clock, last) in [(u64::MAX, u64::MAX), (u64::MAX, 7), (0, u64::MAX)] {
        let file = json!({"format": FORMAT, "version": 1, "clock": clock, "records": [
            saved("E = mc^2", last),
            saved("a^2 + b^2 = c^2", 3),
            saved("u + v = w + z", 3),
        ]});
        let (mut memory, _) = restore(&file.to_string());
        let kept: Value = serde_json::from_str(&to_json(&memory)).unwrap();
        assert_eq!(
            kept["records"],
            json!([
                saved("E = mc^2", 2),
                saved("a^2 + b^2 = c^2", 1),
                saved("u + v = w + z", 1),
            ])
        );
        assert_eq!(kept["clock"], 2);
        // Recency goes on from there.
        memory.set_origin("b", ["p + q = r + s"]);
        let next: Value = serde_json::from_str(&to_json(&memory)).unwrap();
        assert_eq!(next["records"][2]["tick"], 3);
    }
}

#[test]
fn a_restored_memory_has_a_new_epoch() {
    let mut original = golden_memory();
    let saved = to_json(&original);
    let old = ids(&mut original);
    assert_eq!(old.len(), 3);
    let (mut first, _) = restore(&saved);
    let (mut second, _) = restore(&saved);
    for id in &old {
        assert!(!first.accepted(*id), "{id:?}");
        assert!(!second.accepted(*id), "{id:?}");
    }
    let new = ids(&mut first);
    assert_eq!(new.len(), 3);
    for id in new {
        assert!(!old.contains(&id), "{id:?}");
        assert!(!second.accepted(id), "{id:?}");
        assert!(!original.accepted(id), "{id:?}");
    }
}

#[test]
fn errors_and_debug_output_hold_no_text() {
    let mut memory = memory();
    memory.set_origin("canary-origin", ["canary + formula"]);
    let snapshot = memory.snapshot();
    let mut out = format!("{snapshot:?} {memory:?}");
    assert!(out.contains("records: 1"), "{out}");

    for (format, version) in [("canary", 1), (FORMAT, 9)] {
        let mut file = serde_json::to_value(&snapshot).unwrap();
        file["format"] = json!(format);
        file["version"] = json!(version);
        let header: SnapshotHeader = serde_json::from_value(file.clone()).unwrap();
        let error = header.check().unwrap_err();
        write!(out, " {header:?} {error:?} {error}").unwrap();
        let refused: Snapshot = serde_json::from_value(file).unwrap();
        let error = Memory::restore(refused.clone(), MemoryConfig::default()).unwrap_err();
        write!(out, " {refused:?} {error:?} {error}").unwrap();
    }
    let mut config = MemoryConfig::default();
    config.max_formula_bytes = 4;
    let (empty, report) = Memory::restore(snapshot, config).unwrap();
    write!(out, " {empty:?} {report:?}").unwrap();
    assert!(!out.contains("canary"), "{out}");
}
