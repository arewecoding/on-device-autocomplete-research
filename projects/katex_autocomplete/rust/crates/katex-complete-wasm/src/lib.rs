//! WebAssembly bindings of `katex-complete`.
//!
//! JSON strings cross the boundary in both directions, so the answers are those
//! of the native library. A failure is thrown as the JSON string
//! `{"code","message"}`, whose codes are `invalidRequest` and `invalidMacro`.
//! The work is in [`api`], which native code can call and test; this module is
//! only the `wasm-bindgen` shell. The npm package
//! `@arewecoding/katex-complete-wasm` wraps it with types. The design is in
//! `docs/rust-wasm-design.md`.

pub mod api;

use katex_complete::{Engine, KATEX_VERSION};
use wasm_bindgen::prelude::{JsValue, wasm_bindgen};

use api::ErrorBody;

/// What JavaScript catches: the error as a JSON string.
fn thrown(error: &ErrorBody) -> JsValue {
    // Two strings always serialize.
    JsValue::from_str(&serde_json::to_string(error).unwrap_or_default())
}

/// An engine. Free it once with `free()` and do not use it afterwards.
///
/// Pass strings only: these bindings do not check argument types, and a number
/// or an object makes WebAssembly trap instead of throwing `invalidRequest`.
#[wasm_bindgen]
pub struct WasmEngine(Engine);

// These comments become those of the generated `.d.ts`, so they speak to
// JavaScript; [`api`] has the Rust side.
#[wasm_bindgen]
impl WasmEngine {
    /// An engine built from the JSON of the engine options; `{}` is the
    /// default.
    ///
    /// # Errors
    ///
    /// Throws the JSON string `{"code","message"}`: `invalidRequest` if the
    /// options are not such JSON, `invalidMacro` if a macro cannot be
    /// compiled.
    #[wasm_bindgen(constructor)]
    pub fn new(options: &str) -> Result<WasmEngine, JsValue> {
        api::engine(options).map(Self).map_err(|e| thrown(&e))
    }

    /// The JSON of a completion request in, the JSON of its response out.
    ///
    /// # Errors
    ///
    /// Throws the JSON string `{"code","message"}`: `invalidRequest` if the
    /// request is not such JSON, `invalidMacro` if a macro cannot be
    /// compiled.
    pub fn complete(&self, request: &str) -> Result<String, JsValue> {
        api::complete(&self.0, request).map_err(|e| thrown(&e))
    }

    /// The JSON of an analyze request in, the JSON of the grammar state at its
    /// cursor out.
    ///
    /// # Errors
    ///
    /// As `complete`.
    pub fn analyze(&self, request: &str) -> Result<String, JsValue> {
        api::analyze(&self.0, request).map_err(|e| thrown(&e))
    }

    /// The JSON of a check request in, the JSON of the errors of the whole
    /// formula out.
    ///
    /// # Errors
    ///
    /// As `complete`.
    pub fn check(&self, request: &str) -> Result<String, JsValue> {
        api::check(&self.0, request).map_err(|e| thrown(&e))
    }
}

/// The version of `KaTeX` that the grammar follows.
#[wasm_bindgen(js_name = katexVersion)]
#[must_use]
pub fn katex_version() -> String {
    KATEX_VERSION.to_owned()
}

#[cfg(test)]
mod tests {
    //! The success paths of the exports. A `JsValue` cannot be made outside
    //! WebAssembly, so what is thrown is tested in [`super::api`].

    use super::{WasmEngine, api, katex_version};

    #[test]
    fn every_export_answers_as_the_api_does() {
        let Ok(wasm) = WasmEngine::new("{}") else {
            panic!("the default options are refused");
        };
        let native = api::engine("{}").unwrap_or_else(|e| panic!("{e:?}"));
        let request = r#"{"source":"\\frac{a","selection":{"start":7,"end":7}}"#;
        let Ok(found) = wasm.complete(request) else {
            panic!("complete");
        };
        assert_eq!(Ok(found), api::complete(&native, request));
        let request = r#"{"source":"\\frac{a","cursor":7}"#;
        let Ok(found) = wasm.analyze(request) else {
            panic!("analyze");
        };
        assert_eq!(Ok(found), api::analyze(&native, request));
        let request = r#"{"source":"\\frac{a"}"#;
        let Ok(found) = wasm.check(request) else {
            panic!("check");
        };
        assert_eq!(Ok(found), api::check(&native, request));
    }

    #[test]
    fn the_katex_version_is_the_catalog_one() {
        assert_eq!(katex_version(), "0.19.1");
    }
}
