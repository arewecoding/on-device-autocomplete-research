//! The 22 cases of `packages/katex-completion-core/src/engine.test.ts`, through
//! the public API of the engine (design section 13.1).
//!
//! Each test has the name of its `it` case. Where an expectation differs, the
//! comment above the test starts with "Changed" and says why. Where the
//! TypeScript fixture's selection started after the backslash, the range here
//! includes it: applied as written, `\sq` would become `\\sqrt`.

use katex_catalog::Tier;
use katex_complete::{
    Candidate, CandidateKind, CandidateProvider, CandidateSource, CompletionContext,
    CompletionRequest, CompletionResponse, Engine, EngineConfig, Proposal, Span,
};

fn engine() -> Engine {
    Engine::new(EngineConfig::default()).unwrap_or_else(|e| panic!("{e}"))
}

fn span(start: usize, end: usize) -> Span {
    let offset = |n| u32::try_from(n).unwrap_or_else(|e| panic!("{e}"));
    Span {
        start: offset(start),
        end: offset(end),
    }
}

fn respond(engine: &Engine, request: &CompletionRequest<'_>) -> CompletionResponse {
    engine.complete(request).unwrap_or_else(|e| panic!("{e}"))
}

fn at_end(source: &str) -> CompletionResponse {
    respond(&engine(), &CompletionRequest::new(source, source.len()))
}

fn selected(source: &str, start: usize, end: usize) -> CompletionResponse {
    let request = CompletionRequest::new(source, end).with_selection(span(start, end));
    respond(&engine(), &request)
}

fn texts(response: &CompletionResponse) -> Vec<&str> {
    response
        .candidates
        .iter()
        .map(|c| c.edit.new_text.as_str())
        .collect()
}

#[track_caller]
fn first(response: &CompletionResponse) -> &Candidate {
    response
        .candidates
        .first()
        .unwrap_or_else(|| panic!("no candidate"))
}

#[track_caller]
fn candidate<'a>(response: &'a CompletionResponse, text: &str) -> &'a Candidate {
    response
        .candidates
        .iter()
        .find(|c| c.edit.new_text == text)
        .unwrap_or_else(|| panic!("{text} is not in {:?}", texts(response)))
}

/// The start of each tab stop, which is where the TypeScript snippet has it.
fn stops(candidate: &Candidate) -> Vec<u32> {
    candidate.tab_stops.iter().map(|s| s.range.start).collect()
}

#[test]
fn completes_a_command_prefix_with_a_valid_deterministic_candidate() {
    // The fixture `command-prefix`, with its range corrected from 1..3.
    let response = selected("\\sq", 0, 3);
    let best = first(&response);
    assert_eq!(best.edit.new_text, "\\sqrt{}");
    assert_eq!(best.edit.range, span(0, 3));
    assert_eq!(best.kind, CandidateKind::Snippet);
}

#[test]
fn replaces_the_leading_backslash_when_completing_at_a_zero_width_cursor() {
    let response = at_end("\\sq");
    assert_eq!(first(&response).edit.range, span(0, 3));
    assert_eq!(first(&response).edit.new_text, "\\sqrt{}");
}

#[test]
fn suggests_katex_commands_from_the_generated_catalog() {
    let response = at_end("\\df");
    assert_eq!(first(&response).edit.new_text, "\\dfrac{}{}");
    assert_eq!(stops(first(&response)), [7, 9]);
}

// Changed: the fifth candidate is `\subset`, not `\Sigma`. A name that differs
// in case ranks below every name whose case matches (E9, section 9).
#[test]
fn ranks_curated_commands_above_generated_ones_for_the_same_prefix() {
    let response = at_end("\\s");
    assert_eq!(
        texts(&response),
        ["\\sqrt{}", "\\sum_{}^{}", "\\sin", "\\sigma", "\\subset"]
    );
    for found in &response.candidates {
        let command = katex_catalog::command(&found.label);
        let tier = command.and_then(|c| c.completion).map(|c| c.tier);
        assert_eq!(tier, Some(Tier::Core), "{}", found.label);
    }
}

#[test]
fn ranks_a_command_typed_out_in_full_above_longer_commands() {
    assert_eq!(first(&at_end("x \\in \\R")).edit.new_text, "\\R");
    assert_eq!(first(&at_end("\\le")).edit.new_text, "\\le");
}

// Changed: `\ae` is listed second, not `\AA`. `\AA` differs in case from the
// typed word, so it ranks below `\ae` (E9, section 9). The closer `}` takes
// no list slot.
#[test]
fn keeps_valid_lower_ranked_candidates_when_higher_ranked_ones_fail_validation() {
    let request = CompletionRequest::new("\\text{\\a", 8).with_max_candidates(2);
    let response = respond(&engine(), &request);
    assert_eq!(texts(&response), ["\\aa", "\\ae"]);
    // Nor the `close` slot: a partial word is there that is not its command.
    assert_eq!(response.close, None);
}

#[test]
fn emits_a_structural_snippet_for_fraction_commands() {
    // The fixture `structural-snippet`, with its range corrected from 1..5.
    let response = selected("\\frac", 0, 5);
    let fraction = candidate(&response, "\\frac{}{}");
    assert_eq!(stops(fraction), [6, 8]);
}

#[test]
fn wraps_explicit_selections_with_a_deterministic_safe_candidate() {
    // The fixture `selection-replacement`.
    let response = selected("x+y", 0, 3);
    assert_eq!(first(&response).edit.new_text, "(x+y)");
}

#[test]
fn abstains_on_unsupported_unknown_commands() {
    // The fixture `abstention`, with its range corrected from 1..15.
    let response = selected("\\unknowncommand", 0, 15);
    assert!(response.candidates.is_empty(), "{:?}", texts(&response));
}

#[test]
fn validates_emitted_candidates_against_the_full_hypothetical_formula() {
    // The selection starts after the `\`, and the edit takes it in.
    let response = selected("\\sin + \\sq", 8, 10);
    assert_eq!(first(&response).edit.range, span(7, 10));
    assert_eq!(first(&response).edit.new_text, "\\sqrt{}");
}

// Changed: the candidate inserts `{}` at 2..2 and does not write `_{}` over the
// `_` that is there: built-in candidates replace only what is being typed (6.3).
#[test]
fn creates_pending_script_snippets_for_a_missing_script_argument() {
    let response = at_end("a_");
    assert_eq!(first(&response).edit.new_text, "{}");
    assert_eq!(first(&response).edit.range, span(2, 2));
}

#[test]
fn returns_multiple_prefix_matches_for_short_ambiguous_commands() {
    let request = CompletionRequest::new("\\e", 2).with_max_candidates(8);
    let response = respond(&engine(), &request);
    assert!(response.candidates.len() > 1);
    candidate(&response, "\\epsilon");
    candidate(&response, "\\eta");
}

#[test]
fn completes_commands_inside_unclosed_outer_braces() {
    let response = at_end("\\frac{\\sq");
    assert_eq!(first(&response).edit.range, span(6, 9));
    assert_eq!(first(&response).edit.new_text, "\\sqrt{}");
}

/// A provider that proposes one text for the replaced range, whatever is typed.
struct Stored(&'static str);

impl CandidateProvider for Stored {
    fn propose(&self, context: &CompletionContext<'_>, out: &mut Vec<Proposal>) {
        out.push(
            Proposal::new(context.replace, self.0, CandidateSource::Memory).with_confidence(0.8),
        );
    }
}

// Changed: the memory store and retriever are M8, so a stub provider stands for
// them. Its candidate follows `\mathcal`, which is typed in full and so ranks
// above any proposal (section 9).
#[test]
fn surfaces_validated_memory_backed_candidates() {
    let engine = engine().with_provider(Box::new(Stored("\\mathcal{L}_{total}")));
    let response = respond(&engine, &CompletionRequest::new("\\mathcal", 8));
    assert_eq!(first(&response).label, "\\mathcal");
    let memory = candidate(&response, "\\mathcal{L}_{total}");
    assert_eq!(memory.source, CandidateSource::Memory);
}

#[test]
fn normalizes_the_replacement_range_of_a_non_empty_selection() {
    let response = selected("\\sq", 1, 3);
    assert_eq!(candidate(&response, "\\sqrt{}").edit.range, span(0, 3));
}

#[test]
fn does_not_take_a_double_backslash_as_a_command_prefix() {
    let response = at_end("\\\\sq");
    assert!(!texts(&response).contains(&"\\sqrt{}"));
}

#[test]
fn does_not_take_a_row_break_in_a_matrix_as_the_prefix_of_beta() {
    let response = at_end("\\begin{matrix} a \\\\b");
    assert!(!texts(&response).contains(&"\\beta"));
}

#[test]
fn preserves_the_row_break_before_an_odd_backslash_prefix() {
    let response = at_end("\\\\\\sq");
    assert_eq!(candidate(&response, "\\sqrt{}").edit.range, span(2, 5));
}

// Changed, in this case and the next two: `\alpha` is first, not merely listed.
// It is the only core name with the prefix (section 9.2).
#[test]
fn completes_inside_nested_multi_argument_commands() {
    let response = at_end("\\frac{\\sqrt{\\al");
    assert_eq!(first(&response).edit.new_text, "\\alpha");
    assert_eq!(first(&response).edit.range, span(12, 15));
}

// Changed: see above.
#[test]
fn completes_inside_unclosed_environments() {
    let response = at_end("{ \\begin{matrix} a & \\al");
    assert_eq!(first(&response).edit.new_text, "\\alpha");
    assert_eq!(first(&response).edit.range, span(21, 24));
}

// Changed: see above.
#[test]
fn completes_inside_nested_command_argument_contexts() {
    let response = at_end("\\sqrt{\\frac{\\al");
    assert_eq!(first(&response).edit.new_text, "\\alpha");
    assert_eq!(first(&response).edit.range, span(12, 15));
}

// Changed: a stub provider stands for the mock retriever. It returns `\alpha`
// with no prefix evidence, and the engine drops a memory proposal that does not
// start with the typed text (section 8.1).
#[test]
fn abstains_on_memory_candidates_without_prefix_evidence() {
    let engine = engine().with_provider(Box::new(Stored("\\alpha")));
    let response = respond(&engine, &CompletionRequest::new("\\unknowncommand", 15));
    assert!(response.candidates.is_empty(), "{:?}", texts(&response));
}
