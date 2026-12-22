//! Grammar-aware completion for KaTeX math.
//!
//! The crate grows milestone by milestone (see `docs/rust-engine-plan.md`):
//! a tolerant lexer and grammar state (M2), a checker tested against real
//! KaTeX (M3) and the completion engine (M4).

pub use katex_catalog::KATEX_VERSION;

/// Whether the source is inline math (`$...$`) or a display block.
///
/// Display mode allows display-only environments such as `align` and
/// `equation`; newlines are whitespace in both modes, as in KaTeX.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MathMode {
    /// Math inside running text.
    #[default]
    Inline,
    /// A standalone math block.
    Display,
}

/// How positions in requests and responses are counted.
///
/// The core works in UTF-8 bytes. Browsers, CodeMirror and the Language
/// Server Protocol count UTF-16 code units, so their adapters use `Utf16`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PositionEncoding {
    /// Byte offsets into the UTF-8 source.
    #[default]
    Utf8,
    /// UTF-16 code unit offsets.
    Utf16,
}
