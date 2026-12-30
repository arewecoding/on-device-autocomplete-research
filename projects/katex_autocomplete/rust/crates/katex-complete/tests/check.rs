//! `check`: validity, the diagnostics at the end of the input and their openers
//! (`docs/rust-checker-design.md`, section 2).

use std::collections::HashSet;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use katex_complete::grammar::{
    Diagnostic, ErrorKind, Grammar, Macro, MacroError, Strictness, feed_source,
};
use katex_complete::{CheckOptions, MathMode, PositionEncoding, check};

#[path = "support/json.rs"]
mod json;
use json::{field, json_string};

/// `Kind span` and, if there is one, `<opener`, with each span cut out of the
/// source. The empty span at the end of the input is `$`.
fn show(source: &str, diagnostics: &[Diagnostic]) -> Vec<String> {
    diagnostics
        .iter()
        .map(|d| {
            let (start, end) = (d.span.start as usize, d.span.end as usize);
            let mut out = format!("{:?} ", d.kind);
            if start == end {
                assert_eq!(start, source.len(), "{source:?}: {d:?}");
                out.push('$');
            } else {
                let _ = write!(out, "{start}:{}", &source[start..end]);
            }
            if let Some(o) = d.opener {
                let (start, end) = (o.start as usize, o.end as usize);
                let _ = write!(out, " <{start}:{}", &source[start..end]);
            }
            out
        })
        .collect()
}

fn run(source: &str, options: &CheckOptions<'_>) -> Vec<Diagnostic> {
    let result = check(source, options).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(result.is_valid(), result.diagnostics.is_empty());
    result.diagnostics
}

#[track_caller]
fn expect_with(options: &CheckOptions<'_>, cases: &[(&str, &[&str])]) {
    let mut failures = String::new();
    for &(source, expected) in cases {
        let got = show(source, &run(source, options));
        if got != expected {
            let _ = writeln!(failures, "{source:?}: {got:?}, expected {expected:?}");
        }
    }
    assert!(failures.is_empty(), "\n{failures}");
}

#[track_caller]
fn expect(cases: &[(&str, &[&str])]) {
    expect_with(&CheckOptions::default(), cases);
}

#[test]
fn valid_formulas_have_no_diagnostics() {
    expect(&[
        ("", &[]),
        ("x^2", &[]),
        ("\\frac{a}{b}", &[]),
        ("\\sqrt x", &[]),
        ("\\left(x\\right)", &[]),
        ("\\begin{matrix}a&b\\\\c\\end{matrix}", &[]),
        ("\\kern1em", &[]),
        ("{\\kern1em}", &[]),
        ("\\char65", &[]),
        ("x % comment", &[]),
        ("\\def\\a{x}\\a", &[]),
        ("\\alpha", &[]),
    ]);
}

#[test]
fn a_wrong_argument_of_tmspace_is_reported_once() {
    expect(&[
        ("\\tmspace+{1mu}{1em} x", &[]),
        ("{\\tmspace{+}{1m}}", &["InvalidSize 12:{1m}"]),
        ("\\tmspace{+}{1em}{\\alpha}", &["InvalidSize 16:{\\alpha}"]),
        ("{+}\\tmspace{+}{1mu x}{}", &["InvalidSize 14:{1mu x}"]),
        // A first argument without braces is delimited on its own.
        ("\\tmspace+{1zz}{}", &["InvalidSize 9:{1zz}"]),
        ("{\\tmspace+{1zz}{}} x", &["InvalidSize 10:{1zz}"]),
        ("\\tmspace+{\\alpha}{} x", &["InvalidSize 9:{\\alpha}"]),
        // The arguments after a refused one are taken, whatever they are.
        (
            "\\big(\\tmspace{-1mu}{3mu}\\big)",
            &["InvalidSize 19:{3mu}"],
        ),
        ("\\tmspace{+}{1mu x}\\left( y", &["InvalidSize 11:{1mu x}"]),
        ("{\\tmspace{+}{1mu x}} y", &["InvalidSize 12:{1mu x}"]),
    ]);
}

#[test]
fn open_groups_and_their_openers() {
    expect(&[
        ("{x", &["Unclosed $ <0:{"]),
        ("{{x", &["Unclosed $ <1:{", "Unclosed $ <0:{"]),
        ("\\bgroup x", &["Unclosed $ <0:\\bgroup "]),
        ("\\begingroup x", &["Unclosed $ <0:\\begingroup "]),
        ("x$", &["WrongMode 1:$"]),
        ("\\text{$x", &["Unclosed $ <6:$", "Unclosed $ <5:{"]),
        ("\\text{\\(x", &["Unclosed $ <6:\\(", "Unclosed $ <5:{"]),
        ("{a}{b", &["Unclosed $ <3:{"]),
        ("a_{b}^{c", &["Unclosed $ <6:{"]),
    ]);
}

#[test]
fn left_and_middle() {
    expect(&[
        ("\\left(x", &["Unclosed $ <0:\\left"]),
        ("\\left", &["MissingArgument $ <0:\\left"]),
        (
            "\\left(\\left[x",
            &["Unclosed $ <6:\\left", "Unclosed $ <0:\\left"],
        ),
        ("\\left(x\\right", &["MissingArgument $ <7:\\right"]),
        (
            "\\left(\\middle",
            &["MissingArgument $ <6:\\middle", "Unclosed $ <0:\\left"],
        ),
        ("{\\left(a\\right)", &["Unclosed $ <0:{"]),
    ]);
}

#[test]
fn environments() {
    expect(&[
        ("\\begin", &["MissingArgument $ <0:\\begin"]),
        ("\\begin{mat", &["Unclosed $ <6:{"]),
        ("\\begin{matrix}a", &["Unclosed $ <0:\\begin"]),
        ("\\begin{matrix}a&b\\\\c", &["Unclosed $ <0:\\begin"]),
        ("\\begin{array}", &["MissingArgument $ <0:\\begin"]),
        ("\\begin{array}{c", &["Unclosed $ <13:{"]),
        ("\\begin{array}{c}a", &["Unclosed $ <0:\\begin"]),
        ("\\begin{matrix*}", &["Unclosed $ <0:\\begin"]),
        (
            "\\begin{matrix*}[r]{a",
            &["Unclosed $ <18:{", "Unclosed $ <0:\\begin"],
        ),
        (
            "\\begin{matrix*}{a",
            &["Unclosed $ <15:{", "Unclosed $ <0:\\begin"],
        ),
        (
            "\\begin{matrix}a\\end",
            &["MissingArgument $ <15:\\end", "Unclosed $ <0:\\begin"],
        ),
        (
            "\\begin{matrix}a\\end{mat",
            &["Unclosed $ <19:{", "Unclosed $ <0:\\begin"],
        ),
    ]);
    let display = CheckOptions {
        mode: MathMode::Display,
        ..CheckOptions::default()
    };
    expect_with(
        &display,
        &[(
            "\\begin{CD}A@>a",
            &["Unclosed $ <11:@", "Unclosed $ <0:\\begin"],
        )],
    );
}

#[test]
fn pending_scripts() {
    expect(&[
        ("x^", &["MissingArgument 1:^"]),
        ("x_ ", &["MissingArgument 1:_"]),
        ("x^\\relax", &["MissingArgument 1:^"]),
        ("{x^", &["MissingArgument 2:^", "Unclosed $ <0:{"]),
        ("x^{", &["Unclosed $ <2:{"]),
        ("x^{y_", &["MissingArgument 4:_", "Unclosed $ <2:{"]),
        ("x^\\frac", &["MissingArgument $ <2:\\frac"]),
        ("x^\\frac{", &["Unclosed $ <7:{"]),
    ]);
}

#[test]
fn short_commands_and_definitions() {
    expect(&[
        ("\\frac", &["MissingArgument $ <0:\\frac"]),
        ("\\frac ", &["MissingArgument $ <0:\\frac "]),
        ("\\frac{a}", &["MissingArgument $ <0:\\frac"]),
        ("\\frac{a", &["Unclosed $ <5:{"]),
        ("\\frac{a}{", &["Unclosed $ <8:{"]),
        ("\\sqrt", &["MissingArgument $ <0:\\sqrt"]),
        ("\\sqrt[3", &["Unclosed $ <5:["]),
        ("\\sqrt[3]", &["MissingArgument $ <0:\\sqrt"]),
        (
            "\\frac{\\sqrt",
            &["MissingArgument $ <6:\\sqrt", "Unclosed $ <5:{"],
        ),
        ("\\big", &["MissingArgument $ <0:\\big"]),
        ("\\genfrac(){0pt}{}", &["MissingArgument $ <0:\\genfrac"]),
        ("\\def", &["MissingArgument $ <0:\\def"]),
        ("\\def\\a", &["MissingArgument $ <0:\\def"]),
        ("\\def\\a{x", &["MissingArgument $ <0:\\def"]),
        ("\\global", &["MissingArgument $ <0:\\global"]),
        ("\\newcommand{\\a}", &["MissingArgument $ <0:\\newcommand"]),
        ("{\\def\\a{}", &["Unclosed $ <0:{"]),
    ]);
}

#[test]
fn literals() {
    expect(&[
        ("\\kern", &["MissingArgument $ <0:\\kern"]),
        ("\\kern ", &["MissingArgument $ <0:\\kern "]),
        ("\\kern1", &["InvalidSize 5:1"]),
        ("\\hskip 2", &["InvalidSize 7:2"]),
        ("\\rule{1em}1", &["InvalidSize 10:1"]),
        ("\\rule{1em}", &["MissingArgument $ <0:\\rule"]),
        ("\\kern1e", &["InvalidSize 5:1e"]),
        ("{\\kern1", &["InvalidSize 6:1", "Unclosed $ <0:{"]),
        ("\\kern{1em", &["Unclosed $ <5:{"]),
        ("\\kern {", &["Unclosed $ <6:{"]),
        ("\\rule[1em", &["Unclosed $ <5:["]),
        ("a\\\\[1", &["Unclosed $ <3:["]),
        ("\\char", &["MissingArgument $ <0:\\char"]),
        ("\\char\"", &["InvalidNumber 5:\""]),
        ("\\color{re", &["Unclosed $ <6:{"]),
        ("\\color", &["MissingArgument $ <0:\\color"]),
        ("\\url{a", &["Unclosed $ <4:{"]),
        ("\\url", &["MissingArgument $ <0:\\url"]),
        // A literal that ends before the next token leaves it its own opener.
        ("\\char1{", &["Unclosed $ <6:{"]),
        ("\\char1\\char", &["MissingArgument $ <6:\\char"]),
        ("\\sqrt{\\kern1em", &["Unclosed $ <5:{"]),
    ]);
}

#[test]
fn verbs_and_comments() {
    expect(&[
        ("\\verb|a", &["UnterminatedVerb 0:\\verb|a"]),
        ("{\\verb", &["UnterminatedVerb 1:\\verb", "Unclosed $ <0:{"]),
        ("\\verb|a\nb", &["UnterminatedVerb 0:\\verb|a"]),
        ("x%", &[]),
        ("{x%", &["Unclosed $ <0:{"]),
    ]);
    let error = CheckOptions {
        strictness: Strictness::Error,
        ..CheckOptions::default()
    };
    expect_with(
        &error,
        &[
            ("x%", &["UnterminatedComment 1:%"]),
            ("x^%a", &["UnterminatedComment 2:%a", "MissingArgument 1:^"]),
            ("{%", &["UnterminatedComment 1:%", "Unclosed $ <0:{"]),
        ],
    );
}

#[test]
fn macro_calls() {
    let macros = [
        Macro {
            name: "\\pair".to_owned(),
            expansion: "\\left(#1,#2\\right)".to_owned(),
            parameters: 2,
        },
        Macro {
            name: "\\open".to_owned(),
            expansion: "\\left(x".to_owned(),
            parameters: 0,
        },
    ];
    let error = check(
        "",
        &CheckOptions {
            macros: &[Macro {
                name: "x".to_owned(),
                expansion: String::new(),
                parameters: 0,
            }],
            ..CheckOptions::default()
        },
    );
    assert!(matches!(error, Err(MacroError::Name(_))));
    let options = CheckOptions {
        macros: &macros[..1],
        ..CheckOptions::default()
    };
    expect_with(
        &options,
        &[
            (
                "\\pair",
                &["MissingArgument $ <0:\\pair", "Unclosed $ <0:\\pair"],
            ),
            ("\\pair{a", &["Unclosed $ <5:{", "Unclosed $ <0:\\pair"]),
            (
                "\\pair{a}",
                &["MissingArgument $ <0:\\pair", "Unclosed $ <0:\\pair"],
            ),
            (
                "\\pair{\\sqrt{a",
                &[
                    "Unclosed $ <11:{",
                    "Unclosed $ <5:{",
                    "Unclosed $ <0:\\pair",
                ],
            ),
        ],
    );
    // An error inside an expansion is reported at the use.
    let options = CheckOptions {
        macros: &macros[1..],
        ..CheckOptions::default()
    };
    expect_with(&options, &[("a\\open", &["Unclosed $ <1:\\open"])]);
}

/// A call reads its definition while it reads its arguments, so a body that
/// ends the group of the definition is refused.
#[test]
fn a_body_that_ends_the_group_of_its_definition_is_refused() {
    for source in [
        "\\begingroup\\def\\a#1{\\endgroup}\\a}",
        "\\begin{matrix}\\renewcommand=[2]\\\\={",
        "\\begin{matrix}\\def\\a#1#2{#1&#2}\\a{x}{y}\\end{matrix}",
        "\\begingroup\\def\\a#1{\\endgroup#1}\\a x",
        "{\\def\\b{}\\gdef\\a#1{\\egroup #1}\\a x",
    ] {
        for strictness in [Strictness::Default, Strictness::Error] {
            let options = CheckOptions {
                strictness,
                ..CheckOptions::default()
            };
            let diagnostics = run(source, &options);
            assert_eq!(
                diagnostics.first().map(|d| d.kind),
                Some(ErrorKind::NotAllowedAsArgument),
                "{source:?}"
            );
        }
    }
}

#[test]
fn openers_of_what_a_body_opens_after_an_argument() {
    expect(&[
        ("\\def\\a#1{#1\\left(}\\a{x}", &["Unclosed $ <18:\\a"]),
        ("\\def\\a#1{#1\\left(}\\a x", &["Unclosed $ <18:\\a "]),
        ("\\def\\a#1.{#1\\left(}\\a x.", &["Unclosed $ <19:\\a "]),
        // The body has no text in the source for its literal to begin at.
        ("\\def\\a#1{#1\\kern}\\a{x}", &["MissingArgument $ <17:\\a"]),
        // A token that is the whole argument opens what it opens itself.
        ("\\def\\a#1{#1}\\a\\sqrt", &["MissingArgument $ <14:\\sqrt"]),
    ]);
    let macros = [Macro {
        name: "\\op".to_owned(),
        expansion: "#1\\left(".to_owned(),
        parameters: 1,
    }];
    let options = CheckOptions {
        macros: &macros,
        ..CheckOptions::default()
    };
    expect_with(
        &options,
        &[
            ("\\op{a}", &["Unclosed $ <0:\\op"]),
            ("\\op x", &["Unclosed $ <0:\\op "]),
        ],
    );
}

#[test]
fn openers_of_what_futurelet_puts_back() {
    expect(&[
        ("\\futurelet\\x{y", &["Unclosed $ <12:{"]),
        (
            "\\futurelet\\x{{",
            &["Unclosed $ <13:{", "Unclosed $ <12:{"],
        ),
        (
            "\\futurelet\\x\\begingroup y",
            &["Unclosed $ <12:\\begingroup "],
        ),
        ("\\futurelet\\x\\frac y", &["MissingArgument $ <12:\\frac "]),
        ("\\futurelet\\x y{", &["Unclosed $ <14:{"]),
    ]);
}

#[test]
fn an_unterminated_wrong_environment_name_is_still_open() {
    expect(&[
        // `KaTeX` reads the whole name first, so the end is the error.
        ("\\begin{zz", &["Unclosed $ <6:{"]),
        ("{\\begin{zz", &["Unclosed $ <7:{", "Unclosed $ <0:{"]),
        ("\\begin{zz}", &["UnknownEnvironment 6:{zz}"]),
        ("\\begin z", &["UnknownEnvironment 7:z"]),
    ]);
}

#[test]
fn a_bad_count_or_name_is_pointed_at_where_katex_points() {
    expect(&[
        // A count that parses is refused whole, from its `{`.
        (
            "\\begin{alignedat}{1^2}\\end{alignedat}",
            &["InvalidCharacter 17:{1^2}"],
        ),
        // A `$` does not parse in math, so it is the error itself.
        (
            "\\begin{alignedat}{1$}\\end{alignedat}",
            &["InvalidCharacter 19:$"],
        ),
        (
            "\\begin{matrix}\\end{matrix\\verb|x|}",
            &["EnvironmentMismatch 18:{matrix\\verb|x|}"],
        ),
    ]);
}

#[test]
fn a_bad_braced_delimiter_is_pointed_at_where_katex_points() {
    expect(&[
        // A lone item is the error itself.
        ("\\big{x}", &["InvalidDelimiter 5:x"]),
        ("\\big{\\mid}", &["InvalidDelimiter 5:\\mid"]),
        // Several items are refused from the `{`.
        ("\\big{(x}", &["InvalidDelimiter 4:{"]),
        ("\\big{||}", &["InvalidDelimiter 4:{"]),
        ("\\big{(}", &[]),
        ("\\big{(\\egroup", &[]),
    ]);
}

#[test]
fn what_leaves_nothing_is_no_item_of_delimiter_braces() {
    expect(&[
        (
            "\\big{x\\egroup}",
            &["InvalidDelimiter 5:x", "UnmatchedCloser 13:}"],
        ),
        ("\\Bigg{\\mid\\egroup", &["InvalidDelimiter 6:\\mid"]),
        ("\\big{x\\nonumber}", &["InvalidDelimiter 5:x"]),
        (
            "\\big{x\\expandafter}",
            &["InvalidDelimiter 5:x", "UnknownCommand 6:\\expandafter"],
        ),
        ("\\big{x\\relax}", &["InvalidDelimiter 5:x"]),
        ("\\big{\\relax x}", &["InvalidDelimiter 12:x"]),
        (
            "\\big{\\noexpand x}",
            &["InvalidDelimiter 15:x", "UnknownCommand 5:\\noexpand "],
        ),
        // It leaves nothing of a command that would have been expanded.
        (
            "\\big{\\noexpand ~}",
            &["InvalidDelimiter 4:{", "UnknownCommand 5:\\noexpand "],
        ),
        ("\\big{\\def\\a{}x}", &["InvalidDelimiter 13:x"]),
        ("\\big{\\let\\a=b x}", &["InvalidDelimiter 14:x"]),
        // The token of `\futurelet` is read where the definition stood.
        ("\\big{\\futurelet\\a x}", &["InvalidDelimiter 18:x"]),
        ("\\big{x\\futurelet\\a}y", &["InvalidDelimiter 5:x"]),
        ("\\big{x\\futurelet\\a y}", &["InvalidDelimiter 4:{"]),
        ("\\big{\\futurelet\\a xy}", &["InvalidDelimiter 4:{"]),
        ("\\big{\\futurelet\\a{x}}", &["InvalidDelimiter 17:{"]),
        ("\\big{}", &["InvalidDelimiter 4:{"]),
        (
            "\\big{\\futurelet\\a\\noexpand~}",
            &["InvalidDelimiter 4:{", "UnknownCommand 17:\\noexpand"],
        ),
        ("\\big{ }", &["InvalidDelimiter 4:{"]),
    ]);
}

#[test]
fn a_semisimple_group_alone_in_delimiter_braces_is_pointed_at() {
    expect(&[
        (
            "\\big{\\begingroup(\\endgroup}",
            &["InvalidDelimiter 5:\\begingroup"],
        ),
        (
            "\\Bigg{\\begingroup x\\endgroup}",
            &["InvalidDelimiter 6:\\begingroup "],
        ),
        ("\\big{x\\begingroup\\endgroup}", &["InvalidDelimiter 4:{"]),
        (
            "\\begingroup\\big{x\\endgroup",
            &["UnmatchedCloser 17:\\endgroup", "InvalidDelimiter 16:x"],
        ),
    ]);
}

#[test]
fn braces_that_were_given_up_are_their_own_opener() {
    expect(&[
        ("\\big{x", &["Unclosed $ <4:{"]),
        ("\\big{(x", &["Unclosed $ <4:{"]),
        (
            "\\big{(\\endgroup",
            &["UnmatchedCloser 6:\\endgroup", "Unclosed $ <4:{"],
        ),
        ("\\big{x{", &["Unclosed $ <6:{", "Unclosed $ <4:{"]),
    ]);
}

#[test]
fn delimiter_braces_in_a_macro_argument_are_counted_once() {
    expect(&[
        ("\\def\\id#1{#1}\\id{\\big{(x}}", &["InvalidDelimiter 21:{"]),
        (
            "\\def\\id#1{#1}\\id{\\big{(x}}\\id{y}",
            &["InvalidDelimiter 21:{"],
        ),
        ("\\def\\id#1{#1}\\id{\\big{x}}", &["InvalidDelimiter 22:x"]),
        (
            "\\def\\id#1{#1}\\id{\\big{x",
            &["Unclosed $ <21:{", "Unclosed $ <16:{"],
        ),
    ]);
    let options = CheckOptions {
        macros: &[Macro {
            name: "\\id".to_owned(),
            expansion: "#1".to_owned(),
            parameters: 1,
        }],
        ..CheckOptions::default()
    };
    expect_with(&options, &[("\\id{\\big{(x}}", &["InvalidDelimiter 8:{"])]);
}

#[test]
fn a_bgroup_in_given_up_braces_in_an_argument_takes_one_brace() {
    expect(&[
        (
            "\\def\\id#1{#1}\\id{\\big{\\bgroup x}",
            &["Unclosed $ <21:{", "Unclosed $ <16:{"],
        ),
        (
            "\\def\\id#1{#1}\\id{\\big{x\\bgroup}}}",
            &["InvalidDelimiter 21:{"],
        ),
    ]);
}

#[test]
fn one_token_of_delimiter_braces_gets_one_diagnostic() {
    expect(&[
        ("\\big{$}", &["WrongMode 5:$"]),
        ("\\big{\\hline}", &["MisplacedHline 5:\\hline"]),
    ]);
}

#[test]
fn a_script_without_an_operand_in_a_count_is_pointed_at() {
    let cases = [
        ("{^}", "18:^"),
        ("{_}", "18:_"),
        ("{1^}", "19:^"),
        ("{1^ }", "19:^"),
        ("{^^}", "18:^"),
        ("{1^^2}", "19:^"),
        ("{^\\relax}", "18:^"),
        ("{^\\relax\\relax}", "18:^"),
        ("{^\\relax 2}", "17:{^\\relax 2}"),
        ("{1^\\relax{2}}", "17:{1^\\relax{2}}"),
        ("{1^\\limits}", "19:^"),
        // Nothing before them takes limits.
        ("{\\limits}", "18:\\limits"),
        ("{\\nolimits}", "18:\\nolimits"),
        ("{1\\limits}", "19:\\limits"),
        // With an operand the count parses and is refused whole.
        ("{1^2}", "17:{1^2}"),
        ("{^2}", "17:{^2}"),
        ("{1_2}", "17:{1_2}"),
        ("{1^{2}}", "17:{1^{2}}"),
        ("{1^\\verb|x|}", "17:{1^\\verb|x|}"),
        ("{}", "17:{}"),
    ];
    for (count, at) in cases {
        let source = format!("\\begin{{alignedat}}{count}a&b\\end{{alignedat}}");
        let expected = format!("InvalidCharacter {at}");
        expect(&[(&source, &[&expected])]);
    }
}

#[test]
fn a_bad_environment_name_is_pointed_at_from_its_brace() {
    expect(&[
        ("\\begin{matrix~}", &["UnknownEnvironment 6:{matrix~}"]),
        ("\\begin{matrix$x$}", &["UnknownEnvironment 6:{matrix$x$}"]),
        (
            "\\begin{matrix}a\\end{matrix~}",
            &["EnvironmentMismatch 19:{matrix~}"],
        ),
    ]);
}

#[test]
fn pending_commands_take_the_end_of_input() {
    expect(&[
        // The space before a literal is not part of it.
        ("\\rule{1em} 1", &["InvalidSize 11:1"]),
        // These take the end of the input as their token.
        ("{\\let\\a=", &["Unclosed $ <0:{"]),
        ("{\\show", &["Unclosed $ <0:{"]),
        ("{\\futurelet\\a", &["Unclosed $ <0:{"]),
        // A command whose operand is a call of a macro is part of it. The
        // call reads its delimiter first, so the command stays on top.
        ("\\def\\a.{x}\\sqrt\\a", &["MissingArgument $ <15:\\a"]),
        ("\\def\\a.{x}x^\\a", &["MissingArgument $ <12:\\a"]),
    ]);
}

#[test]
fn errors_before_the_end_keep_the_openers() {
    expect(&[
        ("{a&", &["AmpersandOutsideAlignment 2:&", "Unclosed $ <0:{"]),
        ("\\foo{", &["UnknownCommand 0:\\foo", "Unclosed $ <4:{"]),
        ("x \\", &["InvalidCharacter 2:\\"]),
    ]);
}

#[test]
fn spans_are_in_the_callers_encoding() {
    let options = CheckOptions {
        encoding: PositionEncoding::Utf16,
        ..CheckOptions::default()
    };
    // The letter is four bytes and two UTF-16 units.
    let got: Vec<_> = run("\\text{\u{1d465}}{\\frac{a", &options)
        .iter()
        .map(|d| {
            let opener = d.opener.map(|o| (o.start, o.end));
            (d.kind, d.span.start, d.span.end, opener)
        })
        .collect();
    assert_eq!(
        got,
        [
            (ErrorKind::Unclosed, 17, 17, Some((15, 16))),
            (ErrorKind::Unclosed, 17, 17, Some((9, 10))),
        ]
    );
}

/// `[["kind",1,2],...]`: the strings and numbers of each inner list.
fn lists(text: &str) -> Option<Vec<Vec<String>>> {
    let mut rest = text.strip_prefix('[')?;
    let mut all = Vec::new();
    loop {
        rest = rest.trim_start_matches([',', ' ']);
        if rest.starts_with(']') {
            return Some(all);
        }
        rest = rest.strip_prefix('[')?;
        let mut items = Vec::new();
        loop {
            rest = rest.trim_start_matches([',', ' ']);
            if let Some(after) = rest.strip_prefix(']') {
                rest = after;
                break;
            }
            if rest.starts_with('"') {
                items.push(json_string(rest)?);
                let mut escaped = false;
                let end = rest.char_indices().skip(1).find(|&(_, c)| {
                    let ends = c == '"' && !escaped;
                    escaped = c == '\\' && !escaped;
                    ends
                })?;
                rest = &rest[end.0 + 1..];
            } else {
                let end = rest.find([',', ']'])?;
                items.push(rest[..end].to_owned());
                rest = &rest[end..];
            }
        }
        all.push(items);
    }
}

/// A diagnostic as a row of `spans.jsonl` writes it: kind, span and, if there
/// is one, opener.
fn listed(diagnostic: &Diagnostic) -> Vec<String> {
    let mut out = vec![format!("{:?}", diagnostic.kind)];
    for span in std::iter::once(diagnostic.span).chain(diagnostic.opener) {
        out.extend([span.start.to_string(), span.end.to_string()]);
    }
    out
}

/// The hand-written rows of `fixtures/check/spans.jsonl`. A row holds under
/// both settings unless it names one. Its `katex` field records what `KaTeX`
/// says, for the reader.
#[test]
fn spans_file() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/check/spans.jsonl");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut failures = String::new();
    let mut kinds = HashSet::new();
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        let parse = |name| field(line, name).and_then(lists);
        let source = field(line, "source")
            .and_then(json_string)
            .unwrap_or_else(|| panic!("bad line {line}"));
        let macros: Vec<Macro> = parse("macros")
            .unwrap_or_default()
            .into_iter()
            .map(|m| Macro {
                name: m[0].clone(),
                expansion: m[1].clone(),
                parameters: m[2].parse().unwrap_or_else(|e| panic!("{e}: {line}")),
            })
            .collect();
        let strict = field(line, "strict").and_then(json_string);
        let settings = [("warn", Strictness::Default), ("error", Strictness::Error)];
        for (name, strictness) in settings {
            if strict.as_deref().is_some_and(|s| s != name) {
                continue;
            }
            for (key, encoding) in [
                ("expect", PositionEncoding::Utf8),
                ("utf16", PositionEncoding::Utf16),
            ] {
                let Some(expected) = parse(key) else {
                    assert_ne!(key, "expect", "bad line {line}");
                    continue;
                };
                let options = CheckOptions {
                    mode: if field(line, "display").is_some_and(|d| d.starts_with("true")) {
                        MathMode::Display
                    } else {
                        MathMode::Inline
                    },
                    strictness,
                    macros: &macros,
                    encoding,
                    ..CheckOptions::default()
                };
                let diagnostics = run(&source, &options);
                kinds.extend(diagnostics.iter().map(|d| format!("{:?}", d.kind)));
                let got: Vec<_> = diagnostics.iter().map(listed).collect();
                if got != expected {
                    let _ = writeln!(
                        failures,
                        "{source:?} {name} {key}: {got:?}, expected {expected:?}"
                    );
                }
            }
        }
    }
    assert!(failures.is_empty(), "\n{failures}");
    // Every kind there is has a row.
    assert_eq!(kinds.len(), 31, "{kinds:?}");
}

fn fixtures() -> Vec<(String, bool)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let mut paths: Vec<PathBuf> = std::fs::read_dir(root.join("grammar"))
        .unwrap_or_else(|e| panic!("{e}"))
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| path.extension().is_some_and(|e| e == "jsonl"))
        .collect();
    paths.push(root.join("corpus.jsonl"));
    paths.sort();
    let mut all = Vec::new();
    for path in paths {
        let text =
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        for line in text.lines().filter(|line| !line.trim().is_empty()) {
            let parse = || {
                Some((
                    json_string(field(line, "source")?)?,
                    field(line, "display")?.starts_with("true"),
                ))
            };
            all.push(parse().unwrap_or_else(|| panic!("bad line {line}")));
        }
    }
    assert!(all.len() > 3000);
    all
}

fn grammars() -> Vec<Arc<Grammar>> {
    let mut all = Vec::new();
    for mode in [MathMode::Inline, MathMode::Display] {
        for strictness in [Strictness::Default, Strictness::Error] {
            all.push(Grammar::new(mode, strictness, &[]).unwrap_or_else(|e| panic!("{e:?}")));
        }
    }
    all
}

/// `check` is valid exactly when the grammar reads all of the source and is
/// then complete.
#[track_caller]
fn agrees(grammar: &Arc<Grammar>, source: &str) {
    let result = grammar.check(source, PositionEncoding::Utf8);
    let mut state = grammar.start();
    let fed = feed_source(&mut state, source).is_ok() && state.is_complete();
    assert_eq!(
        result.is_valid(),
        fed,
        "{source:?}: {:?}",
        result.diagnostics
    );
    for diagnostic in &result.diagnostics {
        for span in std::iter::once(diagnostic.span).chain(diagnostic.opener) {
            let (start, end) = (span.start as usize, span.end as usize);
            assert!(
                source.get(start..end).is_some(),
                "{source:?}: {diagnostic:?}"
            );
        }
    }
    let wide = grammar.check(source, PositionEncoding::Utf16);
    assert_eq!(wide.diagnostics.len(), result.diagnostics.len());
}

#[test]
fn valid_means_fed_and_complete_on_every_fixture() {
    let grammars = grammars();
    for (source, display) in fixtures() {
        let at = usize::from(display) * 2;
        agrees(&grammars[at], &source);
        agrees(&grammars[at + 1], &source);
    }
}

#[test]
fn truncations_never_panic() {
    let grammars = grammars();
    // Every fourth line: all of them take minutes without optimisation.
    for (index, (source, display)) in fixtures().into_iter().enumerate().step_by(4) {
        let grammar = &grammars[usize::from(display) * 2 + (index / 4) % 2];
        for (end, _) in source.char_indices() {
            agrees(grammar, &source[..end]);
        }
    }
}

/// A small xorshift, so that a failure can be repeated.
struct Random(u64);

impl Random {
    fn below(&mut self, limit: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 % limit as u64).unwrap_or(0)
    }
}

/// Fragments that random formulas are glued from.
const PIECES: &[&str] = &[
    "{",
    "}",
    "[",
    "]",
    "^",
    "_",
    "&",
    "%",
    "$",
    "\\",
    " ",
    "\n",
    "#",
    "1",
    "a",
    "e",
    "m",
    "*",
    "=",
    "'",
    "\"",
    "`",
    "(",
    ")",
    "|",
    ".",
    "<",
    "@",
    "\u{e9}",
    "\u{1d465}",
    "\\\\",
    "\\frac",
    "\\sqrt",
    "\\left",
    "\\right",
    "\\middle",
    "\\begin",
    "\\end",
    "{matrix}",
    "{array}",
    "{matrix*}",
    "{CD}",
    "\\verb",
    "\\char",
    "\\kern",
    "\\rule",
    "\\color",
    "\\url",
    "\\text",
    "\\def",
    "\\let",
    "\\futurelet",
    "\\global",
    "\\newcommand",
    "\\show",
    "\\message",
    "\\x",
    "\\relax",
    "\\bgroup",
    "\\egroup",
    "\\begingroup",
    "\\(",
    "\\)",
    "\\over",
    "\\above",
    "\\hline",
    "\\tag",
    "\\big",
    "\\set",
    "\\genfrac",
    "\\dots",
    "\\mathchoice",
    "\\operatorname",
];

#[test]
fn random_input_never_panics() {
    let grammars = grammars();
    let mut random = Random(0x9E37_79B9_7F4A_7C15);
    for round in 0..20_000 {
        let grammar = &grammars[round % grammars.len()];
        let mut source = String::new();
        for _ in 0..random.below(24) {
            source.push_str(PIECES[random.below(PIECES.len())]);
        }
        agrees(grammar, &source);
        let bytes: Vec<u8> = (0..random.below(40))
            .map(|_| u8::try_from(random.below(256)).unwrap_or(0))
            .collect();
        agrees(grammar, &String::from_utf8_lossy(&bytes));
    }
    // Deeper than the grammar goes.
    for piece in [
        "{",
        "\\frac{",
        "\\left(",
        "x^{",
        "\\begin{matrix}",
        "\\def\\a{",
    ] {
        for grammar in &grammars {
            agrees(grammar, &piece.repeat(400));
        }
    }
}
