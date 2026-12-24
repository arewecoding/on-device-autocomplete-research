//! The completion engine (`docs/rust-engine-design.md`).
//!
//! The public types and [`Engine`] are here; the modules that propose, check
//! and rank candidates are not implemented yet.

mod commands;
mod context;
mod env;
mod popular;
mod rank;
mod structure;
mod types;
mod validate;

use std::fmt;
use std::sync::Arc;

pub use types::{
    AnalyzeRequest, Candidate, CandidateKind, CandidateProvider, CandidateSource, CheckRequest,
    CompletionContext, CompletionRequest, CompletionResponse, ContextKind, EngineConfig, Proposal,
    RequestContext, TabStop, TextEdit, TriggerKind,
};

use crate::grammar::{Analysis, Grammar, Macro, MacroError, analyze};
use crate::{CheckResult, MathMode, PositionEncoding, Span};

/// Completion, analysis and checking with one configuration.
///
/// An engine is `Send + Sync` and is not changed by a request.
///
/// **Not complete yet:** [`complete`](Self::complete) and
/// [`complete_with`](Self::complete_with) return no candidates, and
/// [`context`](Self::context) returns `None`. [`analyze`](Self::analyze) and
/// [`check`](Self::check) work.
///
/// ```
/// use katex_complete::{CheckRequest, CompletionRequest, Engine, EngineConfig};
///
/// let engine = Engine::new(EngineConfig::default()).unwrap();
/// let response = engine.complete(&CompletionRequest::new("\\al", 3)).unwrap();
/// assert!(response.candidates.is_empty());
/// assert!(!engine.check(&CheckRequest::new("{")).unwrap().is_valid());
/// ```
pub struct Engine {
    config: EngineConfig,
    /// Inline, then display.
    grammars: [Arc<Grammar>; 2],
    providers: Vec<Box<dyn CandidateProvider>>,
}

impl Engine {
    /// Compiles the inline and display grammars.
    ///
    /// # Errors
    ///
    /// The first of the config's macros that cannot be compiled.
    pub fn new(config: EngineConfig) -> Result<Self, MacroError> {
        let compile = |mode| Grammar::new(mode, config.strictness, &config.macros);
        let grammars = [compile(MathMode::Inline)?, compile(MathMode::Display)?];
        Ok(Self {
            config,
            grammars,
            providers: Vec::new(),
        })
    }

    /// Adds a source of proposals.
    #[must_use]
    pub fn with_provider(mut self, provider: Box<dyn CandidateProvider>) -> Self {
        self.providers.push(provider);
        self
    }

    /// The candidates at the cursor or selection of `request`.
    ///
    /// Not implemented yet: the response has no candidates and no closer, and
    /// `replace` is the selection.
    ///
    /// # Errors
    ///
    /// The first macro that cannot be compiled.
    pub fn complete(
        &self,
        request: &CompletionRequest<'_>,
    ) -> Result<CompletionResponse, MacroError> {
        self.complete_with(request, Vec::new())
    }

    /// The same as [`complete`](Self::complete), plus proposals that the host
    /// computed itself, such as those of a slow model.
    ///
    /// Not implemented yet: `extra` is ignored.
    ///
    /// # Errors
    ///
    /// The first macro that cannot be compiled.
    pub fn complete_with(
        &self,
        request: &CompletionRequest<'_>,
        extra: Vec<Proposal>,
    ) -> Result<CompletionResponse, MacroError> {
        self.grammar_for(request.mode, &request.macros)?;
        drop(extra);
        Ok(CompletionResponse {
            candidates: Vec::new(),
            close: None,
            replace: normalize(&request.source, request.selection, request.encoding),
            preselect: false,
            is_incomplete: false,
        })
    }

    /// What [`complete`](Self::complete) would give its providers, owned and
    /// `Send`, for a host that runs a provider off-thread. `None` where the
    /// gate of design section 5.2 is shut.
    ///
    /// Not implemented yet: the result is always `None`.
    ///
    /// # Errors
    ///
    /// The first macro that cannot be compiled.
    pub fn context(
        &self,
        request: &CompletionRequest<'_>,
    ) -> Result<Option<RequestContext>, MacroError> {
        self.grammar_for(request.mode, &request.macros)?;
        Ok(None)
    }

    /// The grammar state at the cursor, as [`analyze`](fn@analyze) gives it.
    ///
    /// # Errors
    ///
    /// The first macro that cannot be compiled.
    pub fn analyze(&self, request: &AnalyzeRequest<'_>) -> Result<Analysis, MacroError> {
        let grammar = self.grammar_for(request.mode, &request.macros)?;
        Ok(analyze(
            &request.source,
            request.cursor,
            request.encoding,
            &grammar,
        ))
    }

    /// Checks a whole formula, as [`Grammar::check`] does.
    ///
    /// # Errors
    ///
    /// The first macro that cannot be compiled.
    pub fn check(&self, request: &CheckRequest<'_>) -> Result<CheckResult, MacroError> {
        let grammar = self.grammar_for(request.mode, &request.macros)?;
        Ok(grammar.check(&request.source, request.encoding))
    }

    /// The grammar of the config, without the macros of any request: for a
    /// [`Vocabulary`](crate::grammar::Vocabulary) and a decoder.
    #[must_use]
    pub fn grammar(&self, mode: MathMode) -> &Arc<Grammar> {
        let [inline, display] = &self.grammars;
        match mode {
            MathMode::Inline => inline,
            MathMode::Display => display,
        }
    }

    /// The grammar with the macros of a request added to the config's. A
    /// request macro replaces the config macro of the same name.
    fn grammar_for(&self, mode: MathMode, extra: &[Macro]) -> Result<Arc<Grammar>, MacroError> {
        if extra.is_empty() {
            return Ok(Arc::clone(self.grammar(mode)));
        }
        let macros: Vec<Macro> = self
            .config
            .macros
            .iter()
            .filter(|host| !extra.iter().any(|m| m.name == host.name))
            .chain(extra)
            .cloned()
            .collect();
        Grammar::new(mode, self.config.strictness, &macros)
    }
}

impl fmt::Debug for Engine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Engine")
            .field("config", &self.config)
            .field("providers", &self.providers.len())
            .finish_non_exhaustive()
    }
}

/// A selection with its ends in order, inside the source and on character
/// boundaries, still in `encoding` units.
fn normalize(source: &str, selection: Span, encoding: PositionEncoding) -> Span {
    let clamp = |offset: u32| {
        let byte = encoding.to_byte(source, offset as usize);
        u32::try_from(encoding.from_byte(source, byte)).unwrap_or(u32::MAX)
    };
    let (start, end) = (clamp(selection.start), clamp(selection.end));
    Span {
        start: start.min(end),
        end: start.max(end),
    }
}

#[cfg(test)]
mod tests {
    use super::{
        AnalyzeRequest, CheckRequest, CompletionRequest, Engine, EngineConfig, RequestContext,
    };
    use crate::{Macro, MacroError, MathMode, PositionEncoding, Span, Strictness};

    fn engine(config: EngineConfig) -> Engine {
        Engine::new(config).unwrap_or_else(|e| panic!("{e}"))
    }

    #[test]
    fn engine_and_context_cross_threads() {
        fn shared<T: Send + Sync + 'static>() {}
        shared::<Engine>();
        shared::<RequestContext>();
    }

    #[test]
    fn the_stub_completes_nothing_and_does_not_panic() {
        let engine = engine(EngineConfig::default());
        let request = CompletionRequest::new("a\u{1d465}", 0)
            .with_encoding(PositionEncoding::Utf16)
            .with_selection(Span { start: 99, end: 2 });
        let response = engine.complete(&request).unwrap_or_else(|e| panic!("{e}"));
        assert!(response.candidates.is_empty() && response.close.is_none());
        assert_eq!(response.replace, Span { start: 1, end: 3 });
        assert!(engine.context(&request).is_ok_and(|c| c.is_none()));
    }

    #[test]
    fn request_macros_replace_config_macros_of_the_same_name() {
        let config = EngineConfig::default()
            .with_strictness(Strictness::Error)
            .with_macros(vec![Macro::new("\\a", "\\frac{#1}{#2}")]);
        let engine = engine(config);
        let plain = CheckRequest::new("\\a");
        assert!(engine.check(&plain).is_ok_and(|r| !r.is_valid()));
        let replaced = plain.with_macros(vec![Macro::new("\\a", "x")]);
        assert!(engine.check(&replaced).is_ok_and(|r| r.is_valid()));
        let analysis = engine.analyze(&AnalyzeRequest::new("\\a{x}", 5));
        assert!(analysis.is_ok_and(|a| a.diagnostics.is_empty()));
    }

    #[test]
    fn a_bad_macro_is_an_error_everywhere() {
        let bad = || vec![Macro::new("a", "x")];
        let error = MacroError::Name("a".to_owned());
        let config = EngineConfig::default().with_macros(bad());
        assert_eq!(Engine::new(config).err(), Some(error.clone()));
        let engine = engine(EngineConfig::default());
        let request = CompletionRequest::new("", 0).with_macros(bad());
        assert_eq!(engine.complete(&request).err(), Some(error.clone()));
        assert_eq!(engine.context(&request).err(), Some(error.clone()));
        let analyzed = engine.analyze(&AnalyzeRequest::new("", 0).with_macros(bad()));
        assert_eq!(analyzed.err(), Some(error.clone()));
        let checked = engine.check(&CheckRequest::new("").with_macros(bad()));
        assert_eq!(checked.err(), Some(error));
    }

    #[test]
    fn each_mode_has_its_grammar() {
        let engine = engine(EngineConfig::default());
        let source = "\\begin{align}a\\end{align}";
        for (mode, valid) in [(MathMode::Inline, false), (MathMode::Display, true)] {
            let checked = engine.grammar(mode).check(source, PositionEncoding::Utf8);
            assert_eq!(checked.is_valid(), valid);
        }
    }
}
