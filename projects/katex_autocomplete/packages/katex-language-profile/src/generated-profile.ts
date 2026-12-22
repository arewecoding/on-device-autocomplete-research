import type { LanguageProfile } from "./types.js";

export const GENERATED_LANGUAGE_PROFILE: LanguageProfile = {
  manifest: {
    schemaVersion: 1,
    katexVersion: "0.17.0",
    sourceChecksumSha256: "944c5564cd91b34c5679ec899bfd9b45d4905419bfcb9a9cfa04d074d2dccb1c",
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
      enabled: 89,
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
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "x \\approx y"
        }
      ],
      insertText: "\\approx",
      kind: "command",
      name: "\\approx",
      safety: "safe"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\arg\\min_{x} f(x)"
        }
      ],
      insertText: "\\arg",
      kind: "command",
      name: "\\arg",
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
      argumentSlots: [
        {
          kind: "required",
          name: "n",
          placeholder: "n"
        },
        {
          kind: "required",
          name: "k",
          placeholder: "k"
        }
      ],
      category: "fractions",
      completionEligible: true,
      examples: [
        {
          input: "\\binom{n}{k}"
        }
      ],
      insertText: "\\binom{}{}",
      kind: "command",
      name: "\\binom",
      safety: "safe",
      snippetTemplate: "\\binom{${1}}{${2}}"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "A \\cap B"
        }
      ],
      insertText: "\\cap",
      kind: "command",
      name: "\\cap",
      safety: "safe"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "a \\cdot b"
        }
      ],
      insertText: "\\cdot",
      kind: "command",
      name: "\\cdot",
      safety: "safe"
    },
    {
      argumentSlots: [],
      category: "functions",
      completionEligible: true,
      examples: [
        {
          input: "\\cos(\\theta)"
        }
      ],
      insertText: "\\cos",
      kind: "command",
      name: "\\cos",
      safety: "safe"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "A \\cup B"
        }
      ],
      insertText: "\\cup",
      kind: "command",
      name: "\\cup",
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
          input: "\\Delta x"
        }
      ],
      insertText: "\\Delta",
      kind: "command",
      name: "\\Delta",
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
      argumentSlots: [],
      category: "logic",
      completionEligible: true,
      examples: [
        {
          input: "\\forall x \\in X"
        }
      ],
      insertText: "\\forall",
      kind: "command",
      name: "\\forall",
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
          input: "\\Gamma(z)"
        }
      ],
      insertText: "\\Gamma",
      kind: "command",
      name: "\\Gamma",
      safety: "safe"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "x \\geq 0"
        }
      ],
      insertText: "\\geq",
      kind: "command",
      name: "\\geq",
      safety: "safe"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "body",
          placeholder: "y"
        }
      ],
      category: "styling",
      completionEligible: true,
      examples: [
        {
          input: "\\hat{y}"
        }
      ],
      insertText: "\\hat{}",
      kind: "command",
      name: "\\hat",
      safety: "safe",
      snippetTemplate: "\\hat{${1}}"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "x \\in A"
        }
      ],
      insertText: "\\in",
      kind: "command",
      name: "\\in",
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
          input: "\\kappa(x, x')"
        }
      ],
      insertText: "\\kappa",
      kind: "command",
      name: "\\kappa",
      safety: "safe"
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
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\Lambda = \\mathrm{diag}(\\lambda)"
        }
      ],
      insertText: "\\Lambda",
      kind: "command",
      name: "\\Lambda",
      safety: "safe"
    },
    {
      argumentSlots: [],
      category: "delimiters",
      completionEligible: false,
      examples: [
        {
          input: "\\left( x \\right)"
        }
      ],
      insertText: "\\left",
      kind: "command",
      name: "\\left",
      safety: "safe"
    },
    {
      argumentSlots: [],
      category: "arrows",
      completionEligible: true,
      examples: [
        {
          input: "A \\Leftarrow B"
        }
      ],
      insertText: "\\Leftarrow",
      kind: "command",
      name: "\\Leftarrow",
      safety: "safe"
    },
    {
      argumentSlots: [],
      category: "arrows",
      completionEligible: true,
      examples: [
        {
          input: "P \\leftrightarrow Q"
        }
      ],
      insertText: "\\leftrightarrow",
      kind: "command",
      name: "\\leftrightarrow",
      safety: "safe"
    },
    {
      argumentSlots: [],
      category: "arrows",
      completionEligible: true,
      examples: [
        {
          input: "A \\Leftrightarrow B"
        }
      ],
      insertText: "\\Leftrightarrow",
      kind: "command",
      name: "\\Leftrightarrow",
      safety: "safe"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "x \\leq y"
        }
      ],
      insertText: "\\leq",
      kind: "command",
      name: "\\leq",
      safety: "safe"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "subscript",
          placeholder: "n \\to \\infty"
        }
      ],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\lim_{n \\to \\infty} a_n"
        }
      ],
      insertText: "\\lim_{}",
      kind: "command",
      name: "\\lim",
      safety: "safe",
      snippetTemplate: "\\lim_{${1}}"
    },
    {
      argumentSlots: [],
      category: "functions",
      completionEligible: true,
      examples: [
        {
          input: "\\ln(x)"
        }
      ],
      insertText: "\\ln",
      kind: "command",
      name: "\\ln",
      safety: "safe"
    },
    {
      argumentSlots: [],
      category: "functions",
      completionEligible: true,
      examples: [
        {
          input: "\\log(x)"
        }
      ],
      insertText: "\\log",
      kind: "command",
      name: "\\log",
      safety: "safe"
    },
    {
      argumentSlots: [],
      category: "arrows",
      completionEligible: true,
      examples: [
        {
          input: "x \\mapsto f(x)"
        }
      ],
      insertText: "\\mapsto",
      kind: "command",
      name: "\\mapsto",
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
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\max_{i} x_i"
        }
      ],
      insertText: "\\max",
      kind: "command",
      name: "\\max",
      safety: "safe"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "P(A \\mid B)"
        }
      ],
      insertText: "\\mid",
      kind: "command",
      name: "\\mid",
      safety: "safe"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\min_{x} f(x)"
        }
      ],
      insertText: "\\min",
      kind: "command",
      name: "\\min",
      safety: "safe"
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
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\nabla f(x)"
        }
      ],
      insertText: "\\nabla",
      kind: "command",
      name: "\\nabla",
      safety: "safe"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "x \\neq y"
        }
      ],
      insertText: "\\neq",
      kind: "command",
      name: "\\neq",
      safety: "safe"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "x \\notin A"
        }
      ],
      insertText: "\\notin",
      kind: "command",
      name: "\\notin",
      safety: "safe"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\nu t"
        }
      ],
      insertText: "\\nu",
      kind: "command",
      name: "\\nu",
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
          input: "x \\in \\Omega"
        }
      ],
      insertText: "\\Omega",
      kind: "command",
      name: "\\Omega",
      safety: "safe"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\frac{\\partial L}{\\partial w}"
        }
      ],
      insertText: "\\partial",
      kind: "command",
      name: "\\partial",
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
          input: "\\Phi(x)"
        }
      ],
      insertText: "\\Phi",
      kind: "command",
      name: "\\Phi",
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
          input: "\\Pi_i"
        }
      ],
      insertText: "\\Pi",
      kind: "command",
      name: "\\Pi",
      safety: "safe"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "x \\pm \\delta"
        }
      ],
      insertText: "\\pm",
      kind: "command",
      name: "\\pm",
      safety: "safe"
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
          input: "\\prod_{i=1}^{n} p_i"
        }
      ],
      insertText: "\\prod_{}^{}",
      kind: "command",
      name: "\\prod",
      safety: "safe",
      snippetTemplate: "\\prod_{${1}}^{${2}}"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "p(z) \\propto \\exp(-E(z))"
        }
      ],
      insertText: "\\propto",
      kind: "command",
      name: "\\propto",
      safety: "safe"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\psi(x)"
        }
      ],
      insertText: "\\psi",
      kind: "command",
      name: "\\psi",
      safety: "safe"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\Psi(x, t)"
        }
      ],
      insertText: "\\Psi",
      kind: "command",
      name: "\\Psi",
      safety: "safe"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\rho(x, y)"
        }
      ],
      insertText: "\\rho",
      kind: "command",
      name: "\\rho",
      safety: "safe"
    },
    {
      argumentSlots: [],
      category: "delimiters",
      completionEligible: false,
      examples: [
        {
          input: "\\left[ x \\right]"
        }
      ],
      insertText: "\\right",
      kind: "command",
      name: "\\right",
      safety: "safe"
    },
    {
      argumentSlots: [],
      category: "arrows",
      completionEligible: true,
      examples: [
        {
          input: "A \\Rightarrow B"
        }
      ],
      insertText: "\\Rightarrow",
      kind: "command",
      name: "\\Rightarrow",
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
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\Sigma^{-1}"
        }
      ],
      insertText: "\\Sigma",
      kind: "command",
      name: "\\Sigma",
      safety: "safe"
    },
    {
      argumentSlots: [],
      category: "functions",
      completionEligible: true,
      examples: [
        {
          input: "\\sin(x)"
        }
      ],
      insertText: "\\sin",
      kind: "command",
      name: "\\sin",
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
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "A \\subset B"
        }
      ],
      insertText: "\\subset",
      kind: "command",
      name: "\\subset",
      safety: "safe"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "A \\subseteq B"
        }
      ],
      insertText: "\\subseteq",
      kind: "command",
      name: "\\subseteq",
      safety: "safe"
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
      argumentSlots: [],
      category: "functions",
      completionEligible: true,
      examples: [
        {
          input: "\\tan(\\theta)"
        }
      ],
      insertText: "\\tan",
      kind: "command",
      name: "\\tan",
      safety: "safe"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\tau_0"
        }
      ],
      insertText: "\\tau",
      kind: "command",
      name: "\\tau",
      safety: "safe"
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
          input: "\\Theta(n \\log n)"
        }
      ],
      insertText: "\\Theta",
      kind: "command",
      name: "\\Theta",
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
      category: "styling",
      completionEligible: true,
      examples: [
        {
          input: "\\tilde{x}"
        }
      ],
      insertText: "\\tilde{}",
      kind: "command",
      name: "\\tilde",
      safety: "safe",
      snippetTemplate: "\\tilde{${1}}"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "m \\times n"
        }
      ],
      insertText: "\\times",
      kind: "command",
      name: "\\times",
      safety: "safe"
    },
    {
      argumentSlots: [],
      category: "arrows",
      completionEligible: true,
      examples: [
        {
          input: "f: X \\to Y"
        }
      ],
      insertText: "\\to",
      kind: "command",
      name: "\\to",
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
          placeholder: "v"
        }
      ],
      category: "styling",
      completionEligible: true,
      examples: [
        {
          input: "\\vec{v}"
        }
      ],
      insertText: "\\vec{}",
      kind: "command",
      name: "\\vec",
      safety: "safe",
      snippetTemplate: "\\vec{${1}}"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\xi_i"
        }
      ],
      insertText: "\\xi",
      kind: "command",
      name: "\\xi",
      safety: "safe"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\zeta(s)"
        }
      ],
      insertText: "\\zeta",
      kind: "command",
      name: "\\zeta",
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
          placeholder: "a & b"
        }
      ],
      category: "environments",
      completionEligible: true,
      examples: [
        {
          displayMode: true,
          input: "\\begin{bmatrix} a & b \\\\ c & d \\end{bmatrix}"
        }
      ],
      insertText: "\\begin{bmatrix}  \\end{bmatrix}",
      kind: "environment",
      name: "bmatrix",
      safety: "safe",
      snippetTemplate: "\\begin{bmatrix} ${1} \\end{bmatrix}"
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
          input: "\\begin{pmatrix} a & b \\\\ c & d \\end{pmatrix}"
        }
      ],
      insertText: "\\begin{pmatrix}  \\end{pmatrix}",
      kind: "environment",
      name: "pmatrix",
      safety: "safe",
      snippetTemplate: "\\begin{pmatrix} ${1} \\end{pmatrix}"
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
