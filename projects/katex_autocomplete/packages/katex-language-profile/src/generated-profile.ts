import type { LanguageProfile } from "./types.js";

export const GENERATED_LANGUAGE_PROFILE: LanguageProfile = {
  manifest: {
    schemaVersion: 1,
    katexVersion: "0.19.1",
    sourceChecksumSha256: "bcad2dc4a15b4bd158972b22ef63d89c5097efbefdab5b2b5dd58104ddd40544",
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
      "Commands requiring trust-enabled HTML behavior are blocked and recorded with reasons.",
      "Every other command and environment the pinned KaTeX accepts inline is generated into katex-catalog.json by scripts/extract-katex-catalog.mjs and merged as the extended tier; curated entries here form the core tier and win on name collisions.",
      "Generated from the pinned KaTeX source and probed with the real renderer under the profile policy. Do not edit by hand.",
      "Curated entries in profile-source.json take precedence over catalog entries with the same name."
    ],
    entryCounts: {
      enabled: 1031,
      core: 89,
      extended: 942,
      blocked: 7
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
      category: "control-symbols",
      completionEligible: false,
      examples: [
        {
          input: "x \\_ y"
        }
      ],
      insertText: "\\_",
      kind: "command",
      name: "\\_",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "control-symbols",
      completionEligible: false,
      examples: [
        {
          input: "x \\, y"
        }
      ],
      insertText: "\\,",
      kind: "command",
      name: "\\,",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "control-symbols",
      completionEligible: false,
      examples: [
        {
          input: "x \\; y"
        }
      ],
      insertText: "\\;",
      kind: "command",
      name: "\\;",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "control-symbols",
      completionEligible: false,
      examples: [
        {
          input: "x \\: y"
        }
      ],
      insertText: "\\:",
      kind: "command",
      name: "\\:",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "control-symbols",
      completionEligible: false,
      examples: [
        {
          input: "x \\! y"
        }
      ],
      insertText: "\\!",
      kind: "command",
      name: "\\!",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "control-symbols",
      completionEligible: false,
      examples: [
        {
          input: "x \\{ y"
        }
      ],
      insertText: "\\{",
      kind: "command",
      name: "\\{",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "control-symbols",
      completionEligible: false,
      examples: [
        {
          input: "x \\} y"
        }
      ],
      insertText: "\\}",
      kind: "command",
      name: "\\}",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "control-symbols",
      completionEligible: false,
      examples: [
        {
          input: "x \\\\ y"
        }
      ],
      insertText: "\\\\",
      kind: "command",
      name: "\\\\",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "control-symbols",
      completionEligible: false,
      examples: [
        {
          input: "x \\& y"
        }
      ],
      insertText: "\\&",
      kind: "command",
      name: "\\&",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "control-symbols",
      completionEligible: false,
      examples: [
        {
          input: "x \\# y"
        }
      ],
      insertText: "\\#",
      kind: "command",
      name: "\\#",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "control-symbols",
      completionEligible: false,
      examples: [
        {
          input: "x \\% y"
        }
      ],
      insertText: "\\%",
      kind: "command",
      name: "\\%",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "control-symbols",
      completionEligible: false,
      examples: [
        {
          input: "x \\> y"
        }
      ],
      insertText: "\\>",
      kind: "command",
      name: "\\>",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "control-symbols",
      completionEligible: false,
      examples: [
        {
          input: "x \\| y"
        }
      ],
      insertText: "\\|",
      kind: "command",
      name: "\\|",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "control-symbols",
      completionEligible: false,
      examples: [
        {
          input: "x \\$ y"
        }
      ],
      insertText: "\\$",
      kind: "command",
      name: "\\$",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\text{\\aa}"
        }
      ],
      insertText: "\\aa",
      kind: "command",
      name: "\\aa",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\text{\\AA}"
        }
      ],
      insertText: "\\AA",
      kind: "command",
      name: "\\AA",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "1em"
        }
      ],
      category: "fractions",
      completionEligible: true,
      examples: [
        {
          input: "\\above{1em}"
        }
      ],
      insertText: "\\above{}",
      kind: "command",
      name: "\\above",
      safety: "safe",
      snippetTemplate: "\\above{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "accents",
      completionEligible: true,
      examples: [
        {
          input: "\\acute{x}"
        }
      ],
      insertText: "\\acute{}",
      kind: "command",
      name: "\\acute",
      safety: "safe",
      snippetTemplate: "\\acute{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\text{\\ae}"
        }
      ],
      insertText: "\\ae",
      kind: "command",
      name: "\\ae",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\text{\\AE}"
        }
      ],
      insertText: "\\AE",
      kind: "command",
      name: "\\AE",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\alef"
        }
      ],
      insertText: "\\alef",
      kind: "command",
      name: "\\alef",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\alefsym"
        }
      ],
      insertText: "\\alefsym",
      kind: "command",
      name: "\\alefsym",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\aleph"
        }
      ],
      insertText: "\\aleph",
      kind: "command",
      name: "\\aleph",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "spacing",
      completionEligible: true,
      examples: [
        {
          input: "\\allowbreak"
        }
      ],
      insertText: "\\allowbreak",
      kind: "command",
      name: "\\allowbreak",
      safety: "safe",
      tier: "extended"
    },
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
      safety: "safe",
      tier: "core"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\Alpha"
        }
      ],
      insertText: "\\Alpha",
      kind: "command",
      name: "\\Alpha",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\amalg"
        }
      ],
      insertText: "\\amalg",
      kind: "command",
      name: "\\amalg",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\And"
        }
      ],
      insertText: "\\And",
      kind: "command",
      name: "\\And",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "enclosures",
      completionEligible: true,
      examples: [
        {
          input: "\\angl{x}"
        }
      ],
      insertText: "\\angl{}",
      kind: "command",
      name: "\\angl",
      safety: "safe",
      snippetTemplate: "\\angl{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\angle"
        }
      ],
      insertText: "\\angle",
      kind: "command",
      name: "\\angle",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\angln"
        }
      ],
      insertText: "\\angln",
      kind: "command",
      name: "\\angln",
      safety: "safe",
      tier: "extended"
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
      safety: "safe",
      tier: "core"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\approxcolon"
        }
      ],
      insertText: "\\approxcolon",
      kind: "command",
      name: "\\approxcolon",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\approxcoloncolon"
        }
      ],
      insertText: "\\approxcoloncolon",
      kind: "command",
      name: "\\approxcoloncolon",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\approxeq"
        }
      ],
      insertText: "\\approxeq",
      kind: "command",
      name: "\\approxeq",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\arccos"
        }
      ],
      insertText: "\\arccos",
      kind: "command",
      name: "\\arccos",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\arcctg"
        }
      ],
      insertText: "\\arcctg",
      kind: "command",
      name: "\\arcctg",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\arcsin"
        }
      ],
      insertText: "\\arcsin",
      kind: "command",
      name: "\\arcsin",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\arctan"
        }
      ],
      insertText: "\\arctan",
      kind: "command",
      name: "\\arctan",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\arctg"
        }
      ],
      insertText: "\\arctg",
      kind: "command",
      name: "\\arctg",
      safety: "safe",
      tier: "extended"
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
      safety: "safe",
      tier: "core"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\argmax"
        }
      ],
      insertText: "\\argmax",
      kind: "command",
      name: "\\argmax",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\argmin"
        }
      ],
      insertText: "\\argmin",
      kind: "command",
      name: "\\argmin",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\ast"
        }
      ],
      insertText: "\\ast",
      kind: "command",
      name: "\\ast",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\asymp"
        }
      ],
      insertText: "\\asymp",
      kind: "command",
      name: "\\asymp",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "fractions",
      completionEligible: true,
      examples: [
        {
          input: "\\atop"
        }
      ],
      insertText: "\\atop",
      kind: "command",
      name: "\\atop",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\backepsilon"
        }
      ],
      insertText: "\\backepsilon",
      kind: "command",
      name: "\\backepsilon",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\backprime"
        }
      ],
      insertText: "\\backprime",
      kind: "command",
      name: "\\backprime",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\backsim"
        }
      ],
      insertText: "\\backsim",
      kind: "command",
      name: "\\backsim",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\backsimeq"
        }
      ],
      insertText: "\\backsimeq",
      kind: "command",
      name: "\\backsimeq",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "delimiters",
      completionEligible: true,
      examples: [
        {
          input: "\\backslash"
        }
      ],
      insertText: "\\backslash",
      kind: "command",
      name: "\\backslash",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "accents",
      completionEligible: true,
      examples: [
        {
          input: "\\bar{x}"
        }
      ],
      insertText: "\\bar{}",
      kind: "command",
      name: "\\bar",
      safety: "safe",
      snippetTemplate: "\\bar{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\barwedge"
        }
      ],
      insertText: "\\barwedge",
      kind: "command",
      name: "\\barwedge",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "styling",
      completionEligible: true,
      examples: [
        {
          input: "\\Bbb{x}"
        }
      ],
      insertText: "\\Bbb{}",
      kind: "command",
      name: "\\Bbb",
      safety: "safe",
      snippetTemplate: "\\Bbb{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\Bbbk"
        }
      ],
      insertText: "\\Bbbk",
      kind: "command",
      name: "\\Bbbk",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "enclosures",
      completionEligible: true,
      examples: [
        {
          input: "\\bcancel{x}"
        }
      ],
      insertText: "\\bcancel{}",
      kind: "command",
      name: "\\bcancel",
      safety: "safe",
      snippetTemplate: "\\bcancel{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\because"
        }
      ],
      insertText: "\\because",
      kind: "command",
      name: "\\because",
      safety: "safe",
      tier: "extended"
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
      safety: "safe",
      tier: "core"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\Beta"
        }
      ],
      insertText: "\\Beta",
      kind: "command",
      name: "\\Beta",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\beth"
        }
      ],
      insertText: "\\beth",
      kind: "command",
      name: "\\beth",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\between"
        }
      ],
      insertText: "\\between",
      kind: "command",
      name: "\\between",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "styling",
      completionEligible: true,
      examples: [
        {
          input: "\\bf"
        }
      ],
      insertText: "\\bf",
      kind: "command",
      name: "\\bf",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "delimiters",
      completionEligible: true,
      examples: [
        {
          input: "\\big("
        }
      ],
      insertText: "\\big",
      kind: "command",
      name: "\\big",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "delimiters",
      completionEligible: true,
      examples: [
        {
          input: "\\Big("
        }
      ],
      insertText: "\\Big",
      kind: "command",
      name: "\\Big",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\bigcap"
        }
      ],
      insertText: "\\bigcap",
      kind: "command",
      name: "\\bigcap",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\bigcirc"
        }
      ],
      insertText: "\\bigcirc",
      kind: "command",
      name: "\\bigcirc",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\bigcup"
        }
      ],
      insertText: "\\bigcup",
      kind: "command",
      name: "\\bigcup",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "delimiters",
      completionEligible: true,
      examples: [
        {
          input: "\\bigg("
        }
      ],
      insertText: "\\bigg",
      kind: "command",
      name: "\\bigg",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "delimiters",
      completionEligible: true,
      examples: [
        {
          input: "\\Bigg("
        }
      ],
      insertText: "\\Bigg",
      kind: "command",
      name: "\\Bigg",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "delimiters",
      completionEligible: true,
      examples: [
        {
          input: "\\biggl("
        }
      ],
      insertText: "\\biggl",
      kind: "command",
      name: "\\biggl",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "delimiters",
      completionEligible: true,
      examples: [
        {
          input: "\\Biggl("
        }
      ],
      insertText: "\\Biggl",
      kind: "command",
      name: "\\Biggl",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "delimiters",
      completionEligible: true,
      examples: [
        {
          input: "\\biggm("
        }
      ],
      insertText: "\\biggm",
      kind: "command",
      name: "\\biggm",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "delimiters",
      completionEligible: true,
      examples: [
        {
          input: "\\Biggm("
        }
      ],
      insertText: "\\Biggm",
      kind: "command",
      name: "\\Biggm",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "delimiters",
      completionEligible: true,
      examples: [
        {
          input: "\\biggr("
        }
      ],
      insertText: "\\biggr",
      kind: "command",
      name: "\\biggr",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "delimiters",
      completionEligible: true,
      examples: [
        {
          input: "\\Biggr("
        }
      ],
      insertText: "\\Biggr",
      kind: "command",
      name: "\\Biggr",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "delimiters",
      completionEligible: true,
      examples: [
        {
          input: "\\bigl("
        }
      ],
      insertText: "\\bigl",
      kind: "command",
      name: "\\bigl",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "delimiters",
      completionEligible: true,
      examples: [
        {
          input: "\\Bigl("
        }
      ],
      insertText: "\\Bigl",
      kind: "command",
      name: "\\Bigl",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "delimiters",
      completionEligible: true,
      examples: [
        {
          input: "\\bigm("
        }
      ],
      insertText: "\\bigm",
      kind: "command",
      name: "\\bigm",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "delimiters",
      completionEligible: true,
      examples: [
        {
          input: "\\Bigm("
        }
      ],
      insertText: "\\Bigm",
      kind: "command",
      name: "\\Bigm",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\bigodot"
        }
      ],
      insertText: "\\bigodot",
      kind: "command",
      name: "\\bigodot",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\bigoplus"
        }
      ],
      insertText: "\\bigoplus",
      kind: "command",
      name: "\\bigoplus",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\bigotimes"
        }
      ],
      insertText: "\\bigotimes",
      kind: "command",
      name: "\\bigotimes",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "delimiters",
      completionEligible: true,
      examples: [
        {
          input: "\\bigr("
        }
      ],
      insertText: "\\bigr",
      kind: "command",
      name: "\\bigr",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "delimiters",
      completionEligible: true,
      examples: [
        {
          input: "\\Bigr("
        }
      ],
      insertText: "\\Bigr",
      kind: "command",
      name: "\\Bigr",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\bigsqcup"
        }
      ],
      insertText: "\\bigsqcup",
      kind: "command",
      name: "\\bigsqcup",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\bigstar"
        }
      ],
      insertText: "\\bigstar",
      kind: "command",
      name: "\\bigstar",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\bigtriangledown"
        }
      ],
      insertText: "\\bigtriangledown",
      kind: "command",
      name: "\\bigtriangledown",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\bigtriangleup"
        }
      ],
      insertText: "\\bigtriangleup",
      kind: "command",
      name: "\\bigtriangleup",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\biguplus"
        }
      ],
      insertText: "\\biguplus",
      kind: "command",
      name: "\\biguplus",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\bigvee"
        }
      ],
      insertText: "\\bigvee",
      kind: "command",
      name: "\\bigvee",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\bigwedge"
        }
      ],
      insertText: "\\bigwedge",
      kind: "command",
      name: "\\bigwedge",
      safety: "safe",
      tier: "extended"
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
      snippetTemplate: "\\binom{${1}}{${2}}",
      tier: "core"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\blacklozenge"
        }
      ],
      insertText: "\\blacklozenge",
      kind: "command",
      name: "\\blacklozenge",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\blacksquare"
        }
      ],
      insertText: "\\blacksquare",
      kind: "command",
      name: "\\blacksquare",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\blacktriangle"
        }
      ],
      insertText: "\\blacktriangle",
      kind: "command",
      name: "\\blacktriangle",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\blacktriangledown"
        }
      ],
      insertText: "\\blacktriangledown",
      kind: "command",
      name: "\\blacktriangledown",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\blacktriangleleft"
        }
      ],
      insertText: "\\blacktriangleleft",
      kind: "command",
      name: "\\blacktriangleleft",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\blacktriangleright"
        }
      ],
      insertText: "\\blacktriangleright",
      kind: "command",
      name: "\\blacktriangleright",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\blue{x}"
        }
      ],
      insertText: "\\blue{}",
      kind: "command",
      name: "\\blue",
      safety: "safe",
      snippetTemplate: "\\blue{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\blueA{x}"
        }
      ],
      insertText: "\\blueA{}",
      kind: "command",
      name: "\\blueA",
      safety: "safe",
      snippetTemplate: "\\blueA{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\blueB{x}"
        }
      ],
      insertText: "\\blueB{}",
      kind: "command",
      name: "\\blueB",
      safety: "safe",
      snippetTemplate: "\\blueB{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\blueC{x}"
        }
      ],
      insertText: "\\blueC{}",
      kind: "command",
      name: "\\blueC",
      safety: "safe",
      snippetTemplate: "\\blueC{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\blueD{x}"
        }
      ],
      insertText: "\\blueD{}",
      kind: "command",
      name: "\\blueD",
      safety: "safe",
      snippetTemplate: "\\blueD{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\blueE{x}"
        }
      ],
      insertText: "\\blueE{}",
      kind: "command",
      name: "\\blueE",
      safety: "safe",
      snippetTemplate: "\\blueE{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "styling",
      completionEligible: true,
      examples: [
        {
          input: "\\bm{x}"
        }
      ],
      insertText: "\\bm{}",
      kind: "command",
      name: "\\bm",
      safety: "safe",
      snippetTemplate: "\\bm{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\bmod"
        }
      ],
      insertText: "\\bmod",
      kind: "command",
      name: "\\bmod",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "styling",
      completionEligible: true,
      examples: [
        {
          input: "\\bold{x}"
        }
      ],
      insertText: "\\bold{}",
      kind: "command",
      name: "\\bold",
      safety: "safe",
      snippetTemplate: "\\bold{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "styling",
      completionEligible: true,
      examples: [
        {
          input: "\\boldsymbol{x}"
        }
      ],
      insertText: "\\boldsymbol{}",
      kind: "command",
      name: "\\boldsymbol",
      safety: "safe",
      snippetTemplate: "\\boldsymbol{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\bot"
        }
      ],
      insertText: "\\bot",
      kind: "command",
      name: "\\bot",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\bowtie"
        }
      ],
      insertText: "\\bowtie",
      kind: "command",
      name: "\\bowtie",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\Box"
        }
      ],
      insertText: "\\Box",
      kind: "command",
      name: "\\Box",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\boxdot"
        }
      ],
      insertText: "\\boxdot",
      kind: "command",
      name: "\\boxdot",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\boxed{x}"
        }
      ],
      insertText: "\\boxed{}",
      kind: "command",
      name: "\\boxed",
      safety: "safe",
      snippetTemplate: "\\boxed{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\boxminus"
        }
      ],
      insertText: "\\boxminus",
      kind: "command",
      name: "\\boxminus",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\boxplus"
        }
      ],
      insertText: "\\boxplus",
      kind: "command",
      name: "\\boxplus",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\boxtimes"
        }
      ],
      insertText: "\\boxtimes",
      kind: "command",
      name: "\\boxtimes",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\bra{x}"
        }
      ],
      insertText: "\\bra{}",
      kind: "command",
      name: "\\bra",
      safety: "safe",
      snippetTemplate: "\\bra{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\Bra{x}"
        }
      ],
      insertText: "\\Bra{}",
      kind: "command",
      name: "\\Bra",
      safety: "safe",
      snippetTemplate: "\\Bra{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "fractions",
      completionEligible: true,
      examples: [
        {
          input: "\\brace"
        }
      ],
      insertText: "\\brace",
      kind: "command",
      name: "\\brace",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "fractions",
      completionEligible: true,
      examples: [
        {
          input: "\\brack"
        }
      ],
      insertText: "\\brack",
      kind: "command",
      name: "\\brack",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\braket{x}"
        }
      ],
      insertText: "\\braket{}",
      kind: "command",
      name: "\\braket",
      safety: "safe",
      snippetTemplate: "\\braket{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\Braket{x}"
        }
      ],
      insertText: "\\Braket{}",
      kind: "command",
      name: "\\Braket",
      safety: "safe",
      snippetTemplate: "\\Braket{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "accents",
      completionEligible: true,
      examples: [
        {
          input: "\\breve{x}"
        }
      ],
      insertText: "\\breve{}",
      kind: "command",
      name: "\\breve",
      safety: "safe",
      snippetTemplate: "\\breve{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\bull"
        }
      ],
      insertText: "\\bull",
      kind: "command",
      name: "\\bull",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\bullet"
        }
      ],
      insertText: "\\bullet",
      kind: "command",
      name: "\\bullet",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\bumpeq"
        }
      ],
      insertText: "\\bumpeq",
      kind: "command",
      name: "\\bumpeq",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\Bumpeq"
        }
      ],
      insertText: "\\Bumpeq",
      kind: "command",
      name: "\\Bumpeq",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "accents",
      completionEligible: true,
      examples: [
        {
          input: "\\text{\\c{x}}"
        }
      ],
      insertText: "\\c",
      kind: "command",
      name: "\\c",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "styling",
      completionEligible: true,
      examples: [
        {
          input: "\\cal"
        }
      ],
      insertText: "\\cal",
      kind: "command",
      name: "\\cal",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "enclosures",
      completionEligible: true,
      examples: [
        {
          input: "\\cancel{x}"
        }
      ],
      insertText: "\\cancel{}",
      kind: "command",
      name: "\\cancel",
      safety: "safe",
      snippetTemplate: "\\cancel{${1}}",
      tier: "extended"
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
      safety: "safe",
      tier: "core"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\Cap"
        }
      ],
      insertText: "\\Cap",
      kind: "command",
      name: "\\Cap",
      safety: "safe",
      tier: "extended"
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
      safety: "safe",
      tier: "core"
    },
    {
      argumentSlots: [],
      category: "punctuation",
      completionEligible: true,
      examples: [
        {
          input: "\\cdotp"
        }
      ],
      insertText: "\\cdotp",
      kind: "command",
      name: "\\cdotp",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\cdots"
        }
      ],
      insertText: "\\cdots",
      kind: "command",
      name: "\\cdots",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\centerdot"
        }
      ],
      insertText: "\\centerdot",
      kind: "command",
      name: "\\centerdot",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        },
        {
          kind: "required",
          name: "argument2",
          placeholder: "x"
        }
      ],
      category: "fractions",
      completionEligible: true,
      examples: [
        {
          input: "\\cfrac{x}{x}"
        }
      ],
      insertText: "\\cfrac{}{}",
      kind: "command",
      name: "\\cfrac",
      safety: "safe",
      snippetTemplate: "\\cfrac{${1}}{${2}}",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\ch"
        }
      ],
      insertText: "\\ch",
      kind: "command",
      name: "\\ch",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\char\"41"
        }
      ],
      insertText: "\\char",
      kind: "command",
      name: "\\char",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "accents",
      completionEligible: true,
      examples: [
        {
          input: "\\check{x}"
        }
      ],
      insertText: "\\check{}",
      kind: "command",
      name: "\\check",
      safety: "safe",
      snippetTemplate: "\\check{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\checkmark"
        }
      ],
      insertText: "\\checkmark",
      kind: "command",
      name: "\\checkmark",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\chi"
        }
      ],
      insertText: "\\chi",
      kind: "command",
      name: "\\chi",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\Chi"
        }
      ],
      insertText: "\\Chi",
      kind: "command",
      name: "\\Chi",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "fractions",
      completionEligible: true,
      examples: [
        {
          input: "\\choose"
        }
      ],
      insertText: "\\choose",
      kind: "command",
      name: "\\choose",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\circ"
        }
      ],
      insertText: "\\circ",
      kind: "command",
      name: "\\circ",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\circeq"
        }
      ],
      insertText: "\\circeq",
      kind: "command",
      name: "\\circeq",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\circlearrowleft"
        }
      ],
      insertText: "\\circlearrowleft",
      kind: "command",
      name: "\\circlearrowleft",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\circlearrowright"
        }
      ],
      insertText: "\\circlearrowright",
      kind: "command",
      name: "\\circlearrowright",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\circledast"
        }
      ],
      insertText: "\\circledast",
      kind: "command",
      name: "\\circledast",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\circledcirc"
        }
      ],
      insertText: "\\circledcirc",
      kind: "command",
      name: "\\circledcirc",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\circleddash"
        }
      ],
      insertText: "\\circleddash",
      kind: "command",
      name: "\\circleddash",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\circledR"
        }
      ],
      insertText: "\\circledR",
      kind: "command",
      name: "\\circledR",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\circledS"
        }
      ],
      insertText: "\\circledS",
      kind: "command",
      name: "\\circledS",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\clap{x}"
        }
      ],
      insertText: "\\clap{}",
      kind: "command",
      name: "\\clap",
      safety: "safe",
      snippetTemplate: "\\clap{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\clubs"
        }
      ],
      insertText: "\\clubs",
      kind: "command",
      name: "\\clubs",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\clubsuit"
        }
      ],
      insertText: "\\clubsuit",
      kind: "command",
      name: "\\clubsuit",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\cnums"
        }
      ],
      insertText: "\\cnums",
      kind: "command",
      name: "\\cnums",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\colon"
        }
      ],
      insertText: "\\colon",
      kind: "command",
      name: "\\colon",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\colonapprox"
        }
      ],
      insertText: "\\colonapprox",
      kind: "command",
      name: "\\colonapprox",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\Colonapprox"
        }
      ],
      insertText: "\\Colonapprox",
      kind: "command",
      name: "\\Colonapprox",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\coloncolon"
        }
      ],
      insertText: "\\coloncolon",
      kind: "command",
      name: "\\coloncolon",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\coloncolonapprox"
        }
      ],
      insertText: "\\coloncolonapprox",
      kind: "command",
      name: "\\coloncolonapprox",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\coloncolonequals"
        }
      ],
      insertText: "\\coloncolonequals",
      kind: "command",
      name: "\\coloncolonequals",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\coloncolonminus"
        }
      ],
      insertText: "\\coloncolonminus",
      kind: "command",
      name: "\\coloncolonminus",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\coloncolonsim"
        }
      ],
      insertText: "\\coloncolonsim",
      kind: "command",
      name: "\\coloncolonsim",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\coloneq"
        }
      ],
      insertText: "\\coloneq",
      kind: "command",
      name: "\\coloneq",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\Coloneq"
        }
      ],
      insertText: "\\Coloneq",
      kind: "command",
      name: "\\Coloneq",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\coloneqq"
        }
      ],
      insertText: "\\coloneqq",
      kind: "command",
      name: "\\coloneqq",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\Coloneqq"
        }
      ],
      insertText: "\\Coloneqq",
      kind: "command",
      name: "\\Coloneqq",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\colonequals"
        }
      ],
      insertText: "\\colonequals",
      kind: "command",
      name: "\\colonequals",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\colonminus"
        }
      ],
      insertText: "\\colonminus",
      kind: "command",
      name: "\\colonminus",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\colonsim"
        }
      ],
      insertText: "\\colonsim",
      kind: "command",
      name: "\\colonsim",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\Colonsim"
        }
      ],
      insertText: "\\Colonsim",
      kind: "command",
      name: "\\Colonsim",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "color",
      completionEligible: true,
      examples: [
        {
          input: "\\color{x}"
        }
      ],
      insertText: "\\color{x}",
      kind: "command",
      name: "\\color",
      safety: "safe",
      snippetTemplate: "\\color{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        },
        {
          kind: "required",
          name: "argument2",
          placeholder: "x"
        }
      ],
      category: "enclosures",
      completionEligible: true,
      examples: [
        {
          input: "\\colorbox{x}{x}"
        }
      ],
      insertText: "\\colorbox{x}{x}",
      kind: "command",
      name: "\\colorbox",
      safety: "safe",
      snippetTemplate: "\\colorbox{${1}}{${2}}",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\complement"
        }
      ],
      insertText: "\\complement",
      kind: "command",
      name: "\\complement",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\Complex"
        }
      ],
      insertText: "\\Complex",
      kind: "command",
      name: "\\Complex",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\cong"
        }
      ],
      insertText: "\\cong",
      kind: "command",
      name: "\\cong",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\coprod"
        }
      ],
      insertText: "\\coprod",
      kind: "command",
      name: "\\coprod",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\copyright"
        }
      ],
      insertText: "\\copyright",
      kind: "command",
      name: "\\copyright",
      safety: "safe",
      tier: "extended"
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
      safety: "safe",
      tier: "core"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\cosec"
        }
      ],
      insertText: "\\cosec",
      kind: "command",
      name: "\\cosec",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\cosh"
        }
      ],
      insertText: "\\cosh",
      kind: "command",
      name: "\\cosh",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\cot"
        }
      ],
      insertText: "\\cot",
      kind: "command",
      name: "\\cot",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\cotg"
        }
      ],
      insertText: "\\cotg",
      kind: "command",
      name: "\\cotg",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\coth"
        }
      ],
      insertText: "\\coth",
      kind: "command",
      name: "\\coth",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "other",
      completionEligible: true,
      examples: [
        {
          input: "\\begin{array}{c} x \\cr y \\end{array}"
        }
      ],
      insertText: "\\cr",
      kind: "command",
      name: "\\cr",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\csc"
        }
      ],
      insertText: "\\csc",
      kind: "command",
      name: "\\csc",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\ctg"
        }
      ],
      insertText: "\\ctg",
      kind: "command",
      name: "\\ctg",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\cth"
        }
      ],
      insertText: "\\cth",
      kind: "command",
      name: "\\cth",
      safety: "safe",
      tier: "extended"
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
      safety: "safe",
      tier: "core"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\Cup"
        }
      ],
      insertText: "\\Cup",
      kind: "command",
      name: "\\Cup",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\curlyeqprec"
        }
      ],
      insertText: "\\curlyeqprec",
      kind: "command",
      name: "\\curlyeqprec",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\curlyeqsucc"
        }
      ],
      insertText: "\\curlyeqsucc",
      kind: "command",
      name: "\\curlyeqsucc",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\curlyvee"
        }
      ],
      insertText: "\\curlyvee",
      kind: "command",
      name: "\\curlyvee",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\curlywedge"
        }
      ],
      insertText: "\\curlywedge",
      kind: "command",
      name: "\\curlywedge",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\curvearrowleft"
        }
      ],
      insertText: "\\curvearrowleft",
      kind: "command",
      name: "\\curvearrowleft",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\curvearrowright"
        }
      ],
      insertText: "\\curvearrowright",
      kind: "command",
      name: "\\curvearrowright",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\dag"
        }
      ],
      insertText: "\\dag",
      kind: "command",
      name: "\\dag",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\dagger"
        }
      ],
      insertText: "\\dagger",
      kind: "command",
      name: "\\dagger",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\Dagger"
        }
      ],
      insertText: "\\Dagger",
      kind: "command",
      name: "\\Dagger",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\daleth"
        }
      ],
      insertText: "\\daleth",
      kind: "command",
      name: "\\daleth",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\darr"
        }
      ],
      insertText: "\\darr",
      kind: "command",
      name: "\\darr",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\dArr"
        }
      ],
      insertText: "\\dArr",
      kind: "command",
      name: "\\dArr",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\Darr"
        }
      ],
      insertText: "\\Darr",
      kind: "command",
      name: "\\Darr",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\dashleftarrow"
        }
      ],
      insertText: "\\dashleftarrow",
      kind: "command",
      name: "\\dashleftarrow",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\dashrightarrow"
        }
      ],
      insertText: "\\dashrightarrow",
      kind: "command",
      name: "\\dashrightarrow",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\dashv"
        }
      ],
      insertText: "\\dashv",
      kind: "command",
      name: "\\dashv",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        },
        {
          kind: "required",
          name: "argument2",
          placeholder: "x"
        }
      ],
      category: "fractions",
      completionEligible: true,
      examples: [
        {
          input: "\\dbinom{x}{x}"
        }
      ],
      insertText: "\\dbinom{}{}",
      kind: "command",
      name: "\\dbinom",
      safety: "safe",
      snippetTemplate: "\\dbinom{${1}}{${2}}",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\dblcolon"
        }
      ],
      insertText: "\\dblcolon",
      kind: "command",
      name: "\\dblcolon",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\ddag"
        }
      ],
      insertText: "\\ddag",
      kind: "command",
      name: "\\ddag",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\ddagger"
        }
      ],
      insertText: "\\ddagger",
      kind: "command",
      name: "\\ddagger",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\ddddot{x}"
        }
      ],
      insertText: "\\ddddot{}",
      kind: "command",
      name: "\\ddddot",
      safety: "safe",
      snippetTemplate: "\\ddddot{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\dddot{x}"
        }
      ],
      insertText: "\\dddot{}",
      kind: "command",
      name: "\\dddot",
      safety: "safe",
      snippetTemplate: "\\dddot{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "accents",
      completionEligible: true,
      examples: [
        {
          input: "\\ddot{x}"
        }
      ],
      insertText: "\\ddot{}",
      kind: "command",
      name: "\\ddot",
      safety: "safe",
      snippetTemplate: "\\ddot{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\ddots"
        }
      ],
      insertText: "\\ddots",
      kind: "command",
      name: "\\ddots",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macro-definition",
      completionEligible: false,
      examples: [
        {
          input: "\\def[x]{x}"
        }
      ],
      insertText: "\\def",
      kind: "command",
      name: "\\def",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\deg"
        }
      ],
      insertText: "\\deg",
      kind: "command",
      name: "\\deg",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\degree"
        }
      ],
      insertText: "\\degree",
      kind: "command",
      name: "\\degree",
      safety: "safe",
      tier: "extended"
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
      safety: "safe",
      tier: "core"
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
      safety: "safe",
      tier: "core"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\det"
        }
      ],
      insertText: "\\det",
      kind: "command",
      name: "\\det",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        },
        {
          kind: "required",
          name: "argument2",
          placeholder: "x"
        }
      ],
      category: "fractions",
      completionEligible: true,
      examples: [
        {
          input: "\\dfrac{x}{x}"
        }
      ],
      insertText: "\\dfrac{}{}",
      kind: "command",
      name: "\\dfrac",
      safety: "safe",
      snippetTemplate: "\\dfrac{${1}}{${2}}",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\diagdown"
        }
      ],
      insertText: "\\diagdown",
      kind: "command",
      name: "\\diagdown",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\diagup"
        }
      ],
      insertText: "\\diagup",
      kind: "command",
      name: "\\diagup",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\diamond"
        }
      ],
      insertText: "\\diamond",
      kind: "command",
      name: "\\diamond",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\Diamond"
        }
      ],
      insertText: "\\Diamond",
      kind: "command",
      name: "\\Diamond",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\diamonds"
        }
      ],
      insertText: "\\diamonds",
      kind: "command",
      name: "\\diamonds",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\diamondsuit"
        }
      ],
      insertText: "\\diamondsuit",
      kind: "command",
      name: "\\diamondsuit",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\digamma"
        }
      ],
      insertText: "\\digamma",
      kind: "command",
      name: "\\digamma",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\dim"
        }
      ],
      insertText: "\\dim",
      kind: "command",
      name: "\\dim",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "sizing",
      completionEligible: true,
      examples: [
        {
          input: "\\displaystyle"
        }
      ],
      insertText: "\\displaystyle",
      kind: "command",
      name: "\\displaystyle",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\div"
        }
      ],
      insertText: "\\div",
      kind: "command",
      name: "\\div",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\divideontimes"
        }
      ],
      insertText: "\\divideontimes",
      kind: "command",
      name: "\\divideontimes",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "accents",
      completionEligible: true,
      examples: [
        {
          input: "\\dot{x}"
        }
      ],
      insertText: "\\dot{}",
      kind: "command",
      name: "\\dot",
      safety: "safe",
      snippetTemplate: "\\dot{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\doteq"
        }
      ],
      insertText: "\\doteq",
      kind: "command",
      name: "\\doteq",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\Doteq"
        }
      ],
      insertText: "\\Doteq",
      kind: "command",
      name: "\\Doteq",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\doteqdot"
        }
      ],
      insertText: "\\doteqdot",
      kind: "command",
      name: "\\doteqdot",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\dotplus"
        }
      ],
      insertText: "\\dotplus",
      kind: "command",
      name: "\\dotplus",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\dots"
        }
      ],
      insertText: "\\dots",
      kind: "command",
      name: "\\dots",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\dotsb"
        }
      ],
      insertText: "\\dotsb",
      kind: "command",
      name: "\\dotsb",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\DOTSB"
        }
      ],
      insertText: "\\DOTSB",
      kind: "command",
      name: "\\DOTSB",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\dotsc"
        }
      ],
      insertText: "\\dotsc",
      kind: "command",
      name: "\\dotsc",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\dotsi"
        }
      ],
      insertText: "\\dotsi",
      kind: "command",
      name: "\\dotsi",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\DOTSI"
        }
      ],
      insertText: "\\DOTSI",
      kind: "command",
      name: "\\DOTSI",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\dotsm"
        }
      ],
      insertText: "\\dotsm",
      kind: "command",
      name: "\\dotsm",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\dotso"
        }
      ],
      insertText: "\\dotso",
      kind: "command",
      name: "\\dotso",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\dotsx"
        }
      ],
      insertText: "\\dotsx",
      kind: "command",
      name: "\\dotsx",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\DOTSX"
        }
      ],
      insertText: "\\DOTSX",
      kind: "command",
      name: "\\DOTSX",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\doublebarwedge"
        }
      ],
      insertText: "\\doublebarwedge",
      kind: "command",
      name: "\\doublebarwedge",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\doublecap"
        }
      ],
      insertText: "\\doublecap",
      kind: "command",
      name: "\\doublecap",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\doublecup"
        }
      ],
      insertText: "\\doublecup",
      kind: "command",
      name: "\\doublecup",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "delimiters",
      completionEligible: true,
      examples: [
        {
          input: "\\downarrow"
        }
      ],
      insertText: "\\downarrow",
      kind: "command",
      name: "\\downarrow",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "delimiters",
      completionEligible: true,
      examples: [
        {
          input: "\\Downarrow"
        }
      ],
      insertText: "\\Downarrow",
      kind: "command",
      name: "\\Downarrow",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\downdownarrows"
        }
      ],
      insertText: "\\downdownarrows",
      kind: "command",
      name: "\\downdownarrows",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\downharpoonleft"
        }
      ],
      insertText: "\\downharpoonleft",
      kind: "command",
      name: "\\downharpoonleft",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\downharpoonright"
        }
      ],
      insertText: "\\downharpoonright",
      kind: "command",
      name: "\\downharpoonright",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macro-definition",
      completionEligible: false,
      examples: [
        {
          input: "\\edef[x]{x}"
        }
      ],
      insertText: "\\edef",
      kind: "command",
      name: "\\edef",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\ell"
        }
      ],
      insertText: "\\ell",
      kind: "command",
      name: "\\ell",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "text",
      completionEligible: true,
      examples: [
        {
          input: "\\emph{x}"
        }
      ],
      insertText: "\\emph{}",
      kind: "command",
      name: "\\emph",
      safety: "safe",
      snippetTemplate: "\\emph{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\empty"
        }
      ],
      insertText: "\\empty",
      kind: "command",
      name: "\\empty",
      safety: "safe",
      tier: "extended"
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
      safety: "safe",
      tier: "core"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\enskip"
        }
      ],
      insertText: "\\enskip",
      kind: "command",
      name: "\\enskip",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\enspace"
        }
      ],
      insertText: "\\enspace",
      kind: "command",
      name: "\\enspace",
      safety: "safe",
      tier: "extended"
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
      safety: "safe",
      tier: "core"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\Epsilon"
        }
      ],
      insertText: "\\Epsilon",
      kind: "command",
      name: "\\Epsilon",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\eqcirc"
        }
      ],
      insertText: "\\eqcirc",
      kind: "command",
      name: "\\eqcirc",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\eqcolon"
        }
      ],
      insertText: "\\eqcolon",
      kind: "command",
      name: "\\eqcolon",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\Eqcolon"
        }
      ],
      insertText: "\\Eqcolon",
      kind: "command",
      name: "\\Eqcolon",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\eqqcolon"
        }
      ],
      insertText: "\\eqqcolon",
      kind: "command",
      name: "\\eqqcolon",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\Eqqcolon"
        }
      ],
      insertText: "\\Eqqcolon",
      kind: "command",
      name: "\\Eqqcolon",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\eqsim"
        }
      ],
      insertText: "\\eqsim",
      kind: "command",
      name: "\\eqsim",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\eqslantgtr"
        }
      ],
      insertText: "\\eqslantgtr",
      kind: "command",
      name: "\\eqslantgtr",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\eqslantless"
        }
      ],
      insertText: "\\eqslantless",
      kind: "command",
      name: "\\eqslantless",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\equalscolon"
        }
      ],
      insertText: "\\equalscolon",
      kind: "command",
      name: "\\equalscolon",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\equalscoloncolon"
        }
      ],
      insertText: "\\equalscoloncolon",
      kind: "command",
      name: "\\equalscoloncolon",
      safety: "safe",
      tier: "extended"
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
      safety: "safe",
      tier: "core"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macro-internals",
      completionEligible: false,
      examples: [
        {
          input: "\\errmessage{x}"
        }
      ],
      insertText: "\\errmessage{}",
      kind: "command",
      name: "\\errmessage",
      safety: "safe",
      snippetTemplate: "\\errmessage{${1}}",
      tier: "extended"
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
      safety: "safe",
      tier: "core"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\Eta"
        }
      ],
      insertText: "\\Eta",
      kind: "command",
      name: "\\Eta",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\eth"
        }
      ],
      insertText: "\\eth",
      kind: "command",
      name: "\\eth",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\exist"
        }
      ],
      insertText: "\\exist",
      kind: "command",
      name: "\\exist",
      safety: "safe",
      tier: "extended"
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
      safety: "safe",
      tier: "core"
    },
    {
      argumentSlots: [],
      category: "functions",
      completionEligible: true,
      examples: [
        {
          input: "\\exp(x)"
        }
      ],
      insertText: "\\exp",
      kind: "command",
      name: "\\exp",
      safety: "safe",
      tier: "core"
    },
    {
      argumentSlots: [],
      category: "macro-internals",
      completionEligible: false,
      examples: [
        {
          input: "\\expandafter"
        }
      ],
      insertText: "\\expandafter",
      kind: "command",
      name: "\\expandafter",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\fallingdotseq"
        }
      ],
      insertText: "\\fallingdotseq",
      kind: "command",
      name: "\\fallingdotseq",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "enclosures",
      completionEligible: true,
      examples: [
        {
          input: "\\fbox{x}"
        }
      ],
      insertText: "\\fbox{}",
      kind: "command",
      name: "\\fbox",
      safety: "safe",
      snippetTemplate: "\\fbox{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        },
        {
          kind: "required",
          name: "argument2",
          placeholder: "x"
        },
        {
          kind: "required",
          name: "argument3",
          placeholder: "x"
        }
      ],
      category: "enclosures",
      completionEligible: true,
      examples: [
        {
          input: "\\fcolorbox{x}{x}{x}"
        }
      ],
      insertText: "\\fcolorbox{x}{x}{x}",
      kind: "command",
      name: "\\fcolorbox",
      safety: "safe",
      snippetTemplate: "\\fcolorbox{${1}}{${2}}{${3}}",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\Finv"
        }
      ],
      insertText: "\\Finv",
      kind: "command",
      name: "\\Finv",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\flat"
        }
      ],
      insertText: "\\flat",
      kind: "command",
      name: "\\flat",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "sizing",
      completionEligible: true,
      examples: [
        {
          input: "\\footnotesize"
        }
      ],
      insertText: "\\footnotesize",
      kind: "command",
      name: "\\footnotesize",
      safety: "safe",
      tier: "extended"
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
      safety: "safe",
      tier: "core"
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
      snippetTemplate: "\\frac{${1}}{${2}}",
      tier: "core"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "styling",
      completionEligible: true,
      examples: [
        {
          input: "\\frak{x}"
        }
      ],
      insertText: "\\frak{}",
      kind: "command",
      name: "\\frak",
      safety: "safe",
      snippetTemplate: "\\frak{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\frown"
        }
      ],
      insertText: "\\frown",
      kind: "command",
      name: "\\frown",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macro-definition",
      completionEligible: false,
      examples: [
        {
          input: "x \\futurelet y"
        }
      ],
      insertText: "\\futurelet",
      kind: "command",
      name: "\\futurelet",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\Game"
        }
      ],
      insertText: "\\Game",
      kind: "command",
      name: "\\Game",
      safety: "safe",
      tier: "extended"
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
      safety: "safe",
      tier: "core"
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
      safety: "safe",
      tier: "core"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\gcd"
        }
      ],
      insertText: "\\gcd",
      kind: "command",
      name: "\\gcd",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macro-definition",
      completionEligible: false,
      examples: [
        {
          input: "\\gdef[x]{x}"
        }
      ],
      insertText: "\\gdef",
      kind: "command",
      name: "\\gdef",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\ge"
        }
      ],
      insertText: "\\ge",
      kind: "command",
      name: "\\ge",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "1em"
        },
        {
          kind: "required",
          name: "argument2",
          placeholder: "1em"
        },
        {
          kind: "required",
          name: "argument3",
          placeholder: "1em"
        },
        {
          kind: "required",
          name: "argument4",
          placeholder: "1em"
        },
        {
          kind: "required",
          name: "argument5",
          placeholder: "1em"
        },
        {
          kind: "required",
          name: "argument6",
          placeholder: "1em"
        }
      ],
      category: "fractions",
      completionEligible: true,
      examples: [
        {
          input: "\\genfrac{1em}{1em}{1em}{1em}{1em}{1em}"
        }
      ],
      insertText: "\\genfrac{}{}{}{}{}{}",
      kind: "command",
      name: "\\genfrac",
      safety: "safe",
      snippetTemplate: "\\genfrac{${1}}{${2}}{${3}}{${4}}{${5}}{${6}}",
      tier: "extended"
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
      safety: "safe",
      tier: "core"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\geqq"
        }
      ],
      insertText: "\\geqq",
      kind: "command",
      name: "\\geqq",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\geqslant"
        }
      ],
      insertText: "\\geqslant",
      kind: "command",
      name: "\\geqslant",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\gets"
        }
      ],
      insertText: "\\gets",
      kind: "command",
      name: "\\gets",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\gg"
        }
      ],
      insertText: "\\gg",
      kind: "command",
      name: "\\gg",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\ggg"
        }
      ],
      insertText: "\\ggg",
      kind: "command",
      name: "\\ggg",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\gggtr"
        }
      ],
      insertText: "\\gggtr",
      kind: "command",
      name: "\\gggtr",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\gimel"
        }
      ],
      insertText: "\\gimel",
      kind: "command",
      name: "\\gimel",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macro-definition",
      completionEligible: false,
      examples: [
        {
          input: "\\global\\def\\foo{x} \\foo"
        }
      ],
      insertText: "\\global",
      kind: "command",
      name: "\\global",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\gnapprox"
        }
      ],
      insertText: "\\gnapprox",
      kind: "command",
      name: "\\gnapprox",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\gneq"
        }
      ],
      insertText: "\\gneq",
      kind: "command",
      name: "\\gneq",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\gneqq"
        }
      ],
      insertText: "\\gneqq",
      kind: "command",
      name: "\\gneqq",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\gnsim"
        }
      ],
      insertText: "\\gnsim",
      kind: "command",
      name: "\\gnsim",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\goldA{x}"
        }
      ],
      insertText: "\\goldA{}",
      kind: "command",
      name: "\\goldA",
      safety: "safe",
      snippetTemplate: "\\goldA{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\goldB{x}"
        }
      ],
      insertText: "\\goldB{}",
      kind: "command",
      name: "\\goldB",
      safety: "safe",
      snippetTemplate: "\\goldB{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\goldC{x}"
        }
      ],
      insertText: "\\goldC{}",
      kind: "command",
      name: "\\goldC",
      safety: "safe",
      snippetTemplate: "\\goldC{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\goldD{x}"
        }
      ],
      insertText: "\\goldD{}",
      kind: "command",
      name: "\\goldD",
      safety: "safe",
      snippetTemplate: "\\goldD{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\goldE{x}"
        }
      ],
      insertText: "\\goldE{}",
      kind: "command",
      name: "\\goldE",
      safety: "safe",
      snippetTemplate: "\\goldE{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "accents",
      completionEligible: true,
      examples: [
        {
          input: "\\grave{x}"
        }
      ],
      insertText: "\\grave{}",
      kind: "command",
      name: "\\grave",
      safety: "safe",
      snippetTemplate: "\\grave{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\gray{x}"
        }
      ],
      insertText: "\\gray{}",
      kind: "command",
      name: "\\gray",
      safety: "safe",
      snippetTemplate: "\\gray{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\grayA{x}"
        }
      ],
      insertText: "\\grayA{}",
      kind: "command",
      name: "\\grayA",
      safety: "safe",
      snippetTemplate: "\\grayA{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\grayB{x}"
        }
      ],
      insertText: "\\grayB{}",
      kind: "command",
      name: "\\grayB",
      safety: "safe",
      snippetTemplate: "\\grayB{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\grayC{x}"
        }
      ],
      insertText: "\\grayC{}",
      kind: "command",
      name: "\\grayC",
      safety: "safe",
      snippetTemplate: "\\grayC{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\grayD{x}"
        }
      ],
      insertText: "\\grayD{}",
      kind: "command",
      name: "\\grayD",
      safety: "safe",
      snippetTemplate: "\\grayD{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\grayE{x}"
        }
      ],
      insertText: "\\grayE{}",
      kind: "command",
      name: "\\grayE",
      safety: "safe",
      snippetTemplate: "\\grayE{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\grayF{x}"
        }
      ],
      insertText: "\\grayF{}",
      kind: "command",
      name: "\\grayF",
      safety: "safe",
      snippetTemplate: "\\grayF{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\grayG{x}"
        }
      ],
      insertText: "\\grayG{}",
      kind: "command",
      name: "\\grayG",
      safety: "safe",
      snippetTemplate: "\\grayG{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\grayH{x}"
        }
      ],
      insertText: "\\grayH{}",
      kind: "command",
      name: "\\grayH",
      safety: "safe",
      snippetTemplate: "\\grayH{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\grayI{x}"
        }
      ],
      insertText: "\\grayI{}",
      kind: "command",
      name: "\\grayI",
      safety: "safe",
      snippetTemplate: "\\grayI{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\green{x}"
        }
      ],
      insertText: "\\green{}",
      kind: "command",
      name: "\\green",
      safety: "safe",
      snippetTemplate: "\\green{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\greenA{x}"
        }
      ],
      insertText: "\\greenA{}",
      kind: "command",
      name: "\\greenA",
      safety: "safe",
      snippetTemplate: "\\greenA{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\greenB{x}"
        }
      ],
      insertText: "\\greenB{}",
      kind: "command",
      name: "\\greenB",
      safety: "safe",
      snippetTemplate: "\\greenB{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\greenC{x}"
        }
      ],
      insertText: "\\greenC{}",
      kind: "command",
      name: "\\greenC",
      safety: "safe",
      snippetTemplate: "\\greenC{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\greenD{x}"
        }
      ],
      insertText: "\\greenD{}",
      kind: "command",
      name: "\\greenD",
      safety: "safe",
      snippetTemplate: "\\greenD{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\greenE{x}"
        }
      ],
      insertText: "\\greenE{}",
      kind: "command",
      name: "\\greenE",
      safety: "safe",
      snippetTemplate: "\\greenE{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "delimiters",
      completionEligible: true,
      examples: [
        {
          input: "\\gt"
        }
      ],
      insertText: "\\gt",
      kind: "command",
      name: "\\gt",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\gtrapprox"
        }
      ],
      insertText: "\\gtrapprox",
      kind: "command",
      name: "\\gtrapprox",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\gtrdot"
        }
      ],
      insertText: "\\gtrdot",
      kind: "command",
      name: "\\gtrdot",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\gtreqless"
        }
      ],
      insertText: "\\gtreqless",
      kind: "command",
      name: "\\gtreqless",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\gtreqqless"
        }
      ],
      insertText: "\\gtreqqless",
      kind: "command",
      name: "\\gtreqqless",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\gtrless"
        }
      ],
      insertText: "\\gtrless",
      kind: "command",
      name: "\\gtrless",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\gtrsim"
        }
      ],
      insertText: "\\gtrsim",
      kind: "command",
      name: "\\gtrsim",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\gvertneqq"
        }
      ],
      insertText: "\\gvertneqq",
      kind: "command",
      name: "\\gvertneqq",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "accents",
      completionEligible: true,
      examples: [
        {
          input: "\\text{\\H{x}}"
        }
      ],
      insertText: "\\H",
      kind: "command",
      name: "\\H",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\harr"
        }
      ],
      insertText: "\\harr",
      kind: "command",
      name: "\\harr",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\hArr"
        }
      ],
      insertText: "\\hArr",
      kind: "command",
      name: "\\hArr",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\Harr"
        }
      ],
      insertText: "\\Harr",
      kind: "command",
      name: "\\Harr",
      safety: "safe",
      tier: "extended"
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
      snippetTemplate: "\\hat{${1}}",
      tier: "core"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\hbar"
        }
      ],
      insertText: "\\hbar",
      kind: "command",
      name: "\\hbar",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "text",
      completionEligible: true,
      examples: [
        {
          input: "\\hbox{x}"
        }
      ],
      insertText: "\\hbox{}",
      kind: "command",
      name: "\\hbox",
      safety: "safe",
      snippetTemplate: "\\hbox{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "other",
      completionEligible: true,
      examples: [
        {
          input: "\\begin{array}{c} \\hdashline x \\end{array}"
        }
      ],
      insertText: "\\hdashline",
      kind: "command",
      name: "\\hdashline",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\hearts"
        }
      ],
      insertText: "\\hearts",
      kind: "command",
      name: "\\hearts",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\heartsuit"
        }
      ],
      insertText: "\\heartsuit",
      kind: "command",
      name: "\\heartsuit",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "other",
      completionEligible: true,
      examples: [
        {
          input: "\\begin{array}{c} \\hline x \\end{array}"
        }
      ],
      insertText: "\\hline",
      kind: "command",
      name: "\\hline",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\hom"
        }
      ],
      insertText: "\\hom",
      kind: "command",
      name: "\\hom",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\hookleftarrow"
        }
      ],
      insertText: "\\hookleftarrow",
      kind: "command",
      name: "\\hookleftarrow",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\hookrightarrow"
        }
      ],
      insertText: "\\hookrightarrow",
      kind: "command",
      name: "\\hookrightarrow",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "layout",
      completionEligible: true,
      examples: [
        {
          input: "\\hphantom{x}"
        }
      ],
      insertText: "\\hphantom{}",
      kind: "command",
      name: "\\hphantom",
      safety: "safe",
      snippetTemplate: "\\hphantom{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "1em"
        }
      ],
      category: "spacing",
      completionEligible: true,
      examples: [
        {
          input: "\\hskip{1em}"
        }
      ],
      insertText: "\\hskip{}",
      kind: "command",
      name: "\\hskip",
      safety: "safe",
      snippetTemplate: "\\hskip{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\hslash"
        }
      ],
      insertText: "\\hslash",
      kind: "command",
      name: "\\hslash",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "1em"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\hspace{1em}"
        }
      ],
      insertText: "\\hspace{1em}",
      kind: "command",
      name: "\\hspace",
      safety: "safe",
      snippetTemplate: "\\hspace{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "sizing",
      completionEligible: true,
      examples: [
        {
          input: "\\huge"
        }
      ],
      insertText: "\\huge",
      kind: "command",
      name: "\\huge",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "sizing",
      completionEligible: true,
      examples: [
        {
          input: "\\Huge"
        }
      ],
      insertText: "\\Huge",
      kind: "command",
      name: "\\Huge",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\text{\\i}"
        }
      ],
      insertText: "\\i",
      kind: "command",
      name: "\\i",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\iff"
        }
      ],
      insertText: "\\iff",
      kind: "command",
      name: "\\iff",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\iiint"
        }
      ],
      insertText: "\\iiint",
      kind: "command",
      name: "\\iiint",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\iint"
        }
      ],
      insertText: "\\iint",
      kind: "command",
      name: "\\iint",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\Im"
        }
      ],
      insertText: "\\Im",
      kind: "command",
      name: "\\Im",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\image"
        }
      ],
      insertText: "\\image",
      kind: "command",
      name: "\\image",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\imath"
        }
      ],
      insertText: "\\imath",
      kind: "command",
      name: "\\imath",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\impliedby"
        }
      ],
      insertText: "\\impliedby",
      kind: "command",
      name: "\\impliedby",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\implies"
        }
      ],
      insertText: "\\implies",
      kind: "command",
      name: "\\implies",
      safety: "safe",
      tier: "extended"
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
      safety: "safe",
      tier: "core"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\inf"
        }
      ],
      insertText: "\\inf",
      kind: "command",
      name: "\\inf",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\infin"
        }
      ],
      insertText: "\\infin",
      kind: "command",
      name: "\\infin",
      safety: "safe",
      tier: "extended"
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
      safety: "safe",
      tier: "core"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\injlim"
        }
      ],
      insertText: "\\injlim",
      kind: "command",
      name: "\\injlim",
      safety: "safe",
      tier: "extended"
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
      snippetTemplate: "\\int_{${1}}^{${2}}",
      tier: "core"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\intercal"
        }
      ],
      insertText: "\\intercal",
      kind: "command",
      name: "\\intercal",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\intop"
        }
      ],
      insertText: "\\intop",
      kind: "command",
      name: "\\intop",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\iota"
        }
      ],
      insertText: "\\iota",
      kind: "command",
      name: "\\iota",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\Iota"
        }
      ],
      insertText: "\\Iota",
      kind: "command",
      name: "\\Iota",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\isin"
        }
      ],
      insertText: "\\isin",
      kind: "command",
      name: "\\isin",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "styling",
      completionEligible: true,
      examples: [
        {
          input: "\\it"
        }
      ],
      insertText: "\\it",
      kind: "command",
      name: "\\it",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\text{\\j}"
        }
      ],
      insertText: "\\j",
      kind: "command",
      name: "\\j",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\jmath"
        }
      ],
      insertText: "\\jmath",
      kind: "command",
      name: "\\jmath",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\Join"
        }
      ],
      insertText: "\\Join",
      kind: "command",
      name: "\\Join",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\kaBlue{x}"
        }
      ],
      insertText: "\\kaBlue{}",
      kind: "command",
      name: "\\kaBlue",
      safety: "safe",
      snippetTemplate: "\\kaBlue{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\kaGreen{x}"
        }
      ],
      insertText: "\\kaGreen{}",
      kind: "command",
      name: "\\kaGreen",
      safety: "safe",
      snippetTemplate: "\\kaGreen{${1}}",
      tier: "extended"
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
      safety: "safe",
      tier: "core"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\Kappa"
        }
      ],
      insertText: "\\Kappa",
      kind: "command",
      name: "\\Kappa",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\KaTeX"
        }
      ],
      insertText: "\\KaTeX",
      kind: "command",
      name: "\\KaTeX",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\ker"
        }
      ],
      insertText: "\\ker",
      kind: "command",
      name: "\\ker",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "1em"
        }
      ],
      category: "spacing",
      completionEligible: true,
      examples: [
        {
          input: "\\kern{1em}"
        }
      ],
      insertText: "\\kern{}",
      kind: "command",
      name: "\\kern",
      safety: "safe",
      snippetTemplate: "\\kern{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\ket{x}"
        }
      ],
      insertText: "\\ket{}",
      kind: "command",
      name: "\\ket",
      safety: "safe",
      snippetTemplate: "\\ket{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\Ket{x}"
        }
      ],
      insertText: "\\Ket{}",
      kind: "command",
      name: "\\Ket",
      safety: "safe",
      snippetTemplate: "\\Ket{${1}}",
      tier: "extended"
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
      safety: "safe",
      tier: "core"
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
      safety: "safe",
      tier: "core"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\land"
        }
      ],
      insertText: "\\land",
      kind: "command",
      name: "\\land",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\lang"
        }
      ],
      insertText: "\\lang",
      kind: "command",
      name: "\\lang",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "delimiters",
      completionEligible: true,
      examples: [
        {
          input: "\\langle"
        }
      ],
      insertText: "\\langle",
      kind: "command",
      name: "\\langle",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "sizing",
      completionEligible: true,
      examples: [
        {
          input: "\\large"
        }
      ],
      insertText: "\\large",
      kind: "command",
      name: "\\large",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "sizing",
      completionEligible: true,
      examples: [
        {
          input: "\\Large"
        }
      ],
      insertText: "\\Large",
      kind: "command",
      name: "\\Large",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "sizing",
      completionEligible: true,
      examples: [
        {
          input: "\\LARGE"
        }
      ],
      insertText: "\\LARGE",
      kind: "command",
      name: "\\LARGE",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\larr"
        }
      ],
      insertText: "\\larr",
      kind: "command",
      name: "\\larr",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\lArr"
        }
      ],
      insertText: "\\lArr",
      kind: "command",
      name: "\\lArr",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\Larr"
        }
      ],
      insertText: "\\Larr",
      kind: "command",
      name: "\\Larr",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\LaTeX"
        }
      ],
      insertText: "\\LaTeX",
      kind: "command",
      name: "\\LaTeX",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "delimiters",
      completionEligible: true,
      examples: [
        {
          input: "\\lbrace"
        }
      ],
      insertText: "\\lbrace",
      kind: "command",
      name: "\\lbrace",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\lBrace"
        }
      ],
      insertText: "\\lBrace",
      kind: "command",
      name: "\\lBrace",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "delimiters",
      completionEligible: true,
      examples: [
        {
          input: "\\lbrack"
        }
      ],
      insertText: "\\lbrack",
      kind: "command",
      name: "\\lbrack",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "delimiters",
      completionEligible: true,
      examples: [
        {
          input: "\\lceil"
        }
      ],
      insertText: "\\lceil",
      kind: "command",
      name: "\\lceil",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "punctuation",
      completionEligible: true,
      examples: [
        {
          input: "\\ldotp"
        }
      ],
      insertText: "\\ldotp",
      kind: "command",
      name: "\\ldotp",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\ldots"
        }
      ],
      insertText: "\\ldots",
      kind: "command",
      name: "\\ldots",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\le"
        }
      ],
      insertText: "\\le",
      kind: "command",
      name: "\\le",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\leadsto"
        }
      ],
      insertText: "\\leadsto",
      kind: "command",
      name: "\\leadsto",
      safety: "safe",
      tier: "extended"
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
      safety: "safe",
      tier: "core"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\leftarrow"
        }
      ],
      insertText: "\\leftarrow",
      kind: "command",
      name: "\\leftarrow",
      safety: "safe",
      tier: "extended"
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
      safety: "safe",
      tier: "core"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\leftarrowtail"
        }
      ],
      insertText: "\\leftarrowtail",
      kind: "command",
      name: "\\leftarrowtail",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\leftharpoondown"
        }
      ],
      insertText: "\\leftharpoondown",
      kind: "command",
      name: "\\leftharpoondown",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\leftharpoonup"
        }
      ],
      insertText: "\\leftharpoonup",
      kind: "command",
      name: "\\leftharpoonup",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\leftleftarrows"
        }
      ],
      insertText: "\\leftleftarrows",
      kind: "command",
      name: "\\leftleftarrows",
      safety: "safe",
      tier: "extended"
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
      safety: "safe",
      tier: "core"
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
      safety: "safe",
      tier: "core"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\leftrightarrows"
        }
      ],
      insertText: "\\leftrightarrows",
      kind: "command",
      name: "\\leftrightarrows",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\leftrightharpoons"
        }
      ],
      insertText: "\\leftrightharpoons",
      kind: "command",
      name: "\\leftrightharpoons",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\leftrightsquigarrow"
        }
      ],
      insertText: "\\leftrightsquigarrow",
      kind: "command",
      name: "\\leftrightsquigarrow",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\leftthreetimes"
        }
      ],
      insertText: "\\leftthreetimes",
      kind: "command",
      name: "\\leftthreetimes",
      safety: "safe",
      tier: "extended"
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
      safety: "safe",
      tier: "core"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\leqq"
        }
      ],
      insertText: "\\leqq",
      kind: "command",
      name: "\\leqq",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\leqslant"
        }
      ],
      insertText: "\\leqslant",
      kind: "command",
      name: "\\leqslant",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\lessapprox"
        }
      ],
      insertText: "\\lessapprox",
      kind: "command",
      name: "\\lessapprox",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\lessdot"
        }
      ],
      insertText: "\\lessdot",
      kind: "command",
      name: "\\lessdot",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\lesseqgtr"
        }
      ],
      insertText: "\\lesseqgtr",
      kind: "command",
      name: "\\lesseqgtr",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\lesseqqgtr"
        }
      ],
      insertText: "\\lesseqqgtr",
      kind: "command",
      name: "\\lesseqqgtr",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\lessgtr"
        }
      ],
      insertText: "\\lessgtr",
      kind: "command",
      name: "\\lessgtr",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\lesssim"
        }
      ],
      insertText: "\\lesssim",
      kind: "command",
      name: "\\lesssim",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macro-definition",
      completionEligible: false,
      examples: [
        {
          input: "x \\let y"
        }
      ],
      insertText: "\\let",
      kind: "command",
      name: "\\let",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "delimiters",
      completionEligible: true,
      examples: [
        {
          input: "\\lfloor"
        }
      ],
      insertText: "\\lfloor",
      kind: "command",
      name: "\\lfloor",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\lg"
        }
      ],
      insertText: "\\lg",
      kind: "command",
      name: "\\lg",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "delimiters",
      completionEligible: true,
      examples: [
        {
          input: "\\lgroup"
        }
      ],
      insertText: "\\lgroup",
      kind: "command",
      name: "\\lgroup",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\lhd"
        }
      ],
      insertText: "\\lhd",
      kind: "command",
      name: "\\lhd",
      safety: "safe",
      tier: "extended"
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
      snippetTemplate: "\\lim_{${1}}",
      tier: "core"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\liminf"
        }
      ],
      insertText: "\\liminf",
      kind: "command",
      name: "\\liminf",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "other",
      completionEligible: true,
      examples: [
        {
          input: "\\sum\\limits_{i}"
        }
      ],
      insertText: "\\limits",
      kind: "command",
      name: "\\limits",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\limsup"
        }
      ],
      insertText: "\\limsup",
      kind: "command",
      name: "\\limsup",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\ll"
        }
      ],
      insertText: "\\ll",
      kind: "command",
      name: "\\ll",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\llap{x}"
        }
      ],
      insertText: "\\llap{}",
      kind: "command",
      name: "\\llap",
      safety: "safe",
      snippetTemplate: "\\llap{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\llbracket"
        }
      ],
      insertText: "\\llbracket",
      kind: "command",
      name: "\\llbracket",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\llcorner"
        }
      ],
      insertText: "\\llcorner",
      kind: "command",
      name: "\\llcorner",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\Lleftarrow"
        }
      ],
      insertText: "\\Lleftarrow",
      kind: "command",
      name: "\\Lleftarrow",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\lll"
        }
      ],
      insertText: "\\lll",
      kind: "command",
      name: "\\lll",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\llless"
        }
      ],
      insertText: "\\llless",
      kind: "command",
      name: "\\llless",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "delimiters",
      completionEligible: true,
      examples: [
        {
          input: "\\lmoustache"
        }
      ],
      insertText: "\\lmoustache",
      kind: "command",
      name: "\\lmoustache",
      safety: "safe",
      tier: "extended"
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
      safety: "safe",
      tier: "core"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\lnapprox"
        }
      ],
      insertText: "\\lnapprox",
      kind: "command",
      name: "\\lnapprox",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\lneq"
        }
      ],
      insertText: "\\lneq",
      kind: "command",
      name: "\\lneq",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\lneqq"
        }
      ],
      insertText: "\\lneqq",
      kind: "command",
      name: "\\lneqq",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\lnot"
        }
      ],
      insertText: "\\lnot",
      kind: "command",
      name: "\\lnot",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\lnsim"
        }
      ],
      insertText: "\\lnsim",
      kind: "command",
      name: "\\lnsim",
      safety: "safe",
      tier: "extended"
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
      safety: "safe",
      tier: "core"
    },
    {
      argumentSlots: [],
      category: "macro-definition",
      completionEligible: false,
      examples: [
        {
          input: "\\long\\def\\foo{x} \\foo"
        }
      ],
      insertText: "\\long",
      kind: "command",
      name: "\\long",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\longleftarrow"
        }
      ],
      insertText: "\\longleftarrow",
      kind: "command",
      name: "\\longleftarrow",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\Longleftarrow"
        }
      ],
      insertText: "\\Longleftarrow",
      kind: "command",
      name: "\\Longleftarrow",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\longleftrightarrow"
        }
      ],
      insertText: "\\longleftrightarrow",
      kind: "command",
      name: "\\longleftrightarrow",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\Longleftrightarrow"
        }
      ],
      insertText: "\\Longleftrightarrow",
      kind: "command",
      name: "\\Longleftrightarrow",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\longmapsto"
        }
      ],
      insertText: "\\longmapsto",
      kind: "command",
      name: "\\longmapsto",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\longrightarrow"
        }
      ],
      insertText: "\\longrightarrow",
      kind: "command",
      name: "\\longrightarrow",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\Longrightarrow"
        }
      ],
      insertText: "\\Longrightarrow",
      kind: "command",
      name: "\\Longrightarrow",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\looparrowleft"
        }
      ],
      insertText: "\\looparrowleft",
      kind: "command",
      name: "\\looparrowleft",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\looparrowright"
        }
      ],
      insertText: "\\looparrowright",
      kind: "command",
      name: "\\looparrowright",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\lor"
        }
      ],
      insertText: "\\lor",
      kind: "command",
      name: "\\lor",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\lozenge"
        }
      ],
      insertText: "\\lozenge",
      kind: "command",
      name: "\\lozenge",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "delimiters",
      completionEligible: true,
      examples: [
        {
          input: "\\lparen"
        }
      ],
      insertText: "\\lparen",
      kind: "command",
      name: "\\lparen",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\lq"
        }
      ],
      insertText: "\\lq",
      kind: "command",
      name: "\\lq",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\lrarr"
        }
      ],
      insertText: "\\lrarr",
      kind: "command",
      name: "\\lrarr",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\lrArr"
        }
      ],
      insertText: "\\lrArr",
      kind: "command",
      name: "\\lrArr",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\Lrarr"
        }
      ],
      insertText: "\\Lrarr",
      kind: "command",
      name: "\\Lrarr",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\lrcorner"
        }
      ],
      insertText: "\\lrcorner",
      kind: "command",
      name: "\\lrcorner",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\Lsh"
        }
      ],
      insertText: "\\Lsh",
      kind: "command",
      name: "\\Lsh",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "delimiters",
      completionEligible: true,
      examples: [
        {
          input: "\\lt"
        }
      ],
      insertText: "\\lt",
      kind: "command",
      name: "\\lt",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\ltimes"
        }
      ],
      insertText: "\\ltimes",
      kind: "command",
      name: "\\ltimes",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "delimiters",
      completionEligible: true,
      examples: [
        {
          input: "\\lvert"
        }
      ],
      insertText: "\\lvert",
      kind: "command",
      name: "\\lvert",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "delimiters",
      completionEligible: true,
      examples: [
        {
          input: "\\lVert"
        }
      ],
      insertText: "\\lVert",
      kind: "command",
      name: "\\lVert",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\lvertneqq"
        }
      ],
      insertText: "\\lvertneqq",
      kind: "command",
      name: "\\lvertneqq",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\maltese"
        }
      ],
      insertText: "\\maltese",
      kind: "command",
      name: "\\maltese",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\mapsfrom"
        }
      ],
      insertText: "\\mapsfrom",
      kind: "command",
      name: "\\mapsfrom",
      safety: "safe",
      tier: "extended"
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
      safety: "safe",
      tier: "core"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\maroonA{x}"
        }
      ],
      insertText: "\\maroonA{}",
      kind: "command",
      name: "\\maroonA",
      safety: "safe",
      snippetTemplate: "\\maroonA{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\maroonB{x}"
        }
      ],
      insertText: "\\maroonB{}",
      kind: "command",
      name: "\\maroonB",
      safety: "safe",
      snippetTemplate: "\\maroonB{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\maroonC{x}"
        }
      ],
      insertText: "\\maroonC{}",
      kind: "command",
      name: "\\maroonC",
      safety: "safe",
      snippetTemplate: "\\maroonC{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\maroonD{x}"
        }
      ],
      insertText: "\\maroonD{}",
      kind: "command",
      name: "\\maroonD",
      safety: "safe",
      snippetTemplate: "\\maroonD{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\maroonE{x}"
        }
      ],
      insertText: "\\maroonE{}",
      kind: "command",
      name: "\\maroonE",
      safety: "safe",
      snippetTemplate: "\\maroonE{${1}}",
      tier: "extended"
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
      snippetTemplate: "\\mathbb{${1}}",
      tier: "core"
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
      snippetTemplate: "\\mathbf{${1}}",
      tier: "core"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "classes",
      completionEligible: true,
      examples: [
        {
          input: "\\mathbin{x}"
        }
      ],
      insertText: "\\mathbin{}",
      kind: "command",
      name: "\\mathbin",
      safety: "safe",
      snippetTemplate: "\\mathbin{${1}}",
      tier: "extended"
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
      snippetTemplate: "\\mathcal{${1}}",
      tier: "core"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        },
        {
          kind: "required",
          name: "argument2",
          placeholder: "x"
        },
        {
          kind: "required",
          name: "argument3",
          placeholder: "x"
        },
        {
          kind: "required",
          name: "argument4",
          placeholder: "x"
        }
      ],
      category: "sizing",
      completionEligible: true,
      examples: [
        {
          input: "\\mathchoice{x}{x}{x}{x}"
        }
      ],
      insertText: "\\mathchoice{}{}{}{}",
      kind: "command",
      name: "\\mathchoice",
      safety: "safe",
      snippetTemplate: "\\mathchoice{${1}}{${2}}{${3}}{${4}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "layout",
      completionEligible: true,
      examples: [
        {
          input: "\\mathclap{x}"
        }
      ],
      insertText: "\\mathclap{}",
      kind: "command",
      name: "\\mathclap",
      safety: "safe",
      snippetTemplate: "\\mathclap{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "classes",
      completionEligible: true,
      examples: [
        {
          input: "\\mathclose{x}"
        }
      ],
      insertText: "\\mathclose{}",
      kind: "command",
      name: "\\mathclose",
      safety: "safe",
      snippetTemplate: "\\mathclose{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\mathellipsis"
        }
      ],
      insertText: "\\mathellipsis",
      kind: "command",
      name: "\\mathellipsis",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "styling",
      completionEligible: true,
      examples: [
        {
          input: "\\mathfrak{x}"
        }
      ],
      insertText: "\\mathfrak{}",
      kind: "command",
      name: "\\mathfrak",
      safety: "safe",
      snippetTemplate: "\\mathfrak{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "classes",
      completionEligible: true,
      examples: [
        {
          input: "\\mathinner{x}"
        }
      ],
      insertText: "\\mathinner{}",
      kind: "command",
      name: "\\mathinner",
      safety: "safe",
      snippetTemplate: "\\mathinner{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "styling",
      completionEligible: true,
      examples: [
        {
          input: "\\mathit{x}"
        }
      ],
      insertText: "\\mathit{}",
      kind: "command",
      name: "\\mathit",
      safety: "safe",
      snippetTemplate: "\\mathit{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "layout",
      completionEligible: true,
      examples: [
        {
          input: "\\mathllap{x}"
        }
      ],
      insertText: "\\mathllap{}",
      kind: "command",
      name: "\\mathllap",
      safety: "safe",
      snippetTemplate: "\\mathllap{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "styling",
      completionEligible: true,
      examples: [
        {
          input: "\\mathnormal{x}"
        }
      ],
      insertText: "\\mathnormal{}",
      kind: "command",
      name: "\\mathnormal",
      safety: "safe",
      snippetTemplate: "\\mathnormal{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\mathop{x}"
        }
      ],
      insertText: "\\mathop{}",
      kind: "command",
      name: "\\mathop",
      safety: "safe",
      snippetTemplate: "\\mathop{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "classes",
      completionEligible: true,
      examples: [
        {
          input: "\\mathopen{x}"
        }
      ],
      insertText: "\\mathopen{}",
      kind: "command",
      name: "\\mathopen",
      safety: "safe",
      snippetTemplate: "\\mathopen{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "classes",
      completionEligible: true,
      examples: [
        {
          input: "\\mathord{x}"
        }
      ],
      insertText: "\\mathord{}",
      kind: "command",
      name: "\\mathord",
      safety: "safe",
      snippetTemplate: "\\mathord{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "classes",
      completionEligible: true,
      examples: [
        {
          input: "\\mathpunct{x}"
        }
      ],
      insertText: "\\mathpunct{}",
      kind: "command",
      name: "\\mathpunct",
      safety: "safe",
      snippetTemplate: "\\mathpunct{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "layout",
      completionEligible: true,
      examples: [
        {
          input: "\\mathreflectbox{x}"
        }
      ],
      insertText: "\\mathreflectbox{}",
      kind: "command",
      name: "\\mathreflectbox",
      safety: "safe",
      snippetTemplate: "\\mathreflectbox{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "classes",
      completionEligible: true,
      examples: [
        {
          input: "\\mathrel{x}"
        }
      ],
      insertText: "\\mathrel{}",
      kind: "command",
      name: "\\mathrel",
      safety: "safe",
      snippetTemplate: "\\mathrel{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "accents",
      completionEligible: true,
      examples: [
        {
          input: "\\mathring{x}"
        }
      ],
      insertText: "\\mathring{}",
      kind: "command",
      name: "\\mathring",
      safety: "safe",
      snippetTemplate: "\\mathring{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "layout",
      completionEligible: true,
      examples: [
        {
          input: "\\mathrlap{x}"
        }
      ],
      insertText: "\\mathrlap{}",
      kind: "command",
      name: "\\mathrlap",
      safety: "safe",
      snippetTemplate: "\\mathrlap{${1}}",
      tier: "extended"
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
      snippetTemplate: "\\mathrm{${1}}",
      tier: "core"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "styling",
      completionEligible: true,
      examples: [
        {
          input: "\\mathscr{x}"
        }
      ],
      insertText: "\\mathscr{}",
      kind: "command",
      name: "\\mathscr",
      safety: "safe",
      snippetTemplate: "\\mathscr{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "styling",
      completionEligible: true,
      examples: [
        {
          input: "\\mathsf{x}"
        }
      ],
      insertText: "\\mathsf{}",
      kind: "command",
      name: "\\mathsf",
      safety: "safe",
      snippetTemplate: "\\mathsf{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "styling",
      completionEligible: true,
      examples: [
        {
          input: "\\mathsfit{x}"
        }
      ],
      insertText: "\\mathsfit{}",
      kind: "command",
      name: "\\mathsfit",
      safety: "safe",
      snippetTemplate: "\\mathsfit{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\mathsterling"
        }
      ],
      insertText: "\\mathsterling",
      kind: "command",
      name: "\\mathsterling",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\mathstrut"
        }
      ],
      insertText: "\\mathstrut",
      kind: "command",
      name: "\\mathstrut",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "styling",
      completionEligible: true,
      examples: [
        {
          input: "\\mathtt{x}"
        }
      ],
      insertText: "\\mathtt{}",
      kind: "command",
      name: "\\mathtt",
      safety: "safe",
      snippetTemplate: "\\mathtt{${1}}",
      tier: "extended"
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
      safety: "safe",
      tier: "core"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\measuredangle"
        }
      ],
      insertText: "\\measuredangle",
      kind: "command",
      name: "\\measuredangle",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\medspace"
        }
      ],
      insertText: "\\medspace",
      kind: "command",
      name: "\\medspace",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macro-internals",
      completionEligible: false,
      examples: [
        {
          input: "\\message{x}"
        }
      ],
      insertText: "\\message{}",
      kind: "command",
      name: "\\message",
      safety: "safe",
      snippetTemplate: "\\message{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\mho"
        }
      ],
      insertText: "\\mho",
      kind: "command",
      name: "\\mho",
      safety: "safe",
      tier: "extended"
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
      safety: "safe",
      tier: "core"
    },
    {
      argumentSlots: [],
      category: "delimiters",
      completionEligible: true,
      examples: [
        {
          input: "\\left( x \\middle| y \\right)"
        }
      ],
      insertText: "\\middle",
      kind: "command",
      name: "\\middle",
      safety: "safe",
      tier: "extended"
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
      safety: "safe",
      tier: "core"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\mintA{x}"
        }
      ],
      insertText: "\\mintA{}",
      kind: "command",
      name: "\\mintA",
      safety: "safe",
      snippetTemplate: "\\mintA{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\mintB{x}"
        }
      ],
      insertText: "\\mintB{}",
      kind: "command",
      name: "\\mintB",
      safety: "safe",
      snippetTemplate: "\\mintB{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\mintC{x}"
        }
      ],
      insertText: "\\mintC{}",
      kind: "command",
      name: "\\mintC",
      safety: "safe",
      snippetTemplate: "\\mintC{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\minuscolon"
        }
      ],
      insertText: "\\minuscolon",
      kind: "command",
      name: "\\minuscolon",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\minuscoloncolon"
        }
      ],
      insertText: "\\minuscoloncolon",
      kind: "command",
      name: "\\minuscoloncolon",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\minuso"
        }
      ],
      insertText: "\\minuso",
      kind: "command",
      name: "\\minuso",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "spacing",
      completionEligible: true,
      examples: [
        {
          input: "x \\mkern1mu y"
        }
      ],
      insertText: "\\mkern",
      kind: "command",
      name: "\\mkern",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\mod{x}"
        }
      ],
      insertText: "\\mod{}",
      kind: "command",
      name: "\\mod",
      safety: "safe",
      snippetTemplate: "\\mod{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\models"
        }
      ],
      insertText: "\\models",
      kind: "command",
      name: "\\models",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\mp"
        }
      ],
      insertText: "\\mp",
      kind: "command",
      name: "\\mp",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "spacing",
      completionEligible: true,
      examples: [
        {
          input: "x \\mskip1mu y"
        }
      ],
      insertText: "\\mskip",
      kind: "command",
      name: "\\mskip",
      safety: "safe",
      tier: "extended"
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
      safety: "safe",
      tier: "core"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\Mu"
        }
      ],
      insertText: "\\Mu",
      kind: "command",
      name: "\\Mu",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\multimap"
        }
      ],
      insertText: "\\multimap",
      kind: "command",
      name: "\\multimap",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\N"
        }
      ],
      insertText: "\\N",
      kind: "command",
      name: "\\N",
      safety: "safe",
      tier: "extended"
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
      safety: "safe",
      tier: "core"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\natnums"
        }
      ],
      insertText: "\\natnums",
      kind: "command",
      name: "\\natnums",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\natural"
        }
      ],
      insertText: "\\natural",
      kind: "command",
      name: "\\natural",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\ncong"
        }
      ],
      insertText: "\\ncong",
      kind: "command",
      name: "\\ncong",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\ne"
        }
      ],
      insertText: "\\ne",
      kind: "command",
      name: "\\ne",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\nearrow"
        }
      ],
      insertText: "\\nearrow",
      kind: "command",
      name: "\\nearrow",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\neg"
        }
      ],
      insertText: "\\neg",
      kind: "command",
      name: "\\neg",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\negmedspace"
        }
      ],
      insertText: "\\negmedspace",
      kind: "command",
      name: "\\negmedspace",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\negthickspace"
        }
      ],
      insertText: "\\negthickspace",
      kind: "command",
      name: "\\negthickspace",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\negthinspace"
        }
      ],
      insertText: "\\negthinspace",
      kind: "command",
      name: "\\negthinspace",
      safety: "safe",
      tier: "extended"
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
      safety: "safe",
      tier: "core"
    },
    {
      argumentSlots: [],
      category: "macro-definition",
      completionEligible: false,
      examples: [
        {
          input: "\\newcommand{\\foo}{x} \\foo"
        }
      ],
      insertText: "\\newcommand",
      kind: "command",
      name: "\\newcommand",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\newline"
        }
      ],
      insertText: "\\newline",
      kind: "command",
      name: "\\newline",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\nexists"
        }
      ],
      insertText: "\\nexists",
      kind: "command",
      name: "\\nexists",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\ngeq"
        }
      ],
      insertText: "\\ngeq",
      kind: "command",
      name: "\\ngeq",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\ngeqq"
        }
      ],
      insertText: "\\ngeqq",
      kind: "command",
      name: "\\ngeqq",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\ngeqslant"
        }
      ],
      insertText: "\\ngeqslant",
      kind: "command",
      name: "\\ngeqslant",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\ngtr"
        }
      ],
      insertText: "\\ngtr",
      kind: "command",
      name: "\\ngtr",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\ni"
        }
      ],
      insertText: "\\ni",
      kind: "command",
      name: "\\ni",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\nleftarrow"
        }
      ],
      insertText: "\\nleftarrow",
      kind: "command",
      name: "\\nleftarrow",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\nLeftarrow"
        }
      ],
      insertText: "\\nLeftarrow",
      kind: "command",
      name: "\\nLeftarrow",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\nleftrightarrow"
        }
      ],
      insertText: "\\nleftrightarrow",
      kind: "command",
      name: "\\nleftrightarrow",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\nLeftrightarrow"
        }
      ],
      insertText: "\\nLeftrightarrow",
      kind: "command",
      name: "\\nLeftrightarrow",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\nleq"
        }
      ],
      insertText: "\\nleq",
      kind: "command",
      name: "\\nleq",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\nleqq"
        }
      ],
      insertText: "\\nleqq",
      kind: "command",
      name: "\\nleqq",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\nleqslant"
        }
      ],
      insertText: "\\nleqslant",
      kind: "command",
      name: "\\nleqslant",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\nless"
        }
      ],
      insertText: "\\nless",
      kind: "command",
      name: "\\nless",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\nmid"
        }
      ],
      insertText: "\\nmid",
      kind: "command",
      name: "\\nmid",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "spacing",
      completionEligible: true,
      examples: [
        {
          input: "\\nobreak"
        }
      ],
      insertText: "\\nobreak",
      kind: "command",
      name: "\\nobreak",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "spacing",
      completionEligible: true,
      examples: [
        {
          input: "\\nobreakspace"
        }
      ],
      insertText: "\\nobreakspace",
      kind: "command",
      name: "\\nobreakspace",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macro-internals",
      completionEligible: false,
      examples: [
        {
          input: "\\noexpand"
        }
      ],
      insertText: "\\noexpand",
      kind: "command",
      name: "\\noexpand",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "other",
      completionEligible: true,
      examples: [
        {
          input: "\\sum\\nolimits_{i}"
        }
      ],
      insertText: "\\nolimits",
      kind: "command",
      name: "\\nolimits",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "other",
      completionEligible: true,
      examples: [
        {
          input: "\\nonumber"
        }
      ],
      insertText: "\\nonumber",
      kind: "command",
      name: "\\nonumber",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "sizing",
      completionEligible: true,
      examples: [
        {
          input: "\\normalsize"
        }
      ],
      insertText: "\\normalsize",
      kind: "command",
      name: "\\normalsize",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\not"
        }
      ],
      insertText: "\\not",
      kind: "command",
      name: "\\not",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "other",
      completionEligible: true,
      examples: [
        {
          input: "\\notag"
        }
      ],
      insertText: "\\notag",
      kind: "command",
      name: "\\notag",
      safety: "safe",
      tier: "extended"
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
      safety: "safe",
      tier: "core"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\notni"
        }
      ],
      insertText: "\\notni",
      kind: "command",
      name: "\\notni",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\nparallel"
        }
      ],
      insertText: "\\nparallel",
      kind: "command",
      name: "\\nparallel",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\nprec"
        }
      ],
      insertText: "\\nprec",
      kind: "command",
      name: "\\nprec",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\npreceq"
        }
      ],
      insertText: "\\npreceq",
      kind: "command",
      name: "\\npreceq",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\nrightarrow"
        }
      ],
      insertText: "\\nrightarrow",
      kind: "command",
      name: "\\nrightarrow",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\nRightarrow"
        }
      ],
      insertText: "\\nRightarrow",
      kind: "command",
      name: "\\nRightarrow",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\nshortmid"
        }
      ],
      insertText: "\\nshortmid",
      kind: "command",
      name: "\\nshortmid",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\nshortparallel"
        }
      ],
      insertText: "\\nshortparallel",
      kind: "command",
      name: "\\nshortparallel",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\nsim"
        }
      ],
      insertText: "\\nsim",
      kind: "command",
      name: "\\nsim",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\nsubseteq"
        }
      ],
      insertText: "\\nsubseteq",
      kind: "command",
      name: "\\nsubseteq",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\nsubseteqq"
        }
      ],
      insertText: "\\nsubseteqq",
      kind: "command",
      name: "\\nsubseteqq",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\nsucc"
        }
      ],
      insertText: "\\nsucc",
      kind: "command",
      name: "\\nsucc",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\nsucceq"
        }
      ],
      insertText: "\\nsucceq",
      kind: "command",
      name: "\\nsucceq",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\nsupseteq"
        }
      ],
      insertText: "\\nsupseteq",
      kind: "command",
      name: "\\nsupseteq",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\nsupseteqq"
        }
      ],
      insertText: "\\nsupseteqq",
      kind: "command",
      name: "\\nsupseteqq",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\ntriangleleft"
        }
      ],
      insertText: "\\ntriangleleft",
      kind: "command",
      name: "\\ntriangleleft",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\ntrianglelefteq"
        }
      ],
      insertText: "\\ntrianglelefteq",
      kind: "command",
      name: "\\ntrianglelefteq",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\ntriangleright"
        }
      ],
      insertText: "\\ntriangleright",
      kind: "command",
      name: "\\ntriangleright",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\ntrianglerighteq"
        }
      ],
      insertText: "\\ntrianglerighteq",
      kind: "command",
      name: "\\ntrianglerighteq",
      safety: "safe",
      tier: "extended"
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
      safety: "safe",
      tier: "core"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\Nu"
        }
      ],
      insertText: "\\Nu",
      kind: "command",
      name: "\\Nu",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\nvdash"
        }
      ],
      insertText: "\\nvdash",
      kind: "command",
      name: "\\nvdash",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\nvDash"
        }
      ],
      insertText: "\\nvDash",
      kind: "command",
      name: "\\nvDash",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\nVdash"
        }
      ],
      insertText: "\\nVdash",
      kind: "command",
      name: "\\nVdash",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\nVDash"
        }
      ],
      insertText: "\\nVDash",
      kind: "command",
      name: "\\nVDash",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\nwarrow"
        }
      ],
      insertText: "\\nwarrow",
      kind: "command",
      name: "\\nwarrow",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\text{\\o}"
        }
      ],
      insertText: "\\o",
      kind: "command",
      name: "\\o",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\text{\\O}"
        }
      ],
      insertText: "\\O",
      kind: "command",
      name: "\\O",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\odot"
        }
      ],
      insertText: "\\odot",
      kind: "command",
      name: "\\odot",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\text{\\oe}"
        }
      ],
      insertText: "\\oe",
      kind: "command",
      name: "\\oe",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\text{\\OE}"
        }
      ],
      insertText: "\\OE",
      kind: "command",
      name: "\\OE",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\oiiint"
        }
      ],
      insertText: "\\oiiint",
      kind: "command",
      name: "\\oiiint",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\oiint"
        }
      ],
      insertText: "\\oiint",
      kind: "command",
      name: "\\oiint",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\oint"
        }
      ],
      insertText: "\\oint",
      kind: "command",
      name: "\\oint",
      safety: "safe",
      tier: "extended"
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
      safety: "safe",
      tier: "core"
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
      safety: "safe",
      tier: "core"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\omicron"
        }
      ],
      insertText: "\\omicron",
      kind: "command",
      name: "\\omicron",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\Omicron"
        }
      ],
      insertText: "\\Omicron",
      kind: "command",
      name: "\\Omicron",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\ominus"
        }
      ],
      insertText: "\\ominus",
      kind: "command",
      name: "\\ominus",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\operatorname{x}"
        }
      ],
      insertText: "\\operatorname{}",
      kind: "command",
      name: "\\operatorname",
      safety: "safe",
      snippetTemplate: "\\operatorname{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\operatornamewithlimits{x}"
        }
      ],
      insertText: "\\operatornamewithlimits{}",
      kind: "command",
      name: "\\operatornamewithlimits",
      safety: "safe",
      snippetTemplate: "\\operatornamewithlimits{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\oplus"
        }
      ],
      insertText: "\\oplus",
      kind: "command",
      name: "\\oplus",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\orange{x}"
        }
      ],
      insertText: "\\orange{}",
      kind: "command",
      name: "\\orange",
      safety: "safe",
      snippetTemplate: "\\orange{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\ordinarycolon"
        }
      ],
      insertText: "\\ordinarycolon",
      kind: "command",
      name: "\\ordinarycolon",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\oslash"
        }
      ],
      insertText: "\\oslash",
      kind: "command",
      name: "\\oslash",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\otimes"
        }
      ],
      insertText: "\\otimes",
      kind: "command",
      name: "\\otimes",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "fractions",
      completionEligible: true,
      examples: [
        {
          input: "\\over"
        }
      ],
      insertText: "\\over",
      kind: "command",
      name: "\\over",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "braces",
      completionEligible: true,
      examples: [
        {
          input: "\\overbrace{x}"
        }
      ],
      insertText: "\\overbrace{}",
      kind: "command",
      name: "\\overbrace",
      safety: "safe",
      snippetTemplate: "\\overbrace{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "braces",
      completionEligible: true,
      examples: [
        {
          input: "\\overbracket{x}"
        }
      ],
      insertText: "\\overbracket{}",
      kind: "command",
      name: "\\overbracket",
      safety: "safe",
      snippetTemplate: "\\overbracket{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "accents",
      completionEligible: true,
      examples: [
        {
          input: "\\overgroup{x}"
        }
      ],
      insertText: "\\overgroup{}",
      kind: "command",
      name: "\\overgroup",
      safety: "safe",
      snippetTemplate: "\\overgroup{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "accents",
      completionEligible: true,
      examples: [
        {
          input: "\\overleftarrow{x}"
        }
      ],
      insertText: "\\overleftarrow{}",
      kind: "command",
      name: "\\overleftarrow",
      safety: "safe",
      snippetTemplate: "\\overleftarrow{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "accents",
      completionEligible: true,
      examples: [
        {
          input: "\\overleftharpoon{x}"
        }
      ],
      insertText: "\\overleftharpoon{}",
      kind: "command",
      name: "\\overleftharpoon",
      safety: "safe",
      snippetTemplate: "\\overleftharpoon{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "accents",
      completionEligible: true,
      examples: [
        {
          input: "\\overleftrightarrow{x}"
        }
      ],
      insertText: "\\overleftrightarrow{}",
      kind: "command",
      name: "\\overleftrightarrow",
      safety: "safe",
      snippetTemplate: "\\overleftrightarrow{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "accents",
      completionEligible: true,
      examples: [
        {
          input: "\\overline{x}"
        }
      ],
      insertText: "\\overline{}",
      kind: "command",
      name: "\\overline",
      safety: "safe",
      snippetTemplate: "\\overline{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "accents",
      completionEligible: true,
      examples: [
        {
          input: "\\overlinesegment{x}"
        }
      ],
      insertText: "\\overlinesegment{}",
      kind: "command",
      name: "\\overlinesegment",
      safety: "safe",
      snippetTemplate: "\\overlinesegment{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "accents",
      completionEligible: true,
      examples: [
        {
          input: "\\overrightarrow{x}"
        }
      ],
      insertText: "\\overrightarrow{}",
      kind: "command",
      name: "\\overrightarrow",
      safety: "safe",
      snippetTemplate: "\\overrightarrow{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "accents",
      completionEligible: true,
      examples: [
        {
          input: "\\Overrightarrow{x}"
        }
      ],
      insertText: "\\Overrightarrow{}",
      kind: "command",
      name: "\\Overrightarrow",
      safety: "safe",
      snippetTemplate: "\\Overrightarrow{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "accents",
      completionEligible: true,
      examples: [
        {
          input: "\\overrightharpoon{x}"
        }
      ],
      insertText: "\\overrightharpoon{}",
      kind: "command",
      name: "\\overrightharpoon",
      safety: "safe",
      snippetTemplate: "\\overrightharpoon{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        },
        {
          kind: "required",
          name: "argument2",
          placeholder: "x"
        }
      ],
      category: "classes",
      completionEligible: true,
      examples: [
        {
          input: "\\overset{x}{x}"
        }
      ],
      insertText: "\\overset{}{}",
      kind: "command",
      name: "\\overset",
      safety: "safe",
      snippetTemplate: "\\overset{${1}}{${2}}",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\owns"
        }
      ],
      insertText: "\\owns",
      kind: "command",
      name: "\\owns",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\P"
        }
      ],
      insertText: "\\P",
      kind: "command",
      name: "\\P",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\parallel"
        }
      ],
      insertText: "\\parallel",
      kind: "command",
      name: "\\parallel",
      safety: "safe",
      tier: "extended"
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
      safety: "safe",
      tier: "core"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\perp"
        }
      ],
      insertText: "\\perp",
      kind: "command",
      name: "\\perp",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "layout",
      completionEligible: true,
      examples: [
        {
          input: "\\phantom{x}"
        }
      ],
      insertText: "\\phantom{}",
      kind: "command",
      name: "\\phantom",
      safety: "safe",
      snippetTemplate: "\\phantom{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "enclosures",
      completionEligible: true,
      examples: [
        {
          input: "\\phase{x}"
        }
      ],
      insertText: "\\phase{}",
      kind: "command",
      name: "\\phase",
      safety: "safe",
      snippetTemplate: "\\phase{${1}}",
      tier: "extended"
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
      safety: "safe",
      tier: "core"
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
      safety: "safe",
      tier: "core"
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
      safety: "safe",
      tier: "core"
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
      safety: "safe",
      tier: "core"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\pink{x}"
        }
      ],
      insertText: "\\pink{}",
      kind: "command",
      name: "\\pink",
      safety: "safe",
      snippetTemplate: "\\pink{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\pitchfork"
        }
      ],
      insertText: "\\pitchfork",
      kind: "command",
      name: "\\pitchfork",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\plim"
        }
      ],
      insertText: "\\plim",
      kind: "command",
      name: "\\plim",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\plusmn"
        }
      ],
      insertText: "\\plusmn",
      kind: "command",
      name: "\\plusmn",
      safety: "safe",
      tier: "extended"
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
      safety: "safe",
      tier: "core"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "styling",
      completionEligible: true,
      examples: [
        {
          input: "\\pmb{x}"
        }
      ],
      insertText: "\\pmb{}",
      kind: "command",
      name: "\\pmb",
      safety: "safe",
      snippetTemplate: "\\pmb{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\pmod{x}"
        }
      ],
      insertText: "\\pmod{}",
      kind: "command",
      name: "\\pmod",
      safety: "safe",
      snippetTemplate: "\\pmod{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\pod{x}"
        }
      ],
      insertText: "\\pod{}",
      kind: "command",
      name: "\\pod",
      safety: "safe",
      snippetTemplate: "\\pod{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\pounds"
        }
      ],
      insertText: "\\pounds",
      kind: "command",
      name: "\\pounds",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\Pr"
        }
      ],
      insertText: "\\Pr",
      kind: "command",
      name: "\\Pr",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\prec"
        }
      ],
      insertText: "\\prec",
      kind: "command",
      name: "\\prec",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\precapprox"
        }
      ],
      insertText: "\\precapprox",
      kind: "command",
      name: "\\precapprox",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\preccurlyeq"
        }
      ],
      insertText: "\\preccurlyeq",
      kind: "command",
      name: "\\preccurlyeq",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\preceq"
        }
      ],
      insertText: "\\preceq",
      kind: "command",
      name: "\\preceq",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\precnapprox"
        }
      ],
      insertText: "\\precnapprox",
      kind: "command",
      name: "\\precnapprox",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\precneqq"
        }
      ],
      insertText: "\\precneqq",
      kind: "command",
      name: "\\precneqq",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\precnsim"
        }
      ],
      insertText: "\\precnsim",
      kind: "command",
      name: "\\precnsim",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\precsim"
        }
      ],
      insertText: "\\precsim",
      kind: "command",
      name: "\\precsim",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\prime"
        }
      ],
      insertText: "\\prime",
      kind: "command",
      name: "\\prime",
      safety: "safe",
      tier: "extended"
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
      snippetTemplate: "\\prod_{${1}}^{${2}}",
      tier: "core"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\projlim"
        }
      ],
      insertText: "\\projlim",
      kind: "command",
      name: "\\projlim",
      safety: "safe",
      tier: "extended"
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
      safety: "safe",
      tier: "core"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        },
        {
          kind: "required",
          name: "argument2",
          placeholder: "x"
        }
      ],
      category: "macro-definition",
      completionEligible: false,
      examples: [
        {
          input: "\\providecommand{x}{x}"
        }
      ],
      insertText: "\\providecommand{x}{x}",
      kind: "command",
      name: "\\providecommand",
      safety: "safe",
      snippetTemplate: "\\providecommand{${1}}{${2}}",
      tier: "extended"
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
      safety: "safe",
      tier: "core"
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
      safety: "safe",
      tier: "core"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\purple{x}"
        }
      ],
      insertText: "\\purple{}",
      kind: "command",
      name: "\\purple",
      safety: "safe",
      snippetTemplate: "\\purple{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\purpleA{x}"
        }
      ],
      insertText: "\\purpleA{}",
      kind: "command",
      name: "\\purpleA",
      safety: "safe",
      snippetTemplate: "\\purpleA{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\purpleB{x}"
        }
      ],
      insertText: "\\purpleB{}",
      kind: "command",
      name: "\\purpleB",
      safety: "safe",
      snippetTemplate: "\\purpleB{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\purpleC{x}"
        }
      ],
      insertText: "\\purpleC{}",
      kind: "command",
      name: "\\purpleC",
      safety: "safe",
      snippetTemplate: "\\purpleC{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\purpleD{x}"
        }
      ],
      insertText: "\\purpleD{}",
      kind: "command",
      name: "\\purpleD",
      safety: "safe",
      snippetTemplate: "\\purpleD{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\purpleE{x}"
        }
      ],
      insertText: "\\purpleE{}",
      kind: "command",
      name: "\\purpleE",
      safety: "safe",
      snippetTemplate: "\\purpleE{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\qquad"
        }
      ],
      insertText: "\\qquad",
      kind: "command",
      name: "\\qquad",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\quad"
        }
      ],
      insertText: "\\quad",
      kind: "command",
      name: "\\quad",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "accents",
      completionEligible: true,
      examples: [
        {
          input: "\\text{\\r{x}}"
        }
      ],
      insertText: "\\r",
      kind: "command",
      name: "\\r",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\R"
        }
      ],
      insertText: "\\R",
      kind: "command",
      name: "\\R",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "1em"
        },
        {
          kind: "required",
          name: "argument2",
          placeholder: "1em"
        }
      ],
      category: "layout",
      completionEligible: true,
      examples: [
        {
          input: "\\raisebox{1em}{1em}"
        }
      ],
      insertText: "\\raisebox{}{}",
      kind: "command",
      name: "\\raisebox",
      safety: "safe",
      snippetTemplate: "\\raisebox{${1}}{${2}}",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\rang"
        }
      ],
      insertText: "\\rang",
      kind: "command",
      name: "\\rang",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "delimiters",
      completionEligible: true,
      examples: [
        {
          input: "\\rangle"
        }
      ],
      insertText: "\\rangle",
      kind: "command",
      name: "\\rangle",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\rarr"
        }
      ],
      insertText: "\\rarr",
      kind: "command",
      name: "\\rarr",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\rArr"
        }
      ],
      insertText: "\\rArr",
      kind: "command",
      name: "\\rArr",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\Rarr"
        }
      ],
      insertText: "\\Rarr",
      kind: "command",
      name: "\\Rarr",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\ratio"
        }
      ],
      insertText: "\\ratio",
      kind: "command",
      name: "\\ratio",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "delimiters",
      completionEligible: true,
      examples: [
        {
          input: "\\rbrace"
        }
      ],
      insertText: "\\rbrace",
      kind: "command",
      name: "\\rbrace",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\rBrace"
        }
      ],
      insertText: "\\rBrace",
      kind: "command",
      name: "\\rBrace",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "delimiters",
      completionEligible: true,
      examples: [
        {
          input: "\\rbrack"
        }
      ],
      insertText: "\\rbrack",
      kind: "command",
      name: "\\rbrack",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "delimiters",
      completionEligible: true,
      examples: [
        {
          input: "\\rceil"
        }
      ],
      insertText: "\\rceil",
      kind: "command",
      name: "\\rceil",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\Re"
        }
      ],
      insertText: "\\Re",
      kind: "command",
      name: "\\Re",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\real"
        }
      ],
      insertText: "\\real",
      kind: "command",
      name: "\\real",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\reals"
        }
      ],
      insertText: "\\reals",
      kind: "command",
      name: "\\reals",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\Reals"
        }
      ],
      insertText: "\\Reals",
      kind: "command",
      name: "\\Reals",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\red{x}"
        }
      ],
      insertText: "\\red{}",
      kind: "command",
      name: "\\red",
      safety: "safe",
      snippetTemplate: "\\red{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\redA{x}"
        }
      ],
      insertText: "\\redA{}",
      kind: "command",
      name: "\\redA",
      safety: "safe",
      snippetTemplate: "\\redA{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\redB{x}"
        }
      ],
      insertText: "\\redB{}",
      kind: "command",
      name: "\\redB",
      safety: "safe",
      snippetTemplate: "\\redB{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\redC{x}"
        }
      ],
      insertText: "\\redC{}",
      kind: "command",
      name: "\\redC",
      safety: "safe",
      snippetTemplate: "\\redC{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\redD{x}"
        }
      ],
      insertText: "\\redD{}",
      kind: "command",
      name: "\\redD",
      safety: "safe",
      snippetTemplate: "\\redD{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\redE{x}"
        }
      ],
      insertText: "\\redE{}",
      kind: "command",
      name: "\\redE",
      safety: "safe",
      snippetTemplate: "\\redE{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "layout",
      completionEligible: true,
      examples: [
        {
          input: "\\reflectbox{x}"
        }
      ],
      insertText: "\\reflectbox{}",
      kind: "command",
      name: "\\reflectbox",
      safety: "safe",
      snippetTemplate: "\\reflectbox{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macro-internals",
      completionEligible: false,
      examples: [
        {
          input: "\\relax"
        }
      ],
      insertText: "\\relax",
      kind: "command",
      name: "\\relax",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        },
        {
          kind: "required",
          name: "argument2",
          placeholder: "x"
        }
      ],
      category: "macro-definition",
      completionEligible: false,
      examples: [
        {
          input: "\\renewcommand{x}{x}"
        }
      ],
      insertText: "\\renewcommand{x}{x}",
      kind: "command",
      name: "\\renewcommand",
      safety: "safe",
      snippetTemplate: "\\renewcommand{${1}}{${2}}",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\restriction"
        }
      ],
      insertText: "\\restriction",
      kind: "command",
      name: "\\restriction",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "delimiters",
      completionEligible: true,
      examples: [
        {
          input: "\\rfloor"
        }
      ],
      insertText: "\\rfloor",
      kind: "command",
      name: "\\rfloor",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "delimiters",
      completionEligible: true,
      examples: [
        {
          input: "\\rgroup"
        }
      ],
      insertText: "\\rgroup",
      kind: "command",
      name: "\\rgroup",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\rhd"
        }
      ],
      insertText: "\\rhd",
      kind: "command",
      name: "\\rhd",
      safety: "safe",
      tier: "extended"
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
      safety: "safe",
      tier: "core"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\Rho"
        }
      ],
      insertText: "\\Rho",
      kind: "command",
      name: "\\Rho",
      safety: "safe",
      tier: "extended"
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
      safety: "safe",
      tier: "core"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\rightarrow"
        }
      ],
      insertText: "\\rightarrow",
      kind: "command",
      name: "\\rightarrow",
      safety: "safe",
      tier: "extended"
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
      safety: "safe",
      tier: "core"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\rightarrowtail"
        }
      ],
      insertText: "\\rightarrowtail",
      kind: "command",
      name: "\\rightarrowtail",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\rightharpoondown"
        }
      ],
      insertText: "\\rightharpoondown",
      kind: "command",
      name: "\\rightharpoondown",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\rightharpoonup"
        }
      ],
      insertText: "\\rightharpoonup",
      kind: "command",
      name: "\\rightharpoonup",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\rightleftarrows"
        }
      ],
      insertText: "\\rightleftarrows",
      kind: "command",
      name: "\\rightleftarrows",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\rightleftharpoons"
        }
      ],
      insertText: "\\rightleftharpoons",
      kind: "command",
      name: "\\rightleftharpoons",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\rightrightarrows"
        }
      ],
      insertText: "\\rightrightarrows",
      kind: "command",
      name: "\\rightrightarrows",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\rightsquigarrow"
        }
      ],
      insertText: "\\rightsquigarrow",
      kind: "command",
      name: "\\rightsquigarrow",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\rightthreetimes"
        }
      ],
      insertText: "\\rightthreetimes",
      kind: "command",
      name: "\\rightthreetimes",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\risingdotseq"
        }
      ],
      insertText: "\\risingdotseq",
      kind: "command",
      name: "\\risingdotseq",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\rlap{x}"
        }
      ],
      insertText: "\\rlap{}",
      kind: "command",
      name: "\\rlap",
      safety: "safe",
      snippetTemplate: "\\rlap{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "styling",
      completionEligible: true,
      examples: [
        {
          input: "\\rm"
        }
      ],
      insertText: "\\rm",
      kind: "command",
      name: "\\rm",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "delimiters",
      completionEligible: true,
      examples: [
        {
          input: "\\rmoustache"
        }
      ],
      insertText: "\\rmoustache",
      kind: "command",
      name: "\\rmoustache",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "delimiters",
      completionEligible: true,
      examples: [
        {
          input: "\\rparen"
        }
      ],
      insertText: "\\rparen",
      kind: "command",
      name: "\\rparen",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\rq"
        }
      ],
      insertText: "\\rq",
      kind: "command",
      name: "\\rq",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\rrbracket"
        }
      ],
      insertText: "\\rrbracket",
      kind: "command",
      name: "\\rrbracket",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\Rrightarrow"
        }
      ],
      insertText: "\\Rrightarrow",
      kind: "command",
      name: "\\Rrightarrow",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\Rsh"
        }
      ],
      insertText: "\\Rsh",
      kind: "command",
      name: "\\Rsh",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\rtimes"
        }
      ],
      insertText: "\\rtimes",
      kind: "command",
      name: "\\rtimes",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "1em"
        },
        {
          kind: "required",
          name: "argument2",
          placeholder: "1em"
        }
      ],
      category: "spacing",
      completionEligible: true,
      examples: [
        {
          input: "\\rule{1em}{1em}"
        }
      ],
      insertText: "\\rule{}{}",
      kind: "command",
      name: "\\rule",
      safety: "safe",
      snippetTemplate: "\\rule{${1}}{${2}}",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "delimiters",
      completionEligible: true,
      examples: [
        {
          input: "\\rvert"
        }
      ],
      insertText: "\\rvert",
      kind: "command",
      name: "\\rvert",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "delimiters",
      completionEligible: true,
      examples: [
        {
          input: "\\rVert"
        }
      ],
      insertText: "\\rVert",
      kind: "command",
      name: "\\rVert",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\S"
        }
      ],
      insertText: "\\S",
      kind: "command",
      name: "\\S",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "sizing",
      completionEligible: true,
      examples: [
        {
          input: "\\scriptscriptstyle"
        }
      ],
      insertText: "\\scriptscriptstyle",
      kind: "command",
      name: "\\scriptscriptstyle",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "sizing",
      completionEligible: true,
      examples: [
        {
          input: "\\scriptsize"
        }
      ],
      insertText: "\\scriptsize",
      kind: "command",
      name: "\\scriptsize",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "sizing",
      completionEligible: true,
      examples: [
        {
          input: "\\scriptstyle"
        }
      ],
      insertText: "\\scriptstyle",
      kind: "command",
      name: "\\scriptstyle",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\sdot"
        }
      ],
      insertText: "\\sdot",
      kind: "command",
      name: "\\sdot",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\searrow"
        }
      ],
      insertText: "\\searrow",
      kind: "command",
      name: "\\searrow",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\sec"
        }
      ],
      insertText: "\\sec",
      kind: "command",
      name: "\\sec",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\sect"
        }
      ],
      insertText: "\\sect",
      kind: "command",
      name: "\\sect",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\set{x}"
        }
      ],
      insertText: "\\set{}",
      kind: "command",
      name: "\\set",
      safety: "safe",
      snippetTemplate: "\\set{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\Set{x}"
        }
      ],
      insertText: "\\Set{}",
      kind: "command",
      name: "\\Set",
      safety: "safe",
      snippetTemplate: "\\Set{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\setminus"
        }
      ],
      insertText: "\\setminus",
      kind: "command",
      name: "\\setminus",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "styling",
      completionEligible: true,
      examples: [
        {
          input: "\\sf"
        }
      ],
      insertText: "\\sf",
      kind: "command",
      name: "\\sf",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\sh"
        }
      ],
      insertText: "\\sh",
      kind: "command",
      name: "\\sh",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\sharp"
        }
      ],
      insertText: "\\sharp",
      kind: "command",
      name: "\\sharp",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\shortmid"
        }
      ],
      insertText: "\\shortmid",
      kind: "command",
      name: "\\shortmid",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\shortparallel"
        }
      ],
      insertText: "\\shortparallel",
      kind: "command",
      name: "\\shortparallel",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\show"
        }
      ],
      insertText: "\\show",
      kind: "command",
      name: "\\show",
      safety: "safe",
      tier: "extended"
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
      safety: "safe",
      tier: "core"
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
      safety: "safe",
      tier: "core"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\sim"
        }
      ],
      insertText: "\\sim",
      kind: "command",
      name: "\\sim",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\simcolon"
        }
      ],
      insertText: "\\simcolon",
      kind: "command",
      name: "\\simcolon",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\simcoloncolon"
        }
      ],
      insertText: "\\simcoloncolon",
      kind: "command",
      name: "\\simcoloncolon",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\simeq"
        }
      ],
      insertText: "\\simeq",
      kind: "command",
      name: "\\simeq",
      safety: "safe",
      tier: "extended"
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
      safety: "safe",
      tier: "core"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\sinh"
        }
      ],
      insertText: "\\sinh",
      kind: "command",
      name: "\\sinh",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "sizing",
      completionEligible: true,
      examples: [
        {
          input: "\\sixptsize"
        }
      ],
      insertText: "\\sixptsize",
      kind: "command",
      name: "\\sixptsize",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "sizing",
      completionEligible: true,
      examples: [
        {
          input: "\\small"
        }
      ],
      insertText: "\\small",
      kind: "command",
      name: "\\small",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\smallfrown"
        }
      ],
      insertText: "\\smallfrown",
      kind: "command",
      name: "\\smallfrown",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\smallint"
        }
      ],
      insertText: "\\smallint",
      kind: "command",
      name: "\\smallint",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\smallsetminus"
        }
      ],
      insertText: "\\smallsetminus",
      kind: "command",
      name: "\\smallsetminus",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\smallsmile"
        }
      ],
      insertText: "\\smallsmile",
      kind: "command",
      name: "\\smallsmile",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "layout",
      completionEligible: true,
      examples: [
        {
          input: "\\smash{x}"
        }
      ],
      insertText: "\\smash{}",
      kind: "command",
      name: "\\smash",
      safety: "safe",
      snippetTemplate: "\\smash{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\smile"
        }
      ],
      insertText: "\\smile",
      kind: "command",
      name: "\\smile",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "enclosures",
      completionEligible: true,
      examples: [
        {
          input: "\\text{\\sout{x}}"
        }
      ],
      insertText: "\\sout",
      kind: "command",
      name: "\\sout",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "spacing",
      completionEligible: true,
      examples: [
        {
          input: "\\space"
        }
      ],
      insertText: "\\space",
      kind: "command",
      name: "\\space",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\spades"
        }
      ],
      insertText: "\\spades",
      kind: "command",
      name: "\\spades",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\spadesuit"
        }
      ],
      insertText: "\\spadesuit",
      kind: "command",
      name: "\\spadesuit",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\sphericalangle"
        }
      ],
      insertText: "\\sphericalangle",
      kind: "command",
      name: "\\sphericalangle",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\sqcap"
        }
      ],
      insertText: "\\sqcap",
      kind: "command",
      name: "\\sqcap",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\sqcup"
        }
      ],
      insertText: "\\sqcup",
      kind: "command",
      name: "\\sqcup",
      safety: "safe",
      tier: "extended"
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
      snippetTemplate: "\\sqrt{${1}}",
      tier: "core"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\sqsubset"
        }
      ],
      insertText: "\\sqsubset",
      kind: "command",
      name: "\\sqsubset",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\sqsubseteq"
        }
      ],
      insertText: "\\sqsubseteq",
      kind: "command",
      name: "\\sqsubseteq",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\sqsupset"
        }
      ],
      insertText: "\\sqsupset",
      kind: "command",
      name: "\\sqsupset",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\sqsupseteq"
        }
      ],
      insertText: "\\sqsupseteq",
      kind: "command",
      name: "\\sqsupseteq",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\square"
        }
      ],
      insertText: "\\square",
      kind: "command",
      name: "\\square",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\text{\\ss}"
        }
      ],
      insertText: "\\ss",
      kind: "command",
      name: "\\ss",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        },
        {
          kind: "required",
          name: "argument2",
          placeholder: "x"
        }
      ],
      category: "classes",
      completionEligible: true,
      examples: [
        {
          input: "\\stackrel{x}{x}"
        }
      ],
      insertText: "\\stackrel{}{}",
      kind: "command",
      name: "\\stackrel",
      safety: "safe",
      snippetTemplate: "\\stackrel{${1}}{${2}}",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\star"
        }
      ],
      insertText: "\\star",
      kind: "command",
      name: "\\star",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\sub"
        }
      ],
      insertText: "\\sub",
      kind: "command",
      name: "\\sub",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\sube"
        }
      ],
      insertText: "\\sube",
      kind: "command",
      name: "\\sube",
      safety: "safe",
      tier: "extended"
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
      safety: "safe",
      tier: "core"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\Subset"
        }
      ],
      insertText: "\\Subset",
      kind: "command",
      name: "\\Subset",
      safety: "safe",
      tier: "extended"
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
      safety: "safe",
      tier: "core"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\subseteqq"
        }
      ],
      insertText: "\\subseteqq",
      kind: "command",
      name: "\\subseteqq",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\subsetneq"
        }
      ],
      insertText: "\\subsetneq",
      kind: "command",
      name: "\\subsetneq",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\subsetneqq"
        }
      ],
      insertText: "\\subsetneqq",
      kind: "command",
      name: "\\subsetneqq",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\substack{x}"
        }
      ],
      insertText: "\\substack{}",
      kind: "command",
      name: "\\substack",
      safety: "safe",
      snippetTemplate: "\\substack{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\succ"
        }
      ],
      insertText: "\\succ",
      kind: "command",
      name: "\\succ",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\succapprox"
        }
      ],
      insertText: "\\succapprox",
      kind: "command",
      name: "\\succapprox",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\succcurlyeq"
        }
      ],
      insertText: "\\succcurlyeq",
      kind: "command",
      name: "\\succcurlyeq",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\succeq"
        }
      ],
      insertText: "\\succeq",
      kind: "command",
      name: "\\succeq",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\succnapprox"
        }
      ],
      insertText: "\\succnapprox",
      kind: "command",
      name: "\\succnapprox",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\succneqq"
        }
      ],
      insertText: "\\succneqq",
      kind: "command",
      name: "\\succneqq",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\succnsim"
        }
      ],
      insertText: "\\succnsim",
      kind: "command",
      name: "\\succnsim",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\succsim"
        }
      ],
      insertText: "\\succsim",
      kind: "command",
      name: "\\succsim",
      safety: "safe",
      tier: "extended"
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
      snippetTemplate: "\\sum_{${1}}^{${2}}",
      tier: "core"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\sup"
        }
      ],
      insertText: "\\sup",
      kind: "command",
      name: "\\sup",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\supe"
        }
      ],
      insertText: "\\supe",
      kind: "command",
      name: "\\supe",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\supset"
        }
      ],
      insertText: "\\supset",
      kind: "command",
      name: "\\supset",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\Supset"
        }
      ],
      insertText: "\\Supset",
      kind: "command",
      name: "\\Supset",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\supseteq"
        }
      ],
      insertText: "\\supseteq",
      kind: "command",
      name: "\\supseteq",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\supseteqq"
        }
      ],
      insertText: "\\supseteqq",
      kind: "command",
      name: "\\supseteqq",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\supsetneq"
        }
      ],
      insertText: "\\supsetneq",
      kind: "command",
      name: "\\supsetneq",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\supsetneqq"
        }
      ],
      insertText: "\\supsetneqq",
      kind: "command",
      name: "\\supsetneqq",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\surd"
        }
      ],
      insertText: "\\surd",
      kind: "command",
      name: "\\surd",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\swarrow"
        }
      ],
      insertText: "\\swarrow",
      kind: "command",
      name: "\\swarrow",
      safety: "safe",
      tier: "extended"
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
      safety: "safe",
      tier: "core"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\tanh"
        }
      ],
      insertText: "\\tanh",
      kind: "command",
      name: "\\tanh",
      safety: "safe",
      tier: "extended"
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
      safety: "safe",
      tier: "core"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\Tau"
        }
      ],
      insertText: "\\Tau",
      kind: "command",
      name: "\\Tau",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        },
        {
          kind: "required",
          name: "argument2",
          placeholder: "x"
        }
      ],
      category: "fractions",
      completionEligible: true,
      examples: [
        {
          input: "\\tbinom{x}{x}"
        }
      ],
      insertText: "\\tbinom{}{}",
      kind: "command",
      name: "\\tbinom",
      safety: "safe",
      snippetTemplate: "\\tbinom{${1}}{${2}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\tealA{x}"
        }
      ],
      insertText: "\\tealA{}",
      kind: "command",
      name: "\\tealA",
      safety: "safe",
      snippetTemplate: "\\tealA{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\tealB{x}"
        }
      ],
      insertText: "\\tealB{}",
      kind: "command",
      name: "\\tealB",
      safety: "safe",
      snippetTemplate: "\\tealB{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\tealC{x}"
        }
      ],
      insertText: "\\tealC{}",
      kind: "command",
      name: "\\tealC",
      safety: "safe",
      snippetTemplate: "\\tealC{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\tealD{x}"
        }
      ],
      insertText: "\\tealD{}",
      kind: "command",
      name: "\\tealD",
      safety: "safe",
      snippetTemplate: "\\tealD{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\tealE{x}"
        }
      ],
      insertText: "\\tealE{}",
      kind: "command",
      name: "\\tealE",
      safety: "safe",
      snippetTemplate: "\\tealE{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\TeX"
        }
      ],
      insertText: "\\TeX",
      kind: "command",
      name: "\\TeX",
      safety: "safe",
      tier: "extended"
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
      snippetTemplate: "\\text{${1}}",
      tier: "core"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\text{\\textasciicircum}"
        }
      ],
      insertText: "\\textasciicircum",
      kind: "command",
      name: "\\textasciicircum",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "other",
      completionEligible: true,
      examples: [
        {
          input: "\\text{\\textasciitilde}"
        }
      ],
      insertText: "\\textasciitilde",
      kind: "command",
      name: "\\textasciitilde",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\text{\\textbackslash}"
        }
      ],
      insertText: "\\textbackslash",
      kind: "command",
      name: "\\textbackslash",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\text{\\textbar}"
        }
      ],
      insertText: "\\textbar",
      kind: "command",
      name: "\\textbar",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\text{\\textbardbl}"
        }
      ],
      insertText: "\\textbardbl",
      kind: "command",
      name: "\\textbardbl",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "text",
      completionEligible: true,
      examples: [
        {
          input: "\\textbf{x}"
        }
      ],
      insertText: "\\textbf{}",
      kind: "command",
      name: "\\textbf",
      safety: "safe",
      snippetTemplate: "\\textbf{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\text{\\textbraceleft}"
        }
      ],
      insertText: "\\textbraceleft",
      kind: "command",
      name: "\\textbraceleft",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\text{\\textbraceright}"
        }
      ],
      insertText: "\\textbraceright",
      kind: "command",
      name: "\\textbraceright",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "accents",
      completionEligible: true,
      examples: [
        {
          input: "\\text{\\textcircled{x}}"
        }
      ],
      insertText: "\\textcircled",
      kind: "command",
      name: "\\textcircled",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        },
        {
          kind: "required",
          name: "argument2",
          placeholder: "x"
        }
      ],
      category: "color",
      completionEligible: true,
      examples: [
        {
          input: "\\textcolor{x}{x}"
        }
      ],
      insertText: "\\textcolor{x}{x}",
      kind: "command",
      name: "\\textcolor",
      safety: "safe",
      snippetTemplate: "\\textcolor{${1}}{${2}}",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\text{\\textcopyright}"
        }
      ],
      insertText: "\\textcopyright",
      kind: "command",
      name: "\\textcopyright",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\text{\\textdagger}"
        }
      ],
      insertText: "\\textdagger",
      kind: "command",
      name: "\\textdagger",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\text{\\textdaggerdbl}"
        }
      ],
      insertText: "\\textdaggerdbl",
      kind: "command",
      name: "\\textdaggerdbl",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\text{\\textdegree}"
        }
      ],
      insertText: "\\textdegree",
      kind: "command",
      name: "\\textdegree",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\text{\\textdollar}"
        }
      ],
      insertText: "\\textdollar",
      kind: "command",
      name: "\\textdollar",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\text{\\textellipsis}"
        }
      ],
      insertText: "\\textellipsis",
      kind: "command",
      name: "\\textellipsis",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\text{\\textemdash}"
        }
      ],
      insertText: "\\textemdash",
      kind: "command",
      name: "\\textemdash",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\text{\\textendash}"
        }
      ],
      insertText: "\\textendash",
      kind: "command",
      name: "\\textendash",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\text{\\textgreater}"
        }
      ],
      insertText: "\\textgreater",
      kind: "command",
      name: "\\textgreater",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "text",
      completionEligible: true,
      examples: [
        {
          input: "\\textit{x}"
        }
      ],
      insertText: "\\textit{}",
      kind: "command",
      name: "\\textit",
      safety: "safe",
      snippetTemplate: "\\textit{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\text{\\textless}"
        }
      ],
      insertText: "\\textless",
      kind: "command",
      name: "\\textless",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "text",
      completionEligible: true,
      examples: [
        {
          input: "\\textmd{x}"
        }
      ],
      insertText: "\\textmd{}",
      kind: "command",
      name: "\\textmd",
      safety: "safe",
      snippetTemplate: "\\textmd{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "text",
      completionEligible: true,
      examples: [
        {
          input: "\\textnormal{x}"
        }
      ],
      insertText: "\\textnormal{}",
      kind: "command",
      name: "\\textnormal",
      safety: "safe",
      snippetTemplate: "\\textnormal{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        },
        {
          kind: "required",
          name: "argument2",
          placeholder: "x"
        }
      ],
      category: "macro-internals",
      completionEligible: false,
      examples: [
        {
          input: "\\TextOrMath{x}{x}"
        }
      ],
      insertText: "\\TextOrMath{}{}",
      kind: "command",
      name: "\\TextOrMath",
      safety: "safe",
      snippetTemplate: "\\TextOrMath{${1}}{${2}}",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\text{\\textquotedblleft}"
        }
      ],
      insertText: "\\textquotedblleft",
      kind: "command",
      name: "\\textquotedblleft",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\text{\\textquotedblright}"
        }
      ],
      insertText: "\\textquotedblright",
      kind: "command",
      name: "\\textquotedblright",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\text{\\textquoteleft}"
        }
      ],
      insertText: "\\textquoteleft",
      kind: "command",
      name: "\\textquoteleft",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\text{\\textquoteright}"
        }
      ],
      insertText: "\\textquoteright",
      kind: "command",
      name: "\\textquoteright",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\text{\\textregistered}"
        }
      ],
      insertText: "\\textregistered",
      kind: "command",
      name: "\\textregistered",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "text",
      completionEligible: true,
      examples: [
        {
          input: "\\textrm{x}"
        }
      ],
      insertText: "\\textrm{}",
      kind: "command",
      name: "\\textrm",
      safety: "safe",
      snippetTemplate: "\\textrm{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "text",
      completionEligible: true,
      examples: [
        {
          input: "\\textsf{x}"
        }
      ],
      insertText: "\\textsf{}",
      kind: "command",
      name: "\\textsf",
      safety: "safe",
      snippetTemplate: "\\textsf{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\text{\\textsterling}"
        }
      ],
      insertText: "\\textsterling",
      kind: "command",
      name: "\\textsterling",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "sizing",
      completionEligible: true,
      examples: [
        {
          input: "\\textstyle"
        }
      ],
      insertText: "\\textstyle",
      kind: "command",
      name: "\\textstyle",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "other",
      completionEligible: true,
      examples: [
        {
          input: "\\texttt{x}"
        }
      ],
      insertText: "\\texttt{}",
      kind: "command",
      name: "\\texttt",
      safety: "safe",
      snippetTemplate: "\\texttt{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\text{\\textunderscore}"
        }
      ],
      insertText: "\\textunderscore",
      kind: "command",
      name: "\\textunderscore",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "text",
      completionEligible: true,
      examples: [
        {
          input: "\\textup{x}"
        }
      ],
      insertText: "\\textup{}",
      kind: "command",
      name: "\\textup",
      safety: "safe",
      snippetTemplate: "\\textup{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        },
        {
          kind: "required",
          name: "argument2",
          placeholder: "x"
        }
      ],
      category: "fractions",
      completionEligible: true,
      examples: [
        {
          input: "\\tfrac{x}{x}"
        }
      ],
      insertText: "\\tfrac{}{}",
      kind: "command",
      name: "\\tfrac",
      safety: "safe",
      snippetTemplate: "\\tfrac{${1}}{${2}}",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\tg"
        }
      ],
      insertText: "\\tg",
      kind: "command",
      name: "\\tg",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\th"
        }
      ],
      insertText: "\\th",
      kind: "command",
      name: "\\th",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\therefore"
        }
      ],
      insertText: "\\therefore",
      kind: "command",
      name: "\\therefore",
      safety: "safe",
      tier: "extended"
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
      safety: "safe",
      tier: "core"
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
      safety: "safe",
      tier: "core"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\thetasym"
        }
      ],
      insertText: "\\thetasym",
      kind: "command",
      name: "\\thetasym",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\thickapprox"
        }
      ],
      insertText: "\\thickapprox",
      kind: "command",
      name: "\\thickapprox",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\thicksim"
        }
      ],
      insertText: "\\thicksim",
      kind: "command",
      name: "\\thicksim",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\thickspace"
        }
      ],
      insertText: "\\thickspace",
      kind: "command",
      name: "\\thickspace",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\thinspace"
        }
      ],
      insertText: "\\thinspace",
      kind: "command",
      name: "\\thinspace",
      safety: "safe",
      tier: "extended"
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
      snippetTemplate: "\\tilde{${1}}",
      tier: "core"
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
      safety: "safe",
      tier: "core"
    },
    {
      argumentSlots: [],
      category: "sizing",
      completionEligible: true,
      examples: [
        {
          input: "\\tiny"
        }
      ],
      insertText: "\\tiny",
      kind: "command",
      name: "\\tiny",
      safety: "safe",
      tier: "extended"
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
      safety: "safe",
      tier: "core"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\top"
        }
      ],
      insertText: "\\top",
      kind: "command",
      name: "\\top",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\triangle"
        }
      ],
      insertText: "\\triangle",
      kind: "command",
      name: "\\triangle",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\triangledown"
        }
      ],
      insertText: "\\triangledown",
      kind: "command",
      name: "\\triangledown",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\triangleleft"
        }
      ],
      insertText: "\\triangleleft",
      kind: "command",
      name: "\\triangleleft",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\trianglelefteq"
        }
      ],
      insertText: "\\trianglelefteq",
      kind: "command",
      name: "\\trianglelefteq",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\triangleq"
        }
      ],
      insertText: "\\triangleq",
      kind: "command",
      name: "\\triangleq",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\triangleright"
        }
      ],
      insertText: "\\triangleright",
      kind: "command",
      name: "\\triangleright",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\trianglerighteq"
        }
      ],
      insertText: "\\trianglerighteq",
      kind: "command",
      name: "\\trianglerighteq",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "styling",
      completionEligible: true,
      examples: [
        {
          input: "\\tt"
        }
      ],
      insertText: "\\tt",
      kind: "command",
      name: "\\tt",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\twoheadleftarrow"
        }
      ],
      insertText: "\\twoheadleftarrow",
      kind: "command",
      name: "\\twoheadleftarrow",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\twoheadrightarrow"
        }
      ],
      insertText: "\\twoheadrightarrow",
      kind: "command",
      name: "\\twoheadrightarrow",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "accents",
      completionEligible: true,
      examples: [
        {
          input: "\\text{\\u{x}}"
        }
      ],
      insertText: "\\u",
      kind: "command",
      name: "\\u",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\uarr"
        }
      ],
      insertText: "\\uarr",
      kind: "command",
      name: "\\uarr",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\uArr"
        }
      ],
      insertText: "\\uArr",
      kind: "command",
      name: "\\uArr",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\Uarr"
        }
      ],
      insertText: "\\Uarr",
      kind: "command",
      name: "\\Uarr",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\ulcorner"
        }
      ],
      insertText: "\\ulcorner",
      kind: "command",
      name: "\\ulcorner",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\underbar{x}"
        }
      ],
      insertText: "\\underbar{}",
      kind: "command",
      name: "\\underbar",
      safety: "safe",
      snippetTemplate: "\\underbar{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "braces",
      completionEligible: true,
      examples: [
        {
          input: "\\underbrace{x}"
        }
      ],
      insertText: "\\underbrace{}",
      kind: "command",
      name: "\\underbrace",
      safety: "safe",
      snippetTemplate: "\\underbrace{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "braces",
      completionEligible: true,
      examples: [
        {
          input: "\\underbracket{x}"
        }
      ],
      insertText: "\\underbracket{}",
      kind: "command",
      name: "\\underbracket",
      safety: "safe",
      snippetTemplate: "\\underbracket{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "accents",
      completionEligible: true,
      examples: [
        {
          input: "\\undergroup{x}"
        }
      ],
      insertText: "\\undergroup{}",
      kind: "command",
      name: "\\undergroup",
      safety: "safe",
      snippetTemplate: "\\undergroup{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "accents",
      completionEligible: true,
      examples: [
        {
          input: "\\underleftarrow{x}"
        }
      ],
      insertText: "\\underleftarrow{}",
      kind: "command",
      name: "\\underleftarrow",
      safety: "safe",
      snippetTemplate: "\\underleftarrow{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "accents",
      completionEligible: true,
      examples: [
        {
          input: "\\underleftrightarrow{x}"
        }
      ],
      insertText: "\\underleftrightarrow{}",
      kind: "command",
      name: "\\underleftrightarrow",
      safety: "safe",
      snippetTemplate: "\\underleftrightarrow{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "accents",
      completionEligible: true,
      examples: [
        {
          input: "\\underline{x}"
        }
      ],
      insertText: "\\underline{}",
      kind: "command",
      name: "\\underline",
      safety: "safe",
      snippetTemplate: "\\underline{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "accents",
      completionEligible: true,
      examples: [
        {
          input: "\\underlinesegment{x}"
        }
      ],
      insertText: "\\underlinesegment{}",
      kind: "command",
      name: "\\underlinesegment",
      safety: "safe",
      snippetTemplate: "\\underlinesegment{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "accents",
      completionEligible: true,
      examples: [
        {
          input: "\\underrightarrow{x}"
        }
      ],
      insertText: "\\underrightarrow{}",
      kind: "command",
      name: "\\underrightarrow",
      safety: "safe",
      snippetTemplate: "\\underrightarrow{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        },
        {
          kind: "required",
          name: "argument2",
          placeholder: "x"
        }
      ],
      category: "classes",
      completionEligible: true,
      examples: [
        {
          input: "\\underset{x}{x}"
        }
      ],
      insertText: "\\underset{}{}",
      kind: "command",
      name: "\\underset",
      safety: "safe",
      snippetTemplate: "\\underset{${1}}{${2}}",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\unlhd"
        }
      ],
      insertText: "\\unlhd",
      kind: "command",
      name: "\\unlhd",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\unrhd"
        }
      ],
      insertText: "\\unrhd",
      kind: "command",
      name: "\\unrhd",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "delimiters",
      completionEligible: true,
      examples: [
        {
          input: "\\uparrow"
        }
      ],
      insertText: "\\uparrow",
      kind: "command",
      name: "\\uparrow",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "delimiters",
      completionEligible: true,
      examples: [
        {
          input: "\\Uparrow"
        }
      ],
      insertText: "\\Uparrow",
      kind: "command",
      name: "\\Uparrow",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "delimiters",
      completionEligible: true,
      examples: [
        {
          input: "\\updownarrow"
        }
      ],
      insertText: "\\updownarrow",
      kind: "command",
      name: "\\updownarrow",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "delimiters",
      completionEligible: true,
      examples: [
        {
          input: "\\Updownarrow"
        }
      ],
      insertText: "\\Updownarrow",
      kind: "command",
      name: "\\Updownarrow",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\upharpoonleft"
        }
      ],
      insertText: "\\upharpoonleft",
      kind: "command",
      name: "\\upharpoonleft",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\upharpoonright"
        }
      ],
      insertText: "\\upharpoonright",
      kind: "command",
      name: "\\upharpoonright",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\uplus"
        }
      ],
      insertText: "\\uplus",
      kind: "command",
      name: "\\uplus",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\upsilon"
        }
      ],
      insertText: "\\upsilon",
      kind: "command",
      name: "\\upsilon",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\Upsilon"
        }
      ],
      insertText: "\\Upsilon",
      kind: "command",
      name: "\\Upsilon",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\upuparrows"
        }
      ],
      insertText: "\\upuparrows",
      kind: "command",
      name: "\\upuparrows",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\urcorner"
        }
      ],
      insertText: "\\urcorner",
      kind: "command",
      name: "\\urcorner",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "accents",
      completionEligible: true,
      examples: [
        {
          input: "\\utilde{x}"
        }
      ],
      insertText: "\\utilde{}",
      kind: "command",
      name: "\\utilde",
      safety: "safe",
      snippetTemplate: "\\utilde{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "accents",
      completionEligible: true,
      examples: [
        {
          input: "\\text{\\v{x}}"
        }
      ],
      insertText: "\\v",
      kind: "command",
      name: "\\v",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\varDelta"
        }
      ],
      insertText: "\\varDelta",
      kind: "command",
      name: "\\varDelta",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\varepsilon"
        }
      ],
      insertText: "\\varepsilon",
      kind: "command",
      name: "\\varepsilon",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\varGamma"
        }
      ],
      insertText: "\\varGamma",
      kind: "command",
      name: "\\varGamma",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\varinjlim"
        }
      ],
      insertText: "\\varinjlim",
      kind: "command",
      name: "\\varinjlim",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\varkappa"
        }
      ],
      insertText: "\\varkappa",
      kind: "command",
      name: "\\varkappa",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\varLambda"
        }
      ],
      insertText: "\\varLambda",
      kind: "command",
      name: "\\varLambda",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\varliminf"
        }
      ],
      insertText: "\\varliminf",
      kind: "command",
      name: "\\varliminf",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\varlimsup"
        }
      ],
      insertText: "\\varlimsup",
      kind: "command",
      name: "\\varlimsup",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\varnothing"
        }
      ],
      insertText: "\\varnothing",
      kind: "command",
      name: "\\varnothing",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\varOmega"
        }
      ],
      insertText: "\\varOmega",
      kind: "command",
      name: "\\varOmega",
      safety: "safe",
      tier: "extended"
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
      safety: "safe",
      tier: "core"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\varPhi"
        }
      ],
      insertText: "\\varPhi",
      kind: "command",
      name: "\\varPhi",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\varpi"
        }
      ],
      insertText: "\\varpi",
      kind: "command",
      name: "\\varpi",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\varPi"
        }
      ],
      insertText: "\\varPi",
      kind: "command",
      name: "\\varPi",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\varprojlim"
        }
      ],
      insertText: "\\varprojlim",
      kind: "command",
      name: "\\varprojlim",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\varpropto"
        }
      ],
      insertText: "\\varpropto",
      kind: "command",
      name: "\\varpropto",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\varPsi"
        }
      ],
      insertText: "\\varPsi",
      kind: "command",
      name: "\\varPsi",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\varrho"
        }
      ],
      insertText: "\\varrho",
      kind: "command",
      name: "\\varrho",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\varsigma"
        }
      ],
      insertText: "\\varsigma",
      kind: "command",
      name: "\\varsigma",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\varSigma"
        }
      ],
      insertText: "\\varSigma",
      kind: "command",
      name: "\\varSigma",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\varsubsetneq"
        }
      ],
      insertText: "\\varsubsetneq",
      kind: "command",
      name: "\\varsubsetneq",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\varsubsetneqq"
        }
      ],
      insertText: "\\varsubsetneqq",
      kind: "command",
      name: "\\varsubsetneqq",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\varsupsetneq"
        }
      ],
      insertText: "\\varsupsetneq",
      kind: "command",
      name: "\\varsupsetneq",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\varsupsetneqq"
        }
      ],
      insertText: "\\varsupsetneqq",
      kind: "command",
      name: "\\varsupsetneqq",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\vartheta"
        }
      ],
      insertText: "\\vartheta",
      kind: "command",
      name: "\\vartheta",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\varTheta"
        }
      ],
      insertText: "\\varTheta",
      kind: "command",
      name: "\\varTheta",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\vartriangle"
        }
      ],
      insertText: "\\vartriangle",
      kind: "command",
      name: "\\vartriangle",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\vartriangleleft"
        }
      ],
      insertText: "\\vartriangleleft",
      kind: "command",
      name: "\\vartriangleleft",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\vartriangleright"
        }
      ],
      insertText: "\\vartriangleright",
      kind: "command",
      name: "\\vartriangleright",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\varUpsilon"
        }
      ],
      insertText: "\\varUpsilon",
      kind: "command",
      name: "\\varUpsilon",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\varvdots"
        }
      ],
      insertText: "\\varvdots",
      kind: "command",
      name: "\\varvdots",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\varXi"
        }
      ],
      insertText: "\\varXi",
      kind: "command",
      name: "\\varXi",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\vcentcolon"
        }
      ],
      insertText: "\\vcentcolon",
      kind: "command",
      name: "\\vcentcolon",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "layout",
      completionEligible: true,
      examples: [
        {
          input: "\\vcenter{x}"
        }
      ],
      insertText: "\\vcenter{}",
      kind: "command",
      name: "\\vcenter",
      safety: "safe",
      snippetTemplate: "\\vcenter{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\vdash"
        }
      ],
      insertText: "\\vdash",
      kind: "command",
      name: "\\vdash",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\vDash"
        }
      ],
      insertText: "\\vDash",
      kind: "command",
      name: "\\vDash",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\Vdash"
        }
      ],
      insertText: "\\Vdash",
      kind: "command",
      name: "\\Vdash",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\vdots"
        }
      ],
      insertText: "\\vdots",
      kind: "command",
      name: "\\vdots",
      safety: "safe",
      tier: "extended"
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
      snippetTemplate: "\\vec{${1}}",
      tier: "core"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\vee"
        }
      ],
      insertText: "\\vee",
      kind: "command",
      name: "\\vee",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\veebar"
        }
      ],
      insertText: "\\veebar",
      kind: "command",
      name: "\\veebar",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "text",
      completionEligible: true,
      examples: [
        {
          input: "\\begin{array}{c} x \\verb y \\end{array}"
        }
      ],
      insertText: "\\verb",
      kind: "command",
      name: "\\verb",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "delimiters",
      completionEligible: true,
      examples: [
        {
          input: "\\vert"
        }
      ],
      insertText: "\\vert",
      kind: "command",
      name: "\\vert",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "delimiters",
      completionEligible: true,
      examples: [
        {
          input: "\\Vert"
        }
      ],
      insertText: "\\Vert",
      kind: "command",
      name: "\\Vert",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "layout",
      completionEligible: true,
      examples: [
        {
          input: "\\vphantom{x}"
        }
      ],
      insertText: "\\vphantom{}",
      kind: "command",
      name: "\\vphantom",
      safety: "safe",
      snippetTemplate: "\\vphantom{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "relations",
      completionEligible: true,
      examples: [
        {
          input: "\\Vvdash"
        }
      ],
      insertText: "\\Vvdash",
      kind: "command",
      name: "\\Vvdash",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\wedge"
        }
      ],
      insertText: "\\wedge",
      kind: "command",
      name: "\\wedge",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\weierp"
        }
      ],
      insertText: "\\weierp",
      kind: "command",
      name: "\\weierp",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "accents",
      completionEligible: true,
      examples: [
        {
          input: "\\widecheck{x}"
        }
      ],
      insertText: "\\widecheck{}",
      kind: "command",
      name: "\\widecheck",
      safety: "safe",
      snippetTemplate: "\\widecheck{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "accents",
      completionEligible: true,
      examples: [
        {
          input: "\\widehat{x}"
        }
      ],
      insertText: "\\widehat{}",
      kind: "command",
      name: "\\widehat",
      safety: "safe",
      snippetTemplate: "\\widehat{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "accents",
      completionEligible: true,
      examples: [
        {
          input: "\\widetilde{x}"
        }
      ],
      insertText: "\\widetilde{}",
      kind: "command",
      name: "\\widetilde",
      safety: "safe",
      snippetTemplate: "\\widetilde{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\wp"
        }
      ],
      insertText: "\\wp",
      kind: "command",
      name: "\\wp",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "operators",
      completionEligible: true,
      examples: [
        {
          input: "\\wr"
        }
      ],
      insertText: "\\wr",
      kind: "command",
      name: "\\wr",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "enclosures",
      completionEligible: true,
      examples: [
        {
          input: "\\xcancel{x}"
        }
      ],
      insertText: "\\xcancel{}",
      kind: "command",
      name: "\\xcancel",
      safety: "safe",
      snippetTemplate: "\\xcancel{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macro-definition",
      completionEligible: false,
      examples: [
        {
          input: "\\xdef[x]{x}"
        }
      ],
      insertText: "\\xdef",
      kind: "command",
      name: "\\xdef",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "arrows",
      completionEligible: true,
      examples: [
        {
          input: "\\xhookleftarrow{x}"
        }
      ],
      insertText: "\\xhookleftarrow{}",
      kind: "command",
      name: "\\xhookleftarrow",
      safety: "safe",
      snippetTemplate: "\\xhookleftarrow{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "arrows",
      completionEligible: true,
      examples: [
        {
          input: "\\xhookrightarrow{x}"
        }
      ],
      insertText: "\\xhookrightarrow{}",
      kind: "command",
      name: "\\xhookrightarrow",
      safety: "safe",
      snippetTemplate: "\\xhookrightarrow{${1}}",
      tier: "extended"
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
      safety: "safe",
      tier: "core"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\Xi"
        }
      ],
      insertText: "\\Xi",
      kind: "command",
      name: "\\Xi",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "arrows",
      completionEligible: true,
      examples: [
        {
          input: "\\xleftarrow{x}"
        }
      ],
      insertText: "\\xleftarrow{}",
      kind: "command",
      name: "\\xleftarrow",
      safety: "safe",
      snippetTemplate: "\\xleftarrow{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "arrows",
      completionEligible: true,
      examples: [
        {
          input: "\\xLeftarrow{x}"
        }
      ],
      insertText: "\\xLeftarrow{}",
      kind: "command",
      name: "\\xLeftarrow",
      safety: "safe",
      snippetTemplate: "\\xLeftarrow{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "arrows",
      completionEligible: true,
      examples: [
        {
          input: "\\xleftequilibrium{x}"
        }
      ],
      insertText: "\\xleftequilibrium{}",
      kind: "command",
      name: "\\xleftequilibrium",
      safety: "safe",
      snippetTemplate: "\\xleftequilibrium{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "arrows",
      completionEligible: true,
      examples: [
        {
          input: "\\xleftharpoondown{x}"
        }
      ],
      insertText: "\\xleftharpoondown{}",
      kind: "command",
      name: "\\xleftharpoondown",
      safety: "safe",
      snippetTemplate: "\\xleftharpoondown{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "arrows",
      completionEligible: true,
      examples: [
        {
          input: "\\xleftharpoonup{x}"
        }
      ],
      insertText: "\\xleftharpoonup{}",
      kind: "command",
      name: "\\xleftharpoonup",
      safety: "safe",
      snippetTemplate: "\\xleftharpoonup{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "arrows",
      completionEligible: true,
      examples: [
        {
          input: "\\xleftrightarrow{x}"
        }
      ],
      insertText: "\\xleftrightarrow{}",
      kind: "command",
      name: "\\xleftrightarrow",
      safety: "safe",
      snippetTemplate: "\\xleftrightarrow{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "arrows",
      completionEligible: true,
      examples: [
        {
          input: "\\xLeftrightarrow{x}"
        }
      ],
      insertText: "\\xLeftrightarrow{}",
      kind: "command",
      name: "\\xLeftrightarrow",
      safety: "safe",
      snippetTemplate: "\\xLeftrightarrow{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "arrows",
      completionEligible: true,
      examples: [
        {
          input: "\\xleftrightharpoons{x}"
        }
      ],
      insertText: "\\xleftrightharpoons{}",
      kind: "command",
      name: "\\xleftrightharpoons",
      safety: "safe",
      snippetTemplate: "\\xleftrightharpoons{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "arrows",
      completionEligible: true,
      examples: [
        {
          input: "\\xlongequal{x}"
        }
      ],
      insertText: "\\xlongequal{}",
      kind: "command",
      name: "\\xlongequal",
      safety: "safe",
      snippetTemplate: "\\xlongequal{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "arrows",
      completionEligible: true,
      examples: [
        {
          input: "\\xmapsto{x}"
        }
      ],
      insertText: "\\xmapsto{}",
      kind: "command",
      name: "\\xmapsto",
      safety: "safe",
      snippetTemplate: "\\xmapsto{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "arrows",
      completionEligible: true,
      examples: [
        {
          input: "\\xrightarrow{x}"
        }
      ],
      insertText: "\\xrightarrow{}",
      kind: "command",
      name: "\\xrightarrow",
      safety: "safe",
      snippetTemplate: "\\xrightarrow{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "arrows",
      completionEligible: true,
      examples: [
        {
          input: "\\xRightarrow{x}"
        }
      ],
      insertText: "\\xRightarrow{}",
      kind: "command",
      name: "\\xRightarrow",
      safety: "safe",
      snippetTemplate: "\\xRightarrow{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "arrows",
      completionEligible: true,
      examples: [
        {
          input: "\\xrightequilibrium{x}"
        }
      ],
      insertText: "\\xrightequilibrium{}",
      kind: "command",
      name: "\\xrightequilibrium",
      safety: "safe",
      snippetTemplate: "\\xrightequilibrium{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "arrows",
      completionEligible: true,
      examples: [
        {
          input: "\\xrightharpoondown{x}"
        }
      ],
      insertText: "\\xrightharpoondown{}",
      kind: "command",
      name: "\\xrightharpoondown",
      safety: "safe",
      snippetTemplate: "\\xrightharpoondown{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "arrows",
      completionEligible: true,
      examples: [
        {
          input: "\\xrightharpoonup{x}"
        }
      ],
      insertText: "\\xrightharpoonup{}",
      kind: "command",
      name: "\\xrightharpoonup",
      safety: "safe",
      snippetTemplate: "\\xrightharpoonup{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "arrows",
      completionEligible: true,
      examples: [
        {
          input: "\\xrightleftarrows{x}"
        }
      ],
      insertText: "\\xrightleftarrows{}",
      kind: "command",
      name: "\\xrightleftarrows",
      safety: "safe",
      snippetTemplate: "\\xrightleftarrows{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "arrows",
      completionEligible: true,
      examples: [
        {
          input: "\\xrightleftharpoons{x}"
        }
      ],
      insertText: "\\xrightleftharpoons{}",
      kind: "command",
      name: "\\xrightleftharpoons",
      safety: "safe",
      snippetTemplate: "\\xrightleftharpoons{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "arrows",
      completionEligible: true,
      examples: [
        {
          input: "\\xtofrom{x}"
        }
      ],
      insertText: "\\xtofrom{}",
      kind: "command",
      name: "\\xtofrom",
      safety: "safe",
      snippetTemplate: "\\xtofrom{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "arrows",
      completionEligible: true,
      examples: [
        {
          input: "\\xtwoheadleftarrow{x}"
        }
      ],
      insertText: "\\xtwoheadleftarrow{}",
      kind: "command",
      name: "\\xtwoheadleftarrow",
      safety: "safe",
      snippetTemplate: "\\xtwoheadleftarrow{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "argument1",
          placeholder: "x"
        }
      ],
      category: "arrows",
      completionEligible: true,
      examples: [
        {
          input: "\\xtwoheadrightarrow{x}"
        }
      ],
      insertText: "\\xtwoheadrightarrow{}",
      kind: "command",
      name: "\\xtwoheadrightarrow",
      safety: "safe",
      snippetTemplate: "\\xtwoheadrightarrow{${1}}",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "symbols",
      completionEligible: true,
      examples: [
        {
          input: "\\yen"
        }
      ],
      insertText: "\\yen",
      kind: "command",
      name: "\\yen",
      safety: "safe",
      tier: "extended"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\Z"
        }
      ],
      insertText: "\\Z",
      kind: "command",
      name: "\\Z",
      safety: "safe",
      tier: "extended"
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
      safety: "safe",
      tier: "core"
    },
    {
      argumentSlots: [],
      category: "macros",
      completionEligible: true,
      examples: [
        {
          input: "\\Zeta"
        }
      ],
      insertText: "\\Zeta",
      kind: "command",
      name: "\\Zeta",
      safety: "safe",
      tier: "extended"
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
      snippetTemplate: "\\begin{aligned} ${1} \\end{aligned}",
      tier: "core"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "body",
          placeholder: "x"
        }
      ],
      category: "environments",
      completionEligible: true,
      examples: [
        {
          input: "\\begin{alignedat}{1} x \\end{alignedat}"
        }
      ],
      insertText: "\\begin{alignedat}{1}  \\end{alignedat}",
      kind: "environment",
      name: "alignedat",
      safety: "safe",
      snippetTemplate: "\\begin{alignedat}{1} ${1} \\end{alignedat}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "body",
          placeholder: "x"
        }
      ],
      category: "environments",
      completionEligible: true,
      examples: [
        {
          input: "\\begin{array}{c} x \\end{array}"
        }
      ],
      insertText: "\\begin{array}{c}  \\end{array}",
      kind: "environment",
      name: "array",
      safety: "safe",
      snippetTemplate: "\\begin{array}{c} ${1} \\end{array}",
      tier: "extended"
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
      snippetTemplate: "\\begin{bmatrix} ${1} \\end{bmatrix}",
      tier: "core"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "body",
          placeholder: "x"
        }
      ],
      category: "environments",
      completionEligible: true,
      examples: [
        {
          input: "\\begin{Bmatrix} x \\end{Bmatrix}"
        }
      ],
      insertText: "\\begin{Bmatrix}  \\end{Bmatrix}",
      kind: "environment",
      name: "Bmatrix",
      safety: "safe",
      snippetTemplate: "\\begin{Bmatrix} ${1} \\end{Bmatrix}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "body",
          placeholder: "x"
        }
      ],
      category: "environments",
      completionEligible: true,
      examples: [
        {
          input: "\\begin{bmatrix*} x \\end{bmatrix*}"
        }
      ],
      insertText: "\\begin{bmatrix*}  \\end{bmatrix*}",
      kind: "environment",
      name: "bmatrix*",
      safety: "safe",
      snippetTemplate: "\\begin{bmatrix*} ${1} \\end{bmatrix*}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "body",
          placeholder: "x"
        }
      ],
      category: "environments",
      completionEligible: true,
      examples: [
        {
          input: "\\begin{Bmatrix*} x \\end{Bmatrix*}"
        }
      ],
      insertText: "\\begin{Bmatrix*}  \\end{Bmatrix*}",
      kind: "environment",
      name: "Bmatrix*",
      safety: "safe",
      snippetTemplate: "\\begin{Bmatrix*} ${1} \\end{Bmatrix*}",
      tier: "extended"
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
      snippetTemplate: "\\begin{cases} ${1} \\end{cases}",
      tier: "core"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "body",
          placeholder: "x"
        }
      ],
      category: "environments",
      completionEligible: true,
      examples: [
        {
          input: "\\begin{darray}{c} x \\end{darray}"
        }
      ],
      insertText: "\\begin{darray}{c}  \\end{darray}",
      kind: "environment",
      name: "darray",
      safety: "safe",
      snippetTemplate: "\\begin{darray}{c} ${1} \\end{darray}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "body",
          placeholder: "x"
        }
      ],
      category: "environments",
      completionEligible: true,
      examples: [
        {
          input: "\\begin{dcases} x \\end{dcases}"
        }
      ],
      insertText: "\\begin{dcases}  \\end{dcases}",
      kind: "environment",
      name: "dcases",
      safety: "safe",
      snippetTemplate: "\\begin{dcases} ${1} \\end{dcases}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "body",
          placeholder: "x"
        }
      ],
      category: "environments",
      completionEligible: true,
      examples: [
        {
          input: "\\begin{drcases} x \\end{drcases}"
        }
      ],
      insertText: "\\begin{drcases}  \\end{drcases}",
      kind: "environment",
      name: "drcases",
      safety: "safe",
      snippetTemplate: "\\begin{drcases} ${1} \\end{drcases}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "body",
          placeholder: "x"
        }
      ],
      category: "environments",
      completionEligible: true,
      examples: [
        {
          input: "\\begin{gathered} x \\end{gathered}"
        }
      ],
      insertText: "\\begin{gathered}  \\end{gathered}",
      kind: "environment",
      name: "gathered",
      safety: "safe",
      snippetTemplate: "\\begin{gathered} ${1} \\end{gathered}",
      tier: "extended"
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
      snippetTemplate: "\\begin{matrix} ${1} \\end{matrix}",
      tier: "core"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "body",
          placeholder: "x"
        }
      ],
      category: "environments",
      completionEligible: true,
      examples: [
        {
          input: "\\begin{matrix*} x \\end{matrix*}"
        }
      ],
      insertText: "\\begin{matrix*}  \\end{matrix*}",
      kind: "environment",
      name: "matrix*",
      safety: "safe",
      snippetTemplate: "\\begin{matrix*} ${1} \\end{matrix*}",
      tier: "extended"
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
      snippetTemplate: "\\begin{pmatrix} ${1} \\end{pmatrix}",
      tier: "core"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "body",
          placeholder: "x"
        }
      ],
      category: "environments",
      completionEligible: true,
      examples: [
        {
          input: "\\begin{pmatrix*} x \\end{pmatrix*}"
        }
      ],
      insertText: "\\begin{pmatrix*}  \\end{pmatrix*}",
      kind: "environment",
      name: "pmatrix*",
      safety: "safe",
      snippetTemplate: "\\begin{pmatrix*} ${1} \\end{pmatrix*}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "body",
          placeholder: "x"
        }
      ],
      category: "environments",
      completionEligible: true,
      examples: [
        {
          input: "\\begin{rcases} x \\end{rcases}"
        }
      ],
      insertText: "\\begin{rcases}  \\end{rcases}",
      kind: "environment",
      name: "rcases",
      safety: "safe",
      snippetTemplate: "\\begin{rcases} ${1} \\end{rcases}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "body",
          placeholder: "x"
        }
      ],
      category: "environments",
      completionEligible: true,
      examples: [
        {
          input: "\\begin{smallmatrix} x \\end{smallmatrix}"
        }
      ],
      insertText: "\\begin{smallmatrix}  \\end{smallmatrix}",
      kind: "environment",
      name: "smallmatrix",
      safety: "safe",
      snippetTemplate: "\\begin{smallmatrix} ${1} \\end{smallmatrix}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "body",
          placeholder: "x"
        }
      ],
      category: "environments",
      completionEligible: true,
      examples: [
        {
          input: "\\begin{subarray}{c} x \\end{subarray}"
        }
      ],
      insertText: "\\begin{subarray}{c}  \\end{subarray}",
      kind: "environment",
      name: "subarray",
      safety: "safe",
      snippetTemplate: "\\begin{subarray}{c} ${1} \\end{subarray}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "body",
          placeholder: "x"
        }
      ],
      category: "environments",
      completionEligible: true,
      examples: [
        {
          input: "\\begin{vmatrix} x \\end{vmatrix}"
        }
      ],
      insertText: "\\begin{vmatrix}  \\end{vmatrix}",
      kind: "environment",
      name: "vmatrix",
      safety: "safe",
      snippetTemplate: "\\begin{vmatrix} ${1} \\end{vmatrix}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "body",
          placeholder: "x"
        }
      ],
      category: "environments",
      completionEligible: true,
      examples: [
        {
          input: "\\begin{Vmatrix} x \\end{Vmatrix}"
        }
      ],
      insertText: "\\begin{Vmatrix}  \\end{Vmatrix}",
      kind: "environment",
      name: "Vmatrix",
      safety: "safe",
      snippetTemplate: "\\begin{Vmatrix} ${1} \\end{Vmatrix}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "body",
          placeholder: "x"
        }
      ],
      category: "environments",
      completionEligible: true,
      examples: [
        {
          input: "\\begin{vmatrix*} x \\end{vmatrix*}"
        }
      ],
      insertText: "\\begin{vmatrix*}  \\end{vmatrix*}",
      kind: "environment",
      name: "vmatrix*",
      safety: "safe",
      snippetTemplate: "\\begin{vmatrix*} ${1} \\end{vmatrix*}",
      tier: "extended"
    },
    {
      argumentSlots: [
        {
          kind: "required",
          name: "body",
          placeholder: "x"
        }
      ],
      category: "environments",
      completionEligible: true,
      examples: [
        {
          input: "\\begin{Vmatrix*} x \\end{Vmatrix*}"
        }
      ],
      insertText: "\\begin{Vmatrix*}  \\end{Vmatrix*}",
      kind: "environment",
      name: "Vmatrix*",
      safety: "safe",
      snippetTemplate: "\\begin{Vmatrix*} ${1} \\end{Vmatrix*}",
      tier: "extended"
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
      blockedReason: "Injects HTML-specific behavior that depends on trust-enabled rendering.",
      category: "html",
      examples: [
        {
          input: "\\htmlData{key=value}{x}"
        }
      ],
      kind: "command",
      name: "\\htmlData"
    },
    {
      blockedReason: "Injects HTML-specific behavior that depends on trust-enabled rendering.",
      category: "html",
      examples: [
        {
          input: "\\htmlId{target}{x}"
        }
      ],
      kind: "command",
      name: "\\htmlId"
    },
    {
      blockedReason: "Injects HTML-specific behavior that depends on trust-enabled rendering.",
      category: "html",
      examples: [
        {
          input: "\\htmlStyle{color: red;}{x}"
        }
      ],
      kind: "command",
      name: "\\htmlStyle"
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
    },
    {
      blockedReason: "Requires trust-enabled link output, which is disabled in the standalone engine policy.",
      category: "html",
      examples: [
        {
          input: "\\url{https://example.com}"
        }
      ],
      kind: "command",
      name: "\\url"
    }
  ]
} as const;
