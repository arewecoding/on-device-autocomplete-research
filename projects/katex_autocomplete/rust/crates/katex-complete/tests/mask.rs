//! The vocabulary mask and `allowed_next` (design section 7).
//!
//! The full run of the equivalence test and the timings:
//! `cargo test --release --test mask -- --ignored --nocapture`

use std::collections::HashSet;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use katex_catalog::commands;
use katex_complete::grammar::{
    BadTokenKind, DenySet, Grammar, GrammarState, Macro, Strictness, TokenClass, TokenMask,
    Vocabulary, feed_source,
};
use katex_complete::{CmdId, MathMode, Terminal, TokenKind, next_token};

/// The tokens besides the catalog names and printable ASCII.
const EXTRA: &[&str] = &[
    " ",
    "é",
    "aé",
    "\n",
    "\t",
    "  ",
    "^{",
    "_{",
    "{}",
    "}{",
    "^2",
    "_i",
    "x^",
    "\\left(",
    "\\right)",
    "\\left.",
    "\\right|",
    "\\begin{",
    "\\end{",
    "\\frac{",
    "\\frac12",
    "\\text{",
    "\\sqrt[",
    "\\\\[",
    "\\\\ ",
    "\\ ",
    "\\alpha ",
    "\\alpha x",
    " x",
    "\\big(",
    "\\mathbb{R}",
    "12",
    "123",
    "1.5",
    "2em",
    "pt}",
    "em",
    "mu",
    "red",
    "#f00",
    "aligned}",
    "matrix}",
    "pmatrix}",
    "cases}",
    "array}{cc}",
    "{cc}",
    "''",
    "--",
    "$x$",
    "\\(",
    "\\)",
    "&=",
    "@>>>",
    "%\n",
    "% a\n",
    "a%",
    "\\%",
    "{%",
    "\\verb|a|",
    "\\verb|",
    "\\def\\alpha",
    "x\\href",
    "e\u{301}",
    "é",
    "ü",
    "α",
    "β",
    "中",
    "¥",
    "ℝ",
    "ℝℝ",
    "aℝ",
    "a¥",
    "∑",
    "∫",
    "→",
    "≤",
    "²",
    "₁",
    "⟦",
    "©",
    "\u{1d465}",
    "\\begingroup",
    "\\endgroup",
    "\u{1}",
    "ab",
    "cd",
    "AV",
    "a1",
    "x]",
    "}0p",
    "}{0pt}",
    "[1em",
    "]{1",
    "x}{",
    "éé",
    "αβ",
    "a|",
    "x'",
    "²₁",
    "\\left.x",
    "\\big|)",
    "{a}",
    "a^\\sum",
];

/// The catalog names the default deny set must hold, written out here.
const DENIED: &[&str] = &[
    "\\def",
    "\\gdef",
    "\\edef",
    "\\xdef",
    "\\let",
    "\\futurelet",
    "\\global",
    "\\long",
    "\\newcommand",
    "\\renewcommand",
    "\\providecommand",
    "\\message",
    "\\errmessage",
    "\\show",
    "\\href",
    "\\url",
    "\\includegraphics",
    "\\verb",
    "\\htmlClass",
    "\\htmlData",
    "\\htmlId",
    "\\htmlStyle",
];

fn vocabulary_tokens() -> Vec<&'static str> {
    let mut tokens: Vec<&str> = commands().iter().map(|c| c.name).collect();
    let printable = "!\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[]^_`abcdefghijklmnopqrstuvwxyz{|}~";
    // A lone `\` breaks the tokenizer contract.
    tokens.extend((0..printable.len()).map(|at| &printable[at..=at]));
    tokens.extend_from_slice(EXTRA);
    // What tokenizers often keep in one token: a command with its brace.
    tokens.extend(commands().iter().filter(|c| !c.args.is_empty()).map(|c| {
        let braced: &'static str = format!("{}{{", c.name).leak();
        braced
    }));
    tokens
}

fn grammar(display: bool, strictness: Strictness, macros: &[Macro]) -> Arc<Grammar> {
    let mode = if display {
        MathMode::Display
    } else {
        MathMode::Inline
    };
    Grammar::new(mode, strictness, macros).unwrap_or_else(|e| panic!("{e:?}"))
}

fn settings() -> [(bool, Strictness); 4] {
    [
        (false, Strictness::Default),
        (true, Strictness::Default),
        (false, Strictness::Error),
        (true, Strictness::Error),
    ]
}

/// The corpus lines and the valid fixtures.
fn sources() -> Vec<String> {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let mut paths: Vec<_> = std::fs::read_dir(fixtures.join("grammar"))
        .unwrap_or_else(|e| panic!("{e}"))
        .filter_map(|entry| Some(entry.ok()?.path()))
        .collect();
    paths.sort();
    paths.insert(0, fixtures.join("corpus.jsonl"));
    let mut seen = HashSet::new();
    let mut all = Vec::new();
    for path in paths {
        let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{e}"));
        for line in text.lines() {
            if line.contains("\"valid\": false") || line.contains("\"valid\":false") {
                continue;
            }
            let Some(source) = json_string(line, "source") else {
                continue;
            };
            if seen.insert(source.clone()) {
                all.push(source);
            }
        }
    }
    assert!(all.len() > 1500, "{}", all.len());
    all
}

fn json_string(line: &str, name: &str) -> Option<String> {
    let key = format!("\"{name}\":");
    let at = line.find(&key)? + key.len();
    let mut chars = line[at..].trim_start().strip_prefix('"')?.chars();
    let mut out = String::new();
    let hex = |chars: &mut std::str::Chars<'_>| {
        let digits: String = chars.by_ref().take(4).collect();
        u32::from_str_radix(&digits, 16).ok()
    };
    loop {
        match chars.next()? {
            '"' => return Some(out),
            '\\' => match chars.next()? {
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                'f' => out.push('\u{c}'),
                'b' => out.push('\u{8}'),
                'u' => {
                    let mut code = hex(&mut chars)?;
                    if (0xD800..0xDC00).contains(&code) {
                        chars.next();
                        chars.next();
                        let low = hex(&mut chars)?;
                        code = 0x1_0000 + ((code - 0xD800) << 10) + (low - 0xDC00);
                    }
                    out.push(char::from_u32(code)?);
                }
                other => out.push(other),
            },
            other => out.push(other),
        }
    }
}

/// The state before and after every token of the source, up to the first one
/// that is refused.
fn prefix_states(grammar: &Arc<Grammar>, source: &str, states: &mut Vec<GrammarState>) {
    let mut state = grammar.start();
    states.push(state.clone());
    let mut at = 0;
    while let Some(token) = next_token(source, at, state.lex_mode()) {
        if state.feed(token.terminal()).is_err() {
            return;
        }
        states.push(state.clone());
        at = token.span.end as usize;
    }
}

/// The different prefix states of all sources under one setting.
fn corpus_states(grammar: &Arc<Grammar>, sources: &[String]) -> (usize, Vec<GrammarState>) {
    let mut all = Vec::new();
    for source in sources {
        prefix_states(grammar, source, &mut all);
    }
    let total = all.len();
    let mut seen = HashSet::new();
    all.retain(|state| seen.insert(state.clone()));
    (total, all)
}

/// What the mask must say, from `feed` alone.
fn expected(state: &GrammarState, token: &str, deny: &[&str]) -> bool {
    let mut state = state.clone();
    let mut at = 0;
    while let Some(found) = next_token(token, at, state.lex_mode()) {
        let terminal = found.terminal();
        let name = match terminal {
            Terminal::Command(id) => id.command().name,
            Terminal::Name(name) => name,
            Terminal::Verb { .. } | Terminal::OpenVerb { .. } => "\\verb",
            _ => "",
        };
        if matches!(
            found.kind,
            TokenKind::Comment { terminated: false } | TokenKind::Verb { terminated: false }
        ) || deny.contains(&name)
            || state.feed(terminal).is_err()
        {
            return false;
        }
        at = found.span.end as usize;
    }
    true
}

fn vocabulary(grammar: &Arc<Grammar>, tokens: &[&str], deny: &[&str]) -> Vocabulary {
    let set = if deny.is_empty() {
        DenySet::empty()
    } else {
        DenySet::default()
    };
    Vocabulary::with_deny(grammar, tokens, set).unwrap_or_else(|e| panic!("{e}"))
}

fn assert_equivalent(
    vocabulary: &Vocabulary,
    state: &GrammarState,
    mask: &mut TokenMask,
    deny: &[&str],
) {
    vocabulary.mask(state, mask);
    for id in 0..vocabulary.len() {
        let token = vocabulary.token(id).unwrap_or_default();
        assert_eq!(
            mask.allowed(id),
            expected(state, token, deny),
            "token {token:?} at {:?} in {state:?}",
            state.open_constructs().collect::<Vec<_>>()
        );
    }
    assert_eq!(mask.iter().count(), mask.count());
    assert!(mask.iter().all(|id| mask.allowed(id)));
}

/// Checks every `stride`th state; returns the states and token checks.
fn equivalence(stride: usize) -> (usize, usize, usize) {
    let tokens = vocabulary_tokens();
    let sources = sources();
    let (mut total, mut checked, mut checks) = (0, 0, 0);
    for (display, strictness) in settings() {
        let grammar = grammar(display, strictness, &[]);
        let (all, states) = corpus_states(&grammar, &sources);
        total += all;
        for deny in [DENIED, &[]] {
            let vocabulary = vocabulary(&grammar, &tokens, deny);
            assert!(
                vocabulary.shape_count() < 300,
                "{}",
                vocabulary.shape_count()
            );
            let mut mask = TokenMask::default();
            // The two deny sets take different states of a sample.
            let from = usize::from(deny.is_empty()) * (stride / 2);
            for state in states.iter().skip(from).step_by(stride) {
                assert_equivalent(&vocabulary, state, &mut mask, deny);
                checked += 1;
                checks += tokens.len();
            }
        }
    }
    (total, checked, checks)
}

#[test]
fn the_mask_is_feed_on_a_sample_of_the_corpus() {
    let (total, checked, checks) = equivalence(if cfg!(debug_assertions) { 401 } else { 7 });
    println!("{checked} masks of {total} prefix states, {checks} token checks");
}

#[test]
#[ignore = "takes minutes; run in release"]
fn the_mask_is_feed_at_every_prefix_of_the_corpus() {
    let (total, checked, checks) = equivalence(1);
    println!("{total} prefix states, {checked} masks of different ones, {checks} token checks");
}

/// Inputs that end in every kind of frame.
const PREFIXES: &[&str] = &[
    "",
    "x",
    "x^",
    "x_",
    "x'",
    "\\sum",
    "{",
    "\\bgroup ",
    "\\begingroup ",
    "\\left(",
    "\\left(x\\middle",
    "\\frac",
    "\\frac{",
    "\\frac1",
    "\\sqrt",
    "\\sqrt[",
    "\\sqrt[3]",
    "\\sqrt[3]{",
    "\\big",
    "\\textbf{$\\operatorname",
    "\\textbf{$\\operatorname{",
    "\\textit{$\\operatorname*{",
    "\\textbf{\\texttt{$",
    "\\color{",
    "\\color{#f",
    "\\color ",
    "\\kern",
    "\\kern1",
    "\\kern1e",
    "\\kern1em",
    "\\mkern{",
    "\\hspace",
    "\\rule[",
    "\\char",
    "\\char`",
    "\\char\"A",
    "\\url{",
    "\\url{a",
    "\\url",
    "\\href{",
    "\\htmlData{",
    "\\includegraphics[",
    "\\begin{",
    "\\begin{al",
    "\\begin{array}",
    "\\begin{array}{c",
    "\\begin{matrix*}",
    "\\begin{matrix}a",
    "\\begin{matrix}a&",
    "\\begin{matrix}a\\\\",
    "\\begin{matrix}\\end",
    "\\begin{matrix}\\end{",
    "\\begin{CD}A@",
    "\\begin{CD}A@>a",
    "\\text{",
    "\\text{$",
    "\\text{\\(",
    "\\textbf{",
    "\\textbf{\\textrm{",
    "\\textbf{\\textsf{",
    "\\textit{\\textrm{",
    "\\textit{\\textsf{",
    "\\textsf{\\textbf{",
    "\\textrm{\\textbf{",
    "x\\ ",
    "\\mathchoice\\ ",
    "\\def\\a#1#2{#1#2}\\a",
    "\\texttt{",
    "\\text{\\dots",
    "\\text{\\'",
    "\\operatorname",
    "\\operatorname*",
    "\\tag{1}",
    "\\tag",
    "\\mathchoice",
    "\\genfrac",
    "\\genfrac{}{}{0pt}",
    "\\smash[",
    "\\set{",
    "\\Set{x",
    "\\substack{a",
    "\\def",
    "\\def\\a",
    "\\def\\a#",
    "\\def\\a#1",
    "\\def\\a#1{",
    "\\def\\a#1{#",
    "\\def\\a{x}\\a",
    "\\def\\alpha#1{#1}\\alpha",
    "\\def\\a(#1){#1}\\a",
    "\\def\\a(#1){#1}\\a(",
    "\\def\\a#1.{#1}\\a x",
    "\\def~{x}",
    "\\def x{y}",
    "\\let\\b",
    "\\let\\b=",
    "\\futurelet\\a",
    "\\newcommand",
    "\\newcommand{",
    "\\newcommand{\\a}[",
    "\\newcommand{\\a}[1",
    "\\newcommand\\a[1]",
    "\\global",
    "\\message",
    "\\def\\arraystretch{",
    "\\RR",
    "\\vect",
    "\\vect{",
    "\\pair ab",
    "a\\over",
    "a\\above",
    "\\\\",
    "x\\\\ ",
    "\\displaystyle",
    "\\verb|a|",
    "\\alpha ",
    "%\n",
    "x%",
];

fn host() -> Vec<Macro> {
    let entry = |name: &str, expansion: &str, parameters| Macro {
        name: name.to_owned(),
        expansion: expansion.to_owned(),
        parameters,
    };
    vec![
        entry("\\RR", "\\mathbb{R}", 0),
        entry("\\vect", "\\mathbf{#1}", 1),
        entry("\\pair", "(#1,#2)", 2),
        entry("\\sin", "s", 0),
        entry("\\hue", "#1\\color", 1),
        entry("\\upto", "(#1)", 1),
    ]
}

#[test]
fn the_mask_is_feed_in_every_kind_of_frame() {
    let mut tokens = vocabulary_tokens();
    tokens.extend([
        "\\hue",
        "a0em",
        "}0em",
        "ared",
        "ablue",
        "\\upto{x}ab",
        "\\RR",
        "\\vect",
        "\\RR{",
        "\\a",
        "\\a ",
        "\\b",
        "#1",
        "#1}",
        "[1]",
    ]);
    // `\a` and `\b` name nothing here.
    let macros = host();
    let mut with_hosts = macros.clone();
    for name in ["\\a", "\\b"] {
        with_hosts.push(Macro {
            name: name.to_owned(),
            expansion: String::new(),
            parameters: 0,
        });
    }
    let mut mask = TokenMask::default();
    for (display, strictness) in settings() {
        let grammar = grammar(display, strictness, &with_hosts);
        let reversed: Vec<&str> = tokens.iter().rev().copied().collect();
        let vocabularies = [
            vocabulary(&grammar, &tokens, &[]),
            vocabulary(&grammar, &reversed, &[]),
        ];
        // A state of another grammar is masked too, only more slowly.
        let other = self::grammar(display, strictness, &macros);
        for source in PREFIXES {
            for grammar in [&grammar, &other] {
                let mut state = grammar.start();
                // What a setting refuses is masked at what it accepts.
                let _ = feed_source(&mut state, source);
                for vocabulary in &vocabularies {
                    assert_equivalent(vocabulary, &state, &mut mask, &[]);
                }
            }
        }
    }
}

struct Random(u64);

impl Random {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 % n as u64).unwrap_or(0)
    }
}

/// Walks by the mask and reads the text written so far afresh: it must give
/// the walked state.
#[test]
fn masked_tokens_read_back_as_the_same_terminals() {
    let tokens = vocabulary_tokens();
    let (walks, length) = if cfg!(debug_assertions) {
        (40, 30)
    } else {
        (3000, 60)
    };
    let mut random = Random(0x9E37_79B9_7F4A_7C15);
    let mut mask = TokenMask::default();
    let extra: Vec<usize> = (0..tokens.len())
        .filter(|&id| !tokens[id].starts_with('\\') || EXTRA.contains(&tokens[id]))
        .collect();
    for (display, strictness) in settings() {
        let grammar = grammar(display, strictness, &[]);
        for deny in [DENIED, &[]] {
            let vocabulary = vocabulary(&grammar, &tokens, deny);
            for _ in 0..=walks / 8 {
                let mut state = grammar.start();
                let mut text = String::new();
                for _ in 0..length {
                    vocabulary.mask(&state, &mut mask);
                    let all: Vec<usize> = mask.iter().collect();
                    // Characters and short tokens are few among the commands.
                    let few: Vec<usize> =
                        extra.iter().copied().filter(|&i| mask.allowed(i)).collect();
                    let from = if random.below(2) == 0 && !few.is_empty() {
                        &few
                    } else {
                        &all
                    };
                    let Some(&id) = from.get(random.below(from.len().max(1))) else {
                        break;
                    };
                    assert!(vocabulary.push(&mut text, id));
                    let token = vocabulary.token(id).unwrap_or_default();
                    feed_source(&mut state, token).unwrap_or_else(|e| panic!("{text:?}: {e:?}"));
                    let mut again = grammar.start();
                    feed_source(&mut again, &text).unwrap_or_else(|e| panic!("{text:?}: {e:?}"));
                    assert_eq!(again, state, "{text:?} + {token:?}");
                }
            }
        }
    }
}

#[test]
fn whitespace_after_a_control_word_changes_nothing() {
    // `KaTeX` never sees it, so `\text{\dots =}` stays refused.
    let grammar = grammar(false, Strictness::Default, &[]);
    let mut state = grammar.start();
    feed_source(&mut state, "\\text{\\dots").unwrap_or_else(|e| panic!("{e:?}"));
    let after = state.clone();
    assert_eq!(state.feed(Terminal::Space), Ok(()));
    assert_eq!(state, after);
    assert!(!state.permits(Terminal::Char { c: '=', marks: "" }));
}

#[test]
fn tokens_that_break_the_contract_are_named() {
    let grammar = grammar(false, Strictness::Default, &host());
    let tokens = [
        "x",
        "",
        "\\fr",
        "a\\",
        "\u{301}",
        "\\frac",
        "\\RR",
        "\\fr ",
        "\\begingroup",
        "{\\al",
    ];
    let error = Vocabulary::new(&grammar, &tokens).err();
    let bad: Vec<_> = error
        .iter()
        .flat_map(|e| &e.tokens)
        .map(|b| (b.id, b.kind))
        .collect();
    assert_eq!(
        bad,
        [
            (1, BadTokenKind::Empty),
            (2, BadTokenKind::PartialControlWord),
            (3, BadTokenKind::PartialControlWord),
            (4, BadTokenKind::LeadingMark),
            (9, BadTokenKind::PartialControlWord),
        ]
    );
    assert!(error.is_some_and(|e| e.to_string().contains("\\\\fr")));
}

#[test]
fn a_space_keeps_a_control_word_apart_from_a_letter() {
    let grammar = grammar(false, Strictness::Default, &[]);
    let tokens = ["\\alpha", "x", "\\\\", "@", "2", "\\alpha "];
    let vocabulary = Vocabulary::new(&grammar, &tokens).unwrap_or_else(|e| panic!("{e}"));
    let mut text = String::new();
    for id in [0, 1, 0, 3, 2, 1, 0, 4, 5, 1] {
        assert!(vocabulary.push(&mut text, id));
    }
    assert_eq!(text, "\\alpha x\\alpha @\\\\x\\alpha2\\alpha x");
    assert!(!vocabulary.push(&mut text, 6));
}

#[test]
fn the_default_deny_set() {
    let set = DenySet::default();
    for name in DENIED {
        assert!(set.contains(name), "{name}");
    }
    for command in commands() {
        assert_eq!(
            set.contains(command.name),
            DENIED.contains(&command.name),
            "{}",
            command.name
        );
    }
    let grammar = grammar(false, Strictness::Default, &[]);
    let vocabulary = Vocabulary::new(&grammar, &["\\def", "\\verb|a|", "x\\href", "}", "\\relax"])
        .unwrap_or_else(|e| panic!("{e}"));
    let mut mask = TokenMask::default();
    let mut state = grammar.start();
    feed_source(&mut state, "{").unwrap_or_else(|e| panic!("{e:?}"));
    vocabulary.mask(&state, &mut mask);
    // Closer fillers stay.
    assert_eq!(mask.iter().collect::<Vec<_>>(), [3, 4]);
}

/// Members of each class whose class does not depend on the state.
fn structural() -> Vec<(TokenClass, Vec<Terminal<'static>>)> {
    let command =
        |name: &str| Terminal::Command(CmdId::from_name(name).unwrap_or_else(|| panic!("{name}")));
    let names = |names: &[&str]| names.iter().map(|n| command(n)).collect::<Vec<_>>();
    let infix = commands()
        .iter()
        .filter(|c| c.infix)
        .map(|c| command(c.name))
        .collect();
    let mut open = names(&["\\bgroup"]);
    open.extend([Terminal::BeginGroup, Terminal::Name("\\begingroup")]);
    let mut close = names(&["\\egroup"]);
    close.extend([Terminal::EndGroup, Terminal::Name("\\endgroup")]);
    vec![
        (TokenClass::OpenBrace, open),
        (TokenClass::CloseBrace, close),
        (TokenClass::Sup, vec![Terminal::Sup]),
        (TokenClass::Sub, vec![Terminal::Sub]),
        (TokenClass::Ampersand, vec![Terminal::Amp]),
        (TokenClass::Space, vec![Terminal::Space]),
        (
            TokenClass::RowSeparator,
            names(&["\\\\", "\\cr", "\\newline"]),
        ),
        (TokenClass::Hline, names(&["\\hline", "\\hdashline"])),
        (TokenClass::Tag, names(&["\\tag"])),
        (TokenClass::Begin, names(&["\\begin"])),
        (TokenClass::End, names(&["\\end"])),
        (TokenClass::Right, names(&["\\right"])),
        (TokenClass::Middle, names(&["\\middle"])),
        (TokenClass::Limits, names(&["\\limits", "\\nolimits"])),
        (TokenClass::Infix, infix),
    ]
}

#[test]
fn a_structural_class_is_allowed_if_one_of_its_terminals_is() {
    let classes = structural();
    let sources = sources();
    let stride = if cfg!(debug_assertions) { 17 } else { 1 };
    for (display, strictness) in settings() {
        let grammar = grammar(display, strictness, &[]);
        let (_, mut states) = corpus_states(&grammar, &sources);
        for source in PREFIXES {
            let mut state = grammar.start();
            let _ = feed_source(&mut state, source);
            states.push(state);
        }
        let extra = states.len() - PREFIXES.len();
        for (at, state) in states.iter().enumerate() {
            if at % stride != 0 && at < extra {
                continue;
            }
            let allowed = state.allowed_next();
            assert_eq!(allowed.mode, state.mode());
            assert_eq!(
                allowed.classes.contains(TokenClass::EndOfInput),
                state.is_complete()
            );
            for (class, terminals) in &classes {
                assert_eq!(
                    allowed.classes.contains(*class),
                    terminals.iter().any(|&t| state.permits(t)),
                    "{class:?} at {state:?}"
                );
            }
        }
    }
}

#[test]
fn classes_follow_what_reads_the_token() {
    use TokenClass as C;
    let cases: &[(&str, &[TokenClass], &[TokenClass])] = &[
        (
            "",
            &[
                C::Symbol,
                C::Function,
                C::Declaration,
                C::Begin,
                C::Prime,
                C::EndOfInput,
            ],
            &[C::CloseBrace, C::Delimiter, C::MathClose],
        ),
        (
            "x^",
            &[C::Operand, C::OpenBrace, C::Space],
            &[C::Symbol, C::Function, C::Sup],
        ),
        (
            "\\frac",
            &[C::BareArgument, C::OpenBrace],
            &[C::Symbol, C::Operand],
        ),
        (
            "\\sqrt",
            &[C::OpenOption, C::Operand, C::OpenBrace],
            &[C::BareArgument],
        ),
        ("\\sqrt[", &[C::CloseOption, C::Symbol], &[C::OpenOption]),
        ("\\left", &[C::Delimiter], &[C::Symbol, C::OpenBrace]),
        (
            "\\left(",
            &[C::Right, C::Middle, C::Symbol],
            &[C::EndOfInput],
        ),
        ("\\begin{", &[C::EnvNameChar], &[C::Symbol, C::Function]),
        ("\\color{", &[C::ColorChar], &[C::Symbol]),
        ("\\kern", &[C::SizeChar, C::OpenBrace], &[C::Symbol]),
        ("\\kern1em", &[C::Symbol, C::Function], &[]),
        ("\\rule[", &[C::SizeChar], &[C::Symbol]),
        ("\\rule[1em", &[C::CloseOption], &[C::Symbol]),
        ("\\char", &[C::Digit], &[C::Symbol]),
        ("\\url{", &[C::Verbatim], &[C::Symbol]),
        ("\\def", &[C::DefName], &[C::Symbol, C::OpenBrace]),
        ("\\def\\a{", &[C::Verbatim, C::CloseBrace], &[C::Symbol]),
        ("\\text{", &[C::Symbol, C::MathOpen], &[C::Prime, C::Sup]),
        (
            "\\text{$",
            &[C::MathClose, C::Sup],
            &[C::MathOpen, C::CloseBrace],
        ),
        ("x\\\\", &[C::OpenOption, C::Symbol], &[]),
        ("\\sum", &[C::Limits, C::Sup, C::Infix], &[]),
        ("x²", &[C::UnicodeScript, C::Sub], &[C::Sup]),
        ("\\newcommand", &[C::DefName, C::OpenBrace, C::Space], &[]),
        ("\\newcommand{", &[C::DefName], &[C::Symbol]),
        // What the macro's parameter text asks for.
        ("\\def\\a ü{x}\\a", &[C::Verbatim], &[C::Symbol]),
        ("\\def\\a\\zz{x}\\a", &[C::Verbatim], &[C::Symbol]),
        ("\\def\\a#1ü{x}\\a y", &[C::Symbol], &[]),
    ];
    let grammar = grammar(false, Strictness::Default, &[]);
    for (source, present, absent) in cases {
        let mut state = grammar.start();
        feed_source(&mut state, source).unwrap_or_else(|e| panic!("{source}: {e:?}"));
        let classes = state.allowed_next().classes;
        for &class in *present {
            assert!(classes.contains(class), "{source:?} lacks {class:?}");
        }
        for &class in *absent {
            assert!(!classes.contains(class), "{source:?} has {class:?}");
        }
    }
}

/// Whether the whole input is accepted, and whether it is complete.
fn reads(grammar: &Arc<Grammar>, source: &str) -> Option<bool> {
    let mut state = grammar.start();
    feed_source(&mut state, source).ok()?;
    Some(state.is_complete())
}

#[test]
fn a_blackboard_letter_and_the_yen_sign_are_not_alike() {
    // In a named family bold text takes `ℝ` from another font, not `¥`.
    let tokens = ["¥", "ℝ", "ℝℝ", "aℝ", "a¥"];
    let reversed = ["a¥", "aℝ", "ℝℝ", "ℝ", "¥"];
    let mut mask = TokenMask::default();
    for (display, strictness) in settings() {
        let grammar = grammar(display, strictness, &[]);
        for source in [
            "\\textbf{\\textrm{",
            "\\textbf{\\textsf{",
            "\\textit{\\textrm{",
            "\\textit{\\textsf{",
            "\\textsf{\\textbf{",
        ] {
            let mut state = grammar.start();
            feed_source(&mut state, source).unwrap_or_else(|e| panic!("{source}: {e:?}"));
            assert!(!state.permits(Terminal::Char { c: '¥', marks: "" }));
            assert!(state.permits(Terminal::Char {
                c: 'ℝ', marks: ""
            }));
            for tokens in [tokens, reversed] {
                let vocabulary = vocabulary(&grammar, &tokens, &[]);
                assert_equivalent(&vocabulary, &state, &mut mask, &[]);
                assert_eq!(mask.count(), 3, "{source}");
            }
        }
    }
}

#[test]
fn a_space_after_a_control_space_may_be_real() {
    // `\ ` takes one newline; the next is a token of its own, which `KaTeX`
    // matches against parameter texts and refuses as a primitive argument.
    for (display, strictness) in settings() {
        let grammar = grammar(display, strictness, &[]);
        for source in [
            "\\def\\a#1\\ \n\n{#1}\\a x\\ y",
            "\\def\\a\\ \n\n{}\\a\\ x",
            "\\def\\a#1 {#1}\\a x\\ \n\n}",
            "\\mathchoice\\ \n\n bcd",
            "\\mathchoice a\\ \n\n cd",
        ] {
            assert_ne!(reads(&grammar, source), Some(true), "{source:?}");
        }
        // In a list it changes nothing.
        for source in ["x\\ \n\ny", "\\text{a\\ \n\n}", "x^\\ \n\n 2"] {
            assert_eq!(reads(&grammar, source), Some(true), "{source:?}");
        }
    }
}

#[test]
fn a_macro_argument_leaves_room_for_the_next_one() {
    let tokens = vocabulary_tokens();
    let mut mask = TokenMask::default();
    for (display, strictness) in settings() {
        let grammar = grammar(display, strictness, &[]);
        let vocabulary = vocabulary(&grammar, &tokens, DENIED);
        let pair = "\\def\\a#1#2{#1#2}\\a";
        for argument in [
            "\\sqrt",
            "\\hat",
            "\\mathbf",
            "\\big",
            "^",
            "{\\sqrt}",
            "\\begin",
            "\\color",
            "\\operatorname",
            "\\genfrac",
            "\\char",
            "\\left",
        ] {
            let source = format!("{pair}{argument}");
            let mut state = grammar.start();
            let _ = feed_source(&mut state, &source);
            vocabulary.mask(&state, &mut mask);
            // Whatever was taken, something other than space can follow.
            assert!(
                mask.iter()
                    .filter_map(|id| vocabulary.token(id))
                    .any(|t| !t.trim().is_empty() && !t.starts_with('%')),
                "{source:?}"
            );
            // The argument is refused, not only left without a continuation.
            if argument != "{\\sqrt}" {
                assert_eq!(reads(&grammar, &source), None, "{source:?}");
            }
        }
        // A skipped parameter between them changes nothing.
        assert_eq!(
            reads(&grammar, "\\def\\a#1#2#3{#1#3}\\a\\sqrt"),
            None,
            "skipped parameter"
        );
        for source in ["{\\sqrt2}3", "{x^2}3", "\\alpha 3", "2\\sqrt3"] {
            assert_eq!(
                reads(&grammar, &format!("{pair}{source}")),
                Some(true),
                "{source}"
            );
        }
        // The last argument may still need more.
        assert_eq!(reads(&grammar, &format!("{pair}2\\sqrt")), Some(false));
    }
}

#[test]
fn a_new_name_cannot_come_from_a_vocabulary() {
    // Design section 13: the engine falls back to closers.
    let tokens = vocabulary_tokens();
    let grammar = grammar(false, Strictness::Default, &[]);
    let vocabulary = Vocabulary::new(&grammar, &tokens).unwrap_or_else(|e| panic!("{e}"));
    let mut state = grammar.start();
    feed_source(&mut state, "\\newcommand{").unwrap_or_else(|e| panic!("{e:?}"));
    assert!(state.permits(Terminal::Name("\\zz")));
    let mut mask = TokenMask::default();
    vocabulary.mask(&state, &mut mask);
    assert!(
        mask.iter()
            .filter_map(|id| vocabulary.token(id))
            // One character past ASCII, such as `é`, can be a new name.
            .all(|t| {
                let name = t.trim();
                let mut chars = name.chars();
                name.is_empty()
                    || t.starts_with('%')
                    || chars.next().is_some_and(|c| !c.is_ascii()) && chars.next().is_none()
            })
    );
}

fn percentile(sorted: &[Duration], percent: usize) -> Duration {
    sorted
        .get((sorted.len() - 1) * percent / 100)
        .copied()
        .unwrap_or_default()
}

#[test]
#[ignore = "a measurement, not a check"]
fn mask_speed() {
    speed(&vocabulary_tokens());
    let mut owned: Vec<String> = vocabulary_tokens().into_iter().map(str::to_owned).collect();
    // Up to 2000 tokens with what else a tokenizer would add: letter pairs
    // and digits.
    let letters = || ('a'..='z').chain('A'..='Z');
    let pairs = letters().flat_map(|a| letters().map(move |b| format!("{a}{b}")));
    let digits = (10..300).map(|n| n.to_string());
    let add = 2000 - owned.len();
    owned.extend(digits.take(add / 3).chain(pairs).take(add));
    let tokens: Vec<&str> = owned.iter().map(String::as_str).collect();
    speed(&tokens);
}

/// Prints the time to prepare `tokens` and to mask every state.
fn speed(tokens: &[&str]) {
    let sources = sources();
    for (display, strictness) in settings() {
        let grammar = grammar(display, strictness, &[]);
        let start = Instant::now();
        let vocabulary = Vocabulary::new(&grammar, tokens).unwrap_or_else(|e| panic!("{e}"));
        let built = start.elapsed();
        let (_, mut states) = corpus_states(&grammar, &sources);
        for source in PREFIXES {
            let mut state = grammar.start();
            let _ = feed_source(&mut state, source);
            states.push(state);
        }
        let mut mask = TokenMask::default();
        vocabulary.mask(&grammar.start(), &mut mask);
        let mut times = Vec::new();
        let mut worst = (Duration::ZERO, None);
        for state in &states {
            // The best of three, to leave the scheduler out.
            let time = (0..3)
                .map(|_| {
                    let start = Instant::now();
                    vocabulary.mask(std::hint::black_box(state), &mut mask);
                    start.elapsed()
                })
                .min()
                .unwrap_or_default();
            if time > worst.0 {
                worst = (time, Some(state));
            }
            times.push(time);
        }
        times.sort();
        let classes = Instant::now();
        for state in &states {
            std::hint::black_box(state.allowed_next());
        }
        println!(
            "{strictness:?} display={display}: {} tokens, {} shapes, new {built:?}; {} states: \
             median {:?}, p99 {:?}, max {:?}; allowed_next mean {:?}",
            vocabulary.len(),
            vocabulary.shape_count(),
            states.len(),
            percentile(&times, 50),
            percentile(&times, 99),
            worst.0,
            classes.elapsed() / u32::try_from(states.len()).unwrap_or(1),
        );
        println!(
            "  worst: {:?}",
            worst
                .1
                .map(|s| (s.mode(), s.open_constructs().collect::<Vec<_>>()))
        );
    }
}

#[test]
fn an_operator_name_in_bold_text_takes_only_ascii() {
    // `\textbf{$\operatorname{a}$}` renders; the body there takes no glyph
    // that is not ASCII, so the mask may not group `é` with one that is.
    let tokens = vocabulary_tokens();
    let mut mask = TokenMask::default();
    for (display, strictness) in settings() {
        let grammar = grammar(display, strictness, &[]);
        for source in [
            "\\textbf{$\\operatorname",
            "\\textbf{$\\operatorname{",
            "\\textit{$\\operatorname*{",
        ] {
            let mut state = grammar.start();
            assert!(feed_source(&mut state, source).is_ok(), "{source}");
            for deny in [DENIED, &[]] {
                let vocabulary = vocabulary(&grammar, &tokens, deny);
                assert_equivalent(&vocabulary, &state, &mut mask, deny);
            }
        }
    }
}
