//! Robustness (memory design 12.6): seeded random formulas, origins, sources
//! and snapshot files, none of which may make the crate panic; and reads while
//! a writer updates.
//!
//! The ignored test runs far more rounds:
//!
//! ```sh
//! cargo test --release -p katex-complete-memory --test fuzz -- --ignored
//! ```
//!
//! `KATEX_FUZZ_SEED` changes what is made.

use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

use katex_complete::{
    CandidateSource, CompletionRequest, Engine, EngineConfig, MathMode, PositionEncoding, Span,
    TriggerKind,
};
use katex_complete_memory::{FormulaId, Memory, MemoryConfig, MemoryProvider, SharedMemory};

const PIECES: [&str; 48] = [
    "x",
    "y",
    "=",
    "+",
    " ",
    "  ",
    "\n",
    "\r\n",
    "\t",
    "{",
    "}",
    "{}",
    "[",
    "]",
    "(",
    ")",
    "$",
    "`",
    "%",
    "\\",
    "\\\\",
    "\\ ",
    "\\%",
    "^",
    "_",
    "&",
    "#",
    "~",
    "'",
    "\\frac",
    "\\alpha",
    "\\al",
    "\\text{",
    "\\begin{align}",
    "\\end{align}",
    "\\begin{",
    "\\left(",
    "\\right)",
    "\\url{",
    "\\verb|",
    "\\def",
    "\\sum_{i=1}^{n}",
    "\u{1f}",
    "\u{0}",
    "\u{e9}",
    "e\u{301}",
    "\u{1d465}",
    "\u{1f600}",
];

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

    /// Arbitrary bytes, read as UTF-8 as far as they go.
    fn bytes(&mut self) -> String {
        let bytes: Vec<u8> = (0..self.below(48))
            .map(|_| self.next().to_le_bytes()[0])
            .collect();
        String::from_utf8_lossy(&bytes).into_owned()
    }

    /// Pieces of math, or now and then bytes; sometimes past the length limit.
    fn formula(&mut self) -> String {
        match self.below(12) {
            0 => self.bytes(),
            1 => format!("\\frac{{a}}{{b}}{}", " + x".repeat(400 + self.below(200))),
            _ => {
                let mut text = String::new();
                for _ in 0..self.below(14) {
                    text.push_str(self.pick::<&str>(&PIECES));
                }
                text
            }
        }
    }

    /// Formulas that are kept often enough for recall to have work.
    fn familiar(&mut self) -> String {
        let head = *self.pick(&[
            "\\frac{a}{b} + ",
            "\\sum_{i=1}^{n} ",
            "\\text{if } ",
            "\\sigma(x) = ",
        ]);
        format!("{head}{}", self.formula())
    }

    fn origin(&mut self) -> String {
        match self.below(10) {
            0 => self.bytes(),
            1 => "o".repeat(250 + self.below(12)),
            _ => format!("file-{}", self.below(12)),
        }
    }
}

/// A request at any selection, in bytes or units that may be anywhere, then
/// the ids of what memory offered.
fn ask(random: &mut Random, engine: &Engine, source: &str) -> Vec<FormulaId> {
    let any = |random: &mut Random| {
        let at = random.below(source.len() + 3);
        u32::try_from(at).unwrap_or(u32::MAX)
    };
    let cursor = any(random);
    let selection = if random.below(8) == 0 {
        Span {
            start: any(random),
            end: cursor,
        }
    } else {
        Span {
            start: cursor,
            end: cursor,
        }
    };
    let request = CompletionRequest::new(source, 0)
        .with_selection(selection)
        .with_encoding(*random.pick(&[PositionEncoding::Utf8, PositionEncoding::Utf16]))
        .with_mode(*random.pick(&[MathMode::Inline, MathMode::Display]))
        .with_trigger(*random.pick(&[TriggerKind::Automatic, TriggerKind::Invoked]));
    let response = engine.complete(&request).unwrap_or_else(|e| panic!("{e}"));
    response
        .candidates
        .iter()
        .filter(|c| c.source == CandidateSource::Memory)
        .filter_map(|c| c.data.as_deref().and_then(FormulaId::from_data))
        .collect()
}

/// A source near a formula that the memory was given: cut, and then with
/// nothing, closers, its own end or noise after it.
fn source(random: &mut Random, given: &[String]) -> String {
    if given.is_empty() || random.below(6) == 0 {
        return random.formula();
    }
    let formula = random.pick(given);
    let boundary = |random: &mut Random| {
        let mut at = random.below(formula.len() + 1);
        while !formula.is_char_boundary(at) {
            at -= 1;
        }
        at
    };
    let at = boundary(random);
    let tail = match random.below(5) {
        0 => String::new(),
        1 => "}".repeat(random.below(4)),
        2 => formula[boundary(random)..].to_owned(),
        3 => random.formula(),
        _ => ")]{}".to_owned(),
    };
    format!("{}{tail}", &formula[..at])
}

fn config(random: &mut Random) -> MemoryConfig {
    let mut config = MemoryConfig::default();
    if random.below(2) == 0 {
        config.max_formulas = random.below(20);
        config.max_formula_bytes = random.below(200);
        config.max_origin_bytes = random.below(300);
    }
    config
}

/// Random updates and requests on one memory after another.
fn updates(memories: usize, steps: usize) {
    let mut random = Random::new(1);
    let mut offered = 0;
    for _ in 0..memories {
        let limits = config(&mut random);
        let shared = SharedMemory::new(Memory::new(limits.clone()));
        let engine = Engine::new(EngineConfig::default())
            .unwrap_or_else(|e| panic!("{e}"))
            .with_provider(Box::new(shared.provider()));
        let mut given: Vec<String> = Vec::new();
        let mut ids = Vec::new();
        for _ in 0..steps {
            match random.below(20) {
                0..=6 => {
                    let formulas: Vec<String> = (0..random.below(5))
                        .map(|_| {
                            if random.below(2) == 0 {
                                random.familiar()
                            } else {
                                random.formula()
                            }
                        })
                        .collect();
                    let origin = random.origin();
                    shared.write(|m| m.set_origin(&origin, formulas.iter().map(String::as_str)));
                    given.extend(formulas);
                }
                7 => {
                    let origin = random.origin();
                    shared.write(|m| m.remove_origin(&origin));
                }
                8 => {
                    let ending = char::from(b'0' + random.below(10).to_le_bytes()[0]);
                    shared.write(|m| m.retain_origins(|o| !o.ends_with(ending)));
                }
                9 if !ids.is_empty() => {
                    let id = *random.pick(&ids);
                    shared.write(|m| m.accepted(id));
                }
                10 => {
                    let data = format!("mem:{}.{}", random.below(9), random.below(9));
                    for data in [data, random.bytes()] {
                        if let Some(id) = FormulaId::from_data(&data) {
                            shared.write(|m| m.accepted(id));
                        }
                    }
                }
                11 if random.below(4) == 0 => shared.write(Memory::clear),
                12 if random.below(4) == 0 => shared.replace(Memory::new(limits.clone())),
                _ => {
                    let source = source(&mut random, &given);
                    let found = ask(&mut random, &engine, &source);
                    offered += found.len();
                    ids.extend(found);
                }
            }
            assert!(shared.read(Memory::len) <= limits.max_formulas);
        }
    }
    assert!(offered > memories, "only {offered} memory candidates");
}

#[test]
fn random_updates_and_requests_do_not_panic() {
    updates(60, 250);
}

#[test]
#[ignore = "long; run in release"]
fn many_random_updates_and_requests_do_not_panic() {
    updates(3_000, 500);
}

#[cfg(feature = "serde")]
fn snapshots(rounds: usize) {
    use katex_complete_memory::{Snapshot, SnapshotHeader};
    use serde_json::{Value, json};

    let mut random = Random::new(2);
    let number = |random: &mut Random| match random.below(5) {
        0 => u64::MAX,
        1 => u64::MAX / 2,
        2 => u64::MAX / 2 + 1,
        _ => random.next() % 50,
    };
    let (mut restored, mut refused) = (0, 0);
    for _ in 0..rounds {
        let records: Vec<Value> = (0..random.below(8))
            .map(|_| {
                let origins: Vec<String> = (0..random.below(4)).map(|_| random.origin()).collect();
                json!({
                    "tex": if random.below(2) == 0 { random.familiar() } else { random.formula() },
                    "origins": origins,
                    "accepted": if random.below(4) == 0 { u32::MAX } else { 1 },
                    "tick": number(&mut random),
                })
            })
            .collect();
        let format = match random.below(10) {
            0 => random.bytes(),
            _ => "katex-complete-memory".to_owned(),
        };
        let file = json!({
            "format": format,
            "version": if random.below(10) == 0 { random.below(5) } else { 1 },
            "clock": number(&mut random),
            "records": records,
        });
        let mut bytes = serde_json::to_vec(&file).unwrap_or_else(|e| panic!("{e}"));
        // Now and then the file itself is damaged.
        if random.below(4) == 0 {
            for _ in 0..=random.below(3) {
                let at = random.below(bytes.len());
                bytes[at] = random.next().to_le_bytes()[0];
            }
        }
        if let Ok(header) = serde_json::from_slice::<SnapshotHeader>(&bytes) {
            let _ = header.check();
        }
        let Ok(snapshot) = serde_json::from_slice::<Snapshot>(&bytes) else {
            continue;
        };
        let limits = config(&mut random);
        let Ok((mut memory, _)) = Memory::restore(snapshot, limits.clone()) else {
            refused += 1;
            continue;
        };
        restored += 1;
        assert!(memory.len() <= limits.max_formulas);
        let added = memory.set_origin("after", ["\\frac{a}{b} + c = d"]).added;
        assert!(added <= 1);
        // What a restored memory writes, it reads back the same.
        let saved = serde_json::to_string(&memory.snapshot()).unwrap_or_else(|e| panic!("{e}"));
        let loaded = serde_json::from_str(&saved).unwrap_or_else(|e| panic!("{e}"));
        let (again, _) = Memory::restore(loaded, limits).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(again.len(), memory.len());
        let shared = SharedMemory::new(memory);
        let engine = Engine::new(EngineConfig::default())
            .unwrap_or_else(|e| panic!("{e}"))
            .with_provider(Box::new(shared.provider()));
        ask(&mut random, &engine, "\\frac{a}{b} + ");
    }
    assert!(restored > rounds / 4, "{restored} restored of {rounds}");
    assert!(refused > 0);
}

/// So that a run without `serde` shows what it left out.
#[cfg(not(feature = "serde"))]
#[test]
#[ignore = "needs the serde feature"]
fn random_snapshot_files_do_not_panic() {}

#[cfg(feature = "serde")]
#[test]
fn random_snapshot_files_do_not_panic() {
    snapshots(600);
}

#[cfg(feature = "serde")]
#[test]
#[ignore = "long; run in release"]
fn many_random_snapshot_files_do_not_panic() {
    snapshots(100_000);
}

/// The formula that is never removed.
const STABLE: &str = "E = mc^2 + \\alpha";

#[test]
fn reads_go_on_while_a_writer_updates() {
    fn shared_between_threads<T: Send + Sync + 'static>() {}
    shared_between_threads::<Memory>();
    shared_between_threads::<SharedMemory>();
    shared_between_threads::<MemoryProvider>();

    let shared = SharedMemory::new(Memory::new(MemoryConfig::default()));
    shared.write(|m| m.set_origin("stable", [STABLE]));
    let engine = Engine::new(EngineConfig::default())
        .unwrap_or_else(|e| panic!("{e}"))
        .with_provider(Box::new(shared.provider()));
    let done = AtomicBool::new(false);
    thread::scope(|scope| {
        let readers: Vec<_> = (0..3)
            .map(|reader| {
                let (shared, engine, done) = (&shared, &engine, &done);
                scope.spawn(move || {
                    let mut random = Random::new(10 + reader);
                    let mut rounds = 0;
                    while !done.load(Ordering::Relaxed) || rounds < 50 {
                        ask(&mut random, engine, "E = mc^2 + ");
                        // A reader never sees a half-done update.
                        let len = shared.read(Memory::len);
                        assert!((1..=41).contains(&len), "{len}");
                        rounds += 1;
                    }
                })
            })
            .collect();
        for round in 0..200 {
            let formulas: Vec<String> = (0..40).map(|i| format!("E = mc^2 + {round}{i}")).collect();
            shared.write(|m| m.set_origin("moving", formulas.iter().map(String::as_str)));
            if round % 7 == 0 {
                shared.write(|m| m.remove_origin("moving"));
            }
        }
        done.store(true, Ordering::Relaxed);
        for reader in readers {
            assert!(reader.join().is_ok());
        }
    });
    // With no writer left, memory answers again.
    let request = CompletionRequest::new("E = mc^2 + ", 11);
    let response = engine.complete(&request).unwrap_or_else(|e| panic!("{e}"));
    assert!(
        response
            .candidates
            .iter()
            .any(|c| c.source == CandidateSource::Memory)
    );
}
