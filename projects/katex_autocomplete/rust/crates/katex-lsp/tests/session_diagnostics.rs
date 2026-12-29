//! Sessions in process (design 13.2): the diagnostics rows D1-D18 of section
//! 10.2, and when they are published.
// Owned JSON reads better in calls.
#![allow(clippy::needless_pass_by_value)]

mod common;

use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use common::{Client, PUBLISH, initialize_params, snippet_client};

const MD: &str = "file:///c%3A/notes/a.md";
const TEX: &str = "file:///c%3A/notes/b.tex";

fn client() -> Client {
    Client::new(snippet_client("utf-16"), Value::Null)
}

fn delayed(delay: u32) -> Client {
    Client::new(
        snippet_client("utf-16"),
        json!({"diagnostics": {"delay": delay}}),
    )
}

/// The whole params of the publication for `text`, opened as version 3.
fn open(client: &mut Client, uri: &str, text: &str) -> Value {
    let language = if uri == TEX { "latex" } else { "markdown" };
    client.open(uri, language, 3, text);
    client.publication()
}

fn published(uri: &str, version: i32, diagnostics: &Value) -> Value {
    json!({"uri": uri, "version": version, "diagnostics": diagnostics})
}

fn range(start: (u32, u32), end: (u32, u32)) -> Value {
    json!({
        "start": {"line": start.0, "character": start.1},
        "end": {"line": end.0, "character": end.1}
    })
}

/// An Error without related information.
fn error(code: &str, range: Value, message: &str) -> Value {
    json!({
        "range": range,
        "severity": 1,
        "code": code,
        "source": "katex",
        "message": message
    })
}

/// D1's diagnostic, which D16 has too.
fn unclosed_brace(uri: &str) -> Value {
    let mut diagnostic = error(
        "unclosed",
        range((0, 9), (0, 10)),
        "`{` is not closed before the formula ends",
    );
    diagnostic["relatedInformation"] = json!([{
        "location": {"uri": uri, "range": range((0, 11), (0, 11))},
        "message": "the formula ends here"
    }]);
    diagnostic
}

/// Checks that the document `text` alone publishes exactly `diagnostics`.
fn row(uri: &str, text: &str, diagnostics: &Value) {
    let mut client = client();
    assert_eq!(
        open(&mut client, uri, text),
        published(uri, 3, diagnostics),
        "{text:?}"
    );
    assert!(client.drain().is_empty(), "{text:?}");
}

#[test]
fn d1_unclosed_brace() {
    // The message as sent in the design, field by field.
    let expected = json!({
        "uri": "file:///c%3A/notes/a.md",
        "version": 3,
        "diagnostics": [{
            "range": {
                "start": {"line": 0, "character": 9},
                "end": {"line": 0, "character": 10}
            },
            "severity": 1,
            "code": "unclosed",
            "source": "katex",
            "message": "`{` is not closed before the formula ends",
            "relatedInformation": [{
                "location": {
                    "uri": "file:///c%3A/notes/a.md",
                    "range": {
                        "start": {"line": 0, "character": 11},
                        "end": {"line": 0, "character": 11}
                    }
                },
                "message": "the formula ends here"
            }]
        }]
    });
    assert_eq!(open(&mut client(), MD, "$\\frac{a}{b$"), expected);
}

#[test]
fn d2_unknown_command() {
    let found = error(
        "unknownCommand",
        range((0, 1), (0, 4)),
        "Unknown command `\\fr`",
    );
    row(MD, "$\\fr$", &json!([found]));
}

#[test]
fn d3_unknown_command_is_a_warning_in_latex() {
    let mut found = error(
        "unknownCommand",
        range((0, 1), (0, 5)),
        "Unknown command `\\foo`",
    );
    found["severity"] = json!(2);
    row(TEX, "$\\foo$", &json!([found]));
}

#[test]
fn d4_ampersand() {
    let found = error(
        "ampersandOutsideAlignment",
        range((0, 3), (0, 4)),
        "`&` is allowed only inside an alignment",
    );
    row(MD, "$a & b$", &json!([found]));
}

#[test]
fn d5_and_d6_display_only() {
    let found = error(
        "displayOnly",
        range((0, 1), (0, 14)),
        "`\\begin{align}` works only in display math",
    );
    row(MD, "$\\begin{align}x\\end{align}$", &json!([found]));
    row(MD, "$$\\begin{align}x\\end{align}$$", &json!([]));
}

#[test]
fn d7_double_superscript() {
    let found = error(
        "doubleSuperscript",
        range((0, 4), (0, 5)),
        "Double superscript",
    );
    row(MD, "$x^2^3$", &json!([found]));
}

#[test]
fn d8_only_the_first_of_a_formula() {
    let found = error(
        "unknownCommand",
        range((0, 1), (0, 5)),
        "Unknown command `\\foo`",
    );
    row(MD, "$\\foo \\baz$", &json!([found]));
}

#[test]
fn d9_quoted_display_math() {
    let found = error(
        "unknownCommand",
        range((1, 6), (1, 9)),
        "Unknown command `\\fo`",
    );
    row(MD, "> $$\n> a = \\fo\n> $$", &json!([found]));
}

#[test]
fn d10_an_open_region_is_not_checked() {
    row(MD, "Let $\\frac{a", &json!([]));
}

#[test]
fn d11_a_setting_macro() {
    let options = json!({"macros": {"\\RR": "\\mathbb{R}"}});
    let mut client = Client::new(snippet_client("utf-16"), options);
    assert_eq!(
        open(&mut client, MD, "$\\RR$"),
        published(MD, 3, &json!([]))
    );
}

#[test]
fn d12_a_label_in_an_equation() {
    let text = "\\begin{equation}\na = b \\label{eq:1}\n\\end{equation}";
    row(TEX, text, &json!([]));
}

#[test]
fn d13_flalign_is_not_checked() {
    row(TEX, "\\begin{flalign}a&b\\end{flalign}", &json!([]));
}

#[test]
fn d14_close_clears_without_a_version() {
    let mut client = client();
    open(&mut client, MD, "$\\fr$");
    client.close(MD);
    assert_eq!(client.publication(), json!({"uri": MD, "diagnostics": []}));
}

#[test]
fn d15_the_last_publish_of_a_burst_carries_the_last_version() {
    let mut client = delayed(200);
    open(&mut client, MD, "$a$");
    client.change(MD, 4, "$a^$");
    client.change(MD, 5, "$a^2^$");
    let sent = Instant::now();
    client.change(MD, 6, "$\\fr$");
    let found = error(
        "unknownCommand",
        range((0, 1), (0, 4)),
        "Unknown command `\\fr`",
    );
    let expected = published(MD, 6, &json!([found]));
    loop {
        let publication = client.publication();
        if publication["version"] == 6 {
            assert_eq!(publication, expected);
            break;
        }
    }
    // It waited for the delay after the last change, and nothing follows it.
    assert!(sent.elapsed() >= Duration::from_millis(200));
    thread::sleep(Duration::from_millis(300));
    assert!(client.drain().is_empty());
}

#[test]
fn d16_an_unclosed_brace_between_dollars_in_latex() {
    let text = "$\\frac{a}{b$ and $\\alpha$";
    row(TEX, text, &json!([unclosed_brace(TEX)]));
}

#[test]
fn d17_a_closer_inside_an_open_brace() {
    let found = error(
        "unmatchedCloser",
        range((0, 26), (0, 30)),
        "`\\end` does not match anything that is open here",
    );
    let text = "\\begin{equation}\\frac{a}{b\\end{equation}";
    row(TEX, text, &json!([found]));
}

#[test]
fn d18_an_inserted_display_opener() {
    row(MD, "$$ new\n\nText #1 & so.\n\n$$\nb\n$$", &json!([]));
}

#[test]
fn an_unclosed_environment_is_named() {
    for (text, start, end, name) in [
        (
            "$$\\begin{aligned} x $$",
            (0, 2),
            (0, 17),
            "\\begin{aligned}",
        ),
        (
            "> $$\\begin {matrix}\n> x\n> $$",
            (0, 4),
            (0, 19),
            "\\begin {matrix}",
        ),
    ] {
        let mut client = client();
        let found = open(&mut client, MD, text)["diagnostics"][0].clone();
        assert_eq!(found["code"], "unclosed", "{text:?}");
        assert_eq!(found["range"], range(start, end), "{text:?}");
        assert_eq!(
            found["message"],
            format!("`{name}` is not closed before the formula ends"),
            "{text:?}"
        );
    }
}

#[test]
fn a_missing_argument_of_right_or_end_is_its_own() {
    for (text, message) in [
        ("$\\left(x\\right$", "`\\right` is missing an argument"),
        (
            "$$\\begin{aligned}a\\end$$",
            "`\\end` is missing an argument",
        ),
        (
            "$\\left(\\frac\\right)$",
            "An argument is missing before `\\right`",
        ),
    ] {
        let mut client = client();
        let found = open(&mut client, MD, text);
        assert_eq!(found["diagnostics"][0]["message"], message, "{text:?}");
    }
}

#[test]
fn no_related_information_for_a_client_without_it() {
    let capabilities = json!({"general": {"positionEncodings": ["utf-16"]}});
    let mut client = Client::new(capabilities, Value::Null);
    let found = error(
        "unclosed",
        range((0, 9), (0, 10)),
        "`{` is not closed before the formula ends",
    );
    assert_eq!(
        open(&mut client, MD, "$\\frac{a}{b$"),
        published(MD, 3, &json!([found]))
    );
}

#[test]
fn positions_are_in_the_negotiated_encoding() {
    for (encoding, start) in [("utf-8", 6), ("utf-16", 4), ("utf-32", 3)] {
        let mut client = Client::new(snippet_client(encoding), Value::Null);
        let found = error(
            "unknownCommand",
            range((0, start), (0, start + 3)),
            "Unknown command `\\fo`",
        );
        assert_eq!(
            open(&mut client, MD, "\u{1d465} $\\fo$"),
            published(MD, 3, &json!([found])),
            "{encoding}"
        );
    }
}

#[test]
fn a_change_is_not_published_before_its_delay() {
    let mut client = delayed(5000);
    // An open is published at once.
    open(&mut client, MD, "$a$");
    client.change(MD, 4, "$a^$");
    assert!(client.drain().is_empty());
}

#[test]
fn a_close_cancels_the_pending_publish() {
    let mut client = delayed(200);
    open(&mut client, MD, "$a$");
    client.change(MD, 4, "$a^$");
    client.close(MD);
    assert_eq!(client.publication(), json!({"uri": MD, "diagnostics": []}));
    thread::sleep(Duration::from_millis(300));
    assert!(client.drain().is_empty());
}

#[test]
fn with_no_delay_every_change_is_published() {
    let mut client = client();
    open(&mut client, MD, "$a$");
    client.change(MD, 4, "$b$");
    client.change(MD, 5, "$c$");
    assert_eq!(client.publication(), published(MD, 4, &json!([])));
    assert_eq!(client.publication(), published(MD, 5, &json!([])));
}

#[test]
fn a_settings_push_checks_every_document_again() {
    let mut client = client();
    let found = error(
        "unknownCommand",
        range((0, 1), (0, 4)),
        "Unknown command `\\RR`",
    );
    assert_eq!(
        open(&mut client, MD, "$\\RR$"),
        published(MD, 3, &json!([found]))
    );
    client.configure(json!({"macros": {"\\RR": "R"}}));
    assert_eq!(client.publication(), published(MD, 3, &json!([])));
    client.configure(json!({}));
    assert_eq!(client.publication(), published(MD, 3, &json!([found])));
}

#[test]
fn disabled_diagnostics_publish_an_empty_list_once() {
    let mut client = Client::start();
    let options = json!({"diagnostics": {"enable": false}});
    client.result(
        "initialize",
        initialize_params(snippet_client("utf-16"), options),
    );
    assert_eq!(
        open(&mut client, MD, "$\\fr$"),
        published(MD, 3, &json!([]))
    );
    client.change(MD, 4, "$\\fo$");
    assert!(client.drain().iter().all(|note| note.method != PUBLISH));
}

#[test]
fn an_off_document_publishes_an_empty_list_once() {
    let mut client = client();
    client.open("file:///a.sty", "tex", 1, "$\\fr$");
    assert_eq!(
        client.publication(),
        published("file:///a.sty", 1, &json!([]))
    );
    client.change("file:///a.sty", 2, "$\\fo$");
    assert!(client.drain().is_empty());
}
