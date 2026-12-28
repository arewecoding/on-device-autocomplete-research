//! Runs the built binary.

use std::io::Write as _;
use std::process::{Command, Stdio};

use serde_json::{Value, json};

struct Run {
    code: i32,
    stdout: String,
    stderr: String,
}

fn run_with(args: &[&str], stdin: &str) -> Run {
    let mut child = Command::new(env!("CARGO_BIN_EXE_katex-complete"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // A run that fails on its arguments never reads, and may be gone.
    let _ = child.stdin.take().unwrap().write_all(stdin.as_bytes());
    let output = child.wait_with_output().unwrap();
    Run {
        code: output.status.code().unwrap(),
        stdout: String::from_utf8(output.stdout).unwrap(),
        stderr: String::from_utf8(output.stderr).unwrap(),
    }
}

/// The JSON of a run that ends with `code` and says nothing on stderr.
fn output(args: &[&str], stdin: &str, code: i32) -> Value {
    let run = run_with(args, stdin);
    assert_eq!((run.code, run.stderr.as_str()), (code, ""), "{args:?}");
    let value: Value = serde_json::from_str(&run.stdout).unwrap();
    assert_eq!(value["schemaVersion"], 1);
    value
}

fn ok(args: &[&str]) -> Value {
    output(args, "", 0)
}

fn fails(args: &[&str], stdin: &str, message: &str) {
    let run = run_with(args, stdin);
    assert_eq!((run.code, run.stdout.as_str()), (2, ""), "{args:?}");
    assert!(run.stderr.contains(message), "{args:?}: {}", run.stderr);
}

fn span(start: u32, end: u32) -> Value {
    json!({ "start": start, "end": end })
}

fn labels(response: &Value) -> Vec<&str> {
    let candidates = response["candidates"].as_array().unwrap();
    candidates
        .iter()
        .map(|c| c["label"].as_str().unwrap())
        .collect()
}

fn keys(value: &Value) -> Vec<&str> {
    let mut keys: Vec<&str> = value
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    keys
}

#[test]
fn complete_prints_the_response() {
    let response = ok(&["complete", "\\sq"]);
    assert_eq!(
        keys(&response),
        [
            "candidates",
            "close",
            "isIncomplete",
            "preselect",
            "replace",
            "schemaVersion"
        ]
    );
    assert_eq!(response["replace"], span(0, 3));
    assert_eq!(response["preselect"], true);
    assert_eq!(response["close"], Value::Null);
    let first = &response["candidates"][0];
    assert_eq!(
        keys(first),
        [
            "data",
            "detail",
            "edit",
            "filterText",
            "kind",
            "label",
            "score",
            "source",
            "tabStops"
        ]
    );
    assert_eq!(first["label"], "\\sqrt");
    assert_eq!(first["kind"], "snippet");
    assert_eq!(first["source"], "catalog");
    assert_eq!(
        first["edit"],
        json!({ "range": span(0, 3), "newText": "\\sqrt{}" })
    );
    assert_eq!(
        first["tabStops"],
        json!([{ "index": 1, "range": span(6, 6) }])
    );
}

#[test]
fn scores_keep_their_short_form_and_schema_version_comes_first() {
    let run = run_with(&["complete", "\\al"], "");
    assert!(run.stdout.starts_with("{\n  \"schemaVersion\": 1,\n"));
    for line in run.stdout.lines().filter(|l| l.contains("\"score\"")) {
        assert!(
            line.trim().len() < "\"score\": 0.123456789,".len(),
            "{line}"
        );
    }
}

#[test]
fn cursor_selection_and_the_mark() {
    let marked = ok(&["complete", "\\al\u{2038} + 1"]);
    assert_eq!(marked["replace"], span(0, 3));
    assert_eq!(marked, ok(&["complete", "--cursor", "3", "\\al + 1"]));
    assert_eq!(marked, ok(&["complete", "--selection", "3:3", "\\al + 1"]));
    assert_eq!(ok(&["complete", "x+\\al"])["replace"], span(2, 5));
    // With --cursor the mark is text.
    let kept = ok(&["complete", "--cursor", "3", "\\al\u{2038}"]);
    assert_eq!(kept["replace"], span(0, 3));

    let wrapped = ok(&["complete", "--selection", "0:3", "--invoked", "x+y"]);
    assert_eq!(wrapped["replace"], span(0, 3));
    assert_eq!(wrapped["candidates"][0]["edit"]["newText"], "(x+y)");
}

#[test]
fn utf16_counts_astral_characters_twice() {
    // U+1D465 is four bytes and two UTF-16 units.
    let source = "\\text{\u{1d465}}\\al";
    let utf8 = ok(&["complete", source]);
    assert_eq!(utf8["replace"], span(11, 14));
    let utf16 = ok(&["complete", "--encoding", "utf16", source]);
    assert_eq!(utf16["replace"], span(9, 12));
    assert_eq!(utf16["candidates"][0]["edit"]["range"], span(9, 12));
    assert_eq!(utf8, ok(&["complete", "--encoding", "utf8", source]));
    let at = ["complete", "--encoding", "utf16", "--cursor", "12", source];
    assert_eq!(ok(&at), utf16);
    let marked = format!("{source}\u{2038}+1");
    let marked = ok(&["complete", "--encoding", "utf16", &marked]);
    assert_eq!(marked["replace"], span(9, 12));
    let past = ["complete", "--encoding", "utf16", "--cursor", "13", source];
    fails(&past, "", "past the end");
}

#[test]
fn display_strict_max_and_invoked() {
    let inline = ok(&["complete", "\\begin{ali"]);
    let display = ok(&["complete", "--display", "\\begin{ali"]);
    assert!(!labels(&inline).contains(&"align"));
    assert!(labels(&display).contains(&"align"));

    let check = ["check", "\\char\"41 \u{e9}"];
    assert_eq!(output(&check, "", 0)["valid"], true);
    let strict = ["check", "--strict", "error", check[1]];
    assert_eq!(output(&strict, "", 1)["valid"], false);
    let default = ["check", "--strict", "default", check[1]];
    assert_eq!(output(&default, "", 0)["valid"], true);

    assert_eq!(labels(&ok(&["complete", "\\s"])).len(), 5);
    let two = ok(&["complete", "--max", "2", "\\s"]);
    assert_eq!(labels(&two).len(), 2);
    assert_eq!(two["isIncomplete"], true);
    assert_eq!(labels(&ok(&["complete", "--max", "0", "\\s"])), [""; 0]);

    let typed = ok(&["complete", "x"]);
    assert_eq!(labels(&typed), [""; 0]);
    let asked = ok(&["complete", "--invoked", "--selection", "0:1", "x"]);
    assert_ne!(labels(&asked), [""; 0]);
}

#[test]
fn macros_are_repeatable_and_take_parameters() {
    let args = [
        "complete",
        "--macro",
        "\\RR=\\mathbb{R}",
        "--macro",
        "\\RRpair=(#1,#2)",
        "\\RR",
    ];
    let response = ok(&args);
    assert!(labels(&response).contains(&"\\RR"), "{response}");
    assert!(labels(&response).contains(&"\\RRpair"), "{response}");
    assert_eq!(response["candidates"][0]["source"], "hostMacro");

    let pair = ["check", "--macro", "\\pair=(#1,#2)", "\\pair{a}{b}"];
    assert_eq!(output(&pair, "", 0)["valid"], true);
    // `=` after the backslash is the name.
    let equals = ["check", "--macro", "\\==x", "\\="];
    assert_eq!(output(&equals, "", 0)["valid"], true);
    let analyze = ["analyze", "--macro", "\\RR=\\mathbb{R}", "\\RR "];
    assert_eq!(ok(&analyze)["diagnostics"], json!([]));
}

#[test]
fn analyze_prints_the_state() {
    let analysis = ok(&["analyze", "\\left( \\text{a \\fra"]);
    assert_eq!(
        keys(&analysis),
        [
            "closers",
            "diagnostics",
            "mode",
            "open",
            "partial",
            "schemaVersion"
        ]
    );
    assert_eq!(analysis["mode"], "text");
    assert_eq!(analysis["partial"], span(15, 19));
    assert_eq!(
        analysis["open"],
        json!([
            { "command": "\\text", "argument": 0, "row": null, "column": null },
            { "command": "\\left", "argument": null, "row": null, "column": null },
        ])
    );
    assert_eq!(
        keys(&analysis["closers"]),
        ["complete", "replacePartial", "steps", "suffix"]
    );

    let cursor = ok(&["analyze", "--cursor", "1", "{}}"]);
    assert_eq!(cursor["mode"], "math");
    assert_eq!(cursor["partial"], Value::Null);
    assert_eq!(cursor["closers"]["suffix"], "}");
    assert_eq!(cursor, ok(&["analyze", "{\u{2038}}}"]));

    // `align` opens in display math only.
    let display = ok(&["analyze", "--display", "\\begin{align}x"]);
    assert_eq!(display["diagnostics"], json!([]));
    assert_eq!(display["open"][0]["command"], "align");
    assert_ne!(ok(&["analyze", "\\begin{align}x"]), display);

    let wrong = ok(&["analyze", "--encoding", "utf16", "\u{1d465}}"]);
    assert_eq!(wrong["diagnostics"][0]["span"], span(2, 3));
    assert_eq!(wrong["diagnostics"][0]["kind"], "unmatchedCloser");
}

#[test]
fn check_exits_1_on_errors() {
    let valid = output(&["check", "\\frac{a}{b}"], "", 0);
    assert_eq!(
        valid,
        json!({ "schemaVersion": 1, "valid": true, "diagnostics": [] })
    );
    let invalid = output(&["check", "--encoding", "utf16", "\u{1d465}{"], "", 1);
    assert_eq!(invalid["valid"], false);
    assert_eq!(
        invalid["diagnostics"][0],
        json!({ "span": span(3, 3), "kind": "unclosed", "opener": span(2, 3) })
    );
    // The mark is not removed: `check` judges what it is given.
    let marked = ["check", "--strict", "error", "a\u{2038}"];
    assert_eq!(output(&marked, "", 1)["valid"], false);
    assert_eq!(
        output(
            &["check", "--display", "\\begin{align}a\\end{align}"],
            "",
            0
        )["valid"],
        true
    );
    output(&["check", "\\begin{align}a\\end{align}"], "", 1);
}

#[test]
fn source_from_stdin() {
    for text in ["\\al", "\\al\n", "\\al\r\n", "\u{feff}\\al"] {
        let response = output(&["complete", "--stdin"], text, 0);
        assert_eq!(response["replace"], span(0, 3), "{text:?}");
    }
    let marked = output(&["analyze", "--stdin"], "{\u{2038}}\n", 0);
    assert_eq!(marked["closers"]["suffix"], "}");
    assert_eq!(output(&["check", "--stdin"], "{\n", 1)["valid"], false);
    // Only one line break goes.
    let two = output(&["complete", "--stdin"], "\\al\n\n", 0);
    assert_eq!(two["replace"], span(4, 4));
    // `check` keeps it: it ends a comment, and makes `\` a control symbol.
    let strict = ["check", "--strict", "error", "--stdin"];
    for text in ["a%b\n", "a%b\r\n", "x\\\n"] {
        assert_eq!(output(&strict, text, 0)["valid"], true, "{text:?}");
    }
    assert_eq!(output(&strict, "a%b", 1)["valid"], false);
    // After `--`, what looks like an option is the source.
    assert_eq!(output(&["check", "--", "--x"], "", 0)["valid"], true);
}

#[test]
fn refuse_definitions() {
    let source = "\\def\\a{x}\\a";
    assert_eq!(output(&["check", source], "", 0)["valid"], true);
    let refused = output(&["check", "--refuse-definitions", source], "", 1);
    assert_eq!(refused["diagnostics"][0]["kind"], "definitionRefused");
    assert_eq!(refused["diagnostics"][0]["span"], span(0, 4));
    let analysis = ok(&["analyze", "--refuse-definitions", "\\def\\a"]);
    assert_eq!(analysis["diagnostics"][0]["kind"], "definitionRefused");
    let hosted = [
        "check",
        "--refuse-definitions",
        "--macro",
        "\\d=\\def\\x{1}",
        "\\d",
    ];
    assert_eq!(
        output(&hosted, "", 1)["diagnostics"][0]["kind"],
        "definitionRefused"
    );
    // It goes with a request on stdin.
    let request = r#"{ "source": "\\def\\qqzz{x} \\qq", "selection": { "start": 16, "end": 16 } }"#;
    let args = ["complete", "--request-json"];
    assert!(labels(&output(&args, request, 0)).contains(&"\\qqzz"));
    let refusing = ["complete", "--request-json", "--refuse-definitions"];
    assert!(!labels(&output(&refusing, request, 0)).contains(&"\\qqzz"));
}

#[test]
fn request_json() {
    let args = ["complete", "--request-json"];
    let short = r#"{ "source": "\\al", "selection": { "start": 3, "end": 3 } }"#;
    assert_eq!(output(&args, short, 0), ok(&["complete", "\\al"]));

    let full = json!({
        "source": "\u{1d465}\\RR",
        "selection": span(5, 5),
        "encoding": "utf16",
        "mode": "display",
        "trigger": "invoked",
        "maxCandidates": 2,
        "macros": [{ "name": "\\RR", "expansion": "\\mathbb{R}" }],
    });
    let response = output(&args, &full.to_string(), 0);
    assert_eq!(response["replace"], span(2, 5));
    assert_eq!(labels(&response).len(), 2);
    assert_eq!(labels(&response)[0], "\\RR");

    // `--macro` and `--strict` configure the engine: under `error` a macro
    // that writes an accented letter in math is not offered.
    let host = ["complete", "--request-json", "--macro", "\\alq=\u{e9}"];
    assert!(labels(&output(&host, short, 0)).contains(&"\\alq"));
    let strict = [&host[..], &["--strict", "error"]].concat();
    assert!(!labels(&output(&strict, short, 0)).contains(&"\\alq"));

    fails(&args, "{", "invalid request");
    fails(&args, "", "invalid request");
    fails(&args, r#"{ "source": "x" }"#, "invalid request");
    let bad = r#"{ "source": "x", "selection": { "start": 1, "end": 1 },
        "macros": [{ "name": "\\a", "expansion": "{" }] }"#;
    fails(&args, bad, "replacement text");
}

#[test]
fn a_closed_stdout_is_not_an_error() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_katex-complete"))
        .args(["check", "--stdin"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // It writes only after stdin ends, so the reader is gone by then.
    drop(child.stdout.take());
    child.stdin.take().unwrap().write_all(b"x").unwrap();
    let output = child.wait_with_output().unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!((output.status.code(), stderr.as_ref()), (Some(0), ""));
}

#[test]
fn help() {
    for args in [&["--help"][..], &["-h"], &["complete", "--help"]] {
        let run = run_with(args, "");
        assert_eq!((run.code, run.stderr.as_str()), (0, ""));
        assert!(run.stdout.contains("--request-json"), "{}", run.stdout);
    }
}

#[test]
fn usage_errors_exit_2() {
    let cases: &[(&[&str], &str)] = &[
        (&[], "no command"),
        (&["finish", "x"], "unknown command"),
        (&["complete"], "no SOURCE"),
        (&["complete", "a", "b"], "more than one SOURCE"),
        (&["complete", "--stdin", "a"], "both"),
        (&["complete", "--fast", "a"], "unknown option `--fast`"),
        (&["complete", "a", "--cursor"], "needs a value"),
        (&["complete", "--cursor", "x", "a"], "takes a number"),
        (&["complete", "--cursor", "-1", "a"], "takes a number"),
        (&["complete", "--cursor", "2", "a"], "past the end"),
        (&["analyze", "--cursor", "2", "a"], "past the end"),
        (&["complete", "--selection", "0:2", "a"], "past the end"),
        (&["complete", "--selection", "1:0", "a"], "before it starts"),
        (&["complete", "--selection", "1", "a"], "takes A:B"),
        (
            &["complete", "--cursor", "0", "--selection", "0:0", "a"],
            "exclude",
        ),
        (
            &["complete", "--cursor", "0", "--cursor", "1", "a"],
            "twice",
        ),
        (&["complete", "--max", "many", "a"], "takes a number"),
        (
            &["complete", "--encoding", "utf32", "a"],
            "unknown encoding",
        ),
        (&["complete", "--strict", "warn", "a"], "unknown strictness"),
        (&["complete", "\u{2038}a\u{2038}"], "more than one"),
        (&["analyze", "--selection", "0:0", "a"], "does not go"),
        (&["analyze", "--max", "1", "a"], "does not go"),
        (&["check", "--cursor", "0", "a"], "does not go"),
        (&["check", "--invoked", "a"], "does not go"),
        (&["check", "--request-json"], "complete only"),
        (&["complete", "--request-json", "a"], "takes no SOURCE"),
        (
            &["complete", "--request-json", "--display"],
            "does not go with --request-json",
        ),
        (&["complete", "--macro", "\\RR", "a"], "NAME=EXPANSION"),
        (&["complete", "--macro", "=x", "a"], "NAME=EXPANSION"),
        (&["complete", "--macro", "RR=x", "a"], "macro `RR`"),
        (&["check", "--macro", "\\a={", "a"], "macro `\\a`"),
        (&["analyze", "--macro", "\\a=#2", "a"], "macro `\\a`"),
        (
            &["check", "--macro", "\\a=x", "--macro", "\\a=y", "a"],
            "macro `\\a`",
        ),
    ];
    for &(args, message) in cases {
        fails(args, "", message);
    }
}
