//! What a JavaScript host sends: the requests of `complete`, `analyze` and
//! `check`, and the options an engine is built with.
//!
//! The requests differ from the library's own request types in two ways:
//! positions are UTF-16 code units unless the request says otherwise, and an
//! unknown field of a request or of the options is refused. One inside
//! `selection` or inside a macro is ignored, as the library's types ignore it.
//! They are shared by the Tauri plugin and the WASM build, so that both have
//! the same defaults. The design is in `docs/rust-wasm-design.md`.

use serde::Deserialize;

use crate::{
    AnalyzeRequest, CheckRequest, CompletionRequest, Definitions, EngineConfig, Macro, MathMode,
    PositionEncoding, Span, Strictness, TriggerKind,
};

/// How many candidates are returned if the request does not say.
const DEFAULT_CANDIDATES: u32 = 5;

/// The most candidates a request can get.
const MAX_CANDIDATES: usize = 50;

/// The encoding of a JavaScript string.
fn utf16() -> PositionEncoding {
    PositionEncoding::Utf16
}

fn default_candidates() -> u32 {
    DEFAULT_CANDIDATES
}

/// The request of `complete` from a JavaScript host. Positions are UTF-16
/// unless `encoding` says otherwise; an unknown field is refused.
#[derive(Debug, Deserialize, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[non_exhaustive]
pub struct Complete {
    source: String,
    selection: Span,
    #[serde(default = "utf16")]
    encoding: PositionEncoding,
    #[serde(default)]
    mode: MathMode,
    #[serde(default)]
    trigger: TriggerKind,
    // Not a `usize`, which is 32 bits on `wasm32`: every target refuses the
    // same values.
    #[serde(default = "default_candidates")]
    max_candidates: u32,
    #[serde(default)]
    macros: Vec<Macro>,
}

impl From<Complete> for CompletionRequest<'static> {
    fn from(request: Complete) -> Self {
        let max_candidates = usize::try_from(request.max_candidates).unwrap_or(usize::MAX);
        // The cursor that `new` takes is replaced by the selection.
        CompletionRequest::new(request.source, 0)
            .with_selection(request.selection)
            .with_encoding(request.encoding)
            .with_mode(request.mode)
            .with_trigger(request.trigger)
            .with_max_candidates(max_candidates.min(MAX_CANDIDATES))
            .with_macros(request.macros)
    }
}

/// The request of `analyze` from a JavaScript host, with the defaults of
/// [`Complete`].
#[derive(Debug, Deserialize, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[non_exhaustive]
pub struct Analyze {
    source: String,
    cursor: u32,
    #[serde(default = "utf16")]
    encoding: PositionEncoding,
    #[serde(default)]
    mode: MathMode,
    #[serde(default)]
    macros: Vec<Macro>,
}

impl From<Analyze> for AnalyzeRequest<'static> {
    fn from(request: Analyze) -> Self {
        // Past the end of any source is the end.
        let cursor = usize::try_from(request.cursor).unwrap_or(usize::MAX);
        AnalyzeRequest::new(request.source, cursor)
            .with_encoding(request.encoding)
            .with_mode(request.mode)
            .with_macros(request.macros)
    }
}

/// The request of `check` from a JavaScript host, with the defaults of
/// [`Complete`].
#[derive(Debug, Deserialize, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[non_exhaustive]
pub struct Check {
    source: String,
    #[serde(default = "utf16")]
    encoding: PositionEncoding,
    #[serde(default)]
    mode: MathMode,
    #[serde(default)]
    macros: Vec<Macro>,
}

impl From<Check> for CheckRequest<'static> {
    fn from(request: Check) -> Self {
        CheckRequest::new(request.source)
            .with_encoding(request.encoding)
            .with_mode(request.mode)
            .with_macros(request.macros)
    }
}

/// What an engine is built with, from a JavaScript host. Every field may be
/// left out; an unknown field is refused.
#[derive(Debug, Default, Deserialize, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields, default)]
#[non_exhaustive]
pub struct EngineOptions {
    /// `"default"` (the default) or `"error"`.
    pub strictness: Strictness,
    /// `"allow"` (the default) or `"refuse"`.
    pub definitions: Definitions,
    /// The macros the host defines for every request.
    pub macros: Vec<Macro>,
}

impl From<EngineOptions> for EngineConfig {
    fn from(options: EngineOptions) -> Self {
        EngineConfig::default()
            .with_strictness(options.strictness)
            .with_definitions(options.definitions)
            .with_macros(options.macros)
    }
}

#[cfg(test)]
mod tests {
    use serde::de::DeserializeOwned;
    use serde_json::{Value, json};

    use super::{Analyze, Check, Complete, EngineOptions};
    use crate::{
        AnalysisReport, CheckResult, CompletionRequest, CompletionResponse, Definitions, Engine,
        EngineConfig, Macro, MacroError, Span, Strictness,
    };

    fn engine() -> Engine {
        Engine::new(EngineConfig::default()).unwrap_or_else(|e| panic!("{e}"))
    }

    fn read<T: DeserializeOwned>(request: Value) -> T {
        serde_json::from_value(request).unwrap_or_else(|e| panic!("{e}"))
    }

    fn span(start: u32, end: u32) -> Span {
        Span { start, end }
    }

    fn completion(request: Value) -> Result<CompletionResponse, MacroError> {
        engine().complete(&read::<Complete>(request).into())
    }

    fn analysis(request: Value) -> Result<AnalysisReport, MacroError> {
        let request = read::<Analyze>(request).into();
        Ok(engine().analyze(&request)?.report())
    }

    fn checked(request: Value) -> Result<CheckResult, MacroError> {
        engine().check(&read::<Check>(request).into())
    }

    #[test]
    fn positions_are_utf16_unless_the_request_says_otherwise() {
        // U+1D465 is two UTF-16 units and four bytes.
        let source = "\\text{\u{1d465}}\\al";
        let found = completion(json!({"source": source, "selection": {"start": 12, "end": 12}}));
        let found = found.unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(found.replace, span(9, 12));
        let found = completion(json!({
            "source": source,
            "selection": {"start": 14, "end": 14},
            "encoding": "utf8",
        }));
        let found = found.unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(found.replace, span(11, 14));
    }

    #[test]
    fn analyze_and_check_default_to_utf16() {
        let source = "\\text{\u{1d465}}}";
        let report = analysis(json!({"source": source, "cursor": 10}));
        let report = report.unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(report.diagnostics[0].span, span(9, 10));
        let result = checked(json!({"source": source}));
        let result = result.unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(result.diagnostics[0].span, span(9, 10));
    }

    #[test]
    fn candidates_default_to_five_and_stop_at_fifty() {
        let count = |max: Option<u32>| {
            let mut request = json!({"source": "\\", "selection": {"start": 1, "end": 1}});
            if let Some(max) = max {
                request["maxCandidates"] = max.into();
            }
            let found = completion(request);
            found.unwrap_or_else(|e| panic!("{e}")).candidates.len()
        };
        assert_eq!(count(None), 5);
        assert_eq!(count(Some(2)), 2);
        assert_eq!(count(Some(0)), 0);
        assert_eq!(count(Some(50)), 50);
        assert_eq!(count(Some(1_000_000)), 50);
        assert_eq!(count(Some(u32::MAX)), 50);
    }

    #[test]
    fn candidates_past_32_bits_are_refused_on_every_target() {
        let request = json!({
            "source": "x",
            "selection": {"start": 1, "end": 1},
            "maxCandidates": 4_294_967_296_u64,
        });
        let refused = serde_json::from_value::<Complete>(request);
        assert!(refused.is_err_and(|e| e.to_string().contains("expected u32")));
    }

    #[test]
    fn every_field_reaches_the_library() {
        let request: Complete = read(json!({
            "source": "x",
            "selection": {"start": 0, "end": 1},
            "encoding": "utf8",
            "mode": "display",
            "trigger": "invoked",
            "maxCandidates": 7,
            "macros": [{"name": "\\RR", "expansion": "\\mathbb{R}"}],
        }));
        let request = CompletionRequest::from(request);
        let text = serde_json::to_value(&request).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(
            text,
            json!({
                "source": "x",
                "selection": {"start": 0, "end": 1},
                "encoding": "utf8",
                "mode": "display",
                "trigger": "invoked",
                "maxCandidates": 7,
                "macros": [{"name": "\\RR", "expansion": "\\mathbb{R}", "parameters": 0}],
            })
        );
    }

    #[test]
    fn unknown_fields_are_refused() {
        let extra = json!({"source": "x", "cursor": 1, "selection": {"start": 1, "end": 1}});
        let refused = serde_json::from_value::<Complete>(extra.clone());
        assert!(refused.is_err_and(|e| e.to_string().contains("unknown field `cursor`")));
        assert!(serde_json::from_value::<Analyze>(extra.clone()).is_err());
        assert!(serde_json::from_value::<Check>(extra).is_err());
    }

    #[test]
    fn a_bad_macro_is_refused_by_every_request() {
        let macros = json!([{"name": "RR", "expansion": "x"}]);
        let selection = json!({"start": 1, "end": 1});
        assert!(checked(json!({"source": "x", "macros": macros})).is_err());
        assert!(analysis(json!({"source": "x", "cursor": 1, "macros": macros})).is_err());
        let request = json!({"source": "x", "selection": selection, "macros": macros});
        assert!(completion(request).is_err());
    }

    #[test]
    fn engine_options_may_be_empty() {
        let config = EngineConfig::from(read::<EngineOptions>(json!({})));
        assert_eq!(config.strictness, Strictness::Default);
        assert_eq!(config.definitions, Definitions::Allow);
        assert_eq!(config.macros, Vec::<Macro>::new());
    }

    #[test]
    fn every_engine_option_reaches_the_config() {
        let options: EngineOptions = read(json!({
            "strictness": "error",
            "definitions": "refuse",
            "macros": [{"name": "\\RR", "expansion": "\\mathbb{R}"}],
        }));
        let config = EngineConfig::from(options);
        assert_eq!(config.strictness, Strictness::Error);
        assert_eq!(config.definitions, Definitions::Refuse);
        assert_eq!(config.macros, [Macro::new(r"\RR", r"\mathbb{R}")]);
    }

    #[test]
    fn unknown_engine_options_are_refused() {
        let refused = serde_json::from_value::<EngineOptions>(json!({"strict": "error"}));
        assert!(refused.is_err_and(|e| e.to_string().contains("unknown field `strict`")));
    }
}
