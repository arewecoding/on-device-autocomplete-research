//! A completion request, the engine and the `CompletionList` (design 8).

use std::panic::{AssertUnwindSafe, catch_unwind};

use katex_complete::{
    Candidate, CandidateKind, CompletionRequest, CompletionResponse, PositionEncoding, TriggerKind,
};

use crate::capabilities::ClientCapabilities;
use crate::config::Settings;
use crate::document::Document;
use crate::log::{Level, Logger};
use crate::position::Encoding;
use crate::protocol::{
    CompletionContext, CompletionItem, CompletionList, CompletionParams, Position, Range, TextEdit,
};
use crate::regions::{DocKind, MAX_REGION_BYTES, Region, lookup};

/// `CompletionItemKind` values.
const TEXT: u8 = 1;
const FUNCTION: u8 = 3;
const VARIABLE: u8 = 6;
const MODULE: u8 = 9;
const VALUE: u8 = 12;
const KEYWORD: u8 = 14;
const SNIPPET: u8 = 15;
const OPERATOR: u8 = 24;

/// `InsertTextFormat` values, and `InsertTextMode.asIs`.
const PLAIN_TEXT_FORMAT: u8 = 1;
const SNIPPET_FORMAT: u8 = 2;
const AS_IS: u8 = 1;

/// The answer for `document`, which is the one `params` names. `None` is
/// `null`: the cursor is not in math, or the engine failed.
pub(crate) fn complete(
    document: &Document,
    params: &CompletionParams,
    client: &ClientCapabilities,
    settings: &Settings,
    logger: &Logger,
) -> Option<CompletionList> {
    if document.kind == DocKind::Off {
        return None;
    }
    let text = document.text.as_str();
    let cursor = document
        .index
        .offset(text, params.position, client.encoding);
    let region = lookup(&document.regions, text, cursor)?;
    if region.end.saturating_sub(region.start) > MAX_REGION_BYTES {
        return None;
    }
    let source = region.text(text);
    let request = CompletionRequest::new(source.as_ref(), cursor.checked_sub(region.start)?)
        .with_encoding(PositionEncoding::Utf8)
        .with_mode(region.mode)
        .with_trigger(trigger(params.context.as_ref(), text.get(..cursor)?))
        .with_max_candidates(settings.max_candidates);
    let response = match catch_unwind(AssertUnwindSafe(|| document.engine.complete(&request))) {
        Ok(Ok(response)) => response,
        // Neither the error nor the panic is quoted: it may name the text.
        Ok(Err(_)) => {
            logger.log(Level::Error, "completion failed: a macro cannot be used");
            return None;
        }
        Err(_) => {
            logger.log(Level::Error, "the completion engine panicked");
            return None;
        }
    };
    Some(list(document, &region, cursor, response, client, logger))
}

/// The engine's trigger (design 8.4). `before` is the text up to the cursor.
/// Only an invoked request that does not follow an ASCII letter or digit is
/// one: editors also call a request made by typing a word "invoked".
fn trigger(context: Option<&CompletionContext>, before: &str) -> TriggerKind {
    let invoked = context.is_some_and(|context| context.trigger_kind == 1);
    let in_word = before
        .chars()
        .next_back()
        .is_some_and(|c| c.is_ascii_alphanumeric());
    if invoked && !in_word {
        TriggerKind::Invoked
    } else {
        TriggerKind::Automatic
    }
}

/// The list for `response`, whose positions are bytes of `region`.
fn list(
    document: &Document,
    region: &Region,
    cursor: usize,
    response: CompletionResponse,
    client: &ClientCapabilities,
    logger: &Logger,
) -> CompletionList {
    let text = document.text.as_str();
    let position = document.index.position(text, cursor, client.encoding);
    // Both read a whole line or more, so neither is done once per item, and
    // the continuation only for a list that has a use for it.
    let multiline = response
        .candidates
        .iter()
        .any(|candidate| candidate.edit.new_text.contains('\n'));
    let continuation = if multiline {
        continuation(document, region, cursor, client)
    } else {
        String::new()
    };
    let mut words = false;
    let mut items = Vec::with_capacity(response.candidates.len());
    for (rank, candidate) in response.candidates.into_iter().enumerate() {
        let span = candidate.edit.range;
        let bytes = region.start + span.start as usize..region.start + span.end as usize;
        let Some(range) = line_range(text, bytes, cursor, position, client.encoding) else {
            logger.log(
                Level::Debug,
                "dropped an item whose range is not on the cursor's line or misses the cursor",
            );
            continue;
        };
        words |= matches!(
            candidate.kind,
            CandidateKind::Command
                | CandidateKind::Snippet
                | CandidateKind::Environment
                | CandidateKind::Delimiter
                | CandidateKind::Macro
        );
        let preselect = rank == 0 && response.preselect && client.preselect_support;
        items.push(item(
            candidate,
            rank,
            range,
            preselect,
            &continuation,
            client,
        ));
    }
    CompletionList {
        is_incomplete: !items.is_empty() && (response.is_incomplete || words),
        items,
    }
}

/// The positions of the document bytes `bytes`, if an item may replace them: a
/// single line that contains `cursor` (design 8.1), whose position is `at`.
/// They are counted from the cursor, so a long line is not read once per item.
fn line_range(
    text: &str,
    bytes: std::ops::Range<usize>,
    cursor: usize,
    at: Position,
    encoding: Encoding,
) -> Option<Range> {
    let units = |bytes: std::ops::Range<usize>| {
        let part = text.get(bytes)?;
        if part.contains(['\n', '\r']) {
            return None;
        }
        u32::try_from(match encoding {
            Encoding::Utf8 => part.len(),
            Encoding::Utf16 => part.encode_utf16().count(),
            Encoding::Utf32 => part.chars().count(),
        })
        .ok()
    };
    let character = |character| Position {
        line: at.line,
        character,
    };
    Some(Range {
        start: character(at.character.checked_sub(units(bytes.start..cursor)?)?),
        end: character(at.character.checked_add(units(cursor..bytes.end)?)?),
    })
}

/// One item (design 8.2).
fn item(
    candidate: Candidate,
    rank: usize,
    range: Range,
    preselect: bool,
    continuation: &str,
    client: &ClientCapabilities,
) -> CompletionItem {
    let multiline = candidate.edit.new_text.contains('\n');
    let snippet = client.snippet_support && (multiline || !candidate.tab_stops.is_empty());
    let new_text = if snippet {
        candidate.lsp_snippet(PositionEncoding::Utf8)
    } else {
        candidate.edit.new_text.clone()
    };
    // Helix parses the text of an item of kind `Snippet` as a snippet whatever
    // its format, which would turn a `\\` or a `\}` of plain text into `\` or `}`.
    let kind = match item_kind(candidate.kind, client.completion_item_kinds.as_deref()) {
        SNIPPET if !snippet => FUNCTION,
        kind => kind,
    };
    CompletionItem {
        kind,
        label: candidate.label,
        detail: candidate.detail,
        filter_text: candidate.filter_text,
        sort_text: format!("{rank:04}"),
        preselect: preselect.then_some(true),
        insert_text_format: if snippet {
            SNIPPET_FORMAT
        } else {
            PLAIN_TEXT_FORMAT
        },
        text_edit: TextEdit {
            range,
            new_text: new_text.replace('\n', continuation),
        },
        insert_text_mode: (multiline && client.insert_text_mode_as_is).then_some(AS_IS),
    }
}

/// The `CompletionItemKind` of `kind` for a client that lists `supported`
/// (design 8.3). Only `Operator` has a fallback; it is also the only kind
/// past the 18 that a client without a list is taken to know.
fn item_kind(kind: CandidateKind, supported: Option<&[u8]>) -> u8 {
    match kind {
        CandidateKind::Command => FUNCTION,
        CandidateKind::Snippet | CandidateKind::Wrap => SNIPPET,
        CandidateKind::Environment => MODULE,
        CandidateKind::Delimiter | CandidateKind::Script => {
            if supported.is_some_and(|kinds| kinds.contains(&OPERATOR)) {
                OPERATOR
            } else {
                KEYWORD
            }
        }
        CandidateKind::Closer => KEYWORD,
        CandidateKind::Macro => VARIABLE,
        CandidateKind::Formula => VALUE,
        _ => TEXT,
    }
}

/// The first line ending of `text`, `\n` if it has none.
fn line_ending(text: &str) -> &'static str {
    match text.find(['\r', '\n']).and_then(|at| text.get(at..)) {
        Some(rest) if rest.starts_with("\r\n") => "\r\n",
        Some(rest) if rest.starts_with('\r') => "\r",
        _ => "\n",
    }
}

/// What a `\n` of a new text becomes (design 8.2): a line break and a prefix
/// from the cursor's line. The prefix is the line's indentation, for a client
/// that inserts text as it is, and in Markdown its quote markers. A list marker
/// before the formula becomes spaces.
///
/// The line break is `\n` in a snippet, which every multi-line item is for a
/// client with snippet support: VS Code and Helix write the document's line
/// ending for it, and Neovim's `vim.snippet` splits only on `\n`, so a `\r`
/// would stay in the line. In plain text it is the document's first line ending,
/// because Helix inserts plain text as it is.
fn continuation(
    document: &Document,
    region: &Region,
    cursor: usize,
    client: &ClientCapabilities,
) -> String {
    let text = document.text.as_str();
    let mut continuation = String::from(if client.snippet_support {
        "\n"
    } else {
        line_ending(text)
    });

    let before = text.get(..cursor).unwrap_or_default();
    let start = before.rfind(['\n', '\r']).map_or(0, |at| at + 1);
    let line = text.get(start..).unwrap_or_default();
    let line = line.split(['\n', '\r']).next().unwrap_or_default();
    let indent = line.len() - line.trim_start_matches([' ', '\t']).len();
    if client.insert_text_mode_as_is {
        continuation.push_str(line.get(..indent).unwrap_or_default());
    }
    if document.kind != DocKind::Markdown {
        return continuation;
    }
    // Inside a region the extractor has marked the quote markers; a `>` or a
    // `-` that it did not take is math. On the opener's line the markers stand
    // before the region.
    let end = if start >= region.start {
        region
            .masked
            .iter()
            .filter(|mask| start <= mask.start && mask.start < start + line.len())
            .map(|mask| mask.end - start)
            .max()
            .unwrap_or(0)
    } else {
        markers_end(line)
    };
    continuation.extend(
        line.get(indent..end)
            .unwrap_or_default()
            .chars()
            .map(|c| if matches!(c, '>' | '\t') { c } else { ' ' }),
    );
    continuation
}

/// The end of the markers that start `line`: indentation, list markers, then
/// `(>[ \t]?)*` (design 7.1).
fn markers_end(line: &str) -> usize {
    let mut rest = line.trim_start_matches([' ', '\t']);
    loop {
        let after = rest.strip_prefix(['-', '*', '+']).or_else(|| {
            let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
            let after = rest.get(digits..)?.strip_prefix(['.', ')'])?;
            (1..=9).contains(&digits).then_some(after)
        });
        match after {
            Some(after) if after.starts_with([' ', '\t']) => {
                rest = after.trim_start_matches([' ', '\t']);
            }
            _ => break,
        }
    }
    while let Some(after) = rest.strip_prefix('>') {
        rest = after.strip_prefix([' ', '\t']).unwrap_or(after);
    }
    line.len() - rest.len()
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use katex_complete::{CandidateKind, CompletionRequest, Engine, TriggerKind};
    use serde_json::{Value, json};

    use super::{complete, item_kind, line_range, list, trigger};
    use crate::capabilities::ClientCapabilities;
    use crate::config::Settings;
    use crate::document::{Document, Env, engine_for};
    use crate::log::Logger;
    use crate::macros::Harvester;
    use crate::position::{Encoding, LineIndex};
    use crate::protocol::{CompletionContext, CompletionParams};
    use crate::regions::{DocKind, lookup};

    fn open(kind: DocKind, text: &str) -> (Document, Arc<Engine>) {
        let settings = Settings::default();
        let base = engine_for(&settings, Vec::new()).0;
        let mut env = Env {
            base: &base,
            settings: &settings,
            harvester: &mut Harvester::default(),
            logger: &Logger::default(),
        };
        let document = Document::new("u".to_owned(), kind, 1, text.to_owned(), &mut env);
        (document, base)
    }

    fn params(line: u32, character: u32) -> CompletionParams {
        serde_json::from_value(json!({
            "textDocument": {"uri": "u"},
            "position": {"line": line, "character": character}
        }))
        .unwrap()
    }

    /// The new text of the first item at `line:character` of `text`.
    fn first_text(kind: DocKind, text: &str, at: (u32, u32), as_is: bool) -> String {
        let client = ClientCapabilities {
            snippet_support: true,
            insert_text_mode_as_is: as_is,
            ..ClientCapabilities::default()
        };
        first_text_for(&client, kind, text, at)
    }

    /// The same for `client`.
    fn first_text_for(
        client: &ClientCapabilities,
        kind: DocKind,
        text: &str,
        at: (u32, u32),
    ) -> String {
        let (document, _) = open(kind, text);
        let list = complete(
            &document,
            &params(at.0, at.1),
            client,
            &Settings::default(),
            &Logger::default(),
        )
        .unwrap();
        list.items[0].text_edit.new_text.clone()
    }

    #[test]
    fn every_candidate_kind_has_a_mapping() {
        let source = include_str!("../../katex-complete/src/engine/types.rs");
        let body = source
            .split_once("pub enum CandidateKind {")
            .and_then(|(_, rest)| rest.split_once('}'))
            .unwrap()
            .0;
        let mut seen = 0;
        for line in body.lines().map(str::trim) {
            if line.is_empty() || line.starts_with("//") || line.starts_with("#[") {
                continue;
            }
            let name = line.trim_end_matches(',');
            let camel = name[..1].to_ascii_lowercase() + &name[1..];
            let kind: CandidateKind = serde_json::from_value(Value::String(camel)).unwrap();
            assert_ne!(item_kind(kind, None), 1, "no mapping for {name}");
            seen += 1;
        }
        assert!(seen >= 9, "read {seen} variants");
    }

    #[test]
    fn only_snippet_text_has_the_snippet_kind() {
        for snippet_support in [false, true] {
            let client = ClientCapabilities {
                snippet_support,
                ..ClientCapabilities::default()
            };
            let (document, _) = open(DocKind::Markdown, "$\\left$");
            let items = complete(
                &document,
                &params(0, 6),
                &client,
                &Settings::default(),
                &Logger::default(),
            )
            .unwrap()
            .items;
            assert!(items.iter().any(|item| item.label.starts_with("\\left")));
            for item in &items {
                assert_eq!(
                    item.kind == super::SNIPPET,
                    item.insert_text_format == super::SNIPPET_FORMAT,
                    "{} with snippet support {snippet_support}",
                    item.label
                );
            }
        }
    }

    #[test]
    fn kinds_and_the_operator_fallback() {
        use CandidateKind as K;
        let table = [
            (K::Command, 3),
            (K::Snippet, 15),
            (K::Wrap, 15),
            (K::Environment, 9),
            (K::Delimiter, 24),
            (K::Script, 24),
            (K::Closer, 14),
            (K::Macro, 6),
            (K::Formula, 12),
        ];
        let all: Vec<u8> = (1..=25).collect();
        for (kind, expected) in table {
            assert_eq!(item_kind(kind, Some(&all)), expected, "{kind:?}");
            // A list without 24, an empty one and none at all.
            let fallback = if expected == 24 { 14 } else { expected };
            for supported in [Some(&all[..18]), Some(&[][..]), None] {
                assert_eq!(item_kind(kind, supported), fallback, "{kind:?}");
            }
        }
    }

    #[test]
    fn the_trigger_table() {
        use TriggerKind::{Automatic, Invoked};
        let cases = [
            (Some(1), "\\frac{a ", Invoked),
            (Some(1), "\\frac{", Invoked),
            (Some(1), "", Invoked),
            (Some(1), "é", Invoked),
            (Some(1), "\\frac{a", Automatic),
            (Some(1), "x^2", Automatic),
            (Some(2), "{", Automatic),
            (Some(3), " ", Automatic),
            (Some(0), " ", Automatic),
            (None, " ", Automatic),
        ];
        for (kind, before, expected) in cases {
            let context = kind.map(|trigger_kind| CompletionContext {
                trigger_kind,
                trigger_character: None,
            });
            assert_eq!(
                trigger(context.as_ref(), before),
                expected,
                "{kind:?} {before}"
            );
        }
    }

    #[test]
    fn the_continuation_takes_the_indentation_only_with_as_is() {
        use DocKind::{Latex, Markdown};
        // (kind, text, cursor, the prefix without and with `asIs`)
        let cases = [
            (Markdown, "$$\n\\begin{al\n$$", (1, 9), "", ""),
            (Markdown, "  $$\n  \\begin{al\n  $$", (1, 11), "", "  "),
            (Markdown, "> $$\n> \\begin{al\n> $$", (1, 11), "> ", "> "),
            (Markdown, "  > $$\n  > \\begin{al", (1, 13), "> ", "  > "),
            (Markdown, "> > $$ \\begin{al", (0, 16), "> > ", "> > "),
            (Markdown, "- > $$ \\begin{al", (0, 16), "  > ", "  > "),
            // Without a quote around the formula, `>` is math.
            (Markdown, "$$\n> \\begin{al\n$$", (1, 11), "", ""),
            // LaTeX has no quotes.
            (Latex, "\\[\n\t> \\begin{al\n\\]", (1, 12), "", "\t"),
            // A list marker on the opener's line, with no quote.
            (Markdown, "- $$ \\begin{al", (0, 14), "  ", "  "),
            (Markdown, "1. $$ \\begin{al", (0, 15), "   ", "   "),
            (Markdown, "  - $$ \\begin{al", (0, 16), "  ", "    "),
            // Inside the formula, `-` is math.
            (Markdown, "$$\n- \\begin{al\n$$", (1, 11), "", ""),
        ];
        for (kind, text, at, without, with) in cases {
            for (as_is, prefix) in [(false, without), (true, with)] {
                assert_eq!(
                    first_text(kind, text, at, as_is),
                    format!("aligned\\}}\n{prefix}  $1\n{prefix}\\\\end{{aligned\\}}"),
                    "{text:?} {as_is}"
                );
            }
        }
    }

    #[test]
    fn a_snippet_breaks_lines_with_lf_alone() {
        for (text, at) in [
            ("a\r\n> $$\r\n> \\begin{al\n> $$", (2, 11)),
            ("a\r> $$\r> \\begin{al\r> $$", (2, 11)),
        ] {
            assert_eq!(
                first_text(DocKind::Markdown, text, at, false),
                "aligned\\}\n>   $1\n> \\\\end{aligned\\}",
                "{text:?}"
            );
        }
    }

    #[test]
    fn plain_text_breaks_lines_with_the_first_line_ending() {
        let client = ClientCapabilities::default();
        let cases = [
            ("$$\n\\begin{al\n$$", (1, 9), "\n"),
            ("$$\r\n\\begin{al\r\n$$", (1, 9), "\r\n"),
            ("$$\r\\begin{al\r$$", (1, 9), "\r"),
            ("a\rb\r\n\r\n$$\r\n\\begin{al", (4, 9), "\r"),
        ];
        for (text, at, end) in cases {
            assert_eq!(
                first_text_for(&client, DocKind::Markdown, text, at),
                format!("aligned}}{end}  {end}\\end{{aligned}}"),
                "{text:?}"
            );
        }
    }

    #[test]
    fn a_range_is_counted_from_the_cursor() {
        let text = "a\r\n\u{e9}\u{1d465} \u{e9}\u{1d465}z\nb";
        let index = LineIndex::new(text);
        // The second line is bytes 3..17, and the cursor is after its space.
        let cursor = 10;
        for encoding in [Encoding::Utf8, Encoding::Utf16, Encoding::Utf32] {
            let at = index.position(text, cursor, encoding);
            let found = |bytes| line_range(text, bytes, cursor, at, encoding);
            for bytes in [3..17, 9..12, 10..10, 10..17] {
                let expected = index.range(text, bytes.clone(), encoding);
                assert_eq!(found(bytes), Some(expected), "{encoding:?}");
            }
            // Short of the cursor, past it, over a line end, inside a
            // character and past the text.
            for bytes in [3..9, 12..17, 0..12, 9..19, 4..12, 9..99] {
                assert_eq!(found(bytes.clone()), None, "{encoding:?} {bytes:?}");
            }
        }
    }

    /// The engine never gives such a range, so one is made here.
    #[test]
    fn an_item_outside_the_cursors_line_is_dropped() {
        let (document, base) = open(DocKind::Markdown, "$$\n\\al\n$$");
        let region = lookup(&document.regions, &document.text, 6).unwrap();
        let source = region.text(&document.text);
        let request = CompletionRequest::new(source.as_ref(), 6 - region.start);
        let response = base.complete(&request).unwrap();
        assert!(response.candidates.len() > 1);
        let client = ClientCapabilities::default();
        let logger = Logger::default();
        let count = response.candidates.len();

        // Over a line end, and short of the cursor.
        for (start, end) in [(0, 4), (1, 2)] {
            let mut bad = response.clone();
            bad.candidates[0].edit.range.start = start;
            bad.candidates[0].edit.range.end = end;
            let list = list(&document, &region, 6, bad, &client, &logger);
            assert_eq!(list.items.len(), count - 1);
            assert_eq!(list.items[0].sort_text, "0001");
        }
        let mut none = response;
        for candidate in &mut none.candidates {
            candidate.edit.range.start = 0;
        }
        let list = list(&document, &region, 6, none, &client, &logger);
        assert!(list.items.is_empty());
        assert!(!list.is_incomplete);
    }
}
