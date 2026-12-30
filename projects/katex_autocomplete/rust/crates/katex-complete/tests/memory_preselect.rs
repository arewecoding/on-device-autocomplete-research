//! A candidate from memory is never preselected, and nothing else changes
//! because of its source (memory design, decision M10).

use katex_complete::{
    CandidateProvider, CandidateSource, CompletionContext, CompletionRequest, CompletionResponse,
    Engine, EngineConfig, Proposal,
};

/// Proposes one text over the replaced range.
struct Stub {
    text: &'static str,
    source: CandidateSource,
    confidence: f32,
}

impl CandidateProvider for Stub {
    fn propose(&self, context: &CompletionContext<'_>, out: &mut Vec<Proposal>) {
        out.push(
            Proposal::new(context.replace, self.text, self.source).with_confidence(self.confidence),
        );
    }
}

/// The response at the end of `source`, with the stub's proposal.
fn ask(
    source: &str,
    text: &'static str,
    by: CandidateSource,
    confidence: f32,
) -> CompletionResponse {
    let stub = Stub {
        text,
        source: by,
        confidence,
    };
    Engine::new(EngineConfig::default())
        .unwrap_or_else(|e| panic!("{e}"))
        .with_provider(Box::new(stub))
        .complete(&CompletionRequest::new(source, source.len()))
        .unwrap_or_else(|e| panic!("{e}"))
}

/// A command, a delimiter and an environment name: the contexts that preselect.
const FIRST: [(&str, &str); 3] = [
    ("\\al", "\\alpha + \\beta"),
    ("\\big\\lm", "\\lmoustache x"),
    ("\\begin{al", "aligned} x"),
];

#[test]
fn a_memory_candidate_ranked_first_is_not_preselected() {
    for (source, text) in FIRST {
        let other = ask(source, text, CandidateSource::Other, 1.0);
        let mut memory = ask(source, text, CandidateSource::Memory, 1.0);
        assert_eq!(memory.candidates[0].edit.new_text, text, "{source}");
        assert_eq!(memory.candidates[0].source, CandidateSource::Memory);
        assert!(other.preselect, "{source}");
        assert!(!memory.preselect, "{source}");

        // Put back the two things that may differ.
        memory.candidates[0].source = CandidateSource::Other;
        memory.preselect = true;
        assert_eq!(memory, other, "{source}");
    }
}

#[test]
fn a_memory_candidate_ranked_lower_leaves_the_first_preselected() {
    let response = ask("\\al", "\\alpha + \\beta", CandidateSource::Memory, 0.0);
    assert_eq!(response.candidates[0].edit.new_text, "\\alpha");
    assert!(
        response.candidates[1..]
            .iter()
            .any(|c| c.source == CandidateSource::Memory)
    );
    assert!(response.preselect);
}

/// The merged candidate of a tied text takes the source of the higher score.
#[test]
fn memory_that_outranks_the_same_built_in_text_is_not_preselected() {
    let response = ask("\\al", "\\alpha", CandidateSource::Memory, 1.0);
    assert_eq!(response.candidates[0].edit.new_text, "\\alpha");
    assert_eq!(response.candidates[0].source, CandidateSource::Memory);
    assert!(!response.preselect);
}

/// Through `complete_with`, with a limit that leaves only the extra proposal.
#[test]
fn memory_left_alone_by_the_limit_is_not_preselected() {
    let engine = Engine::new(EngineConfig::default()).unwrap_or_else(|e| panic!("{e}"));
    let request = CompletionRequest::new("\\al", 3).with_max_candidates(1);
    let replace = engine
        .complete(&request)
        .unwrap_or_else(|e| panic!("{e}"))
        .replace;
    for (by, preselect) in [
        (CandidateSource::Other, true),
        (CandidateSource::Memory, false),
    ] {
        let extra = Proposal::new(replace, "\\alpha + \\beta", by).with_confidence(1.0);
        let response = engine
            .complete_with(&request, vec![extra])
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(response.candidates.len(), 1);
        assert_eq!(response.candidates[0].source, by);
        assert_eq!(response.preselect, preselect);
    }
}
