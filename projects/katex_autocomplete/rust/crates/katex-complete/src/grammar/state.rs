//! The view of the stack that `check` edits without touching the state, and
//! the value it becomes: an [`Action`].

use katex_catalog::Strictness;

use super::types::{
    Action, Ctx, Expr, Frame, Grammar, GrammarState, MAX_PUSH, Reject, ScriptKind, StateFlags,
};
use super::{ErrorKind, Mode};
use crate::MathMode;

/// Frames a new obligation (group, command, script) may not exceed.
const MAX_DEPTH: usize = 256;
/// What a `{` may use beyond that, so that the innermost argument of a full
/// stack can still be filled.
const HEADROOM: usize = 8;
/// `KaTeX`'s `maxExpand`.
const MAX_EXPAND: u16 = 1000;

/// The stack as it will be: the lowest `keep` frames of the state, then
/// `added[..len]`.
pub(super) struct Tx<'a> {
    base: &'a [Frame],
    grammar: &'a Grammar,
    keep: usize,
    added: [Frame; MAX_PUSH],
    len: usize,
    pub(super) leftright_depth: u16,
    expansions: u16,
    pub(super) flags: StateFlags,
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
        }
    }

    pub(super) fn strictness(&self) -> Strictness {
        self.grammar.strictness
    }

    pub(super) fn math_mode(&self) -> MathMode {
        self.grammar.mode
    }

    pub(super) fn depth(&self) -> usize {
        self.keep + self.len
    }

    /// The frame `below` levels under the top.
    fn peek(&self, below: usize) -> Option<Frame> {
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
        } else if self.len > 0 {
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
