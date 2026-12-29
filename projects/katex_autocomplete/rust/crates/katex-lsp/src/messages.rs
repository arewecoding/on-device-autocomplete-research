//! The English message of each `ErrorKind` (design 9.2).

use katex_complete::ErrorKind;

/// The message for a diagnostic of `kind`; `token` is the region's text at the
/// diagnostic.
///
/// Stub: empty.
pub(crate) fn message(kind: ErrorKind, token: &str) -> String {
    let _ = (kind, token);
    String::new()
}
