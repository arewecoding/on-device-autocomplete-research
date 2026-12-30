//! Feeding source text: lex, resolve, feed. Tests use it, and `analyze` (T8)
//! will build on it.

use super::{ErrorKind, GrammarState};
use crate::{Span, next_token};

/// The first token of a source that the state refuses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Rejection {
    /// Where the token is in the source.
    pub span: Span,
    /// Why it cannot follow.
    pub kind: ErrorKind,
}

/// Feeds every token of `source` to `state`, stopping at the first one that is
/// refused. The state then holds everything before that token.
///
/// # Errors
///
/// The first refused token.
pub fn feed_source(state: &mut GrammarState, source: &str) -> Result<(), Rejection> {
    let mut at = 0;
    while let Some(token) = next_token(source, at, state.lex_mode()) {
        state.feed(token.terminal()).map_err(|kind| Rejection {
            span: token.span,
            kind,
        })?;
        at = token.span.end as usize;
    }
    Ok(())
}
