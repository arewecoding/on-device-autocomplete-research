//! `apply`: writes what `check` decided.

use std::sync::Arc;

use super::types::{Action, Binding};
use super::{GrammarState, defs};
use crate::Terminal;

/// Performs an action that `check` returned for this state and terminal.
pub(super) fn apply(state: &mut GrammarState, action: &Action, terminal: Terminal<'_>) {
    state.stack.truncate(action.keep);
    let added = action.added.get(..action.len).unwrap_or_default();
    state.stack.extend_from_slice(added);
    state.leftright_depth = action.leftright_depth;
    state.expansions = action.expansions;
    state.flags = action.flags;
    state.open_verb = action.open_verb;
    // An open `\verb` was read as a closed one.
    let terminal = match terminal {
        Terminal::OpenVerb { drawable, .. } => Terminal::Verb {
            terminated: true,
            drawable,
        },
        other => other,
    };
    state.splices = action.splices;
    state.splice_len = action.splice_len;
    let ends = |b: &Binding| b.depth >= action.scope_end;
    if state.defs.as_ref().is_some_and(|d| d.iter().any(ends)) {
        if let Some(defs) = state.defs.as_mut() {
            Arc::make_mut(defs).retain(|b| !ends(b));
        }
        state.defs = state.defs.take().filter(|d| !d.is_empty());
    }
    defs::record(state, action.record, terminal);
}
