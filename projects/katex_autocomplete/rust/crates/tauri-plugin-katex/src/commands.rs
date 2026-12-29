//! The commands, and the plain functions that do their work.
//!
//! The commands are `async` so that they do not run on the main thread.

use katex_complete::host::{Analyze, Check, Complete};
use katex_complete::{AnalysisReport, CheckResult, CompletionResponse, Engine};
use tauri::State;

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
    use katex_complete::{Engine, EngineConfig};
    use serde::de::DeserializeOwned;
    use serde_json::{Value, json};

    use super::{analysis, checked, completion};

    fn engine() -> Engine {
        Engine::new(EngineConfig::default()).unwrap_or_else(|e| panic!("{e}"))
    }

    fn read<T: DeserializeOwned>(request: Value) -> T {
        serde_json::from_value(request).unwrap_or_else(|e| panic!("{e}"))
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
