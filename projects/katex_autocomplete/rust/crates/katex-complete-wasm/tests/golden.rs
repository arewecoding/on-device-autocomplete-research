//! The golden files of the npm package, which keep its hand-written types in
//! step with what the engine reads and writes.
//!
//! `packages/katex-complete-wasm/golden/` holds the requests and the responses
//! as JSON, and `golden.ts`, the same as literals for `tsc`. After a
//! deliberate change, `UPDATE_GOLDEN=1 cargo test -p katex-complete-wasm
//! --test golden` rewrites them; read the diff. The design is in
//! `docs/rust-wasm-design.md`, section 7.3.

use std::fmt::Write as _;
use std::fs;
use std::path::PathBuf;

use katex_complete::Engine;
use katex_complete_wasm::api::{self, ErrorBody};
use serde_json::{Value, json};

/// The plugin's requests (`tauri-plugin-katex/tests/ipc.rs`), so that the
/// answers can be compared with its golden files.
fn complete_request() -> Value {
    // U+1D465 is two UTF-16 units and four bytes.
    let source = "\\text{\u{1d465}}\\left(x \\ri";
    let cursor = source.encode_utf16().count();
    json!({
        "source": source,
        "selection": {"start": cursor, "end": cursor},
        "maxCandidates": 3,
        "macros": [{"name": "\\risk", "expansion": "R(#1)"}],
    })
}

fn analyze_request() -> Value {
    let source = "\\text{\u{1d465}}}\\begin{matrix}a&\\sqrt{\\al";
    json!({"source": source, "cursor": source.encode_utf16().count()})
}

fn check_request() -> Value {
    json!({"source": "\\text{\u{1d465}}\\nope{"})
}

fn error_request() -> Value {
    json!({"source": "x", "macros": [{"name": "RR", "expansion": "x"}]})
}

fn macros() -> Value {
    json!([{"name": "\\RR", "expansion": "\\mathbb{R}", "parameters": 0}])
}

/// Name, TypeScript type and value of the requests and options that set every
/// field. `Required<>` makes `tsc` refuse one that leaves a field out, and the
/// engine refuses a field that it does not know.
fn full() -> [(&'static str, &'static str, Value); 4] {
    [
        (
            "full-complete-request",
            "Required<CompleteRequest>",
            json!({
                "source": "\\RR x",
                "selection": {"start": 0, "end": 3},
                "encoding": "utf8",
                "mode": "display",
                "trigger": "invoked",
                "maxCandidates": 7,
                "macros": macros(),
            }),
        ),
        (
            "full-analyze-request",
            "Required<AnalyzeRequest>",
            json!({
                "source": "\\RR",
                "cursor": 3,
                "encoding": "utf8",
                "mode": "display",
                "macros": macros(),
            }),
        ),
        (
            "full-check-request",
            "Required<CheckRequest>",
            json!({
                "source": "\\RR",
                "encoding": "utf8",
                "mode": "display",
                "macros": macros(),
            }),
        ),
        (
            "full-engine-options",
            "Required<EngineOptions>",
            json!({
                "strictness": "error",
                "definitions": "refuse",
                "macros": macros(),
            }),
        ),
    ]
}

fn engine() -> Engine {
    api::engine("{}").unwrap_or_else(|e| panic!("{e:?}"))
}

fn parsed(text: &str) -> Value {
    serde_json::from_str(text).unwrap_or_else(|e| panic!("{e}"))
}

/// Name, TypeScript type and response of each response file.
fn responses() -> [(&'static str, &'static str, Value); 4] {
    let engine = engine();
    let ok =
        |response: Result<String, ErrorBody>| parsed(&response.unwrap_or_else(|e| panic!("{e:?}")));
    let Err(error) = api::check(&engine, &error_request().to_string()) else {
        panic!("the bad macro is accepted");
    };
    let error = serde_json::to_value(error).unwrap_or_else(|e| panic!("{e}"));
    [
        (
            "complete",
            "CompletionResponse",
            ok(api::complete(&engine, &complete_request().to_string())),
        ),
        (
            "analyze",
            "AnalysisReport",
            ok(api::analyze(&engine, &analyze_request().to_string())),
        ),
        (
            "check",
            "CheckResult",
            ok(api::check(&engine, &check_request().to_string())),
        ),
        ("error", "{ code: KatexErrorCode; message: string }", error),
    ]
}

fn crate_file(path: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(path)
}

fn golden(file: &str) -> PathBuf {
    crate_file("../../../packages/katex-complete-wasm/golden").join(file)
}

/// The text of a file, with the line ends of a Windows checkout undone.
fn read(path: &PathBuf) -> String {
    let text = fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    text.replace("\r\n", "\n")
}

fn write(file: &str, text: &str) {
    fs::write(golden(file), text).unwrap_or_else(|e| panic!("{file}: {e}"));
}

/// `golden.ts`: each golden JSON text as a literal, which `tsc` checks against
/// the type more closely than it would an imported JSON file.
fn typescript(files: &[(&str, &str)]) -> String {
    let mut text = String::from(
        "// Generated from the JSON files beside it by the wasm crate's tests/golden.rs.\n\
         // Do not edit.\n\
         import type {\n",
    );
    for name in [
        "AnalysisReport",
        "AnalyzeRequest",
        "CheckRequest",
        "CheckResult",
        "CompleteRequest",
        "CompletionResponse",
        "EngineOptions",
        "KatexErrorCode",
    ] {
        let _ = writeln!(text, "  {name},");
    }
    text.push_str("} from \"../src/types.js\";\n");
    for &(file, type_name) in files {
        let name = camel_case(file);
        let json = read(&golden(&format!("{file}.json")));
        let _ = write!(
            text,
            "\n// prettier-ignore\nexport const {name} = {} satisfies {type_name};\n",
            json.trim_end()
        );
    }
    text
}

fn camel_case(name: &str) -> String {
    let mut upper = false;
    let mut out = String::new();
    for c in name.chars() {
        if c == '-' {
            upper = true;
        } else if upper {
            out.push(c.to_ascii_uppercase());
            upper = false;
        } else {
            out.push(c);
        }
    }
    out
}

#[test]
fn every_golden_file_is_current() {
    let update = std::env::var_os("UPDATE_GOLDEN").is_some();
    if update {
        fs::create_dir_all(golden("")).unwrap_or_else(|e| panic!("{e}"));
    }
    let values: Vec<_> = responses().into_iter().chain(full()).collect();
    for (name, _, value) in &values {
        let file = format!("{name}.json");
        if update {
            let text = serde_json::to_string_pretty(value).unwrap_or_else(|e| panic!("{e}"));
            write(&file, &(text + "\n"));
        }
        assert_eq!(value, &parsed(&read(&golden(&file))), "{file}");
    }
    let files: Vec<_> = values.iter().map(|&(name, ty, _)| (name, ty)).collect();
    let text = typescript(&files);
    if update {
        write("golden.ts", &text);
    }
    assert_eq!(read(&golden("golden.ts")), text, "golden.ts is stale");
}

#[test]
fn the_engine_accepts_every_full_request() {
    let [complete, analyze, check, options] = full().map(|(_, _, value)| value.to_string());
    let engine = api::engine(&options).unwrap_or_else(|e| panic!("{e:?}"));
    for answer in [
        api::complete(&engine, &complete),
        api::analyze(&engine, &analyze),
        api::check(&engine, &check),
    ] {
        assert!(answer.is_ok(), "{answer:?}");
    }
}

/// A full request that lacks a field the engine reads would leave the
/// TypeScript types unchecked for it. serde names the fields it knows when it
/// refuses one.
#[test]
fn every_full_request_sets_every_field_the_engine_reads() {
    let engine = engine();
    let probe = r#"{"__probe":0}"#;
    let refusals = [
        api::complete(&engine, probe).err(),
        api::analyze(&engine, probe).err(),
        api::check(&engine, probe).err(),
        api::engine(probe).err(),
    ];
    for ((name, _, value), refusal) in full().into_iter().zip(refusals) {
        let message = refusal.map(|error| error.message).unwrap_or_default();
        let (_, expected) = message
            .split_once("expected ")
            .unwrap_or_else(|| panic!("{name}: {message}"));
        // The names are the parts between backquotes.
        let mut read: Vec<_> = expected.split('`').skip(1).step_by(2).collect();
        let mut set: Vec<_> = value
            .as_object()
            .into_iter()
            .flat_map(|o| o.keys())
            .collect();
        read.sort_unstable();
        set.sort_unstable();
        assert_eq!(set, read, "{name}");
    }
}

#[test]
fn the_answers_equal_the_plugin_golden_files() {
    for (name, _, response) in responses() {
        let file = crate_file("../tauri-plugin-katex/tests/golden").join(format!("{name}.json"));
        assert_eq!(response, parsed(&read(&file)), "{name}");
    }
}
