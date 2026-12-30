//! The permission `katex-complete:default` under Tauri's own ACL.
//!
//! The app here has the plugin's manifest, made from the permission files that
//! the build script hands to an app, and one capability, resolved by the
//! function that `tauri::generate_context!` uses. So the permission files and
//! the plugin's name are checked, not just the handlers. What this leaves out:
//! `tauri-build` itself, a real `WebView` and the guest JS running in it.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;

use serde_json::{Value, json};
use tauri::http::HeaderMap;
use tauri::ipc::{CallbackFn, InvokeBody};
use tauri::test::{INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder, noop_assets};
use tauri::webview::InvokeRequest;
use tauri::{WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use tauri_utils::acl::capability::Capability;
use tauri_utils::acl::manifest::{Manifest, PermissionFile};
use tauri_utils::acl::resolved::Resolved;
use tauri_utils::platform::Target;

/// The name in the ACL. `tauri-build` takes it from the `links` key, not from
/// the package name (`read_permissions` in `tauri-utils`): lower case, `-` for
/// `_`, and without the `tauri-plugin-` prefix.
fn acl_name() -> String {
    let manifest: toml::Table =
        toml::from_str(include_str!("../Cargo.toml")).unwrap_or_else(|e| panic!("Cargo.toml: {e}"));
    let links = manifest["package"]["links"]
        .as_str()
        .unwrap_or_else(|| panic!("Cargo.toml has no package.links"));
    let name = links.to_lowercase().replace('_', "-");
    match name.strip_prefix("tauri-plugin-") {
        Some(short) => short.to_owned(),
        None => name,
    }
}

/// The manifests of an app whose only plugin is this one.
fn manifests() -> BTreeMap<String, Manifest> {
    let list =
        PathBuf::from(env!("OUT_DIR")).join(concat!(env!("CARGO_PKG_NAME"), "-permission-files"));
    let text = fs::read_to_string(&list).unwrap_or_else(|e| panic!("{}: {e}", list.display()));
    let paths: Vec<PathBuf> = serde_json::from_str(&text).unwrap_or_else(|e| panic!("{e}"));
    let files = paths
        .iter()
        .map(|path| {
            let text = fs::read_to_string(path).unwrap_or_else(|e| panic!("{e}"));
            toml::from_str::<PermissionFile>(&text)
                .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
        })
        .collect();
    BTreeMap::from([(acl_name(), Manifest::new(files, None))])
}

/// What an app's build makes of a capability of the window "main".
fn resolve(permissions: &[&str]) -> Result<Resolved, tauri_utils::acl::Error> {
    let capability: Capability = serde_json::from_value(json!({
        "identifier": "main",
        "windows": ["main"],
        "permissions": permissions,
    }))
    .unwrap_or_else(|e| panic!("{e}"));
    let capabilities = BTreeMap::from([("main".to_owned(), capability)]);
    Resolved::resolve(&manifests(), capabilities, Target::current())
}

/// Calls each command once from a window of an app with that capability.
fn call_all(permissions: &[&str]) -> [(&'static str, Result<Value, Value>); 3] {
    let resolved = resolve(permissions).unwrap_or_else(|e| panic!("{e}"));
    let mut context = tauri::test::mock_context(noop_assets());
    *context.runtime_authority_mut() = tauri::runtime_authority!(manifests(), resolved);
    let app = mock_builder()
        .plugin(tauri_plugin_katex_complete::init())
        .build(context)
        .unwrap_or_else(|e| panic!("{e}"));
    let window = WebviewWindowBuilder::new(&app, "main", WebviewUrl::default())
        .build()
        .unwrap_or_else(|e| panic!("{e}"));
    [
        (
            "complete",
            json!({"source": "\\al", "selection": {"start": 3, "end": 3}}),
        ),
        ("analyze", json!({"source": "\\al", "cursor": 3})),
        ("check", json!({"source": "x"})),
    ]
    .map(|(command, request)| (command, invoke(&window, command, &request)))
}

fn invoke(
    window: &WebviewWindow<MockRuntime>,
    command: &str,
    request: &Value,
) -> Result<Value, Value> {
    let url = if cfg!(any(windows, target_os = "android")) {
        "http://tauri.localhost"
    } else {
        "tauri://localhost"
    };
    let request = InvokeRequest {
        cmd: format!("plugin:{}|{command}", acl_name()),
        callback: CallbackFn(0),
        error: CallbackFn(1),
        url: url.parse().unwrap_or_else(|e| panic!("{e}")),
        body: InvokeBody::Json(json!({ "request": request })),
        headers: HeaderMap::new(),
        invoke_key: INVOKE_KEY.to_string(),
    };
    get_ipc_response(window, request)
        .map(|body| body.deserialize().unwrap_or_else(|e| panic!("{e}")))
}

/// The three commands as they are called over IPC.
fn commands() -> BTreeSet<String> {
    ["complete", "analyze", "check"]
        .map(|command| format!("plugin:katex-complete|{command}"))
        .into()
}

#[test]
fn the_default_permission_grants_the_three_commands_and_no_more() {
    let resolved = resolve(&["katex-complete:default"]).unwrap_or_else(|e| panic!("{e}"));
    let allowed: BTreeSet<String> = resolved.allowed_commands.into_keys().collect();
    assert_eq!(allowed, commands());
    assert!(resolved.denied_commands.is_empty());
}

#[test]
fn a_capability_with_the_default_permission_calls_every_command() {
    for (command, result) in call_all(&["katex-complete:default"]) {
        assert!(result.is_ok(), "{command}: {result:?}");
    }
}

#[test]
fn a_capability_without_the_permission_is_refused() {
    for (command, result) in call_all(&[]) {
        let refused = result.map(|_| ()).unwrap_err();
        assert!(
            refused.as_str().is_some_and(|e| e.contains("not allowed")),
            "{command}: {refused}"
        );
    }
}

/// `links` names the permission, `Builder::new` in `src/lib.rs` the commands.
#[test]
fn the_links_key_gives_the_name_the_plugin_registers() {
    assert_eq!(acl_name(), "katex-complete");
}

#[test]
fn the_guest_js_calls_the_three_commands() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("guest-js/index.ts");
    let source = fs::read_to_string(path).unwrap_or_else(|e| panic!("{e}"));
    let called: BTreeSet<String> = source
        .split('"')
        .filter(|quoted| quoted.starts_with("plugin:"))
        .map(str::to_owned)
        .collect();
    assert_eq!(called, commands());
}
