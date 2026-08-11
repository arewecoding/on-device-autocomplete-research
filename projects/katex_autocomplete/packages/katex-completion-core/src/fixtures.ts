import type {
  CompletionCandidate,
  CompletionResponse,
  ContractFixture,
  FormulaRecord,
  AnalysisState
} from "./contracts.js";

const makeCandidate = (candidate: CompletionCandidate): CompletionCandidate => candidate;

const memoryRecord: FormulaRecord = {
  id: "formula-note-1",
  kind: "formula",
  scope: {
    kind: "document",
    scopeId: "note-1"
  },
  source: "\\mathcal{L}=\\sum_{i=1}^{n} x_i",
  label: "loss definition",
  createdAt: "phase-0",
  updatedAt: "phase-0"
};

const makeResponse = (response: CompletionResponse): CompletionResponse => response;
const makeAnalysis = (
  analysis: Omit<
    AnalysisState,
    | "openGroups"
    | "environmentStack"
    | "mode"
    | "rowIndex"
    | "scannedWindow"
    | "truncated"
    | "inMathMode"
  > &
    Partial<Pick<AnalysisState, "openGroups" | "environmentStack" | "mode" | "rowIndex" | "scannedWindow" | "truncated" | "inMathMode">>
): AnalysisState => ({
  openGroups: [],
  environmentStack: [],
  mode: "math",
  rowIndex: 0,
  scannedWindow: {
    start: 0,
    end: analysis.sourceLength
  },
  truncated: false,
  inMathMode: true,
  ...analysis
});

export const CONTRACT_FIXTURES: readonly ContractFixture[] = [
  {
    id: "command-prefix",
    title: "Command completion stays within the active prefix range",
    request: {
      requestId: "req-command-prefix",
      documentVersion: 4,
      source: "\\sq",
      selection: {
        start: 1,
        end: 3
      },
      scope: {
        kind: "document",
        scopeId: "note-1"
      },
      maxCandidates: 5
    },
    analysis: makeAnalysis({
      replacementRange: {
        start: 1,
        end: 3
      },
      activeCommand: "\\sq",
      openGroupCount: 0,
      inMathMode: true,
      selectionLength: 2,
      sourceLength: 3
    }),
    response: makeResponse({
      requestId: "req-command-prefix",
      documentVersion: 4,
      selection: {
        start: 1,
        end: 3
      },
      diagnostics: [],
      candidates: [
        makeCandidate({
          id: "candidate-sqrt",
          label: "\\sqrt",
          kind: "command",
          source: "deterministic",
          score: 0.92,
          scoreEvidence: {
            prefixMatch: 1,
            commandExactness: 0.9
          },
          textEdit: {
            range: {
              start: 1,
              end: 3
            },
            newText: "\\sqrt"
          },
          detail: "Complete the supported KaTeX command"
        })
      ]
    })
  },
  {
    id: "structural-snippet",
    title: "Structural snippets can include placeholder positions",
    request: {
      requestId: "req-structural-snippet",
      documentVersion: 9,
      source: "\\frac",
      selection: {
        start: 1,
        end: 5
      },
      scope: {
        kind: "document",
        scopeId: "note-1"
      }
    },
    analysis: makeAnalysis({
      replacementRange: {
        start: 1,
        end: 5
      },
      activeCommand: "\\frac",
      openGroupCount: 0,
      inMathMode: true,
      selectionLength: 4,
      sourceLength: 5
    }),
    response: makeResponse({
      requestId: "req-structural-snippet",
      documentVersion: 9,
      selection: {
        start: 1,
        end: 5
      },
      diagnostics: [],
      candidates: [
        makeCandidate({
          id: "candidate-frac",
          label: "\\frac{}{}",
          kind: "snippet",
          source: "deterministic",
          score: 0.96,
          scoreEvidence: {
            prefixMatch: 1,
            signatureFit: 1
          },
          textEdit: {
            range: {
              start: 1,
              end: 5
            },
            newText: "\\frac{}{}"
          },
          snippet: {
            template: "\\frac{${1}}{${2}}",
            tabStops: [6, 11]
          },
          detail: "Insert a fraction template"
        })
      ]
    })
  },
  {
    id: "selection-replacement",
    title: "Selection replacement uses the explicit selection range",
    request: {
      requestId: "req-selection-replacement",
      documentVersion: 5,
      source: "x+y",
      selection: {
        start: 0,
        end: 3
      },
      scope: {
        kind: "document",
        scopeId: "note-1"
      }
    },
    analysis: makeAnalysis({
      replacementRange: {
        start: 0,
        end: 3
      },
      openGroupCount: 0,
      inMathMode: true,
      selectionLength: 3,
      sourceLength: 3
    }),
    response: makeResponse({
      requestId: "req-selection-replacement",
      documentVersion: 5,
      selection: {
        start: 0,
        end: 3
      },
      diagnostics: [],
      candidates: [
        makeCandidate({
          id: "candidate-parenthesize",
          label: "(x+y)",
          kind: "snippet",
          source: "deterministic",
          score: 0.7,
          scoreEvidence: {
            selectedExpression: 1
          },
          textEdit: {
            range: {
              start: 0,
              end: 3
            },
            newText: "(x+y)"
          },
          detail: "Wrap the selected expression"
        })
      ]
    })
  },
  {
    id: "mid-formula-edit",
    title: "Mid-formula edits replace only the active token",
    request: {
      requestId: "req-mid-formula-edit",
      documentVersion: 12,
      source: "\\sin + \\co",
      selection: {
        start: 8,
        end: 10
      },
      scope: {
        kind: "document",
        scopeId: "note-1"
      }
    },
    analysis: makeAnalysis({
      replacementRange: {
        start: 8,
        end: 10
      },
      activeCommand: "\\co",
      openGroupCount: 0,
      inMathMode: true,
      selectionLength: 2,
      sourceLength: 10
    }),
    response: makeResponse({
      requestId: "req-mid-formula-edit",
      documentVersion: 12,
      selection: {
        start: 8,
        end: 10
      },
      diagnostics: [],
      candidates: [
        makeCandidate({
          id: "candidate-cos",
          label: "\\cos",
          kind: "command",
          source: "deterministic",
          score: 0.87,
          scoreEvidence: {
            prefixMatch: 1,
            cursorLocality: 1
          },
          textEdit: {
            range: {
              start: 8,
              end: 10
            },
            newText: "\\cos"
          },
          detail: "Replace only the incomplete command"
        })
      ]
    })
  },
  {
    id: "memory-backed-evidence",
    title: "Candidates can surface memory-backed score evidence",
    request: {
      requestId: "req-memory-backed-evidence",
      documentVersion: 15,
      source: "\\math",
      selection: {
        start: 1,
        end: 5
      },
      scope: {
        kind: "document",
        scopeId: "note-1"
      }
    },
    analysis: makeAnalysis({
      replacementRange: {
        start: 1,
        end: 5
      },
      activeCommand: "\\math",
      openGroupCount: 0,
      inMathMode: true,
      selectionLength: 4,
      sourceLength: 5
    }),
    memoryRecords: [memoryRecord],
    response: makeResponse({
      requestId: "req-memory-backed-evidence",
      documentVersion: 15,
      selection: {
        start: 1,
        end: 5
      },
      diagnostics: [],
      candidates: [
        makeCandidate({
          id: "candidate-mathcal-l",
          label: "\\mathcal{L}",
          kind: "symbol",
          source: "memory",
          score: 0.81,
          scoreEvidence: {
            prefixMatch: 0.8,
            noteReuse: 1
          },
          textEdit: {
            range: {
              start: 1,
              end: 5
            },
            newText: "\\mathcal{L}"
          },
          detail: "Reuse a note-local symbol"
        })
      ]
    })
  },
  {
    id: "abstention",
    title: "The engine may abstain instead of inventing a weak suggestion",
    request: {
      requestId: "req-abstention",
      documentVersion: 3,
      source: "\\unknowncommand",
      selection: {
        start: 1,
        end: 15
      },
      scope: {
        kind: "document",
        scopeId: "note-1"
      }
    },
    analysis: makeAnalysis({
      replacementRange: {
        start: 1,
        end: 15
      },
      activeCommand: "\\unknowncommand",
      openGroupCount: 0,
      inMathMode: true,
      selectionLength: 14,
      sourceLength: 15
    }),
    response: makeResponse({
      requestId: "req-abstention",
      documentVersion: 3,
      selection: {
        start: 1,
        end: 15
      },
      diagnostics: [],
      candidates: []
    })
  }
] as const;
