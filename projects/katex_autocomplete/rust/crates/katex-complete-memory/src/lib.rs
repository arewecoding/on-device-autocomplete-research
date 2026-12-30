#![doc = include_str!("../README.md")]
// A slice panic message quotes the string it slices, and the strings here are
// private.
#![cfg_attr(
    not(test),
    deny(
        clippy::string_slice,
        clippy::indexing_slicing,
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::print_stdout,
        clippy::print_stderr,
        clippy::dbg_macro
    )
)]

mod key;
mod recall;
mod shared;
#[cfg(feature = "serde")]
mod snapshot;
mod store;

use std::fmt;

pub use shared::{MemoryProvider, SharedMemory};
#[cfg(feature = "serde")]
pub use snapshot::{Snapshot, SnapshotHeader};
pub use store::Memory;

/// Bounds of a [`Memory`].
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct MemoryConfig {
    /// The most formulas it holds. The default is 50,000.
    pub max_formulas: usize,
    /// The longest formula it keeps, in bytes of UTF-8. The default is 2,000.
    pub max_formula_bytes: usize,
    /// The longest origin key it takes, in bytes. The default is 256.
    pub max_origin_bytes: usize,
}

impl Default for MemoryConfig {
    fn default() -> Self {
        Self {
            max_formulas: 50_000,
            max_formula_bytes: 2_000,
            max_origin_bytes: 256,
        }
    }
}

impl MemoryConfig {
    /// Sets the most formulas it holds.
    #[must_use]
    pub fn with_max_formulas(mut self, max_formulas: usize) -> Self {
        self.max_formulas = max_formulas;
        self
    }

    /// Sets the longest formula it keeps, in bytes.
    #[must_use]
    pub fn with_max_formula_bytes(mut self, max_formula_bytes: usize) -> Self {
        self.max_formula_bytes = max_formula_bytes;
        self
    }

    /// Sets the longest origin key it takes, in bytes.
    #[must_use]
    pub fn with_max_origin_bytes(mut self, max_origin_bytes: usize) -> Self {
        self.max_origin_bytes = max_origin_bytes;
        self
    }
}

/// The name of a remembered formula, valid for the [`Memory`] that gave it. It
/// holds no text. Each memory has an epoch of its own, so an id is never
/// reused by a memory that replaces another.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FormulaId {
    epoch: u32,
    serial: u32,
}

impl FormulaId {
    const PREFIX: &'static str = "mem:";

    /// Parses a candidate's `data` (`mem:<epoch>.<serial>`); `None` for
    /// anything else.
    #[must_use]
    pub fn from_data(data: &str) -> Option<Self> {
        let number = |digits: &str| {
            // `parse` alone would take a `+`.
            digits
                .bytes()
                .all(|byte| byte.is_ascii_digit())
                .then(|| digits.parse().ok())
                .flatten()
        };
        let (epoch, serial) = data.strip_prefix(Self::PREFIX)?.split_once('.')?;
        Some(Self {
            epoch: number(epoch)?,
            serial: number(serial)?,
        })
    }

    /// The `data` of a candidate, which [`from_data`](Self::from_data) reads.
    pub(crate) fn to_data(self) -> String {
        format!("{}{}.{}", Self::PREFIX, self.epoch, self.serial)
    }
}

/// What an update did. Counts only.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Ingest {
    /// Formulas that are new to the memory.
    pub added: usize,
    /// Formulas that the memory forgot.
    pub removed: usize,
    /// Skipped as longer than the limit, or given for an origin whose key is.
    pub too_long: usize,
    /// Skipped as too little to complete, or unusable.
    pub too_short: usize,
    /// Skipped for holding a `%` comment.
    pub comment: usize,
    /// Skipped for holding a definition command.
    pub definition: usize,
    /// Skipped because the memory is full.
    pub over_capacity: usize,
}

/// Why a snapshot is refused. It holds no formula text and no origin key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum RestoreError {
    /// The file is not a snapshot of this crate.
    NotAMemory,
    /// The snapshot is of a newer version. The host must leave it alone.
    UnsupportedVersion {
        /// The version in the file.
        found: u32,
    },
}

impl fmt::Display for RestoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotAMemory => f.write_str("not a formula memory snapshot"),
            Self::UnsupportedVersion { found } => {
                write!(f, "unsupported snapshot version {found}")
            }
        }
    }
}

impl std::error::Error for RestoreError {}

#[cfg(test)]
mod tests {
    use super::{FormulaId, MemoryConfig};

    #[test]
    fn default_limits() {
        let config = MemoryConfig::default();
        assert_eq!(config.max_formulas, 50_000);
        assert_eq!(config.max_formula_bytes, 2_000);
        assert_eq!(config.max_origin_bytes, 256);
    }

    #[test]
    fn ids_round_trip_through_data() {
        for (epoch, serial) in [(0, 0), (1, 7), (u32::MAX, u32::MAX)] {
            let id = FormulaId { epoch, serial };
            assert_eq!(FormulaId::from_data(&id.to_data()), Some(id));
        }
        assert_eq!(
            FormulaId {
                epoch: 2,
                serial: 5
            }
            .to_data(),
            "mem:2.5"
        );
    }

    #[test]
    fn other_data_is_no_id() {
        for data in [
            "",
            "mem:",
            "mem:1",
            "mem:1.",
            "mem:.1",
            "mem:1.2.3",
            "mem:+1.2",
            "mem:1.-2",
            "mem: 1.2",
            "mem:1.2 ",
            "mem:4294967296.1",
            "MEM:1.2",
            "1.2",
        ] {
            assert_eq!(FormulaId::from_data(data), None, "{data:?}");
        }
    }
}
