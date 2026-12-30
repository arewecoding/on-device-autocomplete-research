//! Sessions in process (design 13.2): the lifecycle and the documents. The
//! injected panic and the stored text are tested in `server.rs`.

mod common;

use katex_complete_lsp::Exit;
use serde_json::{Value, json};

use common::{Client, LOG, PUBLISH, SHOW, snippet_client};

const MD: &str = "file:///c%3A/notes/a.md";
const TEX: &str = "file:///c%3A/notes/b.tex";

fn client() -> Client {
    Client::new(snippet_client("utf-16"), Value::Null)
}

fn published(uri: &str, version: i32) -> Value {
    json!({"uri": uri, "version": version, "diagnostics": []})
}

/// The methods of what is left, to assert that nothing was published.
fn methods(client: &mut Client) -> Vec<String> {
    client.drain().into_iter().map(|note| note.method).collect()
}

/// The messages of the `window/logMessage` notifications that are left.
fn logged(client: &mut Client) -> Vec<String> {
    client
        .drain()
        .into_iter()
        .filter(|note| note.method == LOG)
        .map(|note| note.params["message"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn before_initialize() {
    let mut client = Client::start();
    let error = client.error("textDocument/completion", json!({}));
    assert_eq!(error.code, -32002);
    assert_eq!(error.message, "the server is not initialized");
    assert_eq!(client.error("shutdown", Value::Null).code, -32002);
    // A notification is dropped.
    client.open(MD, "markdown", 1, "$a$");
    let params = common::initialize_params(snippet_client("utf-8"), Value::Null);
    let result = client.result("initialize", params);
    assert_eq!(result["capabilities"]["positionEncoding"], "utf-8");
    assert_eq!(result["serverInfo"]["name"], "katex-lsp");
    assert_eq!(methods(&mut client), [""; 0]);
    client.change(MD, 2, "$b$");
    assert_eq!(methods(&mut client), [LOG]);
    assert_eq!(client.shutdown(), Exit::Shutdown);
}

#[test]
fn exit_without_shutdown_and_a_closed_client() {
    assert_eq!(Client::start().exit(), Exit::NoShutdown);
    assert_eq!(client().exit(), Exit::NoShutdown);
    assert_eq!(Client::start().disconnect(), Exit::Eof);
    assert_eq!(client().disconnect(), Exit::Eof);
}

#[test]
fn errors_while_running() {
    let mut client = client();
    let error = client.error("initialize", json!({}));
    assert_eq!(error.code, -32600);
    for method in ["textDocument/hover", "$/foo"] {
        let error = client.error(method, json!({}));
        assert_eq!(error.code, -32601);
        assert_eq!(error.message, format!("unknown method: {method}"));
    }
    let error = client.error(
        "textDocument/completion",
        json!({"textDocument": {"uri": MD}}),
    );
    assert_eq!(error.code, -32602);
    assert_eq!(error.message, "invalid params: missing field `position`");
    let error = client.error(
        "textDocument/completion",
        json!({"textDocument": {"uri": MD}, "position": {"line": "secret", "character": 0}}),
    );
    assert_eq!(
        (error.code, error.message.as_str()),
        (-32602, "invalid params")
    );
    for method in ["$/cancelRequest", "$/setTrace", "textDocument/didSave", "x"] {
        client.notify(method, json!({"id": 1}));
    }
    assert_eq!(methods(&mut client), [""; 0]);
    client.notify("textDocument/didOpen", json!({"textDocument": "secret"}));
    assert_eq!(
        logged(&mut client),
        ["ignored textDocument/didOpen: invalid params"]
    );
    assert_eq!(client.shutdown(), Exit::Shutdown);
}

#[test]
fn after_shutdown() {
    let mut client = Client::new(
        snippet_client("utf-16"),
        json!({"diagnostics": {"delay": 5000}}),
    );
    client.open(MD, "markdown", 1, "$a$");
    assert_eq!(client.publication(), published(MD, 1));
    client.change(MD, 2, "$b$");
    // The pending diagnostics are dropped.
    assert_eq!(client.result("shutdown", Value::Null), Value::Null);
    for method in ["textDocument/completion", "shutdown", "initialize"] {
        assert_eq!(client.error(method, json!({})).code, -32600, "{method}");
    }
    client.open(TEX, "latex", 1, "$a$");
    assert_eq!(methods(&mut client), [""; 0]);
    assert_eq!(client.exit(), Exit::Shutdown);
}

#[test]
fn open_change_close_reopen() {
    let mut client = client();
    client.open(MD, "markdown", 1, "$a$");
    assert_eq!(client.publication(), published(MD, 1));
    client.change(MD, 2, "$b$");
    assert_eq!(client.publication(), published(MD, 2));
    let range = json!({"start": {"line": 0, "character": 1},
                       "end": {"line": 0, "character": 2}});
    client.changes(MD, 3, json!([{"range": range, "text": "c"}]));
    assert_eq!(client.publication(), published(MD, 3));
    client.close(MD);
    assert_eq!(client.publication(), json!({"uri": MD, "diagnostics": []}));
    assert_eq!(client.complete(MD, 0, 1, Value::Null), Value::Null);

    // It is gone: a change and a second close publish nothing.
    client.change(MD, 4, "$d$");
    client.close(MD);
    assert_eq!(methods(&mut client), [LOG]);

    client.open(MD, "markdown", 1, "$e$");
    assert_eq!(client.publication(), published(MD, 1));
    client.open(MD, "markdown", 7, "$f$");
    assert_eq!(client.publication(), published(MD, 7));
    assert_eq!(client.shutdown(), Exit::Shutdown);
}

#[test]
fn a_version_that_does_not_increase_is_applied_with_a_warning() {
    let mut client = client();
    client.open(MD, "markdown", 5, "$a$");
    assert_eq!(client.publication(), published(MD, 5));
    for version in [5, 4] {
        client.change(MD, version, "$b$");
        assert_eq!(client.publication(), published(MD, version));
        assert_eq!(
            logged(&mut client),
            ["didChange with a version that does not increase; applied"]
        );
    }
}

#[test]
fn a_debounced_burst_ends_with_the_last_version() {
    let mut client = Client::new(
        snippet_client("utf-16"),
        json!({"diagnostics": {"delay": 200}}),
    );
    client.open(MD, "markdown", 1, "$a$");
    assert_eq!(client.publication(), published(MD, 1));
    for version in 2..=4 {
        client.change(MD, version, "$b$");
    }
    // How many come before the last depends on timing.
    while client.publication() != published(MD, 4) {}
    assert_eq!(client.shutdown(), Exit::Shutdown);
}

#[test]
fn off_documents_and_disabled_diagnostics_publish_once() {
    let mut client = client();
    let uri = "file:///p.sty";
    client.open(uri, "tex", 1, "$\\fo$");
    assert_eq!(client.publication(), published(uri, 1));
    client.change(uri, 2, "$\\fo $");
    assert_eq!(methods(&mut client), [""; 0]);
    assert_eq!(client.complete(uri, 0, 4, Value::Null), Value::Null);

    client.configure(json!({"diagnostics": {"enable": false}}));
    assert_eq!(client.publication(), published(uri, 2));
    client.open(TEX, "latex", 1, "$\\fo$");
    assert_eq!(client.publication(), published(TEX, 1));
    client.change(TEX, 2, "$\\fo $");
    assert_eq!(methods(&mut client), [""; 0]);
}

#[test]
fn a_settings_push_publishes_every_document() {
    let mut client = client();
    client.open(MD, "markdown", 1, "$a$");
    client.open(TEX, "latex", 3, "$b$");
    assert_eq!(client.drain().len(), 2);
    client.configure(json!({"maxCandidates": 5}));
    let mut both = [client.publication(), client.publication()];
    both.sort_by_key(|publish| publish["version"].as_i64());
    assert_eq!(both, [published(MD, 1), published(TEX, 3)]);

    // The same again, a layer that changes nothing and one that is no object.
    client.configure(json!({"maxCandidates": 5}));
    client.configure(json!({"maxCandidates": 5, "logLevel": "warn"}));
    client.configure(json!(7));
    client.notify(
        "workspace/didChangeConfiguration",
        json!({"settings": null}),
    );
    assert_eq!(methods(&mut client), [""; 0]);

    // A bad value: one warning, and the default counts as a change.
    client.configure(json!({"maxCandidates": "many"}));
    let shown = client.notification(SHOW);
    assert_eq!(shown["type"], 2);
    assert!(shown["message"].as_str().unwrap().contains("maxCandidates"));
    assert_eq!(methods(&mut client), [PUBLISH, PUBLISH]);
}

#[test]
fn initialize_warns_once_about_bad_settings() {
    let options = json!({
        "maxCandidates": 0,
        "macros": {"\\ok": "x", "\\bad": "{"},
        "logLevel": "info",
        "colour": 1
    });
    let mut client = Client::start();
    let id = client.send_request(
        "initialize",
        common::initialize_params(snippet_client("utf-16"), options),
    );
    // Nothing comes before the answer: `response` would keep it.
    client.response(&id);
    let notes = client.drain();
    let methods: Vec<&str> = notes.iter().map(|note| note.method.as_str()).collect();
    assert_eq!(methods, [SHOW, LOG]);
    let shown = notes[0].params["message"].as_str().unwrap();
    assert!(shown.contains("katex.maxCandidates"), "{shown}");
    assert!(shown.contains("`\\bad`"), "{shown}");
    assert!(!shown.contains('{'), "{shown}");
    assert_eq!(notes[1].params["message"], "unknown setting: katex.colour");
}

#[test]
fn a_push_does_not_repeat_what_the_client_was_told() {
    let bad = json!({"maxCandidates": 0, "colour": 1, "macros": {"\\bad": "{"},
                     "logLevel": "info"});
    let mut client = Client::new(snippet_client("utf-16"), bad.clone());
    assert_eq!(methods(&mut client), [SHOW, LOG]);
    // The first push mirrors the options, as Neovim's does.
    client.configure(bad.clone());
    assert_eq!(methods(&mut client), [""; 0]);
    // A push that changes something says nothing of the old problems.
    let mut more = bad.clone();
    more["strictness"] = json!("error");
    client.configure(more.clone());
    assert_eq!(methods(&mut client), [""; 0]);
    // A new problem is told alone.
    more["definitions"] = json!(7);
    client.configure(more);
    let shown = client.notification(SHOW)["message"].to_string();
    assert!(shown.contains("katex.definitions"), "{shown}");
    assert!(!shown.contains("maxCandidates"), "{shown}");
    assert!(!shown.contains("bad"), "{shown}");
    // A problem that was gone and comes back is told again.
    client.configure(json!({"maxCandidates": 5, "macros": {}}));
    assert_eq!(methods(&mut client), [""; 0]);
    client.configure(bad);
    let shown = client.notification(SHOW)["message"].to_string();
    assert!(shown.contains("maxCandidates"), "{shown}");
}

#[test]
fn a_bad_settings_macro_is_not_tried_again_for_a_document() {
    let options = json!({"macros": {"\\bad": "{"}, "logLevel": "debug"});
    let mut client = Client::new(snippet_client("utf-16"), options);
    client.notification(SHOW);
    client.drain();
    for version in 1..=3 {
        let text = format!("\\newcommand{{\\a{}}}{{x}}", "b".repeat(version));
        client.open(TEX, "latex", 1, &text);
        client.change(TEX, 2, &format!("{text} \\newcommand{{\\c}}{{y}}"));
        client.close(TEX);
    }
    assert_eq!(logged(&mut client), [""; 0]);
}

#[test]
fn initialized_logs_the_client_name() {
    let mut params = common::initialize_params(json!({}), json!({"logLevel": "debug"}));
    params["clientInfo"] = json!({"name": "Neovim"});
    let mut client = Client::start();
    client.result("initialize", params);
    client.notify("initialized", json!({}));
    assert_eq!(logged(&mut client), ["client: Neovim"]);
}

#[test]
fn a_document_over_the_cap_gets_one_warning() {
    let mut client = client();
    let large = " ".repeat((16 << 20) + 1);
    client.open(MD, "markdown", 1, &large);
    client.change(MD, 2, &large);
    let notes = client.drain();
    let warnings: Vec<&Value> = notes
        .iter()
        .filter(|note| note.method == LOG)
        .map(|note| &note.params["message"])
        .collect();
    assert_eq!(warnings, ["a document over 16 MiB is not analysed"]);
    let publishes: Vec<&Value> = notes
        .iter()
        .filter(|note| note.method == PUBLISH)
        .map(|note| &note.params)
        .collect();
    assert_eq!(publishes, [&published(MD, 1), &published(MD, 2)]);
    assert_eq!(client.complete(MD, 0, 1, Value::Null), Value::Null);
}

#[test]
fn completion_of_an_unknown_document_is_null() {
    assert_eq!(client().complete(MD, 0, 0, Value::Null), Value::Null);
}
