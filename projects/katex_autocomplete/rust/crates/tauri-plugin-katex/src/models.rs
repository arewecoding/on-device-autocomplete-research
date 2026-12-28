//! The requests of the commands.
//!
//! They differ from the library's own request types in two ways: positions are
//! UTF-16 code units unless the request says otherwise, and an unknown field is
//! refused.

use katex_complete::{
    AnalyzeRequest, CheckRequest, CompletionRequest, Macro, MathMode, PositionEncoding, Span,
    TriggerKind,
};
use serde::Deserialize;

/// How many candidates are returned if the request does not say.
const DEFAULT_CANDIDATES: usize = 5;

/// The most candidates a request can get.
const MAX_CANDIDATES: usize = 50;

/// The encoding of a JavaScript string.
fn utf16() -> PositionEncoding {
    PositionEncoding::Utf16
}

fn default_candidates() -> usize {
    DEFAULT_CANDIDATES
}

/// The request of `complete`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Complete {
    source: String,
    selection: Span,
    #[serde(default = "utf16")]
    encoding: PositionEncoding,
    #[serde(default)]
    mode: MathMode,
    #[serde(default)]
    trigger: TriggerKind,
    #[serde(default = "default_candidates")]
    max_candidates: usize,
    #[serde(default)]
    macros: Vec<Macro>,
}

impl From<Complete> for CompletionRequest<'static> {
    fn from(request: Complete) -> Self {
        // The cursor that `new` takes is replaced by the selection.
        CompletionRequest::new(request.source, 0)
            .with_selection(request.selection)
            .with_encoding(request.encoding)
            .with_mode(request.mode)
            .with_trigger(request.trigger)
            .with_max_candidates(request.max_candidates.min(MAX_CANDIDATES))
            .with_macros(request.macros)
    }
}

/// The request of `analyze`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Analyze {
    source: String,
    cursor: u32,
    #[serde(default = "utf16")]
    encoding: PositionEncoding,
    #[serde(default)]
    mode: MathMode,
    #[serde(default)]
    macros: Vec<Macro>,
}

impl From<Analyze> for AnalyzeRequest<'static> {
    fn from(request: Analyze) -> Self {
        // Past the end of any source is the end.
        let cursor = usize::try_from(request.cursor).unwrap_or(usize::MAX);
        AnalyzeRequest::new(request.source, cursor)
            .with_encoding(request.encoding)
            .with_mode(request.mode)
            .with_macros(request.macros)
    }
}

/// The request of `check`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Check {
    source: String,
    #[serde(default = "utf16")]
    encoding: PositionEncoding,
    #[serde(default)]
    mode: MathMode,
    #[serde(default)]
    macros: Vec<Macro>,
}

impl From<Check> for CheckRequest<'static> {
    fn from(request: Check) -> Self {
        CheckRequest::new(request.source)
            .with_encoding(request.encoding)
            .with_mode(request.mode)
            .with_macros(request.macros)
    }
}
