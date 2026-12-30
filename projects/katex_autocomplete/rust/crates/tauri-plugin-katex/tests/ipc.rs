//! The commands over Tauri's IPC, in the mock runtime.
//!
//! The golden files hold one response of each kind. After a deliberate change,
//! `UPDATE_GOLDEN=1 cargo test` rewrites them and `golden.ts`; read the diff.

use std::fmt::Write as _;
use std::fs;
use std::path::PathBuf;

use serde_json::{Value, json};
use tauri::http::HeaderMap;
use tauri::ipc::{CallbackFn, InvokeBody};
use tauri::test::{INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder, noop_assets};
use tauri::utils::acl::ExecutionContext;
use tauri::webview::InvokeRequest;
use tauri::{App, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use tauri_plugin_katex_complete::katex_complete::Macro;

const COMMANDS: [&str; 3] = ["complete", "analyze", "check"];

/// An app with the plugin whose window may call `commands`.
///
/// `__allow_command` is hidden in Tauri: the mock runtime has no capability
/// files. Whether `katex-complete:default` grants the commands is checked by hand.
fn app(plugin: tauri::plugin::TauriPlugin<MockRuntime>, commands: &[&str]) -> App<MockRuntime> {
    let mut context = tauri::test::mock_context(noop_assets());
    for command in commands {
        context.runtime_authority_mut().__allow_command(
            format!("plugin:katex-complete|{command}"),
            ExecutionContext::default(),
        );
    }
    mock_builder()
        .plugin(plugin)
        .build(context)
        .unwrap_or_else(|e| panic!("{e}"))
}

fn window(app: &App<MockRuntime>) -> WebviewWindow<MockRuntime> {
    WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
        .build()
        .unwrap_or_else(|e| panic!("{e}"))
}

fn invoke(window: &WebviewWindow<MockRuntime>, command: &str, body: Value) -> Result<Value, Value> {
    let url = if cfg!(any(windows, target_os = "android")) {
        "http://tauri.localhost"
    } else {
        "tauri://localhost"
    };
    let request = InvokeRequest {
        cmd: format!("plugin:katex-complete|{command}"),
        callback: CallbackFn(0),
        error: CallbackFn(1),
        url: url.parse().unwrap_or_else(|e| panic!("{e}")),
        body: InvokeBody::Json(body),
        headers: HeaderMap::new(),
        invoke_key: INVOKE_KEY.to_string(),
    };
    get_ipc_response(window, request)
        .map(|body| body.deserialize().unwrap_or_else(|e| panic!("{e}")))
}

/// The response of a request to an app with every command allowed.
fn answer(command: &str, request: &Value) -> Result<Value, Value> {
    let app = app(tauri_plugin_katex_complete::init(), &COMMANDS);
    invoke(&window(&app), command, json!({ "request": request }))
}

/// U+1D465 is two UTF-16 units and four bytes.
fn complete_request() -> Value {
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

/// Name, TypeScript type and response of each golden file.
fn responses() -> [(&'static str, &'static str, Value); 4] {
    let ok = |command, request| answer(command, &request).unwrap_or_else(|e| panic!("{e}"));
    [
        (
            "complete",
            "CompletionResponse",
            ok("complete", complete_request()),
        ),
        (
            "analyze",
            "AnalysisReport",
            ok("analyze", analyze_request()),
        ),
        ("check", "CheckResult", ok("check", check_request())),
        (
            "error",
            "KatexError",
            answer("check", &error_request()).unwrap_err(),
        ),
    ]
}

fn golden(file: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden")
        .join(file)
}

/// The text of a golden file, with the line ends of a Windows checkout undone.
fn read(file: &str) -> String {
    let path = golden(file);
    let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    text.replace("\r\n", "\n")
}

/// `golden.ts`: each golden JSON text as a literal, which `tsc` checks against
/// the type more closely than it would an imported JSON file.
fn typescript(files: &[(&str, &str)]) -> String {
    let mut types: Vec<&str> = files.iter().map(|&(_, type_name)| type_name).collect();
    types.sort_unstable();
    let mut text = String::from(
        "// Generated from the JSON files beside it by tests/ipc.rs. Do not edit.\n\
         import type {\n",
    );
    for type_name in types {
        let _ = writeln!(text, "  {type_name},");
    }
    text.push_str("} from \"../../guest-js/index\";\n");
    for &(name, type_name) in files {
        let json = read(&format!("{name}.json"));
        let _ = write!(
            text,
            "\n// prettier-ignore\nexport const {name} = {} satisfies {type_name};\n",
            json.trim_end()
        );
    }
    text
}

#[test]
fn every_response_equals_its_golden_file() {
    let update = std::env::var_os("UPDATE_GOLDEN").is_some();
    let responses = responses();
    for (name, _, response) in &responses {
        let file = format!("{name}.json");
        if update {
            let text = serde_json::to_string_pretty(response).unwrap_or_else(|e| panic!("{e}"));
            fs::write(golden(&file), text + "\n").unwrap_or_else(|e| panic!("{e}"));
        }
        let expected: Value = serde_json::from_str(&read(&file)).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(response, &expected, "{file}");
    }
    let files = responses
        .each_ref()
        .map(|&(name, type_name, _)| (name, type_name));
    let text = typescript(&files);
    if update {
        fs::write(golden("golden.ts"), &text).unwrap_or_else(|e| panic!("{e}"));
    }
    assert_eq!(read("golden.ts"), text, "golden.ts is stale");
}

#[test]
fn positions_are_utf16() {
    let found = answer("complete", &complete_request()).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(found["replace"], json!({"start": 17, "end": 20}));
}

#[test]
fn an_unknown_field_is_refused() {
    for (command, mut request) in [
        ("complete", complete_request()),
        ("analyze", analyze_request()),
        ("check", check_request()),
    ] {
        request["maxCandidate"] = 1.into();
        let refused = answer(command, &request).unwrap_err();
        assert!(
            refused
                .as_str()
                .is_some_and(|e| e.contains("unknown field `maxCandidate`")),
            "{command}: {refused}"
        );
    }
}

#[test]
fn a_command_without_a_grant_is_refused() {
    let app = app(tauri_plugin_katex_complete::init(), &["complete"]);
    let window = window(&app);
    let call = |command, request| invoke(&window, command, json!({ "request": request }));
    assert!(call("complete", complete_request()).is_ok());
    for (command, request) in [("analyze", analyze_request()), ("check", check_request())] {
        let refused = call(command, request).unwrap_err();
        assert!(
            refused.as_str().is_some_and(|e| e.contains("not allowed")),
            "{command}: {refused}"
        );
    }
}

#[test]
fn a_bad_macro_has_a_code_and_a_message() {
    let expected = json!({
        "code": "invalidMacro",
        "message": "macro `RR` is not one control sequence, or is defined twice",
    });
    assert_eq!(answer("check", &error_request()).unwrap_err(), expected);
}

#[test]
fn the_builder_settings_reach_the_engine() {
    use tauri_plugin_katex_complete::katex_complete::{Definitions, Strictness};

    let plugin = tauri_plugin_katex_complete::Builder::new()
        .definitions(Definitions::Refuse)
        .strictness(Strictness::Error)
        .macros(vec![Macro::new("\\RR", "\\mathbb{R}")])
        .build();
    let app = app(plugin, &COMMANDS);
    let window = window(&app);
    let kinds = |source: &str| {
        let request = json!({"request": {"source": source}});
        let result = invoke(&window, "check", request).unwrap_or_else(|e| panic!("{e}"));
        result["diagnostics"][0]["kind"].clone()
    };
    assert_eq!(kinds("\\RR"), Value::Null);
    assert_eq!(kinds("\\def\\a{x}"), "definitionRefused");
    // KaTeX's default only warns about this one.
    assert_eq!(kinds("\u{e9}"), "invalidCharacter");
    let by_default = answer("check", &json!({"source": "\u{e9}"}));
    assert_eq!(by_default, Ok(json!({"diagnostics": []})));
}

#[test]
fn a_provider_of_the_builder_is_asked() {
    use tauri_plugin_katex_complete::katex_complete::{
        CandidateProvider, CandidateSource, CompletionContext, Proposal,
    };

    struct Fixed;
    impl CandidateProvider for Fixed {
        fn propose(&self, context: &CompletionContext<'_>, out: &mut Vec<Proposal>) {
            let text = "\\alpha + 1";
            out.push(Proposal::new(context.replace, text, CandidateSource::Other));
        }
    }

    let plugin = tauri_plugin_katex_complete::Builder::new()
        .provider(Box::new(Fixed))
        .build();
    let app = app(plugin, &COMMANDS);
    let request = json!({"request": {
        "source": "\\al",
        "selection": {"start": 3, "end": 3},
        "maxCandidates": 50,
    }});
    let found = invoke(&window(&app), "complete", request).unwrap_or_else(|e| panic!("{e}"));
    let proposed = found["candidates"].as_array().is_some_and(|candidates| {
        candidates
            .iter()
            .any(|c| c["edit"]["newText"] == "\\alpha + 1" && c["source"] == "other")
    });
    assert!(proposed, "{found}");
}

#[test]
fn a_bad_host_macro_fails_startup() {
    let plugin = tauri_plugin_katex_complete::Builder::new()
        .macros(vec![Macro::new("RR", "x")])
        .build::<MockRuntime>();
    let failed = mock_builder()
        .plugin(plugin)
        .build(tauri::test::mock_context(noop_assets()));
    let message = failed.err().map(|e| e.to_string()).unwrap_or_default();
    assert!(message.contains("macro `RR`"), "{message}");
}

#[test]
fn an_app_can_manage_an_engine_of_its_own() {
    use tauri::Manager as _;
    use tauri_plugin_katex_complete::katex_complete::{Engine, EngineConfig};

    let app = app(tauri_plugin_katex_complete::init(), &COMMANDS);
    let engine = Engine::new(EngineConfig::default()).unwrap_or_else(|e| panic!("{e}"));
    assert!(app.manage(engine), "the plugin took the type");
}
