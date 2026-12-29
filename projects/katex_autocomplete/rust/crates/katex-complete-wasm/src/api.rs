//! The boundary as plain Rust: JSON text in, JSON text out, no JavaScript.
//!
//! The requests and the engine options are those of [`katex_complete::host`],
//! so positions are UTF-16 unless a request says otherwise and an unknown
//! field is refused. So is a lone surrogate written as a `\uXXXX` escape, which
//! is how `JSON.stringify` writes one; the JavaScript wrapper therefore
//! replaces each one with U+FFFD before it writes the JSON. (A raw one in the
//! JSON text never gets here: passing the string to WebAssembly already makes
//! it U+FFFD.)

use katex_complete::host::{Analyze, Check, Complete, EngineOptions};
use katex_complete::{Engine, EngineConfig, MacroError};
use serde::Serialize;
use serde::de::DeserializeOwned;

/// Why a call failed. JavaScript gets it as the JSON text
/// `{"code": "...", "message": "..."}`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ErrorBody {
    /// `"invalidRequest"` or `"invalidMacro"`.
    pub code: &'static str,
    /// What is wrong, for a developer.
    pub message: String,
}

impl From<serde_json::Error> for ErrorBody {
    fn from(error: serde_json::Error) -> Self {
        Self {
            code: "invalidRequest",
            message: error.to_string(),
        }
    }
}

impl From<MacroError> for ErrorBody {
    fn from(error: MacroError) -> Self {
        Self {
            code: "invalidMacro",
            message: error.to_string(),
        }
    }
}

fn read<T: DeserializeOwned>(text: &str) -> Result<T, ErrorBody> {
    Ok(serde_json::from_str(text)?)
}

// Straight from the library's types: a `serde_json::Value` in between would
// sort the fields and widen the scores.
fn write<T: Serialize>(response: &T) -> Result<String, ErrorBody> {
    Ok(serde_json::to_string(response)?)
}

/// An engine built from the JSON of [`EngineOptions`]; `{}` is the default.
///
/// # Errors
///
/// `invalidRequest` if `options` is not such JSON, `invalidMacro` if one of
/// its macros cannot be compiled.
pub fn engine(options: &str) -> Result<Engine, ErrorBody> {
    let options: EngineOptions = read(options)?;
    Ok(Engine::new(EngineConfig::from(options))?)
}

/// The JSON of the `CompletionResponse` to the JSON of a [`Complete`].
///
/// # Errors
///
/// `invalidRequest` if `request` is not such JSON, `invalidMacro` if one of
/// its macros cannot be compiled.
pub fn complete(engine: &Engine, request: &str) -> Result<String, ErrorBody> {
    let request: Complete = read(request)?;
    write(&engine.complete(&request.into())?)
}

/// The JSON of the `AnalysisReport` to the JSON of an [`Analyze`].
///
/// # Errors
///
/// As [`complete`].
pub fn analyze(engine: &Engine, request: &str) -> Result<String, ErrorBody> {
    let request: Analyze = read(request)?;
    write(&engine.analyze(&request.into())?.report())
}

/// The JSON of the `CheckResult` to the JSON of a [`Check`].
///
/// # Errors
///
/// As [`complete`].
pub fn check(engine: &Engine, request: &str) -> Result<String, ErrorBody> {
    let request: Check = read(request)?;
    write(&engine.check(&request.into())?)
}

#[cfg(test)]
mod tests {
    use katex_complete::Engine;
    use serde_json::{Value, json};

    use super::{ErrorBody, analyze, check, complete, engine};

    fn built(options: &str) -> Engine {
        engine(options).unwrap_or_else(|e| panic!("{e:?}"))
    }

    fn parsed(response: Result<String, ErrorBody>) -> Value {
        let text = response.unwrap_or_else(|e| panic!("{e:?}"));
        serde_json::from_str(&text).unwrap_or_else(|e| panic!("{e}"))
    }

    fn refused<T>(result: Result<T, ErrorBody>) -> ErrorBody {
        match result {
            Ok(_) => panic!("accepted"),
            Err(error) => error,
        }
    }

    type Call = fn(&Engine, &str) -> Result<String, ErrorBody>;

    /// Every call with a request it accepts.
    fn calls() -> [(Call, Value); 3] {
        let selection = json!({"start": 1, "end": 1});
        [
            (complete, json!({"source": "x", "selection": selection})),
            (analyze, json!({"source": "x", "cursor": 1})),
            (check, json!({"source": "x"})),
        ]
    }

    #[test]
    fn complete_answers_in_utf16_with_the_closer() {
        // U+1D465 is two UTF-16 units.
        let request =
            json!({"source": "\\text{\u{1d465}}\\al", "selection": {"start": 12, "end": 12}});
        let found = parsed(complete(&built("{}"), &request.to_string()));
        assert_eq!(found["replace"], json!({"start": 9, "end": 12}));

        let request = json!({"source": "\\frac{a", "selection": {"start": 7, "end": 7}});
        let found = parsed(complete(&built("{}"), &request.to_string()));
        assert_eq!(found["close"]["edit"]["newText"], "}{}");
    }

    #[test]
    fn responses_keep_the_field_order_and_the_short_scores() {
        let request = json!({"source": "\\al", "selection": {"start": 3, "end": 3}});
        let text = complete(&built("{}"), &request.to_string());
        let text = text.unwrap_or_else(|e| panic!("{e:?}"));
        assert!(
            text.starts_with(r#"{"candidates":[{"label":"\\alpha","#),
            "{text}"
        );
        assert!(!text.contains("0000000"), "{text}");
    }

    #[test]
    fn analyze_and_check_answer_in_utf16() {
        let source = "\\text{\u{1d465}}}";
        let engine = built("{}");
        let request = json!({"source": source, "cursor": 10});
        let report = parsed(analyze(&engine, &request.to_string()));
        assert_eq!(
            report["diagnostics"][0]["span"],
            json!({"start": 9, "end": 10})
        );
        let result = parsed(check(&engine, &json!({"source": source}).to_string()));
        assert_eq!(
            result["diagnostics"][0]["span"],
            json!({"start": 9, "end": 10})
        );
    }

    #[test]
    fn the_engine_options_reach_the_engine() {
        let request = json!({"source": "\\def\\a{b}"}).to_string();
        let allowed = parsed(check(&built("{}"), &request));
        assert_eq!(allowed["diagnostics"], json!([]));
        let refusing = built(r#"{"definitions":"refuse","strictness":"error"}"#);
        let result = parsed(check(&refusing, &request));
        assert_ne!(result["diagnostics"], json!([]));

        let with_macro = built(r#"{"macros":[{"name":"\\RR","expansion":"\\mathbb{R}"}]}"#);
        let request = json!({"source": "\\RR"}).to_string();
        assert_eq!(
            parsed(check(&with_macro, &request))["diagnostics"],
            json!([])
        );
    }

    #[test]
    fn a_bad_request_is_invalid_request_in_every_call() {
        let engine = built("{}");
        for (call, good) in calls() {
            assert!(call(&engine, &good.to_string()).is_ok());
            for bad in ["", "null", "{", "[]", "{}"] {
                assert_eq!(refused(call(&engine, bad)).code, "invalidRequest", "{bad}");
            }
            let mut request = good.clone();
            request["extra"] = 1.into();
            let error = refused(call(&engine, &request.to_string()));
            assert_eq!(error.code, "invalidRequest");
            assert!(error.message.contains("unknown field `extra`"), "{error:?}");
            let mut request = good.clone();
            request["mode"] = Value::Null;
            let error = refused(call(&engine, &request.to_string()));
            assert_eq!(error.code, "invalidRequest");
        }
    }

    #[test]
    fn positions_that_are_not_u32_are_refused() {
        let engine = built("{}");
        for cursor in ["-1", "1.5", "null", "1000000000000"] {
            let request = format!(r#"{{"source":"x","cursor":{cursor}}}"#);
            assert_eq!(refused(analyze(&engine, &request)).code, "invalidRequest");
        }
    }

    #[test]
    fn a_lone_surrogate_is_refused() {
        let request = r#"{"source":"a\ud800b"}"#;
        assert_eq!(refused(check(&built("{}"), request)).code, "invalidRequest");
    }

    #[test]
    fn a_bad_macro_is_invalid_macro_in_every_call() {
        let macros = json!([{"name": "RR", "expansion": "x"}]);
        let expected = ErrorBody {
            code: "invalidMacro",
            message: "macro `RR` is not one control sequence, or is defined twice".to_owned(),
        };
        let options = json!({"macros": macros}).to_string();
        assert_eq!(refused(engine(&options)), expected);
        let engine = built("{}");
        for (call, mut request) in calls() {
            request["macros"] = macros.clone();
            assert_eq!(refused(call(&engine, &request.to_string())), expected);
        }
    }

    #[test]
    fn bad_engine_options_are_invalid_request() {
        for options in ["", "null", r#"{"strict":"error"}"#, r#"{"strictness":1}"#] {
            assert_eq!(refused(engine(options)).code, "invalidRequest", "{options}");
        }
    }

    #[test]
    fn an_error_is_written_as_code_and_message() {
        let error = ErrorBody {
            code: "invalidRequest",
            message: "a \"quote\"".to_owned(),
        };
        let text = serde_json::to_string(&error).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(text, r#"{"code":"invalidRequest","message":"a \"quote\""}"#);
    }
}
