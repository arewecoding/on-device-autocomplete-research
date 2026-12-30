//! `closers`: text that completes a state (design section 8).
//!
//! Until the state is complete, the canonical tokens of its innermost
//! construct are read by a copy of it and appended. Where one spelling is not
//! accepted everywhere (a mate delimiter inside `[...]`, a name that exists
//! already), several are tried in order.

use super::args::{self, Slot};
use super::check::{end_literal, literal_accepting};
use super::literal::Automaton;
use super::literal::number::CharNumber;
use super::state::Tx;
use super::types::{
    Call, CloserPiece, Closers, Def, DefKind, DefStage, Delim, End, Expr, Frame, GroupOpener,
    Literal, Meaning, OpenVerb, Phase, Splice, StateFlags, Tok,
};
use super::{GrammarState, apply::apply, env, macros};
use crate::{Terminal, next_token};

/// More steps than any stack needs.
const MAX_STEPS: usize = 4096;

/// Text that completes `state`.
pub(super) fn closers(state: &GrammarState) -> Closers {
    Writer::new(state.clone()).finish()
}

/// The text of the first step of [`closers`], without writing the rest, which
/// takes time that grows with the square of the depth.
pub(super) fn first_closer(state: &GrammarState) -> Option<String> {
    let mut writer = Writer::new(state.clone());
    writer.write(true);
    writer.out.steps.into_iter().next().map(|step| step.text)
}

/// Appends text that the state reads.
pub(super) struct Writer {
    state: GrammarState,
    out: Closers,
}

impl Writer {
    pub(super) fn new(state: GrammarState) -> Self {
        Self {
            state,
            out: Closers::default(),
        }
    }

    /// A writer whose text starts with `word`, which `state` has read.
    pub(super) fn after(state: GrammarState, word: &str) -> Self {
        let mut writer = Self::new(state);
        writer.record(word.to_owned());
        writer
    }

    fn record(&mut self, text: String) {
        self.out.suffix.push_str(&text);
        self.out.steps.push(CloserPiece { text });
    }

    /// Appends `piece` if the state reads all of it.
    fn append(&mut self, piece: &str) -> bool {
        let so_far = &self.out.suffix;
        // Asked of the last part alone: the `\\` that closes a `\\verb\\x\\`
        // would otherwise pair with the one that starts `\\egroup`.
        let in_word = self
            .out
            .steps
            .last()
            .is_some_and(|step| ends_in_word(&step.text));
        let glue = if in_word && starts_with_letter(piece) {
            " "
        } else {
            ""
        };
        let full = [so_far, glue, piece].concat();
        let mut at = so_far.len() + glue.len();
        if in_word {
            // The control word takes the space that follows it.
            let rest = piece.trim_start_matches([' ', '\r', '\n', '\t']);
            at += piece.len() - rest.len();
        }
        let mut trial = self.state.clone();
        while let Some(token) = next_token(&full, at, trial.lex_mode()) {
            if trial.feed(token.terminal()).is_err() {
                return false;
            }
            at = token.span.end as usize;
        }
        if trial == self.state {
            return false;
        }
        self.state = trial;
        self.record([glue, piece].concat());
        true
    }

    /// Completes the state.
    pub(super) fn finish(mut self) -> Closers {
        self.write(false);
        self.out.complete = self.state.is_complete();
        self.out
    }

    /// Writes steps until the state is complete, or, with `first`, until there
    /// is one.
    fn write(&mut self, first: bool) {
        // No terminal stands for the rest of a `\verb` or the end of a
        // comment, so these two are written directly.
        if let Some(delimiter) = self.state.open_verb.take() {
            self.record(match delimiter {
                OpenVerb::Bare => "||".to_owned(),
                OpenVerb::Delimiter(c) => c.to_string(),
            });
        }
        for _ in 0..MAX_STEPS {
            if first && !self.out.steps.is_empty() || self.state.is_complete() {
                break;
            }
            if self.state.flags.has(StateFlags::OPEN_COMMENT) {
                self.state.flags.0 &= !StateFlags::OPEN_COMMENT;
                self.record("\n".to_owned());
                continue;
            }
            let pieces = candidates(&self.state);
            let mut appended = pieces.iter().any(|piece| self.append(piece));
            // What is typed by now may have used up what a walker keeps in
            // reserve. The budget of `KaTeX` itself still holds.
            if !appended && !self.state.flags.has(StateFlags::COMPLETING) {
                self.state.flags.0 |= StateFlags::COMPLETING;
                appended = pieces.iter().any(|piece| self.append(piece));
            }
            if !appended {
                debug_assert!(false, "no closer for {:?}", self.state.stack);
                break;
            }
        }
    }
}

fn starts_with_letter(text: &str) -> bool {
    text.starts_with(|c: char| c.is_ascii_alphabetic() || c == '@')
}

/// Whether `text` ends in a control word, which a letter would extend.
fn ends_in_word(text: &str) -> bool {
    let stem = text.trim_end_matches(|c: char| c.is_ascii_alphabetic() || c == '@');
    let slashes = stem.len() - stem.trim_end_matches('\\').len();
    stem.len() < text.len() && slashes % 2 == 1
}

fn strings(pieces: &[&str]) -> Vec<String> {
    pieces.iter().map(|&piece| piece.to_owned()).collect()
}

/// What may come next on the way to completion, the canonical spelling first.
fn candidates(state: &GrammarState) -> Vec<String> {
    let Some(&call) = state.splices().last() else {
        return frame(state);
    };
    // A call of a macro reads every token. What its argument has opened in
    // the list is closed first.
    let used = used(state, call);
    let inside = matches!(call.phase, Phase::Braced | Phase::Delimited)
        && used
        && state.stack.len() > usize::from(call.floor);
    let mut pieces = if inside { frame(state) } else { Vec::new() };
    pieces.extend(splice(state, call, used));
    pieces
}

/// The candidates for the frame on top.
fn frame(state: &GrammarState) -> Vec<String> {
    match state.stack.last() {
        Some(&Frame::Expr(expression)) => list(expression),
        Some(&Frame::Call(call)) => argument(state, call),
        Some(Frame::Script(_)) => strings(&["{", "0"]),
        Some(&Frame::Literal(literal)) => literal_text(state, literal),
        Some(&Frame::Def(def)) => definition(def),
        None => Vec::new(),
    }
}

/// What ends a list.
fn list(expression: Expr) -> Vec<String> {
    match expression.end {
        End::Eof => Vec::new(),
        // After `\dots` in text only a digit or a letter may come first.
        End::Group { bgroup: true } => strings(&["\\egroup", "}", "0"]),
        // An argument may need an atom for the rest of a macro body.
        End::Group { bgroup: false } | End::Argument => strings(&["}", "{}}", "0}"]),
        // Right after some `}` the `]` needs a space before it. A space alone
        // would be taken by a control word that the source ends with.
        End::Bracket(_) => strings(&["]", "{} ]"]),
        End::SemiSimple => strings(&["\\endgroup", "0"]),
        // The delimiter of a macro argument may be a `.` or the mate.
        End::LeftRight { open } => vec![
            format!("\\right{}", mate(open)),
            "\\right.".to_owned(),
            "\\right)".to_owned(),
        ],
        End::Cell(cell) => env::environment(cell.env)
            .map(|e| format!("\\end{{{}}}", e.name))
            .into_iter()
            .collect(),
        End::Dollar => strings(&["$"]),
        End::Paren => strings(&["\\)", "0"]),
        End::CdLabel { arrow: 0, .. } => strings(&["."]),
        End::CdLabel { arrow, second } => {
            let arrow = char::from(arrow).to_string();
            vec![arrow.repeat(if second { 1 } else { 2 })]
        }
    }
}

/// The delimiter that pairs with `open`.
fn mate(open: Delim) -> String {
    const PAIRS: [(&str, &str); 16] = [
        ("(", ")"),
        ("[", "]"),
        ("<", ">"),
        ("\\{", "\\}"),
        ("\\lbrace", "\\rbrace"),
        ("\\lbrack", "\\rbrack"),
        ("\\langle", "\\rangle"),
        ("\\lfloor", "\\rfloor"),
        ("\\lceil", "\\rceil"),
        ("\\lvert", "\\rvert"),
        ("\\lVert", "\\rVert"),
        ("\\lgroup", "\\rgroup"),
        ("\\lmoustache", "\\rmoustache"),
        ("\\ulcorner", "\\urcorner"),
        ("\\llcorner", "\\lrcorner"),
        ("\\llbracket", "\\rrbracket"),
    ];
    const SYMBOLS: [(&str, &str); 7] = [
        ("⟨", "⟩"),
        ("⌊", "⌋"),
        ("⌈", "⌉"),
        ("⟮", "⟯"),
        ("⎰", "⎱"),
        ("⟦", "⟧"),
        ("\\lBrace", "\\rBrace"),
    ];
    let open = match open {
        Delim::Char(c) => c.to_string(),
        Delim::Command(id) => id.command().name.to_owned(),
    };
    PAIRS
        .iter()
        .chain(&SYMBOLS)
        .find(|pair| pair.0 == open)
        .map_or(open, |pair| pair.1.to_owned())
}

/// The next argument of a command that must be given.
fn argument(state: &GrammarState, mut call: Call) -> Vec<String> {
    let tx = Tx::new(state);
    let mode = tx.mode();
    // Optional arguments are left out.
    while matches!(args::slot(call, mode), Some((_, true))) {
        call.next_arg = call.next_arg.saturating_add(1);
        call.skipped = true;
    }
    let Some((slot, _)) = args::slot(call, mode) else {
        return Vec::new();
    };
    // The delimiter of `\big{` has been read, so its group closes.
    if let Some(group) = call.group.filter(|group| group.read) {
        return strings(&[match group.opener {
            GroupOpener::Brace => "}",
            GroupOpener::BGroup => "\\egroup",
            GroupOpener::BeginGroup => "\\endgroup",
        }]);
    }
    match slot {
        // After `\dots` in text a `{` may not follow, but a digit may.
        Slot::Scanned(_) | Slot::Style | Slot::Operand => strings(&["{", "0"]),
        // A macro's argument may end at either of them.
        Slot::Delimiter => strings(&[".", "("]),
        _ => {
            let Some(literal) = args::literal(&tx, call, slot) else {
                return Vec::new();
            };
            // The delimiter of a macro argument may be a digit or a letter
            // of the first spelling.
            let mut pieces = vec![closing(literal)];
            match literal {
                Literal::Size(_) => pieces.push("1pt".to_owned()),
                Literal::Number(number) => pieces.extend(other_numbers(state, number)),
                _ => {}
            }
            pieces
        }
    }
}

/// What else can stand for the rest of a `\char` number: digits that the
/// delimiter of a macro argument does not end, where the automaton's own have
/// it, then one more digit, where the delimiter is to be the first.
fn other_numbers(state: &GrammarState, number: CharNumber) -> Vec<String> {
    let binding = |definition| state.binding(definition);
    let found = macros::digit_delimiter(state.splices(), binding, number.base())
        .and_then(|end| number.completion(&[end.digit], &end.tail, end.open));
    found
        .filter(|digits| !digits.is_empty())
        .into_iter()
        .chain(["1".to_owned()])
        .collect()
}

/// The automaton's own shortest completion.
fn closing(literal: Literal) -> String {
    let mut out = String::new();
    match literal {
        Literal::Color(a) => a.closing(&mut out),
        Literal::Size(a) => a.closing(&mut out),
        Literal::Tmspace(a) => a.closing(&mut out),
        Literal::Number(a) => a.closing(&mut out),
        Literal::Verbatim(a) => a.closing(&mut out),
        Literal::HtmlData(a) => a.closing(&mut out),
        Literal::Include(a) => a.closing(&mut out),
        Literal::Begin(a) | Literal::End(a) => a.closing(&mut out),
        Literal::Preamble { preamble, .. } => preamble.closing(&mut out),
    }
    out
}

fn literal_text(state: &GrammarState, literal: Literal) -> Vec<String> {
    if !literal_accepting(&literal) {
        let mut pieces = vec![closing(literal)];
        if let Literal::Number(number) = literal {
            pieces.extend(other_numbers(state, number));
        }
        return pieces;
    }
    // It ends before the next token, which is for what comes after it.
    let mut tx = Tx::new(state);
    end_literal(&mut tx, literal);
    let action = tx.finish();
    let mut after = state.clone();
    apply(&mut after, &action, Terminal::Space);
    frame(&after)
}

/// Names that a definition can give a meaning; `\newcommand` wants one that
/// has none, `\renewcommand` one that has.
const NAMES: [&str; 12] = [
    "\\x", "\\y", "\\z", "\\xa", "\\xb", "\\xc", "\\xd", "\\xe", "\\alpha", "\\beta", "\\gamma",
    "\\delta",
];

fn definition(def: Def) -> Vec<String> {
    let relaxed = &["\\relax", "0", "x", ".", "{"];
    strings(match def.stage {
        DefStage::Command => &["\\def"],
        DefStage::Name | DefStage::NewName | DefStage::BracedName => &NAMES,
        DefStage::Parameters | DefStage::Count | DefStage::NewBody | DefStage::Argument => &["{"],
        DefStage::Parameter => {
            let next = char::from(b'1'.saturating_add(def.params)).to_string();
            return vec![next, "{".to_owned()];
        }
        // `\arraystretch` needs a positive number.
        DefStage::Body if def.stretch => &["}", "1}"],
        DefStage::Body | DefStage::NameEnd | DefStage::Swallow => &["}"],
        DefStage::BracedBody => &["}", "1}"],
        DefStage::Digit | DefStage::DigitEnd => &["]", "0]", "1]"],
        DefStage::LetTarget
        | DefStage::LetValue
        | DefStage::LetSpace
        | DefStage::First
        | DefStage::Second
        | DefStage::Token => {
            debug_assert_ne!(def.kind, DefKind::Prefix);
            relaxed
        }
    })
}

/// The definition a call reads arguments for.
fn called(state: &GrammarState, call: Splice) -> Option<&super::types::Definition> {
    match &state.binding(call.definition)?.meaning {
        Meaning::Macro(definition) => Some(definition),
        _ => None,
    }
}

/// Whether the body uses the argument being read, so that it is parsed.
fn used(state: &GrammarState, call: Splice) -> bool {
    let param = Tok::Param(call.param.saturating_add(1));
    called(state, call).is_some_and(|d| d.body.contains(&param))
}

/// What a call of a macro still reads.
fn splice(state: &GrammarState, call: Splice, used: bool) -> Vec<String> {
    let Some(definition) = called(state, call) else {
        return Vec::new();
    };
    let delimiter = definition
        .delimiters
        .get(usize::from(call.param))
        .and_then(Option::as_ref);
    // Ends a delimited argument, possibly after something to stand in it.
    let delimit = |tok: &Tok| {
        let text = source(tok);
        // A control word takes a space after it, so put a digit first.
        if *tok == Tok::Space {
            // Without the digit, or with `{}` ending a `\char` number before
            // it, where the digit would make one that cannot be drawn.
            vec![format!("0{text}"), text.clone(), format!("{{}}{text}")]
        } else {
            vec![
                text.clone(),
                format!("0{text}"),
                format!("{{}}{text}"),
                format!("\\relax{text}"),
            ]
        }
    };
    match call.phase {
        Phase::Prefix => definition
            .prefix
            .get(usize::from(call.matched))
            .map(source)
            .into_iter()
            .collect(),
        Phase::Start => delimiter.map_or_else(|| strings(&["{", "0"]), delimit),
        // An argument that is not used is only counted.
        Phase::Braced if call.braces > 0 && !used => strings(&["}"]),
        Phase::Braced => strings(&["}", "{}}", "0}", "\\bgroup}"]),
        // `\egroup` closes a group without pairing the brace that opened it.
        Phase::Delimited if call.braces > 0 => strings(&["}", "{}}", "\\bgroup}"]),
        Phase::Delimited => delimiter.map(delimit).unwrap_or_default(),
    }
}

/// The source text of a stored token.
fn source(token: &Tok) -> String {
    match token {
        Tok::Command(id) => id.command().name.to_owned(),
        Tok::Name(name) => name.to_string(),
        Tok::Char(c, marks) => format!("{c}{marks}"),
        Tok::BeginGroup => "{".to_owned(),
        Tok::EndGroup => "}".to_owned(),
        Tok::Sup => "^".to_owned(),
        Tok::Sub => "_".to_owned(),
        Tok::Amp => "&".to_owned(),
        Tok::Hash => "#".to_owned(),
        Tok::Space => " ".to_owned(),
        Tok::ControlSpace => "\\ ".to_owned(),
        // Definitions with these are not used.
        Tok::Verb(_) | Tok::Param(_) => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::ends_in_word;
    use crate::grammar::{Grammar, Strictness, analyze};
    use crate::{MathMode, PositionEncoding};

    #[test]
    fn the_group_around_a_big_delimiter_closes() {
        let grammar = Grammar::new(MathMode::Inline, Strictness::Default, &[]).unwrap();
        for (source, suffix) in [
            // The delimiter is still to come, so `.` stands for it.
            ("\\big{", ".}"),
            ("\\big{(", "}"),
            ("\\big\\bgroup", ".\\egroup"),
            ("\\big\\begingroup(", "\\endgroup"),
            ("\\sqrt[\\big{", ".}]{}"),
            ("\\frac{\\big{(", "}}{}"),
        ] {
            let analysis = analyze(source, source.len(), PositionEncoding::Utf8, &grammar);
            let closers = analysis.closers();
            assert!(closers.complete, "{source:?}");
            assert_eq!(closers.suffix, suffix, "{source:?}");
        }
    }

    #[test]
    fn control_words_at_the_end() {
        for (text, word) in [
            ("\\a", true),
            ("x\\ab@", true),
            ("\\\\\\a", true),
            ("\\\\a", false),
            ("a", false),
            ("\\,", false),
            ("\\a ", false),
            ("", false),
        ] {
            assert_eq!(ends_in_word(text), word, "{text:?}");
        }
    }
}
