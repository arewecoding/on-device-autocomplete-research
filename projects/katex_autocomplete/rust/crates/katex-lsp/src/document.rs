//! The document store (design 6.1 and 6.2).

use std::collections::HashMap;
use std::sync::Arc;

use katex_complete::{Engine, Macro};

use crate::diagnostics::Cache;
use crate::position::LineIndex;
use crate::regions::{DocKind, Regions};

/// A document over this is not analysed.
pub(crate) const MAX_DOCUMENT_BYTES: usize = 16 << 20;

/// One open document. It has no `Debug`, so its text cannot reach a log.
pub(crate) struct Document {
    /// Exactly as received.
    pub uri: String,
    pub kind: DocKind,
    pub version: i32,
    pub text: String,
    /// Of `text`.
    pub index: LineIndex,
    /// Of `text`.
    pub regions: Regions,
    /// The macro set of `engine`, for a LaTeX document.
    pub macros: Vec<Macro>,
    /// The base engine, or this LaTeX document's own.
    pub engine: Arc<Engine>,
    /// The check results of the last diagnostics pass.
    pub cache: Cache,
}

/// The open documents, by URI.
#[derive(Default)]
pub(crate) struct Store {
    pub documents: HashMap<String, Document>,
}

/// The kind of a document from its `languageId` and URI (design 6.2).
///
/// Stub: every document is off.
pub(crate) fn kind_of(language_id: &str, uri: &str) -> DocKind {
    let _ = (language_id, uri);
    DocKind::Off
}
