// Generated from the JSON files beside it by tests/ipc.rs. Do not edit.
import type {
  AnalysisReport,
  CheckResult,
  CompletionResponse,
  KatexError,
} from "../../guest-js/index";

// prettier-ignore
export const complete = {
  "candidates": [
    {
      "data": null,
      "detail": "close",
      "edit": {
        "newText": "\\right)",
        "range": {
          "end": 20,
          "start": 17
        }
      },
      "filterText": "\\right)",
      "kind": "closer",
      "label": "\\right)",
      "score": 0.99,
      "source": "structure",
      "tabStops": []
    },
    {
      "data": null,
      "detail": "host macro",
      "edit": {
        "newText": "\\risk{}",
        "range": {
          "end": 20,
          "start": 17
        }
      },
      "filterText": "\\risk",
      "kind": "macro",
      "label": "\\risk",
      "score": 0.9,
      "source": "hostMacro",
      "tabStops": [
        {
          "index": 1,
          "range": {
            "end": 6,
            "start": 6
          }
        }
      ]
    },
    {
      "data": null,
      "detail": "delimiters",
      "edit": {
        "newText": "\\right",
        "range": {
          "end": 20,
          "start": 17
        }
      },
      "filterText": "\\right",
      "kind": "command",
      "label": "\\right",
      "score": 0.7638919,
      "source": "catalog",
      "tabStops": []
    }
  ],
  "close": {
    "data": null,
    "detail": "close",
    "edit": {
      "newText": "\\right)",
      "range": {
        "end": 20,
        "start": 17
      }
    },
    "filterText": "\\right)",
    "kind": "closer",
    "label": "\\right)",
    "score": 0.99,
    "source": "structure",
    "tabStops": []
  },
  "isIncomplete": true,
  "preselect": true,
  "replace": {
    "end": 20,
    "start": 17
  }
} satisfies CompletionResponse;

// prettier-ignore
export const analyze = {
  "closers": {
    "complete": true,
    "replacePartial": {
      "end": 35,
      "start": 32
    },
    "steps": [
      {
        "text": "\\alef"
      },
      {
        "text": "}"
      },
      {
        "text": "\\end{matrix}"
      }
    ],
    "suffix": "\\alef}\\end{matrix}"
  },
  "diagnostics": [
    {
      "kind": "unmatchedCloser",
      "opener": null,
      "span": {
        "end": 10,
        "start": 9
      }
    }
  ],
  "mode": "math",
  "open": [
    {
      "argument": null,
      "column": null,
      "command": null,
      "row": null
    },
    {
      "argument": 1,
      "column": null,
      "command": "\\sqrt",
      "row": null
    },
    {
      "argument": null,
      "column": 1,
      "command": "matrix",
      "row": 0
    }
  ],
  "partial": {
    "end": 35,
    "start": 32
  }
} satisfies AnalysisReport;

// prettier-ignore
export const check = {
  "diagnostics": [
    {
      "kind": "unknownCommand",
      "opener": null,
      "span": {
        "end": 14,
        "start": 9
      }
    },
    {
      "kind": "unclosed",
      "opener": {
        "end": 15,
        "start": 14
      },
      "span": {
        "end": 15,
        "start": 15
      }
    }
  ]
} satisfies CheckResult;

// prettier-ignore
export const error = {
  "code": "invalidMacro",
  "message": "macro `RR` is not one control sequence, or is defined twice"
} satisfies KatexError;
