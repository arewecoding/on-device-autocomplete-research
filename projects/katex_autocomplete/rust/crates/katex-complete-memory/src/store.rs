//! The records, the origins that hold them and the two indexes (design 7).
//!
//! Records are authoritative; the key index and the order index are derived
//! and change with them.

use std::borrow::Cow;
use std::cmp::Reverse;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt;
use std::ops::Bound;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use crate::key::{Closer, KeyGrammar, KeyToken, Keyed, closers, trim};
use crate::{FormulaId, Ingest, MemoryConfig};

/// The epoch of the next memory, so that no two share their ids. It wraps
/// after 2^32 memories, which no process is expected to make.
static NEXT_EPOCH: AtomicU32 = AtomicU32::new(1);

/// One remembered spelling. It holds formula text, so it has no `Debug`.
pub(crate) struct Record {
    /// The formula, trimmed.
    pub(crate) text: Arc<str>,
    /// Its token key.
    pub(crate) key: Arc<str>,
    /// The byte where each token of the key starts in `text`.
    pub(crate) token_starts: Box<[u32]>,
    /// Its closers, so that fill need not read the formula.
    pub(crate) closers: Box<[Closer]>,
    /// The places that hold it. Never empty.
    pub(crate) origins: BTreeSet<Arc<str>>,
    /// How often the user took it.
    pub(crate) accepted: u32,
    /// The clock when it was last seen or taken.
    pub(crate) tick: u64,
    serial: u32,
}

impl Record {
    fn order(&self) -> Order {
        (
            Reverse(self.origins.len()),
            Reverse(self.accepted),
            Reverse(self.tick),
            self.text.len(),
            Arc::clone(&self.text),
            self.serial,
        )
    }
}

/// Origins and accepts and recency, each descending, then shorter, then bytes.
type Order = (
    Reverse<usize>,
    Reverse<u32>,
    Reverse<u64>,
    usize,
    Arc<str>,
    u32,
);

/// Formulas remembered from the places that hold them.
///
/// A formula is kept while at least one origin holds it. Its `Debug` output
/// is counts only.
pub struct Memory {
    config: MemoryConfig,
    grammar: KeyGrammar,
    epoch: u32,
    next_serial: u32,
    clock: u64,
    records: HashMap<u32, Record>,
    by_text: HashMap<Arc<str>, u32>,
    /// `(key, serial)`, for range scans by key prefix.
    index: BTreeSet<(Arc<str>, u32)>,
    order: BTreeSet<Order>,
    /// No entry is empty.
    origins: HashMap<Arc<str>, Vec<u32>>,
}

impl fmt::Debug for Memory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Memory")
            .field("records", &self.records.len())
            .field("origins", &self.origins.len())
            .finish_non_exhaustive()
    }
}

impl Memory {
    /// An empty memory.
    #[must_use]
    pub fn new(config: MemoryConfig) -> Self {
        Self {
            config,
            grammar: KeyGrammar::new(),
            epoch: NEXT_EPOCH.fetch_add(1, Ordering::Relaxed),
            next_serial: 0,
            clock: 0,
            records: HashMap::new(),
            by_text: HashMap::new(),
            index: BTreeSet::new(),
            order: BTreeSet::new(),
            origins: HashMap::new(),
        }
    }

    /// Replaces everything `origin` held with `formulas`. Formulas that stay
    /// keep their accept counts. An origin over
    /// [`max_origin_bytes`](MemoryConfig::max_origin_bytes) is ignored and its
    /// formulas are counted as `too_long`.
    ///
    /// A formula given more than once, up to the white space around it, counts
    /// once, whether it is kept or skipped.
    pub fn set_origin<'a>(
        &mut self,
        origin: &str,
        formulas: impl IntoIterator<Item = &'a str>,
    ) -> Ingest {
        let mut report = Ingest::default();
        if origin.len() > self.config.max_origin_bytes {
            report.too_long = formulas.into_iter().map(trim).collect::<HashSet<_>>().len();
            return report;
        }
        // Each distinct formula that passes, in the order given; a new one
        // comes with its tokens. `seen` has the skipped ones too, none of
        // which is the text of a record.
        let mut seen = HashSet::new();
        let mut wanted: Vec<(Cow<'a, str>, Option<Keyed>)> = Vec::new();
        for formula in formulas {
            let text = trim(formula);
            if !seen.insert(text.clone()) {
                continue;
            }
            let keyed = if self.by_text.contains_key(&*text) {
                None
            } else {
                match self
                    .grammar
                    .screen(&text, self.config.max_formula_bytes, &mut report)
                {
                    Some(keyed) => Some(keyed),
                    None => continue,
                }
            };
            wanted.push((text, keyed));
        }

        let origin: Arc<str> = Arc::from(origin);
        // What goes is forgotten first, so that it makes room.
        let mut held = self.origins.remove(&origin).unwrap_or_default();
        held.retain(|&serial| {
            let stays = self
                .records
                .get(&serial)
                .is_some_and(|record| seen.contains(&*record.text));
            if !stays {
                self.detach(serial, &origin, &mut report);
            }
            stays
        });
        for (text, keyed) in wanted {
            if let Some(&serial) = self.by_text.get(&*text) {
                self.clock = self.clock.saturating_add(1);
                let clock = self.clock;
                let mut new_here = false;
                self.update(serial, |record| {
                    new_here = record.origins.insert(Arc::clone(&origin));
                    record.tick = clock;
                });
                if new_here {
                    held.push(serial);
                }
            } else if let Some(keyed) = keyed {
                let tick = self.clock.saturating_add(1);
                let origins = BTreeSet::from([Arc::clone(&origin)]);
                if let Some(serial) = self.insert(&text, keyed, origins, 0, tick, &mut report) {
                    self.clock = tick;
                    held.push(serial);
                }
            }
        }
        if !held.is_empty() {
            self.origins.insert(origin, held);
        }
        report
    }

    /// Forgets what `origin` holds. A formula that another origin holds stays.
    pub fn remove_origin(&mut self, origin: &str) -> Ingest {
        let mut report = Ingest::default();
        if let Some(held) = self.origins.remove(origin) {
            for serial in held {
                self.detach(serial, origin, &mut report);
            }
        }
        report
    }

    /// [`remove_origin`](Self::remove_origin) for every origin that `keep`
    /// refuses.
    pub fn retain_origins(&mut self, mut keep: impl FnMut(&str) -> bool) -> Ingest {
        let gone: Vec<Arc<str>> = self
            .origins
            .keys()
            .filter(|origin| !keep(origin))
            .cloned()
            .collect();
        let mut report = Ingest::default();
        for origin in gone {
            report.removed += self.remove_origin(&origin).removed;
        }
        report
    }

    /// The user took a memory candidate. False if the id is unknown or of
    /// another memory.
    pub fn accepted(&mut self, id: FormulaId) -> bool {
        if id.epoch != self.epoch || !self.records.contains_key(&id.serial) {
            return false;
        }
        self.clock = self.clock.saturating_add(1);
        let clock = self.clock;
        self.update(id.serial, |record| {
            record.accepted = record.accepted.saturating_add(1);
            record.tick = clock;
        });
        true
    }

    /// Forgets everything.
    pub fn clear(&mut self) {
        // The serials go on: an old id must not name a new record. So a memory
        // takes at most 2^32 - 1 records in its life, cleared or not.
        self.records = HashMap::new();
        self.by_text = HashMap::new();
        self.index = BTreeSet::new();
        self.order = BTreeSet::new();
        self.origins = HashMap::new();
    }

    /// How many formulas it holds.
    #[must_use]
    pub fn len(&self) -> usize {
        self.records.len()
    }

    /// Whether it holds none.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }

    /// A new record, unless the memory is full. The caller lists it under its
    /// origins.
    fn insert(
        &mut self,
        text: &str,
        keyed: Keyed,
        origins: BTreeSet<Arc<str>>,
        accepted: u32,
        tick: u64,
        report: &mut Ingest,
    ) -> Option<u32> {
        let serial = self.next_serial;
        // Out of serials is as full as out of room.
        let next = serial.checked_add(1);
        let (Some(next), true) = (next, self.records.len() < self.config.max_formulas) else {
            report.over_capacity += 1;
            return None;
        };
        self.next_serial = next;
        let text: Arc<str> = Arc::from(text);
        let closers = closers(&keyed.key);
        let record = Record {
            text: Arc::clone(&text),
            key: Arc::from(keyed.key),
            token_starts: keyed.tokens.iter().map(starts).collect(),
            closers,
            origins,
            accepted,
            tick,
            serial,
        };
        self.index.insert((Arc::clone(&record.key), serial));
        self.order.insert(record.order());
        self.by_text.insert(text, serial);
        self.records.insert(serial, record);
        report.added += 1;
        Some(serial)
    }

    /// Changes a record and its place in the order index.
    fn update(&mut self, serial: u32, change: impl FnOnce(&mut Record)) {
        if let Some(record) = self.records.get_mut(&serial) {
            self.order.remove(&record.order());
            change(record);
            self.order.insert(record.order());
        }
    }

    /// Takes `origin` off a record, and forgets the record if that was the
    /// last one.
    fn detach(&mut self, serial: u32, origin: &str, report: &mut Ingest) {
        let Some(record) = self.records.get_mut(&serial) else {
            return;
        };
        self.order.remove(&record.order());
        record.origins.remove(origin);
        if !record.origins.is_empty() {
            self.order.insert(record.order());
        } else if let Some(record) = self.records.remove(&serial) {
            self.by_text.remove(&record.text);
            self.index.remove(&(record.key, serial));
            report.removed += 1;
        }
    }
}

/// The least string above every string that starts with `prefix`, or `None` if
/// there is none: for the empty prefix and one of only [`char::MAX`].
fn past_prefix(prefix: &str) -> Option<String> {
    let mut end = prefix.to_owned();
    while let Some(last) = end.pop() {
        let next = match last {
            // The surrogates are no characters.
            '\u{d7ff}' => Some('\u{e000}'),
            c => char::from_u32(u32::from(c) + 1),
        };
        if let Some(next) = next {
            end.push(next);
            return Some(end);
        }
    }
    None
}

fn starts(token: &KeyToken) -> u32 {
    token.start
}

/// What recall reads.
impl Memory {
    /// The grammar that keys are made with.
    pub(crate) fn key_grammar(&self) -> &KeyGrammar {
        &self.grammar
    }

    /// The id of a record.
    pub(crate) fn id(&self, record: &Record) -> FormulaId {
        FormulaId {
            epoch: self.epoch,
            serial: record.serial,
        }
    }

    /// The records whose key starts with `prefix`, in the order of their
    /// keys. The caller bounds the scan.
    pub(crate) fn with_key_prefix<'a>(
        &'a self,
        prefix: &'a str,
    ) -> impl Iterator<Item = &'a Record> {
        let from = Bound::Included((Arc::from(prefix), 0));
        let to = past_prefix(prefix)
            .map_or(Bound::Unbounded, |end| Bound::Excluded((Arc::from(end), 0)));
        self.index
            .range((from, to))
            .filter_map(|(_, serial)| self.records.get(serial))
    }

    /// Every record, best first: the order of design 6.7.
    pub(crate) fn in_order(&self) -> impl Iterator<Item = &Record> {
        self.order
            .iter()
            .filter_map(|(.., serial)| self.records.get(serial))
    }
}

/// What a snapshot reads and writes.
#[cfg(feature = "serde")]
impl Memory {
    /// Every record, in no particular order.
    pub(crate) fn records(&self) -> impl Iterator<Item = &Record> {
        self.records.values()
    }

    /// The logical clock.
    pub(crate) fn clock(&self) -> u64 {
        self.clock
    }

    /// Moves the clock forward to `clock`; it never goes back.
    pub(crate) fn advance_clock(&mut self, clock: u64) {
        self.clock = self.clock.max(clock);
    }

    /// Adds one saved record, under the same rules and limits as
    /// [`set_origin`](Self::set_origin). A text that is already here is merged:
    /// all the origins, the larger accept count and the later tick. Each origin
    /// that is too long counts as one `too_long`, as `set_origin` would count
    /// the formula for it, even when the record stays under other origins. A
    /// record with no origin at all counts as `removed`.
    pub(crate) fn restore_record<'a>(
        &mut self,
        formula: &str,
        origins: impl IntoIterator<Item = &'a str>,
        accepted: u32,
        tick: u64,
        report: &mut Ingest,
    ) {
        let mut given = false;
        let mut too_long = HashSet::new();
        let mut kept: BTreeSet<Arc<str>> = BTreeSet::new();
        for origin in origins {
            given = true;
            if origin.len() > self.config.max_origin_bytes {
                too_long.insert(origin);
            } else {
                // One allocation for each origin, shared by its records.
                kept.insert(match self.origins.get_key_value(origin) {
                    Some((shared, _)) => Arc::clone(shared),
                    None => Arc::from(origin),
                });
            }
        }
        report.too_long += too_long.len();
        if kept.is_empty() {
            report.removed += usize::from(!given);
            return;
        }
        let text = trim(formula);
        if let Some(&serial) = self.by_text.get(&*text) {
            let mut new: Vec<Arc<str>> = Vec::new();
            self.update(serial, |record| {
                for origin in kept {
                    if record.origins.insert(Arc::clone(&origin)) {
                        new.push(origin);
                    }
                }
                record.accepted = record.accepted.max(accepted);
                record.tick = record.tick.max(tick);
            });
            for origin in new {
                self.origins.entry(origin).or_default().push(serial);
            }
        } else {
            let Some(keyed) = self
                .grammar
                .screen(&text, self.config.max_formula_bytes, report)
            else {
                return;
            };
            let Some(serial) = self.insert(&text, keyed, kept.clone(), accepted, tick, report)
            else {
                return;
            };
            for origin in kept {
                self.origins.entry(origin).or_default().push(serial);
            }
        }
        self.advance_clock(tick);
    }
}

#[cfg(test)]
mod tests {
    use super::{Memory, Record, past_prefix};
    use crate::{FormulaId, Ingest, MemoryConfig, SharedMemory};

    const A: &str = "E = mc^2";
    const B: &str = "a^2 + b^2 = c^2";
    const C: &str = "\\int_0^1 x \\, dx";

    fn memory() -> Memory {
        Memory::new(MemoryConfig::default())
    }

    fn record<'a>(memory: &'a Memory, text: &str) -> &'a Record {
        &memory.records[&memory.by_text[text]]
    }

    fn report(added: usize, removed: usize) -> Ingest {
        Ingest {
            added,
            removed,
            ..Ingest::default()
        }
    }

    fn in_order(memory: &Memory) -> Vec<&str> {
        memory.in_order().map(|record| &*record.text).collect()
    }

    /// The indexes and the origin map say what the records say.
    fn consistent(memory: &Memory) {
        let count = memory.records.len();
        assert_eq!(memory.by_text.len(), count);
        assert_eq!(memory.index.len(), count);
        assert_eq!(memory.order.len(), count);
        let mut held = 0;
        for (&serial, record) in &memory.records {
            assert_eq!(record.serial, serial);
            assert_eq!(memory.by_text[&record.text], serial);
            assert!(memory.index.contains(&(record.key.clone(), serial)));
            assert!(memory.order.contains(&record.order()));
            assert!(!record.origins.is_empty());
            for origin in &record.origins {
                assert!(memory.origins[origin].contains(&serial));
            }
            held += record.origins.len();
        }
        assert!(memory.origins.values().all(|held| !held.is_empty()));
        assert_eq!(memory.origins.values().map(Vec::len).sum::<usize>(), held);
    }

    #[test]
    fn origins_are_counted_once_each() {
        let mut memory = memory();
        assert!(memory.is_empty());
        assert_eq!(
            memory.set_origin("1", [A, A, "  E = mc^2\n", B]),
            report(2, 0)
        );
        assert_eq!(memory.set_origin("2", [A]), report(0, 0));
        assert_eq!(memory.set_origin("2", [A]), report(0, 0));
        assert_eq!(memory.len(), 2);
        assert_eq!(record(&memory, A).origins.len(), 2);
        assert_eq!(record(&memory, B).origins.len(), 1);
        consistent(&memory);
    }

    #[test]
    fn set_origin_replaces_and_accepts_survive() {
        let mut memory = memory();
        memory.set_origin("1", [A, B]);
        let id = memory.id(record(&memory, A));
        assert!(memory.accepted(id));
        assert!(memory.accepted(id));
        assert_eq!(memory.set_origin("1", [C, A]), report(1, 1));
        assert_eq!(record(&memory, A).accepted, 2);
        assert_eq!(memory.id(record(&memory, A)), id);
        assert!(!memory.by_text.contains_key(B));
        consistent(&memory);
        assert_eq!(memory.set_origin("1", []), report(0, 2));
        assert!(memory.is_empty());
        assert!(memory.origins.is_empty());
        consistent(&memory);
    }

    #[test]
    fn a_formula_stays_while_one_origin_holds_it() {
        let mut memory = memory();
        memory.set_origin("1", [A, B]);
        memory.set_origin("2", [A]);
        assert_eq!(memory.remove_origin("1"), report(0, 1));
        assert_eq!(memory.len(), 1);
        consistent(&memory);
        assert_eq!(memory.remove_origin("1"), report(0, 0));
        assert_eq!(memory.remove_origin("2"), report(0, 1));
        assert!(memory.is_empty());
        consistent(&memory);
    }

    #[test]
    fn retain_origins_keeps_what_is_asked() {
        let mut memory = memory();
        memory.set_origin("f1/a", [A]);
        memory.set_origin("f1/b", [B]);
        memory.set_origin("f2/a", [A, C]);
        let gone = memory.retain_origins(|origin| origin.starts_with("f2/"));
        assert_eq!(gone, report(0, 1));
        assert_eq!(memory.len(), 2);
        assert_eq!(memory.origins.len(), 1);
        consistent(&memory);
    }

    #[test]
    fn clear_forgets_and_old_ids_stay_dead() {
        let mut memory = memory();
        memory.set_origin("1", [A]);
        let old = memory.id(record(&memory, A));
        memory.clear();
        assert!(memory.is_empty());
        consistent(&memory);
        assert!(!memory.accepted(old));
        memory.set_origin("1", [A]);
        assert!(!memory.accepted(old));
        assert_ne!(memory.id(record(&memory, A)), old);
    }

    #[test]
    fn an_id_of_another_memory_is_refused() {
        let mut first = memory();
        first.set_origin("1", [A]);
        let mut second = memory();
        second.set_origin("1", [A]);
        let id = first.id(record(&first, A));
        assert!(!second.accepted(id));
        assert_eq!(record(&second, A).accepted, 0);
        assert!(!first.accepted(FormulaId {
            serial: id.serial + 1,
            ..id
        }));
        assert!(first.accepted(id));
    }

    #[test]
    fn every_skip_is_counted() {
        let mut memory = memory();
        let long = "x+".repeat(1_001);
        let given = [
            A,
            long.as_str(),
            "x^2",
            "\\alpha",
            "a + b % note",
            "\\gdef\\RR{\\mathbb{R}} \\RR",
        ];
        assert_eq!(
            memory.set_origin("1", given),
            Ingest {
                added: 1,
                too_long: 1,
                too_short: 2,
                comment: 1,
                definition: 1,
                ..Ingest::default()
            }
        );
        consistent(&memory);
    }

    #[test]
    fn a_skipped_formula_given_again_counts_once() {
        let mut memory = memory();
        let report = memory.set_origin("1", ["x^2", " x^2\n", "x^2", "a % b", "a % b", A]);
        assert_eq!(
            report,
            Ingest {
                added: 1,
                too_short: 1,
                comment: 1,
                ..Ingest::default()
            }
        );
        let report = memory.set_origin(&"o".repeat(257), [A, A, " E = mc^2 ", B]);
        assert_eq!(report.too_long, 2);
    }

    #[test]
    fn a_final_control_space_is_stored_as_a_space() {
        let mut memory = memory();
        assert_eq!(
            memory.set_origin("1", ["a+b+c+d\\\n", "a+b+c+d\\ "]),
            report(1, 0)
        );
        assert_eq!(in_order(&memory), ["a+b+c+d\\ "]);
    }

    #[test]
    fn a_long_origin_is_ignored() {
        let mut memory = memory();
        let longest = "o".repeat(256);
        assert_eq!(memory.set_origin(&longest, [A]), report(1, 0));
        let report = memory.set_origin(&"o".repeat(257), [A, B]);
        assert_eq!((report.too_long, report.added), (2, 0));
        assert_eq!(memory.len(), 1);
        assert_eq!(memory.origins.len(), 1);
    }

    #[test]
    fn a_full_memory_evicts_nothing_but_a_replacement_fits() {
        let mut memory = Memory::new(MemoryConfig {
            max_formulas: 2,
            ..MemoryConfig::default()
        });
        memory.set_origin("1", [A, B]);
        let full = memory.set_origin("2", [C, C, A]);
        assert_eq!((full.over_capacity, full.added), (1, 0));
        assert_eq!(record(&memory, A).origins.len(), 2);
        consistent(&memory);
        assert_eq!(memory.set_origin("1", [C]), report(1, 1));
        assert_eq!(memory.len(), 2);
        consistent(&memory);
    }

    #[test]
    fn the_order_is_origins_accepts_recency_then_length() {
        let mut memory = memory();
        memory.set_origin("1", [A, B, C]);
        // Recency alone: the last seen is first.
        assert_eq!(in_order(&memory), [C, B, A]);
        let id = memory.id(record(&memory, A));
        memory.accepted(id);
        assert_eq!(in_order(&memory), [A, C, B]);
        memory.set_origin("2", [B]);
        assert_eq!(in_order(&memory), [B, A, C]);
        memory.remove_origin("2");
        assert_eq!(in_order(&memory), [A, B, C]);
        consistent(&memory);
    }

    #[test]
    fn a_tie_goes_to_the_shorter_then_the_lower_bytes() {
        let mut memory = memory();
        let mut report = Ingest::default();
        for text in ["b+b+b+b", "a+a+a+a+a", "a+a+a+a"] {
            memory.insert_at_tick_seven(text, &mut report);
        }
        assert_eq!(in_order(&memory), ["a+a+a+a", "b+b+b+b", "a+a+a+a+a"]);
        consistent(&memory);
    }

    impl Memory {
        /// A record with a fixed tick, to tie it with others.
        fn insert_at_tick_seven(&mut self, text: &str, report: &mut Ingest) {
            let keyed = self.grammar.lex(text);
            let origins = std::collections::BTreeSet::from(["1".into()]);
            let serial = self.insert(text, keyed, origins, 0, 7, report);
            self.origins.entry("1".into()).or_default().extend(serial);
        }
    }

    #[test]
    fn keys_are_found_by_prefix() {
        let mut memory = memory();
        memory.set_origin("1", [A, "E=mc^3", B]);
        let prefix = memory.key_grammar().lex("E = m").key;
        let found: Vec<_> = memory
            .with_key_prefix(&prefix)
            .map(|record| &*record.text)
            .collect();
        assert_eq!(found, [A, "E=mc^3"]);
        let starts = &record(&memory, A).token_starts;
        assert_eq!(**starts, [0, 2, 4, 5, 6, 7]);
    }

    #[test]
    fn the_empty_prefix_finds_every_record() {
        let mut memory = memory();
        memory.set_origin("1", [A, B, C]);
        assert_eq!(memory.with_key_prefix("").count(), 3);
    }

    #[test]
    fn a_prefix_may_end_in_a_high_character() {
        let mut memory = memory();
        // Before the surrogates, after them, and the last character.
        let formulas = [
            "a+b+c+\u{d7ff}",
            "a+b+c+\u{e000}",
            "a+b+c+\u{10ffff}",
            "a+b+c+d",
        ];
        assert_eq!(memory.set_origin("1", formulas).added, 4);
        for formula in &formulas[..3] {
            // Without the separator, so the prefix ends in the character.
            let mut prefix = memory.key_grammar().lex(formula).key;
            prefix.pop();
            let found: Vec<_> = memory
                .with_key_prefix(&prefix)
                .map(|record| &*record.text)
                .collect();
            assert_eq!(found, [*formula]);
        }
        assert_eq!(past_prefix(""), None);
        assert_eq!(past_prefix("\u{10ffff}"), None);
        assert_eq!(past_prefix("a\u{10ffff}").as_deref(), Some("b"));
        assert_eq!(past_prefix("a\u{d7ff}").as_deref(), Some("a\u{e000}"));
    }

    #[cfg(feature = "serde")]
    #[test]
    fn restore_record_applies_the_rules_and_merges() {
        let mut memory = memory();
        let mut report = Ingest::default();
        let long = "o".repeat(257);
        memory.restore_record(A, ["1"], 1, 10, &mut report);
        memory.restore_record(" E = mc^2 ", ["2", "1"], 3, 5, &mut report);
        memory.restore_record(B, [], 0, 1, &mut report);
        memory.restore_record(B, [long.as_str()], 0, 1, &mut report);
        memory.restore_record("x^2", ["1"], 0, 99, &mut report);
        assert_eq!(
            report,
            Ingest {
                added: 1,
                removed: 1,
                too_long: 1,
                too_short: 1,
                ..Ingest::default()
            }
        );
        let merged = record(&memory, A);
        assert_eq!(
            (merged.origins.len(), merged.accepted, merged.tick),
            (2, 3, 10)
        );
        assert_eq!(memory.clock(), 10);
        assert_eq!(memory.records().count(), 1);
        consistent(&memory);

        // One `too_long` for each long origin of a record, kept or not.
        let other = "p".repeat(257);
        let mut report = Ingest::default();
        memory.restore_record(B, ["1", &long, &other, &long], 0, 1, &mut report);
        memory.restore_record(C, [long.as_str(), &other], 0, 1, &mut report);
        assert_eq!((report.added, report.too_long), (1, 4));
        consistent(&memory);
    }

    #[test]
    fn debug_output_holds_no_text_and_no_origin() {
        let mut memory = memory();
        memory.set_origin("canary-origin", ["canary + formula", "q % canary"]);
        let shared = SharedMemory::new(memory);
        let provider = shared.provider();
        let id = FormulaId::from_data("mem:1.0");
        let out = format!("{shared:?} {provider:?} {id:?} {:?}", Ingest::default());
        assert!(!out.contains("canary"), "{out}");
        assert!(out.contains("records: 1") && out.contains("origins: 1"));
    }

    #[test]
    fn a_memory_is_send_and_sync() {
        fn check<T: Send + Sync + 'static>() {}
        check::<Memory>();
        check::<SharedMemory>();
    }
}
