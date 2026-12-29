//! `analyze`: the state of source text at a cursor (design sections 6, 8
//! and 9).

use std::sync::Arc;

use katex_catalog::commands_with_prefix;

use super::closers::Writer;
use super::recover::Recovery;
use super::types::{Binding, Diagnostic, Key, Tok};
use super::{Closers, ErrorKind, Grammar, GrammarState, Mode, OpenConstruct};
use crate::{PositionEncoding, Span, Terminal, TokenKind, next_token};

/// What [`analyze`] found.
#[derive(Clone, Debug)]
pub struct Analysis {
    /// The state after the input up to the cursor, without
    /// [`partial`](Self::partial). After an error it is the state that
    /// recovery went on with.
    pub state: GrammarState,
    /// What is wrong with the input, in source order, with spans in the
    /// caller's encoding.
    pub diagnostics: Vec<Diagnostic>,
    /// A control word or lone `\` that ends at the cursor, in the caller's
    /// encoding. More letters may still be typed, so the state has not read
    /// it.
    pub partial: Option<Span>,
    /// The text of [`partial`](Self::partial).
    word: String,
}

/// An [`Analysis`] as plain data, for a host that sends it elsewhere. See
/// [`Analysis::report`].
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "camelCase")
)]
#[non_exhaustive]
pub struct AnalysisReport {
    /// [`Analysis::diagnostics`].
    pub diagnostics: Vec<Diagnostic>,
    /// [`Analysis::partial`].
    pub partial: Option<Span>,
    /// The mode the next token is read in.
    pub mode: Mode,
    /// The unfinished constructs, innermost first.
    pub open: Vec<OpenConstruct>,
    /// [`Analysis::closers`].
    pub closers: Closers,
}

/// Reads `source` up to `cursor`, going on after errors.
///
/// The input is completable if there are no diagnostics and
/// [`Analysis::closers`] is complete.
///
/// ```
/// use katex_complete::grammar::{Grammar, Strictness, analyze};
/// use katex_complete::{MathMode, PositionEncoding};
///
/// let grammar = Grammar::new(MathMode::Inline, Strictness::Default, &[]).unwrap();
/// let analysis = analyze("\\left( \\fra", 11, PositionEncoding::Utf8, &grammar);
/// let closers = analysis.closers();
/// assert!(analysis.diagnostics.is_empty() && closers.complete);
/// assert_eq!(closers.replace_partial, analysis.partial);
/// assert_eq!(closers.suffix, "\\frak{}\\right)");
/// ```
#[must_use]
pub fn analyze(
    source: &str,
    cursor: usize,
    encoding: PositionEncoding,
    grammar: &Arc<Grammar>,
) -> Analysis {
    let source = &source[..encoding.to_byte(source, cursor)];
    let mut recovery = Recovery::new(grammar.start());
    let mut partial = None;
    let mut at = 0;
    while let Some(token) = next_token(source, at, recovery.state.lex_mode()) {
        at = token.span.end as usize;
        let unfinished = match token.kind {
            TokenKind::LoneBackslash => true,
            // A space after the word would be part of its span.
            TokenKind::ControlWord => {
                at == source.len() && token.text.len() == at - token.span.start as usize
            }
            _ => false,
        };
        if unfinished {
            partial = Some((token.span, token.text));
            break;
        }
        recovery.feed(token.terminal(), token.span);
    }
    if let Some((span, word)) = partial {
        if !acceptable(&recovery.state, word) {
            let kind = match terminal(word).map(|t| recovery.state.clone().feed(t)) {
                Some(Err(kind)) => kind,
                _ => ErrorKind::UnknownCommand,
            };
            recovery.report(span, kind);
        }
    }
    let mut diagnostics = recovery.diagnostics;
    convert_diagnostics(source, encoding, &mut diagnostics);
    let mut spans = Spans::new(source, encoding);
    Analysis {
        state: recovery.state,
        diagnostics,
        partial: partial.map(|(span, _)| spans.convert(span)),
        word: partial.map_or_else(String::new, |(_, word)| word.to_owned()),
    }
}

impl Analysis {
    /// Everything that can be said about the input, without the state.
    #[must_use]
    pub fn report(&self) -> AnalysisReport {
        AnalysisReport {
            diagnostics: self.diagnostics.clone(),
            partial: self.partial,
            mode: self.state.mode(),
            open: self.state.open_constructs().collect(),
            closers: self.closers(),
        }
    }

    /// Text that completes the input up to the cursor.
    ///
    /// A [partial](Self::partial) word that can stand where it is stays.
    /// Otherwise [`Closers::replace_partial`] names it, and the suffix starts
    /// with the command that takes its place: of those that begin with it,
    /// the one with the shortest name and closers.
    #[must_use]
    pub fn closers(&self) -> Closers {
        if self.partial.is_none() {
            return self.state.closers();
        }
        let word = self.word.as_str();
        // A lone `\` is no command.
        if word != "\\" {
            if let Some(mut closers) = complete_with(&self.state, word) {
                closers.suffix.drain(..word.len());
                closers.steps.remove(0);
                return closers;
            }
        }
        let mut closers = replacement(&self.state, word).unwrap_or_default();
        closers.replace_partial = self.partial;
        closers
    }
}

/// The terminal that a command name lexes to.
fn terminal(name: &str) -> Option<Terminal<'_>> {
    next_token(name, 0, false).map(|token| token.terminal())
}

/// The completion after `name`, if the state reads it and can be completed.
fn complete_with(state: &GrammarState, name: &str) -> Option<Closers> {
    let mut after = state.clone();
    after.feed(terminal(name)?).ok()?;
    Some(Writer::after(after, name).finish()).filter(|c| c.complete)
}

/// The control symbols that a lone `\` is tried as first.
const SYMBOLS: [&str; 4] = ["\\ ", "\\{", "\\|", "\\}"];

/// Names that begin with `word`, and whether the catalog blocks them.
fn names<'a>(state: &'a GrammarState, word: &str) -> Vec<(&'a str, bool)> {
    let mut names: Vec<(&str, bool)> = commands_with_prefix(word)
        .iter()
        .map(|c| (c.name, c.blocked.is_some()))
        .collect();
    let mut add = |name: &'a str| {
        if name.starts_with(word) {
            names.push((name, false));
        }
    };
    // `KaTeX`'s parser reads these two itself, so no table has them.
    add("\\begingroup");
    add("\\endgroup");
    let defs: &[Binding] = state.defs.as_deref().map_or(&[], Vec::as_slice);
    for binding in state.grammar.macros.iter().chain(defs) {
        if let Key::Name(name) = &binding.key {
            add(name);
        }
        // A call may be waiting for a delimiter that only its macro names.
        if let super::types::Meaning::Macro(definition) = &binding.meaning {
            let delimiters = definition.delimiters.iter().flatten();
            for token in definition.prefix.iter().chain(delimiters) {
                if let Tok::Name(name) = token {
                    add(name);
                }
            }
        }
    }
    names
}

/// Names that no table has, for a definition of a new one.
fn new_names(word: &str) -> [String; 3] {
    ["x", "y", "z"].map(|letter| format!("{word}{letter}"))
}

/// Whether the state reads `word`, or a longer name that starts with it.
fn acceptable(state: &GrammarState, word: &str) -> bool {
    let reads = |name: &str| terminal(name).is_some_and(|t| state.permits(t));
    word != "\\" && reads(word)
        || word == "\\" && SYMBOLS.iter().any(|s| reads(s))
        || names(state, word).iter().any(|&(name, _)| reads(name))
        || new_names(word).iter().any(|name| reads(name))
}

/// The word that takes the place of a partial one, with its closers.
fn replacement(state: &GrammarState, word: &str) -> Option<Closers> {
    if word == "\\" {
        if let Some(found) = SYMBOLS.iter().find_map(|s| complete_with(state, s)) {
            return Some(found);
        }
    }
    let mut names = names(state, word);
    // A blocked command is only written if nothing else fits what was typed.
    names.sort_unstable_by_key(|&(name, blocked)| (blocked, name.len(), name));
    let mut best: Option<(Closers, bool)> = None;
    for (name, blocked) in names {
        if let Some((found, found_blocked)) = &best {
            // No later name can give a shorter text.
            if blocked != *found_blocked || name.len() >= found.suffix.len() {
                break;
            }
        }
        if let Some(closers) = complete_with(state, name) {
            if best
                .as_ref()
                .is_none_or(|(found, _)| closers.suffix.len() < found.suffix.len())
            {
                best = Some((closers, blocked));
            }
        }
    }
    best.map(|(closers, _)| closers).or_else(|| {
        new_names(word)
            .iter()
            .find_map(|name| complete_with(state, name))
    })
}

/// Converts the byte spans of diagnostics to the caller's encoding.
pub(super) fn convert_diagnostics(
    source: &str,
    encoding: PositionEncoding,
    diagnostics: &mut [Diagnostic],
) {
    // Diagnostics need not be in source order, and counting from the start for
    // each would be quadratic: every offset is converted once, in order.
    let mut bytes: Vec<u32> = diagnostics
        .iter()
        .flat_map(|d| [Some(d.span), d.opener])
        .flatten()
        .flat_map(|span| [span.start, span.end])
        .collect();
    bytes.sort_unstable();
    bytes.dedup();
    let mut spans = Spans::new(source, encoding);
    let converted: Vec<u32> = bytes.iter().map(|&byte| spans.position(byte)).collect();
    let at = |byte| {
        let found = bytes.binary_search(&byte).ok();
        found
            .and_then(|i| converted.get(i))
            .copied()
            .unwrap_or(byte)
    };
    let convert = |span: Span| Span {
        start: at(span.start),
        end: at(span.end),
    };
    for diagnostic in diagnostics {
        diagnostic.span = convert(diagnostic.span);
        diagnostic.opener = diagnostic.opener.map(convert);
    }
}

/// Converts byte spans to the caller's encoding. Spans that come in source
/// order are converted without counting from the start each time.
struct Spans<'a> {
    source: &'a str,
    encoding: PositionEncoding,
    byte: usize,
    offset: usize,
}

impl<'a> Spans<'a> {
    fn new(source: &'a str, encoding: PositionEncoding) -> Self {
        Self {
            source,
            encoding,
            byte: 0,
            offset: 0,
        }
    }

    fn position(&mut self, byte: u32) -> u32 {
        let byte = byte as usize;
        let from = if byte < self.byte { 0 } else { self.byte };
        if from == 0 {
            self.offset = 0;
        }
        let between = self.source.get(from..byte).unwrap_or_default();
        self.offset += self.encoding.from_byte(between, between.len());
        self.byte = byte;
        u32::try_from(self.offset).unwrap_or(u32::MAX)
    }

    fn convert(&mut self, span: Span) -> Span {
        Span {
            start: self.position(span.start),
            end: self.position(span.end),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::convert_diagnostics;
    use crate::grammar::{Diagnostic, ErrorKind};
    use crate::{PositionEncoding, Span};

    #[test]
    fn spans_out_of_source_order_are_converted() {
        let source = "\u{1d465}ab";
        let at = |start| Diagnostic {
            span: Span {
                start,
                end: start + 1,
            },
            kind: ErrorKind::InvalidCharacter,
            opener: None,
        };
        let mut diagnostics = [at(5), at(4), at(5)];
        convert_diagnostics(source, PositionEncoding::Utf16, &mut diagnostics);
        let got: Vec<_> = diagnostics.iter().map(|d| d.span.start).collect();
        assert_eq!(got, [3, 2, 3]);
    }

    #[test]
    fn openers_are_converted_like_spans() {
        // U+1D465 is four bytes and two UTF-16 units.
        let source = "\u{1d465}{{x";
        let span = |start, end| Span { start, end };
        let open = |opener| Diagnostic {
            span: span(7, 7),
            kind: ErrorKind::Unclosed,
            opener: Some(opener),
        };
        let mut diagnostics = [open(span(5, 6)), open(span(4, 5))];
        convert_diagnostics(source, PositionEncoding::Utf16, &mut diagnostics);
        let got: Vec<_> = diagnostics.iter().map(|d| (d.span, d.opener)).collect();
        assert_eq!(
            got,
            [
                (span(5, 5), Some(span(3, 4))),
                (span(5, 5), Some(span(2, 3))),
            ]
        );
    }
}
