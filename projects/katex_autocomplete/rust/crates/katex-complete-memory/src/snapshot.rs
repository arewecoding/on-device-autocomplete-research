//! The saved form of a memory (design 7).
//!
//! The crate does no I/O: a host serializes a [`Snapshot`] and stores the
//! bytes, which are private text in the clear. To load them it parses
//! [`SnapshotHeader`], calls [`SnapshotHeader::check`], parses [`Snapshot`]
//! and calls [`Memory::restore`]. A deserializer's error message can quote the
//! file, so a host reports a parse failure by its kind (for `serde_json`,
//! `Error::classify`), never by its message.

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::fmt;

use crate::key::trim;
use crate::{Ingest, Memory, MemoryConfig, RestoreError};

/// Names the format in a snapshot.
const FORMAT: &str = "katex-complete-memory";
/// The version that is written, and the newest one that is read.
const VERSION: u32 = 1;
/// The latest tick that is restored as saved. No memory counts this far, so
/// only an edited file passes it.
const MAX_TICK: u64 = u64::MAX / 2;

/// The serialized form of a [`Memory`]. Its `Debug` output holds no text.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Snapshot {
    format: String,
    version: u32,
    clock: u64,
    records: Vec<SavedRecord>,
}

/// One record as saved: ids and keys are rebuilt. It holds formula text, so it
/// has no `Debug`.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct SavedRecord {
    tex: String,
    origins: Vec<String>,
    accepted: u32,
    tick: u64,
}

impl fmt::Debug for Snapshot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Snapshot")
            .field("version", &self.version)
            .field("records", &self.records.len())
            .finish_non_exhaustive()
    }
}

/// The first two fields of a snapshot alone, which a host reads first. Other
/// fields are ignored, so that a newer file whose fields changed is refused by
/// [`check`](Self::check) rather than by the deserializer. Its `Debug` output
/// holds no text: `format` is whatever the file says.
#[derive(Clone, serde::Deserialize, PartialEq, Eq)]
#[non_exhaustive]
pub struct SnapshotHeader {
    /// Names the format.
    pub format: String,
    /// The version of the format.
    pub version: u32,
}

impl SnapshotHeader {
    /// Whether this build can read the snapshot.
    ///
    /// # Errors
    ///
    /// [`RestoreError::NotAMemory`] for another format, or a version that was
    /// never written; [`RestoreError::UnsupportedVersion`] for a newer one,
    /// whose file the host must leave alone.
    pub fn check(&self) -> Result<(), RestoreError> {
        check(&self.format, self.version)
    }
}

impl fmt::Debug for SnapshotHeader {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SnapshotHeader")
            .field("version", &self.version)
            .finish_non_exhaustive()
    }
}

fn check(format: &str, version: u32) -> Result<(), RestoreError> {
    if format != FORMAT || version == 0 {
        Err(RestoreError::NotAMemory)
    } else if version > VERSION {
        Err(RestoreError::UnsupportedVersion { found: version })
    } else {
        Ok(())
    }
}

impl Memory {
    /// What the memory holds, to be saved. Records are sorted by text and
    /// their origins sorted, so the same memory always gives the same bytes.
    #[must_use]
    pub fn snapshot(&self) -> Snapshot {
        let mut records: Vec<SavedRecord> = self
            .records()
            .map(|record| SavedRecord {
                tex: record.text.to_string(),
                origins: record.origins.iter().map(ToString::to_string).collect(),
                accepted: record.accepted,
                tick: record.tick,
            })
            .collect();
        // No two records have the same text.
        records.sort_unstable_by(|a, b| a.tex.cmp(&b.tex));
        Snapshot {
            format: FORMAT.to_owned(),
            version: VERSION,
            clock: self.clock(),
            records,
        }
    }

    /// A memory holding what `snapshot` saved, under `config`. The rules and
    /// limits of [`set_origin`](Self::set_origin) apply again, records with
    /// the same text are merged and records with no origin are dropped; what
    /// is skipped is counted in the [`Ingest`], once for each text. A clock or
    /// tick too large to have been counted makes the ticks be renumbered, in
    /// the same order, so that later ones still differ. Ids of the memory that
    /// was saved are not valid for this one.
    ///
    /// # Errors
    ///
    /// As [`SnapshotHeader::check`].
    pub fn restore(
        snapshot: Snapshot,
        config: MemoryConfig,
    ) -> Result<(Self, Ingest), RestoreError> {
        check(&snapshot.format, snapshot.version)?;
        let mut records = merge(snapshot.records);
        let clock = bounded(snapshot.clock, &mut records);
        let mut memory = Self::new(config);
        let mut report = Ingest::default();
        for record in records {
            memory.restore_record(
                &record.tex,
                record.origins.iter().map(String::as_str),
                record.accepted,
                record.tick,
                &mut report,
            );
        }
        memory.advance_clock(clock);
        Ok((memory, report))
    }
}

/// One record for each text, in the order the texts first appear: all the
/// origins, the larger accept count and the later tick.
fn merge(records: Vec<SavedRecord>) -> Vec<SavedRecord> {
    let mut merged: Vec<SavedRecord> = Vec::with_capacity(records.len());
    let mut at = HashMap::new();
    for mut record in records {
        record.tex = trim(&record.tex).into_owned();
        match at.entry(record.tex.clone()) {
            Entry::Vacant(entry) => {
                entry.insert(merged.len());
                merged.push(record);
            }
            Entry::Occupied(entry) => {
                if let Some(first) = merged.get_mut(*entry.get()) {
                    first.origins.append(&mut record.origins);
                    first.accepted = first.accepted.max(record.accepted);
                    first.tick = first.tick.max(record.tick);
                }
            }
        }
    }
    merged
}

/// The clock to restore. If it or a tick is past [`MAX_TICK`], the ticks are
/// replaced by their ranks, and the clock is the highest rank.
fn bounded(clock: u64, records: &mut [SavedRecord]) -> u64 {
    if clock <= MAX_TICK && records.iter().all(|record| record.tick <= MAX_TICK) {
        return clock;
    }
    let mut ticks: Vec<u64> = records.iter().map(|record| record.tick).collect();
    ticks.sort_unstable();
    ticks.dedup();
    // The records keep their order, which `max_formulas` goes by.
    for record in records {
        record.tick = ticks.partition_point(|&tick| tick <= record.tick) as u64;
    }
    ticks.len() as u64
}

#[cfg(test)]
mod tests {
    use super::SnapshotHeader;

    #[test]
    fn header_debug_holds_no_text() {
        let header: SnapshotHeader =
            serde_json::from_str(r#"{"format":"canary","version":7}"#).unwrap();
        let out = format!("{header:?}");
        assert!(!out.contains("canary"), "{out}");
        assert!(out.contains('7'), "{out}");
    }
}
