//! An in-memory client of `katex_complete_lsp::run`, shared by the session tests.
//!
//! Every wait has a time limit, so a server that does not answer fails the
//! test. Notifications that arrive while waiting for something else are kept
//! in order.
// Each test file uses a part; owned JSON reads better in calls.
#![allow(dead_code, clippy::needless_pass_by_value)]

use std::collections::VecDeque;
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crossbeam_channel::{Receiver, Sender};
use katex_complete_lsp::Exit;
use lsp_server::{Connection, Message, Notification, Request, RequestId, Response, ResponseError};
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(10);

pub const PUBLISH: &str = "textDocument/publishDiagnostics";
pub const LOG: &str = "window/logMessage";
pub const SHOW: &str = "window/showMessage";

/// Capabilities with `positionEncodings`, `snippetSupport`,
/// `preselectSupport` and `relatedInformation`.
pub fn snippet_client(encoding: &str) -> Value {
    json!({
        "general": {"positionEncodings": [encoding]},
        "textDocument": {
            "completion": {"completionItem": {
                "snippetSupport": true,
                "preselectSupport": true
            }},
            "publishDiagnostics": {"relatedInformation": true}
        }
    })
}

/// The params of `initialize`. `diagnostics.delay` is 0 unless `options` sets
/// it, so that results do not depend on timing.
pub fn initialize_params(capabilities: Value, mut options: Value) -> Value {
    if options.is_null() {
        options = json!({});
    }
    if let Some(map) = options.as_object_mut() {
        let diagnostics = map.entry("diagnostics").or_insert_with(|| json!({}));
        if let Some(diagnostics) = diagnostics.as_object_mut() {
            diagnostics.entry("delay").or_insert(json!(0));
        }
    }
    json!({"capabilities": capabilities, "initializationOptions": options})
}

pub struct Client {
    sender: Option<Sender<Message>>,
    receiver: Receiver<Message>,
    server: Option<JoinHandle<Exit>>,
    next_id: i32,
    notifications: VecDeque<Notification>,
}

impl Drop for Client {
    /// Ends the server while its messages can still be received: a failed
    /// send would end the test process.
    fn drop(&mut self) {
        self.sender = None;
        if let Some(server) = self.server.take() {
            let _ = server.join();
        }
    }
}

impl Client {
    /// A server that has not been initialized.
    pub fn start() -> Self {
        let (server, client) = Connection::memory();
        Self {
            sender: Some(client.sender),
            receiver: client.receiver,
            server: Some(thread::spawn(move || katex_complete_lsp::run(server))),
            next_id: 0,
            notifications: VecDeque::new(),
        }
    }

    /// Initialized with [`initialize_params`].
    pub fn new(capabilities: Value, options: Value) -> Self {
        let mut client = Self::start();
        client.result("initialize", initialize_params(capabilities, options));
        client.notify("initialized", json!({}));
        client
    }

    /// Sends any message.
    pub fn send(&self, message: Message) {
        self.sender
            .as_ref()
            .expect("connected")
            .send(message)
            .expect("the server reads");
    }

    pub fn notify(&self, method: &str, params: Value) {
        self.send(Notification::new(method.to_owned(), params).into());
    }

    /// Sends a request without waiting.
    pub fn send_request(&mut self, method: &str, params: Value) -> RequestId {
        self.next_id += 1;
        let id = RequestId::from(self.next_id);
        self.send(Request::new(id.clone(), method.to_owned(), params).into());
        id
    }

    fn receive(&mut self) -> Message {
        self.receiver
            .recv_timeout(TIMEOUT)
            .expect("a message from the server")
    }

    /// The next response, which must be the one to `id`.
    pub fn response(&mut self, id: &RequestId) -> Response {
        loop {
            match self.receive() {
                Message::Response(response) => {
                    assert_eq!(&response.id, id, "answered out of order");
                    return response;
                }
                Message::Notification(note) => self.notifications.push_back(note),
                Message::Request(request) => panic!("the server asked {}", request.method),
            }
        }
    }

    /// The result of a request that succeeds.
    pub fn result(&mut self, method: &str, params: Value) -> Value {
        let id = self.send_request(method, params);
        self.response(&id).response_result.expect(method)
    }

    /// The error of a request that fails.
    pub fn error(&mut self, method: &str, params: Value) -> ResponseError {
        let id = self.send_request(method, params);
        self.response(&id).response_result.expect_err(method)
    }

    /// The params of the next notification of `method`, kept or yet to come.
    /// Notifications of other methods stay.
    pub fn notification(&mut self, method: &str) -> Value {
        let kept = self.notifications.iter().position(|n| n.method == method);
        if let Some(note) = kept.and_then(|at| self.notifications.remove(at)) {
            return note.params;
        }
        loop {
            match self.receive() {
                Message::Notification(note) if note.method == method => return note.params,
                Message::Notification(note) => self.notifications.push_back(note),
                _ => panic!("expected {method}"),
            }
        }
    }

    /// The params of the next `publishDiagnostics`.
    pub fn publication(&mut self) -> Value {
        self.notification(PUBLISH)
    }

    /// Every notification the server has sent for what was sent to it so far,
    /// except debounced diagnostics that are not yet due. It takes them.
    pub fn drain(&mut self) -> Vec<Notification> {
        // Messages are handled in order, so this answer comes after them.
        let id = self.send_request("$/sync", Value::Null);
        self.response(&id);
        self.notifications.drain(..).collect()
    }

    pub fn open(&self, uri: &str, language_id: &str, version: i32, text: &str) {
        self.notify(
            "textDocument/didOpen",
            json!({"textDocument": {
                "uri": uri, "languageId": language_id, "version": version, "text": text
            }}),
        );
    }

    /// A change of the whole text.
    pub fn change(&self, uri: &str, version: i32, text: &str) {
        self.changes(uri, version, json!([{"text": text}]));
    }

    /// `changes` is the `contentChanges` array.
    pub fn changes(&self, uri: &str, version: i32, changes: Value) {
        self.notify(
            "textDocument/didChange",
            json!({
                "textDocument": {"uri": uri, "version": version},
                "contentChanges": changes
            }),
        );
    }

    pub fn close(&self, uri: &str) {
        self.notify(
            "textDocument/didClose",
            json!({"textDocument": {"uri": uri}}),
        );
    }

    /// Pushes `katex` as the settings.
    pub fn configure(&self, katex: Value) {
        self.notify(
            "workspace/didChangeConfiguration",
            json!({"settings": {"katex": katex}}),
        );
    }

    /// The result of a completion; `context` may be `Value::Null`.
    pub fn complete(&mut self, uri: &str, line: u32, character: u32, context: Value) -> Value {
        let mut params = json!({
            "textDocument": {"uri": uri},
            "position": {"line": line, "character": character}
        });
        if !context.is_null() {
            params["context"] = context;
        }
        self.result("textDocument/completion", params)
    }

    /// `shutdown`, `exit` and the end of the loop.
    pub fn shutdown(&mut self) -> Exit {
        assert_eq!(self.result("shutdown", Value::Null), Value::Null);
        self.exit()
    }

    /// `exit` and the end of the loop.
    pub fn exit(&mut self) -> Exit {
        self.notify("exit", Value::Null);
        self.join()
    }

    /// Closes the client's end without `exit`.
    pub fn disconnect(&mut self) -> Exit {
        self.sender = None;
        self.join()
    }

    fn join(&mut self) -> Exit {
        let server = self.server.take().expect("running");
        server.join().expect("the server thread")
    }
}
