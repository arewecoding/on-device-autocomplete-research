//! End to end over stdio (design 13.3): the built binary, piped, with
//! `Content-Length` framing.
//!
//! Every wait for the server's output or its exit has a time limit, so a server
//! that hangs fails the test; what is written to it fits in the pipe or is read
//! at once. Every byte of stdout must belong to a frame that `Message::read`
//! took. The completion and publish golden files are rewritten with
//! `UPDATE_GOLDEN=1`.
// Owned JSON reads better in calls.
#![allow(clippy::needless_pass_by_value)]

use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use lsp_server::{Message, Notification, Request, RequestId};
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(10);
const CANARY: &str = "KATEX-CANARY-7f3a";
const MD: &str = "file:///c%3A/notes/a.md";
const TEX: &str = "file:///c%3A/notes/b.tex";

/// A reader that keeps the bytes taken from it.
struct Recorded<R> {
    inner: R,
    taken: Vec<u8>,
}

impl<R: BufRead> Read for Recorded<R> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        let buffer = self.inner.fill_buf()?;
        let count = buffer.len().min(out.len());
        out[..count].copy_from_slice(&buffer[..count]);
        self.consume(count);
        Ok(count)
    }
}

impl<R: BufRead> BufRead for Recorded<R> {
    fn fill_buf(&mut self) -> io::Result<&[u8]> {
        self.inner.fill_buf()
    }

    fn consume(&mut self, count: usize) {
        // What is consumed is already buffered, so this reads nothing.
        if let Ok(buffer) = self.inner.fill_buf() {
            self.taken.extend_from_slice(&buffer[..count]);
        }
        self.inner.consume(count);
    }
}

/// A reader that takes nothing new while a test holds the gate.
struct Gated<R> {
    inner: R,
    gate: Arc<Mutex<()>>,
}

impl<R: Read> Read for Gated<R> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        // Not held over the read, which may block.
        drop(self.gate.lock());
        self.inner.read(out)
    }
}

/// The JSON of `bytes`, which must be exactly one frame.
fn frame(bytes: &[u8]) -> Result<Value, String> {
    let text = std::str::from_utf8(bytes).map_err(|_| "stdout is not UTF-8".to_owned())?;
    let (length, body) = text
        .strip_prefix("Content-Length: ")
        .and_then(|rest| rest.split_once("\r\n\r\n"))
        .ok_or_else(|| format!("not a frame: {text:?}"))?;
    if length.parse() != Ok(body.len()) {
        return Err(format!("a wrong length: {text:?}"));
    }
    let value: Value = serde_json::from_str(body).map_err(|error| error.to_string())?;
    if value["jsonrpc"] != "2.0" {
        return Err(format!("no jsonrpc 2.0: {body}"));
    }
    Ok(value)
}

/// Reads the frames of the server's stdout until it closes. An `Err` is a byte
/// that no frame accounts for.
fn read_frames(stdout: impl Read + Send + 'static) -> Receiver<Result<Value, String>> {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let mut reader = Recorded {
            inner: BufReader::new(stdout),
            taken: Vec::new(),
        };
        loop {
            let item = match Message::read(&mut reader) {
                Ok(Some(_)) => frame(&std::mem::take(&mut reader.taken)),
                Ok(None) if reader.taken.is_empty() => return,
                Ok(None) => Err("stdout ends inside a header".to_owned()),
                Err(error) => Err(error.to_string()),
            };
            let failed = item.is_err();
            if sender.send(item).is_err() || failed {
                return;
            }
        }
    });
    receiver
}

struct Server {
    child: Child,
    stdin: Option<ChildStdin>,
    frames: Receiver<Result<Value, String>>,
    /// Held by a test to stop the reading of stdout.
    gate: Arc<Mutex<()>>,
    stderr: Option<JoinHandle<Vec<u8>>>,
    /// Every message from the server so far.
    seen: Vec<Value>,
    /// How many of `seen` a test has taken as notifications.
    taken: Vec<bool>,
    next_id: i32,
}

/// What is left of a server that has ended.
struct Ended {
    code: Option<i32>,
    stderr: String,
    seen: Vec<Value>,
}

impl Drop for Server {
    fn drop(&mut self) {
        // It has ended already unless a test failed.
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Server {
    fn start() -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_katex-lsp"))
            .arg("--stdio")
            .env_remove("KATEX_LSP_DEBUG_PANICS")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("the binary starts");
        let stdin = child.stdin.take();
        let gate = Arc::new(Mutex::new(()));
        let frames = read_frames(Gated {
            inner: child.stdout.take().expect("piped"),
            gate: Arc::clone(&gate),
        });
        let mut pipe = child.stderr.take().expect("piped");
        let stderr = thread::spawn(move || {
            let mut bytes = Vec::new();
            pipe.read_to_end(&mut bytes).expect("stderr is read");
            bytes
        });
        Self {
            child,
            stdin,
            frames,
            gate,
            stderr: Some(stderr),
            seen: Vec::new(),
            taken: Vec::new(),
            next_id: 0,
        }
    }

    /// Initialized, with no settings that the capabilities do not need.
    fn initialized(capabilities: Value, options: Value) -> Self {
        let mut server = Self::start();
        let params = json!({
            "capabilities": capabilities,
            "clientInfo": {"name": "harness"},
            "initializationOptions": options
        });
        let answer = server.request("initialize", params);
        assert!(answer["result"].is_object(), "{answer}");
        server.notify("initialized", json!({}));
        server
    }

    fn write(&mut self, bytes: &[u8]) {
        let stdin = self.stdin.as_mut().expect("stdin is open");
        stdin.write_all(bytes).expect("the server reads");
        stdin.flush().expect("the server reads");
    }

    fn send(&mut self, message: Message) {
        let mut bytes = Vec::new();
        message.write(&mut bytes).expect("a message");
        self.write(&bytes);
    }

    fn notify(&mut self, method: &str, params: Value) {
        self.send(Notification::new(method.to_owned(), params).into());
    }

    /// The next message, or `None` once stdout has closed.
    fn receive(&mut self) -> Option<Value> {
        match self.frames.recv_timeout(TIMEOUT) {
            Ok(Ok(value)) => {
                self.seen.push(value.clone());
                self.taken.push(false);
                Some(value)
            }
            Ok(Err(error)) => panic!("{error}"),
            Err(RecvTimeoutError::Disconnected) => None,
            Err(RecvTimeoutError::Timeout) => panic!("the server is silent"),
        }
    }

    /// Sends a request and returns the whole response message.
    fn request(&mut self, method: &str, params: Value) -> Value {
        self.next_id += 1;
        let id = self.next_id;
        self.send(Request::new(RequestId::from(id), method.to_owned(), params).into());
        loop {
            let value = self.receive().expect("a response");
            if value.get("id").is_some() {
                assert_eq!(value["id"], id, "{value}");
                return value;
            }
        }
    }

    /// The next notification of `method` that was not yet taken.
    fn notification(&mut self, method: &str) -> Value {
        loop {
            let found = (0..self.seen.len())
                .find(|&at| !self.taken[at] && self.seen[at]["method"] == method);
            if let Some(at) = found {
                self.taken[at] = true;
                return self.seen[at].clone();
            }
            self.receive().expect("a notification");
        }
    }

    fn open(&mut self, uri: &str, language_id: &str, version: i32, text: &str) {
        self.notify(
            "textDocument/didOpen",
            json!({"textDocument": {
                "uri": uri, "languageId": language_id, "version": version, "text": text
            }}),
        );
    }

    fn close_stdin(&mut self) {
        self.stdin = None;
    }

    /// Waits for the process, then for the rest of its output.
    fn end(mut self) -> Ended {
        let deadline = Instant::now() + TIMEOUT;
        let status = loop {
            if let Some(status) = self.child.try_wait().expect("a child") {
                break status;
            }
            assert!(Instant::now() < deadline, "the server does not exit");
            thread::sleep(Duration::from_millis(5));
        };
        while self.receive().is_some() {}
        let stderr = self.stderr.take().expect("running").join().expect("stderr");
        Ended {
            code: status.code(),
            stderr: String::from_utf8_lossy(&stderr).into_owned(),
            seen: std::mem::take(&mut self.seen),
        }
    }

    fn shutdown(mut self) -> Ended {
        let answer = self.request("shutdown", Value::Null);
        assert_eq!(answer.get("result"), Some(&Value::Null), "{answer}");
        self.notify("exit", Value::Null);
        self.end()
    }
}

fn vscode() -> Value {
    let kinds: Vec<u8> = (1..=25).collect();
    json!({
        "general": {"positionEncodings": ["utf-16"]},
        "textDocument": {
            "completion": {
                "completionItem": {
                    "snippetSupport": true,
                    "preselectSupport": true,
                    "insertTextModeSupport": {"valueSet": [1, 2]}
                },
                "completionItemKind": {"valueSet": kinds}
            },
            "publishDiagnostics": {"relatedInformation": true}
        }
    })
}

fn neovim() -> Value {
    json!({
        "general": {"positionEncodings": ["utf-8", "utf-16", "utf-32"]},
        "textDocument": {
            "completion": {"completionItem": {"snippetSupport": true}},
            "publishDiagnostics": {"relatedInformation": true}
        }
    })
}

fn golden_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden")
        .join(name)
}

fn read_golden(name: &str) -> Value {
    let text = std::fs::read_to_string(golden_path(name)).expect(name);
    serde_json::from_str(&text).expect(name)
}

/// Compares with a golden file of this test, or writes it.
fn golden(name: &str, actual: &Value) {
    if std::env::var_os("UPDATE_GOLDEN").is_some_and(|v| v == "1") {
        let text = serde_json::to_string_pretty(actual).expect("JSON");
        std::fs::write(golden_path(name), text + "\n").expect(name);
    }
    assert_eq!(
        *actual,
        read_golden(name),
        "{name}: UPDATE_GOLDEN=1 rewrites"
    );
}

/// The initialize result is the golden one (owned by the capability tests),
/// and a full lifecycle ends with 0 and a quiet stderr.
fn lifecycle(capabilities: Value, expected: &str) {
    let mut server = Server::start();
    let answer = server.request("initialize", json!({"capabilities": capabilities}));
    assert_eq!(answer["result"], read_golden(expected));
    server.notify("initialized", json!({}));
    let ended = server.shutdown();
    assert_eq!(ended.code, Some(0));
    assert_eq!(ended.stderr, "");
    assert_eq!(ended.seen.len(), 2, "{:?}", ended.seen);
}

#[test]
fn a_vscode_lifecycle() {
    lifecycle(vscode(), "initialize-utf16.json");
}

#[test]
fn a_neovim_lifecycle() {
    lifecycle(neovim(), "initialize-utf8.json");
}

#[test]
fn exit_without_shutdown_is_1() {
    let mut server = Server::initialized(vscode(), json!({}));
    server.notify("exit", Value::Null);
    assert_eq!(server.end().code, Some(1));
}

#[test]
fn a_closed_stdin_is_1() {
    let mut server = Server::initialized(vscode(), json!({}));
    server.close_stdin();
    assert_eq!(server.end().code, Some(1));
}

#[test]
fn requests_out_of_the_lifecycle() {
    let mut server = Server::start();
    let early = server.request("textDocument/completion", json!({}));
    assert_eq!(early["error"]["code"], -32002, "{early}");
    server.request("initialize", json!({"capabilities": {}}));
    for method in ["textDocument/hover", "$/foo"] {
        let unknown = server.request(method, json!({}));
        assert_eq!(unknown["error"]["code"], -32601, "{unknown}");
    }
    server.request("shutdown", Value::Null);
    let late = server.request("textDocument/completion", json!({}));
    assert_eq!(late["error"]["code"], -32600, "{late}");
    server.notify("exit", Value::Null);
    assert_eq!(server.end().code, Some(0));
}

#[test]
fn bad_params_are_named_but_never_echoed() {
    let mut server = Server::initialized(vscode(), json!({}));
    let document = json!({"uri": MD});
    let missing = server.request("textDocument/completion", json!({"textDocument": document}));
    assert_eq!(missing["error"]["code"], -32602, "{missing}");
    assert_eq!(
        missing["error"]["message"],
        "invalid params: missing field `position`"
    );
    let typed = server.request(
        "textDocument/completion",
        json!({"textDocument": document, "position": {"line": CANARY, "character": 0}}),
    );
    assert_eq!(typed["error"]["code"], -32602, "{typed}");
    assert_eq!(typed["error"]["message"], "invalid params");
    let ended = server.shutdown();
    assert_eq!(ended.code, Some(0));
    assert!(!ended.stderr.contains(CANARY));
    assert!(ended.seen.iter().all(|m| !m.to_string().contains(CANARY)));
}

/// lsp-server ends the connection on each of these, and its error holds the
/// text, which must not be printed.
#[test]
fn a_malformed_message_ends_with_1_and_is_not_printed() {
    let framed = |body: &[u8]| {
        let mut bytes = format!("Content-Length: {}\r\n\r\n", body.len()).into_bytes();
        bytes.extend_from_slice(body);
        bytes
    };
    let mut not_utf8 = CANARY.as_bytes().to_vec();
    not_utf8.push(0xff);
    let inputs = [
        framed(format!("{{\"jsonrpc\":\"2.0\",{CANARY}").as_bytes()),
        framed(format!("\"{CANARY}\"").as_bytes()),
        framed(&not_utf8),
        format!("{CANARY}\r\n\r\n").into_bytes(),
        format!("Content-Length: {CANARY}\r\n\r\n").into_bytes(),
    ];
    for input in inputs {
        let mut server = Server::initialized(vscode(), json!({"logLevel": "debug"}));
        server.write(&input);
        // stdin stays open: the server must end by itself.
        let ended = server.end();
        let shown = String::from_utf8_lossy(&input).into_owned();
        assert_eq!(ended.code, Some(1), "{shown}");
        // So stderr is really captured.
        assert!(
            ended.stderr.contains("io error"),
            "{shown}: {}",
            ended.stderr
        );
        assert!(!ended.stderr.contains(CANARY), "{shown}: {}", ended.stderr);
        assert!(ended.seen.iter().all(|m| !m.to_string().contains(CANARY)));
    }
}

/// The last answer is still being written when the reader fails: the server
/// must finish it before it exits. The answer is far larger than a pipe holds
/// and stdout is not read for a while, so the writer cannot have finished it.
/// The size comes from the request id, which the answer repeats; the log
/// level is the default, so nothing follows the answer.
#[test]
fn a_malformed_message_does_not_cut_the_last_answer() {
    let mut server = Server::initialized(vscode(), json!({}));
    let id = "i".repeat(256 << 10);
    let mut bytes = Vec::new();
    Message::from(Request::new(
        RequestId::from(id.clone()),
        "$/foo".to_owned(),
        Value::Null,
    ))
    .write(&mut bytes)
    .expect("a message");
    let body = format!("{{{CANARY}");
    write!(bytes, "Content-Length: {}\r\n\r\n{body}", body.len()).expect("a frame");

    let gate = Arc::clone(&server.gate);
    let held = gate.lock().expect("the gate");
    server.write(&bytes);
    // Time for a server that does not wait for its writer to exit.
    let until = Instant::now() + Duration::from_millis(500);
    while Instant::now() < until && server.child.try_wait().expect("a child").is_none() {
        thread::sleep(Duration::from_millis(5));
    }
    drop(held);

    // `end` fails on a frame that is cut short.
    let ended = server.end();
    assert_eq!(ended.code, Some(1));
    let answer = ended.seen.last().expect("an answer");
    assert!(answer["id"] == id.as_str(), "the last answer is missing");
    assert_eq!(answer["error"]["code"], -32601);
    assert!(ended.stderr.contains("io error"), "{}", ended.stderr);
    assert!(!ended.stderr.contains(CANARY), "{}", ended.stderr);
}

/// A full session at `logLevel: debug` with the canary in every place where
/// document text goes.
#[test]
fn document_text_reaches_no_log() {
    let mut server = Server::initialized(vscode(), json!({"logLevel": "debug"}));
    let text = format!(
        "$\\text{{{CANARY}}} \\al$ and $\\frac{{{CANARY}}}{{b$\n$$\n\\{CANARY}\n$$\n`{CANARY}`"
    );
    server.open(MD, "markdown", 1, &text);
    server.notification("textDocument/publishDiagnostics");
    let harvest = format!(
        "\\newcommand{{\\ok}}{{{CANARY}}}\n\\newcommand{{\\bad}}{{#2 {CANARY}}}\n$\\ok\\bad {CANARY}$"
    );
    server.open(TEX, "latex", 1, &harvest);
    server.notification("textDocument/publishDiagnostics");
    // Each of these is logged.
    server.open(MD, "markdown", 1, &text);
    server.notify(
        "textDocument/didChange",
        json!({"textDocument": {"uri": MD, "version": 1}, "contentChanges": [{"text": text}]}),
    );
    server.notify(
        "textDocument/didChange",
        json!({"textDocument": {"uri": "file:///none.md", "version": 2},
            "contentChanges": [{"text": CANARY}]}),
    );
    server.notify(
        "textDocument/didChange",
        json!({"textDocument": {"uri": MD, "version": 3}, "contentChanges": CANARY}),
    );
    server.notify("$/unknown", json!({"text": CANARY}));
    let found = server.request(
        "textDocument/completion",
        json!({"textDocument": {"uri": MD}, "position": {"line": 0, "character": 29}}),
    );
    assert!(found["result"].is_object(), "{found}");
    server.notify(
        "textDocument/didClose",
        json!({"textDocument": {"uri": MD}}),
    );
    let ended = server.shutdown();
    assert_eq!(ended.code, Some(0));
    assert!(!ended.stderr.contains(CANARY), "{}", ended.stderr);
    let logs: Vec<&Value> = ended
        .seen
        .iter()
        .filter(|m| m["method"] == "window/logMessage" || m["method"] == "window/showMessage")
        .collect();
    // The debug and warning lines were really there.
    for kind in [2, 4] {
        assert!(logs.iter().any(|m| m["params"]["type"] == kind), "{logs:?}");
    }
    assert!(
        logs.iter().all(|m| !m.to_string().contains(CANARY)),
        "{logs:?}"
    );
}

fn completion(server: &mut Server, uri: &str, character: u32, trigger: &str) -> Value {
    server.request(
        "textDocument/completion",
        json!({
            "textDocument": {"uri": uri},
            "position": {"line": 0, "character": character},
            "context": {"triggerKind": 2, "triggerCharacter": trigger}
        }),
    )
}

/// Rows C1, C2, C7 and D1 of design section 10, as whole messages.
#[test]
fn golden_completion_and_diagnostics() {
    // VS Code without `completionItemKind` and `insertTextModeSupport` would
    // give the same for these rows; three items keep the files short.
    let options = json!({"maxCandidates": 3, "diagnostics": {"delay": 0}});
    let rows = [
        ("c1", MD, "markdown", "Euler: $e^{i\\pi}\\al$", 19, "\\"),
        ("c2", MD, "markdown", "\u{1d465}+$\\fr$", 7, "\\"),
        ("c7", TEX, "latex", "$\\begin{}$", 8, "{"),
    ];
    for (name, uri, language, text, character, trigger) in rows {
        let mut server = Server::initialized(vscode(), options.clone());
        server.open(uri, language, 1, text);
        let answer = completion(&mut server, uri, character, trigger);
        golden(&format!("completion-{name}.json"), &answer);
        assert_eq!(server.shutdown().code, Some(0));
    }

    let mut server = Server::initialized(vscode(), options);
    server.open(MD, "markdown", 3, "$\\frac{a}{b$");
    let published = server.notification("textDocument/publishDiagnostics");
    golden("publish-d1.json", &published);
    let ended = server.shutdown();
    assert_eq!(ended.code, Some(0));
    assert_eq!(ended.stderr, "");
}
