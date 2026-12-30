//! Random sessions in process (design 13.4): seeded, and bounded by counts, not
//! by time.
//!
//! Each step sends one message and then a marker request, so that everything
//! the server says can be checked against the documents as they are then:
//! exactly one response per request, no panic, every range inside its document,
//! and every completion range on one line and around the position.
//!
//! The seeds are split over several tests, which the harness runs side by side.
//! `KATEX_LSP_FUZZ_SEED=<n>` runs session `n` alone.

use std::collections::BTreeMap;
use std::thread;
use std::time::Duration;

use crossbeam_channel::RecvTimeoutError;
use katex_complete_lsp::Exit;
use lsp_server::{Connection, Message, Notification, Request, RequestId, Response};
use serde_json::{Value, json};

const SESSIONS: u64 = 240;
const PARTS: u64 = 8;
/// The start of the server's debug line for an item that it left out.
const DROPPED: &str = "dropped an item";
const STEPS: usize = 120;
/// No URI was published.
const NONE: [String; 0] = [];

/// URI, language id, and whether the server analyses it.
const DOCUMENTS: [(&str, &str, bool); 5] = [
    ("file:///a.md", "markdown", true),
    ("file:///b.tex", "latex", true),
    ("untitled:Untitled-1", "markdown", true),
    ("file:///c.sty", "tex", false),
    ("file:///d.txt", "plaintext", false),
];

const PIECES: [&str; 64] = [
    "a",
    "b",
    " ",
    " ",
    "\n",
    "\n",
    "\r",
    "\r\n",
    "\t",
    "1",
    "é",
    "中",
    "𝑥",
    "😀",
    "$",
    "$",
    "$",
    "$$",
    "{",
    "}",
    "^",
    "_",
    "&",
    "#",
    "%",
    "\\",
    "\\",
    "\\al",
    "\\fr",
    "\\frac",
    "\\sq",
    "\\RR",
    "\\left(",
    "\\ri",
    "\\text{",
    "\\begin{",
    "\\begin{al",
    "\\begin{aligned}",
    "\\end{aligned}",
    "\\begin{equation}",
    "\\end{equation}",
    "\\(",
    "\\)",
    "\\[",
    "\\]",
    "```",
    "```math",
    "~~~",
    "`",
    "> ",
    "> ",
    "- ",
    "1. ",
    "---",
    "<!--",
    "-->",
    "\\\\",
    "\\verb|",
    "\\begin{verbatim}",
    "\\end{verbatim}",
    "\\newcommand{\\RR}{\\mathbb{R}}",
    "\\newcommand{\\v}[1]{\\vec{#1}}",
    "\\def\\x{y}",
    "\\end{document}",
];

/// Xorshift, as the core's fuzz tests use.
struct Rng(u64);

impl Rng {
    fn below(&mut self, bound: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 % bound as u64).expect("below a usize")
    }

    fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }

    fn pick<'a, T>(&mut self, from: &'a [T]) -> &'a T {
        &from[self.below(from.len())]
    }

    fn text(&mut self, longest: usize) -> String {
        (0..self.below(longest + 1))
            .map(|_| *self.pick(&PIECES))
            .collect()
    }
}

#[derive(Clone, Copy, Debug)]
enum Encoding {
    Utf8,
    Utf16,
    Utf32,
}

impl Encoding {
    fn name(self) -> &'static str {
        match self {
            Self::Utf8 => "utf-8",
            Self::Utf16 => "utf-16",
            Self::Utf32 => "utf-32",
        }
    }

    fn units(self, c: char) -> usize {
        match self {
            Self::Utf8 => c.len_utf8(),
            Self::Utf16 => c.len_utf16(),
            Self::Utf32 => 1,
        }
    }

    fn length(self, text: &str) -> usize {
        text.chars().map(|c| self.units(c)).sum()
    }
}

/// The start and the content of each line: a reference of its own, written
/// against LSP 3.17 and not against the server's index.
fn lines(text: &str) -> Vec<(usize, &str)> {
    let mut lines = Vec::new();
    let mut start = 0;
    let mut chars = text.char_indices().peekable();
    while let Some((at, c)) = chars.next() {
        if c != '\n' && c != '\r' {
            continue;
        }
        lines.push((start, &text[start..at]));
        if c == '\r' && chars.peek().is_some_and(|&(_, next)| next == '\n') {
            chars.next();
            start = at + 2;
        } else {
            start = at + 1;
        }
    }
    lines.push((start, &text[start..]));
    lines
}

/// The byte of a position: past the line end clamps, inside a character rounds
/// down, past the last line is the end of the text.
fn offset(text: &str, line: u64, character: u64, encoding: Encoding) -> usize {
    let lines = lines(text);
    let Some(&(start, content)) = usize::try_from(line).ok().and_then(|at| lines.get(at)) else {
        return text.len();
    };
    let mut units = 0;
    for (at, c) in content.char_indices() {
        units += encoding.units(c) as u64;
        if units > character {
            return start + at;
        }
    }
    start + content.len()
}

/// The position of a byte that `offset` can give.
fn position(text: &str, byte: usize, encoding: Encoding) -> (u64, u64) {
    let lines = lines(text);
    let line = lines.iter().rposition(|&(start, _)| start <= byte);
    let line = line.expect("the first line starts at 0");
    let (start, content) = lines[line];
    let part = &content[..(byte - start).min(content.len())];
    (line as u64, encoding.length(part) as u64)
}

/// A position as (line, character), which must name a place in `text`.
fn inside(text: &str, value: &Value, encoding: Encoding) -> (u64, u64) {
    let line = value["line"].as_u64().expect("a line");
    let character = value["character"].as_u64().expect("a character");
    let back = position(text, offset(text, line, character, encoding), encoding);
    assert_eq!(back, (line, character), "not a position of {text:?}");
    (line, character)
}

fn range(text: &str, value: &Value, encoding: Encoding) -> ((u64, u64), (u64, u64)) {
    let start = inside(text, &value["start"], encoding);
    let end = inside(text, &value["end"], encoding);
    assert!(start <= end, "{value} of {text:?}");
    (start, end)
}

#[derive(Default)]
struct Counts {
    items: usize,
    diagnostics: usize,
}

struct Session {
    connection: Connection,
    server: Option<thread::JoinHandle<Exit>>,
    encoding: Encoding,
    next_id: i32,
    /// Open documents by their number in `DOCUMENTS`: version and text.
    open: BTreeMap<usize, (i64, String)>,
    enabled: bool,
}

impl Session {
    fn receive(&self) -> Message {
        self.connection
            .receiver
            .recv_timeout(Duration::from_secs(10))
            .expect("a message from the server")
    }

    fn send(&self, message: Message) {
        self.connection
            .sender
            .send(message)
            .expect("the server reads");
    }

    fn notify(&self, method: &str, params: Value) {
        self.send(Notification::new(method.to_owned(), params).into());
    }

    fn request(&mut self, method: &str, params: Value) -> RequestId {
        self.next_id += 1;
        let id = RequestId::from(self.next_id);
        self.send(Request::new(id.clone(), method.to_owned(), params).into());
        id
    }

    /// Every notification up to the response to `id`, which must be the next
    /// response: none is missing, doubled or out of order.
    fn until(&self, id: &RequestId, notes: &mut Vec<Notification>) -> Response {
        loop {
            match self.receive() {
                Message::Response(response) => {
                    assert_eq!(&response.id, id);
                    return response;
                }
                Message::Notification(note) => notes.push(note),
                Message::Request(request) => panic!("the server asked {}", request.method),
            }
        }
    }

    /// What the server said about everything sent so far.
    fn sync(&mut self) -> Vec<Notification> {
        let mut notes = Vec::new();
        let id = self.request("$/sync", Value::Null);
        let response = self.until(&id, &mut notes);
        assert_eq!(response.response_result.unwrap_err().code, -32601);
        notes
    }

    /// Checks the notifications and returns the URIs that were published.
    fn check(&self, notes: &[Notification], counts: &mut Counts) -> Vec<String> {
        let mut published = Vec::new();
        for note in notes {
            let params = &note.params;
            if note.method == "window/logMessage" {
                // An error is a panic or a failed engine call; a dropped item
                // is a range that the extractor or the engine got wrong.
                let message = params["message"].as_str().expect("a message");
                assert_ne!(params["type"], 1, "{message}: {:?}", self.open);
                assert!(!message.starts_with(DROPPED), "{message}: {:?}", self.open);
                continue;
            }
            if note.method == "window/showMessage" {
                continue;
            }
            assert_eq!(note.method, "textDocument/publishDiagnostics");
            let uri = params["uri"].as_str().expect("a URI");
            published.push(uri.to_owned());
            let found = params["diagnostics"].as_array().expect("a list");
            let number = DOCUMENTS.iter().position(|d| d.0 == uri);
            let Some((version, text)) = number.and_then(|at| self.open.get(&at)) else {
                // Closed just now.
                assert!(found.is_empty() && params.get("version").is_none());
                continue;
            };
            assert_eq!(params["version"], *version);
            for diagnostic in found {
                counts.diagnostics += 1;
                range(text, &diagnostic["range"], self.encoding);
                if let Some(related) = diagnostic["relatedInformation"].as_array() {
                    for one in related {
                        assert_eq!(one["location"]["uri"], uri);
                        range(text, &one["location"]["range"], self.encoding);
                    }
                }
            }
        }
        published
    }

    /// A position: mostly a place in the text, often right after a backslash
    /// or a brace, sometimes anywhere at all.
    fn somewhere(&self, rng: &mut Rng, text: &str) -> (u64, u64) {
        if rng.chance(20) {
            let any = |rng: &mut Rng| match rng.below(10) {
                0 => u64::from(u32::MAX),
                _ => rng.below(60) as u64,
            };
            return (any(rng), any(rng));
        }
        let mut places: Vec<usize> = text.char_indices().map(|(at, _)| at).collect();
        places.push(text.len());
        if rng.chance(60) {
            let words: Vec<usize> = places
                .iter()
                .copied()
                .filter(|&at| {
                    let before = &text[..at];
                    let word = before.trim_end_matches(|c: char| c.is_ascii_alphabetic());
                    word.ends_with('\\') || before.ends_with(['{', '^', '_', ' ', '$'])
                })
                .collect();
            if !words.is_empty() {
                places = words;
            }
        }
        let (line, character) = position(text, *rng.pick(&places), self.encoding);
        // Sometimes a little further: past the line end or inside a character.
        let extra = if rng.chance(10) {
            rng.below(3) as u64
        } else {
            0
        };
        (line, character + extra)
    }

    fn complete(&mut self, rng: &mut Rng, counts: &mut Counts) {
        let number = rng.below(DOCUMENTS.len());
        let text = self.open.get(&number).map(|(_, text)| text.clone());
        let (line, character) = self.somewhere(rng, text.as_deref().unwrap_or_default());
        let mut params = json!({
            "textDocument": {"uri": DOCUMENTS[number].0},
            "position": {"line": line, "character": character}
        });
        if rng.chance(80) {
            params["context"] = json!({"triggerKind": rng.below(5)});
        }
        let id = self.request("textDocument/completion", params);
        let mut notes = Vec::new();
        let response = self.until(&id, &mut notes);
        assert_eq!(self.check(&notes, counts), NONE);
        let result = response
            .response_result
            .unwrap_or_else(|error| panic!("{}: {text:?} {line}:{character}", error.message));
        let Some(text) = text.filter(|_| DOCUMENTS[number].2) else {
            assert_eq!(result, Value::Null);
            return;
        };
        if result.is_null() {
            return;
        }
        // The position as the server must take it: clamped and rounded down.
        let cursor = offset(&text, line, character, self.encoding);
        let at = position(&text, cursor, self.encoding);
        let mut order = String::new();
        for item in result["items"].as_array().expect("items") {
            counts.items += 1;
            // Clients sort by this text, so it must keep the list's order.
            let sort = item["sortText"].as_str().expect("a sortText");
            assert!(
                sort.len() == 4 && sort.bytes().all(|b| b.is_ascii_digit()) && *sort > *order,
                "{sort} after {order:?}: {item}"
            );
            sort.clone_into(&mut order);
            let (start, end) = range(&text, &item["textEdit"]["range"], self.encoding);
            assert_eq!(start.0, end.0, "{item}");
            assert!(
                start <= at && at <= end,
                "{item} misses {line}:{character} of {text:?}"
            );
        }
    }

    fn open_document(&mut self, rng: &mut Rng, number: usize, counts: &mut Counts) {
        let (uri, language, _) = DOCUMENTS[number];
        let version = i64::try_from(rng.below(5)).expect("small");
        let text = rng.text(60);
        self.notify(
            "textDocument/didOpen",
            json!({"textDocument": {
                "uri": uri, "languageId": language, "version": version, "text": text
            }}),
        );
        self.open.insert(number, (version, text));
        let notes = self.sync();
        assert_eq!(self.check(&notes, counts), [uri]);
    }

    /// A whole new text, or a few ranged edits.
    fn change(&mut self, rng: &mut Rng, counts: &mut Counts) {
        let number = rng.below(DOCUMENTS.len());
        let (uri, _, analysed) = DOCUMENTS[number];
        let known = self.open.get(&number).cloned();
        let mut text = known.as_ref().map(|(_, t)| t.clone()).unwrap_or_default();
        let version =
            known.as_ref().map_or(0, |&(v, _)| v) + i64::try_from(rng.below(3)).expect("small") - 1;
        let mut changes = Vec::new();
        if rng.chance(25) || text.len() > 600 {
            text = rng.text(60);
            changes.push(json!({"text": text}));
        } else {
            for _ in 0..=rng.below(3) {
                let a = self.somewhere(rng, &text);
                let b = if rng.chance(70) {
                    a
                } else {
                    self.somewhere(rng, &text)
                };
                let new = rng.text(4);
                let from = offset(&text, a.0, a.1, self.encoding);
                let to = offset(&text, b.0, b.1, self.encoding);
                text.replace_range(from.min(to)..from.max(to), &new);
                let at = |p: (u64, u64)| {
                    let max = u64::from(u32::MAX);
                    json!({"line": p.0.min(max), "character": p.1.min(max)})
                };
                changes.push(json!({"range": {"start": at(a), "end": at(b)}, "text": new}));
            }
        }
        self.notify(
            "textDocument/didChange",
            json!({
                "textDocument": {"uri": uri, "version": version},
                "contentChanges": changes
            }),
        );
        let mut expected = Vec::new();
        if known.is_some() {
            self.open.insert(number, (version, text));
            if analysed && self.enabled {
                expected.push(uri);
            }
        }
        let notes = self.sync();
        assert_eq!(self.check(&notes, counts), expected);
    }

    fn close(&mut self, rng: &mut Rng, counts: &mut Counts) {
        let number = rng.below(DOCUMENTS.len());
        let uri = DOCUMENTS[number].0;
        self.notify(
            "textDocument/didClose",
            json!({"textDocument": {"uri": uri}}),
        );
        let expected: Vec<&str> = self.open.remove(&number).map(|_| uri).into_iter().collect();
        let notes = self.sync();
        assert_eq!(self.check(&notes, counts), expected);
    }

    /// Every open document is published again, or none if nothing changed.
    fn configure(&mut self, rng: &mut Rng, counts: &mut Counts) {
        let enabled = rng.chance(80);
        let settings = json!({"katex": {
            "logLevel": "debug",
            "diagnostics": {"delay": 0, "enable": enabled},
            "strictness": rng.pick(&["default", "error"]),
            "maxCandidates": 1 + rng.below(50),
            "markdown": {"brackets": rng.chance(70)},
            "latex": {"harvestMacros": rng.chance(70)},
            "macros": {"\\RR": "\\mathbb{R}"}
        }});
        self.notify(
            "workspace/didChangeConfiguration",
            json!({"settings": settings}),
        );
        self.enabled = enabled;
        let notes = self.sync();
        let mut published = self.check(&notes, counts);
        if !published.is_empty() {
            published.sort_unstable();
            let mut all: Vec<&str> = self.open.keys().map(|&at| DOCUMENTS[at].0).collect();
            all.sort_unstable();
            assert_eq!(published, all);
        }
    }

    /// Messages that are wrong: still one response per request, and the server
    /// lives on.
    fn nonsense(&mut self, rng: &mut Rng, counts: &mut Counts) {
        let junk = [
            Value::Null,
            json!([]),
            json!("x"),
            json!({}),
            json!({"textDocument": 3, "position": {"line": -1}}),
            json!({"textDocument": {"uri": DOCUMENTS[0].0}, "position": {"line": 0, "character": -1}}),
            json!({"textDocument": {"uri": DOCUMENTS[0].0}, "contentChanges": [{}]}),
            json!({"settings": {"katex": 3}}),
        ];
        let params = rng.pick(&junk).clone();
        if rng.chance(50) {
            let (method, code) = *rng.pick(&[
                ("textDocument/completion", -32602),
                ("textDocument/hover", -32601),
                ("$/nothing", -32601),
                ("initialize", -32600),
            ]);
            let id = self.request(method, params);
            let mut notes = Vec::new();
            let response = self.until(&id, &mut notes);
            assert_eq!(response.response_result.unwrap_err().code, code, "{method}");
            assert_eq!(self.check(&notes, counts), NONE);
        } else {
            let method = rng.pick(&[
                "textDocument/didOpen",
                "textDocument/didChange",
                "textDocument/didClose",
                "textDocument/didSave",
                "workspace/didChangeConfiguration",
                "$/cancelRequest",
                "initialized",
            ]);
            // With a URI, `didClose` would take these, and rightly so.
            let params = if params["textDocument"]["uri"].is_string() {
                Value::Null
            } else {
                params
            };
            self.notify(method, params);
            let notes = self.sync();
            assert_eq!(self.check(&notes, counts), NONE, "{method}");
        }
    }
}

fn run(seed: u64, counts: &mut Counts) {
    let mut rng = Rng(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
    let encoding = *rng.pick(&[Encoding::Utf8, Encoding::Utf16, Encoding::Utf32]);
    let (server, connection) = Connection::memory();
    let mut session = Session {
        connection,
        server: Some(thread::spawn(move || katex_complete_lsp::run(server))),
        encoding,
        next_id: 0,
        open: BTreeMap::new(),
        enabled: true,
    };
    let capabilities = json!({
        "general": {"positionEncodings": [encoding.name()]},
        "textDocument": {
            "completion": {"completionItem": {
                "snippetSupport": rng.chance(70),
                "preselectSupport": rng.chance(70),
                "insertTextModeSupport": {"valueSet": if rng.chance(50) { vec![1] } else { vec![] }}
            }},
            "publishDiagnostics": {"relatedInformation": rng.chance(70)}
        }
    });
    let id = session.request(
        "initialize",
        json!({
            "capabilities": capabilities,
            "initializationOptions": {"logLevel": "debug", "diagnostics": {"delay": 0}}
        }),
    );
    assert!(session.until(&id, &mut Vec::new()).response_result.is_ok());
    session.notify("initialized", json!({}));
    for number in 0..DOCUMENTS.len() {
        session.open_document(&mut rng, number, counts);
    }
    for _ in 0..STEPS {
        match rng.below(100) {
            0..=44 => session.complete(&mut rng, counts),
            45..=74 => session.change(&mut rng, counts),
            75..=79 => session.close(&mut rng, counts),
            80..=87 => {
                let number = rng.below(DOCUMENTS.len());
                session.open_document(&mut rng, number, counts);
            }
            88..=92 => session.configure(&mut rng, counts),
            _ => session.nonsense(&mut rng, counts),
        }
    }
    let id = session.request("shutdown", Value::Null);
    let mut notes = Vec::new();
    assert!(session.until(&id, &mut notes).response_result.is_ok());
    session.check(&notes, counts);
    session.notify("exit", Value::Null);
    // Nothing more is said, and the server ends.
    let last = session
        .connection
        .receiver
        .recv_timeout(Duration::from_secs(10));
    assert!(
        matches!(last, Err(RecvTimeoutError::Disconnected)),
        "{last:?}"
    );
    let server = session.server.take().expect("running");
    assert_eq!(server.join().expect("no panic"), Exit::Shutdown);
}

/// Part `part` of the sessions, counted from 0.
fn sessions(part: u64) {
    let only: Option<u64> = std::env::var("KATEX_LSP_FUZZ_SEED")
        .ok()
        .map(|seed| seed.parse().expect("a seed"));
    let mut counts = Counts::default();
    for seed in part * SESSIONS / PARTS + 1..=(part + 1) * SESSIONS / PARTS {
        if only.is_some_and(|only| only != seed) {
            continue;
        }
        // Shown by the harness if this session fails.
        println!("seed {seed}");
        run(seed, &mut counts);
    }
    println!(
        "{} items and {} diagnostics checked",
        counts.items, counts.diagnostics
    );
    if only.is_some() {
        return;
    }
    // The sessions reach math often enough to check something.
    assert!(counts.items > 250, "{} items", counts.items);
    assert!(
        counts.diagnostics > 125,
        "{} diagnostics",
        counts.diagnostics
    );
}

#[test]
fn random_sessions_0() {
    sessions(0);
}

#[test]
fn random_sessions_1() {
    sessions(1);
}

#[test]
fn random_sessions_2() {
    sessions(2);
}

#[test]
fn random_sessions_3() {
    sessions(3);
}

#[test]
fn random_sessions_4() {
    sessions(4);
}

#[test]
fn random_sessions_5() {
    sessions(5);
}

#[test]
fn random_sessions_6() {
    sessions(6);
}

#[test]
fn random_sessions_7() {
    sessions(7);
}

#[test]
fn the_dropped_item_line_is_still_worded_so() {
    let source = include_str!("../src/completion.rs");
    assert!(source.contains(&format!("\"{DROPPED} ")));
}
