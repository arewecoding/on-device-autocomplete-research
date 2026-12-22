//! `apply`: writes what `check` decided.

use super::GrammarState;
use super::types::Action;

/// Performs an action that `check` returned for this state.
pub(super) fn apply(state: &mut GrammarState, action: Action) {
    state.stack.truncate(action.keep);
    let added = action.added.get(..action.len).unwrap_or_default();
    state.stack.extend_from_slice(added);
    state.leftright_depth = action.leftright_depth;
    state.expansions = action.expansions;
    state.flags = action.flags;
}
