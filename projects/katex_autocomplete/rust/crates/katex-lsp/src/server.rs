//! The lifecycle state machine, the loop, dispatch, the panic guard and the
//! debounce (design sections 5 and 9.1).

use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::time::Instant;

use crossbeam_channel::{RecvTimeoutError, Sender};
use katex_complete::Engine;
use lsp_server::{Connection, ErrorCode, Message, Notification, Request, Response};
use serde_json::Value;

use crate::Exit;
use crate::capabilities::{self, ClientCapabilities};
use crate::completion;
use crate::config::{self, Parsed, Settings};
use crate::diagnostics;
use crate::document::{Document, Env, Store, engine_for, kind_of};
use crate::log::{Level, Logger};
use crate::macros::Harvester;
use crate::position::apply_change;
use crate::protocol::{
    CompletionParams, DidChangeConfigurationParams, DidChangeParams, DidCloseParams, DidOpenParams,
    parse_params,
};
use crate::regions::DocKind;

/// The request and notification that panics, for the guard tests.
#[cfg(test)]
const TEST_PANIC: &str = "katex/testPanic";

/// Runs the server until `exit` or until the client's end closes.
///
/// A send that fails ends the process: the writer is gone, and the reader may
/// block on stdin for good (design 5.1).
#[allow(clippy::needless_pass_by_value)] // Dropping it ends the writer thread.
pub(crate) fn serve(connection: Connection) -> Exit {
    let mut server = Server {
        sender: connection.sender.clone(),
        state: State::Uninitialized,
    };
    loop {
        let next = match server.next_deadline() {
            // A waiting message comes before due diagnostics.
            Some(at) => connection.receiver.recv_deadline(at),
            None => connection
                .receiver
                .recv()
                .map_err(|_| RecvTimeoutError::Disconnected),
        };
        match next {
            Ok(message) => {
                if let Some(exit) = server.dispatch(message) {
                    return exit;
                }
            }
            Err(RecvTimeoutError::Timeout) => server.publish_due(Instant::now()),
            Err(RecvTimeoutError::Disconnected) => return Exit::Eof,
        }
    }
}

fn send(sender: &Sender<Message>, message: Message) {
    if sender.send(message).is_err() {
        std::process::exit(1);
    }
}

/// The error of a request.
struct Failure {
    code: ErrorCode,
    message: String,
}

impl Failure {
    fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

enum State {
    Uninitialized,
    Running(Box<Session>),
    ShuttingDown,
}

struct Server {
    sender: Sender<Message>,
    state: State,
}

impl Server {
    /// Handles one message; `Some` ends the loop. A panic is contained here.
    fn dispatch(&mut self, message: Message) -> Option<Exit> {
        match message {
            Message::Request(request) => self.request(request),
            Message::Notification(note) if note.method == "exit" => {
                return Some(match self.state {
                    State::ShuttingDown => Exit::Shutdown,
                    _ => Exit::NoShutdown,
                });
            }
            Message::Notification(note) => {
                // Before `initialize` and after `shutdown` they are dropped.
                if let State::Running(session) = &mut self.state {
                    let handled = catch_unwind(AssertUnwindSafe(|| session.notification(note)));
                    if handled.is_err() {
                        session
                            .logger
                            .log(Level::Error, "a notification handler panicked");
                    }
                }
            }
            // The server sends no requests.
            Message::Response(_) => {}
        }
        None
    }

    /// Answers one request.
    fn request(&mut self, request: Request) {
        let id = request.id.clone();
        let answered = catch_unwind(AssertUnwindSafe(|| self.answer(request)));
        let response = match answered {
            Ok(Ok(result)) => Response::new_ok(id, result),
            Ok(Err(failure)) => Response::new_err(id, failure.code as i32, failure.message),
            Err(_) => {
                const PANIC: &str = "a request handler panicked";
                match &self.state {
                    State::Running(session) => session.logger.log(Level::Error, PANIC),
                    _ => Logger::default().log(Level::Error, PANIC),
                }
                Response::new_err(
                    id,
                    ErrorCode::InternalError as i32,
                    "internal error (see the server log)".to_owned(),
                )
            }
        };
        send(&self.sender, response.into());
        // The log and the warnings of `initialize` follow its answer.
        if let State::Running(session) = &mut self.state {
            session.connect();
        }
    }

    fn answer(&mut self, request: Request) -> Result<Value, Failure> {
        let method = request.method.as_str();
        match &mut self.state {
            State::Uninitialized if method == "initialize" => {
                let client = capabilities::read(&request.params);
                let result = capabilities::initialize_result(client.encoding);
                self.state = State::Running(Box::new(Session::new(client, self.sender.clone())));
                Ok(result)
            }
            State::Uninitialized => Err(Failure::new(
                ErrorCode::ServerNotInitialized,
                "the server is not initialized",
            )),
            State::ShuttingDown => Err(Failure::new(
                ErrorCode::InvalidRequest,
                "the server is shutting down",
            )),
            State::Running(session) => match method {
                "initialize" => Err(Failure::new(
                    ErrorCode::InvalidRequest,
                    "the server is already initialized",
                )),
                "shutdown" => {
                    // Pending diagnostics go with the session.
                    self.state = State::ShuttingDown;
                    Ok(Value::Null)
                }
                "textDocument/completion" => session.completion(request.params),
                #[cfg(test)]
                TEST_PANIC => panic!("an injected panic"),
                _ => Err(Failure::new(
                    ErrorCode::MethodNotFound,
                    format!("unknown method: {method}"),
                )),
            },
        }
    }

    fn next_deadline(&self) -> Option<Instant> {
        match &self.state {
            State::Running(session) => session.due.values().min().copied(),
            _ => None,
        }
    }

    fn publish_due(&mut self, now: Instant) {
        let State::Running(session) = &mut self.state else {
            return;
        };
        let due: Vec<String> = session
            .due
            .iter()
            .filter(|&(_, &at)| at <= now)
            .map(|(uri, _)| uri.clone())
            .collect();
        for uri in due {
            session.publish(&uri);
        }
    }
}

/// What exists from `initialize` to `shutdown`.
struct Session {
    sender: Sender<Message>,
    logger: Logger,
    client: ClientCapabilities,
    /// The settings as parsed, to tell whether a push changes anything.
    requested: Settings,
    /// The settings in force: `requested` without the macros that the engine
    /// refuses, so that no document's engine tries them again.
    settings: Settings,
    /// The names of those macros.
    refused: Vec<String>,
    /// The warnings and unknown keys of the settings that the client has been
    /// told of and that still hold.
    told: (Vec<String>, Vec<String>),
    /// The base engine.
    engine: Arc<Engine>,
    harvester: Harvester,
    store: Store,
    /// When each changed document is to be checked.
    due: HashMap<String, Instant>,
    connected: bool,
    /// The settings warnings and unknown keys that wait for the connection.
    startup: Parsed,
}

impl Session {
    fn new(client: ClientCapabilities, sender: Sender<Message>) -> Self {
        let mut parsed = config::parse(client.initialization_options.as_ref(), None);
        let requested = parsed.settings.clone();
        let (settings, engine, refused) = build(requested.clone());
        parsed
            .warnings
            .extend(refused.iter().map(|name| unusable(name)));
        Self {
            sender,
            logger: Logger::default(),
            client,
            requested,
            settings,
            refused,
            told: Default::default(),
            engine,
            harvester: Harvester::default(),
            store: Store::default(),
            due: HashMap::new(),
            connected: false,
            startup: parsed,
        }
    }

    /// Sends the log to the client, once `initialize` is answered.
    fn connect(&mut self) {
        if self.connected {
            return;
        }
        self.connected = true;
        self.logger.connect(self.sender.clone());
        let parsed = std::mem::take(&mut self.startup);
        self.report(parsed.warnings, parsed.unknown);
    }

    /// The level of the settings, one warning for their new problems, and the
    /// new unknown keys. A push that repeats a problem says nothing of it.
    fn report(&mut self, warnings: Vec<String>, unknown: Vec<String>) {
        self.logger.set_level(self.settings.log_level);
        let new: Vec<&str> = warnings
            .iter()
            .filter(|line| !self.told.0.contains(line))
            .map(String::as_str)
            .collect();
        if !new.is_empty() {
            let message = format!("katex-lsp: {}", new.join("\n"));
            self.logger.show_warning(&message);
        }
        for key in unknown.iter().filter(|key| !self.told.1.contains(key)) {
            let message = format!("unknown setting: katex.{key}");
            self.logger.log(Level::Info, &message);
        }
        self.told = (warnings, unknown);
    }

    fn completion(&mut self, params: Value) -> Result<Value, Failure> {
        let params: CompletionParams = parse_params(params)
            .map_err(|message| Failure::new(ErrorCode::InvalidParams, message))?;
        let list = self
            .store
            .documents
            .get(&params.text_document.uri)
            .and_then(|document| {
                completion::complete(
                    document,
                    &params,
                    &self.client,
                    &self.settings,
                    &self.logger,
                )
            });
        serde_json::to_value(list).map_err(|_| {
            Failure::new(
                ErrorCode::InternalError,
                "internal error (see the server log)",
            )
        })
    }

    fn notification(&mut self, note: Notification) {
        let handled = match note.method.as_str() {
            "initialized" => {
                if let Some(name) = &self.client.client_name {
                    self.logger.log(Level::Debug, &format!("client: {name}"));
                }
                Ok(())
            }
            "textDocument/didOpen" => parse_params(note.params).map(|params| self.did_open(params)),
            "textDocument/didChange" => {
                parse_params(note.params).map(|params| self.did_change(params))
            }
            "textDocument/didClose" => {
                parse_params(note.params).map(|params| self.did_close(params))
            }
            "workspace/didChangeConfiguration" => {
                parse_params(note.params).map(|params| self.did_change_configuration(&params))
            }
            #[cfg(test)]
            TEST_PANIC => panic!("an injected panic"),
            method => {
                let message = format!("ignored the notification {method}");
                self.logger.log(Level::Debug, &message);
                Ok(())
            }
        };
        if let Err(error) = handled {
            let message = format!("ignored {}: {error}", note.method);
            self.logger.log(Level::Warn, &message);
        }
    }

    fn did_open(&mut self, params: DidOpenParams) {
        let item = params.text_document;
        if self.store.documents.contains_key(&item.uri) {
            self.logger.log(
                Level::Warn,
                "didOpen of a document that is open replaces it",
            );
        }
        let kind = kind_of(&item.language_id, &item.uri);
        let mut env = Env {
            base: &self.engine,
            settings: &self.settings,
            harvester: &mut self.harvester,
            logger: &self.logger,
        };
        let document = Document::new(item.uri.clone(), kind, item.version, item.text, &mut env);
        self.store.documents.insert(item.uri.clone(), document);
        self.publish(&item.uri);
    }

    fn did_change(&mut self, params: DidChangeParams) {
        let id = params.text_document;
        let Some(document) = self.store.documents.get_mut(&id.uri) else {
            self.logger.log(
                Level::Warn,
                "ignored didChange of a document that is not open",
            );
            return;
        };
        if id.version <= document.version {
            let message = "didChange with a version that does not increase; applied";
            self.logger.log(Level::Warn, message);
        }
        // A change of the whole text needs no copy of the old one, nor its
        // line index.
        let changes = params.content_changes;
        let whole = changes.iter().rposition(|change| change.range.is_none());
        let mut text = if whole.is_some() {
            String::new()
        } else {
            document.text.clone()
        };
        let mut index = whole.is_none().then(|| document.index.clone());
        for change in &changes[whole.unwrap_or(0)..] {
            apply_change(&mut text, &mut index, change, self.client.encoding);
        }
        let mut env = Env {
            base: &self.engine,
            settings: &self.settings,
            harvester: &mut self.harvester,
            logger: &self.logger,
        };
        document.update(id.version, text, &mut env);
        if document.kind == DocKind::Off || !self.settings.diagnostics_enable {
            return;
        }
        let delay = self.settings.diagnostics_delay;
        if delay.is_zero() {
            self.publish(&id.uri);
        } else {
            self.due.insert(id.uri, Instant::now() + delay);
        }
    }

    fn did_close(&mut self, params: DidCloseParams) {
        let uri = params.text_document.uri;
        self.due.remove(&uri);
        if self.store.documents.remove(&uri).is_some() {
            send(
                &self.sender,
                diagnostics::publish(&uri, None, Vec::new()).into(),
            );
        }
    }

    fn did_change_configuration(&mut self, params: &DidChangeConfigurationParams) {
        let Some(katex) = params
            .settings
            .get("katex")
            .filter(|katex| katex.is_object())
        else {
            return;
        };
        let mut parsed = config::parse(self.client.initialization_options.as_ref(), Some(katex));
        if parsed.settings == self.requested {
            parsed
                .warnings
                .extend(self.refused.iter().map(|name| unusable(name)));
            self.report(parsed.warnings, parsed.unknown);
            return;
        }
        let requested = parsed.settings;
        let (settings, engine, refused) = build(requested.clone());
        parsed
            .warnings
            .extend(refused.iter().map(|name| unusable(name)));
        self.logger.set_level(settings.log_level);

        // Every document is analysed before anything changes: a panic on the
        // way leaves the old settings, and the same push can be tried again.
        let mut env = Env {
            base: &engine,
            settings: &settings,
            harvester: &mut self.harvester,
            logger: &self.logger,
        };
        let analyses: Vec<_> = self
            .store
            .documents
            .iter()
            .map(|(uri, document)| (uri.clone(), document.reanalyse(&mut env)))
            .collect();
        for (uri, analysis) in analyses {
            if let Some(document) = self.store.documents.get_mut(&uri) {
                document.reconfigure(analysis);
            }
        }
        self.requested = requested;
        self.settings = settings;
        self.engine = engine;
        self.refused = refused;
        self.report(parsed.warnings, parsed.unknown);

        let uris: Vec<String> = self.store.documents.keys().cloned().collect();
        for uri in uris {
            self.publish(&uri);
        }
    }

    /// Publishes the diagnostics of a document's current text now. An Off
    /// document, or any with diagnostics disabled, gets an empty list.
    fn publish(&mut self, uri: &str) {
        // First, so that a panicking pass is not run again and again.
        self.due.remove(uri);
        let Some(document) = self.store.documents.get_mut(uri) else {
            return;
        };
        let found = if document.kind == DocKind::Off || !self.settings.diagnostics_enable {
            Some(Vec::new())
        } else {
            catch_unwind(AssertUnwindSafe(|| {
                diagnostics::pass(document, &self.client, &self.logger)
            }))
            .ok()
        };
        let Some(found) = found else {
            self.logger.log(Level::Error, "a diagnostics pass panicked");
            return;
        };
        let note = diagnostics::publish(&document.uri, Some(document.version), found);
        send(&self.sender, note.into());
    }
}

/// The settings in force and the base engine for `settings`, and the names of
/// the macros that the engine refuses.
fn build(mut settings: Settings) -> (Settings, Arc<Engine>, Vec<String>) {
    let (engine, refused) = engine_for(&settings, settings.macros.clone());
    settings.macros.retain(|one| !refused.contains(&one.name));
    (settings, engine, refused)
}

/// The warning for a settings macro that the engine refuses.
fn unusable(name: &str) -> String {
    format!("katex.macros: `{name}` cannot be used; it is dropped")
}

#[cfg(test)]
mod tests {
    use std::process::{Command, Stdio};
    use std::sync::Arc;
    use std::thread;
    use std::time::Duration;

    use crossbeam_channel::unbounded;
    use katex_complete::Strictness;
    use lsp_server::{Connection, Message, Notification, Request, RequestId, Response};
    use serde_json::{Value, json};

    use super::{Server, State, TEST_PANIC, serve};
    use crate::Exit;
    use crate::document::PANIC_WHEN_STRICT;

    fn request(id: i32, method: &str, params: Value) -> Message {
        Request::new(RequestId::from(id), method.to_owned(), params).into()
    }

    fn note(method: &str, params: Value) -> Message {
        Notification::new(method.to_owned(), params).into()
    }

    /// The next response; the messages of the logs before it go to `logged`.
    fn response(client: &Connection, logged: &mut Vec<Value>) -> Response {
        loop {
            match client.receiver.recv_timeout(Duration::from_secs(10)) {
                Ok(Message::Response(response)) => return response,
                Ok(Message::Notification(note)) => logged.push(note.params["message"].clone()),
                Ok(_) => {}
                Err(error) => panic!("no response: {error}"),
            }
        }
    }

    /// Design 13.2's injected panic. It lives here because the trigger is
    /// compiled only for the unit tests.
    #[test]
    fn a_panic_answers_internal_error_and_the_server_lives_on() {
        let (server, client) = Connection::memory();
        let thread = thread::spawn(move || crate::run(server));
        let send = |message| client.sender.send(message).unwrap();
        let mut logged = Vec::new();
        send(request(1, "initialize", json!({})));
        assert!(response(&client, &mut logged).response_result.is_ok());

        send(request(2, TEST_PANIC, Value::Null));
        let failed = response(&client, &mut logged);
        assert_eq!(failed.id, RequestId::from(2));
        let error = failed.response_result.unwrap_err();
        assert_eq!(error.code, -32603);
        assert_eq!(error.message, "internal error (see the server log)");

        send(note(TEST_PANIC, Value::Null));
        send(request(3, "shutdown", Value::Null));
        let done = response(&client, &mut logged);
        assert_eq!(done.id, RequestId::from(3));
        assert_eq!(done.response_result.unwrap(), Value::Null);
        send(note("exit", Value::Null));
        assert_eq!(thread.join().unwrap(), Exit::Shutdown);
        // Both panics were logged, without their messages.
        assert_eq!(
            logged,
            [
                json!("a request handler panicked"),
                json!("a notification handler panicked")
            ]
        );
    }

    /// The text of the only document, and its number of closed regions.
    fn document(server: &Server) -> (String, usize) {
        let State::Running(session) = &server.state else {
            panic!("not running");
        };
        let document = &session.store.documents["file:///a.md"];
        (document.text.clone(), document.regions.closed.len())
    }

    #[test]
    fn changes_reach_the_stored_text_and_its_regions() {
        let (sender, _receiver) = unbounded();
        let mut server = Server {
            sender,
            state: State::Uninitialized,
        };
        let params = json!({"capabilities": {"general": {"positionEncodings": ["utf-16"]}}});
        server.dispatch(request(1, "initialize", params));
        let uri = "file:///a.md";
        let open = |text: &str| {
            let item = json!({"uri": uri, "languageId": "markdown", "version": 1, "text": text});
            note("textDocument/didOpen", json!({"textDocument": item}))
        };
        let change = |version: i32, changes: Value| {
            let id = json!({"uri": uri, "version": version});
            let params = json!({"textDocument": id, "contentChanges": changes});
            note("textDocument/didChange", params)
        };
        let range = |from: u32, to: u32, text: &str| {
            let at = |character| json!({"line": 1, "character": character});
            json!({"range": {"start": at(from), "end": at(to)}, "text": text})
        };
        server.dispatch(open("\u{1d465}\nab"));
        assert_eq!(document(&server), ("\u{1d465}\nab".to_owned(), 0));

        // In order: the second range counts the first change.
        server.dispatch(change(2, json!([range(0, 0, "$"), range(3, 3, "$")])));
        assert_eq!(document(&server), ("\u{1d465}\n$ab$".to_owned(), 1));
        // A whole text, then a range into it. A version that does not
        // increase is applied too.
        server.dispatch(change(
            2,
            json!([range(0, 1, "lost"), {"text": "x\n$y$"}, range(3, 3, " $z$")]),
        ));
        assert_eq!(document(&server), ("x\n$y$ $z$".to_owned(), 2));
        server.dispatch(change(1, json!([{"text": "none"}])));
        assert_eq!(document(&server), ("none".to_owned(), 0));
        // A second open replaces the first.
        server.dispatch(open("$a$"));
        assert_eq!(document(&server), ("$a$".to_owned(), 1));
        // A push changes how the same text is read.
        server.dispatch(change(2, json!([{"text": "\\(a\\)"}])));
        assert_eq!(document(&server).1, 1);
        let settings = json!({"katex": {"markdown": {"brackets": false}}});
        server.dispatch(note(
            "workspace/didChangeConfiguration",
            json!({"settings": settings}),
        ));
        assert_eq!(document(&server).1, 0);
    }

    #[test]
    fn a_panic_in_a_settings_push_leaves_the_old_settings() {
        let (sender, _receiver) = unbounded();
        let mut server = Server {
            sender,
            state: State::Uninitialized,
        };
        server.dispatch(request(1, "initialize", json!({})));
        let open = |uri: &str, text: &str| {
            let item = json!({"uri": uri, "languageId": "markdown", "version": 1, "text": text});
            note("textDocument/didOpen", json!({"textDocument": item}))
        };
        for name in ["a", "b", "c", "d"] {
            server.dispatch(open(&format!("file:///{name}.md"), "\\(x\\)"));
        }
        server.dispatch(open("file:///p.md", PANIC_WHEN_STRICT));
        let push = || {
            let settings = json!({"katex": {"strictness": "error"}});
            note(
                "workspace/didChangeConfiguration",
                json!({"settings": settings}),
            )
        };
        // Whether the engine of every document is the base one of now.
        let state = |server: &Server| {
            let State::Running(session) = &server.state else {
                panic!("not running");
            };
            let all_base = session
                .store
                .documents
                .values()
                .all(|document| Arc::ptr_eq(&document.engine, &session.engine));
            (
                session.settings.strictness,
                Arc::clone(&session.engine),
                all_base,
            )
        };
        let (strictness, engine, all_base) = state(&server);
        assert!(all_base);

        server.dispatch(push());
        let after = state(&server);
        assert_eq!(after.0, strictness);
        assert!(Arc::ptr_eq(&after.1, &engine));
        assert!(after.2);

        // The same push takes effect once the panic is gone.
        server.dispatch(note(
            "textDocument/didClose",
            json!({"textDocument": {"uri": "file:///p.md"}}),
        ));
        server.dispatch(push());
        let after = state(&server);
        assert_eq!(after.0, Strictness::Error);
        assert!(!Arc::ptr_eq(&after.1, &engine));
        assert!(after.2);
    }

    /// The process ends, so the server runs in a copy of the test binary.
    #[test]
    fn a_send_that_fails_ends_the_process_with_1() {
        const CHILD: &str = "KATEX_LSP_TEST_WRITER_GONE";
        if std::env::var_os(CHILD).is_some() {
            let (server, client) = Connection::memory();
            client
                .sender
                .send(request(1, "initialize", json!({})))
                .unwrap();
            drop(client.receiver);
            serve(server);
            panic!("the server returned");
        }
        let name = "server::tests::a_send_that_fails_ends_the_process_with_1";
        let status = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", name])
            .env(CHILD, "1")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .unwrap();
        assert_eq!(status.code(), Some(1));
    }
}
