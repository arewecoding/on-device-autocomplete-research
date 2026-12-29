//! The diagnostics pass, its cache and the publish (design 9).

use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};

use katex_complete::{
    CheckRequest, Diagnostic as EngineDiagnostic, Engine, ErrorKind, MathMode, PositionEncoding,
};
use lsp_server::Notification;
use serde_json::Value;

use crate::capabilities::ClientCapabilities;
use crate::document::Document;
use crate::log::{Level, Logger};
use crate::messages::message;
use crate::position::{Encoding, LineIndex};
use crate::protocol::{
    self, Diagnostic, DiagnosticRelatedInformation, Location, Position, PublishDiagnosticsParams,
};
use crate::regions::{DocKind, MAX_REGION_BYTES, Region};

/// At most this many diagnostics for one document.
pub(crate) const MAX_DIAGNOSTICS: usize = 1000;

/// `DiagnosticSeverity` of the protocol.
const ERROR: u8 = 1;
const WARNING: u8 = 2;

/// In a test build, checking a formula with this panics.
#[cfg(test)]
const PANIC_IN_CHECK: &str = "katex-test-panic-in-check";

/// The first engine diagnostic of each formula of the last pass, by mode and
/// text. `None` inside: the formula is valid, or its check panicked.
#[derive(Default)]
pub(crate) struct Cache {
    results: HashMap<(MathMode, String), Option<EngineDiagnostic>>,
    /// How many formulas the engine was asked about.
    #[cfg(test)]
    checks: usize,
    /// How many positions of the last pass were counted from a line start.
    #[cfg(test)]
    full: usize,
}

/// Converts the bytes of a pass to positions. A byte later in the line of the
/// one before it is counted from there, so that many diagnostics on a long
/// line do not each count the line from its start.
struct Positions<'a> {
    index: &'a LineIndex,
    text: &'a str,
    encoding: Encoding,
    last: Option<(usize, Position)>,
    #[cfg(test)]
    full: usize,
}

impl<'a> Positions<'a> {
    fn new(index: &'a LineIndex, text: &'a str, encoding: Encoding) -> Self {
        Self {
            index,
            text,
            encoding,
            last: None,
            #[cfg(test)]
            full: 0,
        }
    }

    /// [`LineIndex::position`] of `byte`.
    fn at(&mut self, byte: usize) -> Position {
        let byte = byte.min(self.text.len());
        let near = self.last.and_then(|(from, position)| {
            let gap = self.text.get(from..byte)?;
            if gap.contains(['\n', '\r']) {
                return None;
            }
            let units = match self.encoding {
                Encoding::Utf8 => gap.len(),
                Encoding::Utf16 => gap.encode_utf16().count(),
                Encoding::Utf32 => gap.chars().count(),
            };
            let units = u32::try_from(units).unwrap_or(u32::MAX);
            Some(Position {
                line: position.line,
                character: position.character.saturating_add(units),
            })
        });
        let position = near.unwrap_or_else(|| {
            #[cfg(test)]
            {
                self.full += 1;
            }
            self.index.position(self.text, byte, self.encoding)
        });
        self.last = Some((byte, position));
        position
    }

    fn range(&mut self, start: usize, end: usize) -> protocol::Range {
        let start = self.at(start);
        protocol::Range {
            start,
            end: self.at(end),
        }
    }
}

/// The diagnostics of `document`'s current text; updates its cache. Whether
/// diagnostics are enabled is the caller's matter.
pub(crate) fn pass(
    document: &mut Document,
    client: &ClientCapabilities,
    logger: &Logger,
) -> Vec<Diagnostic> {
    let mut old = std::mem::take(&mut document.cache.results);
    let mut used = HashMap::new();
    let mut found = Vec::new();
    let mut positions = Positions::new(&document.index, &document.text, client.encoding);
    let checked = document.regions.closed.iter().filter(|region| region.check);
    for region in checked {
        if found.len() == MAX_DIAGNOSTICS {
            break;
        }
        if region.end.saturating_sub(region.start) > MAX_REGION_BYTES {
            continue;
        }
        let formula = region.text(&document.text);
        let key = (region.mode, formula.as_ref().to_owned());
        let first = *used.entry(key).or_insert_with_key(|key| {
            old.remove(key).unwrap_or_else(|| {
                #[cfg(test)]
                {
                    document.cache.checks += 1;
                }
                check(&document.engine, key.0, &key.1, logger)
            })
        });
        if let Some(first) = first {
            found.push(convert(
                document,
                &mut positions,
                region,
                &formula,
                first,
                client,
            ));
        }
    }
    #[cfg(test)]
    {
        document.cache.full = positions.full;
    }
    document.cache.results = used;
    found
}

/// The engine's first diagnostic of `formula`, with spans in bytes.
fn check(
    engine: &Engine,
    mode: MathMode,
    formula: &str,
    logger: &Logger,
) -> Option<EngineDiagnostic> {
    let request = CheckRequest::new(formula)
        .with_mode(mode)
        .with_encoding(PositionEncoding::Utf8);
    let result = catch_unwind(AssertUnwindSafe(|| {
        #[cfg(test)]
        assert!(!formula.contains(PANIC_IN_CHECK), "an injected panic");
        engine.check(&request)
    }));
    if let Ok(result) = result {
        // Only request macros can fail, and there are none.
        result.ok()?.diagnostics.first().copied()
    } else {
        let message = format!("checking a formula of {} bytes panicked", formula.len());
        logger.log(Level::Error, &message);
        None
    }
}

/// The protocol diagnostic for `found` in `region`, whose engine text is
/// `formula`.
fn convert(
    document: &Document,
    positions: &mut Positions<'_>,
    region: &Region,
    formula: &str,
    found: EngineDiagnostic,
    client: &ClientCapabilities,
) -> Diagnostic {
    // What the user has to close, if anything is still open.
    let span = found.opener.unwrap_or(found.span);
    let start = usize::try_from(span.start).unwrap_or(usize::MAX);
    let end = usize::try_from(span.end).unwrap_or(usize::MAX);
    // A control word's span takes the whitespace after it.
    let token = formula
        .get(start..end)
        .unwrap_or_default()
        .trim_end_matches(|c: char| c.is_ascii_whitespace());
    let mut token = token;
    // The engine's opener of an environment is `\begin` without its name.
    if found.kind == ErrorKind::Unclosed && token == "\\begin" {
        token = with_name(formula, start, token);
    }
    let end = if start < end {
        start + token.len()
    } else {
        end
    };
    // Converted before the formula's end, which is later in the text.
    let range = positions.range(
        region.start.saturating_add(start),
        region.start.saturating_add(end),
    );

    let latex_may_define = document.kind == DocKind::Latex
        && matches!(
            found.kind,
            ErrorKind::UnknownCommand | ErrorKind::UnknownEnvironment
        );
    let related_information = if found.kind == ErrorKind::Unclosed && client.related_information {
        vec![DiagnosticRelatedInformation {
            location: Location {
                uri: document.uri.clone(),
                range: positions.range(region.end, region.end),
            },
            message: "the formula ends here".to_owned(),
        }]
    } else {
        Vec::new()
    };
    Diagnostic {
        range,
        severity: if latex_may_define { WARNING } else { ERROR },
        code: code(found.kind),
        source: "katex",
        message: message(found.kind, token, found.opener.is_some()),
        related_information,
    }
}

/// `begin`, which is at `start` in `formula`, with the `{name}` after it if
/// that is on the same line.
fn with_name<'a>(formula: &'a str, start: usize, begin: &'a str) -> &'a str {
    let rest = formula.get(start + begin.len()..).unwrap_or_default();
    let name = rest.trim_start_matches([' ', '\t']);
    let close = name.find(['}', '\n', '\r']);
    match close {
        Some(close) if name.starts_with('{') && name[close..].starts_with('}') => {
            let length = begin.len() + (rest.len() - name.len()) + close + 1;
            formula.get(start..start + length).unwrap_or(begin)
        }
        _ => begin,
    }
}

/// The serde name of `kind`, as in the other adapters.
fn code(kind: ErrorKind) -> String {
    match serde_json::to_value(kind) {
        Ok(Value::String(name)) => name,
        _ => String::new(),
    }
}

/// The `textDocument/publishDiagnostics` notification. `version` is `None`
/// only after `didClose`.
pub(crate) fn publish(
    uri: &str,
    version: Option<i32>,
    diagnostics: Vec<Diagnostic>,
) -> Notification {
    Notification::new(
        "textDocument/publishDiagnostics".to_owned(),
        PublishDiagnosticsParams {
            uri: uri.to_owned(),
            version,
            diagnostics,
        },
    )
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use crossbeam_channel::unbounded;
    use katex_complete::Engine;
    use lsp_server::Message;
    use serde_json::{Value, json};

    use super::{MAX_DIAGNOSTICS, PANIC_IN_CHECK, Positions, pass};
    use crate::capabilities::ClientCapabilities;
    use crate::config::Settings;
    use crate::document::{Document, Env, engine_for};
    use crate::log::Logger;
    use crate::macros::Harvester;
    use crate::position::{Encoding, LineIndex};
    use crate::regions::{DocKind, MAX_REGION_BYTES};

    struct Fixture {
        base: Arc<Engine>,
        settings: Settings,
        harvester: Harvester,
        logger: Logger,
        client: ClientCapabilities,
    }

    impl Fixture {
        fn new() -> Self {
            let settings = Settings::default();
            Self {
                base: engine_for(&settings, Vec::new()).0,
                settings,
                harvester: Harvester::default(),
                logger: Logger::default(),
                client: ClientCapabilities::default(),
            }
        }

        fn env(&mut self) -> Env<'_> {
            Env {
                base: &self.base,
                settings: &self.settings,
                harvester: &mut self.harvester,
                logger: &self.logger,
            }
        }

        fn open(&mut self, kind: DocKind, text: &str) -> Document {
            Document::new("u".to_owned(), kind, 1, text.to_owned(), &mut self.env())
        }

        fn update(&mut self, document: &mut Document, text: &str) {
            document.update(document.version + 1, text.to_owned(), &mut self.env());
        }

        /// The diagnostics as JSON and the number of engine checks so far.
        fn pass(&self, document: &mut Document) -> (Vec<Value>, usize) {
            let found = pass(document, &self.client, &self.logger)
                .iter()
                .map(|one| serde_json::to_value(one).unwrap())
                .collect();
            (found, document.cache.checks)
        }
    }

    #[test]
    fn a_cache_hit_skips_the_engine() {
        let mut fixture = Fixture::new();
        let mut document = fixture.open(DocKind::Markdown, "$a^$ $b$ $a^$");
        let (first, checks) = fixture.pass(&mut document);
        assert_eq!((first.len(), checks), (2, 2));
        assert_eq!(fixture.pass(&mut document), (first.clone(), 2));

        // Moved formulas are not checked again, and get their new places.
        fixture.update(&mut document, "x $b$ $a^$ $c$");
        let (moved, checks) = fixture.pass(&mut document);
        assert_eq!((moved.len(), checks), (1, 3));
        assert_eq!(moved[0]["range"]["start"]["character"], 8);

        // The mode is part of the key.
        fixture.update(&mut document, "$$b$$");
        assert_eq!(fixture.pass(&mut document).1, 4);
        // The cache holds only what the last pass used.
        fixture.update(&mut document, "$b$");
        assert_eq!(fixture.pass(&mut document).1, 5);

        // New settings empty it.
        let analysis = document.reanalyse(&mut fixture.env());
        document.reconfigure(analysis);
        assert_eq!(fixture.pass(&mut document).1, 1);
    }

    #[test]
    fn a_new_macro_set_empties_the_cache() {
        let mut fixture = Fixture::new();
        let mut document = fixture.open(DocKind::Latex, "$\\RR$");
        assert_eq!(fixture.pass(&mut document).0.len(), 1);
        fixture.update(&mut document, "\\newcommand{\\RR}{R}\n$\\RR$");
        assert_eq!(fixture.pass(&mut document), (Vec::new(), 1));
    }

    #[test]
    fn trailing_whitespace_is_trimmed_from_a_range() {
        let mut fixture = Fixture::new();
        let mut document = fixture.open(DocKind::Markdown, "$$\n\\fo \t\r\n$$");
        let (found, _) = fixture.pass(&mut document);
        assert_eq!(
            found[0]["range"],
            json!({"start": {"line": 1, "character": 0}, "end": {"line": 1, "character": 3}})
        );
        assert_eq!(found[0]["message"], "Unknown command `\\fo`");
    }

    #[test]
    fn an_unknown_environment_is_a_warning_only_in_latex() {
        let mut fixture = Fixture::new();
        for (kind, severity) in [(DocKind::Latex, 2), (DocKind::Markdown, 1)] {
            let mut document = fixture.open(kind, "$$\\begin{foo}x\\end{foo}$$");
            let (found, _) = fixture.pass(&mut document);
            assert_eq!(found[0]["code"], "unknownEnvironment");
            assert_eq!(found[0]["severity"], severity);
        }
    }

    #[test]
    fn a_region_over_the_cap_is_not_checked() {
        let mut fixture = Fixture::new();
        let text = format!("$\\fo {}$", "a".repeat(MAX_REGION_BYTES));
        let mut document = fixture.open(DocKind::Markdown, &text);
        assert_eq!(fixture.pass(&mut document), (Vec::new(), 0));
    }

    #[test]
    fn a_document_has_at_most_a_thousand_diagnostics() {
        let mut fixture = Fixture::new();
        let text = "$a^$ ".repeat(MAX_DIAGNOSTICS + 5);
        let mut document = fixture.open(DocKind::Markdown, &text);
        assert_eq!(fixture.pass(&mut document).0.len(), MAX_DIAGNOSTICS);
    }

    #[test]
    fn positions_counted_along_a_line_are_those_of_the_index() {
        let text = "a\u{1d465}\u{e9}b\r\nc\u{1d465}\rde\n\n\u{e9}f";
        let index = LineIndex::new(text);
        for encoding in [Encoding::Utf8, Encoding::Utf16, Encoding::Utf32] {
            let mut positions = Positions::new(&index, text, encoding);
            // Ascending, repeated and back again, with bytes inside characters.
            let bytes = (0..=text.len() + 1).chain([3, 3, 1, text.len()]);
            for byte in bytes {
                let expected = index.position(text, byte, encoding);
                assert_eq!(positions.at(byte), expected, "{encoding:?} {byte}");
            }
        }
    }

    #[test]
    fn a_long_line_is_counted_from_its_start_once() {
        let mut fixture = Fixture::new();
        // Unclosed, so that each also has the position of its formula's end.
        let text = "\u{1d465} $\\frac{a$ $a^$ ".repeat(50);
        let mut document = fixture.open(DocKind::Markdown, &text);
        fixture.client.related_information = true;
        assert_eq!(fixture.pass(&mut document).0.len(), 100);
        assert_eq!(document.cache.full, 1);
    }

    #[test]
    fn a_panic_in_a_check_is_cached_and_logged_once() {
        let mut fixture = Fixture::new();
        let (sender, receiver) = unbounded();
        fixture.logger.connect(sender);
        let text = format!("${PANIC_IN_CHECK}$ $a^$");
        let mut document = fixture.open(DocKind::Markdown, &text);
        for _ in 0..2 {
            let (found, checks) = fixture.pass(&mut document);
            assert_eq!((found.len(), checks), (1, 2));
        }
        let logged: Vec<Value> = receiver
            .try_iter()
            .filter_map(|message| match message {
                Message::Notification(note) => Some(note.params["message"].clone()),
                _ => None,
            })
            .collect();
        let expected = format!(
            "checking a formula of {} bytes panicked",
            PANIC_IN_CHECK.len()
        );
        assert_eq!(logged, [json!(expected)]);
    }
}
