// Kept by hand. It type-checks only while the types of the WASM package equal
// those of the plugin (docs/rust-wasm-design.md, section 7.3). The error types
// differ by design and are left out, as are the engine options, which the
// plugin takes in Rust.
import type * as Plugin from "../../guest-js/index";
import type * as Wasm from "../../../../../packages/katex-complete-wasm/src/types";

type Equals<A, B> =
  (<T>() => T extends A ? 1 : 2) extends <T>() => T extends B ? 1 : 2
    ? true
    : false;
type Assert<T extends true> = T;

export type Parity = [
  Assert<Equals<Plugin.Span, Wasm.Span>>,
  Assert<Equals<Plugin.PositionEncoding, Wasm.PositionEncoding>>,
  Assert<Equals<Plugin.MathMode, Wasm.MathMode>>,
  Assert<Equals<Plugin.TriggerKind, Wasm.TriggerKind>>,
  Assert<Equals<Plugin.Macro, Wasm.Macro>>,
  Assert<Equals<Plugin.CompleteRequest, Wasm.CompleteRequest>>,
  Assert<Equals<Plugin.AnalyzeRequest, Wasm.AnalyzeRequest>>,
  Assert<Equals<Plugin.CheckRequest, Wasm.CheckRequest>>,
  Assert<Equals<Plugin.CandidateKind, Wasm.CandidateKind>>,
  Assert<Equals<Plugin.CandidateSource, Wasm.CandidateSource>>,
  Assert<Equals<Plugin.TextEdit, Wasm.TextEdit>>,
  Assert<Equals<Plugin.TabStop, Wasm.TabStop>>,
  Assert<Equals<Plugin.Candidate, Wasm.Candidate>>,
  Assert<Equals<Plugin.CompletionResponse, Wasm.CompletionResponse>>,
  Assert<Equals<Plugin.ErrorKind, Wasm.ErrorKind>>,
  Assert<Equals<Plugin.Diagnostic, Wasm.Diagnostic>>,
  Assert<Equals<Plugin.Mode, Wasm.Mode>>,
  Assert<Equals<Plugin.OpenConstruct, Wasm.OpenConstruct>>,
  Assert<Equals<Plugin.CloserPiece, Wasm.CloserPiece>>,
  Assert<Equals<Plugin.Closers, Wasm.Closers>>,
  Assert<Equals<Plugin.AnalysisReport, Wasm.AnalysisReport>>,
  Assert<Equals<Plugin.CheckResult, Wasm.CheckResult>>,
];
