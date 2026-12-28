//! The commands, and the plain functions that do their work.
//!
//! The commands are `async` so that they do not run on the main thread.

use katex_complete::{AnalysisReport, CheckResult, CompletionResponse, Engine};
use tauri::State;

use crate::models::{Analyze, Check, Complete};
use crate::{Error, Katex};

#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)] // Tauri passes `State` by value.
pub(crate) fn complete(
    state: State<'_, Katex>,
    request: Complete,
) -> Result<CompletionResponse, Error> {
    completion(&state.0, request)
}

#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)] // Tauri passes `State` by value.
pub(crate) fn analyze(state: State<'_, Katex>, request: Analyze) -> Result<AnalysisReport, Error> {
    analysis(&state.0, request)
}

#[tauri::command(async)]
#[allow(clippy::needless_pass_by_value)] // Tauri passes `State` by value.
pub(crate) fn check(state: State<'_, Katex>, request: Check) -> Result<CheckResult, Error> {
    checked(&state.0, request)
}

fn completion(engine: &Engine, request: Complete) -> Result<CompletionResponse, Error> {
    Ok(engine.complete(&request.into())?)
}

fn analysis(engine: &Engine, request: Analyze) -> Result<AnalysisReport, Error> {
    Ok(engine.analyze(&request.into())?.report())
}

fn checked(engine: &Engine, request: Check) -> Result<CheckResult, Error> {
    Ok(engine.check(&request.into())?)
}

#[cfg(test)]
mod tests {
    use katex_complete::{Engine, EngineConfig, Span};
    use serde::de::DeserializeOwned;
    use serde_json::{Value, json};

    use super::{analysis, checked, completion};
    use crate::models::{Analyze, Check, Complete};

    fn engine() -> Engine {
        Engine::new(EngineConfig::default()).unwrap_or_else(|e| panic!("{e}"))
    }

    fn read<T: DeserializeOwned>(request: Value) -> T {
        serde_json::from_value(request).unwrap_or_else(|e| panic!("{e}"))
    }

    fn span(start: u32, end: u32) -> Span {
        Span { start, end }
    }

    #[test]
    fn positions_are_utf16_unless_the_request_says_otherwise() {
        // U+1D465 is two UTF-16 units and four bytes.
        let source = "\\text{\u{1d465}}\\al";
        let found = completion(
            &engine(),
            read(json!({"source": source, "selection": {"start": 12, "end": 12}})),
        );
        let found = found.unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(found.replace, span(9, 12));
        let found = completion(
            &engine(),
            read(json!({
                "source": source,
                "selection": {"start": 14, "end": 14},
                "encoding": "utf8",
            })),
        );
        let found = found.unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(found.replace, span(11, 14));
    }

    #[test]
    fn analyze_and_check_default_to_utf16() {
        let source = "\\text{\u{1d465}}}";
        let report = analysis(&engine(), read(json!({"source": source, "cursor": 10})));
        let report = report.unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(report.diagnostics[0].span, span(9, 10));
        let result = checked(&engine(), read(json!({"source": source})));
        let result = result.unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(result.diagnostics[0].span, span(9, 10));
    }

    #[test]
    fn candidates_default_to_five_and_stop_at_fifty() {
        let count = |max: Option<u64>| {
            let mut request = json!({"source": "\\", "selection": {"start": 1, "end": 1}});
            if let Some(max) = max {
                request["maxCandidates"] = max.into();
            }
            let found = completion(&engine(), read(request));
            found.unwrap_or_else(|e| panic!("{e}")).candidates.len()
        };
        assert_eq!(count(None), 5);
        assert_eq!(count(Some(2)), 2);
        assert_eq!(count(Some(0)), 0);
        assert_eq!(count(Some(50)), 50);
        assert_eq!(count(Some(1_000_000)), 50);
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
        let request = katex_complete::CompletionRequest::from(request);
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
    fn a_bad_macro_is_an_error_with_a_code() {
        let macros = json!([{"name": "RR", "expansion": "x"}]);
        let error = checked(&engine(), read(json!({"source": "x", "macros": macros})));
        let error = error.map(|_| ()).unwrap_err();
        assert_eq!(
            serde_json::to_value(&error).unwrap_or_else(|e| panic!("{e}")),
            json!({
                "code": "invalidMacro",
                "message": "macro `RR` is not one control sequence, or is defined twice",
            })
        );
        let request = json!({"source": "x", "cursor": 1, "macros": macros});
        assert_eq!(
            analysis(&engine(), read(request)).map(|_| ()),
            Err(error.clone())
        );
        let selection = json!({"start": 1, "end": 1});
        let request = json!({"source": "x", "selection": selection, "macros": macros});
        assert_eq!(completion(&engine(), read(request)).map(|_| ()), Err(error));
    }
}
