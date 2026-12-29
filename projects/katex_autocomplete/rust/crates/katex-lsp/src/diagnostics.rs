//! The diagnostics pass, its cache and the publish (design 9).

use std::collections::HashMap;

use katex_complete::{Diagnostic as EngineDiagnostic, MathMode};
use lsp_server::Notification;

use crate::capabilities::ClientCapabilities;
use crate::document::Document;
use crate::log::Logger;
use crate::protocol::{Diagnostic, PublishDiagnosticsParams};

/// At most this many diagnostics for one document.
pub(crate) const MAX_DIAGNOSTICS: usize = 1000;

/// The first engine diagnostic of each formula of the last pass, by mode and
/// text. `None` inside: the formula is valid, or its check panicked.
#[derive(Default)]
pub(crate) struct Cache {
    results: HashMap<(MathMode, String), Option<EngineDiagnostic>>,
}

/// The diagnostics of `document`'s current text; updates its cache. Whether
/// diagnostics are enabled is the caller's matter.
///
/// Stub: none.
pub(crate) fn pass(
    document: &mut Document,
    client: &ClientCapabilities,
    logger: &Logger,
) -> Vec<Diagnostic> {
    let _ = (&document.cache.results, client, logger);
    Vec::new()
}

/// The `textDocument/publishDiagnostics` notification. `version` is `None`
/// only after `didClose`.
pub(crate) fn publish(
    uri: &str,
    version: Option<i32>,
    diagnostics: Vec<Diagnostic>,
) -> Notification {
    Notification::new(
        "textDocument/publishDiagnostics".to_owned(),
        PublishDiagnosticsParams {
            uri: uri.to_owned(),
            version,
            diagnostics,
        },
    )
}
