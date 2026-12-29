//! Robustness of the engine (`docs/rust-engine-design.md`, section 13.4):
//! seeded random requests over the corpus and mutations of it.
//!
//! A default run samples the rows and takes about half a minute in a debug
//! build. The ignored tests take every row:
//!
//! ```sh
//! cargo test --release -p katex-complete --test engine_fuzz -- --ignored
//! ```
//!
//! `KATEX_FUZZ_SEED` changes what is sampled and how rows are mutated.

use std::path::PathBuf;

use katex_catalog::{commands, environments};
use katex_complete::grammar::{Grammar, feed_source};
use katex_complete::{
    Candidate, CandidateProvider, CandidateSource, CompletionContext, CompletionRequest,
    CompletionResponse, Engine, EngineConfig, Macro, MathMode, PositionEncoding, Proposal,
    RequestContext, Span, Strictness, TabStop, TriggerKind,
};

#[path = "support/json.rs"]
mod json;

const UTF8: PositionEncoding = PositionEncoding::Utf8;
const UTF16: PositionEncoding = PositionEncoding::Utf16;

/// What is inserted into rows: characters of two to four bytes, and what opens,
/// closes or separates something.
const PIECES: [&str; 40] = [
    "\u{1d465}",
    "\u{1f600}",
    "\u{e9}",
    "\u{4e2d}",
    "e\u{301}",
    "\\",
    "\\\\",
    "{",
    "}",
    "[",
    "]",
    "$",
    "&",
    "^",
    "_",
    "%",
    "#",
    "~",
    "'",
    " ",
    "\n",
    "\\al",
    "\\beg",
    "\\begin{",
    "\\end{",
    "\\begin{matrix}",
    "\\end{matrix}",
    "\\left",
    "\\right",
    "\\text{",
    "\\over",
    "\\limits",
    "\\verb|",
    "\\url{",
    "\\def\\a#1{",
    "\\color{",
    "\\kern",
    "\\char",
    "\\sum",
    "*",
];

/// `SplitMix64`, which needs no dependency.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut value = self.0;
        value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        value ^ (value >> 31)
    }

    /// A number under `bound`, which is not zero.
    fn below(&mut self, bound: usize) -> usize {
        usize::try_from(self.next() % bound as u64).unwrap_or(0)
    }

    fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len())]
    }
}

fn seed() -> u64 {
    let given = std::env::var("KATEX_FUZZ_SEED").ok();
    given.and_then(|s| s.parse().ok()).unwrap_or(0x004b_6154)
}

/// The sources of the corpus and of the check fixtures, each with whether it
/// is display math.
fn corpus() -> Vec<(String, MathMode)> {
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let mut files = vec![fixtures.join("corpus.jsonl")];
    let check = std::fs::read_dir(fixtures.join("check")).unwrap_or_else(|e| panic!("{e}"));
    let mut check: Vec<PathBuf> = check.filter_map(|e| Some(e.ok()?.path())).collect();
    check.sort();
    files.append(&mut check);
    let mut rows = Vec::new();
    for file in files {
        let text = std::fs::read_to_string(&file).unwrap_or_else(|e| panic!("{e}"));
        for line in text.lines() {
            let Some(source) = json::field(line, "source").and_then(json::json_string) else {
                continue;
            };
            let display = json::field(line, "display").is_some_and(|d| d.starts_with("true"));
            let mode = if display {
                MathMode::Display
            } else {
                MathMode::Inline
            };
            rows.push((source, mode));
        }
    }
    assert!(rows.len() > 15_000, "{} rows", rows.len());
    rows
}

fn offset(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

fn span(start: usize, end: usize) -> Span {
    Span {
        start: offset(start),
        end: offset(end),
    }
}

/// A provider that proposes what no careful one would, the same for the same
/// context.
struct Hostile;

impl CandidateProvider for Hostile {
    fn propose(&self, context: &CompletionContext<'_>, out: &mut Vec<Proposal>) {
        let mut random = Random((context.source.len() as u64) << 20 ^ context.cursor as u64);
        let length = context.source.len();
        for _ in 0..8 {
            // Any offsets: inside a character, past the end, reversed.
            let any = |random: &mut Random| match random.below(8) {
                0 => u32::MAX,
                1 => offset(length + 1 + random.below(4)),
                2 | 3 => offset(random.below(length + 1)),
                4 => context.replace.start,
                5 => context.replace.end,
                _ => offset(context.cursor),
            };
            let replace = if random.below(2) == 0 {
                context.replace
            } else {
                Span {
                    start: any(&mut random),
                    end: any(&mut random),
                }
            };
            let mut new_text = String::new();
            if random.below(2) == 0 {
                let typed = context
                    .source
                    .get(context.replace.start as usize..context.cursor);
                new_text.push_str(typed.unwrap_or_default());
            }
            for _ in 0..random.below(4) {
                let piece: [&str; 8] = [
                    "a",
                    "\\alpha",
                    "{}",
                    "$",
                    "}",
                    "\u{1d465}",
                    "\\frac{\u{4e2d}}{}",
                    "\\text{\\$}",
                ];
                new_text.push_str(random.pick::<&str>(&piece));
            }
            let stops = (0..random.below(3))
                .map(|index| {
                    let bound = new_text.len() + 3;
                    let range = span(random.below(bound), random.below(bound));
                    TabStop::new(u8::try_from(index + 1).unwrap_or(1), range)
                })
                .collect();
            let confidence = *random.pick(&[
                f32::NAN,
                f32::INFINITY,
                f32::NEG_INFINITY,
                -1.0,
                0.0,
                0.5,
                1.0,
                7.0,
            ]);
            let source = *random.pick(&[
                CandidateSource::Model,
                CandidateSource::Memory,
                CandidateSource::Other,
            ]);
            out.push(
                Proposal::new(replace, new_text, source)
                    .with_tab_stops(stops)
                    .with_confidence(confidence),
            );
        }
    }
}

/// The engines that requests are made of.
struct Engines(Vec<Engine>);

impl Engines {
    fn new() -> Self {
        let build = |config: EngineConfig| Engine::new(config).unwrap_or_else(|e| panic!("{e}"));
        let macros = vec![
            Macro::new("\\RR", "\\mathbb{R}"),
            Macro::new("\\pair", "(#1, #2)"),
        ];
        let hosted = EngineConfig::default()
            .with_strictness(Strictness::Error)
            .with_macros(macros);
        Self(vec![
            build(EngineConfig::default()),
            build(EngineConfig::default()).with_provider(Box::new(Hostile)),
            build(hosted),
        ])
    }
}

/// Where `range`, in `encoding` units, is in bytes. It must be one of the
/// text, on character boundaries.
fn in_bytes(text: &str, encoding: PositionEncoding, range: Span, what: &str) -> Span {
    let byte = |units: u32| {
        let byte = encoding.to_byte(text, units as usize);
        // `to_byte` clamps and rounds down.
        assert_eq!(
            encoding.from_byte(text, byte),
            units as usize,
            "{what}: {units} is not a boundary of {text:?}"
        );
        byte
    };
    assert!(range.start <= range.end, "{what}: {range:?} of {text:?}");
    span(byte(range.start), byte(range.end))
}

/// A candidate with its ranges in bytes, once they are checked.
fn normal(
    source: &str,
    encoding: PositionEncoding,
    cursor: usize,
    mut candidate: Candidate,
) -> Candidate {
    let snippet = candidate.lsp_snippet(encoding);
    let text = candidate.edit.new_text.clone();
    let range = in_bytes(source, encoding, candidate.edit.range, "edit");
    assert!(
        range.start as usize <= cursor && cursor <= range.end as usize,
        "{range:?} leaves out the cursor {cursor} of {source:?}"
    );
    candidate.edit.range = range;
    for stop in &mut candidate.tab_stops {
        stop.range = in_bytes(&text, encoding, stop.range, "tab stop");
    }
    assert!(
        (0.0..=1.0).contains(&candidate.score),
        "score {} for {source:?}",
        candidate.score
    );
    check_snippet(&snippet, &candidate);
    candidate
}

/// A snippet reads back as the new text, unless stops overlap, which leaves
/// one of them out.
fn check_snippet(snippet: &str, candidate: &Candidate) {
    let mut text = String::new();
    let mut chars = snippet.chars().peekable();
    let mut in_filler = false;
    while let Some(c) = chars.next() {
        match c {
            '\\' => text.extend(chars.next()),
            '$' => {
                let braced = chars.next_if_eq(&'{').is_some();
                let mut digits = 0;
                while chars.next_if(char::is_ascii_digit).is_some() {
                    digits += 1;
                }
                assert!(digits > 0, "a bare `$` in {snippet:?}");
                if braced && chars.next_if_eq(&':').is_some() {
                    in_filler = true;
                } else if braced {
                    assert_eq!(chars.next(), Some('}'), "{snippet:?}");
                }
            }
            '}' => {
                assert!(in_filler, "a bare `}}` in {snippet:?}");
                in_filler = false;
            }
            _ => text.push(c),
        }
    }
    assert_eq!(text, candidate.edit.new_text, "{snippet:?}");
}

/// A response with everything in bytes, once it is checked.
fn checked(
    source: &str,
    encoding: PositionEncoding,
    cursor: usize,
    limit: usize,
    mut response: CompletionResponse,
) -> CompletionResponse {
    assert!(response.candidates.len() <= limit, "{source:?}");
    response.replace = in_bytes(source, encoding, response.replace, "replace");
    let candidates = std::mem::take(&mut response.candidates);
    response.candidates = candidates
        .into_iter()
        .map(|c| normal(source, encoding, cursor, c))
        .collect();
    response.close = response
        .close
        .take()
        .map(|c| normal(source, encoding, cursor, c));
    let ordered = response
        .candidates
        .windows(2)
        .all(|w| w[0].score >= w[1].score);
    assert!(ordered, "not best first for {source:?}");
    response
}

/// Whether the grammar reads all of `source`.
fn reads(grammar: &std::sync::Arc<Grammar>, source: &str) -> bool {
    feed_source(&mut grammar.start(), source).is_ok()
}

/// One request at `selection`, in bytes that may be anywhere, in both
/// encodings. Returns the number of candidates.
fn run(
    engine: &Engine,
    source: &str,
    selection: (usize, usize),
    mode: MathMode,
    trigger: TriggerKind,
    limit: usize,
) -> usize {
    let request = |encoding: PositionEncoding, selection: Span| {
        CompletionRequest::new(source, 0)
            .with_selection(selection)
            .with_encoding(encoding)
            .with_mode(mode)
            .with_trigger(trigger)
            .with_max_candidates(limit)
    };
    let complete = |request: &CompletionRequest<'_>| {
        engine
            .complete(request)
            .unwrap_or_else(|e| panic!("{e}: {source:?}"))
    };
    // Past the end and inside a character, as a careless host might.
    let raw = span(selection.0, selection.1);
    let bytes = complete(&request(UTF8, raw));
    let floor = |byte: usize| UTF8.to_byte(source, byte);
    let (a, b) = (floor(selection.0), floor(selection.1));
    let cursor = a.max(b);
    let units = |byte: usize| offset(UTF16.from_byte(source, byte));
    let floored = Span {
        start: units(a),
        end: units(b),
    };
    let wide = complete(&request(UTF16, floored));
    // Between the two units of a character, or past the end, which count as
    // the boundary before.
    let careless = |raw: usize| {
        let byte = floor(raw);
        let next = source[byte..].chars().next();
        match next {
            Some(c) if c.len_utf16() == 2 => units(byte) + 1,
            Some(_) => units(byte),
            None => units(byte).saturating_add(offset(raw - byte)),
        }
    };
    let unfloored = Span {
        start: careless(selection.0),
        end: careless(selection.1),
    };
    if unfloored != floored {
        let again = complete(&request(UTF16, unfloored));
        assert_eq!(again, wide, "{source:?} at {unfloored:?} in UTF-16");
    }
    let bytes = checked(source, UTF8, cursor, limit, bytes);
    let wide = checked(source, UTF16, cursor, limit, wide);
    assert_eq!(bytes, wide, "{source:?} at {selection:?}");

    // A formula that reads is not broken (section 8).
    let grammar = engine.grammar(mode);
    if reads(grammar, source) {
        for candidate in bytes.candidates.iter().chain(&bytes.close) {
            let range = candidate.edit.range;
            let applied = [
                &source[..range.start as usize],
                &candidate.edit.new_text,
                &source[range.end as usize..],
            ]
            .concat();
            assert!(
                reads(grammar, &applied),
                "{:?} at {selection:?} of {source:?} gives {applied:?}",
                candidate.edit.new_text
            );
        }
    }

    let context = engine
        .context(&request(UTF8, raw))
        .unwrap_or_else(|e| panic!("{e}"));
    if let Some(context) = context {
        let view = context.view();
        assert!(view.source.is_char_boundary(view.cursor));
        assert!(view.replace.start as usize <= view.cursor);
        assert!(view.cursor <= view.replace.end as usize);
    }
    bytes.candidates.len()
}

fn trigger(random: &mut Random) -> TriggerKind {
    *random.pick(&[TriggerKind::Automatic, TriggerKind::Invoked])
}

/// A boundary of `source`.
fn boundary(random: &mut Random, source: &str) -> usize {
    UTF8.to_byte(source, random.below(source.len() + 1))
}

/// A row changed in one to four places.
fn mutated(random: &mut Random, rows: &[(String, MathMode)], source: &str) -> String {
    let mut text = source.to_owned();
    for _ in 0..=random.below(4) {
        let (a, b) = (boundary(random, &text), boundary(random, &text));
        let (from, to) = (a.min(b), a.max(b));
        match random.below(6) {
            0 => text.replace_range(from..to, ""),
            1 => text.truncate(from),
            2 => {
                let again = text[from..to].to_owned();
                text.insert_str(to, &again);
            }
            3 => {
                let other = &random.pick(rows).0;
                let part = &other[boundary(random, other)..];
                text.insert_str(from, part);
            }
            _ => {
                let piece: &str = random.pick::<&str>(&PIECES);
                text.insert_str(from, piece);
            }
        }
        // Long ones add time and no new shapes.
        if text.len() > 400 {
            let end = UTF8.to_byte(&text, 400);
            text.truncate(end);
        }
    }
    text
}

/// Every byte cursor of the source.
fn every_cursor(engines: &Engines, random: &mut Random, source: &str, mode: MathMode) -> usize {
    let mut found = 0;
    for cursor in 0..=source.len() {
        let engine = random.pick(&engines.0);
        let trigger = trigger(random);
        found += run(engine, source, (cursor, cursor), mode, trigger, 5);
    }
    found
}

/// One selection anywhere, also past the end, and one limit.
fn selection(engines: &Engines, random: &mut Random, source: &str, mode: MathMode) -> usize {
    let bound = source.len() + 3;
    let at = (random.below(bound), random.below(bound));
    let engine = random.pick(&engines.0);
    let limit = *random.pick(&[0, 1, 5, 50]);
    let trigger = trigger(random);
    run(engine, source, at, mode, trigger, limit)
}

fn cursors(rows: usize, longest: usize) {
    let engines = Engines::new();
    let all = corpus();
    let mut random = Random(seed());
    let short: Vec<_> = all.iter().filter(|(s, _)| s.len() <= longest).collect();
    let mut found = 0;
    for _ in 0..rows {
        let (source, mode) = *random.pick(&short);
        found += every_cursor(&engines, &mut random, source, *mode);
    }
    assert!(found > rows, "only {found} candidates");
}

fn mutations(rows: usize) {
    let engines = Engines::new();
    let all = corpus();
    let mut random = Random(seed() ^ 1);
    let mut found = 0;
    for _ in 0..rows {
        let (source, mode) = random.pick(&all);
        let text = mutated(&mut random, &all, source);
        let mode = if random.below(8) == 0 {
            MathMode::Display
        } else {
            *mode
        };
        found += selection(&engines, &mut random, &text, mode);
        // Right after a piece, where something is being typed.
        let at = boundary(&mut random, &text);
        let piece: &str = random.pick::<&str>(&PIECES);
        let typed = [&text[..at], piece, &text[at..]].concat();
        let cursor = at + piece.len();
        let engine = random.pick(&engines.0);
        let trigger = trigger(&mut random);
        found += run(engine, &typed, (cursor, cursor), mode, trigger, 5);
    }
    assert!(found > rows / 4, "only {found} candidates");
}

#[test]
fn every_byte_cursor_of_sampled_rows() {
    cursors(220, 80);
}

#[test]
fn mutated_rows_at_random_selections() {
    mutations(2000);
}

#[test]
#[ignore = "takes every row; run with --release"]
fn every_byte_cursor_of_every_row() {
    let engines = Engines::new();
    let mut random = Random(seed());
    for (source, mode) in corpus() {
        every_cursor(&engines, &mut random, &source, mode);
        selection(&engines, &mut random, &source, mode);
    }
}

#[test]
#[ignore = "a long run; run with --release"]
fn many_mutated_rows() {
    mutations(200_000);
}

#[test]
fn the_engine_and_its_results_cross_threads() {
    fn shared<T: Send + Sync + 'static>() {}
    shared::<Engine>();
    shared::<RequestContext>();
    shared::<CompletionResponse>();
    shared::<Proposal>();
}

#[test]
fn bad_offsets_and_confidences_are_survived() {
    let engines = Engines::new();
    let sources = [
        "",
        "\\",
        "\u{1d465}",
        "\\al\u{1d465}",
        "\u{1f600}\\beg\u{1f600}",
        "\\begin{\u{e9}",
        "\\left\u{4e2d}",
        "x^\u{1d465}",
    ];
    for source in sources {
        for engine in &engines.0 {
            for a in 0..=source.len() + 1 {
                for b in [0, a, source.len(), usize::MAX] {
                    run(
                        engine,
                        source,
                        (a, b),
                        MathMode::Inline,
                        TriggerKind::Invoked,
                        50,
                    );
                }
            }
        }
    }
}

/// A confidence that is not a number counts as none (section 9).
#[test]
fn a_nan_confidence_scores_as_zero() {
    struct Unsure;
    impl CandidateProvider for Unsure {
        fn propose(&self, context: &CompletionContext<'_>, out: &mut Vec<Proposal>) {
            for (text, confidence) in [("{a}", f32::NAN), ("{b}", 0.0)] {
                let proposal = Proposal::new(context.replace, text, CandidateSource::Other);
                out.push(proposal.with_confidence(confidence));
            }
        }
    }
    let engine = Engine::new(EngineConfig::default()).unwrap_or_else(|e| panic!("{e}"));
    let engine = engine.with_provider(Box::new(Unsure));
    let request = CompletionRequest::new("x^", 2).with_max_candidates(50);
    let response = engine.complete(&request).unwrap_or_else(|e| panic!("{e}"));
    let score = |text: &str| {
        let found = response.candidates.iter().find(|c| c.edit.new_text == text);
        found
            .unwrap_or_else(|| panic!("no {text}: {response:?}"))
            .score
    };
    assert_eq!(score("{a}").to_bits(), score("{b}").to_bits());
}

/// A snippet escapes `\`, `$` and `}`, and numbers its stops.
#[test]
fn lsp_snippets_escape_what_the_syntax_reads() {
    struct One;
    impl CandidateProvider for One {
        fn propose(&self, context: &CompletionContext<'_>, out: &mut Vec<Proposal>) {
            let text = "\\text{\\$\\}\u{1d465}{}}";
            let stop = text.len() - 2;
            out.push(
                Proposal::new(context.replace, text, CandidateSource::Other)
                    .with_tab_stops(vec![TabStop::new(1, span(stop, stop))])
                    .with_confidence(1.0),
            );
        }
    }
    let engine = Engine::new(EngineConfig::default()).unwrap_or_else(|e| panic!("{e}"));
    let engine = engine.with_provider(Box::new(One));
    for encoding in [UTF8, UTF16] {
        let request = CompletionRequest::new("\\te", 3)
            .with_encoding(encoding)
            .with_max_candidates(50);
        let response = engine.complete(&request).unwrap_or_else(|e| panic!("{e}"));
        let proposed = response
            .candidates
            .iter()
            .find(|c| c.source == CandidateSource::Other)
            .unwrap_or_else(|| panic!("no proposal: {response:?}"));
        assert_eq!(
            proposed.lsp_snippet(encoding),
            "\\\\text{\\\\\\$\\\\\\}\u{1d465}{$1\\}\\}"
        );
    }
}

/// The text of a catalog snippet without its placeholders.
fn filled_in(snippet: &str) -> String {
    let mut text = String::new();
    let mut rest = snippet;
    while let Some((before, after)) = rest.split_once("${") {
        text.push_str(before);
        let Some((stop, after)) = after.split_once('}') else {
            break;
        };
        text.push_str(stop.split_once(':').map_or("", |(_, filler)| filler));
        rest = after;
    }
    text.push_str(rest);
    text
}

/// Every template of the catalog is offered somewhere: commands at a state
/// that takes them, and environments after `\begin{`.
#[test]
fn every_catalog_template_is_accepted_somewhere() {
    // What may stand before a command for its template to fit.
    const BEFORE: [&str; 12] = [
        "",
        "\\text{",
        "\\sum",
        "\\left( x ",
        "\\begin{matrix} x ",
        "\\begin{array}{c} x \\\\ ",
        "\\begin{align} x ",
        "\\begingroup x ",
        "\\begin{CD} A ",
        "x ",
        "\\text{$",
        "\\text{\\(",
    ];
    let engine = Engine::new(EngineConfig::default()).unwrap_or_else(|e| panic!("{e}"));
    let offered = |source: &str, matches: &dyn Fn(&Candidate) -> bool| {
        let request = CompletionRequest::new(source, source.len())
            .with_mode(MathMode::Display)
            .with_trigger(TriggerKind::Invoked)
            // Enough for every name after a lone `\`.
            .with_max_candidates(if source.ends_with('\\') { 2000 } else { 100 });
        let response = engine.complete(&request).unwrap_or_else(|e| panic!("{e}"));
        response
            .candidates
            .iter()
            .chain(&response.close)
            .any(matches)
    };
    let mut missing = Vec::new();
    let mut swept = 0;
    for command in commands() {
        let Some(completion) = command.completion else {
            continue;
        };
        swept += 1;
        let template = completion.snippet.map(filled_in);
        // Short of its last letter: a candidate that changes nothing is
        // dropped where it is the only one.
        let typed = &command.name[..command.name.len() - 1];
        let typed = if command.name.len() > 2 && command.name.is_ascii() {
            typed
        } else {
            "\\"
        };
        let found = BEFORE.iter().any(|before| {
            let source = [before, typed].concat();
            offered(&source, &|candidate| {
                let text = candidate.edit.new_text.as_str();
                match command.name {
                    // Its templates are the pairs, and the environments.
                    "\\left" => text.starts_with("\\left") && text.contains("\\right"),
                    "\\begin" => text.starts_with("\\begin{") && text.contains("\\end{"),
                    _ => {
                        candidate.label == command.name
                            && (text == completion.insert_text || Some(text) == template.as_deref())
                    }
                }
            })
        });
        if !found {
            missing.push(command.name);
        }
    }
    for environment in environments() {
        swept += 1;
        let name = environment.name;
        // With the arguments that the catalog's template writes.
        let found = ["\\begin{", "x \\begin{"].iter().any(|before| {
            let source = [before, name].concat();
            offered(&source, &|c| {
                c.label == name && c.edit.new_text.ends_with(&format!("\\end{{{name}}}"))
            })
        });
        if !found {
            missing.push(name);
        }
    }
    assert!(swept > 500, "{swept}");
    assert_eq!(missing, [""; 0], "templates that are offered nowhere");
}

#[cfg(feature = "serde")]
#[test]
fn requests_and_responses_round_trip_through_serde() {
    fn json<T: serde::Serialize>(value: &T) -> String {
        serde_json::to_string(value).unwrap_or_else(|e| panic!("{e}"))
    }
    fn read<T: serde::de::DeserializeOwned>(text: &str) -> T {
        serde_json::from_str(text).unwrap_or_else(|e| panic!("{e}: {text}"))
    }

    let engines = Engines::new();
    let rows = corpus();
    let mut random = Random(seed() ^ 2);
    for _ in 0..150 {
        let (source, mode) = random.pick(&rows);
        let source = mutated(&mut random, &rows, source);
        let cursor = boundary(&mut random, &source);
        let request = CompletionRequest::new(source.as_str(), 0)
            .with_selection(span(cursor, cursor))
            .with_mode(*mode)
            .with_trigger(trigger(&mut random))
            .with_macros(vec![Macro::new("\\mine", "#1^2")]);
        let text = json(&request);
        let again: CompletionRequest<'_> = read(&text);
        assert_eq!(json(&again), text);
        let engine = random.pick(&engines.0);
        let response = engine.complete(&request).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(engine.complete(&again), Ok(response.clone()));
        assert_eq!(read::<CompletionResponse>(&json(&response)), response);
    }
}
