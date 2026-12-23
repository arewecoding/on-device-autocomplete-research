//! Error tolerance (design section 6): a terminal that `check` refuses is
//! recorded, and reading goes on after it.

use super::args;
use super::literal::Automaton;
use super::state::Tx;
use super::types::{Diagnostic, End, Frame, Literal, StateFlags};
use super::{ErrorKind, GrammarState, apply::apply, env};
use crate::{Span, Terminal};

/// Reads terminals and collects what is wrong with them.
pub(super) struct Recovery {
    pub(super) state: GrammarState,
    /// With spans in bytes.
    pub(super) diagnostics: Vec<Diagnostic>,
    /// The rest of a wrong environment name is being passed over.
    skipping: Option<Skip>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Skip {
    Begin,
    End,
}

impl Recovery {
    pub(super) fn new(state: GrammarState) -> Self {
        Self {
            state,
            diagnostics: Vec::new(),
            skipping: None,
        }
    }

    /// Whether the rest of a wrong `\begin` name is being passed over.
    pub(super) fn skipping_begin(&self) -> bool {
        self.skipping == Some(Skip::Begin)
    }

    pub(super) fn report(&mut self, span: Span, kind: ErrorKind) {
        self.diagnostics.push(Diagnostic {
            span,
            kind,
            opener: None,
        });
    }

    /// Reads one terminal of the input.
    pub(super) fn feed(&mut self, terminal: Terminal<'_>, span: Span) {
        if let Some(skip) = self.skipping {
            if terminal == Terminal::EndGroup {
                self.skipping = None;
                if skip == Skip::End {
                    self.close_environment();
                }
            }
            return;
        }
        let Err(kind) = self.state.feed(terminal) else {
            return;
        };
        // What follows a `\verb` that stayed open is read as usual.
        if self.state.open_verb.take().is_some() {
            self.report(span, ErrorKind::UnterminatedVerb);
            self.feed(terminal, span);
            return;
        }
        // The arguments of a macro are not taken apart.
        if self.state.splice_len > 0 {
            self.report(span, kind);
            return;
        }
        if let Some(matching) = closer(terminal) {
            self.close(terminal, span, kind, matching);
            return;
        }
        match self.state.stack.last() {
            Some(Frame::Literal(Literal::Begin(name))) if !name.accepting() => {
                self.report(span, kind);
                self.drop_frame();
                if terminal != Terminal::EndGroup {
                    self.skipping = Some(Skip::Begin);
                }
            }
            Some(Frame::Literal(Literal::End(_))) => {
                self.report(span, ErrorKind::EnvironmentMismatch);
                if terminal == Terminal::EndGroup {
                    self.close_environment();
                } else {
                    self.skipping = Some(Skip::End);
                }
            }
            Some(Frame::Expr(_)) | None => self.report(span, kind),
            Some(_) => {
                self.report(span, ErrorKind::MissingArgument);
                self.drop_frame();
                if let Err(again) = self.state.feed(terminal) {
                    self.report(span, again);
                }
            }
        }
    }

    /// A refused closer ends what it matches, or is passed over.
    fn close(
        &mut self,
        terminal: Terminal<'_>,
        span: Span,
        kind: ErrorKind,
        matching: fn(End) -> bool,
    ) {
        let found = self
            .state
            .stack
            .iter()
            .rposition(|frame| matches!(frame, Frame::Expr(e) if matching(e.end)));
        match found {
            Some(index) if index + 1 < self.state.stack.len() => {
                while self.state.stack.len() > index + 1 {
                    let abandoned = match self.state.stack.last() {
                        Some(Frame::Expr(_)) => ErrorKind::UnmatchedCloser,
                        _ => ErrorKind::MissingArgument,
                    };
                    self.report(span, abandoned);
                    self.drop_frame();
                }
                if let Err(again) = self.state.feed(terminal) {
                    self.report(span, again);
                }
            }
            _ => self.report(span, kind),
        }
    }

    /// Ends the environment whose `\end` named another one.
    fn close_environment(&mut self) {
        if !matches!(
            self.state.stack.last(),
            Some(Frame::Literal(Literal::End(_)))
        ) {
            return;
        }
        let mut tx = Tx::new(&self.state);
        env::close(&mut tx);
        let action = tx.finish();
        apply(&mut self.state, &action, Terminal::Space);
    }

    /// Removes the frame on top, with what it counts.
    fn drop_frame(&mut self) {
        let state = &mut self.state;
        if state.stack.len() <= 1 {
            return;
        }
        let dropped = state.stack.pop();
        let left = match dropped {
            Some(Frame::Def(_)) => {
                state.pending = None;
                false
            }
            Some(Frame::Expr(e)) => match e.end {
                End::LeftRight { .. } => true,
                // The body of `\Bra` and its kin is inside `\left ... \right`.
                End::Argument => matches!(state.stack.last(), Some(&Frame::Call(call))
                if args::callee(call).is_some_and(|id| {
                    id.command().facts.body == katex_catalog::BodyKind::Delimited
                })),
                _ => false,
            },
            _ => false,
        };
        if left {
            state.leftright_depth = state.leftright_depth.saturating_sub(1);
        }
        state.flags.0 &= !(StateFlags::AFTER_CR | StateFlags::AFTER_DOTS);
        let depth = state.stack.len();
        if let Some(defs) = &mut state.defs {
            if defs.iter().any(|b| usize::from(b.depth) >= depth) {
                std::sync::Arc::make_mut(defs).retain(|b| usize::from(b.depth) < depth);
            }
        }
        state.defs = state.defs.take().filter(|d| !d.is_empty());
    }
}

/// What a closing terminal can end.
fn closer(terminal: Terminal<'_>) -> Option<fn(End) -> bool> {
    let name = match terminal {
        Terminal::EndGroup => {
            return Some(|end| matches!(end, End::Group { .. } | End::Argument));
        }
        Terminal::Char { c: '$', marks: "" } => return Some(|end| end == End::Dollar),
        Terminal::Command(id) => id.command().name,
        Terminal::Name(name) => name,
        _ => return None,
    };
    Some(match name {
        "\\egroup" => |end| matches!(end, End::Group { .. }),
        "\\end" => |end| matches!(end, End::Cell(_)),
        "\\right" => |end| matches!(end, End::LeftRight { .. }),
        "\\)" => |end| end == End::Paren,
        "\\endgroup" => |end| end == End::SemiSimple,
        _ => return None,
    })
}
