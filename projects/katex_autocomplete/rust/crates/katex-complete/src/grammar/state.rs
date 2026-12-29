//! The view of the stack that `check` edits without touching the state, and
//! the value it becomes: an [`Action`].

use katex_catalog::Strictness;

use super::types::{
    Action, Binding, Ctx, Expr, Frame, Grammar, GrammarState, MAX_PUSH, MAX_SPLICES, Pending,
    Record, Reject, ScriptKind, Splice, StateFlags,
};
use super::{Definitions, ErrorKind, Mode};
use crate::MathMode;

/// Frames a new obligation (group, command, script) may not exceed.
const MAX_DEPTH: usize = 256;
/// What a `{` may use beyond that, so that the innermost argument of a full
/// stack can still be filled.
const HEADROOM: usize = 8;
/// `KaTeX`'s `maxExpand`.
pub(super) const MAX_EXPAND: u16 = 1000;

/// The stack as it will be: the lowest `keep` frames of the state, then
/// `added[..len]`.
#[derive(Clone, Copy)]
pub(super) struct Tx<'a> {
    base: &'a [Frame],
    grammar: &'a Grammar,
    keep: usize,
    added: [Frame; MAX_PUSH],
    len: usize,
    pub(super) leftright_depth: u16,
    pub(super) expansions: u16,
    pub(super) flags: StateFlags,
    /// The definitions made before this terminal.
    pub(super) defs: &'a [Binding],
    pub(super) pending: Option<&'a Pending>,
    splices: [Splice; MAX_SPLICES],
    pub(super) splice_len: u8,
    /// Calls below this one do not read the token at hand.
    pub(super) level: u8,
    /// How deep the token at hand is spliced, and how many have been.
    pub(super) nesting: u8,
    pub(super) spliced: u16,
    /// While a body or an alias is read, the depth of the stack where it
    /// began; zero for a token of the input.
    pub(super) body_floor: usize,
    /// The token at hand has been paid for by a walker.
    pub(super) walked: bool,
    pub(super) scope_end: u16,
    pub(super) record: Record,
}

impl<'a> Tx<'a> {
    pub(super) fn new(state: &'a GrammarState) -> Self {
        Self {
            base: &state.stack,
            grammar: &state.grammar,
            keep: state.stack.len(),
            added: [Frame::Script(ScriptKind::Sup); MAX_PUSH],
            len: 0,
            leftright_depth: state.leftright_depth,
            expansions: state.expansions,
            flags: state.flags,
            defs: state.defs.as_deref().map_or(&[], Vec::as_slice),
            pending: state.pending.as_deref(),
            splices: state.splices,
            splice_len: state.splice_len,
            level: 0,
            nesting: 0,
            spliced: 0,
            body_floor: 0,
            walked: false,
            scope_end: u16::MAX,
            record: Record::Nothing,
        }
    }

    pub(super) fn finish(&self) -> Action {
        Action {
            keep: self.keep,
            added: self.added,
            len: self.len,
            leftright_depth: self.leftright_depth,
            expansions: self.expansions,
            flags: self.flags,
            open_verb: None,
            splices: self.splices,
            splice_len: self.splice_len,
            scope_end: self.scope_end,
            record: self.record,
        }
    }

    pub(super) fn host(&self) -> &'a [Binding] {
        &self.grammar.macros
    }

    pub(super) fn host_binding(&self, index: u16) -> Option<&'a Binding> {
        self.grammar.host_binding(index)
    }

    pub(super) fn splices(&self) -> &[Splice] {
        self.splices
            .get(..usize::from(self.splice_len))
            .unwrap_or_default()
    }

    pub(super) fn splice(&self, index: u8) -> Splice {
        self.splices
            .get(usize::from(index))
            .copied()
            .unwrap_or_default()
    }

    pub(super) fn set_splice(&mut self, index: u8, splice: Splice) {
        if let Some(slot) = self.splices.get_mut(usize::from(index)) {
            *slot = splice;
        }
    }

    pub(super) fn push_splice(&mut self, splice: Splice) -> Result<(), Reject> {
        if usize::from(self.splice_len) >= MAX_SPLICES {
            return Err(ErrorKind::TooDeep);
        }
        self.set_splice(self.splice_len, splice);
        self.splice_len += 1;
        Ok(())
    }

    /// Ends the definitions that are local to the list on top.
    pub(super) fn end_scope(&mut self) {
        let top = u16::try_from(self.depth().saturating_sub(1)).unwrap_or(u16::MAX);
        self.scope_end = self.scope_end.min(top);
    }

    pub(super) fn strictness(&self) -> Strictness {
        self.grammar.strictness
    }

    pub(super) fn definitions(&self) -> Definitions {
        self.grammar.definitions
    }

    pub(super) fn math_mode(&self) -> MathMode {
        self.grammar.mode
    }

    pub(super) fn depth(&self) -> usize {
        self.keep + self.len
    }

    /// The frame `below` levels under the top.
    pub(super) fn peek(&self, below: usize) -> Option<Frame> {
        let index = self.depth().checked_sub(below + 1)?;
        match index.checked_sub(self.keep) {
            Some(added) => self.added.get(added).copied(),
            None => self.base.get(index).copied(),
        }
    }

    /// The frame under the top one.
    pub(super) fn parent(&self) -> Option<Frame> {
        self.peek(1)
    }

    pub(super) fn top(&self) -> Frame {
        // The root is never popped, so there is always a frame.
        self.peek(0).unwrap_or(Frame::Script(ScriptKind::Sup))
    }

    /// The innermost expression.
    pub(super) fn expr(&self) -> Expr {
        let mut below = 0;
        while let Some(frame) = self.peek(below) {
            if let Frame::Expr(expr) = frame {
                return expr;
            }
            below += 1;
        }
        debug_assert!(false, "the root is an expression");
        root()
    }

    pub(super) fn mode(&self) -> Mode {
        self.expr().mode
    }

    pub(super) fn ctx(&self) -> Ctx {
        self.expr().ctx
    }

    /// Replaces the top frame.
    pub(super) fn set_top(&mut self, frame: Frame) {
        if self.len == 0 {
            self.keep = self.keep.saturating_sub(1);
            self.len = 1;
        }
        if let Some(slot) = self.added.get_mut(self.len - 1) {
            *slot = frame;
        }
    }

    /// Removes the top frame. The root stays.
    pub(super) fn pop(&mut self) {
        if self.depth() <= 1 {
            debug_assert!(false, "the root cannot be popped");
            return;
        }
        self.end_scope();
        if self.len > 0 {
            self.len -= 1;
        } else {
            self.keep -= 1;
        }
    }

    fn push_below(&mut self, frame: Frame, limit: usize) -> Result<(), Reject> {
        if self.depth() >= limit {
            return Err(ErrorKind::TooDeep);
        }
        let slot = self.added.get_mut(self.len).ok_or(ErrorKind::TooDeep)?;
        *slot = frame;
        self.len += 1;
        Ok(())
    }

    /// Pushes a frame that adds something to complete.
    pub(super) fn push(&mut self, frame: Frame) -> Result<(), Reject> {
        self.push_below(frame, MAX_DEPTH)
    }

    /// Pushes the frame of an argument that a command on the stack still needs.
    pub(super) fn push_argument(&mut self, frame: Frame) -> Result<(), Reject> {
        self.push_below(frame, MAX_DEPTH + HEADROOM)
    }

    /// Counts macro expansions against `KaTeX`'s budget.
    pub(super) fn expand(&mut self, cost: u16) -> Result<(), Reject> {
        if self.walked {
            return Ok(());
        }
        self.expansions = self.expansions.saturating_add(cost);
        if self.expansions > MAX_EXPAND {
            return Err(ErrorKind::ExpansionLimit);
        }
        Ok(())
    }
}

/// The frame at the bottom of every stack.
pub(super) fn root() -> Expr {
    Expr {
        end: super::types::End::Eof,
        mode: Mode::Math,
        atom: super::types::AtomFlags::default(),
        infix_seen: false,
        ctx: Ctx::default(),
    }
}
