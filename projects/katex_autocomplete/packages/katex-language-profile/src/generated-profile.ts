import type { LanguageProfile } from "./types.js";

export const GENERATED_LANGUAGE_PROFILE: LanguageProfile = {
  manifest: {
    schemaVersion: 1,
    katexVersion: "0.17.0",
    sourceChecksumSha256: "24dab900a41df7849f0654c457fdf58eed64b117d7e91698a00be287272da17f",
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
      "The phase 1 profile is curated but broad enough to support IDE-style prefix completion across common Greek letters, operators, styling commands, and core environments.",
      "Safe one-line matrix, cases, and aligned environments are explicitly allowed in v1.",
      "Commands requiring trust-enabled HTML behavior are blocked and recorded with reasons."
    ],
    entryCounts: {
      enabled: 31,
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
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\beta = 1 - \\alpha"
        }
      ],
      insertText: "\\beta",
      kind: "command",
      name: "\\beta",
      safety: "safe"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\delta x"
        }
      ],
      insertText: "\\delta",
      kind: "command",
      name: "\\delta",
      safety: "safe"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "A = \\emptyset"
        }
      ],
      insertText: "\\emptyset",
      kind: "command",
      name: "\\emptyset",
      safety: "safe"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\epsilon > 0"
        }
      ],
      insertText: "\\epsilon",
      kind: "command",
      name: "\\epsilon",
      safety: "safe"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "a \\equiv b"
        }
      ],
      insertText: "\\equiv",
      kind: "command",
      name: "\\equiv",
      safety: "safe"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\eta = \\frac{P_{out}}{P_{in}}"
        }
      ],
      insertText: "\\eta",
      kind: "command",
      name: "\\eta",
      safety: "safe"
    },
    {
      argumentSlots: [],
      category: "logic",
      completionEligible: true,
      examples: [
        {
          input: "\\exists x \\in A"
        }
      ],
      insertText: "\\exists",
      kind: "command",
      name: "\\exists",
      safety: "safe"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "body",
          placeholder: "x"
        }
      ],
      category: "functions",
      completionEligible: true,
      examples: [
        {
          input: "\\exp(x)"
        }
      ],
      insertText: "\\exp{}",
      kind: "command",
      name: "\\exp",
      safety: "safe",
      snippetTemplate: "\\exp(${1})"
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
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\gamma = \\frac{1}{\\sqrt{1-v^2}}"
        }
      ],
      insertText: "\\gamma",
      kind: "command",
      name: "\\gamma",
      safety: "safe"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\lim_{x \\to \\infty} f(x)"
        }
      ],
      insertText: "\\infty",
      kind: "command",
      name: "\\infty",
      safety: "safe"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "lowerBound",
          placeholder: "0"
        },
        {
          kind: "required",
          name: "upperBound",
          placeholder: "\\infty"
        }
      ],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\int_{0}^{1} x^2 \\, dx"
        }
      ],
      insertText: "\\int_{}^{}",
      kind: "command",
      name: "\\int",
      safety: "safe",
      snippetTemplate: "\\int_{${1}}^{${2}}"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\lambda x"
        }
      ],
      insertText: "\\lambda",
      kind: "command",
      name: "\\lambda",
      safety: "safe"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "body",
          placeholder: "R"
        }
      ],
      category: "styling",
      completionEligible: true,
      examples: [
        {
          input: "\\mathbb{R}"
        }
      ],
      insertText: "\\mathbb{}",
      kind: "command",
      name: "\\mathbb",
      safety: "safe",
      snippetTemplate: "\\mathbb{${1}}"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "body",
          placeholder: "x"
        }
      ],
      category: "styling",
      completionEligible: true,
      examples: [
        {
          input: "\\mathbf{x}"
        }
      ],
      insertText: "\\mathbf{}",
      kind: "command",
      name: "\\mathbf",
      safety: "safe",
      snippetTemplate: "\\mathbf{${1}}"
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
          name: "body",
          placeholder: "d"
        }
      ],
      category: "styling",
      completionEligible: true,
      examples: [
        {
          input: "\\mathrm{d}x"
        }
      ],
      insertText: "\\mathrm{}",
      kind: "command",
      name: "\\mathrm",
      safety: "safe",
      snippetTemplate: "\\mathrm{${1}}"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\mu = \\frac{1}{n}\\sum_{i=1}^{n} x_i"
        }
      ],
      insertText: "\\mu",
      kind: "command",
      name: "\\mu",
      safety: "safe"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\omega t"
        }
      ],
      insertText: "\\omega",
      kind: "command",
      name: "\\omega",
      safety: "safe"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\phi(x)"
        }
      ],
      insertText: "\\phi",
      kind: "command",
      name: "\\phi",
      safety: "safe"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "2\\pi r"
        }
      ],
      insertText: "\\pi",
      kind: "command",
      name: "\\pi",
      safety: "safe"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\sigma^2"
        }
      ],
      insertText: "\\sigma",
      kind: "command",
      name: "\\sigma",
      safety: "safe"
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
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\theta = \\frac{\\pi}{2}"
        }
      ],
      insertText: "\\theta",
      kind: "command",
      name: "\\theta",
      safety: "safe"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\varphi = \\frac{1+\\sqrt{5}}{2}"
        }
      ],
      insertText: "\\varphi",
      kind: "command",
      name: "\\varphi",
      safety: "safe"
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
