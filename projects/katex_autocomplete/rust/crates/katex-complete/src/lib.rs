#![doc = include_str!("../README.md")]

mod engine;
pub mod grammar;
#[cfg(feature = "host")]
pub mod host;
mod lexer;
mod position;
mod token;

pub use engine::{
    AnalyzeRequest, Candidate, CandidateKind, CandidateProvider, CandidateSource, CheckRequest,
    CompletionContext, CompletionRequest, CompletionResponse, ContextKind, Engine, EngineConfig,
    Proposal, RequestContext, TabStop, TextEdit, TriggerKind,
};
pub use grammar::checker::{CheckOptions, CheckResult, check};
pub use grammar::{
    Analysis, AnalysisReport, Definitions, Diagnostic, ErrorKind, Grammar, GrammarOptions,
    GrammarState, Macro, MacroError, Strictness,
};
pub use katex_catalog::KATEX_VERSION;
pub use lexer::next_token;
pub use position::PositionEncoding;
pub use token::{CmdId, Span, Terminal, Token, TokenKind};

/// Whether the source is inline math (`$...$`) or a display block.
///
/// Display mode allows display-only environments such as `align` and
/// `equation`; newlines are whitespace in both modes, as in KaTeX.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "camelCase")
)]
pub enum MathMode {
    /// Math inside running text.
    #[default]
    Inline,
    /// A standalone math block.
    Display,
}
