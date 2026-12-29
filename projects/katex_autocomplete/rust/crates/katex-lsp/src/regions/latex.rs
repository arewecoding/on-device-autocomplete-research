//! LaTeX regions (design 7.2 and 7.3).
//!
//! One forward byte scan in two modes: text, and math inside one formula.
//! Every delimiter is ASCII, so each offset the scan keeps is a character
//! boundary.

use std::collections::HashMap;

use katex_complete::MathMode;

use super::{OpenRegion, Region, Regions};

/// Environments whose body is not LaTeX.
const VERBATIM: [&str; 6] = [
    "verbatim",
    "verbatim*",
    "Verbatim",
    "lstlisting",
    "minted",
    "comment",
];

/// The commands whose braced argument is text. [`arguments`] counts them.
const TEXT_COMMANDS: [&str; 16] = [
    "text",
    "textrm",
    "textsf",
    "texttt",
    "textbf",
    "textit",
    "textnormal",
    "textcolor",
    "mbox",
    "hbox",
    "fbox",
    "colorbox",
    "fcolorbox",
    "tag",
    "intertext",
    "shortintertext",
];

/// How many braced arguments a text command takes; 0 for other commands.
fn arguments(word: &str) -> u8 {
    match word {
        "fcolorbox" => 3,
        "textcolor" | "colorbox" => 2,
        _ => u8::from(TEXT_COMMANDS.contains(&word)),
    }
}

/// How far a `\def` parameter text is searched for its end, and an optional
/// argument inside a stretch already searched in vain, so that unfinished ones
/// cannot make the scan quadratic.
const MAX_ARGUMENT_BYTES: usize = 256;

/// What ends a formula.
#[derive(Clone, Copy)]
enum Closer<'a> {
    Dollar,
    Dollars,
    Paren,
    Bracket,
    /// `\end{name}`. `whole`: the region includes the `\begin` and the `\end`.
    End {
        name: &'a str,
        whole: bool,
    },
}

/// A formula being scanned.
#[derive(Clone, Copy)]
struct Formula<'a> {
    start: usize,
    mode: MathMode,
    check: bool,
    closer: Closer<'a>,
}

/// The brace groups of the formula being scanned.
#[derive(Default)]
struct Groups {
    /// For each open group: if it is a text group, how many arguments its
    /// command still takes after it.
    open: Vec<Option<u8>>,
    /// How many of them are text groups.
    text: usize,
    /// How many arguments of a text command are still to come.
    pending: u8,
}

impl Groups {
    fn push(&mut self) {
        let group = self.pending.checked_sub(1);
        self.text += usize::from(group.is_some());
        self.open.push(group);
        self.pending = 0;
    }

    /// A stray `}` is ignored. The command of the closed group may take
    /// another argument, as `\textcolor` does.
    fn pop(&mut self) {
        let group = self.open.pop().flatten();
        self.text -= usize::from(group.is_some());
        self.pending = group.unwrap_or(0);
    }
}

struct Scanner<'a> {
    doc: &'a str,
    regions: Regions,
    /// Each matched `{` and its `}`, built at the first definition.
    braces: Option<HashMap<usize, usize>>,
    /// No formula that starts before this byte may be closed at a passed-over
    /// closer: that happens once per paragraph.
    barred: usize,
    /// An optional argument before this byte is searched only a short way: one
    /// search has already run to here without finding its `]`.
    searched: usize,
}

/// The regions of a LaTeX document.
pub(super) fn extract(text: &str) -> Regions {
    let mut scanner = Scanner {
        doc: text,
        regions: Regions::default(),
        braces: None,
        barred: 0,
        searched: 0,
    };
    let mut at = 0;
    while at < text.len() {
        at = scanner.text_step(at);
    }
    scanner.regions
}

impl<'a> Scanner<'a> {
    fn byte(&self, at: usize) -> Option<u8> {
        self.doc.as_bytes().get(at).copied()
    }

    fn starts(&self, at: usize, prefix: &str) -> bool {
        self.doc
            .as_bytes()
            .get(at..)
            .is_some_and(|rest| rest.starts_with(prefix.as_bytes()))
    }

    /// The end of the line that holds `at`, before its line end.
    fn line_end(&self, at: usize) -> usize {
        self.doc
            .as_bytes()
            .get(at..)
            .and_then(|rest| rest.iter().position(|&b| b == b'\n' || b == b'\r'))
            .map_or(self.doc.len(), |found| at + found)
    }

    /// The first byte at or after `at` that is not a space or a tab.
    fn skip_blanks(&self, mut at: usize) -> usize {
        while matches!(self.byte(at), Some(b' ' | b'\t')) {
            at += 1;
        }
        at
    }

    /// The end of the control word that starts at `at`, after its `\`.
    fn word_end(&self, mut at: usize) -> usize {
        while self.byte(at).is_some_and(|b| b.is_ascii_alphabetic()) {
            at += 1;
        }
        at
    }

    fn word(&self, from: usize, to: usize) -> &'a str {
        self.doc.get(from..to).unwrap_or_default()
    }

    /// The environment name of `{name}` at `at`, and the byte after the `}`.
    fn environment(&self, at: usize) -> Option<(&'a str, usize)> {
        let open = self.skip_blanks(at);
        if self.byte(open) != Some(b'{') {
            return None;
        }
        let mut end = open + 1;
        while self
            .byte(end)
            .is_some_and(|b| b.is_ascii_alphabetic() || b == b'*')
        {
            end += 1;
        }
        (self.byte(end) == Some(b'}')).then(|| (self.word(open + 1, end), end + 1))
    }

    /// One step of text mode from `at`; returns where to go on.
    fn text_step(&mut self, at: usize) -> usize {
        match self.byte(at) {
            Some(b'{') if self.starts(at, "{$}") => at + 3,
            Some(b'%') => self.line_end(at),
            Some(b'\\') => self.text_command(at),
            Some(b'$') if self.byte(at + 1) == Some(b'$') => {
                self.math(at + 2, at + 2, MathMode::Display, Closer::Dollars)
            }
            Some(b'$') => self.math(at + 1, at + 1, MathMode::Inline, Closer::Dollar),
            _ => at + 1,
        }
    }

    /// A `\` in text mode.
    fn text_command(&mut self, at: usize) -> usize {
        let end = self.word_end(at + 1);
        if end == at + 1 {
            return match self.byte(end) {
                Some(b'(') => self.math(at + 2, at + 2, MathMode::Inline, Closer::Paren),
                Some(b'[') => self.math(at + 2, at + 2, MathMode::Display, Closer::Bracket),
                // A line end is left for the next step.
                Some(b'\n' | b'\r') => end,
                _ => at + 2,
            };
        }
        match self.word(at + 1, end) {
            "newcommand" | "renewcommand" | "providecommand" | "DeclareMathOperator" => {
                self.skip_definition(end, 1)
            }
            "newenvironment" | "renewenvironment" => self.skip_definition(end, 2),
            "def" => self.skip_def(end),
            "verb" => self.skip_verb(end),
            "begin" => self.begin(at, end),
            "end" => match self.environment(end) {
                // LaTeX ignores the rest.
                Some(("document", _)) => self.doc.len(),
                _ => end,
            },
            _ => end,
        }
    }

    /// `\begin` at `at`, its word ending at `end`.
    fn begin(&mut self, at: usize, end: usize) -> usize {
        let Some((name, body)) = self.environment(end) else {
            return end;
        };
        if VERBATIM.contains(&name) {
            let closer = format!("\\end{{{name}}}");
            let rest = self.doc.get(body..).unwrap_or_default();
            return rest
                .find(&closer)
                .map_or(self.doc.len(), |found| body + found + closer.len());
        }
        let (mode, whole, check) = match name {
            "equation" | "equation*" | "align" | "align*" | "alignat" | "alignat*" | "gather"
            | "gather*" => (MathMode::Display, true, true),
            "math" => (MathMode::Inline, false, true),
            "displaymath" | "multline" | "multline*" => (MathMode::Display, false, true),
            "flalign" | "flalign*" | "eqnarray" | "eqnarray*" => (MathMode::Display, false, false),
            _ => return end,
        };
        let formula = Formula {
            start: if whole { at } else { body },
            mode,
            check,
            closer: Closer::End { name, whole },
        };
        self.formula(formula, body)
    }

    /// A formula that is checked when closed.
    fn math(&mut self, start: usize, from: usize, mode: MathMode, closer: Closer<'a>) -> usize {
        let formula = Formula {
            start,
            mode,
            check: true,
            closer,
        };
        self.formula(formula, from)
    }

    /// Math mode from `at` to the closer or the end of the paragraph; returns
    /// where text mode goes on.
    fn formula(&mut self, formula: Formula<'a>, mut at: usize) -> usize {
        let mut groups = Groups::default();
        // The first closer passed over inside a text group that is still open:
        // its two ends and the text depth there.
        let mut passed: Option<(usize, usize, usize)> = None;
        while let Some(byte) = self.byte(at) {
            match byte {
                b'{' if self.starts(at, "{$}") => {
                    groups.pending = 0;
                    at += 3;
                }
                b'{' => {
                    groups.push();
                    at += 1;
                }
                b'}' => {
                    groups.pop();
                    // A group that did close did not hide the closer.
                    passed = passed.filter(|&(.., depth)| depth <= groups.text);
                    at += 1;
                }
                b'%' => at = self.line_end(at),
                b'\n' | b'\r' => {
                    let next = at + if self.starts(at, "\r\n") { 2 } else { 1 };
                    if matches!(self.byte(self.skip_blanks(next)), Some(b'\n' | b'\r')) {
                        break;
                    }
                    at = next;
                }
                b' ' | b'\t' => at += 1,
                // `\tag*{…}`
                b'*' if groups.pending > 0 => at += 1,
                b'$' | b'\\' => {
                    if byte == b'\\' && self.ends_document(at) {
                        break;
                    }
                    let (closes, next) = self.math_token(at, formula.closer, &mut groups);
                    if closes {
                        if groups.text == 0 {
                            return self.close(formula, at, next);
                        }
                        passed.get_or_insert((at, next, groups.text));
                    }
                    at = next;
                }
                _ => {
                    groups.pending = 0;
                    at += 1;
                }
            }
        }
        let hidden = passed.map(|(at, next, _)| (at, next));
        self.unfinished(formula, at.min(self.doc.len()), hidden)
    }

    fn ends_document(&self, at: usize) -> bool {
        self.starts(at, "\\end")
            && self
                .environment(at + 4)
                .is_some_and(|(name, _)| name == "document")
    }

    /// The `$` or `\` token at `at`: whether it is the closer of the formula,
    /// and where it ends.
    fn math_token(&self, at: usize, closer: Closer<'a>, groups: &mut Groups) -> (bool, usize) {
        if self.byte(at) == Some(b'$') {
            groups.pending = 0;
            return match closer {
                Closer::Dollar => (true, at + 1),
                Closer::Dollars if self.byte(at + 1) == Some(b'$') => (true, at + 2),
                _ => (false, at + 1),
            };
        }
        let end = self.word_end(at + 1);
        if end == at + 1 {
            groups.pending = 0;
            return match (self.byte(end), closer) {
                (Some(b')'), Closer::Paren) | (Some(b']'), Closer::Bracket) => (true, at + 2),
                (Some(b'\n' | b'\r'), _) => (false, end),
                _ => (false, at + 2),
            };
        }
        let word = self.word(at + 1, end);
        groups.pending = arguments(word);
        match (closer, self.environment(end)) {
            (Closer::End { name, .. }, Some((found, after))) if word == "end" && found == name => {
                (true, after)
            }
            _ => (false, end),
        }
    }

    /// The closer is at `at..next`.
    fn close(&mut self, formula: Formula<'a>, at: usize, next: usize) -> usize {
        let whole = matches!(formula.closer, Closer::End { whole: true, .. });
        self.regions.closed.push(Region {
            start: formula.start,
            end: if whole { next } else { at },
            mode: formula.mode,
            check: formula.check,
            masked: Vec::new(),
        });
        next
    }

    /// The paragraph of an unclosed formula ended at `stop`.
    fn unfinished(
        &mut self,
        formula: Formula<'a>,
        stop: usize,
        passed: Option<(usize, usize)>,
    ) -> usize {
        // An unfinished `\text{`: the closer it hid is the closer.
        if let Some((at, next)) = passed.filter(|_| formula.start >= self.barred) {
            self.barred = stop;
            return self.close(formula, at, next);
        }
        // The end of the last line that is not blank.
        let content = self.doc.get(formula.start..stop).unwrap_or_default();
        let written = content.trim_end_matches([' ', '\t', '\r', '\n']).len();
        self.regions.open.push(OpenRegion {
            start: formula.start,
            limit: self.line_end(formula.start + written).min(stop),
            mode: formula.mode,
            masked: Vec::new(),
        });
        stop
    }

    /// Skips white space and comments, but not a blank line.
    fn skip_space(&self, mut at: usize) -> usize {
        loop {
            at = self.skip_blanks(at);
            match self.byte(at) {
                Some(b'%') => at = self.line_end(at),
                Some(b'\n' | b'\r') => {
                    let next = at + if self.starts(at, "\r\n") { 2 } else { 1 };
                    if matches!(self.byte(self.skip_blanks(next)), Some(b'\n' | b'\r')) {
                        return at;
                    }
                    at = next;
                }
                _ => return at,
            }
        }
    }

    /// The byte after the group that opens at `at`; `None` if there is no
    /// group or it never closes.
    fn skip_group(&mut self, at: usize) -> Option<usize> {
        if self.byte(at) != Some(b'{') {
            return None;
        }
        let doc = self.doc;
        let braces = self.braces.get_or_insert_with(|| match_braces(doc));
        braces.get(&at).map(|close| close + 1)
    }

    /// The byte after the control sequence at `at`.
    fn skip_control(&self, at: usize) -> Option<usize> {
        if self.byte(at) != Some(b'\\') {
            return None;
        }
        let end = self.word_end(at + 1);
        if end > at + 1 {
            return Some(end);
        }
        let symbol = self.doc.get(end..)?.chars().next()?;
        Some(end + symbol.len_utf8())
    }

    /// The first of `stops` outside braces from `at`, before `limit` and not
    /// past a blank line. The error is where the search gave up.
    fn find(&self, mut at: usize, limit: usize, stops: &[u8]) -> Result<usize, usize> {
        let mut depth = 0_usize;
        while at < limit {
            let Some(byte) = self.byte(at) else { break };
            if depth == 0 && stops.contains(&byte) {
                return Ok(at);
            }
            match byte {
                // A line end is left for the blank line check.
                b'\\' if !matches!(self.byte(at + 1), Some(b'\n' | b'\r')) => at += 2,
                b'%' => at = self.line_end(at),
                b'\n' | b'\r' => {
                    let next = self.skip_space(at);
                    if next == at {
                        break;
                    }
                    at = next;
                }
                _ => {
                    match byte {
                        b'{' => depth += 1,
                        b'}' => depth = depth.saturating_sub(1),
                        _ => {}
                    }
                    at += 1;
                }
            }
        }
        Err(at)
    }

    /// The `]` of the optional argument whose content starts at `at`.
    fn optional_end(&mut self, at: usize) -> Option<usize> {
        let limit = if at < self.searched {
            at + MAX_ARGUMENT_BYTES
        } else {
            self.doc.len()
        };
        self.find(at, limit, b"]")
            .map_err(|stop| self.searched = self.searched.max(stop))
            .ok()
    }

    /// Skips the name, the optional arguments and `bodies` groups of a
    /// definition whose command word ends at `at`. An unfinished argument is
    /// left to text mode.
    fn skip_definition(&mut self, mut at: usize, bodies: usize) -> usize {
        if self.byte(at) == Some(b'*') {
            at += 1;
        }
        let name = self.skip_space(at);
        let Some(mut at) = self.skip_group(name).or_else(|| self.skip_control(name)) else {
            return at;
        };
        loop {
            let open = self.skip_space(at);
            if self.byte(open) != Some(b'[') {
                break;
            }
            let Some(close) = self.optional_end(open + 1) else {
                return at;
            };
            at = close + 1;
        }
        for _ in 0..bodies {
            let open = self.skip_space(at);
            let Some(next) = self.skip_group(open) else {
                return at;
            };
            at = next;
        }
        at
    }

    /// Skips `\def`: the name, the parameter text and the body.
    fn skip_def(&mut self, at: usize) -> usize {
        let Some(name_end) = self.skip_control(self.skip_space(at)) else {
            return at;
        };
        self.find(name_end, name_end + MAX_ARGUMENT_BYTES, b"{}")
            .ok()
            .and_then(|open| self.skip_group(open))
            .unwrap_or(name_end)
    }

    /// Skips `\verb|…|`, which cannot leave its line.
    fn skip_verb(&self, mut at: usize) -> usize {
        if self.byte(at) == Some(b'*') {
            at += 1;
        }
        let mut rest = self.doc.get(at..).unwrap_or_default().chars();
        let Some(delimiter) = rest.next().filter(|&c| c != '\n' && c != '\r') else {
            return at;
        };
        // One search for both: looking for the line end first would be
        // quadratic on a long line of `\verb`.
        let rest = rest.as_str();
        let from = at + delimiter.len_utf8();
        match rest.find([delimiter, '\n', '\r']) {
            Some(found) if rest.get(found..).is_some_and(|r| r.starts_with(delimiter)) => {
                from + found + delimiter.len_utf8()
            }
            Some(found) => from + found,
            None => self.doc.len(),
        }
    }
}

/// Each `{` that has a `}`, outside escapes and comments.
fn match_braces(doc: &str) -> HashMap<usize, usize> {
    let mut pairs = HashMap::new();
    let mut open = Vec::new();
    let mut bytes = doc.bytes().enumerate();
    while let Some((at, byte)) = bytes.next() {
        match byte {
            b'\\' => {
                bytes.next();
            }
            b'%' => {
                bytes.find(|&(_, b)| b == b'\n' || b == b'\r');
            }
            b'{' => open.push(at),
            b'}' => {
                if let Some(from) = open.pop() {
                    pairs.insert(from, at);
                }
            }
            _ => {}
        }
    }
    pairs
}

#[cfg(test)]
mod tests {
    use super::super::DocKind;
    use super::super::testing::{assert_linear, check_invariants, run_fixtures};
    use super::extract;

    /// The closed and the open texts of `doc`, after the invariant check.
    fn texts(doc: &str) -> (Vec<&str>, Vec<&str>) {
        let found = extract(doc);
        check_invariants(doc, &found);
        let closed = found.closed.iter().map(|r| &doc[r.start..r.end]);
        let open = found.open.iter().map(|r| &doc[r.start..r.limit]);
        (closed.collect(), open.collect())
    }

    fn closed(doc: &str) -> Vec<&str> {
        let (closed, open) = texts(doc);
        assert_eq!(open, [""; 0], "{doc:?}");
        closed
    }

    #[test]
    fn the_fixture_rows() {
        run_fixtures(include_str!("../../tests/fixtures/regions-latex.json"));
    }

    #[test]
    fn text_groups_nest() {
        for math in [
            r"\text{{$x$}}",
            r"\text{a {b} $x$}",
            r"\textcolor{red}{$x$}",
            r"\tag*{$x$}",
            r"\mbox {$x$}",
            r"\text{\(x\)}",
        ] {
            assert_eq!(closed(&format!("${math}$")), [math]);
        }
        let doc = r"\[\text{\]}\]";
        assert_eq!(closed(doc), [r"\text{\]}"]);
        let doc = r"\begin{math}\text{\end{math}}\end{math}";
        assert_eq!(closed(doc), [r"\text{\end{math}}"]);
        // A command that is not a text command leaves `$` a closer.
        assert_eq!(texts(r"$\frac{a$b").0, [r"\frac{a"]);
        assert_eq!(texts(r"$\text x{a$b").0, [r"\text x{a"]);
    }

    #[test]
    fn delimiters_close_only_their_own_opener() {
        assert_eq!(closed("$$a $b$ c$$"), ["a $b$ c"]);
        assert_eq!(closed(r"\(a $ b\] \)"), [r"a $ b\] "]);
        assert_eq!(closed(r"\[a \) $$ \]"), [r"a \) $$ "]);
        assert_eq!(closed(r"$a \$ \begin{math} b$"), [r"a \$ \begin{math} b"]);
        let doc = r"\begin{align}$\end{equation}\end{align}";
        assert_eq!(closed(doc), [doc]);
        assert_eq!(closed(r"a \\[2pt] \$ \{ $x$"), ["x"]);
    }

    #[test]
    fn a_blank_line_ends_the_paragraph() {
        assert_eq!(texts("$a  \r\n \t\r\nb").1, ["a  "]);
        assert_eq!(closed("$a\r\nb$\r\n\r\n$c$"), ["a\r\nb", "c"]);
        assert_eq!(closed("$a % c\r b$"), ["a % c\r b"]);
        assert_eq!(texts("$a\\\n\nb").1, ["a\\"]);
        assert_eq!(texts("$$\n\n").1, [""]);
        assert_eq!(texts("\\[\n a \n").1, ["\n a "]);
        assert_eq!(texts("$a \\end{document} $b$").1, ["a "]);
        assert_eq!(closed("$a$ \\end {document} $b$"), ["a"]);
    }

    #[test]
    fn an_unfinished_text_group_closes_once_per_paragraph() {
        let (closed, open) = texts("$\\text{a$ and $\\text{b$ c\n\n$\\mbox{d$");
        assert_eq!(closed, [r"\text{a", r"\mbox{d"]);
        assert_eq!(open, [r"\text{b$ c"]);
        let doc = "\\begin{equation}\\text{\\end{equation} $x$\n\n";
        assert_eq!(
            texts(doc).0,
            [doc.split(" $").next().unwrap_or_default(), "x"]
        );
    }

    #[test]
    fn a_closed_text_group_hides_no_closer() {
        for doc in [
            r"$\text{if $x$} + \fr",
            r"$\text{if $x$} and more",
            r"$$\text{if $$x$$} + \fr",
            r"\begin{equation}\text{a \end{equation} b} c",
        ] {
            let body = doc.trim_start_matches('$');
            assert_eq!(texts(doc), (vec![], vec![body]), "{doc:?}");
        }
        // The group around the closed one is still unfinished.
        let doc = r"$\text{ \text{$x$} a$ b";
        assert_eq!(texts(doc).0, [r"\text{ \text{$x$} a"]);
    }

    #[test]
    fn a_text_command_takes_only_its_own_arguments() {
        assert_eq!(texts(r"$\text{a}{$x").0, [r"\text{a}{"]);
        assert_eq!(texts(r"$\textcolor{red}{a}{$x").0, [r"\textcolor{red}{a}{"]);
        let math = r"\fcolorbox{red}{blue}{$x$}";
        assert_eq!(closed(&format!("${math}$")), [math]);
    }

    #[test]
    fn verbatim_and_verb_are_skipped() {
        for name in super::VERBATIM {
            let doc = format!("\\begin{{{name}}}$a$ %\\end{{{name}}} $x$");
            assert_eq!(closed(&doc), ["x"], "{name}");
        }
        assert_eq!(closed("\\begin{comment}\n$a$"), [""; 0]);
        assert_eq!(closed("\\verb*+$a$+ $x$"), ["x"]);
        assert_eq!(closed("\\verb|$a$\n$x$"), ["x"]);
        assert_eq!(closed("\\verbé$a$é $x$"), ["x"]);
        assert_eq!(closed("\\verb"), [""; 0]);
    }

    #[test]
    fn definitions_are_skipped_with_their_arguments() {
        for definition in [
            "\\newcommand*{\\a}[2][$d$]{$#1$ \\{ % }\n}",
            "\\renewcommand\\a [1]\n {$}",
            r"\providecommand{\a}{$$}",
            r"\def\a#1#2{$#1$}",
            r"\def\;{$}",
            r"\newenvironment{e}[1]{\begin{equation}}{\end{equation}}",
            r"\renewenvironment{e}{$}{$}",
            r"\DeclareMathOperator*{\a}{$}",
        ] {
            let doc = format!("{definition}\n$x$");
            assert_eq!(closed(&doc), ["x"], "{definition}");
        }
    }

    #[test]
    fn an_unfinished_definition_leaves_its_math() {
        assert_eq!(closed("\\newcommand{\\a}{$x$"), ["x"]);
        assert_eq!(closed("\\def\\a{\n$x$"), ["x"]);
        assert_eq!(closed("\\newcommand{\\a}[1 $x$"), ["x"]);
        assert_eq!(closed("\\newcommand\n\n$x$"), ["x"]);
        assert_eq!(closed("\\def $x$"), ["x"]);
    }

    #[test]
    fn an_optional_argument_may_hold_braces_and_be_long() {
        for default in ["{a]b}", "{]}", &"x".repeat(300)] {
            let doc = format!("\\newcommand{{\\a}}[1][{default}]{{$y$}}\n$x$");
            assert_eq!(closed(&doc), ["x"], "{default}");
        }
        // A second unfinished definition in a stretch searched in vain.
        let doc = "\\newcommand\\a[ \\newcommand\\b[ $x$\n\n\\newcommand\\c[]{$y$} $z$";
        assert_eq!(closed(doc), ["x", "z"]);
    }

    #[test]
    fn an_argument_search_stops_at_a_blank_line_after_a_backslash() {
        assert_eq!(closed("\\newcommand{\\a}[1 \\\n\n$x$]{y} $z$"), ["x", "z"]);
        assert_eq!(closed("\\def\\a\\\n\n{$x$}"), ["x"]);
    }

    #[test]
    fn environments_and_their_modes() {
        let found = extract(r"\begin {eqnarray*}a\end{eqnarray*}\begin{split}$b$\end{split}");
        assert_eq!(found.closed.len(), 2);
        assert!(!found.closed[0].check);
        for name in ["displaymath", "multline*", "flalign*", "eqnarray"] {
            let doc = format!("\\begin{{{name}}}a\\end{{{name}}}");
            assert_eq!(closed(&doc), ["a"], "{name}");
        }
        for name in ["equation*", "alignat", "alignat*", "gather", "gather*"] {
            let doc = format!("\\begin{{{name}}}a\\end{{{name}}}");
            assert_eq!(closed(&doc), [doc.as_str()], "{name}");
        }
    }

    #[test]
    fn every_prefix_keeps_the_invariants() {
        let doc = "é\\newcommand{\\é}[1]{x}\\def\\é{y}\\verbé é$\\text{é$ %é\r\n\r\n\\begin{equation}\\é\\end{equation}\\[é\\end{document}";
        for (at, _) in doc.char_indices() {
            texts(&doc[..at]);
            texts(&doc[at..]);
        }
    }

    #[test]
    #[ignore = "timing: run in release"]
    fn linear_time() {
        for unit in [
            "$a ",
            "$a{",
            "`a",
            "{",
            "$",
            "$\\text{$",
            "\\def\\a{",
            "\\def\\a ",
            "\\newcommand\\a[",
            "\\newcommand\\a[{",
            "\\newcommand{",
            "\\begin{math}",
            "\\begin{verbatim}",
            "\\verb|",
            "%\n",
        ] {
            assert_linear(DocKind::Latex, unit);
        }
    }
}
