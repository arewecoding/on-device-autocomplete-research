//! The grammar state: what may follow the tokens read so far.
//!
//! `check` decides what a terminal does and `apply` writes it, so a refused
//! terminal leaves no trace and `permits` needs no copy of the state.
//! `closers` completes a state, [`analyze`] reads source text with error
//! recovery, and `allowed_next` and [`Vocabulary`] say what may come next.

mod allowed;
mod analyze;
mod apply;
mod args;
mod budget;
mod cd;
mod check;
pub(crate) mod checker;
mod closers;
mod defs;
mod drive;
mod env;
mod expr;
mod infix;
mod leftright;
mod literal;
mod macros;
mod recover;
mod script;
mod state;
mod text;
mod vocab;
// Some frames are declared here for later tasks to build.
#[allow(dead_code)]
mod types;
// The engine (M4) is the user of all of it.
#[allow(dead_code)]
pub(crate) mod view;

use std::sync::Arc;

pub use analyze::{Analysis, AnalysisReport, analyze};
use apply::apply;
use check::check;
pub use drive::{Rejection, feed_source};
pub use types::{
    Allowed, ClassSet, CloserPiece, Closers, Definitions, Diagnostic, ErrorKind, Grammar,
    GrammarOptions, GrammarState, Macro, MacroError, Mode, OpenConstruct, Strictness, TokenClass,
};
use types::{End, Frame, Key, Literal, Phase, Splice};
pub use vocab::{BadToken, BadTokenKind, DenySet, TokenMask, VocabError, Vocabulary};

use crate::MathMode;
use crate::token::Terminal;

impl Grammar {
    /// Compiles the grammar for one math mode, one of `KaTeX`'s `strict`
    /// settings ([`Strictness::default`] is `KaTeX`'s own) and a set of host
    /// macros.
    ///
    /// A host macro works as the same entry of `KaTeX`'s `macros` option. A
    /// definition in the formula replaces it. A macro that does not use its
    /// arguments at most once each and in order is stored, and its use is
    /// refused.
    ///
    /// # Errors
    ///
    /// The first macro that cannot be compiled.
    pub fn new(
        mode: MathMode,
        strictness: Strictness,
        macros: &[Macro],
    ) -> Result<Arc<Self>, MacroError> {
        Self::with_options(
            mode,
            &GrammarOptions {
                strictness,
                macros,
                ..GrammarOptions::default()
            },
        )
    }

    /// The same as [`new`](Self::new), with every setting of the host.
    ///
    /// ```
    /// use katex_complete::MathMode;
    /// use katex_complete::grammar::{Definitions, Grammar, GrammarOptions};
    ///
    /// let options = GrammarOptions {
    ///     definitions: Definitions::Refuse,
    ///     ..GrammarOptions::default()
    /// };
    /// let grammar = Grammar::with_options(MathMode::Inline, &options).unwrap();
    /// let result = grammar.check("\\def\\a{x}", Default::default());
    /// assert!(!result.is_valid());
    /// ```
    ///
    /// # Errors
    ///
    /// The first macro that cannot be compiled.
    pub fn with_options(
        mode: MathMode,
        options: &GrammarOptions<'_>,
    ) -> Result<Arc<Self>, MacroError> {
        Ok(Arc::new(Self {
            mode,
            strictness: options.strictness,
            definitions: options.definitions,
            macros: macros::compile(options.macros, options.strictness)?,
            builtins: macros::builtins(),
        }))
    }

    /// The state before any input.
    #[must_use]
    pub fn start(self: &Arc<Self>) -> GrammarState {
        GrammarState::new(Arc::clone(self))
    }
}

impl GrammarState {
    /// Reads one terminal. A rejected terminal leaves the state unchanged.
    ///
    /// # Errors
    ///
    /// Why the terminal cannot follow.
    pub fn feed(&mut self, terminal: Terminal<'_>) -> Result<(), ErrorKind> {
        let action = check(self, terminal)?;
        apply(self, &action, terminal);
        Ok(())
    }

    /// Whether [`feed`](Self::feed) would accept `terminal`.
    #[must_use]
    pub fn permits(&self, terminal: Terminal<'_>) -> bool {
        check(self, terminal).is_ok()
    }

    /// Text that completes the input (design section 8). It is greedy: each
    /// step takes one canonical token, or a few, for the innermost open
    /// construct.
    ///
    /// The state does not know how the text before it ends. A caller whose
    /// text ends in a control word must put a space before a suffix that
    /// starts with a letter; [`Analysis::closers`] does.
    #[must_use]
    pub fn closers(&self) -> Closers {
        closers::closers(self)
    }

    /// The text of the first step of [`closers`](Self::closers), at the cost
    /// of that step alone.
    pub(crate) fn first_closer(&self) -> Option<String> {
        closers::first_closer(self)
    }

    /// Whether the input is complete as it is.
    #[must_use]
    pub fn is_complete(&self) -> bool {
        check::is_complete(self)
    }

    /// Whether `%` is a literal character in the next token; pass it to
    /// [`next_token`](crate::next_token). It is in a URL argument, and inside
    /// the braces or brackets of a raw one, outside every scanned argument.
    #[must_use]
    pub fn lex_mode(&self) -> bool {
        // The arguments of a macro are read before the macro is run.
        if self.splice_len > 0 {
            return false;
        }
        // `KaTeX` looks for the start of a raw argument while `%` is still a
        // comment, but not for that of a URL.
        let url = |call| {
            matches!(
                args::slot(call, self.mode()),
                Some((args::Slot::Url, false))
            )
        };
        let literal = match self.stack.as_slice() {
            [.., Frame::Call(call), Frame::Literal(literal)] => match literal {
                Literal::Verbatim(verbatim) => verbatim.in_braces() || url(*call),
                Literal::HtmlData(data) => data.in_braces(),
                Literal::Include(options) => options.in_brackets(),
                _ => false,
            },
            [.., Frame::Call(call)] => url(*call),
            _ => false,
        };
        literal
            && self
                .stack
                .iter()
                .rev()
                .find_map(|frame| match frame {
                    Frame::Expr(e) => Some(!e.ctx.has(types::Ctx::SCANNED)),
                    _ => None,
                })
                .unwrap_or(false)
    }

    /// The mode the next token is read in.
    #[must_use]
    pub fn mode(&self) -> Mode {
        let mode = self
            .stack
            .iter()
            .rev()
            .find_map(|frame| match frame {
                Frame::Expr(e) => Some(e.mode),
                _ => None,
            })
            .unwrap_or_default();
        match self.stack.last() {
            Some(&Frame::Call(call)) => match args::slot(call, mode) {
                Some((args::Slot::Scanned(inner), _)) => inner,
                _ => mode,
            },
            _ => mode,
        }
    }

    /// The unfinished constructs, innermost first. An argument counts as part
    /// of its command.
    pub fn open_constructs(&self) -> impl Iterator<Item = OpenConstruct> {
        let frames = self.stack.iter().enumerate().rev();
        let mut calls = self.splices().iter().rev().peekable();
        // A call of a macro stands between the list its argument is read in
        // and what the argument has opened.
        let mut items = Vec::new();
        for (index, frame) in frames {
            while let Some(call) = calls.next_if(|call| {
                let read = matches!(call.phase, Phase::Braced | Phase::Delimited);
                !read || usize::from(call.floor) > index
            }) {
                items.push(self.open_call(call));
            }
            items.extend(Self::open_frame(frame));
        }
        items.extend(calls.map(|call| self.open_call(call)));
        items.into_iter()
    }

    fn open_call(&self, call: &Splice) -> OpenConstruct {
        let command = self
            .binding(call.definition)
            .map(|binding| match &binding.key {
                Key::Name(name) => name.to_string(),
                Key::Char(c) => c.to_string(),
            });
        OpenConstruct {
            command,
            argument: Some(call.param),
            row: None,
            column: None,
        }
    }

    fn open_frame(frame: &Frame) -> Option<OpenConstruct> {
        let (mut row, mut column) = (None, None);
        let (command, argument) = match *frame {
            Frame::Call(call) => (
                args::callee(call).map(|id| id.command().name),
                Some(call.next_arg),
            ),
            Frame::Script(types::ScriptKind::Sup) => (Some("^"), None),
            Frame::Script(types::ScriptKind::Sub) => (Some("_"), None),
            Frame::Expr(e) => match e.end {
                End::Group { .. } => (None, None),
                End::SemiSimple => (Some("\\begingroup"), None),
                End::LeftRight { .. } => (Some("\\left"), None),
                End::Dollar => (Some("$"), None),
                End::Paren => (Some("\\("), None),
                End::CdLabel { .. } => (Some("@"), None),
                End::Cell(cell) => {
                    row = Some(u32::from(cell.row));
                    column = Some(cell.col);
                    (env::environment(cell.env).map(|e| e.name), None)
                }
                End::Eof | End::Argument | End::Bracket(_) => return None,
            },
            Frame::Def(def) => (Some(defs::command(def.kind)), None),
            Frame::Literal(_) => return None,
        };
        Some(OpenConstruct {
            command: command.map(str::to_owned),
            argument,
            row,
            column,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{ClassSet, Grammar, Mode, Strictness, TokenClass, feed_source};
    use crate::{MathMode, Terminal};

    /// Reading a token looks through the definitions, so defining a name again
    /// must not add one.
    #[test]
    fn a_name_defined_again_keeps_one_binding() {
        let grammar = Grammar::new(MathMode::Display, Strictness::Default, &[])
            .unwrap_or_else(|e| panic!("{e:?}"));
        for (unit, kept) in [
            ("\\def\\a{x}", 1),
            ("\\let\\a=x ", 1),
            ("\\gdef\\a{x}", 1),
            // One for each group that is open.
            ("\\def\\a{x}{", 3),
        ] {
            let mut state = grammar.start();
            let source = unit.repeat(3);
            assert!(feed_source(&mut state, &source).is_ok(), "{source}");
            assert_eq!(state.defs.as_ref().map_or(0, |d| d.len()), kept, "{source}");
        }
    }

    #[test]
    fn a_refused_terminal_changes_nothing() {
        let grammar = Grammar::new(MathMode::Inline, Strictness::Default, &[])
            .unwrap_or_else(|e| panic!("{e:?}"));
        let start = grammar.start();
        let mut state = start.clone();
        assert!(!state.permits(Terminal::EndGroup));
        assert!(state.feed(Terminal::EndGroup).is_err());
        assert_eq!(state, start);
        assert!(state.is_complete());
        assert_eq!(state.mode(), Mode::Math);
    }

    /// What the engine asks instead of all the closers.
    #[test]
    fn the_first_closer_is_the_first_step_of_the_closers() {
        let grammar = Grammar::new(MathMode::Display, Strictness::Default, &[])
            .unwrap_or_else(|e| panic!("{e:?}"));
        for source in [
            "",
            "x",
            "{[",
            "x^",
            "\\frac{a}",
            "\\sqrt[",
            "\\left",
            "\\left(",
            "\\left\\lVert [",
            "\\begin{matrix} \\left(",
            "\\begin{matrix}\\begin{aligned}",
            "a % b",
            "\\verb|x",
            "\\verb",
            "\\def\\a",
            "\\begin{CD} @>",
            "\\text{$x",
            "\\begingroup \\big",
        ] {
            let mut state = grammar.start();
            assert!(feed_source(&mut state, source).is_ok(), "{source}");
            let first = state.closers().steps.into_iter().next().map(|s| s.text);
            assert_eq!(state.first_closer(), first, "{source}");
        }
    }

    /// A space that is absorbed need not be fed.
    #[test]
    fn an_absorbed_space_changes_nothing() {
        let grammar = Grammar::new(MathMode::Inline, Strictness::Default, &[])
            .unwrap_or_else(|e| panic!("{e:?}"));
        for source in ["\\alpha", "\\frac", "{\\left", "a ", "a", "{a}", "% a\n"] {
            let mut state = grammar.start();
            assert!(feed_source(&mut state, source).is_ok(), "{source}");
            if state.absorbs_space() {
                let mut fed = state.clone();
                assert!(fed.feed(Terminal::Space).is_ok(), "{source}");
                assert_eq!(fed, state, "{source}");
            }
        }
    }

    #[test]
    fn class_sets() {
        let mut set = ClassSet::default();
        assert!(set.is_empty());
        set.insert(TokenClass::OpenBrace);
        set.insert(TokenClass::EndOfInput);
        assert!(set.contains(TokenClass::OpenBrace));
        assert!(set.contains(TokenClass::EndOfInput));
        assert!(!set.contains(TokenClass::Sup));
    }
}
