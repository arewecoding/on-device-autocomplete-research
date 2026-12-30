//! The completion engine (`docs/rust-engine-design.md`).
//!
//! [`Engine::complete`] locates what is being typed (`context`), asks the
//! modules that build candidates (`commands`, `env`, `structure`) and the
//! host's providers, has the validator (`validate`) judge each one, merges
//! and ranks them (`rank`), and converts the positions.

mod commands;
mod context;
mod env;
mod popular;
mod rank;
mod structure;
mod types;
mod validate;

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::fmt;
use std::sync::Arc;

use validate::Validator;

pub use types::{
    AnalyzeRequest, Candidate, CandidateKind, CandidateProvider, CandidateSource, CheckRequest,
    CompletionContext, CompletionRequest, CompletionResponse, ContextKind, EngineConfig, Proposal,
    RequestContext, TabStop, TextEdit, TriggerKind,
};

use crate::grammar::{Analysis, Grammar, GrammarOptions, Macro, MacroError, analyze};
use crate::{CheckResult, MathMode, PositionEncoding, Span};

/// Completion, analysis and checking with one configuration.
///
/// An engine is `Send + Sync` and is not changed by a request.
///
/// ```
/// use katex_complete::{CheckRequest, CompletionRequest, Engine, EngineConfig};
///
/// let engine = Engine::new(EngineConfig::default()).unwrap();
/// let response = engine.complete(&CompletionRequest::new("\\al", 3)).unwrap();
/// assert_eq!(response.candidates[0].edit.new_text, "\\alpha");
/// assert!(response.preselect);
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
        let compile = |mode| compile(&config, mode, &config.macros);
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

    /// The candidates at the cursor or selection of `request`. Every one of
    /// them is accepted by the grammar. Where completion does not apply, as in
    /// a comment or a URL, the response is empty.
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
    /// computed itself, such as those of a slow model. A proposal that the
    /// text has outgrown is dropped, as one of a provider is.
    ///
    /// # Errors
    ///
    /// The first macro that cannot be compiled.
    pub fn complete_with(
        &self,
        request: &CompletionRequest<'_>,
        extra: Vec<Proposal>,
    ) -> Result<CompletionResponse, MacroError> {
        let grammar = self.grammar_for(request.mode, &request.macros)?;
        let source: &str = &request.source;
        let macros = [&self.config.macros[..], &request.macros[..]];
        let Some(site) = context::locate(
            source,
            request.selection,
            request.encoding,
            &grammar,
            macros,
        ) else {
            return Ok(empty(source, request));
        };
        let limit = request.max_candidates;
        // The range that `locate` gives is one of the source.
        let Some(check) = Validator::new(&site.state, source, site.replace) else {
            return Ok(empty(source, request));
        };
        let check = check.with_prefix(site.clean);
        let commands = commands::candidates(&site, &check, macros, limit);
        let (environments, untried) = env::candidates(&site, &check, request.mode, limit);
        let structure = structure::candidates(&site, &check, request.trigger);
        let mut more = commands.more || untried;

        let mut list = commands.candidates;
        list.extend(environments);
        list.extend(structure.listed);

        let view = view(&site, request, &grammar);
        let mut proposals = Vec::new();
        for provider in &self.providers {
            provider.propose(&view, &mut proposals);
        }
        proposals.extend(extra);
        // Built-in candidates come first, so that they win a tie.
        for proposal in proposals {
            if check.accepts_proposal(&view, &proposal) {
                list.push(proposed(source, proposal));
            }
        }

        let mut list = merge(list);
        list.sort_by(|a, b| rank::order((a.score, &a.label), (b.score, &b.label)));
        // A lone candidate that changes nothing is dropped, unless a longer
        // list was cut short and more would have matched.
        if let [only] = &list[..] {
            if !more && only.edit.new_text == replaced(source, only.edit.range) {
                list.clear();
            }
        }
        more |= list.len() > limit;
        list.truncate(limit);
        // A candidate from memory is a whole formula: Enter must not take it.
        let preselect = list.first().is_some_and(|first| {
            let typed = replaced(source, first.edit.range);
            first.source != CandidateSource::Memory
                && rank::preselect(site.kind, typed, Some(&first.edit.new_text))
        });

        let mut response = CompletionResponse {
            candidates: list,
            close: structure.close,
            replace: site.replace,
            preselect,
            is_incomplete: more,
        };
        convert(source, request.encoding, &mut response);
        Ok(response)
    }

    /// What [`complete`](Self::complete) would give its providers, owned and
    /// `Send`, for a host that runs a provider off-thread. `None` where
    /// completion does not apply, as in a comment or a URL.
    ///
    /// # Errors
    ///
    /// The first macro that cannot be compiled.
    pub fn context(
        &self,
        request: &CompletionRequest<'_>,
    ) -> Result<Option<RequestContext>, MacroError> {
        let grammar = self.grammar_for(request.mode, &request.macros)?;
        let macros = [&self.config.macros[..], &request.macros[..]];
        let site = context::locate(
            &request.source,
            request.selection,
            request.encoding,
            &grammar,
            macros,
        );
        Ok(site.map(|site| RequestContext::new(&view(&site, request, &grammar))))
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
        compile(&self.config, mode, &macros)
    }
}

/// A grammar with the settings of `config` and these macros.
fn compile(
    config: &EngineConfig,
    mode: MathMode,
    macros: &[Macro],
) -> Result<Arc<Grammar>, MacroError> {
    Grammar::with_options(
        mode,
        &GrammarOptions {
            strictness: config.strictness,
            definitions: config.definitions,
            macros,
        },
    )
}

impl fmt::Debug for Engine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Engine")
            .field("config", &self.config)
            .field("providers", &self.providers.len())
            .finish_non_exhaustive()
    }
}

/// The response where completion does not apply.
fn empty(source: &str, request: &CompletionRequest<'_>) -> CompletionResponse {
    CompletionResponse {
        candidates: Vec::new(),
        close: None,
        replace: normalize(source, request.selection, request.encoding),
        preselect: false,
        is_incomplete: false,
    }
}

/// What a provider is given for `request`.
fn view<'a>(
    site: &'a context::Site<'a>,
    request: &'a CompletionRequest<'_>,
    grammar: &'a Arc<Grammar>,
) -> CompletionContext<'a> {
    CompletionContext {
        source: &request.source,
        selection: site.selection,
        cursor: site.cursor,
        replace: site.replace,
        mode: request.mode,
        trigger: request.trigger,
        max_candidates: request.max_candidates,
        kind: site.kind,
        state: &site.state,
        grammar,
    }
}

/// The source text of a range in bytes.
fn replaced(source: &str, range: Span) -> &str {
    &source[range.start as usize..range.end as usize]
}

/// The candidate of a proposal that has passed section 8.1.
fn proposed(source: &str, proposal: Proposal) -> Candidate {
    let typed = replaced(source, proposal.replace);
    // A client filters by what is typed, which must keep the item.
    let filter_text = if proposal.new_text.starts_with(typed) {
        proposal.new_text.clone()
    } else {
        typed.to_owned()
    };
    Candidate {
        label: proposal.label.unwrap_or_else(|| proposal.new_text.clone()),
        filter_text,
        kind: proposal.kind,
        source: proposal.source,
        edit: TextEdit {
            range: proposal.replace,
            new_text: proposal.new_text,
        },
        tab_stops: proposal.tab_stops,
        score: rank::proposal(proposal.confidence),
        detail: proposal.detail.unwrap_or_default(),
        data: proposal.data,
    }
}

/// One candidate for each replaced range and new text (section 8.2): the one
/// with the higher score, or the earlier one on a tie, with the other's `data`
/// if it has none. A closer stays one, whichever wins.
fn merge(list: Vec<Candidate>) -> Vec<Candidate> {
    let mut merged: Vec<Candidate> = Vec::with_capacity(list.len());
    let mut found: HashMap<(u32, u32, String), usize> = HashMap::with_capacity(list.len());
    for mut candidate in list {
        let range = candidate.edit.range;
        let key = (range.start, range.end, candidate.edit.new_text.clone());
        match found.entry(key) {
            Entry::Vacant(entry) => {
                entry.insert(merged.len());
                merged.push(candidate);
            }
            Entry::Occupied(entry) => {
                let kept = &mut merged[*entry.get()];
                let closer =
                    kept.kind == CandidateKind::Closer || candidate.kind == CandidateKind::Closer;
                if candidate.score > kept.score {
                    std::mem::swap(kept, &mut candidate);
                }
                kept.data = kept.data.take().or(candidate.data);
                if closer {
                    kept.kind = CandidateKind::Closer;
                }
            }
        }
    }
    merged
}

/// Converts every range and tab stop of the response from bytes to `encoding`:
/// the ranges in one ascending pass over the source, the stops of a candidate
/// in one over its new text.
fn convert(source: &str, encoding: PositionEncoding, response: &mut CompletionResponse) {
    if encoding == PositionEncoding::Utf8 {
        return;
    }
    let mut offsets = vec![&mut response.replace.start, &mut response.replace.end];
    for candidate in response.candidates.iter_mut().chain(&mut response.close) {
        offsets.push(&mut candidate.edit.range.start);
        offsets.push(&mut candidate.edit.range.end);
        let stops = candidate.tab_stops.iter_mut();
        let mut inside = stops
            .flat_map(|stop| [&mut stop.range.start, &mut stop.range.end])
            .collect();
        ascending(&candidate.edit.new_text, encoding, &mut inside);
    }
    ascending(source, encoding, &mut offsets);
}

/// Converts byte offsets into `text`, each on a character boundary, to
/// `encoding`.
fn ascending(text: &str, encoding: PositionEncoding, offsets: &mut Vec<&mut u32>) {
    offsets.sort_unstable_by_key(|offset| **offset);
    let (mut byte, mut units) = (0, 0);
    for offset in offsets {
        let to = **offset as usize;
        units += encoding.from_byte(&text[byte..to], to - byte);
        byte = to;
        **offset = u32::try_from(units).unwrap_or(u32::MAX);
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
        AnalyzeRequest, Candidate, CandidateKind, CandidateProvider, CandidateSource, CheckRequest,
        CompletionContext, CompletionRequest, CompletionResponse, ContextKind, Engine,
        EngineConfig, Proposal, RequestContext, TabStop, TextEdit, TriggerKind, merge,
    };
    use crate::{Macro, MacroError, MathMode, PositionEncoding, Span, Strictness};

    /// Marks the cursor, or the two ends of a selection.
    const CURSOR: char = '\u{2038}';

    fn engine(config: EngineConfig) -> Engine {
        Engine::new(config).unwrap_or_else(|e| panic!("{e}"))
    }

    fn plain() -> Engine {
        engine(EngineConfig::default())
    }

    fn span(start: usize, end: usize) -> Span {
        let offset = |n| u32::try_from(n).unwrap_or_else(|e| panic!("{e}"));
        Span {
            start: offset(start),
            end: offset(end),
        }
    }

    /// The source without its marks, and a request at them, in bytes.
    fn request(marked: &str) -> CompletionRequest<'static> {
        let start = marked.find(CURSOR).unwrap_or_else(|| panic!("{marked}"));
        let last = marked.rfind(CURSOR).unwrap_or(start);
        let end = if last == start {
            start
        } else {
            last - CURSOR.len_utf8()
        };
        CompletionRequest::new(marked.replace(CURSOR, ""), start).with_selection(span(start, end))
    }

    fn respond(engine: &Engine, request: &CompletionRequest<'_>) -> CompletionResponse {
        engine.complete(request).unwrap_or_else(|e| panic!("{e}"))
    }

    fn ask(marked: &str) -> CompletionResponse {
        respond(&plain(), &request(marked))
    }

    fn texts(response: &CompletionResponse) -> Vec<&str> {
        response
            .candidates
            .iter()
            .map(|c| c.edit.new_text.as_str())
            .collect()
    }

    fn labels(response: &CompletionResponse) -> Vec<&str> {
        response
            .candidates
            .iter()
            .map(|c| c.label.as_str())
            .collect()
    }

    fn close(response: &CompletionResponse) -> Option<&str> {
        response.close.as_ref().map(|c| c.edit.new_text.as_str())
    }

    #[test]
    fn engine_and_context_cross_threads() {
        fn shared<T: Send + Sync + 'static>() {}
        shared::<Engine>();
        shared::<RequestContext>();
    }

    /// What a row of table 9.2 says of the list.
    enum Row {
        /// The labels of the first three.
        Top([&'static str; 3]),
        /// The labels of the whole list.
        All(&'static [&'static str]),
        /// The new texts of the whole list.
        Texts(&'static [&'static str]),
        /// The new text of the first, and the labels of the next two.
        First(&'static str, &'static [&'static str]),
    }

    /// Every row of table 9.2, in its order: the input, whether the math is
    /// display, the list, and whether the first may be preselected.
    #[rustfmt::skip]
    fn table() -> Vec<(&'static str, MathMode, Row, bool)> {
        use MathMode::{Display, Inline};
        use Row::{All, First, Texts, Top};
        vec![
            ("\\al‸", Inline, Top(["\\alpha", "\\alef", "\\aleph"]), true),
            ("\\s‸", Inline, Top(["\\sqrt", "\\sum", "\\sin"]), true),
            ("\\sq‸", Inline, Top(["\\sqrt", "\\sqcap", "\\sqcup"]), true),
            ("\\fr‸", Inline, Top(["\\frac", "\\frak", "\\frown"]), true),
            ("\\df‸", Inline, All(&["\\dfrac"]), true),
            ("\\e‸", Inline, Top(["\\exp", "\\epsilon", "\\exists"]), true),
            ("\\le‸", Inline, Top(["\\le", "\\left()", "\\leq"]), false),
            ("x \\in \\R‸", Inline, Top(["\\R", "\\Rightarrow", "\\Re"]), false),
            // `\R` with the host macro `\RR`: see below.
            ("\\R‸", Inline, Top(["\\R", "\\RR", "\\Rightarrow"]), false),
            ("\\be‸", Inline, Top(["\\beta", "\\beth", "\\because"]), true),
            ("\\in‸", Inline, Top(["\\in", "\\int", "\\infty"]), false),
            ("\\su‸", Inline, Top(["\\sum", "\\subset", "\\subseteq"]), true),
            ("\\int‸", Inline, Top(["\\int", "\\intop", "\\intercal"]), false),
            ("\\c‸", Inline, Top(["\\cdot", "\\cos", "\\cdots"]), true),
            ("\\cd‸", Inline, Top(["\\cdot", "\\cdots", "\\cdotp"]), true),
            ("\\m‸", Inline, Top(["\\mathbf", "\\mathbb", "\\mathcal"]), true),
            ("\\p‸", Inline, Top(["\\partial", "\\pi", "\\phi"]), true),
            ("\\l‸", Inline, Top(["\\left()", "\\lim", "\\leq"]), true),
            ("\\left‸", Inline, Top(["\\left()", "\\left[]", "\\left\\{\\}"]), true),
            ("\\th‸", Inline, Top(["\\th", "\\theta", "\\thetasym"]), false),
            ("\\ne‸", Inline, Top(["\\ne", "\\neq", "\\neg"]), false),
            ("\\la‸", Inline, Top(["\\lambda", "\\langle", "\\land"]), true),
            ("\\pm‸", Inline, Top(["\\pm", "\\pmb", "\\pmod"]), false),
            ("\\pma‸", Inline, All(&["pmatrix", "pmatrix*"]), true),
            ("\\beg‸", Inline, Top(["aligned", "pmatrix", "cases"]), true),
            ("\\al‸pha + 1", Inline, Top(["\\alpha", "\\alef", "\\aleph"]), false),
            ("{ \\begin{matrix} a & \\al‸", Inline, Top(["\\alpha", "\\alef", "\\aleph"]), true),
            ("\\text{\\a‸", Inline, Top(["\\aa", "\\ae", "\\AA"]), true),
            ("x^\\sq‸", Inline, First("{\\sqrt{}}", &["\\sqcap", "\\sqcup"]), true),
            ("\\su‸ _{i=1}", Inline, First("\\sum", &["\\subset", "\\subseteq"]), true),
            ("\\sq‸{x}", Inline, First("\\sqrt", &["\\sqcap", "\\sqcup"]), true),
            ("\\left( x \\ri‸", Inline, Top(["\\right)", "\\right", "\\rightarrow"]), true),
            ("\\left( \\mi‸", Inline, Top(["\\mid", "\\min", "\\middle"]), true),
            ("\\ri‸", Inline, Top(["\\rightarrow", "\\risingdotseq", "\\rightarrowtail"]), true),
            ("\\begin{aligned} a \\end‸", Inline, Texts(&["\\end{aligned}"]), true),
            ("\\begin{‸", Inline, Top(["aligned", "pmatrix", "cases"]), false),
            ("\\begin{p‸", Inline, All(&["pmatrix", "pmatrix*"]), true),
            ("\\begin{al‸", Display, Top(["aligned", "align", "align*"]), true),
            ("\\begin{aligned} a \\end{‸", Inline, Texts(&["aligned}"]), true),
            ("\\left ‸", Inline, Top(["(", "[", "\\{"]), false),
            ("a_‸", Inline, Texts(&["{}"]), false),
            ("\\left‸ x \\right)", Inline, Texts(&["\\left(", "\\left[", "\\left\\{", "\\left|"]), true),
            ("\\begin{al‸ x \\end{aligned}", Inline, Texts(&["aligned}"]), true),
            ("\\beg‸ x \\end{aligned}", Inline, Texts(&["\\begin{aligned}"]), true),
            ("\\pma‸ a & b \\end{pmatrix}", Inline, Texts(&["\\begin{pmatrix}"]), true),
            ("\\su‸\\limits_{i}", Inline, First("\\sum", &[]), true),
            ("\\begin{aligned} a \\e‸", Inline, Top(["\\exp", "\\epsilon", "\\exists"]), true),
            ("\\left( \\r‸", Inline, Top(["\\right", "\\rangle", "\\rightarrow"]), true),
            ("x^‸2", Inline, All(&[]), false),
            ("\\\\sq‸", Inline, All(&[]), false),
            ("\\unknowncommand‸", Inline, All(&[]), false),
        ]
    }

    #[test]
    fn every_row_of_table_9_2() {
        let engine = plain();
        let mut failures = Vec::new();
        for (marked, mode, row, preselect) in table() {
            let mut asked = request(marked).with_mode(mode);
            if marked == "\\R‸" {
                asked = asked.with_macros(vec![Macro::new("\\RR", "\\mathbb{R}")]);
            }
            let response = respond(&engine, &asked);
            let (labels, texts) = (labels(&response), texts(&response));
            let top = &labels[..labels.len().min(3)];
            let holds = match row {
                Row::Top(expected) => top == expected,
                Row::All(expected) => labels == expected,
                Row::Texts(expected) => texts == expected,
                Row::First(first, next) => {
                    texts.first() == Some(&first)
                        && top.get(1..).is_some_and(|t| t.starts_with(next))
                }
            };
            if !holds || response.preselect != preselect {
                let preselected = response.preselect;
                failures.push(format!("{marked}: {labels:?} {texts:?} {preselected}"));
            }
        }
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }

    #[track_caller]
    fn assert_texts(marked: &str, expected: &[&str]) {
        for mode in [MathMode::Inline, MathMode::Display] {
            let response = respond(&plain(), &request(marked).with_mode(mode));
            assert_eq!(texts(&response), expected, "{marked} {mode:?}");
        }
    }

    #[test]
    fn no_environment_where_its_word_is_refused() {
        for marked in [
            r"\text{\begin{m‸",
            r"\text{\begin{‸}}",
            r"x^\begin{m‸",
            r"x^\begin{‸}",
            r"x^\end{‸",
        ] {
            assert_texts(marked, &[]);
        }
    }

    #[test]
    fn an_error_in_the_body_does_not_repeat_the_closer() {
        for body in [r"\foo", "x^", r"\al"] {
            let aligned = format!(r"\begin{{al‸ {body} \end{{aligned}}");
            assert_texts(&aligned, &["aligned}"]);
            let beg = format!(r"\beg‸ {body} \end{{aligned}}");
            assert_texts(&beg, &[r"\begin{aligned}"]);
            let pma = format!(r"\pma‸ {body} \end{{pmatrix}}");
            assert_texts(&pma, &[r"\begin{pmatrix}"]);
            for typed in [r"\lef‸", r"\left‸"] {
                let response = ask(&format!(r"{typed} {body} \right)"));
                let found = texts(&response);
                assert_eq!(found.first(), Some(&r"\left("), "{typed} {body}");
                assert!(!found.iter().any(|t| t.contains(r"\right)")), "{found:?}");
            }
        }
        // The closer is that of the outer construct.
        let outer = ask(r"\left( \lef‸ \foo \right)");
        assert_eq!(texts(&outer).first(), Some(&r"\left(\right)"));
    }

    #[test]
    fn a_broken_body_keeps_the_rule_for_the_word_that_opens() {
        for body in ["x", r"\foo", "x^"] {
            assert_texts(&format!(r"\le‸ft( {body} \right)"), &[]);
            assert_texts(&format!(r"\beg‸in{{aligned}} {body} \end{{aligned}}"), &[]);
        }
    }

    #[test]
    fn a_closer_outside_the_group_is_not_the_words() {
        // The typed `\left` cannot be closed by the `\right` outside its
        // braces, so its pair is offered.
        let response = ask(r"\left( {d\left‸ } \right)");
        assert_eq!(texts(&response).first(), Some(&r"\left(\right)"));
    }

    #[test]
    fn a_following_limits_is_still_taken() {
        // `KaTeX`: "Limit controls must follow a math operator".
        for marked in [
            r"\su‸m\limits_{i}",
            r"\su‸\limits_{i}",
            r"\int‸\limits",
            r"\s‸um\nolimits_i",
            r"\m‸athop{X}\limits^2",
        ] {
            let response = ask(marked);
            for text in texts(&response) {
                assert!(
                    !["subset", "intercal", "sqrt", "sigma", "math"]
                        .iter()
                        .any(|no| text.contains(no)),
                    "{marked} {text}"
                );
            }
        }
        assert_eq!(texts(&ask(r"\su‸\limits_{i}")).first(), Some(&r"\sum"));
        // A group that was never an operator's does not suppress the word.
        assert_eq!(texts(&ask(r"\al‸ {x}\limits")).first(), Some(&r"\alpha"));
    }

    #[test]
    fn a_word_that_closes_is_written_again() {
        assert_texts(r"\begin{aligned} a \en‸d{aligned}", &[]);
        assert_texts(r"\left( x \rig‸ht) y", &[]);
        assert_texts(r"\begingroup a \endg‸roup", &[]);
    }

    #[test]
    fn a_lone_backslash_does_not_split_a_brace_without_a_partner() {
        assert_texts(r"x \‸} y", &[]);
        assert_texts(r"x \‸{ y", &[]);
        // Here the brace closes a group, or opens an argument.
        for marked in [r"{x \‸}", r"\frac{\‸}{}", r"\‸{x}"] {
            assert!(!texts(&ask(marked)).is_empty(), "{marked}");
        }
    }

    #[test]
    fn closers_stand_in_their_own_slot() {
        assert_eq!(
            close(&ask("\\begin{aligned} a \\e‸")),
            Some("\\end{aligned}")
        );
        assert_eq!(close(&ask("\\left( \\r‸")), Some("\\right)"));
        // Not listed for a lone `\`, one letter, or no word.
        for (marked, closer) in [("\\begin{aligned} a \\‸", "\\end{aligned}"), ("{a ‸", "}")] {
            let response = ask(marked);
            assert_eq!(close(&response), Some(closer), "{marked}");
            assert!(
                response
                    .candidates
                    .iter()
                    .all(|c| c.kind != CandidateKind::Closer)
            );
        }
        let invoked = request("{a ‸").with_trigger(TriggerKind::Invoked);
        let response = respond(&plain(), &invoked);
        assert_eq!(texts(&response), ["}"]);
        assert_eq!(close(&response), Some("}"));
        // It takes no place of the list, and is there when the list is empty.
        let asked = request("\\left( x \\ri‸");
        let none = respond(&plain(), &asked.clone().with_max_candidates(0));
        assert!(none.candidates.is_empty() && none.is_incomplete && !none.preselect);
        assert_eq!(close(&none), Some("\\right)"));
        let one = respond(&plain(), &asked.with_max_candidates(1));
        assert_eq!(texts(&one), ["\\right)"]);
        assert_eq!(close(&one), Some("\\right)"));
        let one = respond(&plain(), &request("{x_‸").with_max_candidates(1));
        assert_eq!((texts(&one), close(&one)), (vec!["{}"], None));
        // A listed closer counts.
        let two = respond(&plain(), &request("\\left( x \\ri‸").with_max_candidates(2));
        assert_eq!(texts(&two), ["\\right)", "\\right"]);
        assert!(two.is_incomplete);
    }

    #[test]
    fn a_list_says_whether_more_fit() {
        assert!(ask("\\al‸").is_incomplete);
        assert!(!ask("\\df‸").is_incomplete);
        assert!(!ask("x + ‸").is_incomplete);
        assert!(!ask("\\begin{p‸").is_incomplete);
        assert_eq!(ask("\\beg‸").candidates.len(), 5);
    }

    #[test]
    fn a_word_typed_in_full_is_kept_when_more_match_than_fit() {
        let one = respond(&plain(), &request("\\in‸").with_max_candidates(1));
        assert_eq!(texts(&one), ["\\in"]);
        assert!(one.is_incomplete);
        // When it is the only match, it changes nothing and is dropped.
        let only = respond(&plain(), &request("\\infty‸"));
        assert_eq!(texts(&only), Vec::<&str>::new());
        assert!(!only.is_incomplete);
    }

    /// Most names are refused at their first word in text, and are set aside
    /// before the list is filled. Those still count as left untried.
    #[test]
    fn a_word_typed_in_full_is_kept_when_only_names_set_aside_remain() {
        for marked in ["\\text{\\j‸", "\\text{\\j‸}"] {
            let one = respond(&plain(), &request(marked).with_max_candidates(1));
            assert_eq!(texts(&one), ["\\j"], "{marked}");
            assert!(one.is_incomplete, "{marked}");
        }
    }

    #[test]
    fn a_single_candidate_that_changes_nothing_is_dropped() {
        // `\dfrac{}{}` changes it; `\end{aligned}`'s name is all there is.
        assert_eq!(texts(&ask("\\dfrac‸")), ["\\dfrac{}{}"]);
        let response = ask("\\begin{aligned} a \\end{aligned}‸");
        assert_eq!(labels(&response), [""; 0]);
        let response = ask("\\begin{aligned} a \\end{aligned‸}");
        assert!(
            response.candidates.is_empty() && !response.preselect,
            "{response:?}"
        );
    }

    #[test]
    fn the_gate_gives_an_empty_response() {
        let engine = plain();
        for marked in [
            "% \\al‸",
            "\\verb|\\al‸",
            "\\url{\\al‸",
            "\\color{re‸",
            "\\kern1‸",
            "\\char6‸",
            "\\def\\al‸{",
        ] {
            let asked = request(marked);
            let response = respond(&engine, &asked);
            let at = asked.selection;
            assert!(
                response.candidates.is_empty() && response.close.is_none(),
                "{marked}"
            );
            assert!(!response.preselect && !response.is_incomplete, "{marked}");
            if marked != "\\def\\al‸{" {
                assert_eq!(response.replace, at, "{marked}");
            }
            assert!(
                engine.context(&asked).is_ok_and(|c| c.is_none()),
                "{marked}"
            );
        }
        // Offsets past the end are clamped, and a reversed selection swapped.
        let asked = CompletionRequest::new("% a\u{1d465}", 0)
            .with_encoding(PositionEncoding::Utf16)
            .with_selection(span(99, 4));
        assert_eq!(respond(&engine, &asked).replace, span(3, 5));
    }

    /// A provider that proposes what it is told to.
    struct Stub(Vec<Proposal>);

    impl CandidateProvider for Stub {
        fn propose(&self, _: &CompletionContext<'_>, out: &mut Vec<Proposal>) {
            out.extend(self.0.iter().cloned());
        }
    }

    fn proposal(start: usize, end: usize, new_text: &str, source: CandidateSource) -> Proposal {
        Proposal::new(span(start, end), new_text, source)
    }

    fn with(proposals: Vec<Proposal>) -> Engine {
        plain().with_provider(Box::new(Stub(proposals)))
    }

    #[test]
    fn proposals_are_judged_as_section_8_1_says() {
        use CandidateSource::{Memory, Model, Other};
        let asked = request("x \\al‸").with_max_candidates(99);
        let cases = [
            (proposal(2, 5, "\\alpha + 1", Model), true),
            (proposal(5, 5, "pha", Model), true),
            (proposal(2, 5, "\\beta x", Other), true),
            // Not an extension of what was typed.
            (proposal(2, 5, "\\beta y", Memory), false),
            (proposal(2, 5, "\\beta z", Model), false),
            // Starts before the range, ends before the cursor, past the end.
            (proposal(0, 5, "y", Other), false),
            (proposal(2, 4, "\\alq", Other), false),
            (proposal(2, 9, "\\alpha", Other), false),
            // Refused by the grammar, blocked, denied to a model.
            (proposal(2, 5, "\\alnothing", Other), false),
            (proposal(2, 5, "\\alpha}", Other), false),
            (proposal(5, 5, "pha\\url{a}", Model), false),
            (
                proposal(2, 5, "\\alpha{}", Other)
                    .with_tab_stops(vec![TabStop::new(1, span(9, 9))]),
                false,
            ),
        ];
        for (proposed, accepted) in cases {
            let engine = with(vec![proposed.clone()]);
            let response = respond(&engine, &asked);
            let offered = response
                .candidates
                .iter()
                .any(|c| c.edit.new_text == proposed.new_text && c.edit.range == proposed.replace);
            assert_eq!(offered, accepted, "{proposed:?}");
            // The host's own go the same way.
            let extra = plain().complete_with(&asked, vec![proposed]);
            assert_eq!(extra.unwrap_or_else(|e| panic!("{e}")), response);
        }
    }

    #[test]
    fn a_proposal_takes_its_score_and_fields() {
        let made = proposal(0, 3, "\\alpha + \\beta", CandidateSource::Model)
            .with_kind(CandidateKind::Formula)
            .with_confidence(1.0)
            .with_detail("guess")
            .with_data("7")
            .with_tab_stops(vec![TabStop::new(1, span(14, 14))]);
        let response = respond(&with(vec![made]), &request("\\al‸"));
        let first = &response.candidates[0];
        assert_eq!(first.label, "\\alpha + \\beta");
        assert_eq!(first.filter_text, "\\alpha + \\beta");
        assert_eq!(first.kind, CandidateKind::Formula);
        assert_eq!(first.source, CandidateSource::Model);
        assert!((first.score - 0.93).abs() < 1e-6);
        assert_eq!(
            (first.detail.as_str(), first.data.as_deref()),
            ("guess", Some("7"))
        );
        assert_eq!(first.tab_stops, [TabStop::new(1, span(14, 14))]);
        assert!(response.preselect);
        let nan = proposal(0, 3, "\\alpha x", CandidateSource::Other)
            .with_confidence(f32::NAN)
            .with_label("mine");
        let asked = request("\\al‸").with_max_candidates(99);
        let response = respond(&with(vec![nan]), &asked);
        let found = response.candidates.iter().find(|c| c.label == "mine");
        assert!(
            found.is_some_and(|c| (c.score - 0.55).abs() < 1e-6 && c.filter_text == "\\alpha x")
        );
    }

    #[test]
    fn equal_edits_are_merged() {
        let built_in = ask("\\al‸").candidates.remove(0);
        let alpha = proposal(0, 3, "\\alpha", CandidateSource::Model).with_data("seen");
        // The higher score wins, and takes the other's data.
        for (confidence, source) in [
            (1.0, CandidateSource::Model),
            (0.0, CandidateSource::Catalog),
        ] {
            let engine = with(vec![alpha.clone().with_confidence(confidence)]);
            let response = respond(&engine, &request("\\al‸"));
            assert_eq!(texts(&response)[..2], ["\\alpha", "\\alef"]);
            let first = &response.candidates[0];
            assert_eq!(first.source, source);
            assert_eq!(first.data.as_deref(), Some("seen"));
        }
        // The same text on another range is another candidate.
        let rest = proposal(3, 3, "pha", CandidateSource::Model);
        let response = respond(&with(vec![rest.clone(), rest]), &request("\\al‸"));
        assert_eq!(texts(&response).iter().filter(|t| **t == "pha").count(), 1);

        // The built-in one wins a tie, and a closer stays one.
        let twin = |kind, source, score| Candidate {
            kind,
            source,
            score,
            ..built_in.clone()
        };
        let merged = merge(vec![
            twin(CandidateKind::Command, CandidateSource::Catalog, 0.5),
            twin(CandidateKind::Closer, CandidateSource::Structure, 0.5),
        ]);
        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].source, CandidateSource::Catalog);
        assert_eq!(merged[0].kind, CandidateKind::Closer);
        let other = Candidate {
            edit: TextEdit {
                range: span(0, 2),
                ..built_in.edit.clone()
            },
            ..built_in.clone()
        };
        assert_eq!(merge(vec![built_in.clone(), other]).len(), 2);
    }

    /// Cuts that leave a construct's closer after the cursor (section 15).
    #[test]
    fn a_closer_of_the_word_under_the_cursor_stays_matched() {
        for (marked, mode) in [
            ("\\le‸ft( x \\right)", MathMode::Inline),
            ("\\lef‸t( x \\right) + 1", MathMode::Inline),
            ("\\left‸( x \\right)", MathMode::Display),
            ("\\beg‸in{aligned} x \\end{aligned}", MathMode::Inline),
            ("\\be‸gin{pmatrix} a & b \\end{pmatrix}", MathMode::Display),
            ("\\begin{al‸igned} x \\end{aligned}", MathMode::Display),
            ("\\begingr‸oup x \\endgroup", MathMode::Inline),
            ("\\left( \\le‸ft( x \\right) \\right)", MathMode::Inline),
        ] {
            let asked = request(marked).with_mode(mode).with_max_candidates(99);
            let response = respond(&plain(), &asked);
            for candidate in response.candidates.iter().chain(&response.close) {
                let range = candidate.edit.range;
                let mut edited = asked.source.to_string();
                edited.replace_range(
                    range.start as usize..range.end as usize,
                    &candidate.edit.new_text,
                );
                let check = CheckRequest::new(edited.as_str()).with_mode(mode);
                let checked = plain().check(&check).unwrap_or_else(|e| panic!("{e}"));
                assert!(checked.is_valid(), "{marked}: {edited}");
            }
        }
        // What keeps it matched is still offered, and so is a model's.
        assert_eq!(texts(&ask("\\begin{al‸igned} x \\end{aligned}")), [""; 0]);
        assert_eq!(texts(&ask("\\begin{al‸ x \\end{aligned}")), ["aligned}"]);
        let le = proposal(0, 5, "\\le", CandidateSource::Other);
        let response = respond(&with(vec![le]), &request("\\le‸ft( x \\right)"));
        assert!(!texts(&response).contains(&"\\le"), "{response:?}");
        // With no closer, or another construct's, nothing is dropped.
        assert_eq!(texts(&ask("\\le‸ft( x"))[0], "\\le");
        let open = ask("\\begin{matri‸x} x");
        assert!(
            texts(&open).iter().any(|t| t.starts_with("matrix*}")),
            "{open:?}"
        );
    }

    /// The bytes of `response`'s ranges and stops, given in `encoding`.
    fn in_bytes(
        source: &str,
        encoding: PositionEncoding,
        mut response: CompletionResponse,
    ) -> CompletionResponse {
        let back = |text: &str, range: &mut Span| {
            let byte = |offset: u32| encoding.to_byte(text, offset as usize);
            let converted = span(byte(range.start), byte(range.end));
            // A boundary comes back to itself.
            let unit = |byte: u32| encoding.from_byte(text, byte as usize);
            assert_eq!(span(unit(converted.start), unit(converted.end)), *range);
            *range = converted;
        };
        back(source, &mut response.replace);
        for candidate in response.candidates.iter_mut().chain(&mut response.close) {
            back(source, &mut candidate.edit.range);
            for stop in &mut candidate.tab_stops {
                back(&candidate.edit.new_text, &mut stop.range);
            }
        }
        response
    }

    #[test]
    fn positions_are_in_the_encoding_of_the_request() {
        // Characters of 2 and 4 bytes, and of 1 and 2 UTF-16 units, on both
        // sides of the cursor.
        let sources = [
            "\\text{é𝑥} \\al‸ 𝑦 é",
            "\\text{𝑥𝑦}\\left( 𝑧 \\ri‸ \\text{é}",
            "\\text{𝑥} \\‸",
            "{\\text{𝑥}‸𝑦",
            "\\text{𝑥} \\frac{‸é𝑦‸}{𝑧}",
            "\\text{𝑥} ^‸",
            "\\begin{matrix} 𝑥 \\end{‸} é",
        ];
        // A model's text with characters before its stop.
        let engine = || {
            let made = proposal(0, 0, "\\text{é𝑥}{}", CandidateSource::Other)
                .with_tab_stops(vec![TabStop::new(1, span(13, 13))]);
            plain().with_provider(Box::new(Stub(vec![made])))
        };
        let insert = |at: usize| {
            proposal(at, at, "\\text{é𝑥}{}", CandidateSource::Other)
                .with_confidence(1.0)
                .with_tab_stops(vec![
                    TabStop::new(1, span(14, 14)),
                    TabStop::new(2, span(8, 12)),
                ])
        };
        for marked in sources {
            let bytes = request(marked).with_trigger(TriggerKind::Invoked);
            let source = bytes.source.to_string();
            let extra = vec![insert(bytes.selection.end as usize)];
            let utf16 = |byte: u32| PositionEncoding::Utf16.from_byte(&source, byte as usize);
            let units = bytes
                .clone()
                .with_encoding(PositionEncoding::Utf16)
                .with_selection(span(
                    utf16(bytes.selection.start),
                    utf16(bytes.selection.end),
                ));
            let in_utf8 = engine()
                .complete_with(&bytes, extra.clone())
                .unwrap_or_else(|e| panic!("{e}"));
            let in_utf16 = engine()
                .complete_with(&units, extra)
                .unwrap_or_else(|e| panic!("{e}"));
            assert!(!in_utf8.candidates.is_empty(), "{marked}");
            assert_ne!(in_utf8.replace, in_utf16.replace, "{marked}");
            let again = in_bytes(&source, PositionEncoding::Utf16, in_utf16);
            assert_eq!(again, in_utf8, "{marked}");
        }
        let response = respond(
            &plain(),
            &CompletionRequest::new("𝑥 \\al", 6).with_encoding(PositionEncoding::Utf16),
        );
        assert_eq!(response.replace, span(3, 6));
        assert_eq!(response.candidates[0].edit.range, span(3, 6));
        let inserted = plain()
            .complete_with(
                &CompletionRequest::new("", 0).with_encoding(PositionEncoding::Utf16),
                vec![insert(0)],
            )
            .unwrap_or_else(|e| panic!("{e}"));
        let stops: Vec<Span> = inserted.candidates[0]
            .tab_stops
            .iter()
            .map(|s| s.range)
            .collect();
        assert_eq!(stops, [span(11, 11), span(7, 9)]);
    }

    #[test]
    fn context_is_what_the_providers_get() {
        let engine = plain();
        let asked = request("x + \\al‸pha").with_mode(MathMode::Display);
        let owned = engine.context(&asked).unwrap_or_else(|e| panic!("{e}"));
        let owned = owned.unwrap_or_else(|| panic!("open"));
        let view = owned.view();
        assert_eq!(view.source, "x + \\alpha");
        assert_eq!((view.cursor, view.selection), (7, span(7, 7)));
        assert_eq!(view.replace, span(4, 10));
        assert_eq!(view.kind, ContextKind::Command { prefix: "\\al" });
        assert_eq!((view.mode, view.max_candidates), (MathMode::Display, 5));
        // Plain letters open nothing; a provider is still asked.
        let ghost = proposal(1, 1, " + 1", CandidateSource::Model);
        assert_eq!(
            texts(&respond(&with(vec![ghost]), &request("x‸"))),
            [" + 1"]
        );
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
        let engine = plain();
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
        let engine = plain();
        let source = "\\begin{align}a\\end{align}";
        for (mode, valid) in [(MathMode::Inline, false), (MathMode::Display, true)] {
            let checked = engine.grammar(mode).check(source, PositionEncoding::Utf8);
            assert_eq!(checked.is_valid(), valid);
        }
    }

    #[cfg(feature = "serde")]
    #[test]
    fn a_json_request_gets_a_json_response() {
        let request: CompletionRequest<'_> = serde_json::from_str(
            r#"{"source":"\\sq","selection":{"start":3,"end":3},"encoding":"utf16"}"#,
        )
        .unwrap_or_else(|e| panic!("{e}"));
        let response = respond(&plain(), &request);
        let json = serde_json::to_string(&response).unwrap_or_else(|e| panic!("{e}"));
        for part in [
            r#""replace":{"start":0,"end":3}"#,
            r#""preselect":true"#,
            r#""isIncomplete":true"#,
            r#""close":null"#,
            r#""label":"\\sqrt","filterText":"\\sqrt","kind":"snippet","source":"catalog""#,
            r#""edit":{"range":{"start":0,"end":3},"newText":"\\sqrt{}"}"#,
            r#""tabStops":[{"index":1,"range":{"start":6,"end":6}}]"#,
        ] {
            assert!(json.contains(part), "{part}: {json}");
        }
        let again: CompletionResponse =
            serde_json::from_str(&json).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(again, response);
    }
}
