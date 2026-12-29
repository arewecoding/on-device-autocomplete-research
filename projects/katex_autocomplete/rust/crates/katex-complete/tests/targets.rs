//! The correctness targets of design section 11 that the core machine covers,
//! and robustness on random terminals.

use std::collections::HashSet;
use std::sync::Arc;

use katex_complete::grammar::{
    ErrorKind, Grammar, GrammarState, Macro, MacroError, Strictness, feed_source,
};
use katex_complete::{CmdId, MathMode, Terminal};

fn host_macro(name: &str, expansion: &str, parameters: u8) -> Macro {
    Macro {
        name: name.to_owned(),
        expansion: expansion.to_owned(),
        parameters,
    }
}

fn grammar(mode: MathMode, strictness: Strictness) -> Arc<Grammar> {
    Grammar::new(mode, strictness, &[]).unwrap_or_else(|e| panic!("{e:?}"))
}

/// The state after a source that must be read to its end.
fn read(source: &str) -> GrammarState {
    let mut state = grammar(MathMode::Inline, Strictness::Default).start();
    if let Err(rejection) = feed_source(&mut state, source) {
        panic!("{source:?}: {rejection:?}");
    }
    state
}

/// Why the source is refused at some token.
fn refusal(source: &str) -> ErrorKind {
    let mut state = grammar(MathMode::Inline, Strictness::Default).start();
    match feed_source(&mut state, source) {
        Ok(()) => panic!("{source:?} was read"),
        Err(rejection) => rejection.kind,
    }
}

fn complete(source: &str) -> bool {
    read(source).is_complete()
}

/// The command and argument index of each open construct, innermost first.
fn open(state: &GrammarState) -> Vec<(Option<String>, Option<u8>)> {
    state
        .open_constructs()
        .map(|c| (c.command, c.argument))
        .collect()
}

#[test]
fn big_operators_wait_for_no_argument() {
    for source in [
        "\\sum",
        "\\int",
        "\\lim",
        "\\sum_1^2\\limits",
        "\\int\\nolimits",
    ] {
        let state = read(source);
        let waiting = state.open_constructs().any(|c| c.argument.is_some());
        assert!(!waiting, "{source}");
    }
    assert!(complete("\\sum"));
    assert!(complete("\\lim x"));
}

#[test]
fn a_brace_after_a_finished_command_opens_a_plain_group() {
    for source in ["\\frac12{", "\\alpha{"] {
        assert_eq!(open(&read(source)), [(None, None)], "{source}");
        assert!(complete(&format!("{source}}}")), "{source}");
    }
}

#[test]
fn left_and_right_are_tracked() {
    let state = read("\\left(x");
    assert_eq!(open(&state), [(Some("\\left".to_owned()), None)]);
    assert!(!state.is_complete());
    assert!(complete("\\left(x\\right)"));
    assert!(complete("\\left.\\frac{\\middle|}2\\right\\}^2"));
    assert_eq!(refusal("\\middle|"), ErrorKind::MiddleWithoutLeft);
    assert_eq!(
        refusal("\\left(x\\right)\\middle|"),
        ErrorKind::MiddleWithoutLeft
    );
    assert_eq!(refusal("\\right)"), ErrorKind::UnmatchedCloser);
    assert_eq!(refusal("\\left({\\right)"), ErrorKind::UnmatchedCloser);
    assert_eq!(refusal("\\left(x}"), ErrorKind::UnmatchedCloser);
    assert_eq!(refusal("\\left x"), ErrorKind::InvalidDelimiter);
}

#[test]
fn an_option_opens_only_directly_after_a_command_that_takes_one() {
    for source in ["\\sqrt[", "\\sqrt [", "\\xrightarrow[", "\\smash["] {
        let state = read(source);
        assert!(!state.is_complete(), "{source}");
        assert!(!state.permits(Terminal::EndGroup), "{source}");
    }
    assert!(complete("\\sqrt[3]{x}"));
    // Anywhere else `[` is a symbol.
    for source in [
        "\\frac[1]",
        "\\alpha[",
        "x[",
        "\\sqrt{x}[",
        "\\sqrt x[",
        "a\\\\ [",
    ] {
        assert!(complete(source), "{source}");
    }
    // Directly after `\\` it opens a size.
    assert!(!complete("a\\\\["));
    assert!(complete("a\\\\[1em]"));
    assert_eq!(refusal("a\\\\[1xy"), ErrorKind::InvalidSize);
}

#[test]
fn a_command_prefix_is_no_command() {
    assert_eq!(CmdId::from_name("\\al"), None);
    assert_eq!(refusal("\\al"), ErrorKind::UnknownCommand);
    let alpha = CmdId::from_name("\\alpha").unwrap_or_else(|| panic!("no \\alpha"));
    let state = grammar(MathMode::Inline, Strictness::Default).start();
    assert!(state.permits(Terminal::Command(alpha)));
}

#[test]
fn brackets_have_no_dead_ends() {
    for source in [
        "\\sqrt[\\sqrt[",
        "\\sqrt[a\\\\[",
        "\\sqrt[\\left]",
        "\\sqrt[\\big]",
        "\\sqrt[\\frac]",
        "\\sqrt[\\frac{a}]",
        "\\sqrt[x^]",
        "\\sqrt[\\mod]",
        "\\sqrt[\\begingroup]",
        "\\sqrt[\\char`]",
        "\\sqrt[\\url{]",
        "\\sqrt[\\rule[",
        "\\sqrt[\\bgroup]",
    ] {
        let mut state = grammar(MathMode::Inline, Strictness::Default).start();
        assert!(feed_source(&mut state, source).is_err(), "{source}");
    }
    for source in [
        "\\sqrt[[]{}",
        "\\sqrt[{]}]{}",
        "\\sqrt[{\\sqrt[2]x}]y",
        "\\sqrt[\\kern1em]x",
        "\\sqrt[\\left.\\right\\rbrack]x",
        "\\sqrt[{a}b]x",
        "\\sqrt[{a}{b} ]x",
    ] {
        assert!(complete(source), "{source}");
    }
    // `KaTeX` strips the outer braces of such an option.
    assert_eq!(refusal("\\sqrt[{a}{b}]"), ErrorKind::UnmatchedCloser);
}

#[test]
fn infix_scripts_and_limits() {
    for source in [
        "a\\over b",
        "a\\over\\large b\\over c",
        "\\frac\\over2",
        "x'^2_1",
        "x_1^\\relax2",
        "x^2\u{b2}",
        "{}\u{b2}",
        "\\sum'_1\\limits",
    ] {
        assert!(complete(source), "{source}");
    }
    for (source, kind) in [
        ("a\\over b\\over c", ErrorKind::DoubleInfix),
        ("a\\over\\displaystyle b\\over c", ErrorKind::DoubleInfix),
        ("a\\over_", ErrorKind::DoubleSubscript),
        ("x^1^", ErrorKind::DoubleSuperscript),
        ("x' ^", ErrorKind::DoubleSuperscript),
        ("x' '", ErrorKind::DoubleSuperscript),
        ("x\u{b2}^", ErrorKind::DoubleSuperscript),
        ("{\\sum}\\limits", ErrorKind::LimitsWithoutOperator),
        ("\\sum\\relax\\limits", ErrorKind::LimitsWithoutOperator),
        ("x^\\sum", ErrorKind::NotAllowedAsArgument),
        ("x^\\left", ErrorKind::NotAllowedAsArgument),
    ] {
        assert_eq!(refusal(source), kind, "{source}");
    }
}

#[test]
fn what_later_tasks_add_is_refused() {
    for source in ["\\noexpand", "\\expandafter", "\\tmspace", "\\["] {
        let mut state = grammar(MathMode::Display, Strictness::Default).start();
        assert!(feed_source(&mut state, source).is_err(), "{source}");
    }
}

#[test]
fn nesting_is_capped_without_a_dead_end() {
    let mut state = grammar(MathMode::Inline, Strictness::Default).start();
    let mut opened = 0;
    while state.feed(Terminal::BeginGroup).is_ok() {
        opened += 1;
        assert!(opened < 1000);
    }
    for _ in 0..opened {
        assert_eq!(state.feed(Terminal::EndGroup), Ok(()));
    }
    assert!(state.is_complete());
}

#[test]
fn a_url_takes_percent_literally_outside_scanned_arguments() {
    assert!(complete("\\url{a%b}"));
    assert!(complete("\\href{a%b}{x}"));
    assert!(complete("{\\url{a%b}}"));
    assert!(!complete("\\mathrm{\\url{a%b}}"));
}

/// A small deterministic generator.
struct Random(u64);

impl Random {
    fn below(&mut self, limit: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 % limit as u64).unwrap_or(0)
    }
}

fn character(c: char) -> Terminal<'static> {
    Terminal::Char { c, marks: "" }
}

fn command(name: &str) -> Terminal<'static> {
    Terminal::Command(CmdId::from_name(name).unwrap_or_else(|| panic!("no {name}")))
}

const CHARS: &str = "x1[]*().|'+=#`\"$$$@@<>AVemur#a\u{b2}\u{2081}\u{2211}\u{222b}\u{e9}\u{3b1}";
const COMMON: [&str; 51] = [
    "\\frac",
    "\\sqrt",
    "\\left",
    "\\right",
    "\\middle",
    "\\big",
    "\\over",
    "\\above",
    "\\large",
    "\\bf",
    "\\color",
    "\\textcolor",
    "\\text",
    "\\mathrm",
    "\\hat",
    "\\'",
    "\\sum",
    "\\limits",
    "\\relax",
    "\\\\",
    "\\kern",
    "\\hspace",
    "\\rule",
    "\\raisebox",
    "\\genfrac",
    "\\char",
    "\\url",
    "\\href",
    "\\operatorname",
    "\\mathchoice",
    "\\Bra",
    "\\substack",
    "\\mod",
    "\\pmod",
    "\\bgroup",
    "\\egroup",
    "\\htmlData",
    "\\includegraphics",
    "\\smash",
    "\\xrightarrow",
    "\\colorbox",
    "\\textbf",
    "\\verb",
    "\\mathop",
    "\\cr",
    "\\newline",
    "\\hline",
    "\\tag",
    "\\(",
    "\\)",
    "\\end",
];

fn random_terminal(random: &mut Random) -> Terminal<'static> {
    match random.below(26) {
        20..=22 => command(DEFINING[random.below(DEFINING.len())]),
        23..=25 => [
            Terminal::Name("\\a"),
            Terminal::Name("\\b"),
            Terminal::Name("\\RR"),
            Terminal::Name("\\vect"),
            Terminal::Char { c: '#', marks: "" },
            Terminal::Hash,
            Terminal::Char { c: '1', marks: "" },
            Terminal::Char { c: '2', marks: "" },
            Terminal::Char { c: '[', marks: "" },
            Terminal::Char { c: ']', marks: "" },
            Terminal::Char { c: 'x', marks: "" },
            Terminal::Char { c: '|', marks: "" },
        ][random.below(12)],
        0..=2 => Terminal::BeginGroup,
        3..=4 => Terminal::EndGroup,
        5 => Terminal::Sup,
        6 => Terminal::Sub,
        7 => Terminal::Space,
        8..=11 => {
            let count = CHARS.chars().count();
            character(CHARS.chars().nth(random.below(count)).unwrap_or('x'))
        }
        12..=15 => command(COMMON[random.below(COMMON.len())]),
        // `\begin` comes with its name, below.
        16 => CmdId::from_index(random.below(katex_catalog::commands().len()))
            .filter(|id| !matches!(id.command().name, "\\begin" | "\\end"))
            .map_or(Terminal::Space, Terminal::Command),
        17 => [
            Terminal::Name("\\begingroup"),
            Terminal::Name("\\endgroup"),
            Terminal::Name("\\nope"),
            Terminal::ControlSpace,
        ][random.below(4)],
        18 => [
            Terminal::Amp,
            Terminal::Hash,
            Terminal::LoneBackslash,
            Terminal::Invalid,
            Terminal::Comment { terminated: true },
            Terminal::Verb {
                terminated: true,
                drawable: true,
            },
            Terminal::Verb {
                terminated: false,
                drawable: true,
            },
            Terminal::Verb {
                terminated: true,
                drawable: false,
            },
        ][random.below(8)],
        _ => Terminal::Char {
            c: 'e',
            marks: "\u{301}",
        },
    }
}

/// The commands that define, and those that walk their argument.
const DEFINING: [&str; 13] = [
    "\\def",
    "\\gdef",
    "\\edef",
    "\\let",
    "\\futurelet",
    "\\global",
    "\\newcommand",
    "\\renewcommand",
    "\\providecommand",
    "\\message",
    "\\show",
    "\\Set",
    "\\Braket",
];

/// The terminals as source, for a failure message.
fn text(terminals: &[Terminal<'_>]) -> String {
    terminals
        .iter()
        .map(|terminal| match *terminal {
            Terminal::Command(id) => format!("{} ", id.command().name),
            Terminal::Name(name) => format!("{name} "),
            Terminal::Char { c, marks } => format!("{c}{marks}"),
            Terminal::BeginGroup => "{".to_owned(),
            Terminal::EndGroup => "}".to_owned(),
            Terminal::Sup => "^".to_owned(),
            Terminal::Sub => "_".to_owned(),
            Terminal::Space => " ".to_owned(),
            Terminal::ControlSpace => "\\ ".to_owned(),
            Terminal::Comment { .. } => "%\n".to_owned(),
            Terminal::Verb { .. } => "\\verb|a|".to_owned(),
            other => format!("{other:?}"),
        })
        .collect()
}

/// What closes constructs and fills arguments.
fn fillers() -> Vec<Terminal<'static>> {
    let mut fillers = vec![
        Terminal::EndGroup,
        character(']'),
        character('.'),
        Terminal::Name("\\endgroup"),
        command("\\egroup"),
        command("\\right"),
        character('$'),
        command("\\)"),
        character('>'),
        character('<'),
        character('A'),
        character('V'),
        character('='),
        Terminal::BeginGroup,
    ];
    fillers.extend("mue10=ard23456789".chars().map(character));
    // What a definition and the argument of a macro can always take.
    fillers.extend([
        Terminal::Name("\\zzq"),
        command("\\relax"),
        command("\\alpha"),
        command("\\def"),
    ]);
    fillers
}

/// `\begin{name}` or `\end{name}`.
fn environment(command_name: &str, name: &'static str) -> Vec<Terminal<'static>> {
    let mut terminals = vec![command(command_name), Terminal::BeginGroup];
    terminals.extend(name.chars().map(character));
    terminals.push(Terminal::EndGroup);
    terminals
}

/// Closes the environment that is innermost, if one is. A part of `\end{name}`
/// may have been read.
fn end_environment(state: &mut GrammarState) -> bool {
    let before = open(state).len();
    let Some(name) = state.open_constructs().next().and_then(|c| c.command) else {
        return false;
    };
    let Some(environment_name) = katex_catalog::environment(&name).map(|e| e.name) else {
        return false;
    };
    let chunk = environment("\\end", environment_name);
    (0..chunk.len()).any(|start| {
        let mut next = state.clone();
        let closed = chunk[start..]
            .iter()
            .all(|&terminal| next.feed(terminal).is_ok())
            && open(&next).len() < before;
        if closed {
            *state = next;
        }
        closed
    })
}

/// Fills the argument of an environment that is being read, after which its
/// first cell opens.
fn fill_preamble(state: &mut GrammarState) -> bool {
    [
        vec![Terminal::BeginGroup, Terminal::EndGroup],
        vec![Terminal::EndGroup],
        // The count of `alignat` is at least 1.
        vec![Terminal::BeginGroup, character('1'), Terminal::EndGroup],
        vec![character('1'), Terminal::EndGroup],
        vec![character('c'), character(']')],
        vec![character(']')],
    ]
    .into_iter()
    .any(|fill| {
        let mut next = state.clone();
        let opened = fill.into_iter().all(|terminal| next.feed(terminal).is_ok())
            && open(&next).len() > open(state).len();
        if opened {
            *state = next;
        }
        opened
    })
}

/// Types the delimiters that a macro still waits for, which are in the
/// definition and so among what was read.
fn replay(state: &mut GrammarState, read: &[Terminal<'static>]) -> bool {
    let before = open(state);
    // The call that waits is over once fewer constructs have its name.
    let named = |now: &[(Option<String>, Option<u8>)]| {
        let wanted = before.first().map(|c| &c.0);
        now.iter().filter(|c| Some(&c.0) == wanted).count()
    };
    (0..read.len()).any(|start| {
        let mut next = state.clone();
        for &terminal in &read[start..] {
            if next.feed(terminal).is_err() {
                return false;
            }
            if next.is_complete() || named(&open(&next)) < named(&before) {
                *state = next;
                return true;
            }
        }
        false
    })
}

/// Finishes the name of an environment, for a macro that stands for
/// `\begin` and so leaves its name to be typed.
fn name_environment(state: &mut GrammarState) -> bool {
    let before = open(state).len();
    katex_catalog::environments().iter().any(|entry| {
        // From `\begin` itself the brace comes first; inside it, a suffix.
        let mut name = vec![Terminal::BeginGroup];
        name.extend(entry.name.chars().map(character));
        name.push(Terminal::EndGroup);
        (0..name.len()).any(|start| {
            let mut next = state.clone();
            let opened = name[start..]
                .iter()
                .all(|&terminal| next.feed(terminal).is_ok())
                && open(&next).len() > before;
            if opened {
                *state = next;
            }
            opened
        })
    })
}

/// Closes braces until a construct ends: the body of a definition counts
/// them without opening anything.
fn close_braces(state: &mut GrammarState) -> bool {
    let before = open(state).len();
    let mut next = state.clone();
    for _ in 0..200 {
        if next.feed(Terminal::EndGroup).is_err() {
            return false;
        }
        if next.is_complete() || open(&next).len() < before {
            *state = next;
            return true;
        }
    }
    false
}

/// Ends a row size in brackets, which may hold anything before the size.
fn close_row_size(state: &mut GrammarState) -> bool {
    (0..12).any(|braces| {
        let mut next = state.clone();
        let size = "1mm]".chars().map(character);
        let closed = std::iter::repeat_n(Terminal::EndGroup, braces)
            .chain(size)
            .all(|terminal| next.feed(terminal).is_ok())
            && (next.is_complete() || end_environment(&mut next));
        if closed {
            *state = next;
        }
        closed
    })
}

/// Whether some fillers lead from the state to one with less left to do.
fn advances(state: &mut GrammarState, fillers: &[Terminal<'static>], depth: usize) -> bool {
    let before = open(state);
    let better = |next: &GrammarState| {
        let now = open(next);
        next.is_complete()
            || now.len() < before.len()
            || (now.len() == before.len()
                && now.first().and_then(|c| c.1) > before.first().and_then(|c| c.1))
    };
    let mut seen = HashSet::new();
    let mut level = vec![state.clone()];
    for _ in 0..depth {
        let mut next_level = Vec::new();
        for from in &level {
            for &terminal in fillers {
                let mut next = from.clone();
                if next.feed(terminal).is_err() {
                    continue;
                }
                if better(&next) {
                    *state = next;
                    return true;
                }
                if seen.len() < 40_000 && seen.insert(next.clone()) {
                    next_level.push(next);
                }
            }
        }
        level = next_level;
    }
    false
}

#[test]
fn random_terminals_never_panic_or_reach_a_dead_end() {
    let fillers = fillers();
    // Enough to leave a literal with many braces open, without opening more.
    let closing: Vec<_> = fillers
        .iter()
        .copied()
        .filter(|&t| t != Terminal::BeginGroup)
        .collect();
    let mut random = Random(0x9E37_79B9_7F4A_7C15);
    for round in 0..6000 {
        let mode = if round % 3 == 0 {
            MathMode::Display
        } else {
            MathMode::Inline
        };
        let strictness = if round % 2 == 0 {
            Strictness::Error
        } else {
            Strictness::Default
        };
        let host = if round % 4 < 2 {
            Vec::new()
        } else {
            vec![
                host_macro("\\RR", "\\mathbb{R}", 0),
                host_macro("\\vect", "\\left(\\mathbf{#1}\\right)", 1),
            ]
        };
        let mut state = Grammar::new(mode, strictness, &host)
            .unwrap_or_else(|e| panic!("{e:?}"))
            .start();
        let mut read = Vec::new();
        for _ in 0..200 {
            if random.below(12) == 0 {
                let names = katex_catalog::environments();
                let name = names[random.below(names.len())].name;
                // Half a name would be out of the fillers' reach.
                let mut next = state.clone();
                let chunk = environment("\\begin", name);
                if chunk.iter().all(|&terminal| {
                    let permitted = next.permits(terminal);
                    assert_eq!(next.feed(terminal).is_ok(), permitted);
                    permitted
                }) {
                    state = next;
                    read.extend(chunk);
                }
            }
            let terminal = random_terminal(&mut random);
            let before = state.clone();
            let permitted = state.permits(terminal);
            let result = state.feed(terminal);
            assert_eq!(result.is_ok(), permitted);
            if result.is_err() {
                assert_eq!(state, before);
            } else {
                read.push(terminal);
            }
            let _ = (state.mode(), state.lex_mode(), state.is_complete());
            if read.len() >= 24 {
                break;
            }
        }
        let mut completion = state.clone();
        let mut steps = 0;
        while !completion.is_complete() {
            steps += 1;
            assert!(
                steps < 100
                    && (close_braces(&mut completion)
                        || fill_preamble(&mut completion)
                        || end_environment(&mut completion)
                        || advances(&mut completion, &fillers, 6)
                        || advances(&mut completion, &closing, 60)
                        || replay(&mut completion, &read)
                        || name_environment(&mut completion)
                        || close_row_size(&mut completion)),
                "no completion: {mode:?} {strictness:?} {:?} after {}",
                open(&completion),
                text(&read)
            );
        }
    }
}

/// Each case holds what `KaTeX` 0.19.1 does with it: whether it renders under
/// this `strict` setting, inline.
fn agrees_with_katex(strictness: Strictness, renders: bool, sources: &[&str]) {
    for source in sources {
        let mut state = grammar(MathMode::Inline, strictness).start();
        let accepted = feed_source(&mut state, source).is_ok() && state.is_complete();
        assert_eq!(accepted, renders, "{strictness:?} {source:?}");
    }
}

#[test]
fn text_without_a_font_is_refused() {
    for strictness in [Strictness::Error, Strictness::Default] {
        agrees_with_katex(
            strictness,
            false,
            &[
                "\\textbf{\\texttt{a}}",
                "\\textit{\\texttt{a}}",
                "\\emph{\\texttt{a}}",
                "\\texttt{\\textbf{a}}",
                "\\texttt{\\textit{a}}",
                "\\texttt{\\emph{x}}",
                "\\textsf{\\textbf{\\textit{a}}}",
                "\\textit{\\textbf{\\textsf{a}}}",
                "\\textbf{\\textrm{\\texttt{a}}}",
                "\\textit{\\hbox{\\texttt{a}}}",
                "\\textbf{\\textup{\\texttt{a}}}",
                "x^\\textbf{\\texttt{a}}",
                "\\textbf{\\texttt a}",
                "\\textbf{\\texttt{ }}",
                "\\textbf{\\texttt{~}}",
                "\\textbf{\\texttt{\\ }}",
                "\\textbf{\\texttt{\\{}}",
                "\\textbf{\\texttt{\\char`a}}",
                "\\textbf{\\texttt{\\textmd{a} }}",
                "\\textbf{\\boxed{\\text{\\texttt{a}}}}",
            ],
        );
        agrees_with_katex(
            strictness,
            true,
            &[
                "\\textbf{\\texttt{}}",
                "\\textbf{\\texttt{\\textmd{a}}}",
                "\\textbf{\\textmd{\\texttt{a}}}",
                "\\textit{\\text{\\texttt{a}}}",
                "\\textit{\\textup{\\texttt{a}}}",
                "\\textit{\\emph{\\texttt{a}}}",
                "\\textbf{\\textsf{a}}",
                "\\textit{\\textsf{a}}",
                "\\textbf{\\texttt{\\quad\\rule{1em}{1em}}}",
                "\\textbf{\\texttt{\\verb|a|}}",
                "\\textbf{\\texttt{\\llap{a}}}",
                "\\textbf{\\boxed{x}}",
            ],
        );
    }
}

#[test]
fn ams_glyphs_are_refused_in_bold_and_italic() {
    for strictness in [Strictness::Error, Strictness::Default] {
        for font in ["textbf", "textit"] {
            for c in ['ℂ', 'ℍ', 'ℕ', 'ℙ', 'ℚ', 'ℝ', 'ℤ', '¥'] {
                agrees_with_katex(strictness, false, &[&format!("\\{font}{{{c}}}")]);
            }
            for code in ["A5", "2102", "210D", "2115", "2119", "211A", "211D", "2124"] {
                agrees_with_katex(strictness, false, &[&format!("\\{font}{{\\char\"{code}}}")]);
            }
        }
        agrees_with_katex(
            strictness,
            false,
            &[
                "\\textbf{\\char`ℂ}",
                "\\textbf{\\char`\\ℂ}",
                "\\textbf{\\boxed{ℂ}}",
                "\\textbf{\\boxed{\\varnothing}}",
                "\\textbf{\\boxed{a\\Box b}}",
                "\\textbf{\\boxed{\\char\"F0}}",
            ],
        );
        agrees_with_katex(
            strictness,
            true,
            &[
                "\\textbf{\\char`a}",
                "\\textbf{\\char\"210}",
                "\\textit{\\text{ℂ}}",
                "\\textbf{\\textmd{ℂ}}",
                "\\textbf{\\textrm{ℂ}}",
                "\\textit{\\textsf{ℝ}}",
                "\\emph{\\llap{ℤ}}",
                "\\textbf{\\textrm{\\char\"2102}}",
                "\\text{\\char\"2102}",
                "\\textbf{\\boxed{\\nleq}}",
            ],
        );
    }
}

#[test]
fn a_space_command_leaves_nothing_for_a_unicode_script() {
    agrees_with_katex(
        Strictness::Error,
        false,
        &[
            "\\hspace{1em}²",
            "\\hspace*{1em}²",
            "x\\hspace{1em}²",
            "\\hspace{1em}₁",
            "\\frac{\\hspace{1em}²}{}",
        ],
    );
    agrees_with_katex(Strictness::Error, true, &["\\kern1em²", "\\hskip1em²"]);
}

#[test]
fn u2094_is_not_a_unicode_subscript() {
    agrees_with_katex(
        Strictness::Error,
        false,
        &["x^2ₔ", "xₔ", "x'ₔ", "a\\over{}ₔ", "{}ₔ"],
    );
    agrees_with_katex(Strictness::Default, false, &["\\sum ₔ\\limits"]);
    agrees_with_katex(Strictness::Default, true, &["a\\over ₔ", "x_1ₔ"]);
    for strictness in [Strictness::Error, Strictness::Default] {
        agrees_with_katex(strictness, true, &["x\u{2093}", "x\u{2095}"]);
    }
}

/// The state in display math under the strictness, after a source that must be
/// read to its end.
fn read_display(strictness: Strictness, source: &str) -> GrammarState {
    let mut state = grammar(MathMode::Display, strictness).start();
    if let Err(rejection) = feed_source(&mut state, source) {
        panic!("{source:?}: {rejection:?}");
    }
    state
}

/// Why display math refuses the source at some token.
fn refusal_display(source: &str) -> ErrorKind {
    let mut state = grammar(MathMode::Display, Strictness::Default).start();
    match feed_source(&mut state, source) {
        Ok(()) => panic!("{source:?} was read"),
        Err(rejection) => rejection.kind,
    }
}

#[test]
fn an_environment_limits_the_columns_of_a_row() {
    let both = [Strictness::Error, Strictness::Default];
    for strictness in both {
        for (begin, cells) in [
            ("\\begin{split}", 2),
            ("\\begin{equation}", 1),
            ("\\begin{alignat}{2}", 4),
            ("\\begin{alignedat}{1}", 2),
            ("\\begin{subarray}{c}", 1),
        ] {
            let full = format!("{begin}{}", "&".repeat(cells - 1));
            let state = read_display(strictness, &full);
            assert!(!state.permits(Terminal::Amp), "{full} {strictness:?}");
            // A new row starts again.
            let state = read_display(strictness, &format!("{full}\\\\"));
            assert_eq!(state.permits(Terminal::Amp), cells > 1, "{full}");
        }
        for begin in [
            "\\begin{matrix}",
            "\\begin{cases}",
            "\\begin{gather}",
            "\\begin{aligned}",
            "\\begin{align}",
        ] {
            let state = read_display(strictness, &format!("{begin}&&&&&&&&&&&"));
            assert!(state.permits(Terminal::Amp), "{begin}");
        }
    }
    for begin in ["\\begin{array}{c}", "\\begin{darray}{c}"] {
        assert!(!read_display(Strictness::Error, begin).permits(Terminal::Amp));
        assert!(read_display(Strictness::Default, begin).permits(Terminal::Amp));
    }
    assert!(!read("x").permits(Terminal::Amp));
    assert_eq!(refusal("{a&"), ErrorKind::AmpersandOutsideAlignment);
    assert_eq!(
        refusal("\\begin{matrix}{a&"),
        ErrorKind::AmpersandOutsideAlignment
    );
}

#[test]
fn begin_expects_an_environment_name_and_end_its_match() {
    let state = read("\\begin{");
    assert!(state.permits(character('m')));
    for terminal in [Terminal::EndGroup, character('q'), command("\\alpha")] {
        assert!(!state.permits(terminal), "{terminal:?}");
    }
    assert!(!read("\\begin").permits(character('m')));
    assert_eq!(refusal("\\begin{foo}"), ErrorKind::UnknownEnvironment);
    assert!(complete("\\begin{matrix}a\\end{matrix}^2"));
    assert!(!complete("\\begin{matrix}a"));
    assert_eq!(refusal("\\begin{matrix}a}"), ErrorKind::UnmatchedCloser);
    assert_eq!(refusal("\\end{"), ErrorKind::UnmatchedCloser);
    assert!(!read("\\begin{matrix}{").permits(command("\\end")));
    let state = read("\\begin{matrix}\\end{");
    assert!(state.permits(character('m')) && !state.permits(character('p')));
    let constructs = open(&read("\\begin{matrix}"));
    assert_eq!(constructs, [(Some("matrix".to_owned()), None)]);
}

#[test]
fn display_environments_are_refused_inline() {
    for name in [
        "equation",
        "equation*",
        "align",
        "align*",
        "gather",
        "gather*",
        "split",
        "alignat",
        "alignat*",
        "CD",
    ] {
        let source = format!("\\begin{{{name}}}");
        let mut state = grammar(MathMode::Inline, Strictness::Default).start();
        assert!(feed_source(&mut state, &source).is_err(), "{name}");
        read_display(Strictness::Default, &source);
    }
}

#[test]
fn a_horizontal_line_starts_a_row() {
    for source in [
        "\\begin{matrix}\\hline",
        "\\begin{matrix} \\relax \\hline \\hdashline",
        "\\begin{matrix}a\\\\\\hline",
        "\\begin{matrix}a\\cr\\hline",
    ] {
        read(source);
    }
    for source in [
        "\\hline",
        "\\begin{matrix}a\\hline",
        "\\begin{matrix}a&\\hline",
        "\\begin{matrix}{\\hline",
        "\\begin{matrix}\\hline\\relax\\hline",
        "\\begin{matrix}\\relax\\relax\\hline",
    ] {
        assert_eq!(refusal(source), ErrorKind::MisplacedHline, "{source}");
    }
}

#[test]
fn cr_is_defined_only_in_environments_that_have_it() {
    read("\\begin{matrix}a\\cr[1em]");
    read("\\begin{matrix}{a\\cr");
    assert_eq!(refusal("a\\cr"), ErrorKind::UnknownCommand);
    assert_eq!(refusal("\\begin{matrix*}\\cr"), ErrorKind::UnknownCommand);
    assert!(complete("\\begin{matrix*}a\\cr b\\end{matrix*}"));
    let mut state = grammar(MathMode::Display, Strictness::Default).start();
    assert!(feed_source(&mut state, "\\begin{equation}a\\cr").is_err());
}

#[test]
fn a_tag_is_alone_until_its_row_ends() {
    let default = Strictness::Default;
    read_display(default, "a\\tag{1}b");
    assert_eq!(refusal_display("\\tag{1}\\tag"), ErrorKind::MultipleTag);
    assert_eq!(refusal_display("\\tag{\\tag"), ErrorKind::MultipleTag);
    for source in [
        "\\begin{align}\\tag{1}\\\\\\tag{2}",
        "\\begin{gather}\\tag*{1}\\\\\\tag{2}",
        "\\begin{equation}\\tag{1}\\end{equation}\\tag{2}",
    ] {
        read_display(default, source);
    }
    for source in [
        "\\begin{aligned}\\tag{1}\\end{aligned}\\tag",
        "\\tag{1}\\begin{split}a\\\\b\\end{split}\\tag",
        "\\begin{matrix}\\tag{1}\\\\\\tag",
    ] {
        assert_eq!(refusal_display(source), ErrorKind::MultipleTag, "{source}");
    }
    let mut state = grammar(MathMode::Inline, default).start();
    assert!(feed_source(&mut state, "\\tag").is_err());
}

#[test]
fn a_cd_arrow_takes_its_labels() {
    let default = Strictness::Default;
    let cd = |body: &str| format!("\\begin{{CD}}{body}");
    for body in ["A@>a>b>B", "@<<<", "@AaAbA", "@VVV", "@=", "@|", "@.\\\\@."] {
        let state = read_display(default, &format!("{}\\end{{CD}}", cd(body)));
        assert!(state.is_complete(), "{body}");
    }
    let state = read_display(default, &cd("@>"));
    assert_eq!(open(&state)[0], (Some("@".to_owned()), None));
    assert!(!state.permits(command("\\end")));
    for body in ["@x", "@>>>^", "@>>>'", "@>>>\\limits", "@=^"] {
        let mut state = grammar(MathMode::Display, default).start();
        assert!(feed_source(&mut state, &cd(body)).is_err(), "{body}");
    }
    // Outside `CD` it is a symbol.
    assert!(complete("x@"));
}

#[test]
fn text_commands_give_text_mode() {
    for source in [
        "\\text{",
        "\\textbf{",
        "\\hbox{",
        "\\colorbox{red}{",
        "\\raisebox{1em}{",
    ] {
        assert_eq!(
            read(source).mode(),
            katex_complete::grammar::Mode::Text,
            "{source}"
        );
    }
    assert_eq!(read("\\text{$").mode(), katex_complete::grammar::Mode::Math);
    assert_eq!(
        read("\\text{$x$").mode(),
        katex_complete::grammar::Mode::Text
    );
}

#[test]
fn math_in_text_is_closed_only_by_its_partner() {
    for source in [
        "\\text{$x^2$}",
        "\\text{\\(x\\)}",
        "\\text{$\\text{$x$}$}",
        "\\textbf{$\\begin{matrix}a&b\\end{matrix}$}",
    ] {
        assert!(complete(source), "{source}");
    }
    for source in [
        "$",
        "\\(",
        "\\)",
        "\\text{\\)",
        "\\text{$x\\)",
        "\\text{\\(x$",
        "\\text{$}",
        "\\text{${$",
        "\\text{\\]",
    ] {
        let mut state = grammar(MathMode::Inline, Strictness::Default).start();
        assert!(feed_source(&mut state, source).is_err(), "{source}");
    }
    assert_eq!(open(&read("\\text{$"))[0], (Some("$".to_owned()), None));
    for source in ["\\text{a^", "\\text{a_", "\\text{a&", "\\text{a\\over"] {
        let mut state = grammar(MathMode::Inline, Strictness::Default).start();
        assert!(feed_source(&mut state, source).is_err(), "{source}");
    }
}

#[test]
fn text_has_no_cdots_for_dots_to_become() {
    for source in [
        "\\text{\\dots}",
        "\\text{\\dots a}",
        "\\colorbox{red}{\\dots}",
    ] {
        assert!(complete(source), "{source}");
    }
    for source in ["\\text{\\dots=", "\\text{\\dots =", "\\hbox{\\dots\\to"] {
        assert_eq!(refusal(source), ErrorKind::WrongMode, "{source}");
    }
    assert!(complete("\\dots="));
}

fn accepted(source: &str, mode: MathMode) -> bool {
    let mut state = grammar(mode, Strictness::Default).start();
    feed_source(&mut state, source).is_ok() && state.is_complete()
}

#[test]
fn a_space_after_a_comment_is_no_digit_of_char() {
    for source in ["\\char%x\n 2", "{\\char%x\n 1}", "\\mathbf @\\char%x\n  '2"] {
        assert_eq!(refusal(source), ErrorKind::InvalidNumber, "{source}");
    }
    assert!(complete("\\char %x\n2"));
}

#[test]
fn genfrac_takes_no_delimiter_that_cannot_be_sized() {
    for source in [
        "\\genfrac!",
        "\\genfrac{}?",
        "\\genfrac{2}{?",
        "\\genfrac{\u{250c}",
    ] {
        assert_eq!(refusal(source), ErrorKind::InvalidDelimiter, "{source}");
    }
    assert!(complete("\\genfrac(){0pt}{}{a!}{b?}"));
    assert!(complete("\\genfrac{{!}}{}{0pt}{}{a}{b}"));
}

#[test]
fn mathchoice_takes_no_dots_that_look_ahead() {
    for dots in ["cdots", "dotsb", "dotsc", "dotsm", "dotso"] {
        let source = format!("\\mathchoice\\{dots} ");
        assert_eq!(
            refusal(&source),
            ErrorKind::NotAllowedAsArgument,
            "{source}"
        );
        assert!(complete(&format!("x^\\{dots} ")));
        assert!(complete(&format!("\\mathchoice{{\\{dots}}}{{}}{{}}{{}}")));
    }
}

#[test]
fn the_alignat_number_is_capped() {
    let source = |n: &str| format!("\\begin{{alignedat}}{{{n}}}a\\end{{alignedat}}");
    assert!(accepted(&source("512"), MathMode::Inline));
    for n in ["513", "121121212", "99999999999"] {
        assert!(!accepted(&source(n), MathMode::Inline), "{n}");
    }
}

#[test]
fn known_over_rejects_of_cd_and_tag() {
    for source in [
        "\\begin{CD}A@_a>b>B\\end{CD}",
        "\\begin{CD}A@'a>b>B\\end{CD}",
        "\\begin{CD}A@\u{b2}a>b>B\\end{CD}",
        "\\textbf{\\texttt{$\\tag{1}$}}",
        "\\textbf{$\\tag{\\text{\u{211d}}}$}",
        "\\texttt{$\\tag{\\textbf{a}}$}",
    ] {
        assert!(!accepted(source, MathMode::Display), "{source}");
    }
}

const BOTH: [Strictness; 2] = [Strictness::Error, Strictness::Default];

/// What `KaTeX` renders in display style is read, and what it rejects is not.
fn reads(renders: bool, sources: &[&str]) {
    for strictness in BOTH {
        for source in sources {
            let mut state = grammar(MathMode::Display, strictness).start();
            let accepted = feed_source(&mut state, source).is_ok() && state.is_complete();
            assert_eq!(accepted, renders, "{strictness:?} {source:?}");
        }
    }
}

/// The definition examples of the catalog.
#[test]
fn every_definition_command_is_read() {
    reads(
        true,
        &[
            "\\def[x]{x}",
            "\\global\\def\\foo{x} \\foo",
            "\\long\\def\\foo{x} \\foo",
            "\\gdef[x]{x}",
            "\\edef[x]{x}",
            "\\xdef[x]{x}",
            "x \\let y",
            "x \\futurelet y",
            "\\newcommand{\\foo}{x} \\foo",
            "\\renewcommand{x}{x}",
            "\\providecommand{x}{x}",
        ],
    );
}

#[test]
fn names_and_parameter_text() {
    reads(
        true,
        &[
            "\\def\\a#1#2{\\frac{#1}{#2}}\\a12",
            "\\def\\a#1.{#1}\\a xy.",
            "\\def\\a[#1]{#1}\\a[x]",
            "\\def\\a x#1{#1}\\a x y",
            "\\def\\a#1{\\begin{pmatrix}#1\\end{pmatrix}}\\a{a&b\\\\c&d}",
            "\\def\\arraystretch{1.5}\\begin{array}{c}a\\end{array}",
        ],
    );
    reads(
        false,
        &[
            "\\def{}",
            "\\def x",
            "\\def\\a#2{}",
            "\\def\\a#1#3{}",
            "\\def\\a#1{#1}\\a",
            "\\def\\a x#1{#1}\\a y y",
            "\\def\\arraystretch{0}",
            "\\def\\a{\\a}\\a",
            "\\def\\a{x^}\\a",
        ],
    );
}

#[test]
fn newcommand_checks_the_name_at_once() {
    for (source, kind) in [
        ("\\newcommand\\frac", ErrorKind::AlreadyDefined),
        ("\\newcommand x", ErrorKind::AlreadyDefined),
        ("\\def\\a{}\\newcommand{\\a", ErrorKind::AlreadyDefined),
        ("\\renewcommand\\zz", ErrorKind::NotDefined),
    ] {
        assert_eq!(refusal(source), kind, "{source}");
    }
    reads(
        true,
        &[
            "\\newcommand\\a[2]{#1#2}\\a{x}{y}",
            "\\newcommand{\\a}[ 1 ]{#1}\\a x",
            "\\renewcommand\\frac{x}\\frac",
            "\\providecommand\\frac{x}\\frac12",
            "{\\newcommand\\a{}}\\newcommand\\a{}",
        ],
    );
}

#[test]
fn let_and_futurelet_copy_a_token() {
    reads(
        true,
        &[
            "\\let\\a=b \\a",
            "\\let\\a b \\a",
            "\\let\\a\\relax",
            "\\let\\a=\\sum\\a\\limits",
            "\\def\\b{x}\\let\\a\\b\\def\\b{y}\\a",
            "\\futurelet\\a b c",
        ],
    );
    reads(true, &["\\let\\a"]);
    reads(false, &["\\let", "\\let\\a\\b\\a"]);
}

#[test]
fn prefixes_and_scope() {
    reads(
        true,
        &[
            "\\global\\long\\def\\a{x}\\a",
            "{\\gdef\\a{x}}\\a",
            "{\\global\\let\\a x}\\a",
            "\\left.\\def\\a{x}\\right.\\a",
            "\\text{$\\def\\a{x}$\\a}",
            "\\begingroup\\def\\a{x}\\a\\endgroup",
        ],
    );
    reads(
        false,
        &[
            "\\global x",
            "{\\def\\a{x}}\\a",
            "\\frac{\\def\\a{x}}{}\\a",
            "\\begingroup\\def\\a{x}\\endgroup\\a",
            "\\begin{matrix}\\def\\a{}&\\a\\end{matrix}",
        ],
    );
}

#[test]
fn a_use_is_read_as_its_body() {
    reads(
        true,
        &[
            "\\def\\a{\\over}1\\a2",
            "\\def\\a{\\left(}\\a x\\right)",
            "\\def\\a{bc}\\frac\\a d",
            "\\def\\a{bc} x^\\a",
        ],
    );
    reads(
        false,
        &[
            "\\def\\a{x^2}\\a^3",
            "\\def\\a{x}\\a\\limits",
            "\\def\\a{\\alpha}\\text{\\a}",
            "\\def\\a#1{#1}\\a{\\right)}",
        ],
    );
}

#[test]
fn messages_leave_nothing() {
    reads(
        true,
        &[
            "\\message{ab}x^2",
            "\\errmessage x",
            "x^2\\show\\a",
            "\\show",
        ],
    );
    reads(false, &["\\message}", "\\message{", "x^\\message{a}2"]);
}

#[test]
fn the_expansion_budget() {
    let times = |unit: &str, count: usize| unit.repeat(count);
    reads(
        true,
        &[
            &times("\\ne ", 200),
            &times("\\R ", 999),
            &format!("\\def\\a{{x}}{}", times("\\a", 999)),
        ],
    );
    reads(
        false,
        &[
            &times("\\ne ", 300),
            &times("\\R ", 1001),
            &format!("\\def\\a{{x}}{}", times("\\a", 1001)),
            &format!("\\Set{{{}}}", times("\\ne ", 40)),
        ],
    );
    assert_eq!(refusal(&times("\\ne ", 300)), ErrorKind::ExpansionLimit);
}

#[test]
fn walkers_expand_their_argument() {
    reads(
        true,
        &[
            "\\set{x|x>0}",
            "\\Set{x|x>0}",
            "\\Braket{a|b}",
            "\\Braket{x \\middle\\vert y}",
            "\\Bra{x}\\Ket{y}",
            "\\left\\{\\Set{x}\\right\\}",
        ],
    );
    // `KaTeX` rejects all of these.
    reads(
        false,
        &[
            "\\Set{x\\middle|y}",
            "\\Set{\\frac x\\R}",
            "\\Set{x^|}",
            "\\Set{\\begingroup\\endgroup}",
        ],
    );
}

fn with_macros(macros: &[Macro], renders: bool, sources: &[&str]) {
    for strictness in BOTH {
        let grammar =
            Grammar::new(MathMode::Inline, strictness, macros).unwrap_or_else(|e| panic!("{e:?}"));
        for source in sources {
            let mut state = grammar.start();
            let accepted = feed_source(&mut state, source).is_ok() && state.is_complete();
            assert_eq!(accepted, renders, "{strictness:?} {source:?}");
        }
    }
}

#[test]
fn host_macros() {
    let macros = [
        host_macro("\\RR", "\\mathbb{R}", 0),
        host_macro("\\vect", "\\mathbf{#1}", 1),
        host_macro("\\two", "\\frac{#1}{#2}", 2),
        host_macro("\\loop", "\\loop", 0),
        host_macro("\\twice", "#1#1", 1),
    ];
    // Checked against `KaTeX` 0.19.1 with its `macros` option.
    with_macros(
        &macros,
        true,
        &[
            "\\RR",
            "x\\in\\RR^n",
            "\\vect{x}",
            "\\vect x+1",
            "\\vect{\\vect{x}}",
            "\\two{1}{2}",
            "\\def\\RR{x}\\RR",
            "\\renewcommand\\RR{x}",
        ],
    );
    with_macros(
        &macros,
        false,
        &[
            "\\vect",
            "\\vect{x",
            "\\vect{\\right)}",
            "\\two{1}",
            "\\RR\\limits",
            "\\loop",
            "\\newcommand\\RR{x}",
            // `KaTeX` renders this: the argument is used twice.
            "\\twice{x}",
        ],
    );
}

#[test]
fn an_invalid_host_macro_is_an_error() {
    let new = |name: &str, expansion: &str, parameters| {
        Grammar::new(
            MathMode::Inline,
            Strictness::Default,
            &[host_macro(name, expansion, parameters)],
        )
        .map(|_| ())
    };
    for name in ["", "x", "\\a b", "ab"] {
        assert_eq!(new(name, "x", 0), Err(MacroError::Name(name.to_owned())));
    }
    assert_eq!(
        new("\\def", "x", 0),
        Err(MacroError::Reserved("\\def".to_owned()))
    );
    for (body, parameters) in [("{", 0), ("}{", 0), ("#", 0), ("#1#", 1)] {
        assert_eq!(
            new("\\a", body, parameters),
            Err(MacroError::Body("\\a".to_owned())),
            "{body}"
        );
    }
    assert_eq!(
        new("\\a", "#1", 2),
        Err(MacroError::Parameters("\\a".to_owned()))
    );
}

#[test]
fn a_waiting_macro_is_an_open_construct() {
    let grammar = Grammar::new(
        MathMode::Inline,
        Strictness::Default,
        &[host_macro("\\vect", "\\mathbf{#1}", 1)],
    )
    .unwrap_or_else(|e| panic!("{e:?}"));
    let mut state = grammar.start();
    assert_eq!(feed_source(&mut state, "\\vect{\\sqrt{"), Ok(()));
    let names: Vec<_> = state.open_constructs().filter_map(|c| c.command).collect();
    assert_eq!(names, ["\\sqrt", "\\vect", "\\mathbf"]);
}

#[test]
fn a_body_or_an_alias_does_not_close_an_option() {
    for source in [
        "\\def\\a{]}\\sqrt[\\a",
        "\\def\\a{2]}\\sqrt[\\a",
        "\\let\\a]\\sqrt[\\a",
        "\\def\\a{]}\\xrightarrow[\\a",
        "\\def\\a{]}\\smash[\\a",
        "\\def\\b{]}\\def\\a{\\sqrt[x\\b}\\a",
    ] {
        assert_eq!(refusal(source), ErrorKind::UnreachableClose, "{source}");
    }
    with_macros(&[host_macro("\\a", "]", 0)], false, &["\\sqrt[\\a{x}"]);
    // The body's own option.
    reads(
        true,
        &[
            "\\def\\a{\\sqrt[x]2}\\a",
            "\\def\\a{\\sqrt[}\\a x]{2}",
            "\\def\\a#1{\\xrightarrow[{#1}]{y}}\\a{3}",
            "\\def\\a#1{\\sqrt[\\frac{#1}2]x}\\a3",
        ],
    );
}

#[test]
fn nothing_defines_inside_an_option() {
    for definition in [
        "\\newcommand\\a",
        "\\providecommand",
        "\\let",
        "\\def",
        "\\message",
        "\\show",
    ] {
        let source = format!("\\sqrt[\\begin{{matrix}}{definition}");
        assert_eq!(
            refusal(&source),
            ErrorKind::NotAllowedAsArgument,
            "{source}"
        );
    }
}

#[test]
fn futurelet_does_not_read_a_defined_name_again() {
    reads(
        false,
        &[
            "\\def\\a{y}\\def\\b{\\a}\\futurelet\\a\\b{}",
            "\\def\\a{y}\\def\\b{\\a}\\futurelet\\a\\b\\frac12",
            "\\def\\a{y}\\def\\b{x^\\a}\\futurelet\\a\\b\\sum",
            "\\def\\a{y}\\def\\b{x^\\a}\\futurelet\\a\\b",
            "\\def\\b{\\c}\\def\\c{\\a}\\def\\a{}\\futurelet\\a\\b x",
        ],
    );
    // A defined name that cannot expand to the new one.
    reads(
        true,
        &[
            "\\def\\foo{F} \\futurelet\\nx\\foo x y",
            "\\def\\b{}\\futurelet\\a x\\b",
        ],
    );
    let macros = [
        host_macro("\\b", "", 0),
        host_macro("\\RR", "\\begin{matrix}\\b\\end{matrix}", 0),
    ];
    with_macros(&macros, false, &["\\futurelet\\b\\RR"]);
}

#[test]
fn a_delimited_argument_does_not_start_with_a_closing_brace() {
    for source in [
        "\\def\\a#1.{}\\a}",
        "\\def\\a#1.{x}\\a}",
        "x{\\def\\a#1.{}\\a}",
        "\\def\\a#1|{}\\a}",
        "\\gdef\\b#1#2={}\\b{}}",
    ] {
        assert_eq!(refusal(source), ErrorKind::UnmatchedCloser, "{source}");
    }
}

#[test]
fn a_verb_in_parameter_text_makes_a_macro_unusable() {
    for source in [
        "\\def\\a#1\\verb|a|{}\\a",
        "\\def\\a\\verb|a|{}\\a",
        "\\def\\a#1\\verb|a|{}\\a",
    ] {
        assert_eq!(refusal(source), ErrorKind::UnknownCommand, "{source}");
    }
}

#[test]
fn names_that_katex_expands_itself_are_reserved() {
    for name in ["\\smash", "\\phantom", "\\operatornamewithlimits"] {
        let source = format!("\\def{name}");
        assert_eq!(
            refusal(&source),
            ErrorKind::NotAllowedAsArgument,
            "{source}"
        );
        assert_eq!(
            Grammar::new(
                MathMode::Inline,
                Strictness::Default,
                &[host_macro(name, "\\left", 0)],
            )
            .map(|_| ()),
            Err(MacroError::Reserved(name.to_owned()))
        );
    }
}

#[test]
fn a_bar_in_a_walker_leaves_no_base_for_a_script() {
    let grammar = grammar(MathMode::Inline, Strictness::Error);
    for source in ["\\Set{\\|²}", "\\Braket{\\|₁}", "\\Set{|²}"] {
        let mut state = grammar.start();
        assert!(feed_source(&mut state, source).is_err(), "{source}");
    }
}

/// A known difference (design section 13): `KaTeX` renders all of these, but a
/// parameter cannot be handed on to another macro.
#[test]
fn a_parameter_is_not_passed_to_another_macro() {
    reads(
        false,
        &[
            "\\def\\b#1{#1}\\def\\a#1{\\b{#1}}\\a{x}",
            "\\newcommand\\a[1]{#1}\\newcommand\\b[1]{\\a{#1}}\\b{x}",
        ],
    );
    let vect = host_macro("\\vect", "\\mathbf{#1}", 1);
    for composed in [
        host_macro("\\uv", "\\hat{\\vect{#1}}", 1),
        host_macro("\\uv", "\\vect{#1}", 1),
        host_macro("\\uv", "\\vect", 0),
    ] {
        with_macros(&[vect.clone(), composed], false, &["\\uv{x}"]);
    }
}
