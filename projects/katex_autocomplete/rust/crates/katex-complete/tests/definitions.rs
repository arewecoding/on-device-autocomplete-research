//! The host option `Definitions` (`docs/rust-tauri-design.md`, section 5).

use std::fmt::Write as _;
use std::path::Path;

use katex_complete::grammar::{
    Definitions, ErrorKind, Grammar, GrammarOptions, Macro, Strictness, feed_source,
};
use katex_complete::{
    AnalyzeRequest, CheckOptions, CheckRequest, CompletionRequest, Diagnostic, Engine,
    EngineConfig, MathMode, check,
};

#[path = "support/json.rs"]
mod json;
use json::{field, json_string};

/// The pattern with which a host may refuse definitions before `KaTeX` sees the
/// formula. `host_pattern` below matches it by hand, with no regex crate, so the
/// two change together.
const HOST_DEFINITION_PATTERN: &str =
    r"\\(?:[gex]?def|let|futurelet|global|long|(?:new|renew|provide)command)(?![A-Za-z])";

fn host_pattern(source: &str) -> bool {
    const NAMES: [&str; 11] = [
        "def",
        "gdef",
        "edef",
        "xdef",
        "let",
        "futurelet",
        "global",
        "long",
        "newcommand",
        "renewcommand",
        "providecommand",
    ];
    source.match_indices('\\').any(|(at, _)| {
        NAMES.iter().any(|name| {
            source[at + 1..]
                .strip_prefix(name)
                .is_some_and(|rest| !rest.starts_with(|c: char| c.is_ascii_alphabetic()))
        })
    })
}

/// One formula for each command that `Refuse` refuses, valid under `Allow`.
const DEFINING: [(&str, &str); 11] = [
    ("\\def", "\\def\\a{x}\\a"),
    ("\\gdef", "\\gdef\\a{x}\\a"),
    ("\\edef", "\\edef\\a{x}\\a"),
    ("\\xdef", "\\xdef\\a{x}\\a"),
    ("\\let", "\\let\\a=x \\a"),
    ("\\futurelet", "\\futurelet\\a xy"),
    ("\\global", "\\global\\def\\a{x}\\a"),
    ("\\long", "\\long\\def\\a{x}\\a"),
    ("\\newcommand", "\\newcommand{\\a}[1]{#1}\\a x"),
    ("\\renewcommand", "\\renewcommand\\alpha{x}\\alpha"),
    ("\\providecommand", "\\providecommand\\a{x}\\a"),
];

fn options(definitions: Definitions, macros: &[Macro]) -> CheckOptions<'_> {
    CheckOptions {
        definitions,
        macros,
        ..CheckOptions::default()
    }
}

fn run(source: &str, options: &CheckOptions<'_>) -> Vec<Diagnostic> {
    check(source, options)
        .unwrap_or_else(|e| panic!("{e}"))
        .diagnostics
}

fn refused(source: &str, macros: &[Macro]) -> Vec<Diagnostic> {
    run(source, &options(Definitions::Refuse, macros))
}

fn allowed(source: &str, macros: &[Macro]) -> Vec<Diagnostic> {
    run(source, &options(Definitions::Allow, macros))
}

/// The text that the first diagnostic marks, which must be a refused
/// definition.
#[track_caller]
fn refused_word<'a>(source: &'a str, macros: &[Macro]) -> &'a str {
    let diagnostics = refused(source, macros);
    let first = diagnostics.first().unwrap_or_else(|| panic!("{source}"));
    assert_eq!(first.kind, ErrorKind::DefinitionRefused, "{source}");
    &source[first.span.start as usize..first.span.end as usize]
}

#[test]
fn each_defining_command_is_refused_on_its_control_word() {
    assert_eq!(Definitions::default(), Definitions::Allow);
    for (name, source) in DEFINING {
        assert_eq!(allowed(source, &[]), [], "{source}");
        assert_eq!(refused_word(source, &[]), name, "{source}");
    }
}

#[test]
fn in_every_place_where_a_command_is_read() {
    for source in [
        "{\\def\\a{x}}",
        "x + \\def\\a{x}",
        "\\text{\\def\\a{x}}",
        "\\begin{matrix} a & \\def\\a{x} \\end{matrix}",
        "\\left( \\def\\a{x} \\right)",
        "\\frac{\\def\\a{x}}{2}",
        "x^{\\def\\a{x}}",
        "\\color{red}\\def\\a{x}",
    ] {
        assert_eq!(allowed(source, &[]), [], "{source}");
        assert_eq!(refused_word(source, &[]), "\\def", "{source}");
    }
    // Where no definition can stand, the input is invalid either way. An
    // argument of `\TextOrMath` that is kept is such a place.
    for source in [
        "x^\\def",
        "\\frac\\def{a}",
        "\\sqrt\\let",
        "\\TextOrMath{a}{\\def\\a{x}}",
    ] {
        assert_ne!(allowed(source, &[]), [], "{source}");
        assert_ne!(refused(source, &[]), [], "{source}");
    }
}

#[test]
fn what_defines_nothing_stays() {
    for source in [
        "\\message{a} x",
        "\\errmessage{a} x",
        "\\show x",
        "\\deg x \\longrightarrow",
    ] {
        assert_eq!(refused(source, &[]), [], "{source}");
    }
}

#[test]
fn a_host_macro_stays_unless_it_defines() {
    let host = [
        Macro::new("\\RR", "\\mathbb{R}"),
        Macro::new("\\pair", "(#1, #2)"),
    ];
    assert_eq!(refused("\\RR \\pair{a}{b}", &host), []);
    for (expansion, source) in [
        ("\\def\\x{1}", "a \\d"),
        ("\\gdef\\x{#1}", "a \\d{2}"),
        ("#1\\newcommand\\x{1}", "a \\d{2}"),
    ] {
        let host = [Macro::new("\\d", expansion)];
        assert_eq!(refused_word(source, &host), "\\d", "{expansion}");
    }
}

#[test]
fn a_refused_definition_changes_nothing() {
    let grammar = Grammar::with_options(
        MathMode::Inline,
        &GrammarOptions {
            definitions: Definitions::Refuse,
            ..GrammarOptions::default()
        },
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let start = grammar.start();
    let mut state = start.clone();
    let rejection = feed_source(&mut state, "\\def");
    assert_eq!(
        rejection.map_err(|r| r.kind),
        Err(ErrorKind::DefinitionRefused)
    );
    assert_eq!(state, start);
    // `new` allows definitions.
    let plain =
        Grammar::new(MathMode::Inline, Strictness::Default, &[]).unwrap_or_else(|e| panic!("{e}"));
    assert!(feed_source(&mut plain.start(), "\\def\\a{x}\\a").is_ok());
}

/// Recovery does not read a refused definition, so more diagnostics follow from
/// it: the name stays unknown, and a parameter is not a character of math.
#[test]
fn what_follows_a_refused_definition_is_reported_too() {
    use ErrorKind::{DefinitionRefused, InvalidCharacter, UnknownCommand};

    let source = "\\def\\a#1{#1}\\a{y}";
    assert_eq!(allowed(source, &[]), []);
    let found: Vec<_> = refused(source, &[])
        .iter()
        .map(|d| (d.kind, d.span.start, d.span.end))
        .collect();
    assert_eq!(
        found,
        [
            (DefinitionRefused, 0, 4),
            (UnknownCommand, 4, 6),
            (InvalidCharacter, 6, 7),
            (InvalidCharacter, 9, 10),
            (UnknownCommand, 12, 14),
        ]
    );
}

#[test]
fn check_honours_the_strictness_beside_the_option() {
    let options = CheckOptions {
        strictness: Strictness::Error,
        definitions: Definitions::Refuse,
        ..CheckOptions::default()
    };
    let kinds: Vec<_> = run("\\def\\a{x}", &options)
        .iter()
        .map(|d| d.kind)
        .collect();
    assert_eq!(kinds.first(), Some(&ErrorKind::DefinitionRefused));
    assert_ne!(run("a % b", &options), []);
}

fn engine() -> Engine {
    let config = EngineConfig::default().with_definitions(Definitions::Refuse);
    Engine::new(config).unwrap_or_else(|e| panic!("{e}"))
}

/// A request with macros has a grammar of its own.
#[test]
fn an_engine_refuses_with_and_without_request_macros() {
    let engine = engine();
    let source = "\\def\\a{x}\\a";
    for macros in [Vec::new(), vec![Macro::new("\\RR", "\\mathbb{R}")]] {
        for mode in [MathMode::Inline, MathMode::Display] {
            let request = CheckRequest::new(source)
                .with_mode(mode)
                .with_macros(macros.clone());
            let result = engine.check(&request).unwrap_or_else(|e| panic!("{e}"));
            assert_eq!(result.diagnostics[0].kind, ErrorKind::DefinitionRefused);
            let request = AnalyzeRequest::new(source, source.len())
                .with_mode(mode)
                .with_macros(macros.clone());
            let analysis = engine.analyze(&request).unwrap_or_else(|e| panic!("{e}"));
            assert_eq!(analysis.diagnostics[0].kind, ErrorKind::DefinitionRefused);
        }
    }
}

#[test]
fn completion_offers_no_definition() {
    let engine = engine();
    for typed in [
        "\\de", "\\gd", "\\le", "\\newc", "\\glob", "\\lon", "\\prov",
    ] {
        let request = CompletionRequest::new(typed, typed.len());
        let response = engine.complete(&request).unwrap_or_else(|e| panic!("{e}"));
        for candidate in response.candidates {
            let text = candidate.edit.new_text;
            assert!(!host_pattern(&text), "{typed}: {text}");
        }
    }
    // A refused definition records no name. Completion goes on after it, as
    // after any error.
    let source = "\\def\\qqzz{x} \\qq";
    let request = CompletionRequest::new(source, source.len());
    let offers = |engine: &Engine| {
        let found = engine.complete(&request).unwrap_or_else(|e| panic!("{e}"));
        found.candidates.iter().any(|c| c.label == "\\qqzz")
    };
    let allowing = Engine::new(EngineConfig::default()).unwrap_or_else(|e| panic!("{e}"));
    assert!(offers(&allowing));
    assert!(!offers(&engine));
}

/// The committed formulas that `Allow` accepts: the pattern matches exactly
/// those that `Refuse` refuses.
#[test]
fn the_pattern_and_the_grammar_agree_on_the_corpus() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let (mut compared, mut matched) = (0, 0);
    let mut failures = String::new();
    for file in ["corpus.jsonl", "check/composed-definitions.jsonl"] {
        let text = std::fs::read_to_string(root.join(file)).unwrap_or_else(|e| panic!("{e}"));
        for line in text.lines().filter(|l| !l.trim().is_empty()) {
            let source = field(line, "source")
                .and_then(json_string)
                .unwrap_or_else(|| panic!("bad line {line}"));
            let mode = if field(line, "display").is_some_and(|d| d.starts_with("true")) {
                MathMode::Display
            } else {
                MathMode::Inline
            };
            let at = |definitions| CheckOptions {
                mode,
                definitions,
                ..CheckOptions::default()
            };
            if !run(&source, &at(Definitions::Allow)).is_empty() {
                continue;
            }
            compared += 1;
            let pattern = host_pattern(&source);
            matched += usize::from(pattern);
            let diagnostics = run(&source, &at(Definitions::Refuse));
            let agrees = match diagnostics.first() {
                Some(first) => pattern && first.kind == ErrorKind::DefinitionRefused,
                None => !pattern,
            };
            if !agrees {
                let _ = writeln!(failures, "{source:?}: {pattern}, {diagnostics:?}");
            }
        }
    }
    assert!(failures.is_empty(), "{HOST_DEFINITION_PATTERN}\n{failures}");
    assert!(
        compared > 1000 && matched > 10,
        "{compared} compared, {matched} matched"
    );
}

#[test]
fn the_listed_differences() {
    // The pattern matches and the library accepts.
    for source in [
        // A comment.
        "x % \\def",
        // `\verb`.
        "\\verb|\\def|",
        // A URL and a raw argument.
        "\\url{\\def}",
        "\\includegraphics{\\def.png}",
        // A double backslash before the letters.
        "a\\\\def",
        "a\\\\let x",
        "a\\\\long b",
        // The argument that `\TextOrMath` discards.
        "\\TextOrMath{\\def}{a}",
        // The token that `\show` or `\message` takes, or that is read for its
        // character code: no command is read there either.
        "\\show\\def",
        "\\message{\\def}",
        "\\char`\\def",
        "\\char`\\let",
        "\\errmessage{\\def}",
        // `\verb` in text, and the URL of a link.
        "\\text{\\verb|\\def|}",
        "\\href{\\def}{x}",
        // Raw arguments that "error" blocks, with or without a definition.
        "\\htmlClass{\\def}{x}",
        "\\htmlData{a=\\def}{x}",
    ] {
        assert!(host_pattern(source), "{source}");
        assert_eq!(refused(source, &[]), [], "{source}");
    }
    // Both refuse.
    for source in ["\\text{\\def}", "\\text{\\def\\a{x}}"] {
        assert!(host_pattern(source), "{source}");
        assert_eq!(refused_word(source, &[]), "\\def", "{source}");
    }
}

#[test]
fn the_pattern_ends_at_a_letter() {
    for (_, source) in DEFINING {
        assert!(host_pattern(source), "{source}");
    }
    for source in [
        "\\deg",
        "\\lets",
        "\\longrightarrow",
        "def",
        "\\newcommandx",
    ] {
        assert!(!host_pattern(source), "{source}");
    }
}

#[cfg(feature = "serde")]
#[test]
fn serde_round_trip() {
    use katex_complete::{AnalysisReport, PositionEncoding};

    fn json<T: serde::Serialize>(value: &T) -> String {
        serde_json::to_string(value).unwrap_or_else(|e| panic!("{e}"))
    }
    fn read<T: serde::de::DeserializeOwned>(text: &str) -> T {
        serde_json::from_str(text).unwrap_or_else(|e| panic!("{e}: {text}"))
    }

    for (value, text) in [
        (Definitions::Allow, "\"allow\""),
        (Definitions::Refuse, "\"refuse\""),
    ] {
        assert_eq!(json(&value), text);
        assert_eq!(read::<Definitions>(text), value);
    }
    let kind = ErrorKind::DefinitionRefused;
    assert_eq!(json(&kind), "\"definitionRefused\"");
    assert_eq!(read::<ErrorKind>(&json(&kind)), kind);

    let grammar =
        Grammar::new(MathMode::Inline, Strictness::Default, &[]).unwrap_or_else(|e| panic!("{e}"));
    let source = "\\left( \\text{a} } \\fra";
    let analysis =
        katex_complete::grammar::analyze(source, source.len(), PositionEncoding::Utf8, &grammar);
    let report = analysis.report();
    assert_eq!(report.diagnostics, analysis.diagnostics);
    assert_eq!(report.partial, analysis.partial);
    assert_eq!(report.mode, analysis.state.mode());
    assert!(
        report
            .open
            .iter()
            .cloned()
            .eq(analysis.state.open_constructs())
    );
    assert_eq!(report.closers, analysis.closers());
    assert!(!report.diagnostics.is_empty() && !report.open.is_empty());
    let text = json(&report);
    assert!(text.starts_with("{\"diagnostics\":[{"), "{text}");
    assert!(text.contains("\"mode\":\"math\""), "{text}");
    assert_eq!(read::<AnalysisReport>(&text), report);
}

/// Inside the braces of a `\big` delimiter `\futurelet` is refused. After a
/// prefix it must be recovered from in the same way, or delimiters are offered
/// that `KaTeX` takes for the name.
#[test]
fn a_prefixed_futurelet_in_a_delimiter_offers_what_a_plain_one_does() {
    let engine = Engine::new(EngineConfig::default()).unwrap_or_else(|e| panic!("{e}"));
    let offered = |source: &str| -> Vec<String> {
        let request = CompletionRequest::new(source, source.len()).with_mode(MathMode::Inline);
        let response = engine.complete(&request).unwrap_or_else(|e| panic!("{e}"));
        response
            .candidates
            .into_iter()
            .map(|c| c.edit.new_text)
            .collect()
    };
    for open in ["{", "\\bgroup", "\\begingroup"] {
        let plain = offered(&format!("\\big{open}\\futurelet\\"));
        for prefix in ["\\global", "\\long", "\\long\\global"] {
            let source = format!("\\big{open}{prefix}\\futurelet\\");
            assert_eq!(offered(&source), plain, "{source}");
        }
    }
}
