//! `closers()`, partial words, `analyze` and recovery (design sections 6, 8
//! and 9). Every completion expected here is a line of
//! `rust/fixtures/grammar/closers.jsonl`, which `KaTeX` checks
//! (`rust/oracle/check-fixtures.mjs`).

use std::sync::Arc;

use katex_complete::grammar::{Analysis, ErrorKind, Grammar, Strictness, analyze, feed_source};
use katex_complete::{MathMode, PositionEncoding, Span};

const FIXTURES: &str = include_str!("../../../fixtures/grammar/closers.jsonl");

fn grammar(display: bool) -> Arc<Grammar> {
    let mode = if display {
        MathMode::Display
    } else {
        MathMode::Inline
    };
    Grammar::new(mode, Strictness::Default, &[]).unwrap()
}

fn at_end(source: &str, display: bool) -> Analysis {
    analyze(
        source,
        source.len(),
        PositionEncoding::Utf8,
        &grammar(display),
    )
}

fn completed(source: &str, analysis: &Analysis) -> String {
    let closers = analysis.closers();
    assert!(closers.complete, "{source:?} {closers:?}");
    let parts: String = closers.steps.iter().map(|s| s.text.as_str()).collect();
    assert_eq!(parts, closers.suffix, "{source:?}");
    let kept = closers
        .replace_partial
        .map_or(source, |span| &source[..span.start as usize]);
    format!("{kept}{}", closers.suffix)
}

fn json(source: &str) -> String {
    let escaped = source
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n");
    format!("{{\"source\":\"{escaped}\",")
}

/// `(display, source, source with its completion)`
fn check(cases: &[(bool, &str, &str)]) {
    for &(display, source, expected) in cases {
        let analysis = at_end(source, display);
        assert_eq!(analysis.diagnostics, [], "{source:?}");
        assert_eq!(completed(source, &analysis), expected, "{source:?}");
        assert!(
            FIXTURES
                .lines()
                .any(|line| line.starts_with(&json(expected))),
            "{expected:?} is not in the fixtures"
        );
        // The completion is complete input for the machine too.
        let mut state = grammar(display).start();
        feed_source(&mut state, expected).unwrap();
        assert!(state.is_complete(), "{expected:?}");
    }
}

#[test]
fn open_lists_are_closed() {
    check(&[
        (false, "{x", "{x}"),
        (false, "\\bgroup x", "\\bgroup x\\egroup"),
        (false, "\\begingroup x", "\\begingroup x\\endgroup"),
        (false, "\\text{$x", "\\text{$x$}"),
        (false, "\\text{\\(x", "\\text{\\(x\\)}"),
        (false, "\\left( x", "\\left( x\\right)"),
        (false, "\\left\\langle x", "\\left\\langle x\\right\\rangle"),
        (false, "\\left. x", "\\left. x\\right."),
        (false, "\\left] x", "\\left] x\\right]"),
        (false, "\\sqrt[\\left[", "\\sqrt[\\left[\\right.]{}"),
        (false, "\\sqrt[3", "\\sqrt[3]{}"),
        (false, "\\sqrt[{a}", "\\sqrt[{a}]{}"),
        (
            false,
            "\\left( {\\sqrt[{\\left[ x",
            "\\left( {\\sqrt[{\\left[ x\\right]}]{}}\\right)",
        ),
        (false, "\\left( x \\middle", "\\left( x \\middle.\\right)"),
    ]);
}

#[test]
fn environments_are_ended() {
    check(&[
        (
            false,
            "\\begin{matrix} a & b",
            "\\begin{matrix} a & b\\end{matrix}",
        ),
        (
            false,
            "\\begin{aligned} x &",
            "\\begin{aligned} x &\\end{aligned}",
        ),
        (false, "\\begin{cases} x", "\\begin{cases} x\\end{cases}"),
        (
            false,
            "\\begin{array}{cc} a \\\\ \\hline",
            "\\begin{array}{cc} a \\\\ \\hline\\end{array}",
        ),
        (
            false,
            "\\begin{matrix} a \\\\",
            "\\begin{matrix} a \\\\\\end{matrix}",
        ),
        (false, "\\begin{matrix*}", "\\begin{matrix*}\\end{matrix*}"),
        (
            false,
            "\\begin{smallmatrix}\\begin{matrix}",
            "\\begin{smallmatrix}\\begin{matrix}\\end{matrix}\\end{smallmatrix}",
        ),
        (
            true,
            "\\begin{equation} x",
            "\\begin{equation} x\\end{equation}",
        ),
        (
            true,
            "\\begin{align} x &= 1 \\tag{a",
            "\\begin{align} x &= 1 \\tag{a}\\end{align}",
        ),
        (
            true,
            "\\begin{gather} x \\\\[1e",
            "\\begin{gather} x \\\\[1em]\\end{gather}",
        ),
    ]);
}

#[test]
fn cd_cells_and_arrows() {
    check(&[
        (true, "\\begin{CD}", "\\begin{CD}\\end{CD}"),
        (true, "\\begin{CD} A @>a", "\\begin{CD} A @>a>>\\end{CD}"),
        (true, "\\begin{CD} A @>a>", "\\begin{CD} A @>a>>\\end{CD}"),
        (true, "\\begin{CD} A @<<", "\\begin{CD} A @<<<\\end{CD}"),
        (true, "\\begin{CD} A @V", "\\begin{CD} A @VVV\\end{CD}"),
        (true, "\\begin{CD} A @", "\\begin{CD} A @.\\end{CD}"),
        (true, "\\begin{CD} A @AAx", "\\begin{CD} A @AAxA\\end{CD}"),
        (
            true,
            "\\begin{CD} A @= B \\\\ @|",
            "\\begin{CD} A @= B \\\\ @|\\end{CD}",
        ),
    ]);
}

#[test]
fn tags() {
    check(&[
        (true, "x \\tag", "x \\tag{}"),
        (true, "x \\tag{1", "x \\tag{1}"),
        (true, "x \\tag*{a", "x \\tag*{a}"),
    ]);
}

#[test]
fn arguments_get_their_fillers() {
    check(&[
        (false, "x^", "x^{}"),
        (false, "x_", "x_{}"),
        (false, "\\frac", "\\frac{}{}"),
        (false, "\\frac{a}", "\\frac{a}{}"),
        (false, "\\sqrt", "\\sqrt{}"),
        (false, "\\sqrt[]", "\\sqrt[]{}"),
        (false, "\\big", "\\big."),
        (false, "\\left", "\\left.\\right."),
        (false, "\\genfrac", "\\genfrac{}{}{}{}{}{}"),
        (false, "\\text", "\\text{}"),
        (false, "\\mathbf", "\\mathbf{}"),
        (false, "\\hat", "\\hat{}"),
        (false, "\\mathchoice{}", "\\mathchoice{}{}{}{}"),
        (false, "x^\\mathrm", "x^\\mathrm{}"),
        (false, "\\text{a\\dots", "\\text{a\\dots}"),
        (false, "\\mathrm", "\\mathrm{}"),
        (false, "\\operatorname*", "\\operatorname*{}"),
        (false, "\\htmlClass{a}", "\\htmlClass{a}{}"),
        (false, "\\overset", "\\overset{}{}"),
    ]);
}

#[test]
fn arguments_that_are_walked() {
    check(&[
        (false, "\\set{x", "\\set{x}"),
        (false, "\\Set{x|", "\\Set{x|}"),
        (false, "\\Braket{a|", "\\Braket{a|}"),
        (false, "\\Bra{", "\\Bra{}"),
        (false, "\\Set", "\\Set{}"),
    ]);
}

#[test]
fn sizes() {
    check(&[
        (false, "\\kern", "\\kern{}"),
        (false, "\\mkern", "\\mkern{}"),
        (false, "\\hspace", "\\hspace{0em}"),
        (false, "\\hspace*", "\\hspace*{0em}"),
        (false, "\\kern1", "\\kern1em"),
        (false, "\\kern1e", "\\kern1em"),
        (false, "\\kern{1", "\\kern{1em}"),
        (false, "\\rule", "\\rule{}{}"),
        (false, "\\rule{1em}{", "\\rule{1em}{}"),
        (false, "a\\\\[", "a\\\\[0em]"),
        (false, "a\\\\[1p", "a\\\\[1pt]"),
        (false, "\\raisebox", "\\raisebox{}{}"),
        (false, "\\above", "\\above{}"),
    ]);
}

#[test]
fn colors() {
    check(&[
        (false, "\\color", "\\color{red}"),
        (false, "\\textcolor{", "\\textcolor{red}{}"),
        (false, "\\color{#a", "\\color{#a00}"),
        (false, "\\color{#abcd", "\\color{#abcd}"),
        (false, "\\color{re", "\\color{re}"),
        (false, "\\fcolorbox", "\\fcolorbox{red}{red}{}"),
        (false, "\\colorbox{red}", "\\colorbox{red}{}"),
    ]);
}

#[test]
fn char_numbers() {
    check(&[
        (false, "\\char", "\\char65"),
        (false, "\\char\"", "\\char\"41"),
        (false, "\\char`", "\\char`a"),
        (false, "\\char'", "\\char'101"),
        (false, "\\char12", "\\char12"),
    ]);
}

#[test]
fn environment_names_and_preambles() {
    check(&[
        (false, "\\begin{", "\\begin{array}{}\\end{array}"),
        (false, "\\begin{pm", "\\begin{pmatrix}\\end{pmatrix}"),
        (
            false,
            "\\begin{matrix}\\end{",
            "\\begin{matrix}\\end{matrix}",
        ),
        (
            false,
            "\\begin{matrix}\\end{mat",
            "\\begin{matrix}\\end{matrix}",
        ),
        (false, "\\begin", "\\begin{array}{}\\end{array}"),
        (false, "\\begin{array}", "\\begin{array}{}\\end{array}"),
        (false, "\\begin{array}{c|", "\\begin{array}{c|}\\end{array}"),
        (
            false,
            "\\begin{subarray}",
            "\\begin{subarray}{}\\end{subarray}",
        ),
        (
            false,
            "\\begin{alignedat}{1",
            "\\begin{alignedat}{1}\\end{alignedat}",
        ),
    ]);
}

#[test]
fn raw_and_url_arguments() {
    check(&[
        (false, "\\url", "\\url{}"),
        (false, "\\url{a", "\\url{a}"),
        (false, "\\href", "\\href{}{}"),
        (false, "\\href{a}", "\\href{a}{}"),
        (false, "\\includegraphics", "\\includegraphics{}"),
        (
            false,
            "\\includegraphics[width=1",
            "\\includegraphics[width=1]{}",
        ),
        (false, "\\htmlData{a=", "\\htmlData{a=}{}"),
    ]);
}

#[test]
fn unterminated_verb() {
    check(&[
        (false, "\\verb|x", "\\verb|x|"),
        (false, "\\verb*|x", "\\verb*|x|"),
        (false, "\\verb", "\\verb||"),
        (false, "\\verb*", "\\verb*||"),
        (false, "\\text{\\verb+ab", "\\text{\\verb+ab+}"),
    ]);
}

#[test]
fn open_comments() {
    check(&[(false, "{x % note", "{x % note\n}"), (false, "x %", "x %")]);
}

#[test]
fn every_stage_of_a_definition() {
    check(&[
        (false, "\\def", "\\def\\x{}"),
        (false, "\\def\\x", "\\def\\x{}"),
        (false, "\\def\\x#1", "\\def\\x#1{}"),
        (false, "\\def\\x#", "\\def\\x#1{}"),
        (false, "\\def\\x#1{a", "\\def\\x#1{a}"),
        (false, "\\gdef\\x{\\frac", "\\gdef\\x{\\frac}"),
        (false, "\\newcommand", "\\newcommand\\x{}"),
        (false, "\\newcommand{", "\\newcommand{\\x}{}"),
        (false, "\\newcommand\\x", "\\newcommand\\x{}"),
        (false, "\\newcommand\\x[", "\\newcommand\\x[0]{}"),
        (false, "\\newcommand\\x[1]", "\\newcommand\\x[1]{}"),
        (false, "\\renewcommand\\alpha", "\\renewcommand\\alpha{}"),
        (false, "\\let", "\\let\\x"),
        (false, "\\let\\x", "\\let\\x"),
        (false, "\\let\\x=", "\\let\\x="),
        (false, "\\futurelet", "\\futurelet\\x"),
        (false, "\\futurelet\\x", "\\futurelet\\x"),
        (false, "\\futurelet\\x\\y", "\\futurelet\\x\\yen"),
        (false, "\\global", "\\global\\def\\x{}"),
        (false, "\\long", "\\long\\def\\x{}"),
        (false, "\\def\\arraystretch", "\\def\\arraystretch{1}"),
        (false, "\\def\\arraystretch{", "\\def\\arraystretch{1}"),
    ]);
}

#[test]
fn macros_waiting_for_arguments() {
    check(&[
        (false, "\\def\\a#1{#1}\\a", "\\def\\a#1{#1}\\a{}"),
        (false, "\\def\\a#1{#1}\\a{x", "\\def\\a#1{#1}\\a{x}"),
        (false, "\\def\\a#1x{#1}\\a", "\\def\\a#1x{#1}\\a x"),
        (
            false,
            "\\def\\a#1.{#1}\\a2{\\egroup",
            "\\def\\a#1.{#1}\\a2{\\egroup\\bgroup}.",
        ),
        (false, "\\def\\a x#1{#1}\\a", "\\def\\a x#1{#1}\\a x{}"),
        (false, "\\def\\a#1#2{#1#2}\\a{", "\\def\\a#1#2{#1#2}\\a{}{}"),
        (
            false,
            "\\def\\a#1{\\frac{#1}}\\a",
            "\\def\\a#1{\\frac{#1}}\\a{}{}",
        ),
    ]);
}

#[test]
fn partial_words() {
    check(&[
        (false, "\\fra", "\\frak{}"),
        (false, "\\left( \\fra", "\\left( \\frak{}\\right)"),
        (false, "\\in", "\\in"),
        (false, "x \\in", "x \\in"),
        (false, "\\", "\\ "),
        (false, "x^\\", "x^\\ "),
        (false, "\\left\\", "\\left\\{\\right\\}"),
        (false, "\\big\\", "\\big\\{"),
        (false, "\\text{\\", "\\text{\\ }"),
        (false, "\\begin{al", "\\begin{aligned}\\end{aligned}"),
        (false, "\\al", "\\alef"),
        (false, "x \\le", "x \\le"),
        (false, "\\sqr", "\\sqrt{}"),
        (false, "\\int\\lim", "\\int\\lim"),
        (false, "\\def\\abc{}\\ab", "\\def\\abc{}\\abc"),
        (false, "\\newcommand\\ab", "\\newcommand\\ab{}"),
        (false, "x^\\fr", "x^\\frown"),
        (false, "\\mathrm{\\alp", "\\mathrm{\\alpha}"),
        (false, "\\left( x \\rig", "\\left( x \\right."),
        (false, "é\\fra", "é\\frak{}"),
    ]);
}

#[test]
fn the_fillers_of_the_design_are_complete() {
    let fillers = [
        (false, "\\frac{}{}"),
        (false, "\\sqrt[]{}"),
        (false, "x^\\relax{}"),
        (false, "\\left.\\middle.\\right."),
        (false, "\\mkern{0mu}"),
        (false, "\\genfrac{}{}{}{}{}{}"),
        (false, "\\char\"0"),
        (false, "\\def\\x#1{}"),
        (false, "\\let\\a\\relax"),
        (false, "a\\\\[0em]"),
        (true, "\\begin{CD}@.\\end{CD}"),
    ];
    for (display, source) in fillers {
        let analysis = at_end(source, display);
        assert_eq!(analysis.diagnostics, [], "{source:?}");
        assert_eq!(completed(source, &analysis), source);
    }
}

#[test]
fn steps_name_each_closer() {
    let source = "\\left( \\begin{aligned} {x";
    let steps: Vec<_> = at_end(source, false).closers().steps;
    let texts: Vec<_> = steps.iter().map(|s| s.text.as_str()).collect();
    assert_eq!(texts, ["}", "\\end{aligned}", "\\right)"]);
}

#[test]
fn a_state_closes_like_its_analysis() {
    let mut state = grammar(false).start();
    feed_source(&mut state, "\\sqrt[\\left[").unwrap();
    let closers = state.closers();
    assert!(closers.complete);
    assert_eq!(closers.suffix, "\\right.]{}");
    assert_eq!(closers.replace_partial, None);
}

#[test]
fn a_partial_word_is_named_in_the_encoding_of_the_caller() {
    // `é` is two bytes and one unit, the face four bytes and two units.
    let source = "\\text{é😀} \\fra";
    let cursor = source.encode_utf16().count();
    let grammar = grammar(false);
    let analysis = analyze(source, cursor, PositionEncoding::Utf16, &grammar);
    let span = Span {
        start: u32::try_from(cursor - 4).unwrap(),
        end: u32::try_from(cursor).unwrap(),
    };
    assert_eq!(analysis.partial, Some(span));
    assert_eq!(analysis.closers().replace_partial, Some(span));
    assert_eq!(analysis.closers().suffix, "\\frak{}");

    let source = "é😀 }";
    let analysis = analyze(source, 5, PositionEncoding::Utf16, &grammar);
    let found: Vec<_> = analysis
        .diagnostics
        .iter()
        .map(|d| (d.span.start, d.span.end, d.kind))
        .collect();
    assert_eq!(found, [(4, 5, ErrorKind::UnmatchedCloser)]);
}

#[test]
fn only_the_input_before_the_cursor_is_read() {
    let analysis = analyze(
        "\\frac{a}} junk",
        7,
        PositionEncoding::Utf8,
        &grammar(false),
    );
    assert_eq!(analysis.diagnostics, []);
    assert_eq!(analysis.closers().suffix, "}{}");
}

fn kinds(source: &str) -> (Vec<ErrorKind>, String) {
    let analysis = at_end(source, false);
    let kinds = analysis.diagnostics.iter().map(|d| d.kind).collect();
    (kinds, analysis.closers().suffix)
}

#[test]
fn a_closer_ends_a_frame_further_down() {
    // One diagnostic for each frame given up.
    let (kinds_, suffix) = kinds("{\\left( x}");
    assert_eq!(kinds_, [ErrorKind::UnmatchedCloser]);
    assert_eq!(suffix, "");
    let (kinds_, _) = kinds("\\begin{matrix} { \\left( a \\end{matrix}");
    assert_eq!(kinds_.len(), 2);
    let (kinds_, suffix) = kinds("\\left( {x \\right)");
    assert_eq!(kinds_, [ErrorKind::UnmatchedCloser]);
    assert_eq!(suffix, "");
}

#[test]
fn a_closer_without_a_match_is_passed_over() {
    for source in ["x}", "x\\right)", "x\\end{matrix}", "x\\)"] {
        let (kinds_, suffix) = kinds(source);
        assert!(!kinds_.is_empty(), "{source:?}");
        assert_eq!(suffix, "", "{source:?} {kinds_:?}");
    }
}

#[test]
fn an_argument_that_cannot_be_read_is_given_up() {
    // The kind says what was wrong with the terminal that was refused.
    for (source, kind) in [
        ("\\frac&", ErrorKind::AmpersandOutsideAlignment),
        ("\\color{red^}", ErrorKind::InvalidColor),
        ("\\def {", ErrorKind::MissingArgument),
    ] {
        let (kinds_, _) = kinds(source);
        assert_eq!(kinds_, [kind], "{source:?}");
    }
    let (kinds_, suffix) = kinds("{x^}y");
    assert_eq!(kinds_, [ErrorKind::MissingArgument]);
    assert_eq!(suffix, "");
}

#[test]
fn anything_else_is_recorded_and_skipped() {
    let (kinds_, suffix) = kinds("\\nonsense x {");
    assert_eq!(kinds_, [ErrorKind::UnknownCommand]);
    assert_eq!(suffix, "}");
}

#[test]
fn environment_names_that_are_wrong_are_skipped_whole() {
    let (kinds_, suffix) = kinds("\\begin{nothing} x {");
    assert_eq!(kinds_.len(), 1, "{kinds_:?}");
    assert_eq!(suffix, "}");
    let (kinds_, suffix) = kinds("\\begin{matrix} a \\end{cases} {");
    assert_eq!(kinds_, [ErrorKind::EnvironmentMismatch]);
    assert_eq!(suffix, "}");
}

#[test]
fn no_cursor_in_broken_input_is_a_problem() {
    let sources = [
        "\\def\\a#1{\\left(#1}\\a{\\a}} \\end{ {\\verb|é",
        "\\begin{CD}@>>>\\end{align}\\right\\middle^^__''\\\\[é",
        "\\newcommand{\\x}[9]{#9}\\x$\\)\\(\\endgroup\\egroup%\n\\",
        "\\Braket{\\Set{\\set{|\\|\\begin{array}{é}\\char`😀\\tag\\tag",
    ];
    for source in sources {
        for display in [false, true] {
            let grammar = grammar(display);
            for cursor in 0..=source.len() {
                let analysis = analyze(source, cursor, PositionEncoding::Utf8, &grammar);
                let closers = analysis.closers();
                assert!(
                    closers.complete || !analysis.diagnostics.is_empty(),
                    "{source:?} {cursor}"
                );
            }
        }
    }
}

// Regressions found in review.

#[test]
fn a_delimiter_command_in_a_delimited_macro_argument() {
    check(&[
        (
            false,
            "\\def\\a#1.{#1x}\\a\\Big",
            "\\def\\a#1.{#1x}\\a\\Big(.",
        ),
        (
            false,
            "\\def\\a#1.{#1x}\\a\\bigl",
            "\\def\\a#1.{#1x}\\a\\bigl(.",
        ),
        (
            false,
            "\\def\\a#1.{#1x}\\a\\left",
            "\\def\\a#1.{#1x}\\a\\left(\\right).",
        ),
        (
            false,
            "\\gdef\\b#1.#2{#12}\\b\\Big ",
            "\\gdef\\b#1.#2{#12}\\b\\Big (.{}",
        ),
        (
            false,
            "\\def\\a#10{#1x}\\a\\char",
            "\\def\\a#10{#1x}\\a\\char650",
        ),
        (
            false,
            "\\def\\a#11{#1x}\\a\\char\"",
            "\\def\\a#11{#1x}\\a\\char\"41",
        ),
    ]);
}

#[test]
fn what_needs_the_delimiter_again_is_not_opened_outside_braces() {
    refused(&[
        "\\def\\a#1\\end{\\begin{matrix}#1\\end{matrix}}\\a\\begin{",
        "\\def\\a#1\\end{#1}\\a\\begin{matrix}",
        "\\def\\b{\\begin}\\def\\a#1\\end{#1}\\a\\b{",
        "\\def\\a#1\\right{\\left(#1\\right)}\\a\\left(",
        "\\def\\a#1]{#1}\\a\\sqrt[",
        "\\def\\a#1\\egroup{#1}\\a\\bgroup",
        "\\def\\a#1\\endgroup{#1}\\a\\begingroup",
        "\\def\\a#1m{#1x}\\a\\kern1",
    ]);
    // Braces hide it.
    check(&[(
        false,
        "\\def\\a#1\\end{#1}\\a x{\\begin{matrix}",
        "\\def\\a#1\\end{#1}\\a x{\\begin{matrix}\\end{matrix}}\\end",
    )]);
}

#[test]
fn a_declaration_that_set_hands_to_an_arrow_label_is_refused() {
    for source in [
        "\\begin{CD}@>\\set\\sf>>\\end{CD}",
        "\\begin{CD}@>\\set{\\sf}>>\\end{CD}",
        "\\begin{CD}@V\\set{\\displaystyle}VV\\end{CD}",
        "\\begin{CD}@>\\set{\\mod{\\bf}}>>\\end{CD}",
    ] {
        assert_ne!(at_end(source, true).diagnostics, [], "{source:?}");
        assert!(is_invalid_fixture(source), "{source:?}");
    }
    check(&[(
        true,
        "\\begin{CD}@>\\set{x",
        "\\begin{CD}@>\\set{x}>>\\end{CD}",
    )]);
}

#[test]
fn an_infix_command_that_set_reads_counts_for_the_list_around_it() {
    refused(&[
        "\\set\\over\\over ",
        "\\set\\over\\choose ",
        "\\set\\over\\set\\over ",
        "\\set\\over\\above{}",
        "\\set{\\over}\\over ",
        "\\set\\choose\\over ",
        "\\set{\\set\\over}\\over ",
    ]);
}

#[test]
fn set_in_a_macro_argument_takes_no_infix_command() {
    // Closing the argument of `\\set` would give the list around it one, which
    // no macro argument may.
    check(&[(
        false,
        "\\def\\a#1.{#1}\\a\\set{x\\o",
        "\\def\\a#1.{#1}\\a\\set{x\\odot}.",
    )]);
}

#[test]
fn operator_names_in_bold_and_italic_text() {
    check(&[
        (
            false,
            "\\textbf{$\\operatorname{a",
            "\\textbf{$\\operatorname{a}$}",
        ),
        (
            false,
            "\\textit{$\\operatorname*{arg\\,max",
            "\\textit{$\\operatorname*{arg\\,max}$}",
        ),
    ]);
    refused(&[
        "\\textbf{$\\operatorname{\\square}$}",
        "\\textit{$\\operatorname{\\between}$}",
        "\\textbf{$\\operatorname{\\checkmark}$}",
    ]);
}

#[test]
fn a_parameter_count_has_no_space_inside() {
    refused(&[
        "\\renewcommand\\frac[0 2]{}",
        "\\newcommand\\x[0 2]{}",
        "\\newcommand\\x[0 0]{}",
    ]);
    check(&[(false, "\\newcommand\\x[0 ", "\\newcommand\\x[0 ]{}")]);
}

fn is_invalid_fixture(source: &str) -> bool {
    FIXTURES
        .lines()
        .any(|line| line.starts_with(&json(source)) && line.ends_with("\"valid\":false}"))
}

/// Sources that `KaTeX` rejects, which the fixtures check.
fn refused(sources: &[&str]) {
    for &source in sources {
        assert_ne!(at_end(source, false).diagnostics, [], "{source:?}");
        assert!(is_invalid_fixture(source), "{source:?}");
    }
}

#[test]
fn a_char_number_closes_around_a_macro_delimiter_under_error() {
    let grammar = Grammar::new(MathMode::Inline, Strictness::Error, &[]).unwrap();
    for (source, expected) in [
        ("\\def\\a#1 {#1}\\a\\char", "\\def\\a#1 {#1}\\a\\char65 "),
        (
            "\\def\\a#1 {#1}\\textit{\\a\\char6",
            "\\def\\a#1 {#1}\\textit{\\a\\char61 }",
        ),
        (
            "\\def\\a#10{#1x}\\a\\char\"D",
            "\\def\\a#10{#1x}\\a\\char\"D70",
        ),
        (
            "\\def\\a#12{#1x}\\a\\char17",
            "\\def\\a#12{#1x}\\a\\char1762",
        ),
        (
            "\\def\\a#1 {#10}\\a\\char",
            "\\def\\a#1 {#10}\\a\\char65{} ",
        ),
        (
            "\\def\\a#1 {#10}\\textit{\\a\\char",
            "\\def\\a#1 {#10}\\textit{\\a\\char65{} }",
        ),
        (
            "\\def\\a#10{#10x}\\a\\char23",
            "\\def\\a#10{#10x}\\a\\char230",
        ),
    ] {
        let analysis = analyze(source, source.len(), PositionEncoding::Utf8, &grammar);
        assert_eq!(completed(source, &analysis), expected, "{source:?}");
        assert!(
            FIXTURES
                .lines()
                .any(|line| line.starts_with(&json(expected))),
            "{expected:?} is not in the fixtures"
        );
    }
}

#[test]
fn a_char_number_that_only_a_macro_delimiter_could_finish_is_refused() {
    let grammar = Grammar::new(MathMode::Inline, Strictness::Error, &[]).unwrap();
    // 230 is the one drawable code here, and `0` would end the argument.
    let source = "\\def\\a#10{#1x}\\a\\char23";
    let analysis = analyze(source, source.len(), PositionEncoding::Utf8, &grammar);
    let found: Vec<_> = analysis.diagnostics.iter().map(|d| d.kind).collect();
    assert_eq!(found, [ErrorKind::InvalidNumber]);
    assert!(analysis.closers().complete, "{:?}", analysis.closers());
    // The body goes on with the digit that the delimiter took.
    for source in ["\\def\\a#10{#10x}\\a\\char23", "\\def\\a#10{#1}\\a\\char23"] {
        let analysis = analyze(source, source.len(), PositionEncoding::Utf8, &grammar);
        assert_eq!(analysis.diagnostics, [], "{source}");
        assert!(analysis.closers().complete, "{source}");
    }
}
