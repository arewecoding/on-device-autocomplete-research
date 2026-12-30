//! What the completion engine asks of the grammar that the public API does not
//! say (`docs/rust-engine-design.md`, section 5): a recovering feed, what the
//! next token is, and the names that the formula defines.

use std::collections::HashSet;
use std::sync::Arc;

use katex_catalog::{Environment, environments};

use super::allowed::{Role, literal_class};
use super::apply::apply;
use super::check::{check, end_literal, push_literal};
use super::literal::Step;
use super::recover::Recovery;
use super::state::{MAX_EXPAND, Tx};
use super::types::{
    Delim, End, EnvId, Frame, Key, Literal, Meaning, ScriptKind, StateFlags, Tok, TokenClass,
};
use super::{Grammar, GrammarState};
use crate::{Terminal, Token, TokenKind, next_token};

/// What [`GrammarState::reading_alike`] may give up, each more than the one
/// before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Alike {
    /// The delimiter of each open `\left`: any text is read alike.
    Delimiters,
    /// And which of the environments that are read by the same rules is open:
    /// for text with no `\end`.
    Names,
    /// And every rule of an open environment but `CD`'s: for text with no
    /// token that [`reads_the_environment`] names.
    Cells,
}

/// Whether what `terminal` does depends on which environment is open: its
/// name, its columns or its rows. `CD` reads its cells in its own way, and is
/// left apart.
pub(crate) fn reads_the_environment(terminal: Terminal<'_>) -> bool {
    match terminal {
        Terminal::Amp => true,
        Terminal::Command(id) => matches!(
            id.command().name,
            "\\end" | "\\\\" | "\\newline" | "\\cr" | "\\hline" | "\\hdashline" | "\\tag"
        ),
        _ => false,
    }
}

/// What reads the next token.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Position {
    /// Text that is taken as it is: a URL, a definition's body and so on.
    Verbatim,
    /// A colour.
    Color,
    /// A size.
    Size,
    /// A number or a digit.
    Number,
    /// The name that a definition gives a meaning.
    DefName,
    /// The delimiter of `\left`, `\big`, `\middle` and their kin.
    Delimiter,
    /// What a `^`, a `_` or a `TeX` primitive takes.
    Operand,
    /// The name of `\begin` or `\end`.
    EnvName,
    /// Math or text: a list, or an argument that is read as one.
    List,
}

/// A name that the formula defines and that a use of is read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct DefinedName<'a> {
    /// The control sequence, with the backslash.
    pub(crate) name: &'a str,
    /// How many arguments it must have.
    pub(crate) parameters: u8,
}

/// Reads source tokens one by one and goes on after errors, as
/// [`analyze`](super::analyze) does.
///
/// Lex each token with [`GrammarState::lex_mode`] of [`state`](Self::state),
/// and leave out a word that is still being typed: the state is then the one
/// before it.
#[derive(Clone)]
pub(crate) struct Reader {
    recovery: Recovery,
    in_comment_or_verb: bool,
}

impl Reader {
    /// A reader that has read nothing.
    pub(crate) fn new(grammar: &Arc<Grammar>) -> Self {
        Self {
            recovery: Recovery::new(grammar.start()),
            in_comment_or_verb: false,
        }
    }

    /// Reads the next token of the source. A refused one is recovered from.
    pub(crate) fn feed(&mut self, token: &Token<'_>) {
        self.in_comment_or_verb = matches!(
            token.kind,
            TokenKind::Comment { terminated: false } | TokenKind::Verb { terminated: false }
        );
        self.recovery.feed(token.terminal(), token.span);
    }

    /// The state after the tokens read.
    pub(crate) fn state(&self) -> &GrammarState {
        &self.recovery.state
    }

    /// Whether no token so far was refused.
    pub(crate) fn is_clean(&self) -> bool {
        self.recovery.diagnostics.is_empty()
    }

    /// Whether a refused command may still take what is typed next, so that
    /// closing a group or an environment could hand it what closes nothing:
    /// no `}` has closed the braces around it. What `KaTeX` makes of such a
    /// command this grammar does not know.
    pub(crate) fn owns_what_follows(&self) -> bool {
        self.recovery.owner.is_some()
    }

    /// Whether the last token is a `%` comment or a `\verb` that has not
    /// ended, so that what is typed next belongs to it. This holds even where
    /// the grammar refused the token, which the state does not show.
    pub(crate) fn in_comment_or_verb(&self) -> bool {
        self.in_comment_or_verb
    }
}

impl GrammarState {
    /// A copy that has read `terminal`, or `None` where it is refused: what
    /// [`feed`](GrammarState::feed) does to a clone, without the cost of one
    /// for a refusal.
    pub(crate) fn fed(&self, terminal: Terminal<'_>) -> Option<Self> {
        let action = check(self, terminal).ok()?;
        // Room for what is pushed, so that the stack is allocated once.
        let mut stack = Vec::with_capacity(self.stack.len() + 8);
        stack.extend_from_slice(&self.stack);
        let mut state = Self {
            stack,
            leftright_depth: self.leftright_depth,
            expansions: self.expansions,
            flags: self.flags,
            open_verb: self.open_verb,
            defs: self.defs.clone(),
            pending: self.pending.clone(),
            splices: self.splices,
            splice_len: self.splice_len,
            grammar: Arc::clone(&self.grammar),
        };
        apply(&mut state, &action, terminal);
        Some(state)
    }

    /// Whether a [`Terminal::Space`] is accepted and changes nothing, as after
    /// a control word.
    pub(crate) fn absorbs_space(&self) -> bool {
        self.flags.has(StateFlags::AFTER_BLANK)
            && !self.flags.has(StateFlags::OPEN_COMMENT)
            && self.open_verb.is_none()
    }

    /// The state once `source` is read from the start with the same grammar,
    /// going on after errors, and whether nothing was refused.
    pub(crate) fn reread(&self, source: &str) -> (Self, bool) {
        let mut reader = Reader::new(&self.grammar);
        let mut at = 0;
        while let Some(token) = next_token(source, at, reader.state().lex_mode()) {
            reader.feed(&token);
            at = token.span.end as usize;
        }
        (reader.state().clone(), reader.is_clean())
    }

    /// A copy with the environments, their columns and the delimiters of each
    /// `\left` that `own` has open in their places. For states that
    /// [`reading_alike`](Self::reading_alike) makes equal, or did up to a
    /// point from which no environment of `own` has been closed.
    pub(crate) fn named_as(&self, own: &Self) -> Self {
        let mut state = self.clone();
        for (frame, own) in state.stack.iter_mut().zip(&own.stack) {
            let (Frame::Expr(expression), Frame::Expr(own)) = (frame, own) else {
                continue;
            };
            match (&mut expression.end, own.end) {
                (End::Cell(cell), End::Cell(own)) => {
                    cell.env = own.env;
                    cell.max_cols = own.max_cols;
                }
                (End::LeftRight { open }, End::LeftRight { open: own }) => *open = own,
                _ => {}
            }
        }
        state
    }

    /// What reads the next token, if it is a control word. A colour, size,
    /// number or environment option that is complete and would end before
    /// one is looked past: after `\char65` a command is read by the list.
    pub(crate) fn position(&self) -> Position {
        let role = match self.released() {
            Some(after) => after.role(),
            None => self.role(),
        };
        let class = match role {
            Role::List => return Position::List,
            Role::Slot(class) => class,
            Role::Literal(literal) => literal_class(literal),
        };
        match class {
            TokenClass::Verbatim => Position::Verbatim,
            TokenClass::ColorChar => Position::Color,
            TokenClass::SizeChar => Position::Size,
            TokenClass::Digit => Position::Number,
            TokenClass::DefName => Position::DefName,
            TokenClass::Delimiter => Position::Delimiter,
            TokenClass::Operand => Position::Operand,
            TokenClass::EnvNameChar => Position::EnvName,
            // An argument that is math or text.
            _ => Position::List,
        }
    }

    /// The state with the literal on top ended, if a control word would end
    /// it.
    fn released(&self) -> Option<Self> {
        let Some(&Frame::Literal(literal)) = self.stack.last() else {
            return None;
        };
        let mut pushed = literal;
        // No literal takes a name, so any will do.
        if push_literal(&mut pushed, Terminal::Name("\\relax")) != Ok(Step::Release) {
            return None;
        }
        let mut tx = Tx::new(self);
        end_literal(&mut tx, literal);
        let action = tx.finish();
        let mut after = self.clone();
        apply(&mut after, &action, Terminal::Space);
        Some(after)
    }

    /// Whether part of a number has been read, so that a digit typed next
    /// belongs to it, as in `\char6`. [`position`](Self::position) is then `List`
    /// if the number could end there, which is right only for a control word
    /// typed next: where no word is replaced, ask this too.
    pub(crate) fn in_number(&self) -> bool {
        matches!(self.stack.last(), Some(Frame::Literal(Literal::Number(_))))
    }

    /// Whether `text` names no macro of the host or of the formula, so that
    /// reading it calls none.
    pub(crate) fn macros_unused_in(&self, text: &str) -> bool {
        let defined = self.defs.iter().flat_map(|defs| defs.iter());
        !self
            .grammar
            .macros
            .iter()
            .chain(&self.grammar.builtins)
            .chain(defined)
            .any(|binding| match &binding.key {
                Key::Name(name) => text.contains(&**name),
                Key::Char(c) => text.contains(*c),
            })
    }

    /// Whether no macro is being called or defined, and none was defined
    /// since `before`.
    pub(crate) fn calls_nothing_since(&self, before: &Self) -> bool {
        let same = match (&self.defs, &before.defs) {
            (None, None) => true,
            (Some(own), Some(old)) => Arc::ptr_eq(own, old),
            _ => false,
        };
        same && self.splice_len == 0 && self.pending.is_none()
    }

    /// Whether [`reading_alike`](Self::reading_alike) and
    /// [`named_as`](Self::named_as) could make this state and `other` equal:
    /// they change no more than what stands in the frames. Asked first, this
    /// spares the copies.
    pub(crate) fn may_read_alike(&self, other: &Self) -> bool {
        self.stack.len() == other.stack.len()
            && self.expansions == other.expansions
            && self.leftright_depth == other.leftright_depth
            && self.flags == other.flags
    }

    /// A state that reads alike, with what only closers and names tell apart
    /// made equal, as far as `alike` lets them: the delimiter of each open
    /// `\left`, and each open environment replaced by the first one that is
    /// read by the same rules, or by the first one there is. Without names the
    /// two read alike only text with no definition, and only up to what
    /// [`Alike`] says. `None` where nothing changes. Only for a state that
    /// [`calls_nothing_since`](Self::calls_nothing_since) and for text that
    /// names no macro, which is what compares these.
    pub(crate) fn reading_alike(&self, alike: Alike) -> Option<Self> {
        let rules = |e: &Environment| {
            let cd = e.name == "CD";
            let equation = e.name.starts_with("equation");
            match alike {
                Alike::Cells => (cd, false, false, false),
                _ => (cd, e.has_cr, e.collects_tags, equation),
            }
        };
        let mut changed: Option<Self> = None;
        for (index, frame) in self.stack.iter().enumerate() {
            let Frame::Expr(mut expression) = *frame else {
                continue;
            };
            match expression.end {
                End::LeftRight { open } if open != Delim::Char('(') => {
                    expression.end = End::LeftRight {
                        open: Delim::Char('('),
                    };
                }
                End::Cell(mut cell) if alike != Alike::Delimiters => {
                    let Some(own) = environments().get(usize::from(cell.env.0)) else {
                        continue;
                    };
                    let first = environments().iter().position(|e| rules(e) == rules(own));
                    let Some(first) = first.and_then(|i| u16::try_from(i).ok()) else {
                        continue;
                    };
                    // Only `&` asks how many columns there may be.
                    let free = alike == Alike::Cells && own.name != "CD";
                    let max_cols = if free { 0 } else { cell.max_cols };
                    if first == cell.env.0 && max_cols == cell.max_cols {
                        continue;
                    }
                    cell.env = EnvId(first);
                    cell.max_cols = max_cols;
                    expression.end = End::Cell(cell);
                }
                _ => continue,
            }
            changed.get_or_insert_with(|| self.clone()).stack[index] = Frame::Expr(expression);
        }
        changed
    }

    /// Whether this state reads as `other` does a text that costs `other`
    /// `more` expansions: they differ at most in the expansions counted, and
    /// neither comes near `KaTeX`'s budget, against which alone the count is
    /// read.
    pub(crate) fn alike_within_budget(&self, other: &Self, more: u16) -> bool {
        let highest = self.expansions.max(other.expansions).saturating_add(more);
        highest <= MAX_EXPAND / 2 && {
            let mut counted = self.clone();
            counted.expansions = other.expansions;
            counted == *other
        }
    }

    /// The expansions counted against `KaTeX`'s budget so far.
    pub(crate) fn expansions(&self) -> u16 {
        self.expansions
    }

    /// The `^` or `_` that waits for its operand.
    pub(crate) fn pending_script(&self) -> Option<char> {
        match self.stack.last() {
            Some(Frame::Script(ScriptKind::Sup)) => Some('^'),
            Some(Frame::Script(ScriptKind::Sub)) => Some('_'),
            _ => None,
        }
    }

    /// The names defined in the formula that are in scope, the latest
    /// definition first. Host macros and redefined characters are not among
    /// them, nor are definitions that the grammar marks unusable. A listed
    /// name may still be refused where it is used (its body is not looked
    /// into), so validate a use before offering it.
    pub(crate) fn defined_names(&self) -> Vec<DefinedName<'_>> {
        let defs = self.defs.as_deref().map_or(&[][..], Vec::as_slice);
        let mut seen = HashSet::new();
        let mut names = Vec::new();
        for binding in defs.iter().rev() {
            let Key::Name(name) = &binding.key else {
                continue;
            };
            // An older definition is hidden, whether this one is usable or
            // not.
            if !seen.insert(&**name) {
                continue;
            }
            let parameters = match &binding.meaning {
                Meaning::Macro(definition) if definition.usable => definition.params,
                Meaning::Alias {
                    target: Tok::Command(id),
                    ..
                } => {
                    let command = id.command();
                    let optional = usize::from(command.optional_args);
                    let required = super::args::count(command).saturating_sub(optional);
                    u8::try_from(required).unwrap_or(u8::MAX)
                }
                Meaning::Alias { .. } => 0,
                Meaning::Macro(_) | Meaning::Unusable => continue,
            };
            names.push(DefinedName { name, parameters });
        }
        names
    }
}

#[cfg(test)]
mod tests {
    use super::{Alike, DefinedName, Position, Reader, reads_the_environment};
    use crate::grammar::{Grammar, Macro, Strictness};
    use crate::{MathMode, Terminal, next_token};

    fn read_with(source: &str, mode: MathMode, macros: &[Macro]) -> Reader {
        let grammar =
            Grammar::new(mode, Strictness::Default, macros).unwrap_or_else(|e| panic!("{e:?}"));
        let mut reader = Reader::new(&grammar);
        let mut at = 0;
        while let Some(token) = next_token(source, at, reader.state().lex_mode()) {
            reader.feed(&token);
            at = token.span.end as usize;
        }
        reader
    }

    fn read(source: &str) -> Reader {
        read_with(source, MathMode::Inline, &[])
    }

    #[track_caller]
    fn assert_position(position: Position, sources: &[&str]) {
        for source in sources {
            let reader = read(source);
            assert_eq!(reader.state().position(), position, "{source}");
            assert!(!reader.in_comment_or_verb(), "{source}");
        }
    }

    #[test]
    fn gate_in_a_comment() {
        for source in ["%", "x % \\al", "\\frac{a}{% \\al", "\\url{x} %"] {
            assert!(read(source).in_comment_or_verb(), "{source}");
        }
        // It has ended, or `%` is a character here.
        for source in ["x % a\n", "x \\% \\al", "\\url{a%b"] {
            assert!(!read(source).in_comment_or_verb(), "{source}");
        }
    }

    #[test]
    fn gate_in_an_open_verb() {
        for source in [
            "\\verb",
            "\\verb|",
            "\\verb|\\al",
            "\\verb*+a",
            "\\text{\\verb|\\al",
            // Refused here, and still what the cursor is in.
            "x^\\verb|\\al",
            "\\color{\\verb|\\al",
        ] {
            assert!(read(source).in_comment_or_verb(), "{source}");
        }
        for source in ["\\verb|a|", "\\verb|a| \\al", "\\verb|a\n"] {
            assert!(!read(source).in_comment_or_verb(), "{source}");
        }
    }

    #[test]
    fn gate_in_verbatim_text() {
        assert_position(
            Position::Verbatim,
            &[
                "\\url",
                "\\url{",
                "\\url{a%b",
                "\\href{",
                "\\includegraphics{",
                "\\htmlData{",
                "\\def\\a{",
                "\\def\\a{x + ",
                "\\begin{array}{",
                // What was refused is still inside the argument.
                "\\url{a}{b} \\url{",
            ],
        );
    }

    #[test]
    fn gate_in_a_colour() {
        assert_position(
            Position::Color,
            &[
                "\\color",
                "\\color{",
                "\\color{re",
                "\\textcolor{",
                "\\colorbox{",
                "\\fcolorbox{red}{",
                // A wrong one is passed over to its brace.
                "\\color{1!",
            ],
        );
    }

    #[test]
    fn gate_in_a_size() {
        assert_position(
            Position::Size,
            &[
                "\\kern",
                "\\kern1",
                "\\hspace{",
                "\\hspace{1e",
                "\\rule{",
                "\\rule{1em}{",
                "\\\\[",
                "a \\\\[1",
            ],
        );
    }

    #[test]
    fn gate_in_a_number() {
        assert_position(
            Position::Number,
            &["\\char", "\\char\"", "\\char`", "\\newcommand\\a["],
        );
    }

    #[test]
    fn gate_at_a_definitions_name() {
        assert_position(
            Position::DefName,
            &[
                "\\def",
                "\\gdef ",
                "\\let",
                "\\global",
                "\\newcommand",
                "\\newcommand{",
                "\\renewcommand{",
            ],
        );
    }

    #[test]
    fn positions_that_the_gate_leaves_open() {
        assert_position(
            Position::List,
            &[
                "",
                "x + ",
                "\\frac{",
                "\\text{",
                "\\sqrt[",
                "\\begin{aligned} a &",
                "\\url{a} ",
                "\\color{red}",
                "\\kern1em ",
                "a \\\\ ",
                "\\def\\a{x} ",
            ],
        );
        assert_position(
            Position::Delimiter,
            &["\\left", "\\left ", "\\big", "\\left( x \\middle"],
        );
        assert_position(Position::Operand, &["x^", "x_ ", "\\sum^"]);
        assert_position(
            Position::EnvName,
            &["\\begin", "\\begin{", "\\begin{matrix} \\end{"],
        );
    }

    /// A control word ends what is complete, so it is not read by it.
    #[test]
    fn a_complete_literal_is_looked_past() {
        assert_position(
            Position::List,
            &[
                "\\char65",
                "{\\char\"41",
                "\\begin{matrix*}",
                "\\begin{pmatrix*} ",
            ],
        );
        // Looking does not change the state.
        let reader = read("\\char65");
        let before = reader.state().clone();
        let _ = before.position();
        assert_eq!(&before, reader.state());
    }

    /// `position` looks past a number for the sake of a control word; with
    /// no word typed, a digit would still belong to it.
    #[test]
    fn an_unfinished_number_is_told_apart() {
        for source in [
            "\\char\"",
            "\\char`",
            "\\char6",
            "\\char65",
            "{\\char\"4",
            "\\char'1",
        ] {
            assert!(read(source).state().in_number(), "{source}");
        }
        // It has ended, or it is something else that is complete.
        for source in [
            "",
            "\\char65 ",
            "\\char`a",
            "\\char65\\relax",
            "\\kern1em",
            "\\begin{matrix*}",
            "a \\\\",
        ] {
            assert!(!read(source).state().in_number(), "{source}");
        }
    }

    #[test]
    fn a_pending_script() {
        for (source, script) in [
            ("x^", Some('^')),
            ("x_ ", Some('_')),
            ("x^{", None),
            ("x^2", None),
            ("\\left", None),
        ] {
            assert_eq!(read(source).state().pending_script(), script, "{source}");
        }
    }

    fn names(source: &str) -> Vec<(String, u8)> {
        read_with(source, MathMode::Display, &[])
            .state()
            .defined_names()
            .iter()
            .map(|d| (d.name.to_owned(), d.parameters))
            .collect()
    }

    fn owned(expected: &[(&str, u8)]) -> Vec<(String, u8)> {
        expected
            .iter()
            .map(|&(name, n)| (name.to_owned(), n))
            .collect()
    }

    #[test]
    fn defined_names_have_their_parameter_counts() {
        assert_eq!(names("x"), []);
        assert_eq!(
            names("\\def\\a{x}\\def\\b#1#2{#1#2}\\newcommand{\\cc}[1]{#1}"),
            owned(&[("\\cc", 1), ("\\b", 2), ("\\a", 0)])
        );
        // A copy takes what its original must have.
        assert_eq!(
            names("\\let\\f=\\frac \\let\\s=\\sqrt \\let\\x=x "),
            owned(&[("\\x", 0), ("\\s", 1), ("\\f", 2)])
        );
    }

    #[test]
    fn defined_names_follow_scope() {
        // The latest one counts.
        assert_eq!(names("\\def\\a{x}{\\def\\a#1{#1}"), owned(&[("\\a", 1)]));
        assert_eq!(names("\\def\\a{x}{\\def\\a#1{#1}}"), owned(&[("\\a", 0)]));
        assert_eq!(names("{\\def\\a{x}}"), []);
        assert_eq!(names("{\\gdef\\a{x}}"), owned(&[("\\a", 0)]));
        // A definition that is not finished defines nothing.
        assert_eq!(names("\\def\\a{x"), []);
    }

    /// The body is not looked into: the validator has to try a use.
    #[test]
    fn a_listed_name_may_be_refused_where_it_is_used() {
        let reader = read("\\def\\a{\\foo}");
        assert_eq!(reader.state().defined_names().len(), 1);
        let mut state = reader.state().clone();
        assert!(state.feed(Terminal::Name("\\a")).is_err());
    }

    #[test]
    fn defined_names_leave_out_what_cannot_be_used() {
        // A copy of an infix command is refused where it is used.
        assert_eq!(names("\\def\\a{x}\\let\\a=\\over "), []);
        // A macro that reads its argument twice cannot be streamed.
        assert_eq!(names("\\def\\a{x}\\def\\a#1{#1#1}"), []);
        let host = [Macro {
            name: "\\RR".to_owned(),
            expansion: "R".to_owned(),
            parameters: 0,
        }];
        let reader = read_with("\\def\\a{x}", MathMode::Inline, &host);
        assert_eq!(
            reader.state().defined_names(),
            [DefinedName {
                name: "\\a",
                parameters: 0
            }]
        );
    }

    /// What [`Alike::Cells`] rests on: environments that it makes equal
    /// accept the same tokens, and stay equal, until one asks which is open.
    #[test]
    fn environments_made_alike_read_alike_until_a_token_asks() {
        let begins = katex_catalog::environments().iter().map(|e| {
            let argument = match e.name {
                "array" | "darray" => "{cc}",
                "subarray" => "{c}",
                "alignat" | "alignat*" | "alignedat" => "{2}",
                _ => "",
            };
            format!("\\begin{{{}}}{argument} ", e.name)
        });
        let mut words: Vec<&str> = katex_catalog::commands().iter().map(|c| c.name).collect();
        words.extend([
            "x", "1", "{", "}", "[", "]", "^", "_", "'", "@", "*", "|", "~", "$", " ",
        ]);
        let mut groups: Vec<(
            crate::grammar::GrammarState,
            Vec<crate::grammar::GrammarState>,
        )> = Vec::new();
        for begin in begins {
            // After some content too, where no row starts any more.
            for source in [begin.clone(), format!("{begin}x {{y ")] {
                let reader = read_with(&source, MathMode::Display, &[]);
                if !reader.is_clean() {
                    continue;
                }
                let state = reader.state().clone();
                let key = state.reading_alike(Alike::Cells);
                let key = key.unwrap_or_else(|| state.clone());
                match groups.iter_mut().find(|(k, _)| *k == key) {
                    Some((_, members)) => members.push(state),
                    None => groups.push((key, vec![state])),
                }
            }
        }
        assert!(groups.iter().any(|(_, members)| members.len() > 10));
        for (key, members) in &groups {
            for word in &words {
                let Some(token) = next_token(word, 0, false) else {
                    continue;
                };
                // Definitions read the names of open environments; the validator
                // shares nothing where the text has one.
                let defines = ["def", "let", "command", "\\global", "\\long"];
                if defines.iter().any(|d| word.contains(d)) {
                    continue;
                }
                if reads_the_environment(token.terminal()) {
                    continue;
                }
                let after = |state: &crate::grammar::GrammarState| {
                    let mut state = state.fed(token.terminal())?;
                    // A group is where an argument or a list is read.
                    let mut inner = Vec::new();
                    for then in ["{", "x", "\\sum", "\\limits", "}"] {
                        let then = next_token(then, 0, false)?;
                        inner.push(state.feed(then.terminal()).is_ok());
                    }
                    let state = state.reading_alike(Alike::Cells).unwrap_or(state);
                    Some((inner, state))
                };
                let expected = after(&members[0]);
                for member in &members[1..] {
                    assert_eq!(after(member), expected, "{word} in {key:?}");
                }
            }
        }
    }
}
