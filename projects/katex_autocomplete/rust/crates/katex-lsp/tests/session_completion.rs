//! Completion in process: rows C1-C20 of design 10.1, each compared as JSON.

mod common;

use serde_json::{Value, json};

use common::{Client, snippet_client};

const MD: &str = "file:///c%3A/notes/a.md";
const TEX: &str = "file:///c%3A/notes/b.tex";

/// The `context` of a request.
fn invoked() -> Value {
    json!({"triggerKind": 1})
}

fn typed(character: &str) -> Value {
    json!({"triggerKind": 2, "triggerCharacter": character})
}

fn start(capabilities: Value) -> Client {
    Client::new(capabilities, Value::Null)
}

/// The result at `line:character` of a new session with one document.
fn ask(encoding: &str, uri: &str, text: &str, at: (u32, u32), context: Value) -> Value {
    complete(&mut start(snippet_client(encoding)), uri, text, at, context)
}

fn complete(client: &mut Client, uri: &str, text: &str, at: (u32, u32), context: Value) -> Value {
    let language = if uri == TEX { "latex" } else { "markdown" };
    client.open(uri, language, 1, text);
    client.complete(uri, at.0, at.1, context)
}

fn range(line: u32, from: u32, to: u32) -> Value {
    json!({"start": {"line": line, "character": from}, "end": {"line": line, "character": to}})
}

/// An item of plain text.
fn item(label: &str, kind: u8, detail: &str, rank: usize, at: &Value) -> Value {
    json!({
        "label": label,
        "kind": kind,
        "detail": detail,
        "filterText": label,
        "sortText": format!("{rank:04}"),
        "insertTextFormat": 1,
        "textEdit": {"range": at, "newText": label}
    })
}

fn preselected(mut item: Value) -> Value {
    item["preselect"] = json!(true);
    item
}

fn snippet(mut item: Value, new_text: &str) -> Value {
    item["insertTextFormat"] = json!(2);
    item["textEdit"]["newText"] = json!(new_text);
    item
}

fn list(incomplete: bool, items: Vec<Value>) -> Value {
    json!({"isIncomplete": incomplete, "items": Value::Array(items)})
}

/// Item 0 of a list, which must be marked as incomplete.
fn first(result: &Value) -> &Value {
    assert_eq!(result["isIncomplete"], true, "{result}");
    &result["items"][0]
}

/// `\frac` as rows C2-C4 give it.
fn frac(from: u32, to: u32) -> Value {
    let at = range(0, from, to);
    let item = item("\\frac", 15, "fractions", 0, &at);
    preselected(snippet(item, "\\\\frac{$1\\}{$2\\}"))
}

#[test]
fn c1_a_command() {
    let mut client = Client::new(snippet_client("utf-16"), json!({"maxCandidates": 3}));
    client.open(MD, "markdown", 1, "Euler: $e^{i\\pi}\\al$");
    let id = client.send_request(
        "textDocument/completion",
        json!({
            "textDocument": {"uri": MD},
            "position": {"line": 0, "character": 19},
            "context": typed("\\")
        }),
    );
    let result = client.response(&id).response_result.unwrap();
    let at = range(0, 16, 19);
    let expected = list(
        true,
        vec![
            preselected(item("\\alpha", 3, "symbols", 0, &at)),
            item("\\alef", 3, "macros", 1, &at),
            item("\\aleph", 3, "symbols", 2, &at),
        ],
    );
    assert_eq!(result, expected);
    // Absent fields are left out, not sent as `null`.
    assert!(!result.to_string().contains("null"));
}

#[test]
fn c2_to_c4_a_snippet_in_each_encoding() {
    for (encoding, character, from) in [("utf-16", 7, 4), ("utf-8", 9, 6), ("utf-32", 6, 3)] {
        let text = "\u{1d465}+$\\fr$";
        let result = ask(encoding, MD, text, (0, character), typed("\\"));
        assert_eq!(*first(&result), frac(from, character), "{encoding}");
    }
}

#[test]
fn c5_without_snippet_support() {
    let mut capabilities = snippet_client("utf-16");
    capabilities["textDocument"]["completion"]["completionItem"]["snippetSupport"] = json!(false);
    let result = complete(
        &mut start(capabilities),
        MD,
        "\u{1d465}+$\\fr$",
        (0, 7),
        typed("\\"),
    );
    let at = range(0, 4, 7);
    // Plain text is not of kind `Snippet`, which Helix would parse as one.
    let mut expected = preselected(item("\\frac", 3, "fractions", 0, &at));
    expected["textEdit"]["newText"] = json!("\\frac{}{}");
    assert_eq!(*first(&result), expected);
}

#[test]
fn c6_a_script() {
    // Row C6 is a client that knows `Operator`; `snippet_client` lists no
    // kinds, so there it falls back to `Keyword`.
    let mut capabilities = snippet_client("utf-16");
    capabilities["textDocument"]["completion"]["completionItemKind"] =
        json!({"valueSet": [14, 24]});
    let result = complete(&mut start(capabilities), MD, "$x^$", (0, 3), typed("^"));
    let script = item("{}", 24, "superscript", 0, &range(0, 3, 3));
    let mut expected = snippet(script, "{$1\\}");
    expected["filterText"] = json!("");
    assert_eq!(result, list(false, vec![expected.clone()]));

    let result = ask("utf-16", MD, "$x^$", (0, 3), typed("^"));
    expected["kind"] = json!(14);
    assert_eq!(result, list(false, vec![expected]));
}

#[test]
fn c7_an_environment_over_an_auto_closed_brace() {
    let result = ask("utf-16", TEX, "$\\begin{}$", (0, 8), typed("{"));
    let mut expected = snippet(
        item("aligned", 9, "environments", 0, &range(0, 8, 9)),
        "aligned\\} $1 \\\\end{aligned\\}",
    );
    expected["filterText"] = json!("aligned");
    assert_eq!(*first(&result), expected);
}

#[test]
fn c8_a_template_inside_a_quote() {
    let mut capabilities = snippet_client("utf-16");
    capabilities["textDocument"]["completion"]["completionItem"]["insertTextModeSupport"] =
        json!({"valueSet": [1, 2]});
    let result = complete(
        &mut start(capabilities),
        MD,
        "> $$\n> \\begin{al\n> $$",
        (1, 11),
        invoked(),
    );
    let mut expected = snippet(
        item("aligned", 9, "environments", 0, &range(1, 9, 11)),
        "aligned\\}\n>   $1\n> \\\\end{aligned\\}",
    );
    expected["filterText"] = json!("aligned");
    expected["insertTextMode"] = json!(1);
    let expected = preselected(expected);
    assert_eq!(*first(&result), expected);
}

#[test]
fn c9_after_a_letter_an_invoked_request_is_automatic() {
    let result = ask("utf-16", TEX, "$\\frac{a$", (0, 8), invoked());
    assert_eq!(result, list(false, Vec::new()));
}

#[test]
fn c10_after_a_space_it_is_invoked() {
    let result = ask("utf-16", TEX, "$\\frac{a $", (0, 9), invoked());
    let expected = snippet(item("}{}", 14, "close", 0, &range(0, 9, 9)), "\\}{$1\\}");
    assert_eq!(result, list(false, vec![expected]));
}

#[test]
fn c11_to_c13_outside_math() {
    let cases = [
        (MD, "Hello \\al", 9),
        (MD, "`$\\al$`", 5),
        (TEX, "% $\\al$", 6),
    ];
    for (uri, text, character) in cases {
        let result = ask("utf-16", uri, text, (0, character), invoked());
        assert_eq!(result, Value::Null, "{text}");
    }
}

#[test]
fn c14_in_the_middle_of_a_word() {
    let result = ask("utf-16", MD, "$\\alpha$", (0, 4), invoked());
    assert_eq!(
        *first(&result),
        item("\\alpha", 3, "symbols", 0, &range(0, 1, 7))
    );
}

#[test]
fn c15_crlf() {
    let result = ask("utf-16", MD, "a\r\n$$\r\n\\sq\r\n$$", (2, 3), typed("\\"));
    let item = item("\\sqrt", 15, "roots", 0, &range(2, 0, 3));
    assert_eq!(
        *first(&result),
        preselected(snippet(item, "\\\\sqrt{$1\\}"))
    );
}

#[test]
fn c15_a_template_in_a_crlf_document() {
    let text = "a\r\n> $$\r\n> \\begin{al\r\n> $$";
    // A snippet has `\n` alone; the editor writes the document's line ending.
    let result = ask("utf-16", MD, text, (2, 11), invoked());
    assert_eq!(
        first(&result)["textEdit"]["newText"],
        "aligned\\}\n>   $1\n> \\\\end{aligned\\}"
    );

    // Plain text is inserted as it is by some editors, so it has CRLF.
    let mut capabilities = snippet_client("utf-16");
    capabilities["textDocument"]["completion"]["completionItem"]["snippetSupport"] = json!(false);
    let result = complete(&mut start(capabilities), MD, text, (2, 11), invoked());
    assert_eq!(first(&result)["insertTextFormat"], 1);
    assert_eq!(
        first(&result)["textEdit"]["newText"],
        "aligned}\r\n>   \r\n> \\end{aligned}"
    );
}

#[test]
fn c16_utf8_columns() {
    let result = ask("utf-8", MD, "é $\\al$", (0, 7), typed("\\"));
    let expected = item("\\alpha", 3, "symbols", 0, &range(0, 4, 7));
    assert_eq!(*first(&result), preselected(expected));
}

#[test]
fn c17_a_harvested_macro() {
    let text = "\\newcommand{\\RR}{\\mathbb{R}}\n$\\RR$";
    let result = ask("utf-16", TEX, text, (1, 4), invoked());
    let expected = item("\\RR", 6, "host macro", 0, &range(1, 1, 4));
    assert_eq!(*first(&result), expected);
}

#[test]
fn c18_an_open_region() {
    let result = ask("utf-16", MD, "Let $\\fr", (0, 8), typed("\\"));
    assert_eq!(*first(&result), frac(5, 8));
}

#[test]
fn c19_a_delimiter() {
    let result = ask("utf-16", MD, "$\\left(x\\ri$", (0, 11), invoked());
    let expected = item("\\right)", 14, "close", 0, &range(0, 8, 11));
    assert_eq!(*first(&result), preselected(expected));
}

#[test]
fn c20_no_document() {
    let mut client = start(snippet_client("utf-16"));
    assert_eq!(client.complete(MD, 0, 4, invoked()), Value::Null);
    client.open(MD, "markdown", 1, "$\\al$");
    assert_eq!(client.complete(TEX, 0, 4, invoked()), Value::Null);
    assert_ne!(client.complete(MD, 0, 4, invoked()), Value::Null);
}
