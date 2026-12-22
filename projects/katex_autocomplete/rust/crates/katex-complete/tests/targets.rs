//! The correctness targets of design section 11 that the core machine covers,
//! and robustness on random terminals.

use std::collections::HashSet;
use std::sync::Arc;

use katex_complete::grammar::{ErrorKind, Grammar, GrammarState, Strictness, feed_source};
use katex_complete::{CmdId, MathMode, Terminal};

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
    for source in [
        "\\begin",
        "\\end",
        "\\def",
        "\\newcommand",
        "\\let",
        "\\tag",
        "\\hline",
        "\\cr",
        "\\Set",
        "\\text{$",
        "\\text{\\(",
        "&",
    ] {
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

const CHARS: &str = "x1[]*().|'+=#`\"$emur#a\u{b2}\u{2081}\u{2211}\u{222b}\u{e9}\u{3b1}";
const COMMON: [&str; 44] = [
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
];

fn random_terminal(random: &mut Random) -> Terminal<'static> {
    match random.below(20) {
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
        16 => CmdId::from_index(random.below(katex_catalog::commands().len()))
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
            Terminal::Verb { terminated: true },
            Terminal::Verb { terminated: false },
        ][random.below(7)],
        _ => Terminal::Char {
            c: 'e',
            marks: "\u{301}",
        },
    }
}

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
        Terminal::BeginGroup,
    ];
    fillers.extend("mue10=ard".chars().map(character));
    fillers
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
                if seen.insert(next.clone()) {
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
    for round in 0..1500 {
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
        let mut state = grammar(mode, strictness).start();
        let mut read = Vec::new();
        for _ in 0..200 {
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
                    && (advances(&mut completion, &fillers, 6)
                        || advances(&mut completion, &closing, 60)),
                "no completion: {mode:?} {strictness:?} {:?} after {}",
                open(&completion),
                text(&read)
            );
        }
    }
}

/// Each case holds what `KaTeX` 0.17.0 does with it: whether it renders under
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
