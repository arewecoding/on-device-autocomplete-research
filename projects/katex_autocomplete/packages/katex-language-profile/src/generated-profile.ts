import type { LanguageProfile } from "./types.js";

export const GENERATED_LANGUAGE_PROFILE: LanguageProfile = {
  manifest: {
    schemaVersion: 1,
    katexVersion: "0.17.0",
    sourceChecksumSha256: "5fc44ff65fc353e28b805ce8e3d21c976ad7863ae2a8d05fa08d70df25e0ba07",
    generatedFrom: [
      {
        description: "Public KaTeX rendering API and error handling reference.",
        id: "katex-api",
        url: "https://katex.org/docs/api"
      },
      {
        description: "Public KaTeX option reference used for validation policy.",
        id: "katex-options",
        url: "https://katex.org/docs/options"
      },
      {
        description: "Supported functions and environments reference for syntax scope.",
        id: "katex-support-table",
        url: "https://katex.org/docs/support_table.html"
      },
      {
        description: "Pinned upstream repository used as the source of public examples and version provenance.",
        id: "katex-repository",
        url: "https://github.com/KaTeX/KaTeX"
      }
    ],
    notes: [
      "The phase 1 profile is curated and intentionally small. It defines the supported completion subset before the analyzer and retriever exist.",
      "Safe one-line matrix, cases, and aligned environments are explicitly allowed in v1.",
      "Commands requiring trust-enabled HTML behavior are blocked and recorded with reasons."
    ],
    entryCounts: {
      enabled: 9,
      blocked: 3
    }
  },
  validationPolicy: {
    maxExpand: 100,
    maxSize: 10,
    maxSourceLength: 4096,
    singleLineOnly: true,
    strict: "error",
    throwOnError: true,
    trust: false
  },
  entries: [
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\alpha + \\beta"
        }
      ],
      insertText: "\\alpha",
      kind: "command",
      name: "\\alpha",
      safety: "safe"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "numerator",
          placeholder: "num"
        },
        {
          kind: "required",
          name: "denominator",
          placeholder: "den"
        }
      ],
      category: "fractions",
      completionEligible: true,
      examples: [
        {
          input: "\\frac{x+1}{y}"
        }
      ],
      insertText: "\\frac{}{}",
      kind: "command",
      name: "\\frac",
      safety: "safe",
      snippetTemplate: "\\frac{${1}}{${2}}"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "body",
          placeholder: "X"
        }
      ],
      category: "styling",
      completionEligible: true,
      examples: [
        {
          input: "\\mathcal{L}"
        }
      ],
      insertText: "\\mathcal{}",
      kind: "command",
      name: "\\mathcal",
      safety: "safe",
      snippetTemplate: "\\mathcal{${1}}"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "radicand",
          placeholder: "x"
        }
      ],
      category: "roots",
      completionEligible: true,
      examples: [
        {
          input: "\\sqrt{x^2 + y^2}"
        }
      ],
      insertText: "\\sqrt{}",
      kind: "command",
      name: "\\sqrt",
      safety: "safe",
      snippetTemplate: "\\sqrt{${1}}"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "lowerBound",
          placeholder: "i=1"
        },
        {
          kind: "required",
          name: "upperBound",
          placeholder: "n"
        }
      ],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\sum_{i=1}^{n} x_i"
        }
      ],
      insertText: "\\sum_{}^{}",
      kind: "command",
      name: "\\sum",
      safety: "safe",
      snippetTemplate: "\\sum_{${1}}^{${2}}"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "content",
          placeholder: "text"
        }
      ],
      category: "text",
      completionEligible: true,
      examples: [
        {
          input: "\\text{loss}"
        }
      ],
      insertText: "\\text{}",
      kind: "command",
      name: "\\text",
      safety: "safe",
      snippetTemplate: "\\text{${1}}"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "body",
          placeholder: "a &= b"
        }
      ],
      category: "environments",
      completionEligible: true,
      examples: [
        {
          displayMode: true,
          input: "\\begin{aligned} a &= b + c \\\\ d &= e + f \\end{aligned}"
        }
      ],
      insertText: "\\begin{aligned}  \\end{aligned}",
      kind: "environment",
      name: "aligned",
      safety: "safe",
      snippetTemplate: "\\begin{aligned} ${1} \\end{aligned}"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "body",
          placeholder: "x & x > 0"
        }
      ],
      category: "environments",
      completionEligible: true,
      examples: [
        {
          displayMode: true,
          input: "\\begin{cases} x & x > 0 \\\\ 0 & x = 0 \\end{cases}"
        }
      ],
      insertText: "\\begin{cases}  \\end{cases}",
      kind: "environment",
      name: "cases",
      safety: "safe",
      snippetTemplate: "\\begin{cases} ${1} \\end{cases}"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "body",
          placeholder: "a & b"
        }
      ],
      category: "environments",
      completionEligible: true,
      examples: [
        {
          displayMode: true,
          input: "\\begin{matrix} a & b \\\\ c & d \\end{matrix}"
        }
      ],
      insertText: "\\begin{matrix}  \\end{matrix}",
      kind: "environment",
      name: "matrix",
      safety: "safe",
      snippetTemplate: "\\begin{matrix} ${1} \\end{matrix}"
    }
  ],
  blockedEntries: [
    {
      blockedReason: "Requires trust-enabled link output, which is disabled in the standalone engine policy.",
      category: "html",
      examples: [
        {
          input: "\\href{https://example.com}{example}"
        }
      ],
      kind: "command",
      name: "\\href"
    },
    {
      blockedReason: "Injects HTML-specific behavior that depends on trust-enabled rendering.",
      category: "html",
      examples: [
        {
          input: "\\htmlClass{highlight}{x}"
        }
      ],
      kind: "command",
      name: "\\htmlClass"
    },
    {
      blockedReason: "External resource embedding is outside the standalone engine trust model.",
      category: "html",
      examples: [
        {
          input: "\\includegraphics{plot.png}"
        }
      ],
      kind: "command",
      name: "\\includegraphics"
    }
  ]
} as const;
