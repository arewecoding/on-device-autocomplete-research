//! A completion request, the engine and the `CompletionList` (design 8).

use crate::capabilities::ClientCapabilities;
use crate::config::Settings;
use crate::document::Document;
use crate::log::Logger;
use crate::protocol::{CompletionList, CompletionParams};

/// The answer for `document`, which is the one `params` names. `None` is
/// `null`: the cursor is not in math.
///
/// Stub: `None`.
pub(crate) fn complete(
    document: &Document,
    params: &CompletionParams,
    client: &ClientCapabilities,
    settings: &Settings,
    logger: &Logger,
) -> Option<CompletionList> {
    let _ = (document, params, client, settings, logger);
    None
}
