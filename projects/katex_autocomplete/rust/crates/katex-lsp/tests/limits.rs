//! Resource limits (design 12), through the built binary, so that the loop
//! thread has the stack that `main.rs` gives it: formulas of a whole region
//! (64 KiB) that nest as deeply as they can, and the memory of open LaTeX
//! documents.
//!
//! A stack overflow ends the process, which these tests see as a server that
//! closed its output. They do not measure how much of the stack is left.

#[cfg(windows)]
use std::fmt::Write as _;
use std::io::BufReader;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Duration;

use lsp_server::{Message, Notification, Request, RequestId};
use serde_json::{Value, json};

/// Long, for a debug build on a full region.
const TIMEOUT: Duration = Duration::from_secs(60);
/// `regions::MAX_REGION_BYTES`: a longer region is skipped, not analysed.
const REGION: usize = 64 << 10;
const PUBLISH: &str = "textDocument/publishDiagnostics";
/// Shows that a region was analysed: a skipped one has no diagnostic.
const TOO_DEEP: &str = "The formula is nested too deeply";

struct Server {
    child: Child,
    stdin: Option<ChildStdin>,
    messages: Receiver<Message>,
    /// The notifications that arrived while waiting for something else.
    notes: Vec<Notification>,
    next_id: i32,
}

impl Drop for Server {
    fn drop(&mut self) {
        // It has ended already unless a test failed.
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Server {
    /// Started and initialized. Stderr is the test's own, so that a crash
    /// says why.
    fn start() -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_katex-lsp"))
            .env_remove("KATEX_LSP_DEBUG_PANICS")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("the binary starts");
        let stdin = child.stdin.take();
        let mut stdout = BufReader::new(child.stdout.take().expect("piped"));
        let (sender, messages) = mpsc::channel();
        thread::spawn(move || {
            while let Ok(Some(message)) = Message::read(&mut stdout) {
                if sender.send(message).is_err() {
                    return;
                }
            }
        });
        let mut server = Self {
            child,
            stdin,
            messages,
            notes: Vec::new(),
            next_id: 0,
        };
        server.request(
            "initialize",
            json!({"capabilities": {
                "general": {"positionEncodings": ["utf-8"]},
                "textDocument": {"completion": {"completionItem": {"snippetSupport": true}}}
            }}),
        );
        server.notify("initialized", json!({}));
        server
    }

    fn send(&mut self, message: &Message) {
        let stdin = self.stdin.as_mut().expect("stdin is open");
        message.write(stdin).expect("the server reads");
    }

    fn notify(&mut self, method: &str, params: Value) {
        self.send(&Notification::new(method.to_owned(), params).into());
    }

    fn receive(&mut self) -> Message {
        self.messages
            .recv_timeout(TIMEOUT)
            .expect("the server answers: it has not ended and is not silent")
    }

    /// The result of a request; an error response fails the test.
    fn request(&mut self, method: &str, params: Value) -> Value {
        self.next_id += 1;
        let id = RequestId::from(self.next_id);
        self.send(&Request::new(id.clone(), method.to_owned(), params).into());
        loop {
            match self.receive() {
                Message::Response(response) => {
                    assert_eq!(response.id, id);
                    return response.response_result.expect(method);
                }
                Message::Notification(note) => self.notes.push(note),
                Message::Request(request) => panic!("a request: {}", request.method),
            }
        }
    }

    /// Opens a document and returns its diagnostics.
    fn open(&mut self, uri: &str, language_id: &str, text: &str) -> Vec<Value> {
        self.notify(
            "textDocument/didOpen",
            json!({"textDocument": {
                "uri": uri, "languageId": language_id, "version": 1, "text": text
            }}),
        );
        loop {
            let note = if let Some(at) = self.notes.iter().position(|one| one.method == PUBLISH) {
                self.notes.remove(at)
            } else {
                match self.receive() {
                    Message::Notification(note) => {
                        self.notes.push(note);
                        continue;
                    }
                    other => panic!("unexpected: {other:?}"),
                }
            };
            assert_eq!(note.params["uri"], uri);
            return note.params["diagnostics"]
                .as_array()
                .expect("a list")
                .clone();
        }
    }

    /// The labels of an invoked completion.
    fn complete(&mut self, uri: &str, line: usize, character: usize) -> Vec<String> {
        let result = self.request(
            "textDocument/completion",
            json!({
                "textDocument": {"uri": uri},
                "position": {"line": line, "character": character},
                "context": {"triggerKind": 1}
            }),
        );
        result["items"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|item| item["label"].as_str().map(str::to_owned))
            .collect()
    }

    /// A clean end: exit code 0, and nothing logged as an error (the server
    /// logs a caught panic as one).
    fn shutdown(mut self) {
        self.request("shutdown", Value::Null);
        self.notify("exit", Value::Null);
        self.stdin = None;
        while let Ok(message) = self.messages.recv_timeout(TIMEOUT) {
            if let Message::Notification(note) = message {
                self.notes.push(note);
            }
        }
        for note in &self.notes {
            assert!(
                note.method != "window/logMessage" || note.params["type"] != 1,
                "{}",
                note.params
            );
        }
        assert_eq!(self.child.wait().expect("a child").code(), Some(0));
    }
}

/// A formula that fills a region, short of the two newlines that are put around
/// it: `open` as often as it fits, `middle`, then `close` as often. The second
/// value is the byte after `middle`.
fn nested(open: &str, middle: &str, close: &str) -> (String, usize) {
    let times = (REGION - 2 - middle.len()) / (open.len() + close.len());
    let head = open.repeat(times) + middle;
    let cursor = head.len();
    (head + &close.repeat(times), cursor)
}

/// Opens `formula` as display math of a LaTeX document, checks it and
/// completes at its byte `cursor`; then does the same in a Markdown document.
fn analyse(name: &str, formula: &str, cursor: usize) -> [(Vec<Value>, Vec<String>); 2] {
    assert!(formula.len() <= REGION, "{name}: {}", formula.len());
    let mut server = Server::start();
    let results = [
        ("latex", "tex", "\\[\n", "\n\\]\n"),
        ("markdown", "md", "$$\n", "\n$$\n"),
    ]
    .map(|(language, suffix, before, after)| {
        let uri = format!("file:///c%3A/notes/deep.{suffix}");
        // The newlines around the formula are part of the region.
        let formula_line = 1;
        let text = format!("{before}{formula}{after}");
        let found = server.open(&uri, language, &text);
        let labels = server.complete(&uri, formula_line, cursor);
        println!(
            "{name} ({language}, {} bytes): {:?}, {} items",
            formula.len(),
            found.first().map(|one| &one["message"]),
            labels.len()
        );
        (found, labels)
    });
    server.shutdown();
    results
}

/// Just under the engine's limit of 256 frames, so every level is accepted.
#[test]
fn the_deepest_accepted_nesting_is_completed_and_checked() {
    let formula = "{".repeat(250) + "\\fr" + &"}".repeat(250);
    for (found, labels) in analyse("250 braces", &formula, 253) {
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0]["message"], "Unknown command `\\fr`");
        assert!(labels.iter().any(|label| label == "\\frac"), "{labels:?}");
    }
}

#[test]
fn a_region_of_braces_does_not_overflow_the_stack() {
    let (formula, cursor) = nested("{", "x", "}");
    for (found, _) in analyse("closed braces", &formula, cursor) {
        assert_eq!(found[0]["message"], TOO_DEEP);
    }
    // Never closed, as while typing.
    let (formula, cursor) = nested("{", "\\fr", "");
    for (found, _) in analyse("open braces", &formula, cursor) {
        assert_eq!(found[0]["message"], TOO_DEEP);
    }
}

/// The other shapes that open something: each a whole region of it.
#[test]
fn a_region_of_other_nestings_does_not_overflow_the_stack() {
    let shapes = [
        ("\\frac", "\\frac{", "x", "}{y}"),
        ("\\sqrt", "\\sqrt{", "x", "}"),
        ("superscripts", "x^{", "y", "}"),
        ("\\left", "\\left(", "x", "\\right)"),
        ("environments", "\\begin{matrix}", "x", "\\end{matrix}"),
        ("text and math", "\\text{$", "x", "$}"),
    ];
    for (name, open, middle, close) in shapes {
        let (formula, cursor) = nested(open, middle, close);
        for (found, _) in analyse(name, &formula, cursor) {
            assert!(
                found.iter().any(|one| one["message"] == TOO_DEEP),
                "{name}: {found:?}"
            );
        }
    }
}

/// Harvests `\deep` with `body` from a LaTeX document, uses it in a formula,
/// and returns the diagnostics' messages and the completion after it.
fn harvest(body: &str) -> (Vec<String>, Vec<String>) {
    let text = format!("\\newcommand{{\\deep}}{{{body}}}\n$\\deep \\fr$\n");
    let uri = "file:///c%3A/notes/macro.tex";
    let mut server = Server::start();
    let messages = server
        .open(uri, "latex", &text)
        .iter()
        .filter_map(|one| one["message"].as_str().map(str::to_owned))
        .collect();
    let labels = server.complete(uri, 1, "$\\deep \\fr".len());
    server.shutdown();
    (messages, labels)
}

/// 250 levels fit the engine's longest macro body (512 tokens), so the macro
/// is kept and its expansion is what nests too deeply.
#[test]
fn a_deeply_nested_macro_body_is_expanded_without_overflow() {
    let body = "{".repeat(250) + "x" + &"}".repeat(250);
    let (messages, _) = harvest(&body);
    assert!(messages.iter().any(|one| one == TOO_DEEP), "{messages:?}");
}

/// A body as long as a region is far past that limit: the macro is left out.
#[test]
fn an_overlong_nested_macro_body_is_dropped_without_overflow() {
    let (body, _) = nested("{", "x", "}");
    let (messages, labels) = harvest(&body);
    assert!(
        messages.iter().any(|one| one == "Unknown command `\\deep`"),
        "{messages:?}"
    );
    assert!(labels.iter().any(|label| label == "\\frac"), "{labels:?}");
}

/// The working set and the private bytes of the process `id`.
#[cfg(windows)]
fn memory(id: u32) -> [u64; 2] {
    let script =
        format!("$p = Get-Process -Id {id}; \"$($p.WorkingSet64) $($p.PrivateMemorySize64)\"");
    let output = Command::new("powershell")
        .args(["-NoProfile", "-Command", &script])
        .output()
        .expect("powershell runs");
    let text = String::from_utf8(output.stdout).expect("ASCII");
    let mut numbers = text
        .split_whitespace()
        .map(|number| number.parse().expect("a number"));
    [
        numbers.next().expect("the working set"),
        numbers.next().expect("the private bytes"),
    ]
}

/// A measurement of the process, one server for each kind of document: what
/// 100 open documents add. Each is checked and completed once.
#[cfg(windows)]
#[test]
#[ignore = "a measurement, not a check"]
fn memory_per_open_document() {
    const DOCUMENTS: u16 = 100;
    const MIB: f64 = 1024.0 * 1024.0;
    for (name, language, suffix, macros) in [
        ("Markdown (the shared engine)", "markdown", "md", 50),
        ("LaTeX, no macros of its own", "latex", "tex", 0),
        ("LaTeX, 10 macros", "latex", "tex", 10),
        ("LaTeX, 50 macros", "latex", "tex", 50),
    ] {
        let mut server = Server::start();
        // One document first, so that what is built once is in the baseline.
        let mut measured = [[0; 2]; 2];
        let mut bytes = 0;
        for document in 0..=usize::from(DOCUMENTS) {
            if document == 1 {
                measured[0] = memory(server.child.id());
            }
            let letters = |mut n: usize| {
                let mut name = String::new();
                for _ in 0..3 {
                    name.push(char::from(b'a' + u8::try_from(n % 26).expect("small")));
                    n /= 26;
                }
                name
            };
            let mut text = String::new();
            for n in 0..macros {
                let id = letters(document * 50 + n);
                // Writing to a `String` does not fail.
                let _ = writeln!(text, "\\newcommand{{\\m{id}}}[1]{{\\mathbf{{#1}}_{{{n}}}}}");
            }
            text.push_str("$\\alpha + \\frac{a}{b}$\n$\\fr$\n");
            bytes = text.len();
            let uri = format!("file:///c%3A/notes/{document}.{suffix}");
            assert_eq!(server.open(&uri, language, &text).len(), 1);
            assert_ne!(server.complete(&uri, macros + 1, 4).len(), 0);
        }
        measured[1] = memory(server.child.id());
        let [before, after] = measured;
        for (kind, at) in [("working set", 0), ("private bytes", 1)] {
            #[allow(clippy::cast_precision_loss)]
            let [before, after] = [before[at], after[at]].map(|bytes| bytes as f64);
            println!(
                "{name} ({bytes} bytes of text): {kind} {:.1} -> {:.1} MiB, {:.1} KiB a document",
                before / MIB,
                after / MIB,
                (after - before) / 1024.0 / f64::from(DOCUMENTS),
            );
        }
        server.shutdown();
    }
}
