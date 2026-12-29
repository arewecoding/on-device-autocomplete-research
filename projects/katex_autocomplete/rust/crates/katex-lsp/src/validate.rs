//! Whether the engine accepts one macro (used by `config` and `macros`).

use std::panic::{AssertUnwindSafe, catch_unwind};

use katex_complete::{Engine, EngineConfig, Macro, MacroError};

/// Compiles an engine with `definition` as its only macro: about 15 µs.
///
/// A clash between two macros of one list is not seen here.
///
/// # Errors
///
/// What makes every request with this macro fail. A panic of the engine
/// counts as a body that cannot be read.
pub(crate) fn validate(definition: &Macro) -> Result<(), MacroError> {
    let config = EngineConfig::default().with_macros(vec![definition.clone()]);
    guarded(&definition.name, || Engine::new(config).map(drop))
}

/// Runs one engine call for the macro `name`, containing a panic (L15).
fn guarded(name: &str, call: impl FnOnce() -> Result<(), MacroError>) -> Result<(), MacroError> {
    catch_unwind(AssertUnwindSafe(call)).unwrap_or_else(|_| Err(MacroError::Body(name.to_owned())))
}

#[cfg(test)]
mod tests {
    use katex_complete::{Macro, MacroError};

    use super::{guarded, validate};

    #[test]
    fn a_good_macro_passes() {
        assert_eq!(validate(&Macro::new("\\RR", "\\mathbb{R}")), Ok(()));
        assert_eq!(validate(&Macro::new("\\label", "\\vphantom{#1}")), Ok(()));
    }

    #[test]
    fn bad_macros_fail() {
        let error = |name, expansion| validate(&Macro::new(name, expansion));
        assert_eq!(error("RR", "x"), Err(MacroError::Name("RR".to_owned())));
        assert_eq!(
            error("\\phantom", "x"),
            Err(MacroError::Reserved("\\phantom".to_owned()))
        );
        assert_eq!(
            error("\\bad", "{"),
            Err(MacroError::Body("\\bad".to_owned()))
        );
    }

    #[test]
    fn a_panic_drops_the_macro() {
        let found = guarded("\\boom", || panic!("engine"));
        assert_eq!(found, Err(MacroError::Body("\\boom".to_owned())));
    }
}
